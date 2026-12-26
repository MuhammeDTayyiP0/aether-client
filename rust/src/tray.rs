use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use crate::core::{AppEvent, EventSink};

pub const ICON_32_PNG: &[u8] = include_bytes!("../icons/32x32.png");
pub const ICON_128_PNG: &[u8] = include_bytes!("../icons/128x128.png");

pub struct TrayGuard {
    available: Arc<AtomicBool>,
    locale: Arc<RwLock<String>>,
    #[cfg(target_os = "windows")]
    _tray: Option<tray_icon::TrayIcon>,
}

impl TrayGuard {
    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::Relaxed)
    }

    pub fn set_locale(&self, loc: &str) {
        if let Ok(mut g) = self.locale.write() {
            *g = if loc == "en" { "en".into() } else { "tr".into() };
        }
    }
}

fn tray_labels(locale: &str) -> (&'static str, &'static str, &'static str) {
    if locale == "en" {
        ("Show", "Disconnect", "Quit")
    } else {
        ("Göster", "Bağlantıyı Kes", "Çıkış")
    }
}

#[cfg(target_os = "linux")]
struct LinuxTray {
    sink: EventSink,
    locale: Arc<RwLock<String>>,
    icon_argb: Vec<u8>,
    icon_w: i32,
    icon_h: i32,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "com.aether.vpn.rs".into()
    }

    fn title(&self) -> String {
        "Aether".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        if self.icon_argb.is_empty() {
            Vec::new()
        } else {
            vec![ksni::Icon {
                width: self.icon_w,
                height: self.icon_h,
                data: self.icon_argb.clone(),
            }]
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.sink)(AppEvent::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let loc = self
            .locale
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "tr".into());
        let (lbl_show, lbl_disc, lbl_quit) = tray_labels(&loc);
        vec![
            StandardItem {
                label: lbl_show.into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::ShowWindow)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: lbl_disc.into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::DisconnectFromTray)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: lbl_quit.into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::QuitApp)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(target_os = "linux")]
async fn has_status_notifier_watcher() -> bool {
    let mut cmd = tokio::process::Command::new("dbus-send");
    cmd.args([
        "--session",
        "--dest=org.freedesktop.DBus",
        "--type=method_call",
        "--print-reply",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus.NameHasOwner",
        "string:org.kde.StatusNotifierWatcher",
    ])
    .kill_on_drop(true);
    let Ok(Ok(out)) =
        tokio::time::timeout(std::time::Duration::from_secs(2), cmd.output()).await
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    String::from_utf8_lossy(&out.stdout).contains("boolean true")
}

pub fn spawn_tray(
    rt: &tokio::runtime::Handle,
    sink: EventSink,
    initial_locale: &str,
) -> TrayGuard {
    let available = Arc::new(AtomicBool::new(false));
    let locale = Arc::new(RwLock::new(if initial_locale == "en" {
        "en".into()
    } else {
        "tr".into()
    }));

    #[cfg(target_os = "linux")]
    {
        let (icon_w, icon_h, icon_argb) = match image::load_from_memory(ICON_32_PNG) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let mut argb = Vec::with_capacity((w * h * 4) as usize);
                for px in rgba.pixels() {
                    argb.push(px[3]);
                    argb.push(px[0]);
                    argb.push(px[1]);
                    argb.push(px[2]);
                }
                (w as i32, h as i32, argb)
            }
            Err(_) => (0, 0, Vec::new()),
        };
        let tray = LinuxTray {
            sink,
            locale: locale.clone(),
            icon_argb,
            icon_w,
            icon_h,
        };
        let avail_c = available.clone();
        rt.spawn(async move {
            use ksni::TrayMethods;
            match tray.spawn().await {
                Ok(_handle) => {
                    // Only report tray as available if desktop has a StatusNotifierWatcher
                    // (e.g. KDE Plasma, Waybar, GNOME+AppIndicator); otherwise hiding the window
                    // would strand the user without a way to bring it back.
                    let has_watcher = has_status_notifier_watcher().await;
                    avail_c.store(has_watcher, Ordering::Relaxed);
                    std::future::pending::<()>().await;
                }
                Err(_) => {
                    avail_c.store(false, Ordering::Relaxed);
                }
            }
        });
        TrayGuard { available, locale }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = rt;
        use tray_icon::menu::{Menu, MenuEvent, MenuItem};
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let (lbl_show, lbl_disc, lbl_quit) = tray_labels(initial_locale);
        let menu = Menu::new();
        let show_i = MenuItem::with_id("show", lbl_show, true, None);
        let disc_i = MenuItem::with_id("disconnect", lbl_disc, true, None);
        let quit_i = MenuItem::with_id("quit", lbl_quit, true, None);
        let _ = menu.append(&show_i);
        let _ = menu.append(&disc_i);
        let _ = menu.append(&quit_i);

        let icon = image::load_from_memory(ICON_32_PNG).ok().and_then(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            tray_icon::Icon::from_rgba(rgba.into_raw(), w, h).ok()
        });

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Aether");
        if let Some(ic) = icon {
            builder = builder.with_icon(ic);
        }
        let tray = builder.build().ok();
        available.store(tray.is_some(), Ordering::Relaxed);

        let sink_menu = sink.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| match ev.id.0.as_str() {
            "show" => sink_menu(AppEvent::ShowWindow),
            "disconnect" => sink_menu(AppEvent::DisconnectFromTray),
            "quit" => sink_menu(AppEvent::QuitApp),
            _ => {}
        }));

        let sink_click = sink;
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                sink_click(AppEvent::ShowWindow);
            }
        }));

        TrayGuard {
            available,
            locale,
            _tray: tray,
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (rt, sink);
        TrayGuard { available, locale }
    }
}
