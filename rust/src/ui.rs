use chrono::{DateTime, Local, Utc};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Layout, PaintCallback, Pos2, Rect,
    RichText, Sense, Shadow, StrokeKind, TextEdit, Ui, Vec2,
};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::{app_version, AppEvent, CoreManager};
use crate::drawer_panels::{
    draw_account_page, draw_diagnostics_page, draw_extra_subs_list, draw_node_row_ping_badge,
    draw_nodes_search_bar, draw_nodes_toolbar, draw_qr_btn, draw_server_meta_badges,
    draw_settings_page, draw_star_btn, AccountViewState, AppPage, AuthTab, PageAction,
    ServerFilter, SettingsViewState,
};
use crate::i18n::{mitm_desc, strings};
use crate::links::{
    has_link_scheme, is_coupon_code, make_profile, migrate_subscription_url,
    normalize_subscription, parse_deep_link, parse_link, parse_subscription,
};
use crate::models::{
    AccountMePayload, AccountSession, AuthConfig, DiagnosticReport, ExitGeoInfo, NetworkInfo,
    NodePingResult, Profile, SessionItem, StatusPayload, SubInfo, Subscription, SystemProxyInfo,
    UpdateInfo, VlistPayload, VpnSettings, DEFAULT_SERVER, LEGACY_SERVERS,
};
use crate::qr::{draw_qr_modal, profile_to_share_uri, QrModalAction};
use crate::shader::{GpuShaders, SilkUniforms};
use crate::spring::{
    blend_tint, exp_smooth, lerp_color, rgb_to_color32, smooth_rgb, with_alpha, Spring,
};
use crate::store::{
    effective_local_port, load_store, mask_subscription, update_store, update_store_bg,
};
use crate::style::{
    build_palette, draw_account_icon, draw_brand_mark, draw_chevron_right, draw_copy_glyph,
    draw_diag_icon, draw_power_icon, draw_rounded_arc, draw_servers_icon, draw_settings_icon,
    draw_shield_icon, draw_sparkline, font_light, font_mono, font_reg, font_semi, icon_x_btn,
    install_fonts, layout_single_line_ellipsis, mood_def, paint_accent_pill, paint_gradient_bar,
    paint_pillow, paint_vertical_fade_rect, pill_btn, seg_btn, silk_target_intensity,
    silk_target_wave_alpha, st, Palette,
};
use crate::sysproxy::{
    clear_system_proxy_async, is_autostart_enabled, launch_isolated_browser, set_autostart,
};
use crate::tray::{spawn_tray, TrayGuard, TraySnapshot};
use crate::updater::{apply_update, check_for_update};

const HIST_LEN: usize = 36;
const SIDEBAR_W: f32 = 200.0;

enum UiResult {
    ConnectDone { seq: u64, res: Result<StatusPayload, String> },
    DisconnectDone { seq: u64, st: StatusPayload },
    TunDone { seq: u64, res: Result<StatusPayload, String> },
    ImportDone(
        Result<(Vec<Profile>, String, Option<SubInfo>, Option<String>, Option<NetworkInfo>), String>,
    ),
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
    MetaRefreshDone(Option<VlistPayload>),
    CouponDone(Result<(String, VlistPayload), String>),
    AuthConfigDone(Result<AuthConfig, String>),
    AuthSessionDone(Result<(AccountMePayload, VlistPayload), String>),
    AccountMeDone(Result<AccountMePayload, String>),
    AccountLogoutDone(Result<Vec<Profile>, String>),
    AccountSessionsDone(Result<Vec<SessionItem>, String>),
    AccountPasswordDone(Result<Vec<SessionItem>, String>),
    AccountRotateMobileDone(Result<String, String>),
    AccountWarpDone(Result<AccountMePayload, String>),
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
    auto_node: bool,
    selected_id: Option<String>,
    active_id: Option<String>,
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
    kill_switch_active: bool,
    network: Option<NetworkInfo>,
    system_proxy: SystemProxyInfo,
    subscription: String,
    extra_subscriptions: Vec<Subscription>,
    favorites: Vec<String>,
    sub_info: Option<SubInfo>,
    remote_at: Option<String>,
    settings: VpnSettings,
    port_input: String,
    settings_dirty_while_running: bool,
    connecting_note: String,
    error_text: String,
    error_need_admin: bool,
    toggle_seq: u64,

    // Auto-updater & periodic subscription refresh state
    update_info: Option<UpdateInfo>,
    updating: bool,
    update_status: Option<(String, Instant)>,
    last_sub_refresh: Instant,
    last_meta_refresh: Instant,
    meta_refreshing: bool,
    coupon_input: String,
    coupon_busy: bool,
    coupon_feedback: Option<(String, bool, Instant)>,

    // Account system state (Seçenek 1)
    auth: Option<AccountSession>,
    auth_config: Option<AuthConfig>,
    auth_sessions: Vec<SessionItem>,
    auth_tab: AuthTab,
    auth_server: String,
    auth_server_open: bool,
    auth_username: String,
    auth_password: String,
    auth_email: String,
    auth_coupon: String,
    auth_recovery_in: String,
    auth_show_pw: bool,
    auth_busy: bool,
    auth_feedback: Option<(String, bool, Instant)>,
    recovery_banner: Option<String>,
    recovery_copied_until: Option<Instant>,
    mobile_copied_until: Option<Instant>,
    pw_cur: String,
    pw_new: String,
    pw_revoke_others: bool,
    pw_busy: bool,
    warp_busy: bool,

    // Navigation & UI state
    page: AppPage,
    server_filter: ServerFilter,
    focus_server_search: bool,
    node_search: String,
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

    // Smooth visual transitions
    last_frame: Instant,
    last_dt: f32,
    anim_time: f32,
    silk_time: f32,
    smooth_energy: f32,
    smooth_intensity: f32,
    smooth_wave_alpha: f32,
    smooth_wave_amp: f32,
    smooth_up: f32,
    smooth_busy: f32,
    smooth_theme: f32,
    cur_c1: [f32; 3],
    cur_c2: [f32; 3],
    cur_c3: [f32; 3],
    cur_accent: [f32; 3],
    cur_on_accent: [f32; 3],
    target_mouse: [f32; 2],
    smooth_mouse: [f32; 2],
    mode_spring: Spring,
    btn_scale: Spring,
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

        let status = mgr.status_payload_fast(None, None);
        let selected_id = store
            .selected_id
            .clone()
            .filter(|id| store.profiles.iter().any(|p| &p.id == id))
            .or_else(|| store.profiles.first().map(|p| p.id.clone()));

        let md = mood_def(&store.mood);
        let is_light = store.theme == "light";
        let accent = if is_light { md.accent_light } else { md.accent_dark };
        let on_accent = if is_light {
            md.on_accent_light
        } else {
            md.on_accent_dark
        };
        let tun_mode = store.tun_mode;

        // Background startup: reap orphaned cores, clear stale proxy, warm TLS/caps, refresh sub/account, check updates
        let mgr_bg = mgr.clone();
        let has_auth = store.auth.is_some();
        let has_sub =
            has_auth || store.subscription.is_some() || !store.extra_subscriptions.is_empty();
        let res_tx_upd = res_tx.clone();
        let ctx_upd = cc.egui_ctx.clone();
        rt.spawn(async move {
            let mgr_w = mgr_bg.clone();
            let (_, _) = tokio::join!(clear_system_proxy_async(), async move {
                let _ = tokio::task::spawn_blocking(move || {
                    mgr_w.cleanup_stale_orphans();
                    mgr_w.warm_caches();
                })
                .await;
            });
            if has_sub {
                match mgr_bg.pull_subscription().await {
                    Ok(v) => mgr_bg.emit(AppEvent::Vlist(v)),
                    Err(e) => mgr_bg.emit(AppEvent::VlistError(e)),
                }
            }
            if has_auth {
                let me = mgr_bg.account_refresh_me().await;
                let _ = res_tx_upd.send(UiResult::AccountMeDone(me));
                ctx_upd.request_repaint();
            } else {
                let cfg = mgr_bg.fetch_auth_config(DEFAULT_SERVER).await;
                let _ = res_tx_upd.send(UiResult::AuthConfigDone(cfg));
                ctx_upd.request_repaint();
            }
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
        let port_input = settings.local_port.to_string();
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
            auto_node: store.auto_node,
            selected_id,
            active_id: status.active_id,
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
            kill_switch_active: status.kill_switch_active,
            network: status.network,
            system_proxy: status.system_proxy,
            subscription: status.subscription,
            extra_subscriptions: store.extra_subscriptions,
            favorites: store.favorites,
            sub_info: store.sub_info,
            remote_at: store.remote_at,
            settings,
            port_input,
            settings_dirty_while_running: false,
            connecting_note: String::new(),
            error_text: String::new(),
            error_need_admin: false,
            toggle_seq: 0,
            update_info: None,
            updating: false,
            update_status: None,
            last_sub_refresh: Instant::now(),
            last_meta_refresh: Instant::now(),
            meta_refreshing: false,
            coupon_input: String::new(),
            coupon_busy: false,
            coupon_feedback: None,
            auth_server: store
                .auth
                .as_ref()
                .map(|a| a.server.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_SERVER.to_string()),
            auth: store.auth,
            auth_config: None,
            auth_sessions: Vec::new(),
            auth_tab: AuthTab::Login,
            auth_server_open: false,
            auth_username: String::new(),
            auth_password: String::new(),
            auth_email: String::new(),
            auth_coupon: String::new(),
            auth_recovery_in: String::new(),
            auth_show_pw: false,
            auth_busy: false,
            auth_feedback: None,
            recovery_banner: None,
            recovery_copied_until: None,
            mobile_copied_until: None,
            pw_cur: String::new(),
            pw_new: String::new(),
            pw_revoke_others: true,
            pw_busy: false,
            warp_busy: false,
            page: AppPage::Connect,
            server_filter: ServerFilter::All,
            focus_server_search: false,
            node_search: String::new(),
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
            anim_time: 0.0,
            silk_time: 0.0,
            smooth_energy: 0.28,
            smooth_intensity: silk_target_intensity(false, false, is_light),
            smooth_wave_alpha: 0.0,
            smooth_wave_amp: 0.022,
            smooth_up: 0.0,
            smooth_busy: 0.0,
            smooth_theme: if is_light { 1.0 } else { 0.0 },
            cur_c1: md.c1,
            cur_c2: md.c2,
            cur_c3: md.c3,
            cur_accent: accent,
            cur_on_accent: on_accent,
            target_mouse: [0.5, 0.44],
            smooth_mouse: [0.5, 0.44],
            mode_spring: Spring::new(if tun_mode { 0.0 } else { 1.0 }, 520.0, 34.0),
            btn_scale: Spring::new(1.0, 560.0, 32.0),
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
        self.kill_switch_active = s.kill_switch_active;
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
        if !was_running && self.running {
            self.settings_dirty_while_running = false;
        }
        if !self.auto_node {
            if let Some(aid) = s.active_id {
                self.selected_id = Some(aid);
            }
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
        let auto_node = self.auto_node;
        let selected_id = self.selected_id.clone();
        let _ = update_store_bg(|st| {
            st.locale = locale;
            st.theme = theme;
            st.mood = mood;
            st.auto_node = auto_node;
            st.selected_id = selected_id;
            st.selected_proto = "auto".into();
        });
    }

    fn start_connect(&mut self, ctx: &egui::Context, target_id: String, mode: String) {
        self.toggle_seq += 1;
        let my_seq = self.toggle_seq;
        self.settings_dirty_while_running = false;
        self.clear_error();
        self.connecting_note.clear();
        self.running = false;
        self.busy = true;
        self.settings_dirty_while_running = false;

        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.start_core(&target_id, &mode).await;
            let _ = tx.send(UiResult::ConnectDone { seq: my_seq, res });
            c.request_repaint();
        });
    }

    fn connect_current_target(&mut self, ctx: &egui::Context) {
        if self.profiles.is_empty() {
            self.page = AppPage::Servers;
            self.import_open = true;
            self.set_error(strings(&self.locale).no_node);
            return;
        }
        if self.auto_node {
            let pref = self
                .fastest_profile_id()
                .unwrap_or_else(|| "__auto__".to_string());
            self.start_connect(ctx, pref, "auto".into());
        } else if let Some(p) = self.selected_profile().cloned() {
            self.start_connect(ctx, p.id, "exact".into());
        } else {
            self.start_connect(ctx, "__auto__".into(), "auto".into());
        }
    }

    fn trigger_disconnect(&mut self, ctx: &egui::Context) {
        self.clear_error();
        self.toggle_seq += 1;
        let my_seq = self.toggle_seq;
        self.busy = false;
        self.running = false;
        self.kill_switch_active = false;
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
    }

    fn trigger_toggle(&mut self, ctx: &egui::Context) {
        self.clear_error();
        if self.busy || self.running || self.kill_switch_active {
            self.trigger_disconnect(ctx);
            return;
        }
        self.connect_current_target(ctx);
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
        let target_id = if self.auto_node {
            self.active_id
                .clone()
                .unwrap_or_else(|| "__auto__".to_string())
        } else {
            self.active_id
                .clone()
                .or_else(|| self.selected_id.clone())
                .unwrap_or_else(|| "__auto__".to_string())
        };
        let mode = if self.auto_node {
            "auto".to_string()
        } else {
            "exact".to_string()
        };
        self.toggle_seq += 1;
        let my_seq = self.toggle_seq;
        self.running = false;
        self.busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = match mgr.start_core(&target_id, &mode).await {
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
        let raw = self.import_text.trim().to_string();
        self.trigger_import_raw(ctx, raw);
    }

    fn trigger_import_raw(&mut self, ctx: &egui::Context, input: String) {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return;
        }
        let raw = parse_deep_link(trimmed).unwrap_or_else(|| trimmed.to_string());
        if is_coupon_code(&raw) {
            self.trigger_redeem_coupon_code(ctx, raw);
            return;
        }
        if self.importing {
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
                                    // Refresh primary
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

    fn trigger_meta_refresh(&mut self, ctx: &egui::Context) {
        if self.meta_refreshing
            || self.refreshing
            || (self.auth.is_none() && self.subscription.is_empty())
        {
            return;
        }
        self.meta_refreshing = true;
        self.last_meta_refresh = Instant::now();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.refresh_sub_metadata().await;
            let _ = tx.send(UiResult::MetaRefreshDone(res));
            c.request_repaint();
        });
    }

    fn trigger_fetch_auth_config(&mut self, ctx: &egui::Context) {
        let srv = self.auth_server.clone();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.fetch_auth_config(&srv).await;
            let _ = tx.send(UiResult::AuthConfigDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_login(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        let srv = self.auth_server.clone();
        let u = self.auth_username.trim().to_string();
        let p = self.auth_password.clone();
        if u.is_empty() || p.is_empty() {
            self.auth_feedback = Some((
                "Kullanıcı adı ve şifre girin.".into(),
                false,
                Instant::now() + Duration::from_secs(5),
            ));
            return;
        }
        self.auth_busy = true;
        self.auth_feedback = None;
        self.clear_error();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_login(&srv, &u, &p).await;
            let _ = tx.send(UiResult::AuthSessionDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_register(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        let srv = self.auth_server.clone();
        let u = self.auth_username.trim().to_string();
        let p = self.auth_password.clone();
        let em = self.auth_email.trim().to_string();
        let cp = self.auth_coupon.trim().to_string();
        self.auth_busy = true;
        self.auth_feedback = None;
        self.clear_error();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_register(&srv, &u, &p, &em, &cp).await;
            let _ = tx.send(UiResult::AuthSessionDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_recover(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        let srv = self.auth_server.clone();
        let u = self.auth_username.trim().to_string();
        let rc = self.auth_recovery_in.trim().to_string();
        let np = self.auth_password.clone();
        self.auth_busy = true;
        self.auth_feedback = None;
        self.clear_error();
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_recover(&srv, &u, &rc, &np).await;
            let _ = tx.send(UiResult::AuthSessionDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_refresh_me(&mut self, ctx: &egui::Context) {
        if self.auth_busy || self.auth.is_none() {
            return;
        }
        self.auth_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let _ = mgr.pull_subscription().await.map(|v| mgr.emit(AppEvent::Vlist(v)));
            let res = mgr.account_refresh_me().await;
            let _ = tx.send(UiResult::AccountMeDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_set_warp(&mut self, ctx: &egui::Context, enabled: bool) {
        if self.warp_busy || self.auth.is_none() {
            return;
        }
        self.warp_busy = true;
        if let Some(ref mut info) = self.sub_info {
            info.warp_enabled = enabled;
        }
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_set_warp(enabled).await;
            let _ = tx.send(UiResult::AccountWarpDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_logout(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_logout().await;
            let _ = tx.send(UiResult::AccountLogoutDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_logout_others(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_logout_others().await;
            let _ = tx.send(UiResult::AccountSessionsDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_revoke_session(&mut self, ctx: &egui::Context, sid: String) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_revoke_session(&sid).await;
            let _ = tx.send(UiResult::AccountSessionsDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_change_password(&mut self, ctx: &egui::Context) {
        if self.pw_busy {
            return;
        }
        let cur = self.pw_cur.clone();
        let next = self.pw_new.clone();
        let rev = self.pw_revoke_others;
        if cur.is_empty() || next.len() < 6 {
            self.auth_feedback = Some((
                "Mevcut şifre ve en az 6 karakterli yeni şifre girin.".into(),
                false,
                Instant::now() + Duration::from_secs(5),
            ));
            return;
        }
        self.pw_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_change_password(&cur, &next, rev).await;
            let _ = tx.send(UiResult::AccountPasswordDone(res));
            c.request_repaint();
        });
    }

    fn trigger_account_rotate_mobile(&mut self, ctx: &egui::Context) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.account_rotate_mobile_token().await;
            let _ = tx.send(UiResult::AccountRotateMobileDone(res));
            c.request_repaint();
        });
    }

    fn trigger_redeem_coupon(&mut self, ctx: &egui::Context) {
        let code = self.coupon_input.trim().to_string();
        self.trigger_redeem_coupon_code(ctx, code);
    }

    fn trigger_redeem_coupon_code(&mut self, ctx: &egui::Context, code: String) {
        if self.coupon_busy || code.trim().is_empty() {
            return;
        }
        self.clear_error();
        self.coupon_busy = true;
        let mgr = self.mgr.clone();
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = mgr.redeem_coupon(&code).await;
            let _ = tx.send(UiResult::CouponDone(res));
            c.request_repaint();
        });
    }

    fn trigger_refresh(&mut self, ctx: &egui::Context) {
        if self.refreshing {
            return;
        }
        if self.auth.is_none() && self.subscription.is_empty() && self.extra_subscriptions.is_empty()
        {
            self.page = AppPage::Account;
            self.set_error(strings(&self.locale).need_sub);
            return;
        }
        self.clear_error();
        self.refreshing = true;
        self.last_sub_refresh = Instant::now();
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
                if cur
                    .profiles
                    .iter()
                    .any(|p| p.id == aid && p.source == "remote")
                {
                    mgr.stop_async(true).await;
                }
            }
            let profiles = update_store(|st| {
                st.subscription = None;
                st.sub_info = None;
                st.remote_at = None;
                // Keep local profiles AND profiles belonging to extra subscriptions
                st.profiles.retain(|p| p.source == "local" || !p.sub_name.is_empty());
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
                Some(r) if r.ok => {
                    format!("{} ✓", r.browser.unwrap_or_else(|| "Tarayıcı".into()))
                }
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
            self.auto_node = false;
            self.selected_id = Some(best_id.clone());
            self.page = AppPage::Connect;
            self.save_ui_prefs();
            self.start_connect(ctx, best_id, "exact".into());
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
        let prev = self.settings.clone();
        let core_changed = prev.routing_mode != next.routing_mode
            || prev.dns_preset != next.dns_preset
            || prev.custom_dns != next.custom_dns
            || prev.bypass_domains != next.bypass_domains
            || prev.bypass_apps != next.bypass_apps
            || prev.block_ads != next.block_ads
            || prev.ipv6_enabled != next.ipv6_enabled
            || prev.tun_mtu != next.tun_mtu
            || prev.allow_lan != next.allow_lan
            || prev.local_port != next.local_port;
        if self.running && core_changed {
            self.settings_dirty_while_running = true;
        }
        self.settings = next.clone();
        let next_for_store = next.clone();
        let _ = update_store_bg(|st| {
            st.settings = next_for_store;
        });
        if next.autostart != prev.autostart {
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

    fn trigger_check_update(&mut self, ctx: &egui::Context) {
        let proxy_port = if self.running {
            Some(effective_local_port())
        } else {
            None
        };
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let upd = check_for_update(app_version(), proxy_port).await;
            let _ = tx.send(UiResult::UpdateChecked(upd));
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
        let proxy_port = if self.running {
            Some(effective_local_port())
        } else {
            None
        };
        let tx = self.res_tx.clone();
        let c = ctx.clone();
        self.rt.spawn(async move {
            let res = apply_update(&info, proxy_port).await;
            let _ = tx.send(UiResult::UpdateApplied(res));
            c.request_repaint();
        });
    }

    fn copy_text(&self, ctx: &egui::Context, text: String) {
        ctx.copy_text(text);
    }

    fn pump_events(&mut self, ctx: &egui::Context) {
        for link in crate::take_pending_deep_links() {
            self.page = AppPage::Servers;
            self.trigger_import_raw(ctx, link);
        }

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
                    self.last_sub_refresh = Instant::now();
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
                AppEvent::AccountExpired => {
                    self.auth = None;
                    self.auth_sessions.clear();
                    self.set_error(strings(&self.locale).acct_session_expired);
                }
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
                    self.kill_switch_active = false;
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
                        self.auto_node = false;
                        self.selected_id = Some(nid.clone());
                        self.save_ui_prefs();
                        if !self.busy {
                            self.start_connect(ctx, nid, "exact".into());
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
                            Ok(st) => {
                                self.apply_status(st);
                                if self.auth.is_some() || !self.subscription.is_empty() {
                                    self.trigger_meta_refresh(ctx);
                                }
                            }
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
                            Ok(st) => {
                                self.apply_status(st);
                                if self.auth.is_some() || !self.subscription.is_empty() {
                                    self.trigger_meta_refresh(ctx);
                                }
                            }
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
                            self.last_sub_refresh = Instant::now();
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
                            self.last_sub_refresh = Instant::now();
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
                            self.sync_tray();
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
                    self.sync_tray();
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
                    self.sync_tray();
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
                    self.browser_feedback =
                        Some((msg, Instant::now() + Duration::from_millis(1800)));
                }
                UiResult::PingAllDone(results) => {
                    self.pinging_all = false;
                    for r in results {
                        self.node_pings.insert(r.profile_id, r.latency_ms);
                    }
                    if self.connect_fastest_pending {
                        self.connect_fastest_pending = false;
                        if let Some(best_id) = self.fastest_profile_id() {
                            self.auto_node = false;
                            self.selected_id = Some(best_id.clone());
                            self.page = AppPage::Connect;
                            self.save_ui_prefs();
                            self.start_connect(ctx, best_id, "exact".into());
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
                                .map(|u| u.can_self_update && (cfg!(target_os = "linux") || cfg!(target_os = "windows")))
                                .unwrap_or(false);
                            self.update_status =
                                Some((msg, Instant::now() + Duration::from_secs(5)));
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
                UiResult::MetaRefreshDone(opt) => {
                    self.meta_refreshing = false;
                    if let Some(v) = opt {
                        self.sub_info = v.sub_info;
                    }
                }
                UiResult::CouponDone(res) => {
                    self.coupon_busy = false;
                    match res {
                        Ok((msg, v)) => {
                            self.profiles = v.profiles;
                            self.sub_info = v.sub_info;
                            self.remote_at = v.remote_at;
                            if v.network.is_some() {
                                self.network = v.network;
                            }
                            let latest = load_store();
                            self.subscription = latest
                                .subscription
                                .as_ref()
                                .map(|s| mask_subscription(&s.url))
                                .unwrap_or_default();
                            self.extra_subscriptions = latest.extra_subscriptions;
                            self.last_sub_refresh = Instant::now();
                            self.last_meta_refresh = Instant::now();
                            self.coupon_input.clear();
                            self.import_text.clear();
                            self.import_open = false;
                            if !self
                                .selected_id
                                .as_deref()
                                .map(|id| self.profiles.iter().any(|p| p.id == id))
                                .unwrap_or(false)
                            {
                                self.selected_id = self.profiles.first().map(|p| p.id.clone());
                            }
                            self.coupon_feedback =
                                Some((msg, true, Instant::now() + Duration::from_secs(5)));
                            self.save_ui_prefs();
                            self.sync_tray();
                        }
                        Err(e) => {
                            self.coupon_feedback =
                                Some((e.clone(), false, Instant::now() + Duration::from_secs(6)));
                            self.set_error(&e);
                        }
                    }
                }
                UiResult::AuthConfigDone(res) => {
                    if let Ok(cfg) = res {
                        self.auth_config = Some(cfg);
                    }
                }
                UiResult::AuthSessionDone(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok((me, v)) => {
                            self.auth = Some(me.session);
                            self.auth_sessions = me.sessions;
                            if let Some(rc) = me.recovery_code {
                                self.recovery_banner = Some(rc);
                            }
                            self.profiles = v.profiles;
                            self.sub_info = v.sub_info.or(Some(me.sub_info));
                            self.remote_at = v.remote_at;
                            if v.network.is_some() {
                                self.network = v.network;
                            }
                            self.auth_password.clear();
                            self.auth_coupon.clear();
                            self.auth_recovery_in.clear();
                            self.last_sub_refresh = Instant::now();
                            self.last_meta_refresh = Instant::now();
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
                        Err(e) => {
                            self.auth_feedback =
                                Some((e, false, Instant::now() + Duration::from_secs(7)));
                        }
                    }
                }
                UiResult::AccountMeDone(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok(me) => {
                            self.auth = Some(me.session);
                            self.auth_sessions = me.sessions;
                            self.sub_info = Some(me.sub_info);
                        }
                        Err(e) => {
                            if self.page == AppPage::Account {
                                self.auth_feedback =
                                    Some((e, false, Instant::now() + Duration::from_secs(5)));
                            }
                        }
                    }
                }
                UiResult::AccountWarpDone(res) => {
                    self.warp_busy = false;
                    match res {
                        Ok(me) => {
                            let enabled = me.sub_info.warp_enabled;
                            self.auth = Some(me.session);
                            self.auth_sessions = me.sessions;
                            self.sub_info = Some(me.sub_info);
                            let msg = if enabled {
                                "Cloudflare WARP açıldı."
                            } else {
                                "Cloudflare WARP kapatıldı (direkt VPS çıkışı)."
                            };
                            self.auth_feedback =
                                Some((msg.into(), true, Instant::now() + Duration::from_secs(4)));
                        }
                        Err(e) => {
                            self.auth_feedback =
                                Some((e.clone(), false, Instant::now() + Duration::from_secs(6)));
                            if self.page == AppPage::Connect {
                                self.set_error(&e);
                            }
                        }
                    }
                }
                UiResult::AccountLogoutDone(res) => {
                    self.auth_busy = false;
                    self.auth = None;
                    self.auth_sessions.clear();
                    self.recovery_banner = None;
                    if let Ok(profiles) = res {
                        self.profiles = profiles;
                        if self.subscription.is_empty() {
                            self.sub_info = None;
                            self.remote_at = None;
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
                        self.sync_tray();
                    }
                }
                UiResult::AccountSessionsDone(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok(list) => {
                            self.auth_sessions = list;
                            self.auth_feedback = Some((
                                "Oturum listesi güncellendi.".into(),
                                true,
                                Instant::now() + Duration::from_secs(4),
                            ));
                        }
                        Err(e) => {
                            self.auth_feedback =
                                Some((e, false, Instant::now() + Duration::from_secs(6)));
                        }
                    }
                }
                UiResult::AccountPasswordDone(res) => {
                    self.pw_busy = false;
                    match res {
                        Ok(list) => {
                            self.pw_cur.clear();
                            self.pw_new.clear();
                            if !list.is_empty() {
                                self.auth_sessions = list;
                            }
                            self.auth_feedback = Some((
                                "Şifreniz başarıyla güncellendi.".into(),
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Err(e) => {
                            self.auth_feedback =
                                Some((e, false, Instant::now() + Duration::from_secs(6)));
                        }
                    }
                }
                UiResult::AccountRotateMobileDone(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok(url) => {
                            if let Some(ref mut a) = self.auth {
                                a.mobile_sub_url = url;
                            }
                            self.auth_feedback = Some((
                                "Mobil abonelik linki yenilendi; eski link artık geçersiz.".into(),
                                true,
                                Instant::now() + Duration::from_secs(5),
                            ));
                        }
                        Err(e) => {
                            self.auth_feedback =
                                Some((e, false, Instant::now() + Duration::from_secs(6)));
                        }
                    }
                }
            }
        }
    }

    fn step_animations(&mut self, ctx: &egui::Context, screen: Rect) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_frame = now;
        self.last_dt = dt;

        // Periodic background subscription refresh if enabled
        if self.settings.sub_refresh_hours > 0
            && !self.refreshing
            && (self.auth.is_some()
                || !self.subscription.is_empty()
                || !self.extra_subscriptions.is_empty())
        {
            let interval = Duration::from_secs(u64::from(self.settings.sub_refresh_hours) * 3600);
            if now.duration_since(self.last_sub_refresh) >= interval {
                self.trigger_refresh(ctx);
            }
        }

        // Lightweight HEAD metadata sync every 5 minutes to keep plan/speed/status/devices fresh
        if !self.meta_refreshing
            && !self.refreshing
            && (self.auth.is_some() || !self.subscription.is_empty())
            && now.duration_since(self.last_meta_refresh) >= Duration::from_secs(300)
        {
            self.trigger_meta_refresh(ctx);
        }

        if let Some(pos) = ctx.pointer_hover_pos() {
            self.target_mouse = [
                ((pos.x - screen.left()) / screen.width().max(1.0)).clamp(0.0, 1.0),
                ((pos.y - screen.top()) / screen.height().max(1.0)).clamp(0.0, 1.0),
            ];
        } else {
            self.target_mouse = [0.5, 0.44];
        }
        self.smooth_mouse[0] = exp_smooth(self.smooth_mouse[0], self.target_mouse[0], 12.0, dt);
        self.smooth_mouse[1] = exp_smooth(self.smooth_mouse[1], self.target_mouse[1], 12.0, dt);

        let is_light = self.theme == "light";
        let md = mood_def(&self.mood);
        let target_accent = if is_light {
            md.accent_light
        } else {
            md.accent_dark
        };
        let target_on_accent = if is_light {
            md.on_accent_light
        } else {
            md.on_accent_dark
        };

        self.smooth_theme =
            exp_smooth(self.smooth_theme, if is_light { 1.0 } else { 0.0 }, 15.0, dt);
        self.cur_c1 = smooth_rgb(self.cur_c1, md.c1, 15.0, dt);
        self.cur_c2 = smooth_rgb(self.cur_c2, md.c2, 15.0, dt);
        self.cur_c3 = smooth_rgb(self.cur_c3, md.c3, 15.0, dt);
        self.cur_accent = smooth_rgb(self.cur_accent, target_accent, 15.0, dt);
        self.cur_on_accent = smooth_rgb(self.cur_on_accent, target_on_accent, 15.0, dt);

        let mbps = (self.down_bps as f32 * 8.0) / 1_000_000.0;
        let target_energy = if self.running {
            (0.75 + mbps / 60.0).min(2.0)
        } else if self.busy {
            1.1
        } else {
            0.25
        };
        self.smooth_energy = exp_smooth(self.smooth_energy, target_energy, 8.0, dt);
        self.smooth_intensity = exp_smooth(
            self.smooth_intensity,
            silk_target_intensity(self.running, self.busy, is_light),
            10.0,
            dt,
        );
        self.smooth_wave_alpha = exp_smooth(
            self.smooth_wave_alpha,
            silk_target_wave_alpha(self.running, self.busy, is_light),
            10.0,
            dt,
        );
        self.smooth_wave_amp = exp_smooth(
            self.smooth_wave_amp,
            (0.02 + (mbps * 0.0004).min(0.04)).min(0.06),
            8.0,
            dt,
        );
        self.smooth_up = exp_smooth(
            self.smooth_up,
            if self.running { 1.0 } else { 0.0 },
            11.0,
            dt,
        );
        self.smooth_busy = exp_smooth(
            self.smooth_busy,
            if self.busy { 1.0 } else { 0.0 },
            14.0,
            dt,
        );

        const TIME_WRAP: f32 = 6283.1855;
        self.silk_time = (self.silk_time + dt * 0.45 * self.smooth_energy).rem_euclid(TIME_WRAP);
        self.anim_time = (self.anim_time + dt).rem_euclid(TIME_WRAP);

        self.mode_spring
            .set_target(if self.tun_mode { 0.0 } else { 1.0 });
        self.mode_spring.step(dt);
        self.btn_scale.step(dt);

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
        if self
            .coupon_feedback
            .as_ref()
            .map(|(_, _, t)| now >= *t)
            .unwrap_or(false)
        {
            self.coupon_feedback = None;
        }
        if self
            .auth_feedback
            .as_ref()
            .map(|(_, _, t)| now >= *t)
            .unwrap_or(false)
        {
            self.auth_feedback = None;
        }
        if self.recovery_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.recovery_copied_until = None;
        }
        if self.mobile_copied_until.map(|t| now >= t).unwrap_or(false) {
            self.mobile_copied_until = None;
        }
    }

    fn paint_background(&self, painter: &egui::Painter, rect: Rect, pal: &Palette) {
        if self.settings.ambient_bg {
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
                    intensity: self.smooth_intensity * 0.85,
                    wave_alpha: self.smooth_wave_alpha * 0.85,
                    wave_amp: self.smooth_wave_amp,
                    shift: 0.0,
                    is_light: pal.light,
                    mote_boost: if self.running { 0.30 } else { 0.12 },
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
                return;
            }
        }
        // Calm, clean solid VPN surface by default
        painter.rect_filled(rect, 0.0, rgb_to_color32(pal.bg_rgb, 255));
    }

    // ========================================================================
    // LEFT NAVIGATION SIDEBAR
    // ========================================================================

    fn draw_sidebar(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let t = strings(&self.locale);
        {
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::ZERO, pal.sidebar_bg);
            p.line_segment(
                [rect.right_top(), rect.right_bottom()],
                st(1.0, pal.border),
            );
        }

        let inner = rect.shrink2(Vec2::new(14.0, 18.0));
        let mut s_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::LEFT)),
        );

        // 1. Brand header
        let (brand_rect, _) = s_ui.allocate_exact_size(Vec2::new(inner.width(), 34.0), Sense::hover());
        {
            let p = s_ui.painter();
            let icon_r = Rect::from_min_size(
                Pos2::new(brand_rect.left(), brand_rect.center().y - 14.0),
                Vec2::splat(28.0),
            );
            draw_brand_mark(p, icon_r, pal);

            p.text(
                Pos2::new(icon_r.right() + 10.0, brand_rect.center().y),
                Align2::LEFT_CENTER,
                "Aether",
                font_semi(15.2),
                pal.text,
            );
            p.text(
                Pos2::new(brand_rect.right(), brand_rect.center().y),
                Align2::RIGHT_CENTER,
                format!("v{}", app_version()),
                font_mono(9.6),
                pal.muted,
            );
        }

        s_ui.add_space(18.0);

        // 2. Primary 5 Navigation Items
        let nav_items: [(AppPage, &str); 5] = [
            (AppPage::Connect, t.nav_connect),
            (AppPage::Servers, t.nav_servers),
            (AppPage::Account, t.nav_account),
            (AppPage::Settings, t.nav_settings),
            (AppPage::Diagnostics, t.nav_diagnostics),
        ];

        for (target_page, label) in nav_items {
            let (r, resp) = s_ui.allocate_exact_size(Vec2::new(inner.width(), 38.0), Sense::click());
            let nid = Id::new(("nav_item", target_page as u8));
            let h = self.hover_t(nid, resp.hovered());
            if resp.hovered() {
                s_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let active = self.page == target_page;

            {
                let p = s_ui.painter();
                if active {
                    let fill = blend_tint(
                        pal.well_hover,
                        pal.accent,
                        if pal.light > 0.5 { 0.10 } else { 0.12 },
                    );
                    p.rect_filled(r, CornerRadius::same(8), fill);
                    let bar = Rect::from_min_size(
                        Pos2::new(r.left() + 3.0, r.top() + 9.0),
                        Vec2::new(2.5, r.height() - 18.0),
                    );
                    p.rect_filled(bar, CornerRadius::same(2), pal.accent);
                } else if h > 0.01 {
                    p.rect_filled(
                        r,
                        CornerRadius::same(8),
                        with_alpha(pal.well_hover, (h * 220.0) as u8),
                    );
                }

                let icon_col = if active {
                    pal.accent
                } else {
                    lerp_color(pal.muted, pal.text, h)
                };
                let text_col = if active {
                    pal.text
                } else {
                    lerp_color(pal.sub, pal.text, h)
                };

                let ic = Pos2::new(r.left() + 20.0, r.center().y);
                match target_page {
                    AppPage::Connect => draw_shield_icon(p, ic, 14.0, icon_col),
                    AppPage::Servers => draw_servers_icon(p, ic, 13.5, icon_col),
                    AppPage::Account => draw_account_icon(p, ic, 14.0, icon_col),
                    AppPage::Settings => draw_settings_icon(p, ic, 14.0, icon_col),
                    AppPage::Diagnostics => draw_diag_icon(p, ic, 14.0, icon_col),
                }

                p.text(
                    Pos2::new(r.left() + 36.0, r.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    if active { font_semi(12.5) } else { font_reg(12.5) },
                    text_col,
                );

                // Count badge on Servers
                if target_page == AppPage::Servers && !self.profiles.is_empty() {
                    let cnt = self.profiles.len().to_string();
                    let gal = p.layout_no_wrap(cnt, font_mono(10.0), if active { pal.accent } else { pal.muted });
                    let bw = (gal.size().x + 10.0).max(20.0);
                    let br = Rect::from_min_size(
                        Pos2::new(r.right() - bw - 8.0, r.center().y - 9.0),
                        Vec2::new(bw, 18.0),
                    );
                    p.rect_filled(br, CornerRadius::same(9), pal.well);
                    p.galley(
                        Pos2::new(br.center().x - gal.size().x * 0.5, br.center().y - gal.size().y * 0.5),
                        gal,
                        if active { pal.accent } else { pal.muted },
                    );
                }

                // Signed-in status dot on Account
                if target_page == AppPage::Account && self.auth.is_some() {
                    p.circle_filled(Pos2::new(r.right() - 12.0, r.center().y), 3.4, pal.ok);
                }

                // Pending-reconnect dot on Settings
                if target_page == AppPage::Settings && self.running && self.settings_dirty_while_running {
                    p.circle_filled(Pos2::new(r.right() - 12.0, r.center().y), 3.5, pal.warn);
                }
            }

            if resp.clicked() {
                self.page = target_page;
                if target_page == AppPage::Account {
                    let c = s_ui.ctx().clone();
                    if self.auth.is_some() {
                        self.trigger_account_refresh_me(&c);
                    } else if self.auth_config.is_none() {
                        self.trigger_fetch_auth_config(&c);
                    }
                }
            }
            s_ui.add_space(4.0);
        }

        // 3. Bottom pinned status & quota footer
        let mut foot_y = inner.bottom();

        // Compact live connection status pill at very bottom
        let st_h = 34.0;
        let st_rect = Rect::from_min_size(Pos2::new(inner.left(), foot_y - st_h), Vec2::new(inner.width(), st_h));
        foot_y = st_rect.top() - 8.0;
        {
            let p = s_ui.painter();
            p.rect_filled(st_rect, CornerRadius::same(10), pal.well);
            p.rect_stroke(st_rect, CornerRadius::same(10), st(1.0, pal.border), StrokeKind::Inside);

            let (dot_col, lbl) = if self.kill_switch_active {
                (pal.err, "Kill Switch")
            } else if self.busy {
                (pal.warn, t.busy)
            } else if self.running {
                (pal.ok, t.status_protected)
            } else {
                (pal.muted, t.status_unprotected)
            };
            let dot_c = Pos2::new(st_rect.left() + 13.0, st_rect.center().y);
            if self.running || self.kill_switch_active {
                p.circle_filled(dot_c, 5.5, with_alpha(dot_col, 50));
            }
            p.circle_filled(dot_c, 3.2, dot_col);
            let gal = layout_single_line_ellipsis(
                p,
                lbl,
                font_semi(11.2),
                if self.running { pal.text } else { pal.sub },
                st_rect.width() - 30.0,
            );
            p.galley(
                Pos2::new(st_rect.left() + 24.0, st_rect.center().y - gal.size().y * 0.5),
                gal,
                if self.running { pal.text } else { pal.sub },
            );
        }

        // Compact Package & Quota card right above status pill (when signed in OR subscribed)
        if self.auth.is_some() || !self.subscription.is_empty() {
            if let Some(ref info) = self.sub_info.clone() {
                let (quota_str, exp_str, pct, has_total) = format_quota_info(info, t);
                let (speed_str, has_speed_limit) = format_speed_limit(info, t);
                let user_name_owned = if let Some(ref a) = self.auth {
                    format!("@{}", a.username)
                } else {
                    info.user_name.trim().to_string()
                };
                let user_name = user_name_owned.as_str();
                let plan_name = info.plan.trim();
                let header_line = match (user_name.is_empty(), plan_name.is_empty()) {
                    (false, false) => format!("{user_name} · {plan_name}"),
                    (false, true) => user_name.to_string(),
                    (true, false) => plan_name.to_string(),
                    (true, true) => String::new(),
                };
                let has_user = !header_line.is_empty();
                let q_h = 44.0
                    + if has_user { 15.0 } else { 0.0 }
                    + if has_total { 11.0 } else { 0.0 };
                let q_rect = Rect::from_min_size(Pos2::new(inner.left(), foot_y - q_h), Vec2::new(inner.width(), q_h));
                foot_y = q_rect.top() - 8.0;
                let q_resp = s_ui.interact(q_rect, Id::new("sidebar_quota_card"), Sense::click());
                if q_resp.hovered() {
                    s_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                {
                    let p = s_ui.painter();
                    p.rect_filled(q_rect, CornerRadius::same(10), pal.well);
                    p.rect_stroke(
                        q_rect,
                        CornerRadius::same(10),
                        st(1.0, if q_resp.hovered() { pal.border_strong } else { pal.border }),
                        StrokeKind::Inside,
                    );
                    let mut cy = q_rect.top() + 7.0;
                    if has_user {
                        let ug = layout_single_line_ellipsis(
                            p,
                            &header_line,
                            font_semi(10.4),
                            pal.text,
                            q_rect.width() - 18.0,
                        );
                        p.galley(Pos2::new(q_rect.left() + 9.0, cy), ug, pal.text);
                        cy += 15.0;
                    }
                    let q_col = if has_user { pal.sub } else { pal.text };
                    let qg = layout_single_line_ellipsis(
                        p,
                        &quota_str,
                        font_mono(10.0),
                        q_col,
                        q_rect.width() - 18.0,
                    );
                    p.galley(Pos2::new(q_rect.left() + 9.0, cy), qg, q_col);
                    cy += 15.0;

                    if has_total {
                        let tr = Rect::from_min_size(
                            Pos2::new(q_rect.left() + 9.0, cy + 1.0),
                            Vec2::new(q_rect.width() - 18.0, 4.0),
                        );
                        p.rect_filled(tr, CornerRadius::same(2), pal.border);
                        let (cl, cr) = if pct >= 0.90 {
                            (pal.err, pal.err)
                        } else if pct >= 0.75 {
                            (pal.warn, pal.err)
                        } else {
                            (pal.c1, pal.c2)
                        };
                        let fr = Rect::from_min_size(tr.min, Vec2::new((tr.width() * pct).max(4.0), 4.0));
                        paint_gradient_bar(p, fr, 2.0, cl, cr);
                    }

                    // Bottom row: Speed limit (left) | Expiry (right)
                    let bot_y = q_rect.bottom() - 15.5;
                    let spd_col = if has_speed_limit { pal.warn } else { pal.muted };
                    let max_spd_w = (q_rect.width() - 18.0) * 0.56;
                    let sg = layout_single_line_ellipsis(
                        p,
                        &speed_str,
                        font_mono(9.4),
                        spd_col,
                        max_spd_w,
                    );
                    let sg_w = sg.size().x;
                    p.galley(Pos2::new(q_rect.left() + 9.0, bot_y), sg, spd_col);

                    let rem_w = (q_rect.width() - 24.0 - sg_w).max(32.0);
                    let eg = layout_single_line_ellipsis(
                        p,
                        &exp_str,
                        font_mono(9.2),
                        pal.muted,
                        rem_w,
                    );
                    p.galley(Pos2::new(q_rect.right() - 9.0 - eg.size().x, bot_y), eg, pal.muted);
                }
                if q_resp.clicked() {
                    self.page = if self.auth.is_some() {
                        AppPage::Account
                    } else {
                        AppPage::Servers
                    };
                }
            }
        }

        // Update available pill (if new release exists)
        if let Some(ref upd) = self.update_info.clone() {
            let u_h = 28.0;
            let u_rect = Rect::from_min_size(Pos2::new(inner.left(), foot_y - u_h), Vec2::new(inner.width(), u_h));
            let u_resp = s_ui
                .interact(u_rect, Id::new("sidebar_update_pill"), Sense::click())
                .on_hover_text(t.update_tip);
            if u_resp.hovered() && !self.updating {
                s_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = s_ui.painter();
                p.rect_filled(u_rect, CornerRadius::same(9), with_alpha(pal.accent, 22));
                p.rect_stroke(u_rect, CornerRadius::same(9), st(1.0, with_alpha(pal.accent, 115)), StrokeKind::Inside);
                let lbl = if self.updating {
                    t.update_busy.to_string()
                } else {
                    format!("↑ v{}", upd.latest)
                };
                let gal = layout_single_line_ellipsis(p, &lbl, font_mono(10.5), pal.accent, u_rect.width() - 14.0);
                p.galley(
                    Pos2::new(u_rect.center().x - gal.size().x * 0.5, u_rect.center().y - gal.size().y * 0.5),
                    gal,
                    pal.accent,
                );
            }
            if u_resp.clicked() && !self.updating {
                let c = s_ui.ctx().clone();
                self.trigger_apply_update(&c);
            }
        }
    }

    // ========================================================================
    // CONTEXTUAL BANNERS (Kill Switch / MEB SSL / Error)
    // ========================================================================

    fn draw_banners(&mut self, ui: &mut Ui, width: f32, pal: &Palette) {
        let t = strings(&self.locale);

        // Kill Switch Banner
        if self.kill_switch_active {
            egui::Frame::NONE
                .fill(pal.err_bg)
                .stroke(st(1.0, pal.err_border))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(egui::Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    let inner_w = (width - 28.0).max(160.0);
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if pill_btn(ui, t.release_kill_switch, pal.err, Color32::WHITE, None).clicked() {
                                let c = ui.ctx().clone();
                                self.trigger_disconnect(&c);
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                                ui.label(
                                    RichText::new(t.status_kill_switch)
                                        .font(font_semi(11.8))
                                        .color(pal.err),
                                );
                            });
                        });
                    });
                });
            ui.add_space(8.0);
        }

        // MEB / SSL Inspection Banner
        if let Some(net) = self.network.clone() {
            if net.mitm {
                let is_enc = self.active_profile().map(|p| p.meta.encrypted).unwrap_or(false);
                let has_xh = self.profiles.iter().any(|x| x.meta.net == "xhttp");
                let has_pins = !net.pins.is_empty();

                egui::Frame::NONE
                    .fill(pal.card_bg)
                    .stroke(st(1.0, if is_enc { pal.border_strong } else { pal.warn_border }))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_width((width - 28.0).max(160.0));
                        ui.horizontal(|ui| {
                            let badge_txt = if is_enc { t.priv_e2e_mitm } else { t.priv_mitm_warn };
                            let col = if is_enc { pal.ok } else { pal.warn };
                            ui.label(RichText::new(badge_txt).font(font_semi(11.5)).color(col));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let toggle_lbl = if self.mitm_expanded { t.mitm_hide } else { t.mitm_details };
                                if pill_btn(ui, toggle_lbl, pal.well, pal.text, Some(pal.border_strong)).clicked() {
                                    self.mitm_expanded = !self.mitm_expanded;
                                }
                                if !is_enc && has_xh {
                                    if pill_btn(ui, t.switch_xh, pal.accent, pal.on_accent, None).clicked() && !self.busy {
                                        if let Some(xh_prof) = self.profiles.iter().find(|p| p.meta.net == "xhttp").cloned() {
                                            self.auto_node = false;
                                            self.selected_id = Some(xh_prof.id.clone());
                                            self.save_ui_prefs();
                                            if self.running {
                                                let c = ui.ctx().clone();
                                                self.start_connect(&c, xh_prof.id, "exact".into());
                                            }
                                        }
                                    }
                                }
                            });
                        });

                        if self.mitm_expanded {
                            ui.add_space(6.0);
                            let desc = mitm_desc(&self.locale, &net.issuer, is_enc, has_pins);
                            ui.label(RichText::new(desc).font(font_reg(11.0)).color(pal.sub));
                            if has_pins {
                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(net.pins.join("\n"))
                                            .font(font_mono(10.0))
                                            .color(pal.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let lbl = if self.pins_copied_until.is_some() { t.copied } else { t.copy_pins };
                                        if pill_btn(ui, lbl, pal.well, pal.text, Some(pal.border_strong)).clicked() {
                                            self.copy_text(ui.ctx(), net.pins.join("\n"));
                                            self.pins_copied_until = Some(Instant::now() + Duration::from_millis(1400));
                                        }
                                    });
                                });
                            }
                        }
                    });
                ui.add_space(8.0);
            }
        }

        // Smart Package Alert Banner (quota / expiry / suspended / device_limit / AKK)
        if let Some(ref info) = self.sub_info {
            if let Some((alert_msg, is_critical)) = compute_package_alert(info, t) {
                let (bg, border, dot_col, txt_col) = if is_critical {
                    (pal.err_bg, pal.err_border, pal.err, pal.text)
                } else {
                    (pal.card_bg, pal.warn_border, pal.warn, pal.text)
                };
                egui::Frame::NONE
                    .fill(bg)
                    .stroke(st(1.0, border))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.set_width((width - 28.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dot_r.center(), 3.2, dot_col);
                            ui.label(RichText::new(alert_msg).font(font_semi(11.4)).color(txt_col));
                        });
                    });
                ui.add_space(8.0);
            }
        }

        // Error Banner
        if !self.error_text.is_empty() {
            let err_copy = self.error_text.clone();
            let need_admin = self.error_need_admin;
            egui::Frame::NONE
                .fill(pal.err_bg)
                .stroke(st(1.0, pal.err_border))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(egui::Margin::symmetric(14, 7))
                .show(ui, |ui| {
                    let inner_w = (width - 28.0).max(160.0);
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_x_btn(ui, Id::new("err_close_x"), pal, t.close_tip).clicked() {
                                self.clear_error();
                            }
                            if need_admin
                                && pill_btn(ui, t.elevate, pal.accent, pal.on_accent, None).clicked()
                            {
                                if !self.mgr.relaunch_admin() {
                                    self.set_error(t.admin_denied);
                                }
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                ui.painter().circle_filled(dot_r.center(), 3.2, pal.err);
                                ui.label(RichText::new(err_copy).font(font_reg(11.8)).color(pal.text));
                            });
                        });
                    });
                });
            ui.add_space(8.0);
        }
    }

    // ========================================================================
    // PAGE 1: CONNECT (ULTRA-CLEAN VPN HOME)
    // ========================================================================

    fn draw_connect_page(&mut self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let telemetry_h = if self.running { 118.0 } else { 0.0 };
        let stack_h = 28.0 + 18.0 + 172.0 + 24.0 + 62.0 + 16.0 + 36.0 + if self.running { 20.0 + telemetry_h } else { 0.0 };
        if rect.height() < stack_h + 16.0 {
            egui::ScrollArea::vertical()
                .id_salt("page_connect_scroll")
                .max_height(rect.height().max(120.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (inner_r, _) = ui.allocate_exact_size(
                        Vec2::new((rect.width() - 8.0).max(240.0), stack_h + 16.0),
                        Sense::hover(),
                    );
                    self.draw_connect_stack(ui, inner_r, stack_h, pal);
                });
        } else {
            self.draw_connect_stack(ui, rect, stack_h, pal);
        }
    }

    fn draw_connect_stack(&mut self, ui: &mut Ui, rect: Rect, stack_h: f32, pal: &Palette) {
        let t = strings(&self.locale);
        let cx = rect.center().x;

        // Calculate clean vertical stack height so everything sits balanced in center
        let mut y = (rect.center().y - stack_h * 0.5).max(rect.top() + 8.0);

        // 1. Clean Top Context Pill (Status + Encryption)
        let ap = self.active_profile();
        let is_enc = ap.map(|x| x.meta.encrypted).unwrap_or(false);
        let is_real = ap.map(|x| x.meta.net == "reality").unwrap_or(false);
        let status_txt = if self.busy {
            if self.connecting_note.is_empty() {
                t.busy.to_string()
            } else {
                self.connecting_note.clone()
            }
        } else if self.running {
            let enc_lbl = if is_real {
                t.priv_direct
            } else if is_enc {
                t.priv_e2e
            } else {
                t.priv_tls
            };
            format!("{}  —  {}", t.status_protected, enc_lbl)
        } else {
            t.status_unprotected.to_string()
        };

        {
            let p = ui.painter();
            let gal = layout_single_line_ellipsis(
                p,
                &status_txt,
                font_semi(11.4),
                if self.running { pal.text } else { pal.sub },
                (rect.width() - 64.0).max(160.0),
            );
            let pw = gal.size().x + 34.0;
            let pr = Rect::from_center_size(Pos2::new(cx, y + 14.0), Vec2::new(pw, 28.0));
            let bd = if self.running {
                with_alpha(pal.ok, 110)
            } else {
                pal.border
            };
            p.rect_filled(pr, CornerRadius::same(14), pal.card_bg);
            p.rect_stroke(pr, CornerRadius::same(14), st(1.0, bd), StrokeKind::Inside);

            let dot_col = if self.running {
                pal.ok
            } else if self.busy {
                pal.warn
            } else {
                pal.muted
            };
            let dot_c = Pos2::new(pr.left() + 14.0, pr.center().y);
            if self.running || self.busy {
                let pulse = 0.5 + 0.5 * (self.anim_time * 2.8).sin();
                p.circle_filled(dot_c, 5.0 + pulse * 1.4, with_alpha(dot_col, 44));
            }
            p.circle_filled(dot_c, 3.1, dot_col);
            p.galley(
                Pos2::new(pr.left() + 24.0, pr.center().y - gal.size().y * 0.5),
                gal,
                if self.running { pal.text } else { pal.sub },
            );
        }
        y += 46.0;

        // 2. SIGNATURE PRECISION AETHER SHIELD DIAL (Calibrated 24-tick outer ring + tactile inner instrument)
        let dial_size = 172.0;
        let btn_center = Pos2::new(cx, y + dial_size * 0.5);
        let btn_hit = Rect::from_center_size(btn_center, Vec2::splat(dial_size));
        let btn_resp = ui.interact(btn_hit, Id::new("vpn_power_btn"), Sense::click());
        let hovered = btn_resp.hovered();
        let pressed = btn_resp.is_pointer_button_down_on();
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        self.btn_scale.set_target(if pressed {
            0.965
        } else if hovered {
            1.015
        } else {
            1.0
        });
        let bh = self.hover_t(Id::new("vpn_power_btn_h"), hovered);
        let s = self.btn_scale.value;
        let r_inner = 67.0 * s;
        let r_ticks_in = 76.0;
        let r_ticks_out = 82.0;

        {
            let p = ui.painter();
            let ring_col = if self.running {
                pal.accent
            } else if self.busy {
                pal.warn
            } else {
                lerp_color(pal.border_strong, pal.accent, bh * 0.72)
            };

            // Calibrated 24-tick instrument ring
            for i in 0..24 {
                let a = (i as f32 / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let is_cardinal = i % 6 == 0;
                let r0 = r_ticks_in;
                let r1 = if is_cardinal { r_ticks_out + 2.5 } else { r_ticks_out };
                let tick_col = if self.running {
                    with_alpha(pal.accent, if is_cardinal { 205 } else { 105 })
                } else if self.busy {
                    let phase = ((self.anim_time * 3.2 - a).cos() * 0.5 + 0.5).powf(3.0);
                    lerp_color(with_alpha(pal.border_strong, 120), pal.warn, phase)
                } else {
                    let base_a = if is_cardinal { 115 } else { 52 };
                    lerp_color(
                        with_alpha(pal.text, base_a),
                        with_alpha(pal.accent, if is_cardinal { 170 } else { 95 }),
                        bh * 0.65,
                    )
                };
                p.line_segment(
                    [
                        Pos2::new(btn_center.x + a.cos() * r0, btn_center.y + a.sin() * r0),
                        Pos2::new(btn_center.x + a.cos() * r1, btn_center.y + a.sin() * r1),
                    ],
                    st(if is_cardinal { 1.5 } else { 1.0 }, tick_col),
                );
            }

            // Quiet radial aura only when protected or connecting
            let glow_k = self.smooth_up.max(self.smooth_busy * 0.75);
            if glow_k > 0.02 {
                let glow_col = if self.busy && !self.running { pal.warn } else { pal.accent };
                p.circle_filled(btn_center, r_inner + 12.0, with_alpha(glow_col, (18.0 * glow_k) as u8));
            }

            // Elevation contact shadow
            let shadow = Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 24 } else { 115 }),
            };
            p.add(shadow.as_shape(
                Rect::from_center_size(btn_center, Vec2::splat(r_inner * 2.0)),
                CornerRadius::same(r_inner.round().clamp(0.0, 255.0) as u8),
            ));

            // Tactile circular surface + crisp recessed inner bezel
            let fill = if self.running {
                blend_tint(pal.card_bg, pal.accent, if pal.light > 0.5 { 0.11 } else { 0.13 })
            } else {
                lerp_color(pal.card_bg, pal.well_hover, bh * 0.45)
            };
            p.circle_filled(btn_center, r_inner, fill);
            p.circle_stroke(btn_center, r_inner, st(if self.running { 2.0 } else { 1.25 }, ring_col));
            p.circle_stroke(
                btn_center,
                r_inner - 6.0,
                st(1.0, with_alpha(if self.running { pal.accent } else { pal.text }, if pal.light > 0.5 { 22 } else { 18 })),
            );

            // Sweeping arc while connecting
            if self.smooth_busy > 0.03 {
                let a = self.anim_time * 3.1;
                draw_rounded_arc(
                    p,
                    btn_center,
                    r_inner + 0.5,
                    a,
                    std::f32::consts::PI * 0.72,
                    28,
                    2.5,
                    with_alpha(pal.warn, (235.0 * self.smooth_busy) as u8),
                );
            }

            // Crisp power glyph
            let icon_col = if self.running {
                pal.accent
            } else if self.busy {
                pal.warn
            } else {
                lerp_color(pal.text, pal.accent, bh * 0.65)
            };
            draw_power_icon(p, btn_center + Vec2::new(0.0, -16.0 * s), 15.5 * s, 2.2, icon_col);

            // Primary dial label + live elapsed clock when protected
            let main_lbl = if self.busy {
                t.busy
            } else if self.running {
                if hovered { t.disconnect_btn } else { t.up }
            } else {
                t.go
            };
            p.text(
                btn_center + Vec2::new(0.0, 17.0 * s),
                Align2::CENTER_CENTER,
                main_lbl,
                font_semi(13.2),
                pal.text,
            );
            if self.busy {
                p.text(
                    btn_center + Vec2::new(0.0, 33.0 * s),
                    Align2::CENTER_CENTER,
                    t.cancel_connect_btn,
                    font_reg(10.0),
                    pal.muted,
                );
            } else if self.running {
                p.text(
                    btn_center + Vec2::new(0.0, 33.0 * s),
                    Align2::CENTER_CENTER,
                    fmt_duration(true, self.connected_at),
                    font_mono(10.2),
                    pal.sub,
                );
            }
        }
        if btn_resp.clicked() {
            let c = ui.ctx().clone();
            self.trigger_toggle(&c);
        }
        y += dial_size + 24.0;

        // 3. SINGLE ACTIVE SERVER SELECTOR CARD (Zero confusion — replaces 6-proto ribbon!)
        let card_w = (rect.width() - 32.0).min(460.0).max(260.0);
        let card_h = 62.0;
        let card_rect = Rect::from_center_size(Pos2::new(cx, y + card_h * 0.5), Vec2::new(card_w, card_h));

        if self.profiles.is_empty() {
            // Clean empty state CTA (points directly to Aether Account Sign-In!)
            let cta_resp = ui.interact(card_rect, Id::new("empty_server_card"), Sense::click());
            if cta_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            paint_accent_pill(p, card_rect, 13.0, pal);
            let cta_label = if self.auth.is_none() {
                t.account_empty_cta
            } else {
                t.empty_cta
            };
            p.text(
                card_rect.center(),
                Align2::CENTER_CENTER,
                cta_label,
                font_semi(13.5),
                pal.on_accent,
            );
            if cta_resp.clicked() {
                if self.auth.is_none() {
                    self.page = AppPage::Account;
                } else {
                    self.page = AppPage::Servers;
                    self.import_open = true;
                }
            }
        } else {
            let srv_resp = ui.interact(card_rect, Id::new("active_server_card"), Sense::click());
            let sh = self.hover_t(Id::new("active_server_card_h"), srv_resp.hovered());
            if srv_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            let (title, subtitle, badge_opt) = if self.auto_node {
                let sub = if self.running {
                    if let Some(ap) = self.active_profile() {
                        format!("{} · {}", ap.name, ap.meta.proto)
                    } else {
                        t.auto_node_desc.to_string()
                    }
                } else {
                    t.auto_node_desc.to_string()
                };
                (t.auto_node_title.to_string(), sub, Some("AUTO".to_string()))
            } else if let Some(sp) = self.selected_profile() {
                let ping_s = self
                    .node_pings
                    .get(&sp.id)
                    .and_then(|o| *o)
                    .map(|ms| format!("{ms}ms"));
                let (tag_txt, _) = node_tag_info(sp, t);
                let sub = format!("{} · {}", sp.meta.proto, sp.domain);
                (sp.name.clone(), sub, Some(ping_s.unwrap_or_else(|| tag_txt.to_string())))
            } else {
                (t.pick.to_string(), String::new(), None)
            };

            {
                let p = ui.painter();
                let bd = lerp_color(pal.border, pal.accent, sh * 0.7);
                paint_pillow(p, card_rect, 13.0, pal, Some(bd));

                // Status dot
                let dot_c = Pos2::new(card_rect.left() + 18.0, card_rect.center().y);
                let dot_col = if self.running { pal.ok } else { pal.accent };
                p.circle_filled(dot_c, 4.0, dot_col);

                // Right "Değiştir ›" button label
                let chg_gal = p.layout_no_wrap(t.change_server_btn.into(), font_semi(11.2), lerp_color(pal.sub, pal.accent, sh));
                let right_reserve = chg_gal.size().x + 34.0;
                p.galley(
                    Pos2::new(card_rect.right() - right_reserve + 8.0, card_rect.center().y - chg_gal.size().y * 0.5),
                    chg_gal,
                    lerp_color(pal.sub, pal.accent, sh),
                );
                draw_chevron_right(
                    p,
                    Pos2::new(card_rect.right() - 16.0, card_rect.center().y),
                    9.0,
                    lerp_color(pal.muted, pal.accent, sh),
                );

                // Optional small badge left of Change
                let mut badge_w = 0.0;
                if let Some(ref btxt) = badge_opt {
                    let bgal = p.layout_no_wrap(btxt.clone(), font_mono(9.8), pal.accent);
                    let bw = bgal.size().x + 12.0;
                    let br = Rect::from_min_size(
                        Pos2::new(card_rect.right() - right_reserve - bw - 4.0, card_rect.center().y - 10.0),
                        Vec2::new(bw, 20.0),
                    );
                    p.rect_filled(br, CornerRadius::same(8), with_alpha(pal.accent, 22));
                    p.galley(
                        Pos2::new(br.center().x - bgal.size().x * 0.5, br.center().y - bgal.size().y * 0.5),
                        bgal,
                        pal.accent,
                    );
                    badge_w = bw + 10.0;
                }

                let text_x = card_rect.left() + 34.0;
                let max_tx = (card_rect.width() - 34.0 - right_reserve - badge_w - 8.0).max(80.0);
                let t_gal = layout_single_line_ellipsis(p, &title, font_semi(13.0), pal.text, max_tx);
                p.galley(Pos2::new(text_x, card_rect.top() + 12.0), t_gal, pal.text);

                let s_gal = layout_single_line_ellipsis(p, &subtitle, font_reg(11.0), pal.muted, max_tx);
                p.galley(Pos2::new(text_x, card_rect.bottom() - 24.0), s_gal, pal.muted);
            }

            if srv_resp.clicked() {
                self.page = AppPage::Servers;
            }
        }
        y += card_h + 16.0;

        // 4. Compact Tunnel Mode Switch + Contextual Assistant Button + Quick WARP Toggle
        let sw_w = 244.0;
        let show_install = self.can_install_tun_service && !self.tun_passwordless;
        let show_browser = !self.tun_mode && self.running;
        let show_warp = self.auth.is_some()
            && self
                .sub_info
                .as_ref()
                .map(|i| {
                    (!i.server_warp_mode.is_empty() && i.server_warp_mode != "off")
                        || (!i.warp_mode.is_empty() && i.warp_mode != "off")
                })
                .unwrap_or(false);
        let extra_btn_w = if show_install {
            162.0
        } else if show_browser {
            158.0
        } else {
            0.0
        };
        let warp_btn_w = if show_warp { 114.0 } else { 0.0 };
        let row_total_w = sw_w
            + if warp_btn_w > 0.0 { 10.0 + warp_btn_w } else { 0.0 }
            + if extra_btn_w > 0.0 { 10.0 + extra_btn_w } else { 0.0 };
        let row_x = cx - row_total_w * 0.5;
        let row_h = 34.0;

        let sw_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(sw_w, row_h));
        paint_pillow(ui.painter(), sw_rect, 11.0, pal, Some(pal.border));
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
        let tun_resp = ui.interact(tun_cell, Id::new("mode_tun_btn"), Sense::click());
        let proxy_resp = ui.interact(proxy_cell, Id::new("mode_proxy_btn"), Sense::click());
        if tun_resp.hovered() || proxy_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        {
            let p = ui.painter();
            let tun_prox = (1.0 - self.mode_spring.value).clamp(0.0, 1.0);
            let proxy_prox = self.mode_spring.value.clamp(0.0, 1.0);
            paint_accent_pill(p, sw_slider, 8.0, pal);
            p.text(
                tun_cell.center(),
                Align2::CENTER_CENTER,
                t.tun_btn,
                font_semi(11.4),
                lerp_color(pal.sub, pal.on_accent, tun_prox),
            );
            p.text(
                proxy_cell.center(),
                Align2::CENTER_CENTER,
                t.proxy_btn,
                font_semi(11.4),
                lerp_color(pal.sub, pal.on_accent, proxy_prox),
            );
        }
        if tun_resp.clicked() {
            let c = ui.ctx().clone();
            self.trigger_set_tun(&c, true);
        }
        if proxy_resp.clicked() {
            let c = ui.ctx().clone();
            self.trigger_set_tun(&c, false);
        }

        let mut next_x = sw_rect.right() + 10.0;

        if show_warp {
            let warp_on = self
                .sub_info
                .as_ref()
                .map(|i| i.warp_enabled)
                .unwrap_or(true);
            let w_rect = Rect::from_min_size(Pos2::new(next_x, y), Vec2::new(warp_btn_w, row_h));
            let w_resp = ui.interact(w_rect, Id::new("connect_warp_toggle"), Sense::click());
            if w_resp.hovered() && !self.warp_busy {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = ui.painter();
                let bd = if warp_on {
                    with_alpha(pal.ok, if w_resp.hovered() { 185 } else { 115 })
                } else if w_resp.hovered() {
                    pal.border_strong
                } else {
                    pal.border
                };
                paint_pillow(p, w_rect, 11.0, pal, Some(bd));
                let dot_col = if self.warp_busy {
                    pal.warn
                } else if warp_on {
                    pal.ok
                } else {
                    pal.muted
                };
                p.circle_filled(Pos2::new(w_rect.left() + 14.0, w_rect.center().y), 3.3, dot_col);
                let lbl = if self.warp_busy {
                    t.warp_pill_busy
                } else if warp_on {
                    t.warp_pill_on
                } else {
                    t.warp_pill_off
                };
                let fg = if warp_on { pal.text } else { pal.sub };
                let g = layout_single_line_ellipsis(p, lbl, font_semi(11.2), fg, warp_btn_w - 28.0);
                p.galley(
                    Pos2::new(w_rect.left() + 24.0, w_rect.center().y - g.size().y * 0.5),
                    g,
                    fg,
                );
            }
            if w_resp.clicked() && !self.warp_busy {
                let c = ui.ctx().clone();
                self.trigger_account_set_warp(&c, !warp_on);
            }
            next_x = w_rect.right() + 10.0;
        }

        if show_install {
            let lbl = if self.installing_tun { t.setup_tun_busy } else { t.setup_tun };
            let r_btn = Rect::from_min_size(Pos2::new(next_x, y), Vec2::new(extra_btn_w, row_h));
            let resp = ui.interact(r_btn, Id::new("connect_setup_tun"), Sense::click());
            if resp.hovered() && !self.installing_tun {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            paint_pillow(p, r_btn, 11.0, pal, Some(if resp.hovered() { pal.accent } else { pal.border_strong }));
            let g = layout_single_line_ellipsis(p, lbl, font_semi(11.2), pal.text, extra_btn_w - 16.0);
            p.galley(Pos2::new(r_btn.center().x - g.size().x * 0.5, r_btn.center().y - g.size().y * 0.5), g, pal.text);
            if resp.clicked() && !self.installing_tun {
                let c = ui.ctx().clone();
                self.trigger_install_tun(&c);
            }
        } else if show_browser {
            let lbl = self
                .browser_feedback
                .as_ref()
                .map(|(s, _)| s.as_str())
                .unwrap_or(t.browser);
            let r_btn = Rect::from_min_size(Pos2::new(next_x, y), Vec2::new(extra_btn_w, row_h));
            let resp = ui.interact(r_btn, Id::new("connect_launch_browser"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let p = ui.painter();
            paint_pillow(p, r_btn, 11.0, pal, Some(with_alpha(pal.accent, 145)));
            let g = layout_single_line_ellipsis(p, lbl, font_semi(11.2), pal.accent, extra_btn_w - 16.0);
            p.galley(Pos2::new(r_btn.center().x - g.size().x * 0.5, r_btn.center().y - g.size().y * 0.5), g, pal.accent);
            if resp.clicked() {
                let c = ui.ctx().clone();
                self.trigger_launch_browser(&c);
            }
        }

        y += row_h + 18.0;

        // 5. CONNECTED TELEMETRY STRIP (ONLY shown when running — keeps idle view ultra-clean!)
        if self.running {
            let tel_w = (rect.width() - 32.0).min(520.0).max(280.0);
            let tel_h = 110.0;
            let tel_rect = Rect::from_center_size(Pos2::new(cx, y + tel_h * 0.5), Vec2::new(tel_w, tel_h));
            paint_pillow(ui.painter(), tel_rect, 14.0, pal, Some(pal.border_strong));

            // Row 1 inside telemetry: Exit IP + Geo (clickable copy) | Latency | Session duration
            let top_y = tel_rect.top() + 21.0;
            let copied = self.ip_copied_until.is_some();
            let ip_display = if copied {
                t.copied.to_string()
            } else if let Some(ref geo) = self.exit_geo {
                let loc = match (geo.country_code.is_empty(), geo.city.is_empty()) {
                    (false, false) => format!("{} {} · ", geo.country_code, geo.city),
                    (false, true) => format!("{} · ", geo.country_code),
                    (true, false) => format!("{} · ", geo.city),
                    (true, true) => String::new(),
                };
                format!("{loc}{}", self.exit_ip)
            } else if !self.exit_ip.is_empty() {
                self.exit_ip.clone()
            } else {
                "—".to_string()
            };

            let speed_cap_pill = self.sub_info.as_ref().and_then(|info| {
                if info.speed_limit_mbps > 0 {
                    let (lbl, _) = format_speed_limit(info, t);
                    if info.status.eq_ignore_ascii_case("akk") {
                        Some(lbl)
                    } else {
                        Some(format!("≤ {lbl}"))
                    }
                } else {
                    None
                }
            });

            let ip_frac = if speed_cap_pill.is_some() { 0.45 } else { 0.58 };
            let ip_rect = Rect::from_min_size(
                Pos2::new(tel_rect.left() + 14.0, tel_rect.top() + 9.0),
                Vec2::new((tel_w * ip_frac).max(120.0), 24.0),
            );
            let ip_resp = ui
                .interact(ip_rect, Id::new("connect_exit_ip"), Sense::click())
                .on_hover_text(t.ip_copy_tip);
            if ip_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            {
                let p = ui.painter();
                let ig = layout_single_line_ellipsis(
                    p,
                    &ip_display,
                    font_mono(11.4),
                    if copied { pal.accent } else { pal.text },
                    ip_rect.width() - 24.0,
                );
                let ig_w = ig.size().x;
                p.galley(Pos2::new(ip_rect.left(), top_y - ig.size().y * 0.5), ig, if copied { pal.accent } else { pal.text });
                if !copied && !self.exit_ip.is_empty() {
                    draw_copy_glyph(
                        p,
                        Pos2::new(ip_rect.left() + ig_w + 12.0, top_y),
                        if ip_resp.hovered() { pal.accent } else { pal.muted },
                    );
                }

                // Right side: Ping ms + optional Package Speed Limit pill
                let mut right_x = tel_rect.right() - 16.0;
                if self.latency_ms > 0 {
                    let lat_col = if self.latency_ms < 75 {
                        pal.ok
                    } else if self.latency_ms < 160 {
                        pal.warn
                    } else {
                        pal.err
                    };
                    let ping_txt = format!("{} ms", self.latency_ms);
                    let pg = p.layout_no_wrap(ping_txt, font_mono(11.2), lat_col);
                    let pw = pg.size().x;
                    p.galley(Pos2::new(right_x - pw, top_y - pg.size().y * 0.5), pg, lat_col);
                    right_x -= pw + 10.0;
                }
                if let Some(ref cap_txt) = speed_cap_pill {
                    let cg = p.layout_no_wrap(cap_txt.clone(), font_mono(9.8), pal.warn);
                    let pill_w = cg.size().x + 12.0;
                    let pill_r = Rect::from_min_size(
                        Pos2::new(right_x - pill_w, top_y - 9.0),
                        Vec2::new(pill_w, 18.0),
                    );
                    p.rect_filled(pill_r, CornerRadius::same(6), with_alpha(pal.warn, 24));
                    p.rect_stroke(pill_r, CornerRadius::same(6), st(1.0, with_alpha(pal.warn, 85)), StrokeKind::Inside);
                    p.galley(
                        Pos2::new(pill_r.left() + 6.0, pill_r.center().y - cg.size().y * 0.5),
                        cg,
                        pal.warn,
                    );
                }

                // Divider hairline
                let div_y = tel_rect.top() + 40.0;
                p.line_segment(
                    [Pos2::new(tel_rect.left() + 14.0, div_y), Pos2::new(tel_rect.right() - 14.0, div_y)],
                    st(1.0, pal.border),
                );

                // Row 2: Download | Sparkline | Upload (expressive Inter-Light tabular speed readouts)
                let lx = tel_rect.left() + 16.0;
                let rx = tel_rect.right() - 16.0;
                p.text(Pos2::new(lx, div_y + 14.0), Align2::LEFT_CENTER, t.down_label, font_reg(10.2), pal.muted);
                p.text(Pos2::new(lx, div_y + 35.0), Align2::LEFT_CENTER, fmt_speed(true, self.down_bps), font_light(18.5), pal.text);
                p.text(
                    Pos2::new(lx, div_y + 55.0),
                    Align2::LEFT_CENTER,
                    fmt_session_bytes(self.total_down),
                    font_mono(9.8),
                    pal.muted,
                );

                p.text(Pos2::new(rx, div_y + 14.0), Align2::RIGHT_CENTER, t.up_label, font_reg(10.2), pal.muted);
                p.text(Pos2::new(rx, div_y + 35.0), Align2::RIGHT_CENTER, fmt_speed(true, self.up_bps), font_light(18.5), pal.text);
                p.text(
                    Pos2::new(rx, div_y + 55.0),
                    Align2::RIGHT_CENTER,
                    fmt_session_bytes(self.total_up),
                    font_mono(9.8),
                    pal.muted,
                );

                let chart_l = tel_rect.left() + 132.0;
                let chart_r = tel_rect.right() - 132.0;
                if chart_r - chart_l > 40.0 {
                    let chart_r_box = Rect::from_min_max(
                        Pos2::new(chart_l, div_y + 10.0),
                        Pos2::new(chart_r, tel_rect.bottom() - 10.0),
                    );
                    draw_sparkline(
                        p,
                        chart_r_box,
                        pal,
                        true,
                        self.anim_time,
                        &self.hist_down,
                        &self.hist_up,
                    );
                }
            }
            if ip_resp.clicked() && !self.exit_ip.is_empty() {
                self.copy_text(ui.ctx(), self.exit_ip.clone());
                self.ip_copied_until = Some(Instant::now() + Duration::from_millis(1400));
            }
        }
    }

    // ========================================================================
    // PAGE 2: SERVERS (FULL-WIDTH CLEAN SERVER & SUBSCRIPTION MANAGER)
    // ========================================================================

    fn draw_servers_page(
        &mut self,
        ui: &mut Ui,
        width: f32,
        avail_bottom: f32,
        pal: &Palette,
        actions: &mut Vec<PageAction>,
    ) {
        let t = strings(&self.locale);
        let box_w = (width - 6.0).max(200.0);

        // 1. Page Header with Refresh + Add actions
        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(box_w, 42.0), Sense::hover());
        {
            let p = ui.painter();
            p.text(Pos2::new(hdr_rect.left(), hdr_rect.top() + 2.0), Align2::LEFT_TOP, t.nav_servers, font_semi(18.0), pal.text);
            let sub_txt = if self.refreshing || self.importing {
                t.fetching.to_string()
            } else if !self.subscription.is_empty() {
                let sync_t = format_sync_time(self.remote_at.as_deref());
                if sync_t.is_empty() {
                    self.subscription.clone()
                } else {
                    format!("{} · {}", self.subscription, sync_t)
                }
            } else {
                t.servers_subtitle.to_string()
            };
            let sgal = layout_single_line_ellipsis(p, &sub_txt, font_reg(11.2), pal.muted, (box_w - 190.0).max(80.0));
            p.galley(Pos2::new(hdr_rect.left(), hdr_rect.top() + 25.0), sgal, pal.muted);
        }

        let mut hdr_btns = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(hdr_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        hdr_btns.spacing_mut().item_spacing.x = 6.0;
        if pill_btn(
            &mut hdr_btns,
            t.add_sub_btn,
            if self.import_open { pal.accent } else { pal.well_hover },
            if self.import_open { pal.on_accent } else { pal.text },
            if self.import_open { None } else { Some(pal.border_strong) },
        )
        .on_hover_text(t.add_tip)
        .clicked()
        {
            self.import_open = !self.import_open;
        }
        let ref_lbl = if self.refreshing { t.fetching } else { t.refresh_sub_btn };
        if pill_btn(&mut hdr_btns, ref_lbl, pal.well, pal.text, Some(pal.border_strong))
            .on_hover_text(t.refresh_tip)
            .clicked()
        {
            let c = hdr_btns.ctx().clone();
            self.trigger_refresh(&c);
        }

        ui.add_space(10.0);

        // 2. Subscription Package Summary Card (when subscribed)
        if !self.subscription.is_empty() {
            if let Some(ref info) = self.sub_info.clone() {
                let (q_str, e_str, pct, has_total) = format_quota_info(info, t);
                let (spd_str, has_spd) = format_speed_limit(info, t);
                let reset_lbl = format_quota_reset(info, t);
                let card_h = match (has_total, reset_lbl.is_some()) {
                    (true, true) => 102.0,
                    (true, false) | (false, true) => 90.0,
                    (false, false) => 80.0,
                };
                let (card_rect, _) = ui.allocate_exact_size(Vec2::new(box_w, card_h), Sense::hover());

                let armed = self.confirm_clear_until.is_some();
                let lbl = if armed { t.clear_sub_confirm } else { t.clear_sub };
                let lbl_gal = ui.painter().layout_no_wrap(lbl.into(), font_reg(10.8), if armed { pal.err } else { pal.muted });
                let link_rect = Rect::from_min_size(
                    Pos2::new(card_rect.right() - 12.0 - lbl_gal.size().x, card_rect.top() + 8.0),
                    Vec2::new(lbl_gal.size().x, 16.0),
                );
                let lresp = ui.interact(link_rect, Id::new("clear_sub_link"), Sense::click());
                if lresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                {
                    let p = ui.painter();
                    p.rect_filled(card_rect, CornerRadius::same(12), pal.card_bg);
                    p.rect_stroke(card_rect, CornerRadius::same(12), st(1.0, pal.border), StrokeKind::Inside);

                    // Top row: Account name (or masked sub) + Plan pill + Devices pill | Unlink
                    let acct = if !info.user_name.trim().is_empty() {
                        info.user_name.trim()
                    } else {
                        self.subscription.as_str()
                    };
                    let plan_lbl = info.plan.trim();
                    let dev_lbl = if info.max_devices > 0 {
                        format!("{}/{} {}", info.devices_used, info.max_devices, t.pkg_devices_unit)
                    } else if info.devices_used > 0 {
                        format!("{} {}", info.devices_used, t.pkg_devices_unit)
                    } else {
                        String::new()
                    };
                    let mut badges_w = 0.0;
                    if !plan_lbl.is_empty() {
                        let pg = p.layout_no_wrap(plan_lbl.into(), font_mono(9.5), pal.accent);
                        badges_w += pg.size().x + 18.0;
                    }
                    if !dev_lbl.is_empty() {
                        let dg = p.layout_no_wrap(dev_lbl.clone(), font_mono(9.5), pal.sub);
                        badges_w += dg.size().x + 18.0;
                    }
                    let acct_max_w = (box_w - lbl_gal.size().x - badges_w - 42.0).max(70.0);
                    let agal = layout_single_line_ellipsis(p, acct, font_semi(11.6), pal.text, acct_max_w);
                    let mut pill_x = card_rect.left() + 13.0 + agal.size().x + 8.0;
                    p.galley(Pos2::new(card_rect.left() + 13.0, card_rect.top() + 8.5), agal, pal.text);

                    if !plan_lbl.is_empty() {
                        let pg = p.layout_no_wrap(plan_lbl.into(), font_mono(9.4), pal.accent);
                        let pw = pg.size().x + 12.0;
                        let pr = Rect::from_min_size(Pos2::new(pill_x, card_rect.top() + 7.5), Vec2::new(pw, 17.0));
                        p.rect_filled(pr, CornerRadius::same(7), with_alpha(pal.accent, 24));
                        p.rect_stroke(pr, CornerRadius::same(7), st(1.0, with_alpha(pal.accent, 80)), StrokeKind::Inside);
                        p.galley(Pos2::new(pr.left() + 6.0, pr.center().y - pg.size().y * 0.5), pg, pal.accent);
                        pill_x += pw + 6.0;
                    }
                    if !dev_lbl.is_empty() {
                        let dev_full = info.max_devices > 0 && info.devices_used >= info.max_devices;
                        let dc = if dev_full { pal.err } else { pal.sub };
                        let dg = p.layout_no_wrap(dev_lbl, font_mono(9.4), dc);
                        let dw = dg.size().x + 12.0;
                        let dr = Rect::from_min_size(Pos2::new(pill_x, card_rect.top() + 7.5), Vec2::new(dw, 17.0));
                        let bg = if dev_full { pal.err_bg } else { pal.well };
                        let bd = if dev_full { pal.err_border } else { pal.border };
                        p.rect_filled(dr, CornerRadius::same(7), bg);
                        p.rect_stroke(dr, CornerRadius::same(7), st(1.0, bd), StrokeKind::Inside);
                        p.galley(Pos2::new(dr.left() + 6.0, dr.center().y - dg.size().y * 0.5), dg, dc);
                    }

                    p.text(
                        Pos2::new(link_rect.right(), link_rect.center().y),
                        Align2::RIGHT_CENTER,
                        lbl,
                        font_reg(10.8),
                        if armed || lresp.hovered() { pal.err } else { pal.muted },
                    );

                    // Divider under header
                    let div_y = card_rect.top() + 31.0;
                    p.line_segment(
                        [Pos2::new(card_rect.left() + 12.0, div_y), Pos2::new(card_rect.right() - 12.0, div_y)],
                        st(1.0, pal.border),
                    );

                    // 3-column stat grid: Quota | Speed Limit | Expiry
                    let inner_l = card_rect.left() + 13.0;
                    let inner_w = (box_w - 26.0).max(150.0);
                    let col_w = inner_w / 3.0;
                    let lbl_y = div_y + 8.0;
                    let val_y = div_y + 23.0;

                    // Vertical subtle separators
                    for i in 1..3 {
                        let sx = inner_l + col_w * (i as f32) - 6.0;
                        p.line_segment(
                            [Pos2::new(sx, div_y + 8.0), Pos2::new(sx, card_rect.bottom() - 10.0)],
                            st(1.0, pal.border),
                        );
                    }

                    // Col 1: Quota (+ progress bar + reset period)
                    let c1_x = inner_l;
                    let c1_w = (col_w - 14.0).max(50.0);
                    p.text(Pos2::new(c1_x, lbl_y), Align2::LEFT_TOP, t.pkg_quota, font_mono(9.0), pal.muted);
                    let qg = layout_single_line_ellipsis(p, &q_str, font_semi(12.0), pal.text, c1_w);
                    p.galley(Pos2::new(c1_x, val_y), qg, pal.text);
                    let mut extra_y = val_y + 18.0;
                    if has_total {
                        let tr = Rect::from_min_size(Pos2::new(c1_x, extra_y), Vec2::new(c1_w, 4.0));
                        p.rect_filled(tr, CornerRadius::same(2), pal.border);
                        let (cl, cr) = if pct >= 0.90 {
                            (pal.err, pal.err)
                        } else if pct >= 0.75 {
                            (pal.warn, pal.err)
                        } else {
                            (pal.c1, pal.c2)
                        };
                        let fr = Rect::from_min_size(tr.min, Vec2::new((tr.width() * pct).max(4.0), 4.0));
                        paint_gradient_bar(p, fr, 2.0, cl, cr);
                        extra_y += 8.0;
                    }
                    if let Some(rl) = reset_lbl {
                        let rg = layout_single_line_ellipsis(p, rl, font_reg(9.3), pal.muted, c1_w);
                        p.galley(Pos2::new(c1_x, extra_y), rg, pal.muted);
                    }

                    // Col 2: Speed Limit
                    let c2_x = inner_l + col_w + 4.0;
                    let c2_w = (col_w - 14.0).max(50.0);
                    let spd_col = if has_spd { pal.warn } else { pal.ok };
                    p.text(Pos2::new(c2_x, lbl_y), Align2::LEFT_TOP, t.pkg_speed, font_mono(9.0), pal.muted);
                    let sg = layout_single_line_ellipsis(p, &spd_str, font_semi(12.2), spd_col, c2_w);
                    p.galley(Pos2::new(c2_x, val_y), sg, spd_col);

                    // Col 3: Expiry
                    let c3_x = inner_l + col_w * 2.0 + 4.0;
                    let c3_w = (col_w - 8.0).max(50.0);
                    let exp_col = if e_str == t.expired { pal.err } else { pal.text };
                    p.text(Pos2::new(c3_x, lbl_y), Align2::LEFT_TOP, t.pkg_expiry, font_mono(9.0), pal.muted);
                    let eg = layout_single_line_ellipsis(p, &e_str, font_semi(12.0), exp_col, c3_w);
                    p.galley(Pos2::new(c3_x, val_y), eg, exp_col);
                }

                if lresp.clicked() {
                    if armed {
                        let c = ui.ctx().clone();
                        self.trigger_clear_sub(&c);
                    } else {
                        self.confirm_clear_until = Some(Instant::now() + Duration::from_secs(3));
                    }
                }
            } else {
                let (card_rect, _) = ui.allocate_exact_size(Vec2::new(box_w, 34.0), Sense::hover());
                {
                    let p = ui.painter();
                    p.rect_filled(card_rect, CornerRadius::same(10), pal.card_bg);
                    p.rect_stroke(card_rect, CornerRadius::same(10), st(1.0, pal.border), StrokeKind::Inside);
                    let left_info = format!("{} · {}", t.nodes_pill, self.profiles.len());
                    let gal = layout_single_line_ellipsis(p, &left_info, font_mono(11.0), pal.sub, (box_w - 150.0).max(80.0));
                    p.galley(Pos2::new(card_rect.left() + 12.0, card_rect.center().y - gal.size().y * 0.5), gal, pal.sub);
                }
                let armed = self.confirm_clear_until.is_some();
                let lbl = if armed { t.clear_sub_confirm } else { t.clear_sub };
                let lbl_gal = ui.painter().layout_no_wrap(lbl.into(), font_reg(11.0), if armed { pal.err } else { pal.muted });
                let link_rect = Rect::from_min_size(
                    Pos2::new(card_rect.right() - 12.0 - lbl_gal.size().x, card_rect.center().y - 8.0),
                    Vec2::new(lbl_gal.size().x, 16.0),
                );
                let lresp = ui.interact(link_rect, Id::new("clear_sub_link"), Sense::click());
                if lresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().text(
                    Pos2::new(link_rect.right(), link_rect.center().y),
                    Align2::RIGHT_CENTER,
                    lbl,
                    font_reg(11.0),
                    if armed || lresp.hovered() { pal.err } else { pal.muted },
                );
                if lresp.clicked() {
                    if armed {
                        let c = ui.ctx().clone();
                        self.trigger_clear_sub(&c);
                    } else {
                        self.confirm_clear_until = Some(Instant::now() + Duration::from_secs(3));
                    }
                }
            }
            ui.add_space(6.0);

            // Compact inline Coupon Redeem bar (top-up / plan upgrade)
            egui::Frame::NONE
                .fill(pal.card_bg)
                .stroke(st(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let inner_w = (box_w - 20.0).max(160.0);
                    ui.set_width(inner_w);
                    ui.horizontal(|ui| {
                        let btn_lbl = if self.coupon_busy { t.coupon_busy } else { t.coupon_btn };
                        let te_w = (inner_w - 92.0).max(110.0);
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.coupon_input)
                                .desired_width(te_w)
                                .font(font_mono(11.0))
                                .hint_text(t.coupon_placeholder),
                        );
                        let enter_hit = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        let clicked = pill_btn(
                            ui,
                            btn_lbl,
                            if self.coupon_busy { pal.well } else { pal.accent },
                            if self.coupon_busy { pal.muted } else { pal.on_accent },
                            None,
                        )
                        .clicked();
                        if (clicked || enter_hit) && !self.coupon_busy {
                            let c = ui.ctx().clone();
                            self.trigger_redeem_coupon(&c);
                        }
                    });
                    if let Some((ref msg, ok, _)) = self.coupon_feedback {
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(msg)
                                .font(font_reg(10.6))
                                .color(if ok { pal.ok } else { pal.err }),
                        );
                    }
                });
            ui.add_space(8.0);
        }

        // Server live metadata badges & extra subscriptions
        if let Some(ref info) = self.sub_info.clone() {
            draw_server_meta_badges(ui, box_w, info, pal, t);
        }
        if !self.extra_subscriptions.is_empty() {
            let extras = self.extra_subscriptions.clone();
            draw_extra_subs_list(ui, box_w, &extras, pal, t, actions);
        }

        // 3. Inline Import Card
        if self.import_open {
            egui::Frame::NONE
                .fill(pal.card_bg)
                .stroke(st(1.0, with_alpha(pal.accent, 155)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(14, 11))
                .show(ui, |ui| {
                    ui.set_width((box_w - 28.0).max(160.0));
                    ui.label(RichText::new(t.import_label).font(font_semi(11.5)).color(pal.text));
                    ui.add_space(5.0);
                    let te_resp = ui.add(
                        TextEdit::multiline(&mut self.import_text)
                            .desired_rows(2)
                            .desired_width((box_w - 32.0).max(140.0))
                            .font(font_mono(11.0))
                            .hint_text(t.import_placeholder),
                    );
                    if te_resp.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)) {
                        let c = ui.ctx().clone();
                        self.trigger_import(&c);
                    }
                    ui.add_space(7.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new((box_w - 28.0).max(140.0), 26.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if pill_btn(ui, t.import_action, pal.accent, pal.on_accent, None).clicked() {
                                let c = ui.ctx().clone();
                                self.trigger_import(&c);
                            }
                            if pill_btn(ui, t.cancel_btn, pal.well, pal.text, Some(pal.border_strong)).clicked() {
                                self.import_open = false;
                            }
                        },
                    );
                });
            ui.add_space(10.0);
        }

        // 4. Search + Ping/Fastest/Sort Toolbar + Filter Chips
        if !self.profiles.is_empty() {
            let focus_now = std::mem::replace(&mut self.focus_server_search, false);
            draw_nodes_search_bar(ui, box_w, &mut self.node_search, focus_now, pal, t);
            ui.add_space(7.0);

            let has_any_ping = self.node_pings.values().any(|v| v.is_some());
            draw_nodes_toolbar(
                ui,
                box_w,
                self.pinging_all,
                self.sort_by_ping,
                !self.profiles.is_empty(),
                has_any_ping,
                pal,
                t,
                actions,
            );
            ui.add_space(7.0);

            // Filter chips row: All | Favorites | MEB/E2E | Direct
            let fav_count = self
                .profiles
                .iter()
                .filter(|p| self.favorites.iter().any(|f| f == &p.id))
                .count();
            let fav_lbl = if fav_count > 0 {
                format!("{} ({})", t.filter_favs, fav_count)
            } else {
                t.filter_favs.to_string()
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                for (flt, lbl) in [
                    (ServerFilter::All, t.filter_all.to_string()),
                    (ServerFilter::Favorites, fav_lbl),
                    (ServerFilter::Meb, t.filter_meb.to_string()),
                    (ServerFilter::Direct, t.filter_direct.to_string()),
                ] {
                    let active = self.server_filter == flt;
                    if seg_btn(ui, &lbl, active, pal).clicked() {
                        self.server_filter = flt;
                    }
                }
            });
            ui.add_space(9.0);
        }

        // 5. Scrollable Full-Width Server List
        let list_top = ui.cursor().top();
        let list_h = (avail_bottom - list_top - 6.0).max(120.0);

        let q_lower = self.node_search.trim().to_ascii_lowercase();
        let favs_ref = &self.favorites;
        let filter_kind = self.server_filter;
        let mut profiles_snapshot: Vec<Profile> = self
            .profiles
            .iter()
            .filter(|p| {
                match filter_kind {
                    ServerFilter::All => {}
                    ServerFilter::Favorites => {
                        if !favs_ref.iter().any(|f| f == &p.id) {
                            return false;
                        }
                    }
                    ServerFilter::Meb => {
                        if !(p.meta.net == "xhttp" || p.meta.encrypted) {
                            return false;
                        }
                    }
                    ServerFilter::Direct => {
                        if p.meta.net != "reality" {
                            return false;
                        }
                    }
                }
                if !q_lower.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {}",
                        p.name, p.domain, p.meta.proto, p.meta.net, p.sub_name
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

        let sel_id = self
            .selected_id
            .clone()
            .or_else(|| self.profiles.first().map(|p| p.id.clone()))
            .unwrap_or_default();

        egui::ScrollArea::vertical()
            .id_salt("page_servers_scroll")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.profiles.is_empty() {
                    ui.add_space(32.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(t.empty).font(font_reg(12.5)).color(pal.sub));
                        ui.add_space(12.0);
                        if pill_btn(ui, t.empty_cta, pal.accent, pal.on_accent, None).clicked() {
                            self.import_open = true;
                        }
                    });
                    return;
                }

                let row_w = (box_w - 8.0).max(200.0);

                // Pinned top option: AUTOMATIC (Best Route) — shown when All filter & empty search
                if self.server_filter == ServerFilter::All && q_lower.is_empty() {
                    let (auto_rect, auto_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 54.0), Sense::click());
                    let ah = self.hover_t(Id::new("auto_node_row"), auto_resp.hovered());
                    if auto_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let is_auto = self.auto_node;
                    {
                        let p = ui.painter();
                        let bg = if is_auto {
                            blend_tint(pal.card_bg, pal.accent, if pal.light > 0.5 { 0.10 } else { 0.14 })
                        } else {
                            lerp_color(pal.card_bg, pal.well_hover, ah)
                        };
                        let bd = if is_auto {
                            with_alpha(pal.accent, 155)
                        } else {
                            lerp_color(pal.border, pal.border_strong, ah)
                        };
                        p.rect_filled(auto_rect, CornerRadius::same(12), bg);
                        p.rect_stroke(auto_rect, CornerRadius::same(12), st(1.0, bd), StrokeKind::Inside);
                        if is_auto {
                            let bar = Rect::from_min_size(
                                Pos2::new(auto_rect.left() + 4.0, auto_rect.top() + 12.0),
                                Vec2::new(2.8, auto_rect.height() - 24.0),
                            );
                            p.rect_filled(bar, CornerRadius::same(2), pal.accent);
                        }
                        let dot_col = if is_auto && self.running { pal.ok } else if is_auto { pal.accent } else { pal.muted };
                        p.circle_filled(Pos2::new(auto_rect.left() + 19.0, auto_rect.center().y), 3.6, dot_col);

                        let tag_gal = p.layout_no_wrap("AUTO".into(), font_mono(9.8), pal.accent);
                        let tw = tag_gal.size().x + 14.0;
                        let tr = Rect::from_min_size(
                            Pos2::new(auto_rect.right() - 12.0 - tw, auto_rect.center().y - 10.0),
                            Vec2::new(tw, 20.0),
                        );
                        p.rect_filled(tr, CornerRadius::same(9), with_alpha(pal.accent, 22));
                        p.galley(
                            Pos2::new(tr.center().x - tag_gal.size().x * 0.5, tr.center().y - tag_gal.size().y * 0.5),
                            tag_gal,
                            pal.accent,
                        );

                        let tx = auto_rect.left() + 33.0;
                        let max_tx = (tr.left() - tx - 10.0).max(80.0);
                        let ng = layout_single_line_ellipsis(p, t.auto_node_title, font_semi(12.6), pal.text, max_tx);
                        p.galley(Pos2::new(tx, auto_rect.top() + 9.0), ng, pal.text);
                        let dg = layout_single_line_ellipsis(p, t.auto_node_desc, font_reg(10.6), pal.muted, max_tx);
                        p.galley(Pos2::new(tx, auto_rect.bottom() - 20.0), dg, pal.muted);
                    }
                    if auto_resp.clicked() && !self.busy {
                        actions.push(PageAction::SelectAutoNode);
                    }
                    ui.add_space(7.0);
                }

                if profiles_snapshot.is_empty() {
                    ui.add_space(22.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(t.no_search_match)
                                .font(font_reg(11.8))
                                .color(pal.muted),
                        );
                    });
                    return;
                }

                for prof in &profiles_snapshot {
                    let is_sel = !self.auto_node && prof.id == sel_id;
                    let is_fav = self.favorites.iter().any(|f| f == &prof.id);
                    let is_conn = self.running && self.active_id.as_deref() == Some(prof.id.as_str());
                    let is_local = prof.source == "local";
                    let actions_w = 56.0 + if is_local { 30.0 } else { 0.0 };
                    let main_w = (row_w - actions_w).max(160.0);

                    ui.horizontal(|ui| {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(main_w, 54.0), Sense::click());
                        let row_id = Id::new(("node_row", &prof.id));
                        let rh = self.hover_t(row_id, resp.hovered());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let rp = ui.painter();
                        let base_bg = if is_sel || is_conn {
                            blend_tint(
                                pal.card_bg,
                                pal.accent,
                                if pal.light > 0.5 { 0.09 } else { 0.13 },
                            )
                        } else {
                            lerp_color(pal.card_bg, pal.well_hover, rh)
                        };
                        let bd = if is_sel || is_conn {
                            with_alpha(pal.accent, 145)
                        } else {
                            lerp_color(pal.border, pal.border_strong, rh)
                        };
                        rp.rect_filled(rect, CornerRadius::same(12), base_bg);
                        if is_sel || is_conn {
                            let bar_r = Rect::from_min_size(
                                Pos2::new(rect.left() + 4.0, rect.top() + 12.0),
                                Vec2::new(2.8, rect.height() - 24.0),
                            );
                            rp.rect_filled(bar_r, CornerRadius::same(2), if is_conn { pal.ok } else { pal.accent });
                        }
                        rp.rect_stroke(rect, CornerRadius::same(12), st(1.0, bd), StrokeKind::Inside);

                        let dot_pos = Pos2::new(rect.left() + 19.0, rect.center().y);
                        let dot_col = if is_conn {
                            pal.ok
                        } else if is_sel {
                            pal.accent
                        } else {
                            lerp_color(with_alpha(pal.text, 64), pal.sub, rh)
                        };
                        if is_conn {
                            rp.circle_filled(dot_pos, 5.6, with_alpha(pal.ok, 48));
                        }
                        rp.circle_filled(dot_pos, 3.3, dot_col);

                        let (tag_text, tag_accent) = node_tag_info(prof, t);
                        let tag_col = if tag_accent { pal.accent } else { pal.sub };
                        let tag_gal = rp.layout_no_wrap(tag_text.into(), font_mono(9.8), tag_col);
                        let tag_w = tag_gal.size().x + 14.0;
                        let tag_rect = Rect::from_min_size(
                            Pos2::new(rect.right() - 10.0 - tag_w, rect.center().y - 10.0),
                            Vec2::new(tag_w, 20.0),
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
                            tag_rect.left() - 6.0,
                            rect.center().y,
                            self.node_pings.get(&prof.id),
                            self.pinging_all,
                            pal,
                        );

                        let text_x = rect.left() + 33.0;
                        let max_tx = (tag_rect.left() - ping_w - text_x - 10.0).max(60.0);
                        let name_gal = layout_single_line_ellipsis(rp, &prof.name, font_semi(12.5), pal.text, max_tx);
                        rp.galley(Pos2::new(text_x, rect.top() + 9.0), name_gal, pal.text);

                        let source_lbl = if is_local {
                            t.local_source_tag
                        } else if !prof.sub_name.is_empty() {
                            prof.sub_name.as_str()
                        } else {
                            ""
                        };
                        let sub_str = if source_lbl.is_empty() {
                            format!("{} · {}", prof.meta.proto, prof.domain)
                        } else {
                            format!("{} · {} · {}", prof.meta.proto, prof.domain, source_lbl)
                        };
                        let sub_gal = layout_single_line_ellipsis(rp, &sub_str, font_mono(10.0), pal.muted, max_tx);
                        rp.galley(Pos2::new(text_x, rect.bottom() - 20.0), sub_gal, pal.muted);

                        if resp.clicked() && !self.busy {
                            actions.push(PageAction::SelectNode(prof.id.clone()));
                        } else if resp.secondary_clicked() {
                            actions.push(PageAction::PingOne(prof.id.clone()));
                        }

                        if draw_star_btn(
                            ui,
                            Id::new(("fav_node", &prof.id)),
                            is_fav,
                            pal,
                            if is_fav { t.fav_rem_tip } else { t.fav_add_tip },
                        )
                        .clicked()
                        {
                            actions.push(PageAction::ToggleFavorite(prof.id.clone()));
                        }
                        if draw_qr_btn(ui, Id::new(("qr_node", &prof.id)), pal, t.qr_tip).clicked() {
                            actions.push(PageAction::ShowQr(prof.id.clone()));
                        }
                        if is_local
                            && icon_x_btn(ui, Id::new(("del_node", &prof.id)), pal, t.remove_node)
                                .clicked()
                        {
                            actions.push(PageAction::DeleteNode(prof.id.clone()));
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(12.0);
            });

        // Subtle scroll fade at bottom
        let fade_h = 16.0;
        let fade_rect = Rect::from_min_max(
            Pos2::new(ui.min_rect().left(), (list_top + list_h - fade_h).max(list_top)),
            Pos2::new(ui.min_rect().left() + box_w, list_top + list_h),
        );
        let bg_col = rgb_to_color32(pal.bg_rgb, 255);
        paint_vertical_fade_rect(
            ui.painter(),
            fade_rect,
            with_alpha(bg_col, 0),
            with_alpha(bg_col, 220),
        );
    }

    fn dispatch_actions(&mut self, ctx: &egui::Context, actions: Vec<PageAction>) {
        for act in actions {
            match act {
                PageAction::SelectAutoNode => {
                    self.auto_node = true;
                    self.save_ui_prefs();
                    self.page = AppPage::Connect;
                    if self.running {
                        self.connect_current_target(ctx);
                    }
                }
                PageAction::SelectNode(nid) => {
                    self.auto_node = false;
                    self.selected_id = Some(nid.clone());
                    self.save_ui_prefs();
                    self.page = AppPage::Connect;
                    if self.running && self.active_id.as_deref() != Some(nid.as_str()) {
                        self.start_connect(ctx, nid, "exact".into());
                    }
                }
                PageAction::DeleteNode(did) => self.trigger_remove_profile(ctx, did),
                PageAction::PingAll => self.trigger_ping_all(ctx),
                PageAction::PingOne(pid) => self.trigger_ping_one(ctx, pid),
                PageAction::ConnectFastest => self.trigger_connect_fastest(ctx),
                PageAction::ToggleSortByPing => self.sort_by_ping = !self.sort_by_ping,
                PageAction::SaveSettings(next) => self.trigger_save_settings(ctx, next),
                PageAction::ReconnectNow => {
                    if self.running && !self.busy {
                        self.connect_current_target(ctx);
                    }
                }
                PageAction::SetLocale(loc) => {
                    self.locale = loc;
                    self.tray.set_locale(&self.locale);
                    self.save_ui_prefs();
                }
                PageAction::SetTheme(th) => {
                    self.theme = th;
                    self.save_ui_prefs();
                }
                PageAction::SetMood(md) => {
                    self.mood = md;
                    self.save_ui_prefs();
                }
                PageAction::InstallTun => self.trigger_install_tun(ctx),
                PageAction::RepairNetwork => self.trigger_repair_network(ctx),
                PageAction::CheckUpdate => self.trigger_check_update(ctx),
                PageAction::ApplyUpdate => self.trigger_apply_update(ctx),
                PageAction::RunDiagnostics => self.trigger_run_diagnostics(ctx),
                PageAction::CopyLogs => {
                    self.copy_text(ctx, self.mgr.dump_logs());
                    self.logs_copied_until = Some(Instant::now() + Duration::from_millis(1400));
                }
                PageAction::ClearLogs => self.mgr.clear_logs(),
                PageAction::ToggleFavorite(fid) => self.trigger_toggle_favorite(fid),
                PageAction::ShowQr(qid) => {
                    if let Some(prof) = self.profiles.iter().find(|p| p.id == qid) {
                        let uri = profile_to_share_uri(prof);
                        self.qr_modal = Some((prof.name.clone(), uri));
                        self.qr_copied_until = None;
                    }
                }
                PageAction::RemoveExtraSub(idx) => self.trigger_remove_extra_sub(ctx, idx),
                PageAction::AccountLogin => self.trigger_account_login(ctx),
                PageAction::AccountRegister => self.trigger_account_register(ctx),
                PageAction::AccountRecover => self.trigger_account_recover(ctx),
                PageAction::AccountRefreshMe => self.trigger_account_refresh_me(ctx),
                PageAction::AccountLogout => self.trigger_account_logout(ctx),
                PageAction::AccountLogoutOthers => self.trigger_account_logout_others(ctx),
                PageAction::AccountRevokeSession(sid) => self.trigger_account_revoke_session(ctx, sid),
                PageAction::AccountChangePassword => self.trigger_account_change_password(ctx),
                PageAction::AccountRotateMobile => self.trigger_account_rotate_mobile(ctx),
                PageAction::AccountShowMobileQr => {
                    if let Some(ref a) = self.auth {
                        if !a.mobile_sub_url.trim().is_empty() {
                            self.qr_modal = Some((
                                format!("@{} — Mobil Abonelik", a.username),
                                a.mobile_sub_url.clone(),
                            ));
                            self.qr_copied_until = None;
                        }
                    }
                }
                PageAction::AccountCopyMobileLink => {
                    if let Some(url) = self.auth.as_ref().map(|a| a.mobile_sub_url.clone()) {
                        if !url.trim().is_empty() {
                            self.copy_text(ctx, url);
                            self.mobile_copied_until =
                                Some(Instant::now() + Duration::from_millis(1400));
                        }
                    }
                }
                PageAction::AccountCopyRecovery => {
                    if let Some(code) = self.recovery_banner.clone() {
                        self.copy_text(ctx, code);
                        self.recovery_copied_until =
                            Some(Instant::now() + Duration::from_millis(1400));
                    }
                }
                PageAction::AccountDismissRecovery => {
                    self.recovery_banner = None;
                }
                PageAction::AccountRedeemCoupon => self.trigger_redeem_coupon(ctx),
                PageAction::AccountGoExternalSub => {
                    self.page = AppPage::Servers;
                    self.import_open = true;
                }
                PageAction::AccountFetchConfig => self.trigger_fetch_auth_config(ctx),
                PageAction::AccountSetWarp(enabled) => self.trigger_account_set_warp(ctx, enabled),
            }
        }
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

        // Auto-connect on launch if enabled
        if self.auto_connect_pending && !self.busy && !self.running {
            self.auto_connect_pending = false;
            self.connect_current_target(ctx);
        }

        // Close-to-tray when VPN is connected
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

        // Global keyboard shortcuts
        let mut toggle_vpn_shortcut = false;
        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                if self.qr_modal.is_some() {
                    self.qr_modal = None;
                } else if self.import_open {
                    self.import_open = false;
                }
            }
            if i.modifiers.command {
                if i.key_pressed(Key::Num1) {
                    self.page = AppPage::Connect;
                } else if i.key_pressed(Key::Num2) {
                    self.page = AppPage::Servers;
                } else if i.key_pressed(Key::Num3) {
                    self.page = AppPage::Account;
                } else if i.key_pressed(Key::Num4) || i.key_pressed(Key::Comma) {
                    self.page = AppPage::Settings;
                } else if i.key_pressed(Key::Num5) {
                    self.page = AppPage::Diagnostics;
                } else if i.key_pressed(Key::K) {
                    self.page = AppPage::Servers;
                    self.focus_server_search = true;
                } else if i.key_pressed(Key::Enter) && !self.import_open && self.page == AppPage::Connect {
                    toggle_vpn_shortcut = true;
                }
            }
        });
        if toggle_vpn_shortcut {
            if self.busy || self.running {
                self.trigger_disconnect(ctx);
            } else {
                self.connect_current_target(ctx);
            }
        }

        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        if self.window_hidden || minimized {
            return;
        }

        let screen = ctx.screen_rect();
        self.step_animations(ctx, screen);
        let pal = self.palette();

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

        let mut actions: Vec<PageAction> = Vec::new();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                // Layer 0: Calm clean background (or optional GPU ambient shader)
                self.paint_background(ui.painter(), screen, &pal);

                // Left Fixed Navigation Rail
                let sidebar_rect = Rect::from_min_size(
                    screen.min,
                    Vec2::new(SIDEBAR_W, screen.height()),
                );
                self.draw_sidebar(ui, sidebar_rect, &pal);

                // Main Content Panel (Right of Sidebar)
                let content_rect = Rect::from_min_max(
                    Pos2::new(sidebar_rect.right() + 22.0, screen.top() + 18.0),
                    Pos2::new(screen.right() - 22.0, screen.bottom() - 16.0),
                );
                let mut main_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );

                // Contextual Banners (Kill Switch / MEB / Error)
                self.draw_banners(&mut main_ui, content_rect.width(), &pal);

                let page_top = main_ui.cursor().top();
                let page_rect = Rect::from_min_max(
                    Pos2::new(content_rect.left(), page_top),
                    content_rect.max,
                );
                let t = strings(&self.locale);

                match self.page {
                    AppPage::Connect => {
                        self.draw_connect_page(&mut main_ui, page_rect, &pal);
                    }
                    AppPage::Servers => {
                        self.draw_servers_page(
                            &mut main_ui,
                            content_rect.width(),
                            content_rect.bottom(),
                            &pal,
                            &mut actions,
                        );
                    }
                    AppPage::Account => {
                        main_ui.label(
                            RichText::new(t.nav_account)
                                .font(font_semi(18.0))
                                .color(pal.text),
                        );
                        main_ui.label(
                            RichText::new(t.account_subtitle)
                                .font(font_reg(11.2))
                                .color(pal.muted),
                        );
                        main_ui.add_space(12.0);
                        let rem_h = (content_rect.bottom() - main_ui.cursor().top()).max(160.0);
                        let auth_fb = self
                            .auth_feedback
                            .as_ref()
                            .map(|(s, ok, _)| (s.as_str(), *ok));
                        let coup_fb = self
                            .coupon_feedback
                            .as_ref()
                            .map(|(s, ok, _)| (s.as_str(), *ok));
                        draw_account_page(
                            &mut main_ui,
                            content_rect.width(),
                            rem_h,
                            AccountViewState {
                                auth: self.auth.as_ref(),
                                sub_info: self.sub_info.as_ref(),
                                auth_config: self.auth_config.as_ref(),
                                sessions: &self.auth_sessions,
                                auth_tab: &mut self.auth_tab,
                                server: &mut self.auth_server,
                                server_open: &mut self.auth_server_open,
                                username: &mut self.auth_username,
                                password: &mut self.auth_password,
                                email: &mut self.auth_email,
                                coupon_reg: &mut self.auth_coupon,
                                recovery_in: &mut self.auth_recovery_in,
                                show_pw: &mut self.auth_show_pw,
                                auth_busy: self.auth_busy,
                                auth_feedback: auth_fb,
                                recovery_banner: self.recovery_banner.as_deref(),
                                recovery_copied: self.recovery_copied_until.is_some(),
                                mobile_copied: self.mobile_copied_until.is_some(),
                                coupon_input: &mut self.coupon_input,
                                coupon_busy: self.coupon_busy,
                                coupon_feedback: coup_fb,
                                pw_cur: &mut self.pw_cur,
                                pw_new: &mut self.pw_new,
                                pw_revoke_others: &mut self.pw_revoke_others,
                                pw_busy: self.pw_busy,
                                warp_busy: self.warp_busy,
                            },
                            &pal,
                            t,
                            &mut actions,
                        );
                    }
                    AppPage::Settings => {
                        // Page title header
                        main_ui.label(
                            RichText::new(t.nav_settings)
                                .font(font_semi(18.0))
                                .color(pal.text),
                        );
                        main_ui.label(
                            RichText::new(t.settings_subtitle)
                                .font(font_reg(11.2))
                                .color(pal.muted),
                        );
                        main_ui.add_space(12.0);
                        let rem_h = (content_rect.bottom() - main_ui.cursor().top()).max(160.0);
                        let update_msg = self.update_status.as_ref().map(|(s, _)| s.as_str());
                        // Pass a cloned draft so `self.settings` is NOT mutated in-place;
                        // `trigger_save_settings` then compares real `prev != next` for autostart & dirty banner!
                        let mut draft_settings = self.settings.clone();
                        draw_settings_page(
                            &mut main_ui,
                            content_rect.width(),
                            rem_h,
                            SettingsViewState {
                                locale: &self.locale,
                                theme: &self.theme,
                                mood: &self.mood,
                                settings: &mut draft_settings,
                                port_input: &mut self.port_input,
                                running: self.running,
                                settings_dirty_while_running: self.settings_dirty_while_running,
                                can_install_tun_service: self.can_install_tun_service,
                                tun_passwordless: self.tun_passwordless,
                                installing_tun: self.installing_tun,
                                repairing: self.repairing_net,
                                repair_msg: self.repair_msg.as_deref(),
                                app_version: app_version(),
                                update_info: self.update_info.as_ref(),
                                updating: self.updating,
                                update_status: update_msg,
                            },
                            &pal,
                            t,
                            &mut actions,
                        );
                    }
                    AppPage::Diagnostics => {
                        main_ui.label(
                            RichText::new(t.nav_diagnostics)
                                .font(font_semi(18.0))
                                .color(pal.text),
                        );
                        main_ui.label(
                            RichText::new(t.diag_subtitle)
                                .font(font_reg(11.2))
                                .color(pal.muted),
                        );
                        main_ui.add_space(12.0);
                        let rem_h = (content_rect.bottom() - main_ui.cursor().top()).max(160.0);
                        let logs_snap = self.mgr.logs_snapshot();
                        draw_diagnostics_page(
                            &mut main_ui,
                            content_rect.width(),
                            rem_h,
                            &logs_snap,
                            &mut self.log_filter,
                            self.logs_copied_until.is_some(),
                            self.diag_running,
                            self.diag_report.as_ref(),
                            &pal,
                            t,
                            &mut actions,
                        );
                    }
                }
            });

        if !actions.is_empty() {
            self.dispatch_actions(ctx, actions);
        }

        // Centered QR Share Modal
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

        // Power-efficient repaint pacing: 0% idle GPU/CPU when nothing is animating!
        let has_timed_feedback = self.ip_copied_until.is_some()
            || self.pins_copied_until.is_some()
            || self.logs_copied_until.is_some()
            || self.qr_copied_until.is_some()
            || self.confirm_clear_until.is_some()
            || self.browser_feedback.is_some()
            || self.update_status.is_some()
            || self.coupon_feedback.is_some()
            || self.auth_feedback.is_some()
            || self.recovery_copied_until.is_some()
            || self.mobile_copied_until.is_some();
        let focused = ctx.input(|i| i.focused);
        if (self.settings.ambient_bg || self.busy) && focused {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.refreshing
            || self.pinging_all
            || self.diag_running
            || self.repairing_net
            || self.updating
            || self.coupon_busy
            || self.auth_busy
            || self.pw_busy
            || self.warp_busy
            || has_timed_feedback
        {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.running && focused && self.page == AppPage::Connect {
            // Update session duration clock smoothly while on Connect page
            ctx.request_repaint_after(Duration::from_millis(1000));
        } else if self.auth.is_some() || !self.subscription.is_empty() {
            // Low-frequency wake for 5-min HEAD metadata sync & periodic auto-refresh timer
            ctx.request_repaint_after(Duration::from_secs(60));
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

fn format_speed_limit(info: &SubInfo, t: &crate::i18n::Strings) -> (String, bool) {
    if info.speed_limit_mbps > 0 {
        if info.status.eq_ignore_ascii_case("akk") {
            (format!("{} · {} Mbps", t.pkg_akk, info.speed_limit_mbps), true)
        } else {
            (format!("{} Mbps", info.speed_limit_mbps), true)
        }
    } else {
        (t.pkg_speed_unlimited.to_string(), false)
    }
}

fn format_quota_reset(info: &SubInfo, t: &crate::i18n::Strings) -> Option<&'static str> {
    match info.quota_reset.trim().to_ascii_lowercase().as_str() {
        "daily" => Some(t.pkg_reset_daily),
        "monthly" => Some(t.pkg_reset_monthly),
        _ => None,
    }
}

fn compute_package_alert(info: &SubInfo, t: &crate::i18n::Strings) -> Option<(String, bool)> {
    match info.status.trim().to_ascii_lowercase().as_str() {
        "quota" => return Some((t.alert_quota.to_string(), true)),
        "expired" => return Some((t.alert_expired.to_string(), true)),
        "suspended" => return Some((t.alert_suspended.to_string(), true)),
        "device_limit" => {
            let msg = if info.max_devices > 0 {
                format!(
                    "{} ({}/{})",
                    t.alert_device_limit_prefix, info.devices_used, info.max_devices
                )
            } else {
                t.alert_device_limit_prefix.to_string()
            };
            return Some((msg, true));
        }
        "akk" => {
            let msg = if info.speed_limit_mbps > 0 {
                format!("{} ({} Mbps)", t.alert_akk_prefix, info.speed_limit_mbps)
            } else {
                t.alert_akk_prefix.to_string()
            };
            return Some((msg, false));
        }
        _ => {}
    }

    let used = info.upload.saturating_add(info.download);
    if info.total > 0 {
        let ratio = used as f64 / info.total as f64;
        if ratio >= 0.85 {
            let pct = ((ratio * 100.0).round() as u32).min(100);
            return Some((format!("{} ({pct}%)", t.alert_quota_near_prefix), false));
        }
    }

    if info.expire > 0 {
        let now_s = Utc::now().timestamp().max(0) as u64;
        if info.expire > now_s {
            let rem = info.expire - now_s;
            if rem <= 3 * 86_400 {
                if rem < 86_400 {
                    return Some((t.alert_expiry_near_one.to_string(), false));
                }
                let days = ((rem as f64) / 86_400.0).ceil() as u64;
                return Some((format!("{days} {}", t.alert_expiry_near_suffix), false));
            }
        }
    }

    None
}
