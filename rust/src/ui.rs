use chrono::{DateTime, Local, Utc};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Id, Key, Layout, Mesh, Order, PaintCallback, Pos2, Rect, RichText, Sense, Shadow,
    Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::{app_version, AppEvent, CoreManager};
use crate::i18n::{mitm_desc, proto_index, proto_shift, strings, PROTO_ORDER};
use crate::links::{
    has_link_scheme, make_profile, migrate_subscription_url, normalize_subscription, parse_link,
    parse_subscription,
};
use crate::models::{
    NetworkInfo, Profile, StatusPayload, SubInfo, Subscription, SystemProxyInfo, DEFAULT_SERVER,
    LEGACY_SERVERS,
};
use crate::shader::{GpuShaders, PebbleUniforms, SilkUniforms};
use crate::spring::{
    blend_tint, exp_smooth, hex_rgb, lerp_color, rgb_to_color32, smooth_rgb, with_alpha, Spring,
};
use crate::store::{
    load_store, mask_subscription, update_store, update_store_bg,
};
use crate::sysproxy::{clear_system_proxy_async, launch_isolated_browser};
use crate::tray::{spawn_tray, TrayGuard};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf");
const FONT_LIGHT: &[u8] = include_bytes!("../assets/fonts/FiraSans-Light.ttf");
const FONT_MONO: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

const HIST_LEN: usize = 36;
const MOOD_IDS: [&str; 4] = ["sage", "apricot", "pearl", "rose"];

fn st(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

fn font_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
fn font_light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}
fn font_reg(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert(
        "fira_reg".into(),
        Arc::new(FontData::from_static(FONT_REGULAR)),
    );
    fonts.font_data.insert(
        "fira_semi".into(),
        Arc::new(FontData::from_static(FONT_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "fira_light".into(),
        Arc::new(FontData::from_static(FONT_LIGHT)),
    );
    fonts.font_data.insert(
        "dejavu_mono".into(),
        Arc::new(FontData::from_static(FONT_MONO)),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["fira_reg".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["fira_semi".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Name("light".into()),
        vec!["fira_light".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["dejavu_mono".into(), "fira_reg".into()],
    );
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy)]
struct MoodDef {
    c1: [f32; 3],
    c2: [f32; 3],
    c3: [f32; 3],
    accent_dark: [f32; 3],
    on_accent_dark: [f32; 3],
    accent_light: [f32; 3],
    on_accent_light: [f32; 3],
}

fn mood_def(id: &str) -> MoodDef {
    match id {
        "apricot" => MoodDef {
            c1: hex_rgb(0xfb923c),
            c2: hex_rgb(0xf472b6),
            c3: hex_rgb(0xfde68a),
            accent_dark: hex_rgb(0xfba465),
            on_accent_dark: hex_rgb(0x2c1104),
            accent_light: hex_rgb(0xd95d24),
            on_accent_light: hex_rgb(0xffffff),
        },
        "pearl" => MoodDef {
            c1: hex_rgb(0x7dd3fc),
            c2: hex_rgb(0xc4b5fd),
            c3: hex_rgb(0x99f6e4),
            accent_dark: hex_rgb(0x7dd3fc),
            on_accent_dark: hex_rgb(0x062030),
            accent_light: hex_rgb(0x0284c7),
            on_accent_light: hex_rgb(0xffffff),
        },
        "rose" => MoodDef {
            c1: hex_rgb(0xfda4af),
            c2: hex_rgb(0xf5c28b),
            c3: hex_rgb(0xd8b4fe),
            accent_dark: hex_rgb(0xfda4af),
            on_accent_dark: hex_rgb(0x2d0712),
            accent_light: hex_rgb(0xbe123c),
            on_accent_light: hex_rgb(0xffffff),
        },
        _ => MoodDef {
            c1: hex_rgb(0x5eead4),
            c2: hex_rgb(0xfbbf24),
            c3: hex_rgb(0x86efac),
            accent_dark: hex_rgb(0x6ee7b7),
            on_accent_dark: hex_rgb(0x052e23),
            accent_light: hex_rgb(0x0d9488),
            on_accent_light: hex_rgb(0xffffff),
        },
    }
}

#[derive(Clone, Copy)]
struct Palette {
    light: f32,
    bg_rgb: [f32; 3],
    c1_rgb: [f32; 3],
    c2_rgb: [f32; 3],
    c3_rgb: [f32; 3],
    accent_rgb: [f32; 3],
    text: Color32,
    sub: Color32,
    muted: Color32,
    border: Color32,
    border_strong: Color32,
    well: Color32,
    well_hover: Color32,
    pillow_bg: Color32,
    pillow_sheen: Color32,
    drawer_bg: Color32,
    shadow_tint: Color32,
    accent: Color32,
    on_accent: Color32,
    c1: Color32,
    c2: Color32,
    ok: Color32,
    warn: Color32,
    warn_border: Color32,
    err: Color32,
    err_bg: Color32,
    err_border: Color32,
}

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
    latency_ms: u64,
    connected_at: u64,
    tun_mode: bool,
    tun_armed: bool,
    tun_passwordless: bool,
    can_install_tun_service: bool,
    network: Option<NetworkInfo>,
    system_proxy: SystemProxyInfo,
    subscription: String,
    sub_info: Option<SubInfo>,
    remote_at: Option<String>,
    connecting_note: String,
    error_text: String,
    error_need_admin: bool,
    toggle_seq: u64,

    // UI transient state
    drawer_open: bool,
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

        // Background startup: reap orphaned cores from prior crashes, clean stale proxy, warm TLS/caps, refresh sub
        let mgr_bg = mgr.clone();
        let has_sub = store.subscription.is_some();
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
        });

        let mut hist_down = VecDeque::with_capacity(HIST_LEN);
        let mut hist_up = VecDeque::with_capacity(HIST_LEN);
        for _ in 0..HIST_LEN {
            hist_down.push_back(0.0);
            hist_up.push_back(0.0);
        }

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
            latency_ms: status.latency_ms,
            connected_at: status.connected_at,
            tun_mode,
            tun_armed: status.tun_armed,
            tun_passwordless: status.tun_passwordless,
            can_install_tun_service: status.can_install_tun_service,
            network: status.network,
            system_proxy: status.system_proxy,
            subscription: status.subscription,
            sub_info: store.sub_info,
            remote_at: store.remote_at,
            connecting_note: String::new(),
            error_text: String::new(),
            error_need_admin: false,
            toggle_seq: 0,
            drawer_open: false,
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
            smooth_energy: 0.34,
            smooth_intensity: if is_light { 0.17 } else { 0.14 },
            smooth_shift: proto_shift(&store.selected_proto),
            smooth_wave_alpha: 0.0,
            smooth_wave_amp: 0.025,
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
        Ok(app)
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
        let l = self.smooth_theme.clamp(0.0, 1.0);
        let bg_dark = hex_rgb(0x0a0b0f);
        let bg_light = hex_rgb(0xf5f2eb);
        let bg_rgb = [
            bg_dark[0] + (bg_light[0] - bg_dark[0]) * l,
            bg_dark[1] + (bg_light[1] - bg_dark[1]) * l,
            bg_dark[2] + (bg_light[2] - bg_dark[2]) * l,
        ];
        Palette {
            light: l,
            bg_rgb,
            c1_rgb: self.cur_c1,
            c2_rgb: self.cur_c2,
            c3_rgb: self.cur_c3,
            accent_rgb: self.cur_accent,
            text: lerp_color(Color32::from_rgb(246, 245, 241), Color32::from_rgb(24, 22, 19), l),
            sub: lerp_color(Color32::from_rgb(172, 175, 189), Color32::from_rgb(86, 81, 74), l),
            muted: lerp_color(Color32::from_rgb(120, 124, 140), Color32::from_rgb(134, 127, 118), l),
            border: lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                Color32::from_rgba_unmultiplied(34, 28, 22, 24),
                l,
            ),
            border_strong: lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                Color32::from_rgba_unmultiplied(34, 28, 22, 44),
                l,
            ),
            well: lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                Color32::from_rgba_unmultiplied(32, 26, 20, 14),
                l,
            ),
            well_hover: lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                Color32::from_rgba_unmultiplied(32, 26, 20, 26),
                l,
            ),
            pillow_bg: lerp_color(
                Color32::from_rgba_unmultiplied(18, 20, 28, 194),
                Color32::from_rgba_unmultiplied(255, 254, 250, 226),
                l,
            ),
            pillow_sheen: lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                l,
            ),
            drawer_bg: lerp_color(
                Color32::from_rgba_unmultiplied(14, 16, 23, 244),
                Color32::from_rgba_unmultiplied(252, 250, 244, 248),
                l,
            ),
            shadow_tint: lerp_color(
                Color32::from_rgb(2, 3, 6),
                Color32::from_rgb(38, 28, 18),
                l,
            ),
            accent: rgb_to_color32(self.cur_accent, 255),
            on_accent: rgb_to_color32(self.cur_on_accent, 255),
            c1: rgb_to_color32(self.cur_c1, 255),
            c2: rgb_to_color32(self.cur_c2, 255),
            ok: lerp_color(Color32::from_rgb(74, 222, 128), Color32::from_rgb(16, 148, 92), l),
            warn: lerp_color(Color32::from_rgb(251, 191, 36), Color32::from_rgb(180, 83, 9), l),
            warn_border: lerp_color(
                Color32::from_rgba_unmultiplied(251, 191, 36, 104),
                Color32::from_rgba_unmultiplied(180, 83, 9, 95),
                l,
            ),
            err: lerp_color(Color32::from_rgb(251, 113, 133), Color32::from_rgb(190, 18, 60), l),
            err_bg: lerp_color(
                Color32::from_rgba_unmultiplied(251, 113, 133, 30),
                Color32::from_rgba_unmultiplied(190, 18, 60, 22),
                l,
            ),
            err_border: lerp_color(
                Color32::from_rgba_unmultiplied(251, 113, 133, 92),
                Color32::from_rgba_unmultiplied(190, 18, 60, 76),
                l,
            ),
        }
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
                        let prev = load_store().subscription;
                        let save_res = update_store(|st| {
                            st.subscription = Some(Subscription { url: url.clone() });
                        });
                        if let Err(e) = save_res {
                            Err(e)
                        } else {
                            match mgr.pull_subscription().await {
                                Ok(v) => Ok((
                                    v.profiles,
                                    mask_subscription(&url),
                                    v.sub_info,
                                    v.remote_at,
                                    v.network,
                                )),
                                Err(e) => {
                                    let _ = update_store(|rev| {
                                        rev.subscription = prev;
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
                            Ok((name, ob)) => out.push(make_profile(ob, name, "local", None)),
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
                    }
                }
                AppEvent::Vlist(v) => {
                    self.profiles = v.profiles;
                    if v.network.is_some() {
                        self.network = v.network;
                    }
                    self.remote_at = v.remote_at;
                    self.sub_info = v.sub_info;
                    if !self
                        .selected_id
                        .as_deref()
                        .map(|id| self.profiles.iter().any(|p| p.id == id))
                        .unwrap_or(false)
                    {
                        self.selected_id = self.profiles.first().map(|p| p.id.clone());
                    }
                }
                AppEvent::VlistError(msg) => self.set_error(&msg),
                AppEvent::ShowWindow => {
                    self.window_hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                AppEvent::DisconnectFromTray => {
                    self.toggle_seq += 1;
                    self.busy = false;
                    self.running = false;
                    self.connecting_note.clear();
                    self.reset_traffic();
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
            (0.85 + mbps / 50.0).min(2.3)
        } else if self.busy {
            1.35
        } else {
            0.38
        };
        let target_intensity = if self.running {
            if is_light { 0.44 } else { 0.40 }
        } else if self.busy {
            if is_light { 0.34 } else { 0.30 }
        } else if is_light {
            0.29
        } else {
            0.25
        };
        let target_wave_alpha = if self.running {
            if is_light { 0.34 } else { 0.28 }
        } else if self.busy {
            if is_light { 0.22 } else { 0.19 }
        } else {
            0.0
        };
        let target_wave_amp = (0.024 + (mbps * 0.00048).min(0.046)).min(0.072);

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
                    0.52
                } else if self.busy {
                    0.35
                } else {
                    0.20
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
        let cr = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
        // Dual-layer sculpted elevation shadow (contact + atmospheric float)
        let contact = Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 14 } else { 52 }),
        };
        let ambient = Shadow {
            offset: [0, 9],
            blur: 24,
            spread: 0,
            color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 18 } else { 74 }),
        };
        painter.add(ambient.as_shape(rect, cr));
        painter.add(contact.as_shape(rect, cr));

        // Main frosted velvet / morning porcelain body
        painter.rect_filled(rect, cr, pal.pillow_bg);

        // Tapered 1px luminous top specular bevel (melts seamlessly into rounded corners)
        paint_top_specular(
            painter,
            rect,
            radius,
            with_alpha(pal.pillow_sheen, if pal.light > 0.5 { 210 } else { 32 }),
        );

        painter.rect_stroke(
            rect,
            cr,
            st(1.0, border_col.unwrap_or(pal.border)),
            StrokeKind::Inside,
        );
    }

    fn paint_accent_pill(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        radius: f32,
        pal: &Palette,
    ) {
        let cr = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
        let glow = Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: with_alpha(pal.accent, if pal.light > 0.5 { 62 } else { 86 }),
        };
        painter.add(glow.as_shape(rect, cr));
        painter.rect_filled(rect, cr, pal.accent);

        // Delicate 1px top specular edge bevel (keeps active lozenge typography 100% razor-sharp)
        paint_top_specular(
            painter,
            rect,
            radius,
            with_alpha(Color32::WHITE, if pal.light > 0.5 { 85 } else { 115 }),
        );
        painter.rect_stroke(
            rect,
            cr,
            st(1.0, with_alpha(Color32::WHITE, if pal.light > 0.5 { 34 } else { 54 })),
            StrokeKind::Inside,
        );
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

        let left_bound = jewel_rect.right() + 74.0;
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
        if !self.running {
            // Serene breathing tapered horizon line (fades smoothly to 0 at edges)
            let y = rect.bottom() - 6.0;
            let breath = 0.72 + 0.28 * (self.pebble_time * 1.4).sin();
            let peak_a = ((if pal.light > 0.5 { 44.0 } else { 38.0 }) * breath) as u8;
            let segs = 24usize;
            let mut mesh = Mesh::default();
            let half_w = 0.75_f32;
            for i in 0..=segs {
                let f = i as f32 / segs as f32;
                let x = rect.left() + f * rect.width();
                let env = (f * std::f32::consts::PI).sin().powf(1.2);
                let col = with_alpha(pal.text, (peak_a as f32 * env) as u8);
                let base = (i * 2) as u32;
                mesh.colored_vertex(Pos2::new(x, y - half_w), col);
                mesh.colored_vertex(Pos2::new(x, y + half_w), col);
                if i < segs {
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base + 1, base + 3, base + 2);
                }
            }
            painter.add(Shape::mesh(mesh));
            return;
        }

        // Ultra-subtle precision horizontal reference hairlines
        let guide_col = with_alpha(pal.text, if pal.light > 0.5 { 14 } else { 13 });
        for frac in [0.30_f32, 0.68_f32] {
            let gy = rect.top() + rect.height() * frac;
            painter.line_segment(
                [Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)],
                st(1.0, guide_col),
            );
        }

        let mut max_peak = 256.0 * 1024.0_f32;
        for &v in &self.hist_down {
            if v > max_peak {
                max_peak = v;
            }
        }
        for &v in &self.hist_up {
            if v > max_peak {
                max_peak = v;
            }
        }
        let max_val = max_peak * 1.18;
        let pulse = 0.75 + 0.25 * (self.pebble_time * 3.2).sin();

        let plot = |arr: &VecDeque<f32>,
                    stroke_col: Color32,
                    fill_alpha: u8,
                    lw: f32,
                    glow_alpha: u8,
                    tip_r: f32| {
            let n = arr.len();
            if n < 2 {
                return;
            }
            let pad = 4.5;
            let span = (rect.height() - pad * 2.0).max(1.0);
            let step = rect.width() / (n - 1) as f32;

            let raw: Vec<Pos2> = arr
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = rect.left() + i as f32 * step;
                    let norm = (v / max_val).clamp(0.0, 1.0);
                    let y = rect.bottom() - pad - norm * span;
                    Pos2::new(x, y)
                })
                .collect();

            let mut pts = Vec::with_capacity(n * 3);
            for i in 0..n - 1 {
                let p0 = raw[i.saturating_sub(1)];
                let p1 = raw[i];
                let p2 = raw[i + 1];
                let p3 = raw[(i + 2).min(n - 1)];
                pts.push(p1);
                for s in 1..3 {
                    let t = s as f32 / 3.0;
                    let t2 = t * t;
                    let t3 = t2 * t;
                    let y = 0.5
                        * ((2.0 * p1.y)
                            + (-p0.y + p2.y) * t
                            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
                    let x = p1.x + (p2.x - p1.x) * t;
                    pts.push(Pos2::new(x, y.clamp(rect.top() + 1.5, rect.bottom() - pad)));
                }
            }
            if let Some(&last_raw) = raw.last() {
                pts.push(last_raw);
            }

            // Lush 2-band vertical gradient silk fill under curve
            if fill_alpha > 0 && pts.len() >= 2 {
                let mut mesh = Mesh::default();
                let top_c = with_alpha(stroke_col, fill_alpha);
                let mid_c = with_alpha(stroke_col, (fill_alpha as f32 * 0.34) as u8);
                let bot_c = with_alpha(stroke_col, 0);
                for (idx, pt) in pts.iter().enumerate() {
                    let base = (idx * 3) as u32;
                    let mid_y = pt.y + (rect.bottom() - pt.y) * 0.48;
                    mesh.colored_vertex(*pt, top_c);
                    mesh.colored_vertex(Pos2::new(pt.x, mid_y), mid_c);
                    mesh.colored_vertex(Pos2::new(pt.x, rect.bottom()), bot_c);
                    if idx + 1 < pts.len() {
                        mesh.add_triangle(base, base + 1, base + 3);
                        mesh.add_triangle(base + 1, base + 4, base + 3);
                        mesh.add_triangle(base + 1, base + 2, base + 4);
                        mesh.add_triangle(base + 2, base + 5, base + 4);
                    }
                }
                painter.add(Shape::mesh(mesh));
            }

            // Soft luminous glow under-stroke
            if glow_alpha > 0 {
                painter.add(Shape::line(
                    pts.clone(),
                    st(lw + 3.2, with_alpha(stroke_col, glow_alpha)),
                ));
            }
            // Crisp leading curve
            painter.add(Shape::line(pts.clone(), st(lw, stroke_col)));

            // Luminous pulsing leading-edge tip dot
            if let Some(&tip) = pts.last() {
                painter.circle_filled(
                    tip,
                    tip_r * 2.5 * pulse,
                    with_alpha(stroke_col, if pal.light > 0.5 { 46 } else { 64 }),
                );
                painter.circle_filled(tip, tip_r, stroke_col);
                painter.circle_filled(
                    tip,
                    tip_r * 0.45,
                    with_alpha(Color32::WHITE, if pal.light > 0.5 { 210 } else { 230 }),
                );
            }
        };

        plot(&self.hist_up, pal.c2, 42, 1.45, 22, 2.2);
        plot(&self.hist_down, pal.c1, 68, 2.0, 42, 2.8);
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

                ui.add_space(12.0);

                // 2. SUBSCRIPTION / QUOTA DETAIL CARD (always shows Unlink even if server returns no quota header)
                if !self.subscription.is_empty() {
                    let has_info = self.sub_info.is_some();
                    let card_h = if has_info { 70.0 } else { 36.0 };
                    let (card_rect, _) = ui.allocate_exact_size(
                        Vec2::new(inner.width(), card_h),
                        Sense::hover(),
                    );
                    {
                        let cp = ui.painter();
                        cp.rect_filled(card_rect, CornerRadius::same(15), pal.well);
                        paint_top_specular(
                            cp,
                            card_rect,
                            15.0,
                            with_alpha(Color32::WHITE, if pal.light > 0.5 { 185 } else { 28 }),
                        );
                        cp.rect_stroke(
                            card_rect,
                            CornerRadius::same(15),
                            st(1.0, pal.border_strong),
                            StrokeKind::Inside,
                        );
                        if let Some(info) = self.sub_info.clone() {
                            let (q_str, e_str, pct, has_total) = format_quota_info(&info, t);
                            cp.text(
                                Pos2::new(card_rect.left() + 13.0, card_rect.top() + 17.0),
                                Align2::LEFT_CENTER,
                                q_str,
                                font_mono(11.5),
                                pal.text,
                            );
                            cp.text(
                                Pos2::new(card_rect.right() - 13.0, card_rect.top() + 17.0),
                                Align2::RIGHT_CENTER,
                                e_str,
                                font_mono(11.0),
                                pal.muted,
                            );
                            let tr = Rect::from_min_size(
                                Pos2::new(card_rect.left() + 13.0, card_rect.top() + 33.0),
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
                    ui.add_space(10.0);
                }

                // 3. INLINE IMPORT SHEET
                if self.import_open {
                    egui::Frame::NONE
                        .fill(pal.well)
                        .stroke(st(1.0, with_alpha(pal.accent, 185)))
                        .corner_radius(CornerRadius::same(15))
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
                    ui.add_space(10.0);
                }

                // 4. SCROLLABLE NODE LIST (fills exact remaining space above footer!)
                let footer_h = 44.0;
                let list_top = ui.cursor().top();
                let list_h = (inner.bottom() - list_top - footer_h).max(120.0);
                let sel_id = self
                    .selected_id
                    .clone()
                    .or_else(|| self.profiles.first().map(|p| p.id.clone()))
                    .unwrap_or_default();

                let mut clicked_node: Option<String> = None;
                let mut delete_node: Option<String> = None;
                let profiles_snapshot = self.profiles.clone();

                egui::ScrollArea::vertical()
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if profiles_snapshot.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(t.empty).font(font_reg(12.0)).color(pal.sub));
                                ui.add_space(10.0);
                                if pill_btn(ui, t.empty_cta, pal.accent, pal.on_accent, None).clicked() {
                                    self.import_open = true;
                                }
                            });
                        } else {
                            for prof in &profiles_snapshot {
                                let is_sel = prof.id == sel_id;
                                let is_conn = self.running
                                    && self.active_id.as_deref() == Some(prof.id.as_str());
                                let is_local = prof.source == "local";
                                let row_w = inner.width() - 8.0;
                                let del_w = if is_local { 32.0 } else { 0.0 };
                                let main_w = (row_w - del_w).max(120.0);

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
                                            if pal.light > 0.5 { 0.14 } else { 0.16 },
                                        )
                                    } else {
                                        lerp_color(
                                            with_alpha(pal.well, if pal.light > 0.5 { 14 } else { 13 }),
                                            pal.well_hover,
                                            rh,
                                        )
                                    };
                                    let bd = if is_sel {
                                        with_alpha(pal.accent, if pal.light > 0.5 { 165 } else { 150 })
                                    } else {
                                        lerp_color(
                                            with_alpha(pal.border, if pal.light > 0.5 { 28 } else { 28 }),
                                            pal.border_strong,
                                            rh,
                                        )
                                    };
                                    rp.rect_filled(rect, CornerRadius::same(14), base_bg);
                                    if is_sel {
                                        // Subtle top specular highlight on selected card
                                        paint_top_specular(
                                            rp,
                                            rect,
                                            14.0,
                                            with_alpha(Color32::WHITE, if pal.light > 0.5 { 175 } else { 38 }),
                                        );
                                        // Sleek glowing 3px left accent indicator bar
                                        let bar_r = Rect::from_min_size(
                                            Pos2::new(rect.left() + 4.0, rect.top() + 11.0),
                                            Vec2::new(3.0, rect.height() - 22.0),
                                        );
                                        rp.rect_filled(
                                            bar_r.expand(1.5),
                                            CornerRadius::same(3),
                                            with_alpha(pal.accent, 52),
                                        );
                                        rp.rect_filled(bar_r, CornerRadius::same(2), pal.accent);
                                    }
                                    rp.rect_stroke(
                                        rect,
                                        CornerRadius::same(14),
                                        st(1.0, bd),
                                        StrokeKind::Inside,
                                    );

                                    let dot_pos = Pos2::new(rect.left() + 17.5, rect.center().y);
                                    let dot_col = if is_conn {
                                        pal.accent
                                    } else if is_sel {
                                        pal.text
                                    } else {
                                        lerp_color(with_alpha(pal.text, 68), pal.sub, rh)
                                    };
                                    if is_conn {
                                        let pulse = 0.78 + 0.22 * (self.pebble_time * 2.5).sin();
                                        rp.circle_filled(
                                            dot_pos,
                                            6.4 * pulse,
                                            with_alpha(pal.accent, 66),
                                        );
                                    }
                                    rp.circle_filled(dot_pos, 3.3, dot_col);

                                    let (tag_text, tag_accent) = node_tag_info(prof, t);
                                    let tag_col = if tag_accent { pal.accent } else { pal.sub };
                                    let tag_gal =
                                        rp.layout_no_wrap(tag_text.into(), font_mono(9.8), tag_col);
                                    let tag_w = tag_gal.size().x + 14.0;
                                    let tag_rect = Rect::from_min_size(
                                        Pos2::new(rect.right() - 10.0 - tag_w, rect.center().y - 9.5),
                                        Vec2::new(tag_w, 19.0),
                                    );
                                    let tag_bg = if tag_accent {
                                        with_alpha(pal.accent, if pal.light > 0.5 { 26 } else { 28 })
                                    } else {
                                        pal.well
                                    };
                                    rp.rect_filled(tag_rect, CornerRadius::same(9), tag_bg);
                                    if tag_accent {
                                        rp.rect_stroke(
                                            tag_rect,
                                            CornerRadius::same(9),
                                            st(1.0, with_alpha(pal.accent, if pal.light > 0.5 { 68 } else { 72 })),
                                            StrokeKind::Inside,
                                        );
                                    }
                                    rp.galley(
                                        Pos2::new(
                                            tag_rect.center().x - tag_gal.size().x * 0.5,
                                            tag_rect.center().y - tag_gal.size().y * 0.5,
                                        ),
                                        tag_gal,
                                        tag_col,
                                    );

                                    let text_x = rect.left() + 30.0;
                                    let max_tx = (tag_rect.left() - text_x - 8.0).max(40.0);
                                    let name_gal = layout_single_line_ellipsis(
                                        rp,
                                        &prof.name,
                                        font_semi(12.5),
                                        pal.text,
                                        max_tx,
                                    );
                                    rp.galley(Pos2::new(text_x, rect.top() + 8.5), name_gal, pal.text);

                                    let sub_str = format!("{} · {}", prof.meta.proto, prof.domain);
                                    let sub_gal = layout_single_line_ellipsis(
                                        rp,
                                        &sub_str,
                                        font_mono(10.0),
                                        pal.muted,
                                        max_tx,
                                    );
                                    rp.galley(Pos2::new(text_x, rect.bottom() - 19.5), sub_gal, pal.muted);

                                    if resp.clicked() && !self.busy {
                                        clicked_node = Some(prof.id.clone());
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
                                        delete_node = Some(prof.id.clone());
                                    }
                                });
                                ui.add_space(5.0);
                            }
                            ui.add_space(10.0);
                        }
                    });

                // Soft bottom scroll fade mask right above footer divider
                let fade_h = 22.0;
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

                if let Some(nid) = clicked_node {
                    self.selected_id = Some(nid.clone());
                    self.drawer_open = false;
                    self.save_ui_prefs();
                    if self.running && self.active_id.as_deref() != Some(nid.as_str()) {
                        let c = ui.ctx().clone();
                        let pr = self.selected_proto.clone();
                        self.start_connect(&c, nid, pr);
                    }
                }
                if let Some(did) = delete_node {
                    let c = ui.ctx().clone();
                    self.trigger_remove_profile(&c, did);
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

        // Keyboard Escape closes import sheet / drawer
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.import_open {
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

        // Adaptive frame pacing: full native monitor VSync (75–240Hz) when focused or actively transitioning;
        // gentle low-power pacing when unfocused in background to save laptop battery & GPU/CPU.
        let focused = ctx.input(|i| i.focused);
        if focused || self.busy || self.drawer_open || self.refreshing {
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
// HELPER DRAWING & FORMATTING FUNCTIONS
// ============================================================================

/// Smooth vertical gradient fill mesh inside `rect`
fn paint_vertical_fade_rect(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bot_col: Color32,
) {
    if rect.width() <= 0.5 || rect.height() <= 0.5 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top_col);
    mesh.colored_vertex(rect.right_top(), top_col);
    mesh.colored_vertex(rect.right_bottom(), bot_col);
    mesh.colored_vertex(rect.left_bottom(), bot_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Tapered 1px luminous top specular bevel that fades softly to 0 near rounded corners
fn paint_top_specular(painter: &egui::Painter, rect: Rect, radius: f32, col: Color32) {
    let inset = (radius * 0.55).min(rect.width() * 0.24);
    let x0 = rect.left() + inset;
    let x3 = rect.right() - inset;
    if x3 - x0 < 8.0 {
        return;
    }
    let taper = ((x3 - x0) * 0.18).min(24.0);
    let x1 = x0 + taper;
    let x2 = x3 - taper;
    let y0 = rect.top() + 0.8;
    let y1 = rect.top() + 1.8;
    let zero = with_alpha(col, 0);
    let mut mesh = Mesh::default();
    for (i, &(x, c)) in [(x0, zero), (x1, col), (x2, col), (x3, zero)].iter().enumerate() {
        let base = (i * 2) as u32;
        mesh.colored_vertex(Pos2::new(x, y0), c);
        mesh.colored_vertex(Pos2::new(x, y1), c);
        if i < 3 {
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Smooth horizontal rounded gradient bar (`c_left` → `c_right`)
fn paint_gradient_bar(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    c_left: Color32,
    c_right: Color32,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let r = radius.min(h * 0.5).min(w * 0.5);
    let segs = 12usize;
    let mut mesh = Mesh::default();
    let x0 = rect.left() + r;
    let x1 = (rect.right() - r).max(x0);
    // Left cap
    painter.circle_filled(Pos2::new(x0, rect.center().y), r, c_left);
    // Right cap
    painter.circle_filled(Pos2::new(x1, rect.center().y), r, c_right);
    if x1 > x0 {
        for i in 0..=segs {
            let f = i as f32 / segs as f32;
            let x = x0 + (x1 - x0) * f;
            let c = lerp_color(c_left, c_right, f);
            let base = (i * 2) as u32;
            mesh.colored_vertex(Pos2::new(x, rect.top()), c);
            mesh.colored_vertex(Pos2::new(x, rect.bottom()), c);
            if i < segs {
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
}

/// Crisp miniature vector copy glyph (overlapping rounded squares)
fn draw_copy_glyph(painter: &egui::Painter, center: Pos2, col: Color32) {
    let front = Rect::from_min_size(center + Vec2::new(-2.0, -2.5), Vec2::new(6.2, 7.2));
    painter.rect_stroke(front, CornerRadius::same(1), st(1.15, col), StrokeKind::Middle);
    let p_back = [
        center + Vec2::new(-4.2, 2.2),
        center + Vec2::new(-4.2, -4.4),
        center + Vec2::new(1.8, -4.4),
    ];
    painter.add(Shape::line(p_back.to_vec(), st(1.15, with_alpha(col, 175))));
}

/// Smooth 135° diagonal gradient circle (matches CSS linear-gradient(135deg, c1, c2))
fn draw_gradient_circle(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    c1: Color32,
    c2: Color32,
) {
    let segs = 20usize;
    let mut mesh = Mesh::default();
    let mid = lerp_color(c1, c2, 0.5);
    mesh.colored_vertex(center, mid);
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let dx = a.cos();
        let dy = a.sin();
        let t = ((dx + dy) * 0.35355 + 0.5).clamp(0.0, 1.0);
        mesh.colored_vertex(
            Pos2::new(center.x + dx * radius, center.y + dy * radius),
            lerp_color(c1, c2, t),
        );
    }
    for i in 1..=segs as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// Crisp anti-aliased arc with smooth rounded end caps
fn draw_rounded_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    sweep: f32,
    segments: usize,
    width: f32,
    color: Color32,
) {
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = start_angle + sweep * (i as f32 / segments as f32);
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    if let Some(&first) = pts.first() {
        painter.circle_filled(first, width * 0.5, color);
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, width * 0.5, color);
    }
    painter.add(Shape::line(pts, st(width, color)));
}

/// Crisp closed vector crescent moon icon (never uses opaque circle masks, zero panics!)
fn draw_crescent_moon(painter: &egui::Painter, center: Pos2, r: f32, stroke: Stroke) {
    let mut pts = Vec::with_capacity(28);
    let a0 = -0.22_f32;
    let a1 = std::f32::consts::PI * 1.32;
    for i in 0..=16 {
        let a = a0 + (a1 - a0) * (i as f32 / 16.0);
        pts.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
    }
    let ic = center + Vec2::new(r * 0.52, -r * 0.44);
    let ir = r * 0.84;
    let (Some(&p_start), Some(&p_end)) = (pts.last(), pts.first()) else {
        return;
    };
    let b0 = (p_start.y - ic.y).atan2(p_start.x - ic.x);
    let mut b1 = (p_end.y - ic.y).atan2(p_end.x - ic.x);
    if b1 > b0 {
        b1 -= std::f32::consts::TAU;
    }
    for i in 1..=10 {
        let a = b0 + (b1 - b0) * (i as f32 / 10.0);
        pts.push(Pos2::new(ic.x + a.cos() * ir, ic.y + a.sin() * ir));
    }
    pts.push(p_end);
    painter.add(Shape::line(pts, stroke));
}

/// Proper dual-arrow spinning refresh icon
fn draw_refresh_icon(painter: &egui::Painter, center: Pos2, r: f32, angle: f32, col: Color32) {
    for k in 0..2 {
        let base = angle + k as f32 * std::f32::consts::PI;
        let sweep = std::f32::consts::PI * 0.72;
        draw_rounded_arc(painter, center, r, base, sweep, 10, 1.5, col);
        let tip_a = base + sweep;
        let tip = Pos2::new(center.x + tip_a.cos() * r, center.y + tip_a.sin() * r);
        let tang = Vec2::new(-tip_a.sin(), tip_a.cos());
        let rad = Vec2::new(tip_a.cos(), tip_a.sin());
        painter.line_segment([tip, tip - tang * 3.0 + rad * 1.4], st(1.4, col));
        painter.line_segment([tip, tip - tang * 2.2 - rad * 2.3], st(1.4, col));
    }
}

/// Single-line text layout with clean ellipsis truncation (zero wrapping, zero overflow!)
fn layout_single_line_ellipsis(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<egui::Galley> {
    let full = painter.layout_no_wrap(text.to_string(), font.clone(), color);
    if full.size().x <= max_width {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut s: String = chars[..mid].iter().collect();
        s.push('…');
        if painter.layout_no_wrap(s, font.clone(), color).size().x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    painter.layout_no_wrap(out, font, color)
}

fn paint_circle_icon<F: FnOnce(&egui::Painter, Pos2, Color32)>(
    p: &egui::Painter,
    rect: Rect,
    pal: &Palette,
    hover: f32,
    draw_icon: F,
) {
    p.circle_filled(
        rect.center(),
        14.5,
        lerp_color(pal.well, pal.well_hover, hover),
    );
    p.circle_stroke(
        rect.center(),
        14.5,
        st(1.0, lerp_color(pal.border_strong, pal.accent, hover * 0.55)),
    );
    draw_icon(p, rect.center(), lerp_color(pal.sub, pal.text, hover));
}

fn pill_btn(
    ui: &mut Ui,
    label: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(11.5), fg);
    let size = Vec2::new(gal.size().x + 22.0, 25.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(rect, CornerRadius::same(13), bg);
    if let Some(b) = border {
        ui.painter()
            .rect_stroke(rect, CornerRadius::same(13), st(1.0, b), StrokeKind::Inside);
    }
    ui.painter().galley(
        Pos2::new(
            rect.center().x - gal.size().x * 0.5,
            rect.center().y - gal.size().y * 0.5,
        ),
        gal,
        fg,
    );
    resp
}

fn ghost_btn(
    ui: &mut Ui,
    label: &str,
    fg: Color32,
    fg_hover: Color32,
    hover_bg: Color32,
) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(11.5), fg);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(gal.size().x + 14.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(rect, CornerRadius::same(8), hover_bg);
    }
    let col = if resp.hovered() { fg_hover } else { fg };
    let gal2 = ui.painter().layout_no_wrap(label.into(), font_semi(11.5), col);
    ui.painter().galley(
        Pos2::new(
            rect.center().x - gal2.size().x * 0.5,
            rect.center().y - gal2.size().y * 0.5,
        ),
        gal2,
        col,
    );
    resp
}

fn icon_x_btn(ui: &mut Ui, id: Id, pal: &Palette, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let resp = resp.on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().circle_filled(rect.center(), 12.0, pal.err_bg);
    }
    let c = rect.center();
    let col = if resp.hovered() { pal.err } else { pal.muted };
    ui.painter().line_segment([c + Vec2::new(-3.8, -3.8), c + Vec2::new(3.8, 3.8)], st(1.5, col));
    ui.painter().line_segment([c + Vec2::new(3.8, -3.8), c + Vec2::new(-3.8, 3.8)], st(1.5, col));
    let _ = id;
    resp
}

fn node_tag_info<'a>(p: &Profile, t: &'a crate::i18n::Strings) -> (&'a str, bool) {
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
