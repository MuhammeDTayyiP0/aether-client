use chrono::{DateTime, Local, Utc};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Layout, Order, PaintCallback, Pos2,
    Rect, RichText, Sense, Shadow, StrokeKind, TextEdit, Ui, Vec2,
};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::{app_version, AppEvent, CoreManager};
use crate::drawer_panels::{
    draw_drawer_tabs, draw_extra_subs_list, draw_logs_panel, draw_node_row_ping_badge,
    draw_nodes_search_bar, draw_nodes_toolbar, draw_qr_btn, draw_server_meta_badges,
    draw_settings_panel, draw_star_btn, DrawerAction, DrawerTab,
};
use crate::i18n::{mitm_desc, proto_index, proto_shift, strings, PROTO_ORDER};
use crate::links::{
    has_link_scheme, make_profile, migrate_subscription_url, normalize_subscription, parse_link,
    parse_subscription,
};
use crate::models::{
    DiagnosticReport, ExitGeoInfo, NetworkInfo, NodePingResult, Profile, StatusPayload, SubInfo,
    Subscription, SystemProxyInfo, UpdateInfo, VpnSettings, DEFAULT_SERVER, LEGACY_SERVERS,
    LOCAL_PORT,
};
use crate::qr::{draw_qr_modal, profile_to_share_uri, QrModalAction};
use crate::shader::{GpuShaders, PebbleUniforms, SilkUniforms};
use crate::spring::{
    blend_tint, exp_smooth, lerp_color, rgb_to_color32, smooth_rgb, with_alpha, Spring,
};
use crate::store::{
    load_store, mask_subscription, update_store, update_store_bg,
};
use crate::style::{
    build_palette, draw_copy_glyph, draw_crescent_moon, draw_gradient_circle, draw_refresh_icon,
    draw_rounded_arc, draw_sparkline, font_light, font_mono, font_reg, font_semi, ghost_btn,
    icon_x_btn, install_fonts, layout_single_line_ellipsis, mood_def, paint_accent_pill,
    paint_circle_icon, paint_gradient_bar, paint_pillow,
    paint_vertical_fade_rect, pill_btn, silk_target_intensity, silk_target_wave_alpha, st, Palette,
    MOOD_IDS,
};
use crate::sysproxy::{
    clear_system_proxy_async, is_autostart_enabled, launch_isolated_browser, set_autostart,
};
use crate::tray::{spawn_tray, TrayGuard, TraySnapshot};
use crate::updater::{apply_update, check_for_update};

const HIST_LEN: usize = 36;

enum UiResult {
    ConnectDone { seq: u64, res: Result<StatusPayload, String> },
    DisconnectDone { seq: u64, st: StatusPayload },
    TunDone { seq: u64, res: Result<StatusPayload, String> },
    ImportDone(Result<(Vec<Profile>, String, Option<SubInfo>, Option<String>, Option<NetworkInfo>), String>),
    RefreshDone(Result<(Vec<Profile>, Option<SubInfo>, Option<String>, Option<NetworkInfo>), String>),
    RemoveDone(Vec<Profile>),
    ClearSubDone(Vec<Profile>),
    InstallTunDone(Result<StatusPayload, String>),
    BrowserDone(String),
    PingAllDone(Vec<NodePingResult>),
    PingOneDone(NodePingResult),
    DiagDone(DiagnosticReport),
    RepairDone(String),
    AutostartErr(String),
    UpdateChecked(Option<UpdateInfo>),
    UpdateApplied(Result<String, String>),
    ExtraSubRemoved(Vec<Profile>, Vec<Subscription>),
}

pub struct AetherApp {
    rt: tokio::runtime::Runtime,
    mgr: CoreManager,
    shaders: Option<Arc<Mutex<GpuShaders>>>,
    tray: TrayGuard,
    ev_rx: Receiver<AppEvent>,
    res_tx: Sender<UiResult>,
    res_rx: Receiver<UiResult>,
    last_visuals_key: Option<(bool, Color32)>,

    // Application state
    locale: String,
    theme: String,
    mood: String,
    profiles: Vec<Profile>,
    selected_id: Option<String>,
    active_id: Option<String>,
    selected_proto: String,
    running: bool,
    busy: bool,
    core_ok: bool,
    exit_ip: String,
    exit_geo: Option<ExitGeoInfo>,
    latency_ms: u64,
    connected_at: u64,
    tun_mode: bool,
    tun_armed: bool,
    tun_passwordless: bool,
    can_install_tun_service: bool,
    network: Option<NetworkInfo>,
    system_proxy: SystemProxyInfo,
    subscription: String,
    extra_subscriptions: Vec<Subscription>,
    favorites: Vec<String>,
    sub_info: Option<SubInfo>,
    remote_at: Option<String>,
    settings: VpnSettings,
    connecting_note: String,
    error_text: String,
    error_need_admin: bool,
    toggle_seq: u64,

    // Auto-updater state (#7)
    update_info: Option<UpdateInfo>,
    updating: bool,
    update_status: Option<(String, Instant)>,

    // UI transient state
    drawer_open: bool,
    drawer_tab: DrawerTab,
    node_search: String,
    only_favorites: bool,
    qr_modal: Option<(String, String)>,
    qr_copied_until: Option<Instant>,
    import_open: bool,
    import_text: String,
    importing: bool,
    refreshing: bool,
    installing_tun: bool,
    mitm_expanded: bool,
    confirm_clear_until: Option<Instant>,
    ip_copied_until: Option<Instant>,
    pins_copied_until: Option<Instant>,
    logs_copied_until: Option<Instant>,
    browser_feedback: Option<(String, Instant)>,
    window_hidden: bool,
    allow_quit: bool,

    // Node ping, diagnostics, network repair & logs UI state
    node_pings: HashMap<String, Option<u64>>,
    pinging_all: bool,
    sort_by_ping: bool,
    connect_fastest_pending: bool,
    repairing_net: bool,
    repair_msg: Option<String>,
    diag_running: bool,
    diag_report: Option<DiagnosticReport>,
    log_filter: String,
    auto_connect_pending: bool,

    // Live traffic telemetry
    down_bps: u64,
    up_bps: u64,
    total_down: u64,
    total_up: u64,
    hist_down: VecDeque<f32>,
    hist_up: VecDeque<f32>,

    // Real-time GPU / Spring Physics animation state
    last_frame: Instant,
    last_dt: f32,
    silk_time: f32,
    pebble_time: f32,
    smooth_energy: f32,
    smooth_intensity: f32,
    smooth_shift: f32,
    smooth_wave_alpha: f32,
    smooth_wave_amp: f32,
    smooth_up: f32,
    smooth_busy: f32,
    smooth_hover: f32,
    smooth_theme: f32,
    cur_c1: [f32; 3],
    cur_c2: [f32; 3],
    cur_c3: [f32; 3],
    cur_accent: [f32; 3],
    cur_on_accent: [f32; 3],
    target_mouse: [f32; 2],
    smooth_mouse: [f32; 2],

    proto_spring: Spring,
    mode_spring: Spring,
    drawer_spring: Spring,
    pebble_x: Spring,
    pebble_y: Spring,
    pebble_scale: Spring,
    hover_map: HashMap<Id, f32>,
}

impl AetherApp {
    pub fn try_new(
        cc: &eframe::CreationContext<'_>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        install_fonts(&cc.egui_ctx);
        crate::register_egui_ctx(cc.egui_ctx.clone());

        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()?;

        let mgr = CoreManager::new();
        let (ev_tx, ev_rx) = mpsc::channel::<AppEvent>();
        let (res_tx, res_rx) = mpsc::channel::<UiResult>();

        let egui_ctx = cc.egui_ctx.clone();
        let ev_tx_sink = ev_tx.clone();
        let mgr_sink = mgr.clone();
        let rt_handle_sink = rt.handle().clone();
        let sink: crate::core::EventSink = Arc::new(move |ev| {
            // Handle tray window/power commands IMMEDIATELY even when window is hidden in tray
            // (where winit/eframe may defer `update()` until the viewport is shown again).
            match &ev {
                AppEvent::ShowWindow => {
                    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                AppEvent::DisconnectFromTray => {
                    let m = mgr_sink.clone();
                    rt_handle_sink.spawn(async move {
                        m.stop_async(true).await;
                    });
                }
                AppEvent::QuitApp => {
                    let m = mgr_sink.clone();
                    let ctx_q = egui_ctx.clone();
                    rt_handle_sink.spawn(async move {
                        m.stop_async(false).await;
                        ctx_q.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx_q.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx_q.request_repaint();
                    });
                }
                _ => {}
            }
            let _ = ev_tx_sink.send(ev);
            egui_ctx.request_repaint();
        });
        mgr.set_sink(sink.clone());

        let store = load_store();
        let tray = spawn_tray(rt.handle(), sink, &store.locale);

        let shaders = cc.gl.as_ref().and_then(|gl| match GpuShaders::new(gl) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("[aether-rs] GPU shader error: {e}");
                None
            }
        });

        // Use non-blocking cached status for the very first frame; `warm_caches()` fills real caps right away.
        let status = mgr.status_payload_fast(None, None);
        let selected_id = store
            .selected_id
            .clone()
            .filter(|id| store.profiles.iter().any(|p| &p.id == id))
            .or_else(|| store.profiles.first().map(|p| p.id.clone()));

        let md = mood_def(&store.mood);
        let is_light = store.theme == "light";
        let accent = if is_light { md.accent_light } else { md.accent_dark };
        let on_accent = if is_light { md.on_accent_light } else { md.on_accent_dark };

        let proto_idx = proto_index(&store.selected_proto) as f32;
        let tun_mode = store.tun_mode;

        // Background startup: reap orphaned cores from prior crashes, clean stale proxy, warm TLS/caps, refresh sub, check updates
        let mgr_bg = mgr.clone();
        let has_sub = store.subscription.is_some() || !store.extra_subscriptions.is_empty();
        let res_tx_upd = res_tx.clone();
        let ctx_upd = cc.egui_ctx.clone();
        rt.spawn(async move {
            let mgr_w = mgr_bg.clone();
            let (_, _) = tokio::join!(
                clear_system_proxy_async(),
                async move {
                    let _ = tokio::task::spawn_blocking(move || {
                        mgr_w.cleanup_stale_orphans();
                        mgr_w.warm_caches();
                    })
                    .await;
                }
            );
            if has_sub {
                match mgr_bg.pull_subscription().await {
                    Ok(v) => mgr_bg.emit(AppEvent::Vlist(v)),
                    Err(e) => mgr_bg.emit(AppEvent::VlistError(e)),
                }
            }
            // Quiet background update check (non-blocking)
            let upd = check_for_update(app_version(), None).await;
            let _ = res_tx_upd.send(UiResult::UpdateChecked(upd));
            ctx_upd.request_repaint();
        });

        let mut hist_down = VecDeque::with_capacity(HIST_LEN);
        let mut hist_up = VecDeque::with_capacity(HIST_LEN);
        for _ in 0..HIST_LEN {
            hist_down.push_back(0.0);
            hist_up.push_back(0.0);
        }

        let mut settings = store.settings;
        settings.autostart = is_autostart_enabled();
        let auto_connect_pending = settings.auto_connect && !store.profiles.is_empty();

        let app = Self {
            rt,
            mgr,
            shaders,
            tray,
            ev_rx,
            res_tx,
            res_rx,
            last_visuals_key: None,
            locale: store.locale,
            theme: store.theme,
            mood: store.mood,
            profiles: store.profiles,
            selected_id,
            active_id: status.active_id,
            selected_proto: store.selected_proto.clone(),
            running: status.running,
            busy: false,
            core_ok: status.core_ok,
            exit_ip: status.exit_ip,
            exit_geo: status.exit_geo,
            latency_ms: status.latency_ms,
            connected_at: status.connected_at,
            tun_mode,
            tun_armed: status.tun_armed,
            tun_passwordless: status.tun_passwordless,
            can_install_tun_service: status.can_install_tun_service,
            network: status.network,
            system_proxy: status.system_proxy,
            subscription: status.subscription,
            extra_subscriptions: store.extra_subscriptions,
            favorites: store.favorites,
            sub_info: store.sub_info,
            remote_at: store.remote_at,
            settings,
            connecting_note: String::new(),
            error_text: String::new(),
            error_need_admin: false,
            toggle_seq: 0,
            update_info: None,
            updating: false,
            update_status: None,
            drawer_open: false,
            drawer_tab: DrawerTab::Nodes,
            node_search: String::new(),
            only_favorites: false,
            qr_modal: None,
            qr_copied_until: None,
            import_open: false,
            import_text: String::new(),
            importing: false,
            refreshing: false,
            installing_tun: false,
            mitm_expanded: false,
            confirm_clear_until: None,
            ip_copied_until: None,
            pins_copied_until: None,
            logs_copied_until: None,
            browser_feedback: None,
            window_hidden: false,
            allow_quit: false,
            node_pings: HashMap::new(),
            pinging_all: false,
            sort_by_ping: false,
            connect_fastest_pending: false,
            repairing_net: false,
            repair_msg: None,
            diag_running: false,
            diag_report: None,
            log_filter: String::new(),
            auto_connect_pending,
            down_bps: 0,
            up_bps: 0,
            total_down: 0,
            total_up: 0,
            hist_down,
            hist_up,
            last_frame: Instant::now(),
            last_dt: 1.0 / 60.0,
            silk_time: 0.0,
            pebble_time: 0.0,
            smooth_energy: 0.28,
            smooth_intensity: silk_target_intensity(false, false, is_light),
            smooth_shift: proto_shift(&store.selected_proto),
            smooth_wave_alpha: 0.0,
            smooth_wave_amp: 0.024,
            smooth_up: 0.0,
            smooth_busy: 0.0,
            smooth_hover: 0.0,
            smooth_theme: if is_light { 1.0 } else { 0.0 },
            cur_c1: md.c1,
            cur_c2: md.c2,
            cur_c3: md.c3,
            cur_accent: accent,
            cur_on_accent: on_accent,
            target_mouse: [0.5, 0.44],
            smooth_mouse: [0.5, 0.44],
            proto_spring: Spring::new(proto_idx, 480.0, 30.0),
            mode_spring: Spring::new(if tun_mode { 0.0 } else { 1.0 }, 520.0, 34.0),
            drawer_spring: Spring::new(0.0, 440.0, 34.0),
            pebble_x: Spring::new(0.0, 260.0, 22.0),
            pebble_y: Spring::new(0.0, 260.0, 22.0),
            pebble_scale: Spring::new(1.0, 560.0, 30.0),
            hover_map: HashMap::with_capacity(64),
        };
        app.sync_tray();
        Ok(app)
    }

    fn sync_tray(&self) {
        let nodes = self
            .profiles
            .iter()
            .map(|p| {
                let is_fav = self.favorites.iter().any(|f| f == &p.id);
                (p.id.clone(), p.name.clone(), is_fav)
            })
            .collect();
        self.tray.update_state(TraySnapshot {
            running: self.running,
            busy: self.busy,
            tun_mode: self.tun_mode,
            exit_ip: self.exit_ip.clone(),
            down_bps: self.down_bps,
            active_id: self.active_id.clone(),
            nodes,
        });
    }

    fn hover_t(&mut self, id: Id, hovered: bool) -> f32 {
        let cur = self.hover_map.get(&id).copied().unwrap_or(0.0);
        let next = exp_smooth(cur, if hovered { 1.0 } else { 0.0 }, 16.0, self.last_dt);
        let clamped = if next < 0.002 && !hovered {
            0.0
        } else if next > 0.998 && hovered {
            1.0
        } else {
            next
        };
        self.hover_map.insert(id, clamped);
        clamped
    }

    fn palette(&self) -> Palette {
        build_palette(
            self.smooth_theme,
            self.cur_c1,
            self.cur_c2,
            self.cur_c3,
            self.cur_accent,
            self.cur_on_accent,
        )
    }

    fn selected_profile(&self) -> Option<&Profile> {
        self.selected_id
            .as_deref()
            .and_then(|id| self.profiles.iter().find(|p| p.id == id))
            .or_else(|| self.profiles.first())
    }

    fn active_profile(&self) -> Option<&Profile> {
        self.active_id
            .as_deref()
            .and_then(|id| self.profiles.iter().find(|p| p.id == id))
            .or_else(|| self.selected_profile())
    }

    fn set_error(&mut self, msg: &str) {
        let need_admin = msg.contains("NEED_ADMIN:");
        let clean = msg.replace("NEED_ADMIN:", "");
        self.error_text = clean.trim().to_string();
        self.error_need_admin = need_admin && cfg!(target_os = "windows");
    }

    fn clear_error(&mut self) {
        self.error_text.clear();
        self.error_need_admin = false;
    }

    fn reset_traffic(&mut self) {
        self.down_bps = 0;
        self.up_bps = 0;
        self.total_down = 0;
        self.total_up = 0;
        for v in &mut self.hist_down {
            *v = 0.0;
        }
        for v in &mut self.hist_up {
            *v = 0.0;
        }
    }

    fn apply_status(&mut self, s: StatusPayload) {
        let was_running = self.running;
        self.running = s.running;
        self.active_id = s.active_id.clone();
        self.core_ok = s.core_ok;
        if !self.core_ok && self.error_text.is_empty() {
            self.set_error(strings(&self.locale).no_core);
        }
        self.exit_ip = s.exit_ip;
        self.exit_geo = s.exit_geo;
        self.latency_ms = s.latency_ms;
        self.connected_at = s.connected_at;
        self.tun_mode = s.tun_mode;
        self.tun_armed = s.tun_armed;
        self.tun_passwordless = s.tun_passwordless;
        self.can_install_tun_service = s.can_install_tun_service;
        self.system_proxy = s.system_proxy;
        self.subscription = s.subscription;
        if s.network.is_some() {
            self.network = s.network;
        }
        if let Some(note) = s.connecting_note {
            self.connecting_note = note;
        }
        if let Some(err) = s.last_error {
            if !err.is_empty() {
                self.set_error(&err);
            }
        }
        if let Some(aid) = s.active_id {
            self.selected_id = Some(aid);
        }
        if was_running && !self.running {
            self.reset_traffic();
        }
        self.mode_spring
            .set_target(if self.tun_mode { 0.0 } else { 1.0 });
        self.sync_tray();
    }

    fn save_ui_prefs(&self) {
        let locale = self.locale.clone();
        let theme = self.theme.clone();
        let mood = self.mood.clone();
        let selected_id = self.selected_id.clone();
        let selected_proto = self.selected_proto.clone();
        let _ = update_store_bg(|st| {
            st.locale = locale;
            st.theme = theme;
            st.mood = mood;
            st.selected_id = selected_id;
            st.selected_proto = selected_proto;
        });
    }

    fn start_connect(&mut self, ctx: &egui::Context, target_id: String, proto: String) {
        self.toggle_seq += 1;
        let my_seq = self.toggle_seq;
        self.clear_error();
        self.connecting_note.clear();
        self.running = false;
        self.busy = true;

        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.start_core(&target_id, &proto).await;
            let _ = tx.send(UiResult::ConnectDone { seq: my_seq, res });
            c.request_repaint();
        });
    }

    fn trigger_toggle(&mut self, ctx: &egui::Context) {
        self.clear_error();
        if self.busy || self.running {
            self.toggle_seq += 1;
            let my_seq = self.toggle_seq;
            self.busy = false;
            self.running = false;
            self.connecting_note.clear();
            self.reset_traffic();
            let mgr = self.mgr.clone();
            let tx = self.res_tx.clone();
            let c = ctx.clone();
            self.rt.spawn(async move {
                mgr.stop_async(false).await;
                let st = mgr.status_payload(None, None);
                let _ = tx.send(UiResult::DisconnectDone { seq: my_seq, st });
                c.request_repaint();
            });
            return;
        }
        let Some(p) = self.selected_profile().cloned() else {
            self.drawer_open = true;
            self.import_open = true;
            self.set_error(strings(&self.locale).no_node);
            return;
        };
        let proto = self.selected_proto.clone();
        self.start_connect(ctx, p.id, proto);
    }

    fn trigger_set_tun(&mut self, ctx: &egui::Context, want: bool) {
        if self.busy {
            return;
        }
        if want == self.tun_mode && (!self.running || want == self.tun_armed) {
            return;
        }
        self.clear_error();
        let prev = self.tun_mode;
        let was_armed = self.tun_armed;
        self.tun_mode = want;
        self.mode_spring.set_target(if want { 0.0 } else { 1.0 });

        let _ = update_store_bg(|st| {
            st.tun_mode = want;
        });

        if !self.running || (prev == want && was_armed == want) {
            return;
        }
        let Some(aid) = self.active_id.clone() else {
            return;
        };
        self.toggle_seq += 1;
        let my_seq = self.toggle_seq;
        self.running = false;
        self.busy = true;
        let proto = self.selected_proto.clone();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = match mgr.start_core(&aid, &proto).await {
                Ok(p) => Ok(p),
                Err(e) => {
                    let _ = update_store(|rev| {
                        rev.tun_mode = prev;
                    });
                    Err(e)
                }
            };
            let _ = tx.send(UiResult::TunDone { seq: my_seq, res });
            c.request_repaint();
        });
    }

    fn trigger_import(&mut self, ctx: &egui::Context) {
        if self.importing {
            return;
        }
        let raw = self.import_text.trim().to_string();
        if raw.is_empty() {
            return;
        }
        self.clear_error();
        self.importing = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let lines: Vec<&str> = raw
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .collect();
            let looks_like_sub_url_or_token = lines.len() == 1
                && !has_link_scheme(&raw)
                && !raw.starts_with('{')
                && !raw.starts_with('[')
                && normalize_subscription(&raw, DEFAULT_SERVER).is_ok();
            let res = if looks_like_sub_url_or_token {
                match normalize_subscription(&raw, DEFAULT_SERVER) {
                    Ok(norm) => {
                        let url = migrate_subscription_url(&norm, DEFAULT_SERVER, LEGACY_SERVERS);
                        let cur_store = load_store();
                        let prev_sub = cur_store.subscription.clone();
                        let prev_extra = cur_store.extra_subscriptions.clone();
                        let save_res = update_store(|st| {
                            if let Some(ref primary) = st.subscription {
                                if primary.url.eq_ignore_ascii_case(&url) {
                                    // Same as primary, just refresh
                                } else if !st
                                    .extra_subscriptions
                                    .iter()
                                    .any(|e| e.url.eq_ignore_ascii_case(&url))
                                {
                                    st.extra_subscriptions.push(Subscription {
                                        url: url.clone(),
                                        name: String::new(),
                                    });
                                }
                            } else {
                                st.subscription = Some(Subscription {
                                    url: url.clone(),
                                    name: String::new(),
                                });
                            }
                        });
                        if let Err(e) = save_res {
                            Err(e)
                        } else {
                            let primary_masked = load_store()
                                .subscription
                                .as_ref()
                                .map(|s| mask_subscription(&s.url))
                                .unwrap_or_else(|| mask_subscription(&url));
                            match mgr.pull_subscription().await {
                                Ok(v) => Ok((
                                    v.profiles,
                                    primary_masked,
                                    v.sub_info,
                                    v.remote_at,
                                    v.network,
                                )),
                                Err(e) => {
                                    let _ = update_store(|rev| {
                                        rev.subscription = prev_sub;
                                        rev.extra_subscriptions = prev_extra;
                                    });
                                    Err(e)
                                }
                            }
                        }
                    }
                    Err(e) => Err(e),
                }
            } else {
                // Support direct link list, pasted base64 subscription payload, or JSON node list
                let link_lines: Vec<&str> =
                    lines.into_iter().filter(|l| has_link_scheme(l)).collect();
                let parsed_locals: Result<Vec<Profile>, String> = if !link_lines.is_empty() {
                    let mut out = Vec::new();
                    let mut err = None;
                    for l in link_lines {
                        match parse_link(l) {
                            Ok((name, ob)) => {
                                let mut prof = make_profile(ob, name, "local", None);
                                prof.raw_uri = l.trim().to_string();
                                out.push(prof);
                            }
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    match err {
                        Some(e) => Err(e),
                        None => Ok(out),
                    }
                } else if let Ok(sub_profiles) = parse_subscription(&raw) {
                    Ok(sub_profiles
                        .into_iter()
                        .map(|mut p| {
                            p.source = "local".into();
                            p
                        })
                        .collect())
                } else {
                    Err("Geçerli abonelik kodu veya vless/trojan/vmess linki girin.".into())
                };

                match parsed_locals {
                    Err(e) => Err(e),
                    Ok(new_profiles) => match update_store(|st| {
                        for p in new_profiles {
                            st.profiles.retain(|x| x.id != p.id);
                            st.profiles.push(p);
                        }
                    }) {
                        Err(e) => Err(e),
                        Ok(st) => {
                            let sub = st
                                .subscription
                                .as_ref()
                                .map(|s| mask_subscription(&s.url))
                                .unwrap_or_default();
                            Ok((st.profiles, sub, st.sub_info, st.remote_at, st.network))
                        }
                    },
                }
            };
            let _ = tx.send(UiResult::ImportDone(res));
            c.request_repaint();
        });
    }

    fn trigger_refresh(&mut self, ctx: &egui::Context) {
        if self.refreshing {
            return;
        }
        if self.subscription.is_empty() {
            self.import_open = true;
            self.set_error(strings(&self.locale).need_sub);
            return;
        }
        self.clear_error();
        self.refreshing = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr
                .pull_subscription()
                .await
                .map(|v| (v.profiles, v.sub_info, v.remote_at, v.network));
            let _ = tx.send(UiResult::RefreshDone(res));
            c.request_repaint();
        });
    }

    fn trigger_remove_profile(&mut self, ctx: &egui::Context, id: String) {
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            if mgr.active_id().as_deref() == Some(id.as_str()) {
                mgr.stop_async(true).await;
            }
            let profiles = update_store(|st| {
                st.profiles.retain(|p| p.id != id);
                if st.selected_id.as_deref() == Some(id.as_str()) {
                    st.selected_id = st.profiles.first().map(|p| p.id.clone());
                }
            })
            .map(|st| st.profiles)
            .unwrap_or_else(|_| load_store().profiles);
            let _ = tx.send(UiResult::RemoveDone(profiles));
            c.request_repaint();
        });
    }

    fn trigger_clear_sub(&mut self, ctx: &egui::Context) {
        self.confirm_clear_until = None;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let cur = load_store();
            if let Some(aid) = mgr.active_id() {
                if cur.profiles.iter().any(|p| p.id == aid && p.source == "remote") {
                    mgr.stop_async(true).await;
                }
            }
            let profiles = update_store(|st| {
                st.subscription = None;
                st.sub_info = None;
                st.remote_at = None;
                st.profiles.retain(|p| p.source == "local");
            })
            .map(|st| st.profiles)
            .unwrap_or_else(|_| load_store().profiles);
            let _ = tx.send(UiResult::ClearSubDone(profiles));
            c.request_repaint();
        });
    }

    fn trigger_install_tun(&mut self, ctx: &egui::Context) {
        if self.installing_tun {
            return;
        }
        self.clear_error();
        self.installing_tun = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = tokio::task::spawn_blocking(CoreManager::install_linux_passwordless_tun)
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            let out = match res {
                Ok(_) => {
                    mgr.invalidate_caps_cache();
                    Ok(mgr.status_payload(None, None))
                }
                Err(e) => Err(e),
            };
            let _ = tx.send(UiResult::InstallTunDone(out));
            c.request_repaint();
        });
    }

    fn trigger_launch_browser(&mut self, ctx: &egui::Context) {
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = tokio::task::spawn_blocking(launch_isolated_browser)
                .await
                .ok();
            let label = match res {
                Some(r) if r.ok => format!("{} ✓", r.browser.unwrap_or_else(|| "Tarayıcı".into())),
                Some(r) => r.error.unwrap_or_else(|| "—".into()),
                None => "—".into(),
            };
            let _ = tx.send(UiResult::BrowserDone(label));
            c.request_repaint();
        });
    }

    fn trigger_ping_all(&mut self, ctx: &egui::Context) {
        if self.pinging_all || self.profiles.is_empty() {
            return;
        }
        self.pinging_all = true;
        let profiles = self.profiles.clone();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let results = mgr.ping_all_profiles(&profiles).await;
            let _ = tx.send(UiResult::PingAllDone(results));
            c.request_repaint();
        });
    }

    fn trigger_ping_one(&mut self, ctx: &egui::Context, id: String) {
        let Some(prof) = self.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.ping_single_profile(&prof).await;
            let _ = tx.send(UiResult::PingOneDone(res));
            c.request_repaint();
        });
    }

    fn trigger_connect_fastest(&mut self, ctx: &egui::Context) {
        if self.profiles.is_empty() || self.busy {
            return;
        }
        if let Some(best_id) = self.fastest_profile_id() {
            self.selected_id = Some(best_id.clone());
            self.drawer_open = false;
            self.save_ui_prefs();
            let proto = self.selected_proto.clone();
            self.start_connect(ctx, best_id, proto);
        } else {
            self.connect_fastest_pending = true;
            self.trigger_ping_all(ctx);
        }
    }

    fn fastest_profile_id(&self) -> Option<String> {
        self.profiles
            .iter()
            .filter_map(|p| {
                self.node_pings
                    .get(&p.id)
                    .and_then(|opt| *opt)
                    .map(|ms| (p.id.clone(), ms))
            })
            .min_by_key(|(_, ms)| *ms)
            .map(|(id, _)| id)
    }

    fn trigger_save_settings(&mut self, ctx: &egui::Context, next: VpnSettings) {
        let prev_autostart = self.settings.autostart;
        self.settings = next.clone();
        let next_for_store = next.clone();
        let _ = update_store_bg(|st| {
            st.settings = next_for_store;
        });
        if next.autostart != prev_autostart {
            let want = next.autostart;
            let tx = self.res_tx.clone();
            let c = ctx.clone();
            self.rt.spawn(async move {
                let res = tokio::task::spawn_blocking(move || set_autostart(want))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r);
                if let Err(e) = res {
                    let _ = tx.send(UiResult::AutostartErr(e));
                    c.request_repaint();
                }
            });
        }
    }

    fn trigger_repair_network(&mut self, ctx: &egui::Context) {
        if self.repairing_net {
            return;
        }
        self.repairing_net = true;
        self.repair_msg = None;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let msg = mgr.repair_network().await;
            let _ = tx.send(UiResult::RepairDone(msg));
            c.request_repaint();
        });
    }

    fn trigger_run_diagnostics(&mut self, ctx: &egui::Context) {
        if self.diag_running {
            return;
        }
        self.diag_running = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let rep = mgr.run_diagnostics().await;
            let _ = tx.send(UiResult::DiagDone(rep));
            c.request_repaint();
        });
    }

    fn trigger_toggle_favorite(&mut self, id: String) {
        if let Some(pos) = self.favorites.iter().position(|x| x == &id) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(id);
        }
        let favs = self.favorites.clone();
        let _ = update_store_bg(|st| {
            st.favorites = favs;
        });
        self.sync_tray();
    }

    fn trigger_remove_extra_sub(&mut self, ctx: &egui::Context, idx: usize) {
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let st = update_store(|st| {
                if idx < st.extra_subscriptions.len() {
                    st.extra_subscriptions.remove(idx);
                }
            })
            .unwrap_or_else(|_| load_store());
            let extras = st.extra_subscriptions.clone();
            let profiles = if st.subscription.is_some() || !extras.is_empty() {
                match mgr.pull_subscription().await {
                    Ok(v) => v.profiles,
                    Err(_) => load_store().profiles,
                }
            } else {
                load_store().profiles
            };
            let _ = tx.send(UiResult::ExtraSubRemoved(profiles, extras));
            c.request_repaint();
        });
    }

    fn trigger_apply_update(&mut self, ctx: &egui::Context) {
        if self.updating {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            return;
        };
        self.updating = true;
        self.clear_error();
        let proxy_port = if self.running { Some(LOCAL_PORT) } else { None };
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = apply_update(&info, proxy_port).await;
            let _ = tx.send(UiResult::UpdateApplied(res));
            c.request_repaint();
        });
    }

    fn copy_text(&self, ctx: &egui::Context, text: String) {
        // Use egui-winit's persistent clipboard (supports X11, Wayland, and Windows without dropping owner).
        ctx.copy_text(text);
    }

    fn pump_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                AppEvent::Status(s) => self.apply_status(s),
                AppEvent::Traffic(t) => {
                    if self.running {
                        self.down_bps = t.down_bps;
                        self.up_bps = t.up_bps;
                        self.total_down = t.total_down;
                        self.total_up = t.total_up;
                        if t.connected_at > 0 {
                            self.connected_at = t.connected_at;
                        }
                        self.hist_down.push_back(t.down_bps as f32);
                        while self.hist_down.len() > HIST_LEN {
                            self.hist_down.pop_front();
                        }
                        self.hist_up.push_back(t.up_bps as f32);
                        while self.hist_up.len() > HIST_LEN {
                            self.hist_up.pop_front();
                        }
                        self.sync_tray();
                    }
                }
                AppEvent::Vlist(v) => {
                    self.profiles = v.profiles;
                    if v.network.is_some() {
                        self.network = v.network;
                    }
                    self.remote_at = v.remote_at;
                    self.sub_info = v.sub_info;
                    let latest_store = load_store();
                    self.extra_subscriptions = latest_store.extra_subscriptions;
                    if !self
                        .selected_id
                        .as_deref()
                        .map(|id| self.profiles.iter().any(|p| p.id == id))
                        .unwrap_or(false)
                    {
                        self.selected_id = self.profiles.first().map(|p| p.id.clone());
                    }
                    self.sync_tray();
                }
                AppEvent::VlistError(msg) => self.set_error(&msg),
                AppEvent::ShowWindow => {
                    self.window_hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                AppEvent::ConnectFromTray => {
                    if !self.running && !self.busy {
                        self.trigger_toggle(ctx);
                    }
                }
                AppEvent::DisconnectFromTray => {
                    self.toggle_seq += 1;
                    self.busy = false;
                    self.running = false;
                    self.connecting_note.clear();
                    self.reset_traffic();
                    self.sync_tray();
                }
                AppEvent::ToggleTunFromTray => {
                    let want = !self.tun_mode;
                    self.trigger_set_tun(ctx, want);
                }
                AppEvent::SelectNodeFromTray(nid) => {
                    if self.profiles.iter().any(|p| p.id == nid) {
                        self.selected_id = Some(nid.clone());
                        self.save_ui_prefs();
                        if !self.busy {
                            let proto = self.selected_proto.clone();
                            self.start_connect(ctx, nid, proto);
                        }
                    }
                }
                AppEvent::QuitApp => {
                    self.allow_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        while let Ok(res) = self.res_rx.try_recv() {
            match res {
                UiResult::ConnectDone { seq, res } => {
                    if seq == self.toggle_seq {
                        self.busy = false;
                        self.connecting_note.clear();
                        match res {
                            Ok(st) => self.apply_status(st),
                            Err(e) => {
                                self.running = false;
                                if !e.contains("iptal edildi") {
                                    self.set_error(&e);
                                }
                                let st = self.mgr.status_payload(None, None);
                                self.apply_status(st);
                            }
                        }
                    }
                }
                UiResult::DisconnectDone { seq, st } => {
                    if seq == self.toggle_seq {
                        self.busy = false;
                        self.apply_status(st);
                    }
                }
                UiResult::TunDone { seq, res } => {
                    if seq == self.toggle_seq {
                        self.busy = false;
                        self.connecting_note.clear();
                        match res {
                            Ok(st) => self.apply_status(st),
                            Err(e) => {
                                self.set_error(&e);
                                let st = self.mgr.status_payload(None, None);
                                self.apply_status(st);
                            }
                        }
                    }
                }
                UiResult::ImportDone(res) => {
                    self.importing = false;
                    match res {
                        Ok((profiles, sub, sub_info, remote_at, net)) => {
                            self.profiles = profiles;
                            self.subscription = sub;
                            self.sub_info = sub_info;
                            self.remote_at = remote_at;
                            if net.is_some() {
                                self.network = net;
                            }
                            self.import_text.clear();
                            self.import_open = false;
                            self.extra_subscriptions = load_store().extra_subscriptions;
                            if !self
                                .selected_id
                                .as_deref()
                                .map(|id| self.profiles.iter().any(|p| p.id == id))
                                .unwrap_or(false)
                            {
                                self.selected_id = self.profiles.first().map(|p| p.id.clone());
                            }
                            self.save_ui_prefs();
                            self.sync_tray();
                        }
                        Err(e) => self.set_error(&e),
                    }
                }
                UiResult::RefreshDone(res) => {
                    self.refreshing = false;
                    match res {
                        Ok((profiles, sub_info, remote_at, net)) => {
                            self.profiles = profiles;
                            self.sub_info = sub_info;
                            self.remote_at = remote_at;
                            if net.is_some() {
                                self.network = net;
                            }
                            if !self
                                .selected_id
                                .as_deref()
                                .map(|id| self.profiles.iter().any(|p| p.id == id))
                                .unwrap_or(false)
                            {
                                self.selected_id = self.profiles.first().map(|p| p.id.clone());
                            }
                            self.save_ui_prefs();
                        }
                        Err(e) => self.set_error(&e),
                    }
                }
                UiResult::RemoveDone(profiles) => {
                    self.profiles = profiles;
                    if !self
                        .selected_id
                        .as_deref()
                        .map(|id| self.profiles.iter().any(|p| p.id == id))
                        .unwrap_or(false)
                    {
                        self.selected_id = self.profiles.first().map(|p| p.id.clone());
                    }
                    self.save_ui_prefs();
                }
                UiResult::ClearSubDone(profiles) => {
                    self.profiles = profiles;
                    self.subscription.clear();
                    self.sub_info = None;
                    self.remote_at = None;
                    if !self
                        .selected_id
                        .as_deref()
                        .map(|id| self.profiles.iter().any(|p| p.id == id))
                        .unwrap_or(false)
                    {
                        self.selected_id = self.profiles.first().map(|p| p.id.clone());
                    }
                    self.save_ui_prefs();
                }
                UiResult::InstallTunDone(res) => {
                    self.installing_tun = false;
                    match res {
                        Ok(st) => {
                            self.apply_status(st);
                            if self.running && self.tun_passwordless && !self.busy {
                                self.trigger_set_tun(ctx, true);
                            }
                        }
                        Err(e) => self.set_error(&e),
                    }
                }
                UiResult::BrowserDone(msg) => {
                    self.browser_feedback = Some((msg, Instant::now() + Duration::from_millis(1800)));
                }
                UiResult::PingAllDone(results) => {
                    self.pinging_all = false;
                    for r in results {
                        self.node_pings.insert(r.profile_id, r.latency_ms);
                    }
                    if self.connect_fastest_pending {
                        self.connect_fastest_pending = false;
                        if let Some(best_id) = self.fastest_profile_id() {
                            self.selected_id = Some(best_id.clone());
                            self.drawer_open = false;
                            self.save_ui_prefs();
                            let proto = self.selected_proto.clone();
                            self.start_connect(ctx, best_id, proto);
                        }
                    }
                }
                UiResult::PingOneDone(r) => {
                    self.node_pings.insert(r.profile_id, r.latency_ms);
                }
                UiResult::DiagDone(rep) => {
                    self.diag_running = false;
                    self.diag_report = Some(rep);
                }
                UiResult::RepairDone(msg) => {
                    self.repairing_net = false;
                    self.repair_msg = Some(msg);
                    let st = self.mgr.status_payload(None, None);
                    self.apply_status(st);
                }
                UiResult::AutostartErr(err) => {
                    self.settings.autostart = is_autostart_enabled();
                    self.set_error(&err);
                }
                UiResult::UpdateChecked(info) => {
                    self.update_info = info;
                }
                UiResult::UpdateApplied(res) => {
                    self.updating = false;
                    match res {
                        Ok(msg) => {
                            let will_exit = self
                                .update_info
                                .as_ref()
                                .map(|u| u.can_self_update && cfg!(target_os = "linux"))
                                .unwrap_or(false);
                            self.update_status = Some((msg, Instant::now() + Duration::from_secs(5)));
                            if will_exit {
                                self.allow_quit = true;
                                self.mgr.stop_sync();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        Err(e) => self.set_error(&e),
                    }
                }
                UiResult::ExtraSubRemoved(profiles, extras) => {
                    self.profiles = profiles;
                    self.extra_subscriptions = extras;
                    if !self
                        .selected_id
                        .as_deref()
                        .map(|id| self.profiles.iter().any(|p| p.id == id))
                        .unwrap_or(false)
                    {
                        self.selected_id = self.profiles.first().map(|p| p.id.clone());
                    }
                    self.sync_tray();
                }
            }
        }
    }

    fn step_animations(&mut self, ctx: &egui::Context, screen: Rect) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        self.last_dt = dt;

        if let Some(pos) = ctx.pointer_hover_pos() {
            self.target_mouse = [
                ((pos.x - screen.left()) / screen.width().max(1.0)).clamp(0.0, 1.0),
                ((pos.y - screen.top()) / screen.height().max(1.0)).clamp(0.0, 1.0),
            ];
        } else {
            self.target_mouse = [0.5, 0.44];
        }

        // Fast, responsive, zero-lag smooth follow
        self.smooth_mouse[0] = exp_smooth(self.smooth_mouse[0], self.target_mouse[0], 14.0, dt);
        self.smooth_mouse[1] = exp_smooth(self.smooth_mouse[1], self.target_mouse[1], 14.0, dt);

        let is_light = self.theme == "light";
        let md = mood_def(&self.mood);
        let target_accent = if is_light { md.accent_light } else { md.accent_dark };
        let target_on_accent = if is_light { md.on_accent_light } else { md.on_accent_dark };

        self.smooth_theme = exp_smooth(self.smooth_theme, if is_light { 1.0 } else { 0.0 }, 15.0, dt);
        self.cur_c1 = smooth_rgb(self.cur_c1, md.c1, 15.0, dt);
        self.cur_c2 = smooth_rgb(self.cur_c2, md.c2, 15.0, dt);
        self.cur_c3 = smooth_rgb(self.cur_c3, md.c3, 15.0, dt);
        self.cur_accent = smooth_rgb(self.cur_accent, target_accent, 15.0, dt);
        self.cur_on_accent = smooth_rgb(self.cur_on_accent, target_on_accent, 15.0, dt);

        let mbps = (self.down_bps as f32 * 8.0) / 1_000_000.0;
        let target_energy = if self.running {
            (0.78 + mbps / 55.0).min(2.2)
        } else if self.busy {
            1.15
        } else {
            0.28
        };
        let target_intensity = silk_target_intensity(self.running, self.busy, is_light);
        let target_wave_alpha = silk_target_wave_alpha(self.running, self.busy, is_light);
        let target_wave_amp = (0.022 + (mbps * 0.00042).min(0.042)).min(0.066);

        self.smooth_energy = exp_smooth(self.smooth_energy, target_energy, 8.0, dt);
        self.smooth_intensity = exp_smooth(self.smooth_intensity, target_intensity, 10.0, dt);
        self.smooth_shift = exp_smooth(
            self.smooth_shift,
            proto_shift(&self.selected_proto),
            11.0,
            dt,
        );
        self.smooth_wave_alpha = exp_smooth(self.smooth_wave_alpha, target_wave_alpha, 10.0, dt);
        self.smooth_wave_amp = exp_smooth(self.smooth_wave_amp, target_wave_amp, 8.0, dt);
        self.smooth_up = exp_smooth(self.smooth_up, if self.running { 1.0 } else { 0.0 }, 11.0, dt);
        self.smooth_busy = exp_smooth(self.smooth_busy, if self.busy { 1.0 } else { 0.0 }, 14.0, dt);

        // Wrap time periodically so multi-day sessions never suffer f32 sin/fract precision jitter.
        const TIME_WRAP: f32 = 6283.1855;
        self.silk_time = (self.silk_time + dt * 0.55 * self.smooth_energy).rem_euclid(TIME_WRAP);
        self.pebble_time = (self.pebble_time + dt).rem_euclid(TIME_WRAP);

        // Springs
        self.proto_spring
            .set_target(proto_index(&self.selected_proto) as f32);
        self.mode_spring
            .set_target(if self.tun_mode { 0.0 } else { 1.0 });
        self.drawer_spring
            .set_target(if self.drawer_open { 1.0 } else { 0.0 });

        let mag_x = if self.busy || self.drawer_open {
            0.0
        } else {
            (self.target_mouse[0] - 0.5) * 11.0
        };
        let mag_y = if self.busy || self.drawer_open {
            0.0
        } else {
            (self.target_mouse[1] - 0.42) * 11.0
        };
        self.pebble_x.set_target(mag_x);
        self.pebble_y.set_target(mag_y);

        self.proto_spring.step(dt);
        self.mode_spring.step(dt);
        self.drawer_spring.step(dt);
        self.pebble_x.step(dt);
        self.pebble_y.step(dt);
        self.pebble_scale.step(dt);

        // Expire transient toast labels cleanly
        if self.ip_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.ip_copied_until = None;
        }
        if self.pins_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.pins_copied_until = None;
        }
        if self.logs_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.logs_copied_until = None;
        }
        if self.confirm_clear_until.map(|t| now >= t).unwrap_or(false) {
            self.confirm_clear_until = None;
        }
        if self
            .browser_feedback
            .as_ref()
            .map(|(_, t)| now >= *t)
            .unwrap_or(false)
        {
            self.browser_feedback = None;
        }
        if self.qr_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.qr_copied_until = None;
        }
        if self
            .update_status
            .as_ref()
            .map(|(_, t)| now >= *t)
            .unwrap_or(false)
        {
            self.update_status = None;
        }
    }

    fn paint_silk_bg(&self, painter: &egui::Painter, rect: Rect, pal: &Palette) {
        if let Some(ref shaders) = self.shaders {
            let shaders = shaders.clone();
            let uniforms = SilkUniforms {
                res: [rect.width(), rect.height()],
                time: self.silk_time,
                mouse: self.smooth_mouse,
                bg: pal.bg_rgb,
                c1: pal.c1_rgb,
                c2: pal.c2_rgb,
                c3: pal.c3_rgb,
                intensity: self.smooth_intensity,
                wave_alpha: self.smooth_wave_alpha,
                wave_amp: self.smooth_wave_amp,
                shift: self.smooth_shift,
                is_light: pal.light,
                mote_boost: if self.running {
                    0.42
                } else if self.busy {
                    0.28
                } else {
                    0.15
                },
                mote_col: if pal.light > 0.5 {
                    pal.accent_rgb
                } else {
                    pal.c1_rgb
                },
            };
            let cb = egui_glow::CallbackFn::new(move |_info, glow_painter| {
                if let Ok(s) = shaders.lock() {
                    s.paint_silk(glow_painter.gl(), &uniforms);
                }
            });
            painter.add(PaintCallback {
                rect,
                callback: Arc::new(cb),
            });
        } else {
            painter.rect_filled(rect, 0.0, rgb_to_color32(pal.bg_rgb, 255));
        }
    }

    fn paint_pillow(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        radius: f32,
        pal: &Palette,
        border_col: Option<Color32>,
    ) {
        paint_pillow(painter, rect, radius, pal, border_col);
    }

    fn paint_accent_pill(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        radius: f32,
        pal: &Palette,
    ) {
        paint_accent_pill(painter, rect, radius, pal);
    }

    fn draw_topbar(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let t = strings(&self.locale);
        let interactive = !self.drawer_open;
        let sense = if interactive { Sense::click() } else { Sense::hover() };

        // 1. Left: Brand Jewel + "Aether"
        let jewel_rect = Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - 15.0),
            Vec2::new(30.0, 30.0),
        );
        {
            let p = ui.painter();
            self.paint_pillow(p, jewel_rect, 11.0, pal, Some(pal.border_strong));
            // Ambient mood aura behind brand jewel orb
            p.circle_filled(
                jewel_rect.center(),
                9.5,
                with_alpha(pal.c1, if pal.light > 0.5 { 34 } else { 42 }),
            );
            draw_gradient_circle(p, jewel_rect.center(), 5.8, pal.c1, pal.c2);
            // Tiny top-left specular gleam on jewel orb
            p.circle_filled(
                jewel_rect.center() + Vec2::new(-1.8, -1.8),
                1.6,
                with_alpha(Color32::WHITE, if pal.light > 0.5 { 175 } else { 150 }),
            );
            p.text(
                Pos2::new(jewel_rect.right() + 10.0, rect.center().y),
                Align2::LEFT_CENTER,
                "Aether",
                font_semi(14.5),
                pal.text,
            );
        }

        // Optional subtle Auto-Updater pill next to brand when a newer GitHub Release exists (#7)
        let mut brand_right_bound = jewel_rect.right() + 74.0;
        if let Some(ref upd) = self.update_info.clone() {
            let lbl = if self.updating {
                t.update_busy.to_string()
            } else if let Some((ref msg, _)) = self.update_status {
                msg.clone()
            } else {
                format!("↑ v{}", upd.latest)
            };
            let upd_gal = ui.painter().layout_no_wrap(lbl, font_mono(10.5), pal.accent);
            let upd_w = (upd_gal.size().x + 16.0).min(130.0);
            let upd_rect = Rect::from_min_size(
                Pos2::new(jewel_rect.right() + 68.0, rect.center().y - 11.5),
                Vec2::new(upd_w, 23.0),
            );
            let upd_id = Id::new("topbar_update_pill");
            let upd_resp = ui.interact(upd_rect, upd_id, sense);
            let upd_resp = if interactive {
                upd_resp.on_hover_text(t.update_tip)
            } else {
                upd_resp
            };
            let uh = self.hover_t(upd_id, interactive && upd_resp.hovered() && !self.updating);
            if interactive && upd_resp.hovered() && !self.updating {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            p.rect_filled(
                upd_rect,
                CornerRadius::same(12),
                with_alpha(pal.accent, (18.0 + uh * 22.0) as u8),
            );
            p.rect_stroke(
                upd_rect,
                CornerRadius::same(12),
                st(1.0, with_alpha(pal.accent, (110.0 + uh * 80.0) as u8)),
                StrokeKind::Inside,
            );
            let draw_lbl = if self.updating {
                t.update_busy.to_string()
            } else if let Some((ref msg, _)) = self.update_status {
                msg.clone()
            } else {
                format!("↑ v{}", upd.latest)
            };
            let draw_gal = layout_single_line_ellipsis(
                p,
                &draw_lbl,
                font_mono(10.5),
                pal.accent,
                upd_w - 12.0,
            );
            p.galley(
                Pos2::new(
                    upd_rect.center().x - draw_gal.size().x * 0.5,
                    upd_rect.center().y - draw_gal.size().y * 0.5,
                ),
                draw_gal,
                pal.accent,
            );
            brand_right_bound = upd_rect.right() + 10.0;
            if interactive && upd_resp.clicked() && !self.updating {
                let c = ui.ctx().clone();
                self.trigger_apply_update(&c);
            }
        }

        // 2. Right Controls: Mood Picker + Theme Toggle + Nodes Pill
        let nodes_count_str = self.profiles.len().to_string();
        let (nodes_label_gal, nodes_cnt_gal, cnt_pill_w, nodes_w) = {
            let p = ui.painter();
            let lg = p.layout_no_wrap(t.nodes_pill.into(), font_semi(12.0), pal.text);
            let cg = p.layout_no_wrap(nodes_count_str, font_mono(11.0), pal.sub);
            let cw = (cg.size().x + 12.0).max(20.0);
            let nw = 13.0 + lg.size().x + 7.0 + cw + 9.0;
            (lg, cg, cw, nw)
        };
        let nodes_rect = Rect::from_min_size(
            Pos2::new(rect.right() - nodes_w, rect.center().y - 16.0),
            Vec2::new(nodes_w, 32.0),
        );
        let nodes_id = Id::new("open_drawer_btn");
        let nodes_resp = ui.interact(nodes_rect, nodes_id, sense);
        let nodes_h = self.hover_t(nodes_id, interactive && nodes_resp.hovered());
        if interactive && nodes_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        {
            let p = ui.painter();
            let bd = lerp_color(pal.border_strong, pal.accent, nodes_h * 0.85);
            self.paint_pillow(p, nodes_rect, 16.0, pal, Some(bd));
            if nodes_h > 0.01 {
                p.rect_filled(
                    nodes_rect,
                    CornerRadius::same(16),
                    with_alpha(pal.accent, (nodes_h * if pal.light > 0.5 { 18.0 } else { 20.0 }) as u8),
                );
            }
            p.galley(
                Pos2::new(
                    nodes_rect.left() + 13.0,
                    nodes_rect.center().y - nodes_label_gal.size().y * 0.5,
                ),
                nodes_label_gal,
                pal.text,
            );
            let cnt_rect = Rect::from_min_size(
                Pos2::new(
                    nodes_rect.right() - 9.0 - cnt_pill_w,
                    nodes_rect.center().y - 9.0,
                ),
                Vec2::new(cnt_pill_w, 18.0),
            );
            let cnt_bg = lerp_color(
                pal.well,
                with_alpha(pal.accent, if pal.light > 0.5 { 34 } else { 42 }),
                nodes_h,
            );
            p.rect_filled(cnt_rect, CornerRadius::same(9), cnt_bg);
            p.galley(
                Pos2::new(
                    cnt_rect.center().x - nodes_cnt_gal.size().x * 0.5,
                    cnt_rect.center().y - nodes_cnt_gal.size().y * 0.5,
                ),
                nodes_cnt_gal,
                lerp_color(pal.sub, pal.accent, nodes_h * 0.8),
            );
        }
        if interactive && nodes_resp.clicked() {
            self.drawer_open = true;
        }

        // Theme toggle circle button
        let theme_rect = Rect::from_min_size(
            Pos2::new(nodes_rect.left() - 7.0 - 32.0, rect.center().y - 16.0),
            Vec2::new(32.0, 32.0),
        );
        let theme_id = Id::new("theme_toggle");
        let theme_resp = ui.interact(theme_rect, theme_id, sense);
        let theme_resp = if interactive {
            theme_resp.on_hover_text(t.theme_tip)
        } else {
            theme_resp
        };
        let theme_h = self.hover_t(theme_id, interactive && theme_resp.hovered());
        if interactive && theme_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        {
            let p = ui.painter();
            self.paint_pillow(
                p,
                theme_rect,
                16.0,
                pal,
                Some(lerp_color(pal.border, pal.border_strong, theme_h)),
            );
            if theme_h > 0.01 {
                p.circle_filled(
                    theme_rect.center(),
                    15.0,
                    with_alpha(pal.text, (theme_h * 14.0) as u8),
                );
            }
            let icon_col = lerp_color(pal.sub, pal.text, theme_h);
            let tc = theme_rect.center();
            if self.theme == "dark" {
                p.circle_stroke(tc, 3.2, st(1.5, icon_col));
                for i in 0..8 {
                    let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                    let dir = Vec2::new(a.cos(), a.sin());
                    p.line_segment([tc + dir * 5.2, tc + dir * 6.9], st(1.4, icon_col));
                }
            } else {
                draw_crescent_moon(p, tc, 5.6, st(1.5, icon_col));
            }
        }
        if interactive && theme_resp.clicked() {
            self.theme = if self.theme == "dark" {
                "light".into()
            } else {
                "dark".into()
            };
            self.save_ui_prefs();
        }

        // Mood picker pill (4 diagonal-gradient jewel dots with smooth hover & double active ring)
        let mood_w = 90.0;
        let mood_rect = Rect::from_min_size(
            Pos2::new(theme_rect.left() - 7.0 - mood_w, rect.center().y - 14.0),
            Vec2::new(mood_w, 28.0),
        );
        self.paint_pillow(ui.painter(), mood_rect, 14.0, pal, None);
        for (idx, mid) in MOOD_IDS.iter().enumerate() {
            let cx = mood_rect.left() + 15.5 + (idx as f32) * 19.6;
            let cy = mood_rect.center().y;
            let dot_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(17.5));
            let dot_id = Id::new(("mood_dot", idx));
            let resp = ui.interact(dot_rect, dot_id, sense);
            let resp = if interactive {
                resp.on_hover_text(t.mood_names[idx])
            } else {
                resp
            };
            let dh = self.hover_t(dot_id, interactive && resp.hovered());
            if interactive && resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let active = self.mood == *mid;
            let md = mood_def(mid);
            let r = if active {
                6.2
            } else {
                5.2 + dh * 0.9
            };
            let alpha = if active {
                255
            } else {
                (178.0 + dh * 77.0) as u8
            };
            let p = ui.painter();
            let pos = Pos2::new(cx, cy);
            if active {
                p.circle_stroke(pos, r + 2.5, st(1.5, with_alpha(pal.text, 220)));
            } else if dh > 0.05 {
                p.circle_stroke(pos, r + 2.1, st(1.1, with_alpha(pal.text, (dh * 95.0) as u8)));
            }
            draw_gradient_circle(
                p,
                pos,
                r,
                rgb_to_color32(md.c1, alpha),
                rgb_to_color32(md.c2, alpha),
            );
            // Tiny glass gleam dot on jewel
            p.circle_filled(
                pos + Vec2::new(-r * 0.30, -r * 0.30),
                1.2,
                with_alpha(Color32::WHITE, if active { 150 } else { (80.0 + dh * 65.0) as u8 }),
            );
            if interactive && resp.clicked() {
                self.mood = (*mid).to_string();
                self.save_ui_prefs();
            }
        }

        // 3. Center Dynamic Context Pill — TRUE WINDOW CENTER aligned above Pebble!
        let ap = self.active_profile();
        let mitm = self.network.as_ref().map(|n| n.mitm).unwrap_or(false);
        let is_enc = ap.map(|x| x.meta.encrypted).unwrap_or(false);
        let is_real = ap.map(|x| x.meta.net == "reality").unwrap_or(false);
        let (priv_text, is_warn, is_safe) = if self.busy {
            let txt = if self.connecting_note.is_empty() {
                t.busy.to_string()
            } else {
                self.connecting_note.clone()
            };
            (txt, false, false)
        } else if mitm {
            (
                if is_enc {
                    t.priv_e2e_mitm.into()
                } else {
                    t.priv_mitm_warn.into()
                },
                !is_enc,
                is_enc,
            )
        } else if self.running {
            let txt = if is_real {
                t.priv_direct
            } else if is_enc {
                t.priv_e2e
            } else {
                t.priv_tls
            };
            (txt.into(), false, true)
        } else {
            (t.priv_ready.into(), false, false)
        };

        let left_bound = brand_right_bound;
        let right_bound = mood_rect.left() - 12.0;
        let avail_w = (right_bound - left_bound).max(120.0);

        let (timer_gal, mitm_gal, priv_gal, pill_w) = {
            let p = ui.painter();
            let tg = if self.running {
                Some(p.layout_no_wrap(
                    fmt_duration(self.running, self.connected_at),
                    font_mono(11.5),
                    pal.text,
                ))
            } else {
                None
            };
            let mitm_btn_label = if self.mitm_expanded {
                t.mitm_hide
            } else {
                t.mitm_details
            };
            let mg = if mitm {
                Some(p.layout_no_wrap(mitm_btn_label.into(), font_semi(10.5), pal.text))
            } else {
                None
            };
            let extra_w = tg.as_ref().map(|g| 16.0 + g.size().x).unwrap_or(0.0)
                + mg.as_ref().map(|g| 22.0 + g.size().x).unwrap_or(0.0);
            let max_priv_w = (avail_w - 40.0 - extra_w).max(60.0);
            let pg = layout_single_line_ellipsis(p, &priv_text, font_reg(12.0), pal.sub, max_priv_w);
            let pw = (14.0 + 14.0 + pg.size().x + extra_w + 14.0).min(avail_w);
            (tg, mg, pg, pw)
        };

        let min_cx = left_bound + pill_w * 0.5;
        let max_cx = (right_bound - pill_w * 0.5).max(min_cx);
        let center_x = rect.center().x.clamp(min_cx, max_cx);

        let pill_rect = Rect::from_center_size(
            Pos2::new(center_x, rect.center().y),
            Vec2::new(pill_w, 29.0),
        );
        let pill_border = if is_warn {
            Some(pal.warn_border)
        } else if is_safe {
            Some(lerp_color(pal.border_strong, pal.accent, 0.25))
        } else {
            None
        };

        let mut x = pill_rect.left() + 14.0;
        {
            let p = ui.painter();
            self.paint_pillow(p, pill_rect, 14.5, pal, pill_border);

            let dot_col = if is_warn {
                pal.warn
            } else if self.running {
                pal.accent
            } else if self.busy {
                pal.c2
            } else {
                pal.muted
            };
            let dot_pos = Pos2::new(x + 3.5, pill_rect.center().y);
            if self.running && !is_warn {
                let pulse = 0.5 + 0.5 * (self.pebble_time * 2.4).sin();
                p.circle_filled(
                    dot_pos,
                    6.0 + pulse * 1.8,
                    with_alpha(pal.accent, (32.0 + pulse * 36.0) as u8),
                );
            } else if self.busy {
                let pulse = 0.5 + 0.5 * (self.pebble_time * 5.2).sin();
                p.circle_filled(
                    dot_pos,
                    5.5 + pulse * 2.2,
                    with_alpha(pal.c2, (40.0 + pulse * 50.0) as u8),
                );
            }
            p.circle_filled(dot_pos, 3.4, dot_col);
            x += 14.0;

            p.galley(
                Pos2::new(x, pill_rect.center().y - priv_gal.size().y * 0.5),
                priv_gal.clone(),
                if self.running { lerp_color(pal.sub, pal.text, 0.28) } else { pal.sub },
            );
            x += priv_gal.size().x;

            if let Some(tg) = timer_gal {
                x += 7.0;
                p.text(
                    Pos2::new(x, pill_rect.center().y),
                    Align2::LEFT_CENTER,
                    "·",
                    font_reg(12.0),
                    pal.border_strong,
                );
                x += 9.0;
                p.galley(
                    Pos2::new(x, pill_rect.center().y - tg.size().y * 0.5),
                    tg.clone(),
                    pal.text,
                );
                x += tg.size().x;
            }
        }

        if let Some(mg) = mitm_gal {
            x += 8.0;
            let bw = mg.size().x + 14.0;
            let brect = Rect::from_min_size(
                Pos2::new(x, pill_rect.center().y - 9.5),
                Vec2::new(bw, 19.0),
            );
            let bid = Id::new("mitm_toggle_btn");
            let bresp = ui.interact(brect, bid, sense);
            let bh = self.hover_t(bid, interactive && bresp.hovered());
            if interactive && bresp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            p.rect_filled(
                brect,
                CornerRadius::same(10),
                lerp_color(pal.well, pal.well_hover, bh),
            );
            p.rect_stroke(
                brect,
                CornerRadius::same(10),
                st(1.0, lerp_color(pal.border_strong, pal.accent, bh * 0.5)),
                StrokeKind::Inside,
            );
            p.galley(
                Pos2::new(
                    brect.center().x - mg.size().x * 0.5,
                    brect.center().y - mg.size().y * 0.5,
                ),
                mg,
                pal.text,
            );
            if interactive && bresp.clicked() {
                self.mitm_expanded = !self.mitm_expanded;
            }
        }
    }

    fn draw_notices(&mut self, ui: &mut Ui, width: f32, pal: &Palette) {
        let t = strings(&self.locale);

        // Expandable MEB / SSL Inspection Notice
        if let Some(net) = self.network.clone() {
            if net.mitm && self.mitm_expanded {
                let is_enc = self
                    .active_profile()
                    .map(|p| p.meta.encrypted)
                    .unwrap_or(false);
                let has_xh = self.profiles.iter().any(|x| x.meta.net == "xhttp");
                let has_pins = !net.pins.is_empty();
                let desc = mitm_desc(&self.locale, &net.issuer, is_enc, has_pins);

                egui::Frame::NONE
                    .fill(pal.pillow_bg)
                    .stroke(st(
                        1.0,
                        if is_enc { pal.border_strong } else { pal.warn_border },
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width((width - 28.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(t.mitm_title)
                                            .font(font_semi(12.0))
                                            .color(pal.text),
                                    );
                                    if !net.issuer.is_empty() {
                                        ui.label(
                                            RichText::new(format!("· {}", net.issuer))
                                                .font(font_mono(11.0))
                                                .color(pal.muted),
                                        );
                                    }
                                });
                                ui.label(RichText::new(desc).font(font_reg(11.5)).color(pal.sub));
                            });
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                if has_pins {
                                    let lbl = if self.pins_copied_until.is_some() {
                                        t.copied
                                    } else {
                                        t.copy_pins
                                    };
                                    if pill_btn(ui, lbl, pal.well, pal.text, Some(pal.border_strong)).clicked() {
                                        self.copy_text(ui.ctx(), net.pins.join("\n"));
                                        self.pins_copied_until =
                                            Some(Instant::now() + Duration::from_millis(1400));
                                    }
                                }
                                if !is_enc && has_xh {
                                    if pill_btn(ui, t.switch_xh, pal.accent, pal.on_accent, None).clicked() && !self.busy {
                                        self.selected_proto = "xh".into();
                                        self.save_ui_prefs();
                                        if self.running {
                                            if let Some(p) = self.selected_profile().cloned() {
                                                let ctx = ui.ctx().clone();
                                                self.start_connect(&ctx, p.id, "xh".into());
                                            }
                                        }
                                    }
                                }
                            });
                        });
                        if has_pins {
                            ui.add_space(6.0);
                            egui::Frame::NONE
                                .fill(pal.well)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(net.pins.join("\n"))
                                            .font(font_mono(10.5))
                                            .color(pal.sub),
                                    );
                                });
                        }
                    });
                ui.add_space(6.0);
            }
        }

        // Error Banner (elevated frosted coral glass pill)
        if !self.error_text.is_empty() {
            let err_copy = self.error_text.clone();
            let need_admin = self.error_need_admin;
            let err_shadow = Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 14 } else { 54 }),
            };
            egui::Frame::NONE
                .fill(pal.err_bg)
                .stroke(st(1.0, pal.err_border))
                .corner_radius(CornerRadius::same(14))
                .shadow(err_shadow)
                .inner_margin(egui::Margin::symmetric(14, 7))
                .show(ui, |ui| {
                    ui.set_width((width - 28.0).max(200.0));
                    ui.horizontal(|ui| {
                        let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        ui.painter()
                            .circle_filled(dot_r.center(), 6.0, with_alpha(pal.err, 52));
                        ui.painter().circle_filled(dot_r.center(), 3.3, pal.err);
                        ui.label(
                            RichText::new(err_copy)
                                .font(font_reg(12.0))
                                .color(pal.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_x_btn(ui, Id::new("err_close_x"), pal, t.close_tip).clicked() {
                                self.clear_error();
                            }
                            if need_admin
                                && pill_btn(ui, t.elevate, pal.accent, pal.on_accent, None)
                                    .clicked()
                            {
                                if !self.mgr.relaunch_admin() {
                                    self.set_error(t.admin_denied);
                                }
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn draw_pebble_and_hero(&mut self, ui: &mut Ui, stage_rect: Rect, pal: &Palette) {
        let t = strings(&self.locale);
        let cx = stage_rect.center().x;
        let interactive = !self.drawer_open;
        let sense = if interactive { Sense::click() } else { Sense::hover() };

        // 1. Living Organic Morphing Pebble (280x280 GPU SDF Shader + Crisp Vector Emblem)
        let pebble_box = Rect::from_center_size(
            Pos2::new(
                cx + self.pebble_x.value,
                stage_rect.top() + 86.0 + self.pebble_y.value,
            ),
            Vec2::splat(280.0),
        );
        let hit_rect = Rect::from_center_size(pebble_box.center(), Vec2::splat(154.0));
        let resp = ui.interact(hit_rect, Id::new("solstice_pebble"), sense);

        let hovered = interactive && resp.hovered();
        let pressed = interactive && resp.is_pointer_button_down_on();
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let target_scale = if pressed {
            0.94
        } else if hovered {
            1.028
        } else {
            1.0
        };
        self.pebble_scale.set_target(target_scale);
        self.smooth_hover = exp_smooth(
            self.smooth_hover,
            if hovered { 1.0 } else { 0.0 },
            14.0,
            self.last_dt,
        );

        let p = ui.painter();
        if let Some(ref shaders) = self.shaders {
            let shaders = shaders.clone();
            let uniforms = PebbleUniforms {
                time: self.pebble_time,
                c1: pal.c1_rgb,
                c2: pal.c2_rgb,
                accent: pal.accent_rgb,
                is_light: pal.light,
                up: self.smooth_up,
                busy: self.smooth_busy,
                hover: self.smooth_hover,
                scale: self.pebble_scale.value,
            };
            let cb = egui_glow::CallbackFn::new(move |_info, glow_painter| {
                if let Ok(s) = shaders.lock() {
                    s.paint_pebble(glow_painter.gl(), &uniforms);
                }
            });
            p.add(PaintCallback {
                rect: pebble_box,
                callback: Arc::new(cb),
            });
        } else {
            p.circle_filled(
                pebble_box.center(),
                74.0 * self.pebble_scale.value,
                pal.pillow_bg,
            );
        }

        // Crisp Anti-Aliased Solstice Triple-Arc Emblem inside Pebble (animated when busy, luminous when connected!)
        {
            let p = ui.painter();
            let pc = pebble_box.center();
            let s = self.pebble_scale.value;
            let emblem_center = pc + Vec2::new(0.0, -25.0 * s);
            let emblem_col = lerp_color(pal.text, pal.accent, self.smooth_up);
            let outer_alpha = (145.0 + 110.0 * self.smooth_up.max(self.smooth_hover * 0.45)) as u8;
            let inner_alpha = (95.0 + 145.0 * self.smooth_up.max(self.smooth_hover * 0.35)) as u8;
            let busy_rot_outer = self.pebble_time * 2.1 * self.smooth_busy;
            let busy_rot_inner = -self.pebble_time * 3.1 * self.smooth_busy;
            draw_rounded_arc(
                p,
                emblem_center,
                12.0 * s,
                busy_rot_outer,
                std::f32::consts::TAU * 0.75,
                32,
                1.8,
                with_alpha(emblem_col, outer_alpha),
            );
            draw_rounded_arc(
                p,
                emblem_center,
                6.9 * s,
                busy_rot_inner,
                std::f32::consts::TAU * 0.75,
                24,
                1.65,
                with_alpha(emblem_col, inner_alpha),
            );
            if self.smooth_up > 0.02 || self.smooth_busy > 0.02 {
                let glow_k = self.smooth_up.max(self.smooth_busy * 0.8);
                let pulse = 0.78 + 0.22 * (self.pebble_time * 2.6).sin();
                p.circle_filled(
                    emblem_center,
                    6.8 * s * pulse,
                    with_alpha(pal.accent, (48.0 * glow_k) as u8),
                );
            }
            p.circle_filled(
                emblem_center,
                2.6 * s,
                lerp_color(
                    pal.muted,
                    pal.accent,
                    self.smooth_up.max(self.smooth_busy * 0.85),
                ),
            );

            let status_word = if self.busy {
                t.busy
            } else if self.running {
                t.up
            } else {
                t.go
            };
            let sub_word = if self.busy {
                t.touch_cancel
            } else if self.running {
                t.touch_stop
            } else {
                t.touch_connect
            };
            p.text(
                pc + Vec2::new(0.0, 7.5 * s),
                Align2::CENTER_CENTER,
                status_word,
                font_semi(14.5),
                pal.text,
            );
            p.text(
                pc + Vec2::new(0.0, 25.5 * s),
                Align2::CENTER_CENTER,
                sub_word,
                font_reg(10.5),
                lerp_color(pal.sub, pal.text, self.smooth_up * 0.18),
            );
        }

        if interactive && resp.clicked() {
            let ctx = ui.ctx().clone();
            self.trigger_toggle(&ctx);
        }

        // 2. Hero Node Title & Live IP / Latency Quality Pills
        let title_y = stage_rect.top() + 188.0;
        let node_name = self
            .active_profile()
            .map(|x| x.name.as_str())
            .unwrap_or(t.pick);
        let hero_max_w = (stage_rect.width() - 32.0).max(200.0);
        let name_gal = layout_single_line_ellipsis(
            ui.painter(),
            node_name,
            font_light(22.0),
            pal.text,
            hero_max_w,
        );
        ui.painter().galley(
            Pos2::new(cx - name_gal.size().x * 0.5, title_y - name_gal.size().y * 0.5),
            name_gal,
            pal.text,
        );

        let pills_y = title_y + 28.0;
        let show_live_meta = self.running && !self.exit_ip.is_empty();
        if show_live_meta {
            let copied = self.ip_copied_until.is_some();
            let ip_txt = if copied {
                t.copied.to_string()
            } else if let Some(ref geo) = self.exit_geo {
                let loc = match (geo.country_code.is_empty(), geo.city.is_empty()) {
                    (false, false) => format!("{} {} · ", geo.country_code, geo.city),
                    (false, true) => format!("{} · ", geo.country_code),
                    (true, false) => format!("{} · ", geo.city),
                    (true, true) => String::new(),
                };
                format!("{loc}{}", self.exit_ip)
            } else {
                self.exit_ip.clone()
            };
            let (ip_gal, ip_w, ping_gal, ping_w) = {
                let p = ui.painter();
                let ig = p.layout_no_wrap(
                    ip_txt,
                    font_mono(11.5),
                    if copied { pal.accent } else { pal.text },
                );
                let iw = 12.0 + 10.0 + ig.size().x + if copied { 12.0 } else { 22.0 };
                let pg = if self.latency_ms > 0 {
                    Some(p.layout_no_wrap(
                        format!("{} ms", self.latency_ms),
                        font_mono(11.5),
                        pal.text,
                    ))
                } else {
                    None
                };
                let pw = pg.as_ref().map(|g| 12.0 + 11.0 + g.size().x + 12.0).unwrap_or(0.0);
                (ig, iw, pg, pw)
            };
            let total_w = ip_w + if ping_w > 0.0 { 8.0 + ping_w } else { 0.0 };
            let start_x = cx - total_w * 0.5;

            let ip_rect = Rect::from_min_size(
                Pos2::new(start_x, pills_y - 12.5),
                Vec2::new(ip_w, 25.0),
            );
            let ip_id = Id::new("exit_ip_pill");
            let ip_resp = ui.interact(ip_rect, ip_id, sense);
            let ip_resp = if interactive {
                ip_resp.on_hover_text(t.ip_copy_tip)
            } else {
                ip_resp
            };
            let ip_h = self.hover_t(ip_id, interactive && ip_resp.hovered());
            if interactive && ip_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = ui.painter();
                let ip_bd = if copied {
                    pal.accent
                } else {
                    lerp_color(pal.border_strong, pal.accent, ip_h)
                };
                self.paint_pillow(p, ip_rect, 12.5, pal, Some(ip_bd));
                if ip_h > 0.01 {
                    p.rect_filled(
                        ip_rect,
                        CornerRadius::same(13),
                        with_alpha(pal.accent, (ip_h * 18.0) as u8),
                    );
                }
                let dot_c = Pos2::new(ip_rect.left() + 13.0, ip_rect.center().y);
                p.circle_filled(dot_c, 5.5, with_alpha(pal.accent, 45));
                p.circle_filled(dot_c, 3.0, pal.accent);
                p.galley(
                    Pos2::new(
                        ip_rect.left() + 23.0,
                        ip_rect.center().y - ip_gal.size().y * 0.5,
                    ),
                    ip_gal,
                    if copied { pal.accent } else { pal.text },
                );
                if !copied {
                    let glyph_col = lerp_color(pal.muted, pal.accent, ip_h);
                    draw_copy_glyph(
                        p,
                        Pos2::new(ip_rect.right() - 12.5, ip_rect.center().y),
                        glyph_col,
                    );
                }
            }
            if interactive && ip_resp.clicked() {
                self.copy_text(ui.ctx(), self.exit_ip.clone());
                self.ip_copied_until = Some(Instant::now() + Duration::from_millis(1400));
            }

            if let Some(pg) = ping_gal {
                let ping_rect = Rect::from_min_size(
                    Pos2::new(ip_rect.right() + 8.0, pills_y - 12.5),
                    Vec2::new(ping_w, 25.0),
                );
                let lat_col = if self.latency_ms < 75 {
                    pal.ok
                } else if self.latency_ms < 160 {
                    pal.warn
                } else {
                    pal.err
                };
                let p = ui.painter();
                self.paint_pillow(p, ping_rect, 12.5, pal, Some(pal.border_strong));
                let ldot = Pos2::new(ping_rect.left() + 13.0, ping_rect.center().y);
                p.circle_filled(ldot, 5.2, with_alpha(lat_col, 48));
                p.circle_filled(ldot, 2.8, lat_col);
                p.galley(
                    Pos2::new(
                        ping_rect.left() + 23.0,
                        ping_rect.center().y - pg.size().y * 0.5,
                    ),
                    pg,
                    pal.text,
                );
            }
        } else if self.profiles.is_empty() {
            let cta_gal =
                ui.painter()
                    .layout_no_wrap(t.empty_cta.into(), font_semi(12.0), pal.on_accent);
            let cta_rect = Rect::from_center_size(
                Pos2::new(cx, pills_y + 2.0),
                Vec2::new(cta_gal.size().x + 32.0, 29.0),
            );
            let cta_resp = ui.interact(cta_rect, Id::new("empty_cta_btn"), sense);
            if interactive && cta_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            self.paint_accent_pill(p, cta_rect, 14.5, pal);
            p.galley(
                Pos2::new(
                    cta_rect.center().x - cta_gal.size().x * 0.5,
                    cta_rect.center().y - cta_gal.size().y * 0.5,
                ),
                cta_gal,
                pal.on_accent,
            );
            if interactive && cta_resp.clicked() {
                self.drawer_open = true;
                self.import_open = true;
            }
        } else {
            let hint = if self.busy {
                if self.connecting_note.is_empty() {
                    t.busy
                } else {
                    self.connecting_note.as_str()
                }
            } else if cfg!(target_os = "linux") && !self.tun_mode {
                t.proxy_linux_hint
            } else {
                t.proto_desc[proto_index(&self.selected_proto)]
            };
            let hint_col = lerp_color(pal.sub, pal.text, if pal.light > 0.5 { 0.12 } else { 0.22 });
            let hint_gal = layout_single_line_ellipsis(
                ui.painter(),
                hint,
                font_reg(12.0),
                hint_col,
                hero_max_w,
            );
            ui.painter().galley(
                Pos2::new(cx - hint_gal.size().x * 0.5, pills_y - hint_gal.size().y * 0.5),
                hint_gal,
                hint_col,
            );
        }

        // 3. Live Speed Telemetry Pillow + Retina Dual-Curve Sparkline
        let sp_w = stage_rect.width().min(648.0);
        let sp_rect = Rect::from_center_size(
            Pos2::new(cx, (pills_y + 57.0).min(stage_rect.bottom() - 36.0)),
            Vec2::new(sp_w, 68.0),
        );
        let p = ui.painter();
        self.paint_pillow(
            p,
            sp_rect,
            20.0,
            pal,
            Some(if self.running {
                lerp_color(pal.border_strong, pal.accent, 0.18)
            } else {
                pal.border
            }),
        );

        let dim_text = if self.running { pal.text } else { pal.muted };
        // Left: Download
        let lx = sp_rect.left() + 18.0;
        let down_dot = Pos2::new(lx + 3.0, sp_rect.top() + 16.5);
        if self.running {
            p.circle_filled(down_dot, 5.5, with_alpha(pal.c1, 52));
        }
        p.circle_filled(down_dot, 3.0, pal.c1);
        p.text(
            Pos2::new(lx + 11.0, sp_rect.top() + 16.5),
            Align2::LEFT_CENTER,
            t.down_label,
            font_mono(10.0),
            pal.muted,
        );
        p.text(
            Pos2::new(lx, sp_rect.center().y + 2.0),
            Align2::LEFT_CENTER,
            fmt_speed(self.running, self.down_bps),
            font_semi(15.5),
            dim_text,
        );
        let down_sub = if self.running {
            format!("{}: {}", t.session_prefix, fmt_session_bytes(self.total_down))
        } else {
            t.standby.into()
        };
        p.text(
            Pos2::new(lx, sp_rect.bottom() - 13.5),
            Align2::LEFT_CENTER,
            down_sub,
            font_mono(10.0),
            pal.muted,
        );

        // Right: Upload
        let rx = sp_rect.right() - 18.0;
        let up_dot = Pos2::new(rx - 3.0, sp_rect.top() + 16.5);
        if self.running {
            p.circle_filled(up_dot, 5.5, with_alpha(pal.c2, 52));
        }
        p.circle_filled(up_dot, 3.0, pal.c2);
        p.text(
            Pos2::new(rx - 11.0, sp_rect.top() + 16.5),
            Align2::RIGHT_CENTER,
            t.up_label,
            font_mono(10.0),
            pal.muted,
        );
        p.text(
            Pos2::new(rx, sp_rect.center().y + 2.0),
            Align2::RIGHT_CENTER,
            fmt_speed(self.running, self.up_bps),
            font_semi(15.5),
            dim_text,
        );
        let up_sub = if self.running {
            format!("{}: {}", t.session_prefix, fmt_session_bytes(self.total_up))
        } else {
            "—".into()
        };
        p.text(
            Pos2::new(rx, sp_rect.bottom() - 13.5),
            Align2::RIGHT_CENTER,
            up_sub,
            font_mono(10.0),
            pal.muted,
        );

        // Subtle vertical architectural hairlines flanking the sparkline
        let sep_col = with_alpha(pal.border, if pal.light > 0.5 { 20 } else { 18 });
        let chart_left = sp_rect.left() + 148.0;
        let chart_right = sp_rect.right() - 148.0;
        if chart_right - chart_left > 34.0 {
            p.line_segment(
                [
                    Pos2::new(chart_left - 12.0, sp_rect.top() + 14.0),
                    Pos2::new(chart_left - 12.0, sp_rect.bottom() - 14.0),
                ],
                st(1.0, sep_col),
            );
            p.line_segment(
                [
                    Pos2::new(chart_right + 12.0, sp_rect.top() + 14.0),
                    Pos2::new(chart_right + 12.0, sp_rect.bottom() - 14.0),
                ],
                st(1.0, sep_col),
            );
            let chart_rect = Rect::from_min_max(
                Pos2::new(chart_left, sp_rect.top() + 11.0),
                Pos2::new(chart_right, sp_rect.bottom() - 11.0),
            );
            self.draw_sparkline(p, chart_rect, pal);
        }
    }

    fn draw_sparkline(&self, painter: &egui::Painter, rect: Rect, pal: &Palette) {
        draw_sparkline(
            painter,
            rect,
            pal,
            self.running,
            self.pebble_time,
            &self.hist_down,
            &self.hist_up,
        );
    }

    fn draw_bottom_dock(&mut self, ui: &mut Ui, dock_rect: Rect, pal: &Palette) {
        let t = strings(&self.locale);
        let interactive = !self.drawer_open;
        let sense = if interactive { Sense::click() } else { Sense::hover() };

        // 1. 6-Protocol Liquid Spring Ribbon
        let ribbon_rect = Rect::from_min_size(dock_rect.min, Vec2::new(dock_rect.width(), 50.0));
        self.paint_pillow(ui.painter(), ribbon_rect, 19.0, pal, Some(pal.border_strong));

        let inner = ribbon_rect.shrink(5.0);
        let col_w = inner.width() / 6.0;
        let slider_x = inner.left() + self.proto_spring.value * col_w;
        let slider_rect = Rect::from_min_size(
            Pos2::new(slider_x, inner.top()),
            Vec2::new(col_w, inner.height()),
        );

        // Subtle vertical dividers between inactive tabs (gracefully fade near sliding active pill)
        {
            let p = ui.painter();
            for i in 1..6 {
                let dx = inner.left() + i as f32 * col_w;
                let dist_to_slider = ((self.proto_spring.value + 0.5) - i as f32).abs();
                let vis = ((dist_to_slider - 0.55) / 0.45).clamp(0.0, 1.0);
                if vis > 0.02 {
                    let a = ((if pal.light > 0.5 { 22.0 } else { 18.0 }) * vis) as u8;
                    p.line_segment(
                        [
                            Pos2::new(dx, inner.top() + 9.0),
                            Pos2::new(dx, inner.bottom() - 9.0),
                        ],
                        st(1.0, with_alpha(pal.text, a)),
                    );
                }
            }
        }

        // First pass: register interactions & draw smooth hover capsules underneath active slider
        let mut clicked_proto: Option<String> = None;
        let mut tab_hovers = [0.0_f32; 6];
        for (i, proto) in PROTO_ORDER.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(inner.left() + i as f32 * col_w, inner.top()),
                Vec2::new(col_w, inner.height()),
            );
            let tid = Id::new(("proto_tab", i));
            let resp = ui.interact(cell, tid, sense);
            let h = self.hover_t(tid, interactive && resp.hovered());
            tab_hovers[i] = h;
            if interactive && resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let prox = (1.0 - (self.proto_spring.value - i as f32).abs()).clamp(0.0, 1.0);
            if h > 0.01 && prox < 0.85 {
                let hover_a = (h * (1.0 - prox) * if pal.light > 0.5 { 18.0 } else { 18.0 }) as u8;
                ui.painter().rect_filled(
                    cell.shrink(1.0),
                    CornerRadius::same(12),
                    with_alpha(pal.text, hover_a),
                );
            }
            if interactive && resp.clicked() && self.selected_proto != *proto {
                clicked_proto = Some((*proto).to_string());
            }
        }

        // Sculpted glowing active protocol lozenge
        self.paint_accent_pill(ui.painter(), slider_rect, 13.0, pal);

        // Second pass: crisp typography on top of lozenge
        {
            let p = ui.painter();
            for i in 0..6 {
                let cell = Rect::from_min_size(
                    Pos2::new(inner.left() + i as f32 * col_w, inner.top()),
                    Vec2::new(col_w, inner.height()),
                );
                let prox = (1.0 - (self.proto_spring.value - i as f32).abs()).clamp(0.0, 1.0);
                let h = tab_hovers[i];
                let idle_name = lerp_color(pal.sub, pal.text, 0.65 + h * 0.35);
                let idle_tag = lerp_color(pal.muted, pal.sub, h * 0.7);
                let name_col = lerp_color(idle_name, pal.on_accent, prox);
                let tag_col = lerp_color(idle_tag, with_alpha(pal.on_accent, 220), prox);
                p.text(
                    Pos2::new(cell.center().x, cell.center().y - 6.5),
                    Align2::CENTER_CENTER,
                    t.proto_short[i],
                    font_semi(12.0),
                    name_col,
                );
                p.text(
                    Pos2::new(cell.center().x, cell.center().y + 8.0),
                    Align2::CENTER_CENTER,
                    t.proto_tag[i],
                    font_mono(9.8),
                    tag_col,
                );
            }
        }

        if let Some(new_proto) = clicked_proto {
            if !self.busy {
                self.selected_proto = new_proto;
                self.save_ui_prefs();
                if self.running {
                    if let Some(prof) = self.selected_profile().cloned() {
                        let ctx = ui.ctx().clone();
                        let pr = self.selected_proto.clone();
                        self.start_connect(&ctx, prof.id, pr);
                    }
                }
            }
        }

        // 2. Utility Row (TUN/Proxy Spring Switch + Assistant Pills + Quota Pill)
        let row_y = ribbon_rect.bottom() + 9.0;
        let row_h = 34.0;
        let mut cur_x = dock_rect.left();

        // TUN / Proxy switch
        let sw_w = 238.0;
        let sw_rect = Rect::from_min_size(Pos2::new(cur_x, row_y), Vec2::new(sw_w, row_h));
        self.paint_pillow(ui.painter(), sw_rect, 17.0, pal, Some(pal.border_strong));
        let sw_inner = sw_rect.shrink(3.0);
        let half_w = sw_inner.width() * 0.5;
        let sw_slider = Rect::from_min_size(
            Pos2::new(sw_inner.left() + self.mode_spring.value * half_w, sw_inner.top()),
            Vec2::new(half_w, sw_inner.height()),
        );

        let tun_cell = Rect::from_min_size(sw_inner.min, Vec2::new(half_w, sw_inner.height()));
        let proxy_cell = Rect::from_min_size(
            Pos2::new(sw_inner.left() + half_w, sw_inner.top()),
            Vec2::new(half_w, sw_inner.height()),
        );
        let tun_id = Id::new("mode_tun_btn");
        let proxy_id = Id::new("mode_proxy_btn");
        let tun_resp = ui.interact(tun_cell, tun_id, sense);
        let proxy_resp = ui.interact(proxy_cell, proxy_id, sense);
        let tun_h = self.hover_t(tun_id, interactive && tun_resp.hovered());
        let proxy_h = self.hover_t(proxy_id, interactive && proxy_resp.hovered());
        if interactive && (tun_resp.hovered() || proxy_resp.hovered()) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        {
            let p = ui.painter();
            let tun_prox = (1.0 - self.mode_spring.value).clamp(0.0, 1.0);
            let proxy_prox = self.mode_spring.value.clamp(0.0, 1.0);
            if tun_h > 0.01 && tun_prox < 0.8 {
                p.rect_filled(
                    tun_cell,
                    CornerRadius::same(14),
                    with_alpha(pal.text, (tun_h * (1.0 - tun_prox) * 16.0) as u8),
                );
            }
            if proxy_h > 0.01 && proxy_prox < 0.8 {
                p.rect_filled(
                    proxy_cell,
                    CornerRadius::same(14),
                    with_alpha(pal.text, (proxy_h * (1.0 - proxy_prox) * 16.0) as u8),
                );
            }
            self.paint_accent_pill(p, sw_slider, 14.0, pal);
            let tun_col = lerp_color(lerp_color(pal.sub, pal.text, tun_h), pal.on_accent, tun_prox);
            let proxy_col =
                lerp_color(lerp_color(pal.sub, pal.text, proxy_h), pal.on_accent, proxy_prox);
            p.text(tun_cell.center(), Align2::CENTER_CENTER, t.tun_btn, font_semi(11.5), tun_col);
            p.text(
                proxy_cell.center(),
                Align2::CENTER_CENTER,
                t.proxy_btn,
                font_semi(11.5),
                proxy_col,
            );
        }
        if interactive && tun_resp.clicked() {
            let ctx = ui.ctx().clone();
            self.trigger_set_tun(&ctx, true);
        }
        if interactive && proxy_resp.clicked() {
            let ctx = ui.ctx().clone();
            self.trigger_set_tun(&ctx, false);
        }
        cur_x = sw_rect.right() + 8.0;

        // Contextual: Passwordless TUN installer (Linux)
        if self.can_install_tun_service && !self.tun_passwordless {
            let lbl = if self.installing_tun {
                t.setup_tun_busy
            } else {
                t.setup_tun
            };
            let gal = ui.painter().layout_no_wrap(lbl.into(), font_semi(11.5), pal.text);
            let r = Rect::from_min_size(Pos2::new(cur_x, row_y), Vec2::new(gal.size().x + 26.0, row_h));
            let sid = Id::new("setup_tun_btn");
            let resp = ui.interact(r, sid, sense);
            let sh = self.hover_t(sid, interactive && resp.hovered() && !self.installing_tun);
            if interactive && resp.hovered() && !self.installing_tun {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = ui.painter();
                self.paint_pillow(
                    p,
                    r,
                    17.0,
                    pal,
                    Some(lerp_color(pal.border_strong, pal.accent, sh)),
                );
                if sh > 0.01 {
                    p.rect_filled(
                        r,
                        CornerRadius::same(17),
                        with_alpha(pal.accent, (sh * 22.0) as u8),
                    );
                }
                p.galley(
                    Pos2::new(r.center().x - gal.size().x * 0.5, r.center().y - gal.size().y * 0.5),
                    gal,
                    pal.text,
                );
            }
            if interactive && resp.clicked() && !self.installing_tun {
                let ctx = ui.ctx().clone();
                self.trigger_install_tun(&ctx);
            }
            cur_x = r.right() + 8.0;
        }

        // Contextual: Launch Isolated Browser (only when proxy tunnel is actually running)
        let show_browser = !self.tun_mode && self.running;
        if show_browser {
            let lbl = self
                .browser_feedback
                .as_ref()
                .map(|(s, _)| s.as_str())
                .unwrap_or(t.browser);
            let gal = ui.painter().layout_no_wrap(lbl.into(), font_semi(11.5), pal.accent);
            let r = Rect::from_min_size(Pos2::new(cur_x, row_y), Vec2::new(gal.size().x + 26.0, row_h));
            let bid = Id::new("launch_browser_btn");
            let resp = ui.interact(r, bid, sense);
            let bh = self.hover_t(bid, interactive && resp.hovered());
            if interactive && resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = ui.painter();
                self.paint_pillow(
                    p,
                    r,
                    17.0,
                    pal,
                    Some(with_alpha(pal.accent, (165.0 + bh * 90.0) as u8)),
                );
                p.rect_filled(
                    r,
                    CornerRadius::same(17),
                    with_alpha(pal.accent, (14.0 + bh * 26.0) as u8),
                );
                p.galley(
                    Pos2::new(r.center().x - gal.size().x * 0.5, r.center().y - gal.size().y * 0.5),
                    gal,
                    pal.accent,
                );
            }
            if interactive && resp.clicked() {
                let ctx = ui.ctx().clone();
                self.trigger_launch_browser(&ctx);
            }
            cur_x = r.right() + 8.0;
        }

        // Right: Quota Mini Pill (hide cleanly if narrow window would collide with left utility pills)
        if !self.subscription.is_empty() {
            if let Some(info) = self.sub_info.clone() {
                let (quota_str, exp_str, pct, has_total) = format_quota_info(&info, t);
                let (q_gal, e_gal, track_w, total_w) = {
                    let p = ui.painter();
                    let qg = p.layout_no_wrap(quota_str, font_mono(11.0), pal.sub);
                    let eg = p.layout_no_wrap(exp_str, font_mono(10.5), pal.muted);
                    let tw = if has_total { 58.0 } else { 0.0 };
                    let tot = 14.0
                        + qg.size().x
                        + (if has_total { 9.0 + tw } else { 0.0 })
                        + 9.0
                        + eg.size().x
                        + 14.0;
                    (qg, eg, tw, tot)
                };
                if cur_x + total_w <= dock_rect.right() - 2.0 {
                    let qr = Rect::from_min_size(
                        Pos2::new(dock_rect.right() - total_w, row_y),
                        Vec2::new(total_w, row_h),
                    );
                    let qid = Id::new("quota_pill_btn");
                    let qresp = ui.interact(qr, qid, sense);
                    let qh = self.hover_t(qid, interactive && qresp.hovered());
                    if interactive && qresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    {
                        let p = ui.painter();
                        self.paint_pillow(
                            p,
                            qr,
                            17.0,
                            pal,
                            Some(lerp_color(pal.border, pal.border_strong, qh)),
                        );
                        if qh > 0.01 {
                            p.rect_filled(
                                qr,
                                CornerRadius::same(17),
                                with_alpha(pal.text, (qh * 10.0) as u8),
                            );
                        }
                        let mut qx = qr.left() + 14.0;
                        p.galley(
                            Pos2::new(qx, qr.center().y - q_gal.size().y * 0.5),
                            q_gal.clone(),
                            lerp_color(pal.sub, pal.text, qh * 0.5),
                        );
                        qx += q_gal.size().x + 9.0;
                        if has_total {
                            let tr = Rect::from_min_size(
                                Pos2::new(qx, qr.center().y - 2.5),
                                Vec2::new(track_w, 5.0),
                            );
                            p.rect_filled(tr, CornerRadius::same(3), pal.well);
                            let (c_left, c_right) = if pct >= 0.90 {
                                (pal.err, pal.err)
                            } else if pct >= 0.75 {
                                (pal.warn, pal.err)
                            } else {
                                (pal.c1, pal.c2)
                            };
                            let fr = Rect::from_min_size(
                                tr.min,
                                Vec2::new((track_w * pct).max(4.0), 5.0),
                            );
                            paint_gradient_bar(p, fr, 2.5, c_left, c_right);
                            qx += track_w + 9.0;
                        }
                        p.galley(
                            Pos2::new(qx, qr.center().y - e_gal.size().y * 0.5),
                            e_gal,
                            pal.muted,
                        );
                    }
                    if interactive && qresp.clicked() {
                        self.drawer_open = true;
                    }
                }
            }
        }
    }

    fn draw_drawer(&mut self, ctx: &egui::Context, screen: Rect, pal: &Palette) {
        let dt_val = self.drawer_spring.value;
        if dt_val <= 0.005 && !self.drawer_open {
            return;
        }
        let t = strings(&self.locale);
        let sheet_w = (screen.width() * 0.86).min(362.0);
        let slide_x = screen.right() - sheet_w * dt_val.clamp(0.0, 1.05);

        // Backdrop scrim (captures clicks outside drawer)
        egui::Area::new(Id::new("drawer_backdrop_area"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .interactable(self.drawer_open)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                let scrim_alpha =
                    ((if pal.light > 0.5 { 68.0 } else { 132.0 }) * dt_val.clamp(0.0, 1.0)) as u8;
                ui.painter().rect_filled(
                    r,
                    0.0,
                    Color32::from_rgba_unmultiplied(4, 5, 9, scrim_alpha),
                );
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if pos.x < slide_x {
                            self.drawer_open = false;
                        }
                    }
                }
            });

        // Sliding Glass Sheet (Order::Foreground so tooltips cleanly appear above it!)
        egui::Area::new(Id::new("drawer_sheet_area"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(slide_x, screen.top()))
            .show(ctx, |ui| {
                let sheet_rect = Rect::from_min_size(
                    Pos2::new(slide_x, screen.top()),
                    Vec2::new(sheet_w, screen.height()),
                );
                {
                    let sp = ui.painter();
                    // Deep feathered left drop shadow cast over main stage
                    let sheet_shadow = Shadow {
                        offset: [-10, 0],
                        blur: 34,
                        spread: 0,
                        color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 44 } else { 135 }),
                    };
                    sp.add(sheet_shadow.as_shape(sheet_rect, CornerRadius::ZERO));
                    sp.rect_filled(sheet_rect, 0.0, pal.drawer_bg);

                    // Whisper-soft atmospheric mood wash near top of drawer sheet
                    let wash_rect = Rect::from_min_size(
                        sheet_rect.min,
                        Vec2::new(sheet_rect.width(), 130.0),
                    );
                    paint_vertical_fade_rect(
                        sp,
                        wash_rect,
                        with_alpha(pal.c1, if pal.light > 0.5 { 18 } else { 16 }),
                        with_alpha(pal.c1, 0),
                    );

                    // Luminous vertical left rim specular highlight
                    let rim_rect = Rect::from_min_size(
                        sheet_rect.min,
                        Vec2::new(1.2, sheet_rect.height()),
                    );
                    paint_vertical_fade_rect(
                        sp,
                        rim_rect,
                        with_alpha(Color32::WHITE, if pal.light > 0.5 { 185 } else { 62 }),
                        with_alpha(pal.border_strong, if pal.light > 0.5 { 40 } else { 24 }),
                    );
                }

                let inner = sheet_rect.shrink2(Vec2::new(18.0, 18.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                let ui = &mut child;
                ui.set_clip_rect(sheet_rect);

                // 1. HEADER (exact fixed height 40px — zero text overlap with icon buttons!)
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(inner.width(), 40.0), Sense::hover());
                let btns_w = 30.0 * 3.0 + 6.0 * 2.0; // 102px
                let copy_max_w = (hdr_rect.width() - btns_w - 10.0).max(80.0);
                {
                    let hp = ui.painter();
                    let title_gal = layout_single_line_ellipsis(
                        hp,
                        t.drawer_title,
                        font_semi(15.0),
                        pal.text,
                        copy_max_w,
                    );
                    hp.galley(Pos2::new(hdr_rect.left(), hdr_rect.top() + 1.0), title_gal, pal.text);

                    let sub_line = if self.refreshing || self.importing {
                        t.fetching.to_string()
                    } else if self.subscription.is_empty() {
                        t.no_sub_yet.to_string()
                    } else {
                        let sync_t = format_sync_time(self.remote_at.as_deref());
                        if sync_t.is_empty() {
                            self.subscription.clone()
                        } else {
                            format!("{} · {}", self.subscription, sync_t)
                        }
                    };
                    let sub_gal = layout_single_line_ellipsis(
                        hp,
                        &sub_line,
                        font_mono(10.5),
                        pal.muted,
                        copy_max_w,
                    );
                    hp.galley(Pos2::new(hdr_rect.left(), hdr_rect.top() + 23.0), sub_gal, pal.muted);
                }

                // Header right icon buttons placed cleanly at explicit rects with smooth hover
                let cy = hdr_rect.top() + 17.0;
                let close_r = Rect::from_center_size(Pos2::new(hdr_rect.right() - 15.0, cy), Vec2::splat(30.0));
                let add_r = Rect::from_center_size(Pos2::new(close_r.left() - 21.0, cy), Vec2::splat(30.0));
                let reload_r = Rect::from_center_size(Pos2::new(add_r.left() - 21.0, cy), Vec2::splat(30.0));

                let close_id = Id::new("drawer_close");
                let close_resp = ui.interact(close_r, close_id, Sense::click()).on_hover_text(t.close_tip);
                let close_h = self.hover_t(close_id, close_resp.hovered());
                if close_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_circle_icon(ui.painter(), close_r, pal, close_h, |p, c, col| {
                    p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], st(1.6, col));
                    p.line_segment([c + Vec2::new(4.0, -4.0), c + Vec2::new(-4.0, 4.0)], st(1.6, col));
                });
                if close_resp.clicked() {
                    self.drawer_open = false;
                }

                let add_id = Id::new("drawer_add");
                let add_resp = ui.interact(add_r, add_id, Sense::click()).on_hover_text(t.add_tip);
                let add_h = self.hover_t(add_id, add_resp.hovered() || self.import_open);
                if add_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_circle_icon(ui.painter(), add_r, pal, add_h, |p, c, col| {
                    let c_icon = if self.import_open { pal.accent } else { col };
                    p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], st(1.7, c_icon));
                    p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], st(1.7, c_icon));
                });
                if add_resp.clicked() {
                    self.import_open = !self.import_open;
                }

                let reload_id = Id::new("drawer_reload");
                let reload_resp = ui.interact(reload_r, reload_id, Sense::click()).on_hover_text(t.refresh_tip);
                let reload_h = self.hover_t(reload_id, reload_resp.hovered());
                if reload_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let spin = if self.refreshing { self.pebble_time * 6.5 } else { 0.0 };
                paint_circle_icon(ui.painter(), reload_r, pal, reload_h, |p, c, col| {
                    draw_refresh_icon(p, c, 5.5, spin, if self.refreshing { pal.accent } else { col });
                });
                if reload_resp.clicked() {
                    let c = ui.ctx().clone();
                    self.trigger_refresh(&c);
                }

                ui.add_space(10.0);

                // 1.5 DRAWER TABS (Nodes | Settings | Logs)
                draw_drawer_tabs(
                    ui,
                    inner.width(),
                    &mut self.drawer_tab,
                    self.profiles.len(),
                    pal,
                    t,
                );
                ui.add_space(10.0);

                let mut drawer_actions: Vec<DrawerAction> = Vec::new();
                let footer_h = 40.0;

                match self.drawer_tab {
                    DrawerTab::Nodes => {
                        // 2. SUBSCRIPTION / QUOTA DETAIL CARD
                        if !self.subscription.is_empty() {
                            let has_info = self.sub_info.is_some();
                            let card_h = if has_info { 68.0 } else { 34.0 };
                            let (card_rect, _) = ui.allocate_exact_size(
                                Vec2::new(inner.width(), card_h),
                                Sense::hover(),
                            );
                            {
                                let cp = ui.painter();
                                cp.rect_filled(card_rect, CornerRadius::same(14), pal.well);
                                cp.rect_stroke(
                                    card_rect,
                                    CornerRadius::same(14),
                                    st(1.0, pal.border),
                                    StrokeKind::Inside,
                                );
                                if let Some(info) = self.sub_info.clone() {
                                    let (q_str, e_str, pct, has_total) = format_quota_info(&info, t);
                                    cp.text(
                                        Pos2::new(card_rect.left() + 13.0, card_rect.top() + 16.0),
                                        Align2::LEFT_CENTER,
                                        q_str,
                                        font_mono(11.5),
                                        pal.text,
                                    );
                                    cp.text(
                                        Pos2::new(card_rect.right() - 13.0, card_rect.top() + 16.0),
                                        Align2::RIGHT_CENTER,
                                        e_str,
                                        font_mono(11.0),
                                        pal.muted,
                                    );
                                    let tr = Rect::from_min_size(
                                        Pos2::new(card_rect.left() + 13.0, card_rect.top() + 31.0),
                                        Vec2::new(card_rect.width() - 26.0, 5.0),
                                    );
                                    cp.rect_filled(tr, CornerRadius::same(3), pal.border);
                                    if has_total {
                                        let (c_left, c_right) = if pct >= 0.90 {
                                            (pal.err, pal.err)
                                        } else if pct >= 0.75 {
                                            (pal.warn, pal.err)
                                        } else {
                                            (pal.c1, pal.c2)
                                        };
                                        let fr = Rect::from_min_size(
                                            tr.min,
                                            Vec2::new((tr.width() * pct).max(4.0), 5.0),
                                        );
                                        paint_gradient_bar(cp, fr, 2.5, c_left, c_right);
                                    } else {
                                        paint_gradient_bar(
                                            cp,
                                            tr,
                                            2.5,
                                            with_alpha(pal.c1, 145),
                                            with_alpha(pal.c2, 145),
                                        );
                                    }
                                }
                                let status_lbl = format!("{} · {}", t.nodes_pill, self.profiles.len());
                                let bot_y = if has_info {
                                    card_rect.bottom() - 14.0
                                } else {
                                    card_rect.center().y
                                };
                                cp.text(
                                    Pos2::new(card_rect.left() + 13.0, bot_y),
                                    Align2::LEFT_CENTER,
                                    status_lbl,
                                    font_mono(10.5),
                                    pal.muted,
                                );
                            }
                            let armed = self.confirm_clear_until.is_some();
                            let lbl = if armed { t.clear_sub_confirm } else { t.clear_sub };
                            let lbl_gal = ui.painter().layout_no_wrap(
                                lbl.into(),
                                font_reg(11.0),
                                if armed { pal.err } else { pal.muted },
                            );
                            let link_y = if has_info {
                                card_rect.bottom() - 22.0
                            } else {
                                card_rect.center().y - 8.0
                            };
                            let link_rect = Rect::from_min_size(
                                Pos2::new(card_rect.right() - 13.0 - lbl_gal.size().x, link_y),
                                Vec2::new(lbl_gal.size().x, 16.0),
                            );
                            let clear_id = Id::new("clear_sub_link");
                            let lresp = ui.interact(link_rect, clear_id, Sense::click());
                            let lh = self.hover_t(clear_id, lresp.hovered());
                            if lresp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let col = if armed {
                                pal.err
                            } else {
                                lerp_color(pal.muted, pal.err, lh)
                            };
                            ui.painter().text(
                                Pos2::new(link_rect.right(), link_rect.center().y),
                                Align2::RIGHT_CENTER,
                                lbl,
                                font_reg(11.0),
                                col,
                            );
                            if lresp.clicked() {
                                if armed {
                                    let c = ui.ctx().clone();
                                    self.trigger_clear_sub(&c);
                                } else {
                                    self.confirm_clear_until =
                                        Some(Instant::now() + Duration::from_secs(3));
                                }
                            }
                            ui.add_space(8.0);
                        }

                        // 2.5 SERVER LIVE META BADGES (WARP / Speed Limit / Admin Notice) (#12)
                        if let Some(ref info) = self.sub_info.clone() {
                            draw_server_meta_badges(ui, inner.width(), info, pal, t);
                        }

                        // 2.6 EXTRA SUBSCRIPTIONS LIST (#9)
                        if !self.extra_subscriptions.is_empty() {
                            let extras = self.extra_subscriptions.clone();
                            draw_extra_subs_list(
                                ui,
                                inner.width(),
                                &extras,
                                pal,
                                t,
                                &mut drawer_actions,
                            );
                        }

                        // 3. INLINE IMPORT SHEET
                        if self.import_open {
                            egui::Frame::NONE
                                .fill(pal.well)
                                .stroke(st(1.0, with_alpha(pal.accent, 165)))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(inner.width() - 24.0);
                                    ui.label(
                                        RichText::new(t.import_label)
                                            .font(font_semi(11.5))
                                            .color(pal.sub),
                                    );
                                    ui.add_space(4.0);
                                    let te_resp = ui.add(
                                        TextEdit::multiline(&mut self.import_text)
                                            .desired_rows(3)
                                            .desired_width(inner.width() - 28.0)
                                            .font(font_mono(11.0))
                                            .hint_text(t.import_placeholder),
                                    );
                                    if te_resp.has_focus()
                                        && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter))
                                    {
                                        let c = ui.ctx().clone();
                                        self.trigger_import(&c);
                                    }
                                    ui.add_space(6.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(inner.width() - 24.0, 26.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if pill_btn(ui, t.import_action, pal.accent, pal.on_accent, None)
                                                .clicked()
                                            {
                                                let c = ui.ctx().clone();
                                                self.trigger_import(&c);
                                            }
                                            if pill_btn(
                                                ui,
                                                t.cancel_btn,
                                                pal.well,
                                                pal.text,
                                                Some(pal.border_strong),
                                            )
                                            .clicked()
                                            {
                                                self.import_open = false;
                                            }
                                        },
                                    );
                                });
                            ui.add_space(8.0);
                        }

                        // 3.5 NODES PING / FASTEST / SORT TOOLBAR + SEARCH & FAVORITES FILTER (#9)
                        if !self.profiles.is_empty() {
                            let has_any_ping = self.node_pings.values().any(|v| v.is_some());
                            draw_nodes_toolbar(
                                ui,
                                inner.width(),
                                self.pinging_all,
                                self.sort_by_ping,
                                !self.profiles.is_empty(),
                                has_any_ping,
                                pal,
                                t,
                                &mut drawer_actions,
                            );
                            ui.add_space(6.0);
                            let fav_count = self
                                .profiles
                                .iter()
                                .filter(|p| self.favorites.iter().any(|f| f == &p.id))
                                .count();
                            draw_nodes_search_bar(
                                ui,
                                inner.width(),
                                &mut self.node_search,
                                &mut self.only_favorites,
                                fav_count,
                                pal,
                                t,
                            );
                            ui.add_space(8.0);
                        }

                        // 4. SCROLLABLE NODE LIST (favorites pinned top, filtered by search, optional ping sort!)
                        let list_top = ui.cursor().top();
                        let list_h = (inner.bottom() - list_top - footer_h).max(110.0);
                        let sel_id = self
                            .selected_id
                            .clone()
                            .or_else(|| self.profiles.first().map(|p| p.id.clone()))
                            .unwrap_or_default();

                        let q_lower = self.node_search.trim().to_ascii_lowercase();
                        let favs_ref = &self.favorites;
                        let mut profiles_snapshot: Vec<Profile> = self
                            .profiles
                            .iter()
                            .filter(|p| {
                                if self.only_favorites && !favs_ref.iter().any(|f| f == &p.id) {
                                    return false;
                                }
                                if !q_lower.is_empty() {
                                    let hay = format!(
                                        "{} {} {} {}",
                                        p.name, p.domain, p.meta.proto, p.meta.net
                                    )
                                    .to_ascii_lowercase();
                                    return hay.contains(&q_lower);
                                }
                                true
                            })
                            .cloned()
                            .collect();
                        let pings = &self.node_pings;
                        let sort_ping = self.sort_by_ping;
                        profiles_snapshot.sort_by_key(|p| {
                            let fav_rank = if favs_ref.iter().any(|f| f == &p.id) {
                                0u8
                            } else {
                                1u8
                            };
                            let (ping_grp, ping_ms) = if sort_ping {
                                match pings.get(&p.id) {
                                    Some(Some(ms)) => (0u8, *ms),
                                    None => (1u8, u64::MAX),
                                    Some(None) => (2u8, u64::MAX),
                                }
                            } else {
                                (0u8, 0u64)
                            };
                            (fav_rank, ping_grp, ping_ms)
                        });

                        egui::ScrollArea::vertical()
                            .id_salt("nodes_scroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if self.profiles.is_empty() {
                                    ui.add_space(24.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(RichText::new(t.empty).font(font_reg(12.0)).color(pal.sub));
                                        ui.add_space(10.0);
                                        if pill_btn(ui, t.empty_cta, pal.accent, pal.on_accent, None).clicked() {
                                            self.import_open = true;
                                        }
                                    });
                                } else if profiles_snapshot.is_empty() {
                                    ui.add_space(22.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new(t.no_search_match)
                                                .font(font_reg(11.5))
                                                .color(pal.muted),
                                        );
                                    });
                                } else {
                                    for prof in &profiles_snapshot {
                                        let is_sel = prof.id == sel_id;
                                        let is_fav = self.favorites.iter().any(|f| f == &prof.id);
                                        let is_conn = self.running
                                            && self.active_id.as_deref() == Some(prof.id.as_str());
                                        let is_local = prof.source == "local";
                                        let row_w = inner.width() - 8.0;
                                        let actions_w = 50.0 + if is_local { 28.0 } else { 0.0 };
                                        let main_w = (row_w - actions_w).max(120.0);

                                        ui.horizontal(|ui| {
                                            let (rect, resp) =
                                                ui.allocate_exact_size(Vec2::new(main_w, 50.0), Sense::click());
                                            let row_id = Id::new(("node_row", &prof.id));
                                            let rh = self.hover_t(row_id, resp.hovered());
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            let rp = ui.painter();
                                            let base_bg = if is_sel {
                                                blend_tint(
                                                    pal.well_hover,
                                                    pal.accent,
                                                    if pal.light > 0.5 { 0.10 } else { 0.12 },
                                                )
                                            } else {
                                                lerp_color(
                                                    with_alpha(pal.well, if pal.light > 0.5 { 10 } else { 10 }),
                                                    pal.well_hover,
                                                    rh,
                                                )
                                            };
                                            let bd = if is_sel {
                                                with_alpha(pal.accent, if pal.light > 0.5 { 150 } else { 135 })
                                            } else {
                                                lerp_color(pal.border, pal.border_strong, rh)
                                            };
                                            rp.rect_filled(rect, CornerRadius::same(14), base_bg);
                                            if is_sel {
                                                let bar_r = Rect::from_min_size(
                                                    Pos2::new(rect.left() + 4.0, rect.top() + 12.0),
                                                    Vec2::new(2.5, rect.height() - 24.0),
                                                );
                                                rp.rect_filled(bar_r, CornerRadius::same(2), pal.accent);
                                            }
                                            rp.rect_stroke(
                                                rect,
                                                CornerRadius::same(14),
                                                st(1.0, bd),
                                                StrokeKind::Inside,
                                            );

                                            let dot_pos = Pos2::new(rect.left() + 17.0, rect.center().y);
                                            let dot_col = if is_conn {
                                                pal.accent
                                            } else if is_sel {
                                                pal.text
                                            } else {
                                                lerp_color(with_alpha(pal.text, 64), pal.sub, rh)
                                            };
                                            if is_conn {
                                                rp.circle_filled(
                                                    dot_pos,
                                                    5.6,
                                                    with_alpha(pal.accent, 48),
                                                );
                                            }
                                            rp.circle_filled(dot_pos, 3.2, dot_col);

                                            let (tag_text, tag_accent) = node_tag_info(prof, t);
                                            let tag_col = if tag_accent { pal.accent } else { pal.sub };
                                            let tag_gal =
                                                rp.layout_no_wrap(tag_text.into(), font_mono(9.6), tag_col);
                                            let tag_w = tag_gal.size().x + 12.0;
                                            let tag_rect = Rect::from_min_size(
                                                Pos2::new(rect.right() - 10.0 - tag_w, rect.center().y - 9.5),
                                                Vec2::new(tag_w, 19.0),
                                            );
                                            let tag_bg = if tag_accent {
                                                with_alpha(pal.accent, if pal.light > 0.5 { 20 } else { 22 })
                                            } else {
                                                pal.well
                                            };
                                            rp.rect_filled(tag_rect, CornerRadius::same(9), tag_bg);
                                            rp.galley(
                                                Pos2::new(
                                                    tag_rect.center().x - tag_gal.size().x * 0.5,
                                                    tag_rect.center().y - tag_gal.size().y * 0.5,
                                                ),
                                                tag_gal,
                                                tag_col,
                                            );

                                            let ping_w = draw_node_row_ping_badge(
                                                rp,
                                                tag_rect.left() - 5.0,
                                                rect.center().y,
                                                self.node_pings.get(&prof.id),
                                                self.pinging_all,
                                                pal,
                                            );

                                            let text_x = rect.left() + 29.0;
                                            let max_tx = (tag_rect.left() - ping_w - text_x - 8.0).max(40.0);
                                            let name_gal = layout_single_line_ellipsis(
                                                rp,
                                                &prof.name,
                                                font_semi(12.2),
                                                pal.text,
                                                max_tx,
                                            );
                                            rp.galley(Pos2::new(text_x, rect.top() + 8.5), name_gal, pal.text);

                                            let sub_str = format!("{} · {}", prof.meta.proto, prof.domain);
                                            let sub_gal = layout_single_line_ellipsis(
                                                rp,
                                                &sub_str,
                                                font_mono(9.8),
                                                pal.muted,
                                                max_tx,
                                            );
                                            rp.galley(Pos2::new(text_x, rect.bottom() - 19.5), sub_gal, pal.muted);

                                            if resp.clicked() && !self.busy {
                                                drawer_actions.push(DrawerAction::SelectNode(prof.id.clone()));
                                            } else if resp.secondary_clicked() {
                                                drawer_actions.push(DrawerAction::PingOne(prof.id.clone()));
                                            }

                                            // Favorite Star & QR Share icon buttons (#9)
                                            if draw_star_btn(
                                                ui,
                                                Id::new(("fav_node", &prof.id)),
                                                is_fav,
                                                pal,
                                                if is_fav { t.fav_rem_tip } else { t.fav_add_tip },
                                            )
                                            .clicked()
                                            {
                                                drawer_actions.push(DrawerAction::ToggleFavorite(prof.id.clone()));
                                            }
                                            if draw_qr_btn(
                                                ui,
                                                Id::new(("qr_node", &prof.id)),
                                                pal,
                                                t.qr_tip,
                                            )
                                            .clicked()
                                            {
                                                drawer_actions.push(DrawerAction::ShowQr(prof.id.clone()));
                                            }

                                            if is_local
                                                && icon_x_btn(
                                                    ui,
                                                    Id::new(("del_node", &prof.id)),
                                                    pal,
                                                    t.remove_node,
                                                )
                                                .clicked()
                                            {
                                                drawer_actions.push(DrawerAction::DeleteNode(prof.id.clone()));
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }
                                    ui.add_space(10.0);
                                }
                            });

                        // Soft bottom scroll fade mask right above footer divider
                        let fade_h = 20.0;
                        let fade_rect = Rect::from_min_max(
                            Pos2::new(inner.left(), (list_top + list_h - fade_h).max(list_top)),
                            Pos2::new(inner.right(), list_top + list_h),
                        );
                        paint_vertical_fade_rect(
                            ui.painter(),
                            fade_rect,
                            with_alpha(pal.drawer_bg, 0),
                            with_alpha(pal.drawer_bg, 235),
                        );
                    }
                    DrawerTab::Settings => {
                        let panel_top = ui.cursor().top();
                        let panel_h = (inner.bottom() - panel_top - footer_h).max(160.0);
                        draw_settings_panel(
                            ui,
                            inner.width(),
                            panel_h,
                            &mut self.settings,
                            self.running,
                            self.repairing_net,
                            self.repair_msg.as_deref(),
                            pal,
                            t,
                            &mut drawer_actions,
                        );
                    }
                    DrawerTab::Logs => {
                        let panel_top = ui.cursor().top();
                        let panel_h = (inner.bottom() - panel_top - footer_h).max(160.0);
                        let logs_snap = self.mgr.logs_snapshot();
                        draw_logs_panel(
                            ui,
                            inner.width(),
                            panel_h,
                            &logs_snap,
                            &mut self.log_filter,
                            self.diag_running,
                            self.diag_report.as_ref(),
                            pal,
                            t,
                            &mut drawer_actions,
                        );
                    }
                }

                // Dispatch drawer actions cleanly
                for act in drawer_actions {
                    match act {
                        DrawerAction::SelectNode(nid) => {
                            self.selected_id = Some(nid.clone());
                            self.drawer_open = false;
                            self.save_ui_prefs();
                            if self.running && self.active_id.as_deref() != Some(nid.as_str()) {
                                let c = ui.ctx().clone();
                                let pr = self.selected_proto.clone();
                                self.start_connect(&c, nid, pr);
                            }
                        }
                        DrawerAction::DeleteNode(did) => {
                            let c = ui.ctx().clone();
                            self.trigger_remove_profile(&c, did);
                        }
                        DrawerAction::PingAll => {
                            let c = ui.ctx().clone();
                            self.trigger_ping_all(&c);
                        }
                        DrawerAction::PingOne(pid) => {
                            let c = ui.ctx().clone();
                            self.trigger_ping_one(&c, pid);
                        }
                        DrawerAction::ConnectFastest => {
                            let c = ui.ctx().clone();
                            self.trigger_connect_fastest(&c);
                        }
                        DrawerAction::ToggleSortByPing => {
                            self.sort_by_ping = !self.sort_by_ping;
                        }
                        DrawerAction::SaveSettings(next) => {
                            let c = ui.ctx().clone();
                            self.trigger_save_settings(&c, next);
                        }
                        DrawerAction::RepairNetwork => {
                            let c = ui.ctx().clone();
                            self.trigger_repair_network(&c);
                        }
                        DrawerAction::RunDiagnostics => {
                            let c = ui.ctx().clone();
                            self.trigger_run_diagnostics(&c);
                        }
                        DrawerAction::CopyLogs => {
                            self.copy_text(ui.ctx(), self.mgr.dump_logs());
                            self.logs_copied_until = Some(Instant::now() + Duration::from_millis(1400));
                        }
                        DrawerAction::ClearLogs => {
                            self.mgr.clear_logs();
                        }
                        DrawerAction::ToggleFavorite(fid) => {
                            self.trigger_toggle_favorite(fid);
                        }
                        DrawerAction::ShowQr(qid) => {
                            if let Some(prof) = self.profiles.iter().find(|p| p.id == qid) {
                                let uri = profile_to_share_uri(prof);
                                self.qr_modal = Some((prof.name.clone(), uri));
                                self.qr_copied_until = None;
                            }
                        }
                        DrawerAction::RemoveExtraSub(idx) => {
                            let c = ui.ctx().clone();
                            self.trigger_remove_extra_sub(&c, idx);
                        }
                    }
                }

                // 5. DRAWER FOOTER pinned cleanly at bottom
                let foot_top = inner.bottom() - 26.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(inner.left(), foot_top - 8.0),
                        Pos2::new(inner.right(), foot_top - 8.0),
                    ],
                    st(1.0, pal.border),
                );
                let foot_rect = Rect::from_min_max(Pos2::new(inner.left(), foot_top - 2.0), inner.max);
                let mut foot_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(foot_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let log_lbl = if self.logs_copied_until.is_some() {
                    t.logs_copied
                } else {
                    t.logs_btn
                };
                if ghost_btn(&mut foot_ui, log_lbl, pal.sub, pal.text, pal.well).clicked() {
                    self.copy_text(foot_ui.ctx(), self.mgr.dump_logs());
                    self.logs_copied_until = Some(Instant::now() + Duration::from_millis(1400));
                }
                foot_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", app_version()))
                            .font(font_mono(11.0))
                            .color(pal.muted),
                    );
                    if ghost_btn(
                        ui,
                        &self.locale.to_ascii_uppercase(),
                        pal.sub,
                        pal.text,
                        pal.well,
                    )
                    .on_hover_text(t.lang_tip)
                    .clicked()
                    {
                        self.locale = if self.locale == "tr" {
                            "en".into()
                        } else {
                            "tr".into()
                        };
                        self.tray.set_locale(&self.locale);
                        self.save_ui_prefs();
                    }
                });
            });
    }
}

impl eframe::App for AetherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if crate::is_shutdown_requested() && !self.allow_quit {
            self.allow_quit = true;
            self.mgr.stop_sync();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.pump_events(ctx);

        // Auto-connect on startup if user enabled auto_connect in Settings
        if self.auto_connect_pending && !self.busy && !self.running {
            self.auto_connect_pending = false;
            if let Some(p) = self.selected_profile().cloned() {
                let proto = self.selected_proto.clone();
                self.start_connect(ctx, p.id, proto);
            }
        }

        // Close-to-tray when VPN is connected (or minimize safely if desktop has no system tray)!
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_quit {
            if self.mgr.is_running() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.tray.is_available() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    self.window_hidden = true;
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            } else {
                self.mgr.stop_sync();
            }
        }

        // Keyboard Escape closes QR modal / import sheet / drawer
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.qr_modal.is_some() {
                self.qr_modal = None;
            } else if self.import_open {
                self.import_open = false;
            } else if self.drawer_open {
                self.drawer_open = false;
            }
        }

        // Keep 0.0% CPU / GPU sleep when hidden in tray or minimized!
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        if self.window_hidden || minimized {
            return;
        }

        let screen = ctx.screen_rect();
        self.step_animations(ctx, screen);
        let pal = self.palette();

        // Sync egui text-input visuals only when theme or accent color actually changes (avoid per-frame alloc)
        let visuals_key = (pal.light > 0.5, pal.accent);
        if self.last_visuals_key != Some(visuals_key) {
            self.last_visuals_key = Some(visuals_key);
            let mut visuals = if pal.light > 0.5 {
                egui::Visuals::light()
            } else {
                egui::Visuals::dark()
            };
            visuals.panel_fill = Color32::TRANSPARENT;
            visuals.extreme_bg_color = rgb_to_color32(pal.bg_rgb, 255);
            visuals.selection.bg_fill = with_alpha(pal.accent, 90);
            visuals.selection.stroke = st(1.0, pal.accent);
            ctx.set_visuals(visuals);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                // Layer 0: Full-window GPU Living Atmospheric Silk Shader
                self.paint_silk_bg(ui.painter(), screen, &pal);

                // Layer 1: Main Stage (subtly recedes left when Drawer opens for layered depth!)
                let pad_x = 24.0;
                let pad_top = 16.0;
                let pad_bot = 18.0;
                let depth_shift = -10.0 * self.drawer_spring.value.clamp(0.0, 1.0);
                let inner = Rect::from_min_max(
                    Pos2::new(screen.left() + pad_x + depth_shift, screen.top() + pad_top),
                    Pos2::new(screen.right() - pad_x + depth_shift, screen.bottom() - pad_bot),
                );

                // Top Bar
                let topbar_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 36.0));
                self.draw_topbar(ui, topbar_rect, &pal);

                // Notices (MEB SSL / Errors)
                let notices_area = Rect::from_min_max(
                    Pos2::new(inner.left(), topbar_rect.bottom() + 8.0),
                    Pos2::new(inner.right(), inner.bottom() - 102.0),
                );
                let mut notices_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(notices_area)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                self.draw_notices(&mut notices_ui, inner.width(), &pal);
                let notices_end_y = notices_ui.cursor().top();

                // Bottom Floating Dock (93px tall)
                let dock_h = 93.0;
                let dock_rect = Rect::from_min_max(
                    Pos2::new(inner.left(), inner.bottom() - dock_h),
                    inner.max,
                );
                self.draw_bottom_dock(ui, dock_rect, &pal);

                // Center Stage (Living Pebble + Hero + Speed Pillow centered cleanly)
                let avail_center = Rect::from_min_max(
                    Pos2::new(inner.left(), notices_end_y.max(topbar_rect.bottom() + 6.0)),
                    Pos2::new(inner.right(), dock_rect.top() - 8.0),
                );
                let content_h = 318.0;
                let top_y = (avail_center.center().y - content_h * 0.5).max(avail_center.top());
                let stage_rect = Rect::from_min_max(
                    Pos2::new(avail_center.left(), top_y),
                    Pos2::new(avail_center.right(), avail_center.bottom()),
                );
                self.draw_pebble_and_hero(ui, stage_rect, &pal);
            });

        // Layer 2: Depth Slide-Over Drawer
        self.draw_drawer(ctx, screen, &pal);

        // Layer 3: Centered QR Share Modal (floats cleanly above drawer) (#9)
        if let Some((title, payload)) = self.qr_modal.clone() {
            let t = strings(&self.locale);
            let copied = self.qr_copied_until.is_some();
            match draw_qr_modal(ctx, screen, &title, &payload, copied, &pal, t) {
                QrModalAction::Copy => {
                    self.copy_text(ctx, payload);
                    self.qr_copied_until = Some(Instant::now() + Duration::from_millis(1400));
                }
                QrModalAction::Close => {
                    self.qr_modal = None;
                }
                QrModalAction::None => {}
            }
        }

        // Adaptive frame pacing: full native monitor VSync (75–240Hz) when focused or actively transitioning;
        // gentle low-power pacing when unfocused in background to save laptop battery & GPU/CPU.
        let focused = ctx.input(|i| i.focused);
        if focused
            || self.busy
            || self.drawer_open
            || self.refreshing
            || self.pinging_all
            || self.diag_running
            || self.repairing_net
            || self.updating
        {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.mgr.stop_sync();
        if let (Some(gl), Some(ref shaders)) = (gl, &self.shaders) {
            if let Ok(s) = shaders.lock() {
                s.destroy(gl);
            }
        }
    }
}

// ============================================================================
// FORMATTING HELPERS
// ============================================================================

fn node_tag_info<'a>(p: &Profile, t: &'a crate::i18n::Strings) -> (&'a str, bool) {
    let proto = p.meta.proto.as_str();
    match proto {
        "hysteria2" => return ("HY2", true),
        "tuic" => return ("TUIC", true),
        "shadowsocks" => return ("SS", false),
        "wireguard" => return ("WG", true),
        _ => {}
    }
    let net = p.meta.net.as_str();
    if net == "xhttp" && p.meta.encrypted {
        return (t.tag_meb, true);
    }
    if net == "reality" {
        return (t.tag_direct, true);
    }
    if p.meta.encrypted {
        return (t.tag_enc, true);
    }
    match net {
        "xhttp" => ("XHTTP", false),
        "httpupgrade" => ("UPG", false),
        "ws" => ("WS", false),
        "grpc" => ("gRPC", false),
        _ => ("TCP", false),
    }
}

fn fmt_speed(running: bool, bps: u64) -> String {
    if !running || bps == 0 {
        return "0.0 Mbps".into();
    }
    let mbps = (bps as f64 * 8.0) / 1_000_000.0;
    if mbps < 0.1 {
        let kbps = ((bps as f64 / 1024.0).round() as u64).max(1);
        return format!("{kbps} KB/s");
    }
    if mbps >= 100.0 {
        format!("{mbps:.0} Mbps")
    } else {
        format!("{mbps:.1} Mbps")
    }
}

fn fmt_session_bytes(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        return format!("{} KB", (bytes as f64 / 1024.0).round() as u64);
    }
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 1024.0 {
        if mb >= 100.0 {
            format!("{mb:.0} MB")
        } else {
            format!("{mb:.1} MB")
        }
    } else {
        format!("{:.2} GB", mb / 1024.0)
    }
}

fn fmt_quota_bytes(n: u64) -> String {
    if n == 0 {
        return "0 GB".into();
    }
    let gb = n as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb < 0.01 {
        return format!("{:.1} MB", n as f64 / (1024.0 * 1024.0));
    }
    if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

fn fmt_duration(running: bool, start_ms: u64) -> String {
    if !running || start_ms == 0 {
        return "00:00:00".into();
    }
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let sec = now_ms.saturating_sub(start_ms) / 1000;
    format!("{:02}:{:02}:{:02}", sec / 3600, (sec % 3600) / 60, sec % 60)
}

fn format_sync_time(iso: Option<&str>) -> String {
    let Some(s) = iso else {
        return String::new();
    };
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default()
}

fn format_quota_info(info: &SubInfo, t: &crate::i18n::Strings) -> (String, String, f32, bool) {
    let used = info.upload.saturating_add(info.download);
    let total = info.total;
    let has_total = total > 0;
    let pct = if has_total {
        (used as f64 / total as f64).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let quota_str = if has_total {
        format!("{} / {}", fmt_quota_bytes(used), fmt_quota_bytes(total))
    } else {
        format!("{} / {}", fmt_quota_bytes(used), t.unlimited)
    };
    let exp_str = if info.expire > 0 {
        let now_s = Utc::now().timestamp().max(0) as u64;
        if info.expire < now_s {
            t.expired.to_string()
        } else {
            DateTime::from_timestamp(info.expire as i64, 0)
                .map(|dt| dt.with_timezone(&Local).format("%d.%m.%Y").to_string())
                .unwrap_or_else(|| t.no_expiry.to_string())
        }
    } else {
        t.no_expiry.to_string()
    };
    (quota_str, exp_str, pct, has_total)
}
