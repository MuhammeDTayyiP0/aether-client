mod core;
mod links;
mod models;
mod netprobe;
mod store;
mod sysproxy;

use chrono::Utc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

use crate::core::CoreManager;
use crate::links::{
    has_link_scheme, make_profile, migrate_subscription_url, normalize_subscription, parse_link,
};
use crate::models::{
    BrowserLaunchResult, FullStatePayload, Profile, StatusPayload, Subscription, VlistPayload,
    DEFAULT_SERVER, LEGACY_SERVERS, LOCAL_PORT,
};
use crate::netprobe::pull_remote_subscription;
use crate::store::{load_store, save_store, save_store_bg};
use crate::sysproxy::{clear_system_proxy_async, detect_uplink, launch_isolated_browser};

#[tauri::command]
async fn state(app: AppHandle, mgr: State<'_, CoreManager>) -> Result<FullStatePayload, String> {
    let st = load_store();
    Ok(FullStatePayload {
        status: mgr.status_payload(&app, None, None),
        profiles: st.profiles,
        locale: st.locale,
        theme: st.theme,
        mood: st.mood,
        selected_id: st.selected_id,
        selected_proto: st.selected_proto,
        remote_at: st.remote_at,
        sub_info: st.sub_info,
    })
}

#[tauri::command]
async fn set_locale(locale: String) -> String {
    let mut st = load_store();
    let val: String = if locale == "en" { "en".into() } else { "tr".into() };
    st.locale = val.clone();
    save_store_bg(st);
    val
}

#[tauri::command]
async fn set_theme(theme: String) -> String {
    let mut st = load_store();
    let val: String = if theme == "light" { "light".into() } else { "dark".into() };
    st.theme = val.clone();
    save_store_bg(st);
    val
}

#[tauri::command]
async fn set_mood(mood: String) -> String {
    let mut st = load_store();
    let val: String = if matches!(mood.as_str(), "sage" | "apricot" | "pearl" | "rose") {
        mood
    } else {
        "sage".into()
    };
    st.mood = val.clone();
    save_store_bg(st);
    val
}

#[tauri::command]
async fn set_selection(
    selected_id: Option<String>,
    selected_proto: Option<String>,
) -> serde_json::Value {
    let mut st = load_store();
    if selected_id.is_some() {
        st.selected_id = selected_id;
    }
    if let Some(p) = selected_proto {
        if matches!(p.as_str(), "auto" | "xh" | "direct" | "upg" | "ws" | "grpc") {
            st.selected_proto = p;
        }
    }
    let out = serde_json::json!({ "selectedId": st.selected_id, "selectedProto": st.selected_proto });
    save_store_bg(st);
    out
}

#[tauri::command]
async fn set_tun(
    app: AppHandle,
    mgr: State<'_, CoreManager>,
    on: bool,
) -> Result<StatusPayload, String> {
    let mut st = load_store();
    let prev = st.tun_mode;
    st.tun_mode = on;
    save_store(&st)?;

    let (was_running, prev_active) = mgr
        .inner
        .lock()
        .map(|s| (s.child.is_some(), s.active_id.clone()))
        .unwrap_or((false, None));

    if was_running && prev != on {
        if let Some(aid) = prev_active {
            match mgr.start_core(&app, &aid, &st.selected_proto).await {
                Ok(p) => return Ok(p),
                Err(e) => {
                    let mut revert = load_store();
                    revert.tun_mode = prev;
                    let _ = save_store(&revert);
                    let _ = app.emit("status", mgr.status_payload(&app, None, Some(String::new())));
                    return Err(e);
                }
            }
        }
    }
    let payload = mgr.status_payload(&app, None, None);
    let _ = app.emit("status", &payload);
    Ok(payload)
}

async fn do_pull_subscription(app: &AppHandle, mgr: &CoreManager) -> Result<VlistPayload, String> {
    let st = load_store();
    let sub = st
        .subscription
        .ok_or_else(|| "Abonelik kodu girilmedi".to_string())?;
    let (running, tun_active) = mgr
        .inner
        .lock()
        .map(|s| (s.child.is_some(), s.tun_active))
        .unwrap_or((false, false));
    let via_local_vpn = running && !tun_active;
    let uplink = if via_local_vpn {
        Some(models::UplinkProxy {
            server: "127.0.0.1".into(),
            server_port: LOCAL_PORT,
        })
    } else {
        detect_uplink()
    };
    let ver = app.package_info().version.to_string();
    let (remote, sub_info, net_info) =
        pull_remote_subscription(&sub.url, uplink.as_ref(), via_local_vpn, &ver).await?;

    let mut fresh = load_store();
    let locals: Vec<Profile> = fresh
        .profiles
        .into_iter()
        .filter(|p| p.source == "local")
        .collect();
    let mut merged = remote;
    merged.extend(locals);
    fresh.profiles = merged;
    fresh.remote_at = Some(Utc::now().to_rfc3339());
    fresh.sub_info = sub_info;
    if let Some(n) = net_info {
        fresh.network = Some(n);
    }
    save_store(&fresh)?;
    Ok(VlistPayload {
        profiles: fresh.profiles,
        remote_at: fresh.remote_at,
        network: fresh.network,
        sub_info: fresh.sub_info,
    })
}

#[tauri::command]
async fn add_profile(
    app: AppHandle,
    mgr: State<'_, CoreManager>,
    text: String,
) -> Result<Vec<Profile>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Boş".into());
    }
    let lines: Vec<&str> = trimmed
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() == 1 && !has_link_scheme(trimmed) && !trimmed.starts_with('{') {
        let url = migrate_subscription_url(
            &normalize_subscription(trimmed, DEFAULT_SERVER)?,
            DEFAULT_SERVER,
            LEGACY_SERVERS,
        );
        let mut st = load_store();
        let prev = st.subscription.clone();
        st.subscription = Some(Subscription { url });
        save_store(&st)?;
        match do_pull_subscription(&app, &mgr).await {
            Ok(v) => {
                let _ = app.emit("vlist", &v);
                return Ok(v.profiles);
            }
            Err(e) => {
                let mut revert = load_store();
                revert.subscription = prev;
                let _ = save_store(&revert);
                return Err(e);
            }
        }
    }

    let mut st = load_store();
    let link_lines: Vec<&str> = lines.into_iter().filter(|l| has_link_scheme(l)).collect();
    if !link_lines.is_empty() {
        for l in link_lines {
            let (name, ob) = parse_link(l)?;
            let p = make_profile(ob, name, "local", None);
            st.profiles.retain(|x| x.id != p.id);
            st.profiles.push(p);
        }
        save_store(&st)?;
        return Ok(st.profiles);
    }
    Err("Geçerli abonelik kodu veya vless/trojan/vmess linki girin.".into())
}

#[tauri::command]
async fn remove_profile(app: AppHandle, mgr: State<'_, CoreManager>, id: String) -> Result<Vec<Profile>, String> {
    let active = mgr.inner.lock().ok().and_then(|s| s.active_id.clone());
    if active.as_deref() == Some(id.as_str()) {
        mgr.stop_async(Some(&app)).await;
    }
    let mut st = load_store();
    st.profiles.retain(|p| p.id != id);
    if st.selected_id.as_deref() == Some(id.as_str()) {
        st.selected_id = st.profiles.first().map(|p| p.id.clone());
    }
    save_store(&st)?;
    Ok(st.profiles)
}

#[tauri::command]
async fn clear_subscription(app: AppHandle, mgr: State<'_, CoreManager>) -> Result<serde_json::Value, String> {
    let mut st = load_store();
    let active = mgr.inner.lock().ok().and_then(|s| s.active_id.clone());
    if let Some(aid) = active {
        if st.profiles.iter().any(|p| p.id == aid && p.source == "remote") {
            mgr.stop_async(Some(&app)).await;
        }
    }
    st.subscription = None;
    st.sub_info = None;
    st.remote_at = None;
    st.profiles.retain(|p| p.source == "local");
    save_store(&st)?;
    Ok(serde_json::json!({ "profiles": st.profiles, "subscription": "", "subInfo": null }))
}

#[tauri::command]
async fn connect(
    app: AppHandle,
    mgr: State<'_, CoreManager>,
    id: String,
    transport: Option<String>,
) -> Result<StatusPayload, String> {
    mgr.start_core(&app, &id, transport.as_deref().unwrap_or("auto"))
        .await
}

#[tauri::command]
async fn disconnect(app: AppHandle, mgr: State<'_, CoreManager>) -> Result<StatusPayload, String> {
    mgr.stop_async(Some(&app)).await;
    Ok(mgr.status_payload(&app, None, None))
}

#[tauri::command]
async fn launch_browser() -> BrowserLaunchResult {
    tokio::task::spawn_blocking(launch_isolated_browser)
        .await
        .unwrap_or_else(|_| BrowserLaunchResult {
            ok: false,
            browser: None,
            error: Some("Tarayıcı başlatılamadı".into()),
        })
}

#[tauri::command]
async fn refresh_vlist(app: AppHandle, mgr: State<'_, CoreManager>) -> Result<VlistPayload, String> {
    do_pull_subscription(&app, &mgr).await
}

#[tauri::command]
async fn copy_text(text: String) -> bool {
    tokio::task::spawn_blocking(move || {
        arboard::Clipboard::new()
            .and_then(|mut cb| cb.set_text(text))
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

#[tauri::command]
async fn copy_logs(mgr: State<'_, CoreManager>) -> Result<bool, String> {
    let text = mgr.dump_logs();
    Ok(tokio::task::spawn_blocking(move || {
        arboard::Clipboard::new()
            .and_then(|mut cb| cb.set_text(text))
            .is_ok()
    })
    .await
    .unwrap_or(false))
}

#[tauri::command]
async fn install_tun_service(
    app: AppHandle,
    mgr: State<'_, CoreManager>,
) -> Result<serde_json::Value, String> {
    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        CoreManager::install_linux_passwordless_tun(&app_clone)
    })
    .await
    .map_err(|e| e.to_string())??;
    mgr.invalidate_caps_cache();
    let _ = app.emit("status", mgr.status_payload(&app, None, None));
    Ok(res)
}

#[tauri::command]
async fn relaunch_admin(app: AppHandle, mgr: State<'_, CoreManager>) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let Ok(exe) = std::env::current_exe() else {
            return Ok(false);
        };
        mgr.stop_async(None).await;
        let cmd = format!(
            "Start-Process -FilePath '{}' -Verb RunAs",
            exe.to_string_lossy().replace('\'', "''")
        );
        if std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
        {
            app.exit(0);
            return Ok(true);
        }
        Ok(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, mgr);
        Ok(false)
    }
}

pub fn run() {
    let mgr = CoreManager::new();
    let mgr_for_exit = mgr.clone();

    tauri::Builder::default()
        .manage(mgr)
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Göster", true, None::<&str>)?;
            let disc_i = MenuItem::with_id(app, "disconnect", "Bağlantıyı Kes", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &disc_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Aether")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "disconnect" => {
                        let app_c = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let m = app_c.state::<CoreManager>();
                            m.stop_async(Some(&app_c)).await;
                        });
                    }
                    "quit" => {
                        let m = app.state::<CoreManager>();
                        m.stop_sync(None);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            // Background startup: clean any stale proxy, warm TLS/caps caches, and refresh subscription
            let app_handle = app.handle().clone();
            let has_sub = load_store().subscription.is_some();
            tauri::async_runtime::spawn(async move {
                let app_warm = app_handle.clone();
                let (_, _) = tokio::join!(
                    clear_system_proxy_async(),
                    async {
                        let _ = tokio::task::spawn_blocking(move || {
                            let m = app_warm.state::<CoreManager>();
                            m.warm_caches(&app_warm);
                        })
                        .await;
                    }
                );
                if has_sub {
                    let m = app_handle.state::<CoreManager>();
                    match do_pull_subscription(&app_handle, &m).await {
                        Ok(v) => {
                            let _ = app_handle.emit("vlist", v);
                        }
                        Err(e) => {
                            let _ = app_handle.emit("vlist-error", serde_json::json!({ "message": e }));
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Close-to-tray when connected so VPN stays alive at ~8 MB RAM!
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let running = app
                    .state::<CoreManager>()
                    .inner
                    .lock()
                    .map(|s| s.child.is_some())
                    .unwrap_or(false);
                if running {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    app.state::<CoreManager>().stop_sync(None);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            state,
            set_locale,
            set_theme,
            set_mood,
            set_selection,
            set_tun,
            add_profile,
            remove_profile,
            clear_subscription,
            connect,
            disconnect,
            launch_browser,
            refresh_vlist,
            copy_text,
            copy_logs,
            install_tun_service,
            relaunch_admin,
        ])
        .build(tauri::generate_context!())
        .expect("Aether Tauri baslatilamadi")
        .run(move |_app, event| {
            if let tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit = event {
                mgr_for_exit.stop_sync(None);
            }
        });
}
