use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::core::{AppEvent, EventSink};

pub const ICON_32_PNG: &[u8] = include_bytes!("../icons/32x32.png");
pub const ICON_128_PNG: &[u8] = include_bytes!("../icons/128x128.png");

const MAX_QUICK_NODES: usize = 10;
const MAX_NODE_LABEL_CHARS: usize = 46;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraySnapshot {
    pub running: bool,
    pub busy: bool,
    pub tun_mode: bool,
    pub exit_ip: String,
    pub down_bps: u64,
    pub active_id: Option<String>,
    /// (profile_id, display_name, is_favorite)
    pub nodes: Vec<(String, String, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayIconState {
    Idle,
    Busy,
    Connected,
}

impl TraySnapshot {
    fn icon_state(&self) -> TrayIconState {
        if self.busy {
            TrayIconState::Busy
        } else if self.running {
            TrayIconState::Connected
        } else {
            TrayIconState::Idle
        }
    }
}

/// Captures only the rendered visual state so `update_state` skips D-Bus/Win32
/// refreshes whenever nothing visible changed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RenderedTrayKey {
    locale: String,
    icon_state: TrayIconState,
    status_line: String,
    tun_mode: bool,
    active_id: Option<String>,
    quick_nodes: Vec<(String, String, bool)>,
}

fn normalize_locale(loc: &str) -> String {
    if loc == "en" {
        "en".into()
    } else {
        "tr".into()
    }
}

fn ordered_quick_nodes(nodes: &[(String, String, bool)]) -> Vec<(String, String, bool)> {
    let mut out = Vec::with_capacity(nodes.len().min(MAX_QUICK_NODES));
    for item in nodes.iter().filter(|(_, _, fav)| *fav) {
        if out.len() >= MAX_QUICK_NODES {
            return out;
        }
        out.push(item.clone());
    }
    for item in nodes.iter().filter(|(_, _, fav)| !*fav) {
        if out.len() >= MAX_QUICK_NODES {
            return out;
        }
        out.push(item.clone());
    }
    out
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}

fn format_speed_down(down_bps: u64) -> Option<String> {
    if down_bps < 1024 {
        return None;
    }
    let mbps = (down_bps as f64 * 8.0) / 1_000_000.0;
    if mbps < 0.1 {
        let kbps = ((down_bps as f64 / 1024.0).round() as u64).max(1);
        Some(format!("{kbps} KB/s ↓"))
    } else if mbps >= 100.0 {
        Some(format!("{mbps:.0} Mbps ↓"))
    } else {
        Some(format!("{mbps:.1} Mbps ↓"))
    }
}

fn format_status_header(snap: &TraySnapshot, locale: &str) -> String {
    let en = locale == "en";
    if snap.busy {
        return if en {
            "● Connecting…".into()
        } else {
            "● Bağlanıyor…".into()
        };
    }
    if !snap.running {
        return if en {
            "○ Disconnected".into()
        } else {
            "○ Bağlı Değil".into()
        };
    }

    let mut line = if en {
        String::from("● Connected")
    } else {
        String::from("● Bağlı")
    };
    if !snap.exit_ip.trim().is_empty() {
        line.push_str(" · ");
        line.push_str(snap.exit_ip.trim());
    }
    if let Some(spd) = format_speed_down(snap.down_bps) {
        line.push_str(" · ");
        line.push_str(&spd);
    }
    line
}

fn format_node_label(name: &str, is_fav: bool, is_active: bool) -> String {
    let clean = truncate_label(name.trim(), MAX_NODE_LABEL_CHARS);
    match (is_active, is_fav) {
        (true, true) => format!("✓ ★ {clean}"),
        (true, false) => format!("✓ {clean}"),
        (false, true) => format!("★ {clean}"),
        (false, false) => clean,
    }
}

struct MenuLabels {
    status: String,
    primary_action: &'static str,
    mode_label: &'static str,
    nodes_menu: &'static str,
    no_nodes: &'static str,
    show_window: &'static str,
    quit: &'static str,
}

fn build_labels(snap: &TraySnapshot, locale: &str) -> MenuLabels {
    let en = locale == "en";
    let status = format_status_header(snap, locale);
    let primary_action = if snap.running || snap.busy {
        if en { "Disconnect" } else { "Bağlantıyı Kes" }
    } else if en {
        "Connect"
    } else {
        "Bağlan"
    };
    let mode_label = if snap.tun_mode {
        if en {
            "Mode: Full VPN (TUN)"
        } else {
            "Mod: Tam VPN (TUN)"
        }
    } else if en {
        "Mode: System Proxy"
    } else {
        "Mod: Sistem Proxy"
    };
    let nodes_menu = if en { "Quick Nodes" } else { "Hızlı Sunucular" };
    let no_nodes = if en { "No servers" } else { "Sunucu yok" };
    let show_window = if en { "Show Window" } else { "Pencereyi Göster" };
    let quit = if en { "Quit" } else { "Çıkış" };

    MenuLabels {
        status,
        primary_action,
        mode_label,
        nodes_menu,
        no_nodes,
        show_window,
        quit,
    }
}

fn render_key(snap: &TraySnapshot, locale: &str) -> RenderedTrayKey {
    RenderedTrayKey {
        locale: locale.to_string(),
        icon_state: snap.icon_state(),
        status_line: format_status_header(snap, locale),
        tun_mode: snap.tun_mode,
        active_id: snap.active_id.clone(),
        quick_nodes: ordered_quick_nodes(&snap.nodes),
    }
}

// ---------------------------------------------------------------------------
// Dynamic colored status icon baking (from ICON_32_PNG, 3 pre-baked variants)
// ---------------------------------------------------------------------------

struct BakedRgbaIcons {
    width: u32,
    height: u32,
    idle: Vec<u8>,
    busy: Vec<u8>,
    connected: Vec<u8>,
}

fn blend_over(dst: [u8; 4], src_r: f32, src_g: f32, src_b: f32, src_a: f32) -> [u8; 4] {
    let sa = src_a.clamp(0.0, 1.0);
    if sa <= 0.001 {
        return dst;
    }
    let da = (dst[3] as f32) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.001 {
        return [0, 0, 0, 0];
    }
    let mix = |sc: f32, dc: u8| -> u8 {
        let v = (sc * sa + (dc as f32) * da * (1.0 - sa)) / out_a;
        v.round().clamp(0.0, 255.0) as u8
    };
    [
        mix(src_r, dst[0]),
        mix(src_g, dst[1]),
        mix(src_b, dst[2]),
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

fn paint_status_badge(
    rgba: &mut [u8],
    w: u32,
    h: u32,
    core_rgb: (f32, f32, f32),
    hi_rgb: (f32, f32, f32),
    edge_rgb: (f32, f32, f32),
    ring_rgb: (f32, f32, f32),
) {
    let scale = (w.min(h) as f32) / 32.0;
    let r_dot = 4.5 * scale;
    let r_ring = r_dot + 1.6 * scale;
    let r_glow = r_ring + 1.4 * scale;
    let cx = (w as f32) - r_ring - 0.8 * scale;
    let cy = (h as f32) - r_ring - 0.8 * scale;

    for y in 0..h {
        let fy = (y as f32) + 0.5;
        let dy = fy - cy;
        if dy.abs() > r_glow + 1.5 {
            continue;
        }
        for x in 0..w {
            let fx = (x as f32) + 0.5;
            let dx = fx - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r_glow + 1.0 {
                continue;
            }
            let idx = ((y * w + x) * 4) as usize;
            if idx + 3 >= rgba.len() {
                continue;
            }
            let mut px = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];

            // Subtle outer glow halo beyond the dark ring
            if dist > r_ring - 0.5 && dist <= r_glow {
                let t = 1.0 - ((dist - r_ring).max(0.0) / (r_glow - r_ring).max(0.001));
                let glow_a = (t * t) * 0.28;
                px = blend_over(px, core_rgb.0, core_rgb.1, core_rgb.2, glow_a);
            }

            // Crisp dark outline ring so badge pops on both light and dark panels
            if dist <= r_ring + 0.6 {
                let ring_cov = (r_ring + 0.5 - dist).clamp(0.0, 1.0);
                px = blend_over(px, ring_rgb.0, ring_rgb.1, ring_rgb.2, ring_cov * 0.95);
            }

            // Inner glowing colored status dot with soft top-left specular highlight
            if dist <= r_dot + 0.6 {
                let dot_cov = (r_dot + 0.5 - dist).clamp(0.0, 1.0);
                let norm = (dist / r_dot.max(0.001)).clamp(0.0, 1.0);
                // Specular highlight shifted slightly up-left
                let hdx = (dx + r_dot * 0.30) / r_dot.max(0.001);
                let hdy = (dy + r_dot * 0.30) / r_dot.max(0.001);
                let hi = (1.0 - (hdx * hdx + hdy * hdy).sqrt()).clamp(0.0, 1.0);
                let hi_w = hi * hi * 0.55;
                let edge_w = (norm * norm * 0.35).clamp(0.0, 0.35);

                let r = core_rgb.0 * (1.0 - edge_w) + edge_rgb.0 * edge_w;
                let g = core_rgb.1 * (1.0 - edge_w) + edge_rgb.1 * edge_w;
                let b = core_rgb.2 * (1.0 - edge_w) + edge_rgb.2 * edge_w;

                let fr = r * (1.0 - hi_w) + hi_rgb.0 * hi_w;
                let fg = g * (1.0 - hi_w) + hi_rgb.1 * hi_w;
                let fb = b * (1.0 - hi_w) + hi_rgb.2 * hi_w;

                px = blend_over(px, fr, fg, fb, dot_cov);
            }

            rgba[idx] = px[0];
            rgba[idx + 1] = px[1];
            rgba[idx + 2] = px[2];
            rgba[idx + 3] = px[3];
        }
    }
}

fn bake_all_rgba_icons() -> Option<BakedRgbaIcons> {
    let img = image::load_from_memory(ICON_32_PNG).ok()?;
    let base_rgba = img.to_rgba8();
    let (w, h) = base_rgba.dimensions();
    let base = base_rgba.into_raw();

    // 1. Idle: subtle desaturated cool-slate tint
    let mut idle = base.clone();
    for px in idle.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        // Desaturate 68% toward cool slate and slightly soften brightness
        let sr = lum * 0.84;
        let sg = lum * 0.90;
        let sb = (lum * 1.02).min(255.0);
        px[0] = ((r * 0.32 + sr * 0.68) * 0.88).round().clamp(0.0, 255.0) as u8;
        px[1] = ((g * 0.32 + sg * 0.68) * 0.88).round().clamp(0.0, 255.0) as u8;
        px[2] = ((b * 0.32 + sb * 0.68) * 0.92).round().clamp(0.0, 255.0) as u8;
    }

    // 2. Connected: vibrant base icon + emerald/teal glowing status dot
    let mut connected = base.clone();
    paint_status_badge(
        &mut connected,
        w,
        h,
        (16.0, 185.0, 129.0),  // #10b981 emerald core
        (94.0, 234.0, 212.0),  // #5eead4 teal specular highlight
        (5.0, 150.0, 105.0),   // #059669 deep emerald edge
        (11.0, 17.0, 24.0),    // crisp dark slate ring
    );

    // 3. Busy: base icon + warm amber (#fbbf24) status dot
    let mut busy = base;
    paint_status_badge(
        &mut busy,
        w,
        h,
        (251.0, 191.0, 36.0),  // #fbbf24 warm amber core
        (254.0, 240.0, 138.0), // #fef08a soft highlight
        (217.0, 119.0, 6.0),   // #d97706 deep amber edge
        (18.0, 16.0, 11.0),    // crisp dark outline ring
    );

    Some(BakedRgbaIcons {
        width: w,
        height: h,
        idle,
        busy,
        connected,
    })
}

#[cfg(target_os = "linux")]
fn rgba_to_argb(rgba: &[u8]) -> Vec<u8> {
    let mut argb = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        argb.push(px[3]);
        argb.push(px[0]);
        argb.push(px[1]);
        argb.push(px[2]);
    }
    argb
}

#[cfg(target_os = "linux")]
fn escape_ksni_label(s: &str) -> String {
    s.replace('_', "__")
}

#[cfg(target_os = "windows")]
fn escape_win_label(s: &str) -> String {
    s.replace('&', "&&")
}

// ---------------------------------------------------------------------------
// Linux ksni Tray implementation
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
struct LinuxIcons {
    w: i32,
    h: i32,
    idle: Vec<u8>,
    busy: Vec<u8>,
    connected: Vec<u8>,
}

#[cfg(target_os = "linux")]
impl LinuxIcons {
    fn from_baked(baked: Option<BakedRgbaIcons>) -> Self {
        match baked {
            Some(b) => Self {
                w: b.width as i32,
                h: b.height as i32,
                idle: rgba_to_argb(&b.idle),
                busy: rgba_to_argb(&b.busy),
                connected: rgba_to_argb(&b.connected),
            },
            None => Self {
                w: 0,
                h: 0,
                idle: Vec::new(),
                busy: Vec::new(),
                connected: Vec::new(),
            },
        }
    }

    fn pixmap(&self, state: TrayIconState) -> Vec<ksni::Icon> {
        let data = match state {
            TrayIconState::Idle => &self.idle,
            TrayIconState::Busy => &self.busy,
            TrayIconState::Connected => &self.connected,
        };
        if data.is_empty() || self.w <= 0 || self.h <= 0 {
            Vec::new()
        } else {
            vec![ksni::Icon {
                width: self.w,
                height: self.h,
                data: data.clone(),
            }]
        }
    }
}

#[cfg(target_os = "linux")]
struct LinuxTray {
    sink: EventSink,
    locale: String,
    snapshot: TraySnapshot,
    icons: LinuxIcons,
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
        self.icons.pixmap(self.snapshot.icon_state())
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Aether VPN".into(),
            description: format_status_header(&self.snapshot, &self.locale),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.sink)(AppEvent::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{StandardItem, SubMenu};

        let labels = build_labels(&self.snapshot, &self.locale);
        let is_active_or_busy = self.snapshot.running || self.snapshot.busy;

        let quick_nodes = ordered_quick_nodes(&self.snapshot.nodes);
        let node_items: Vec<ksni::MenuItem<Self>> = if quick_nodes.is_empty() {
            vec![StandardItem {
                label: escape_ksni_label(labels.no_nodes),
                enabled: false,
                ..Default::default()
            }
            .into()]
        } else {
            quick_nodes
                .into_iter()
                .map(|(id, name, is_fav)| {
                    let is_active = self
                        .snapshot
                        .active_id
                        .as_deref()
                        .map(|a| a == id)
                        .unwrap_or(false);
                    let lbl = escape_ksni_label(&format_node_label(&name, is_fav, is_active));
                    let node_id = id;
                    StandardItem {
                        label: lbl,
                        activate: Box::new(move |this: &mut Self| {
                            (this.sink)(AppEvent::SelectNodeFromTray(node_id.clone()));
                        }),
                        ..Default::default()
                    }
                    .into()
                })
                .collect()
        };

        vec![
            StandardItem {
                label: escape_ksni_label(&labels.status),
                enabled: false,
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: escape_ksni_label(labels.primary_action),
                activate: Box::new(move |this: &mut Self| {
                    if is_active_or_busy {
                        (this.sink)(AppEvent::DisconnectFromTray);
                    } else {
                        (this.sink)(AppEvent::ConnectFromTray);
                    }
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: escape_ksni_label(labels.mode_label),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::ToggleTunFromTray)),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: escape_ksni_label(labels.nodes_menu),
                submenu: node_items,
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: escape_ksni_label(labels.show_window),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::ShowWindow)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: escape_ksni_label(labels.quit),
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

// ---------------------------------------------------------------------------
// Windows tray-icon implementation
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
struct WinIcons {
    idle: Option<tray_icon::Icon>,
    busy: Option<tray_icon::Icon>,
    connected: Option<tray_icon::Icon>,
}

#[cfg(target_os = "windows")]
impl WinIcons {
    fn from_baked(baked: Option<BakedRgbaIcons>) -> Self {
        match baked {
            Some(b) => Self {
                idle: tray_icon::Icon::from_rgba(b.idle, b.width, b.height).ok(),
                busy: tray_icon::Icon::from_rgba(b.busy, b.width, b.height).ok(),
                connected: tray_icon::Icon::from_rgba(b.connected, b.width, b.height).ok(),
            },
            None => Self {
                idle: None,
                busy: None,
                connected: None,
            },
        }
    }

    fn get(&self, state: TrayIconState) -> Option<tray_icon::Icon> {
        match state {
            TrayIconState::Idle => self.idle.clone(),
            TrayIconState::Busy => self.busy.clone(),
            TrayIconState::Connected => self.connected.clone(),
        }
    }
}

#[cfg(target_os = "windows")]
fn build_windows_menu(snap: &TraySnapshot, locale: &str) -> tray_icon::menu::Menu {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    let labels = build_labels(snap, locale);
    let menu = Menu::new();

    let status_item = MenuItem::with_id("status", escape_win_label(&labels.status), false, None);
    let sep1 = PredefinedMenuItem::separator();
    let (primary_id, primary_lbl) = if snap.running || snap.busy {
        ("disconnect", labels.primary_action)
    } else {
        ("connect", labels.primary_action)
    };
    let primary_item = MenuItem::with_id(primary_id, escape_win_label(primary_lbl), true, None);
    let mode_item = MenuItem::with_id(
        "toggle_tun",
        escape_win_label(labels.mode_label),
        true,
        None,
    );

    let nodes_sub = Submenu::new(escape_win_label(labels.nodes_menu), true);
    let quick_nodes = ordered_quick_nodes(&snap.nodes);
    if quick_nodes.is_empty() {
        let empty_item = MenuItem::with_id(
            "node_empty",
            escape_win_label(labels.no_nodes),
            false,
            None,
        );
        let _ = nodes_sub.append(&empty_item);
    } else {
        for (id, name, is_fav) in quick_nodes {
            let is_active = snap
                .active_id
                .as_deref()
                .map(|a| a == id)
                .unwrap_or(false);
            let lbl = escape_win_label(&format_node_label(&name, is_fav, is_active));
            let item = MenuItem::with_id(format!("node:{id}"), lbl, true, None);
            let _ = nodes_sub.append(&item);
        }
    }

    let sep2 = PredefinedMenuItem::separator();
    let show_item = MenuItem::with_id("show", escape_win_label(labels.show_window), true, None);
    let quit_item = MenuItem::with_id("quit", escape_win_label(labels.quit), true, None);

    let _ = menu.append(&status_item);
    let _ = menu.append(&sep1);
    let _ = menu.append(&primary_item);
    let _ = menu.append(&mode_item);
    let _ = menu.append(&nodes_sub);
    let _ = menu.append(&sep2);
    let _ = menu.append(&show_item);
    let _ = menu.append(&quit_item);
    menu
}

#[cfg(target_os = "windows")]
fn format_windows_tooltip(snap: &TraySnapshot, locale: &str) -> String {
    let raw = format!("Aether — {}", format_status_header(snap, locale));
    truncate_label(&raw, 120)
}

// ---------------------------------------------------------------------------
// Public TrayGuard & spawn_tray
// ---------------------------------------------------------------------------

pub struct TrayGuard {
    available: Arc<AtomicBool>,
    locale: Arc<RwLock<String>>,
    last_snapshot: Arc<Mutex<TraySnapshot>>,
    last_rendered: Mutex<Option<RenderedTrayKey>>,
    #[cfg(target_os = "linux")]
    rt: tokio::runtime::Handle,
    #[cfg(target_os = "linux")]
    handle: Arc<Mutex<Option<ksni::Handle<LinuxTray>>>>,
    #[cfg(target_os = "windows")]
    tray: Option<tray_icon::TrayIcon>,
    #[cfg(target_os = "windows")]
    icons: WinIcons,
}

impl TrayGuard {
    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::Relaxed)
    }

    pub fn set_locale(&self, loc: &str) {
        let norm = normalize_locale(loc);
        let changed = match self.locale.write() {
            Ok(mut g) => {
                if *g == norm {
                    false
                } else {
                    *g = norm;
                    true
                }
            }
            Err(_) => false,
        };
        if changed {
            let snap = self
                .last_snapshot
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            self.apply_snapshot(snap);
        }
    }

    pub fn update_state(&self, snap: TraySnapshot) {
        if let Ok(mut g) = self.last_snapshot.lock() {
            *g = snap.clone();
        }
        self.apply_snapshot(snap);
    }

    fn apply_snapshot(&self, snap: TraySnapshot) {
        let loc = self
            .locale
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "tr".into());
        let new_key = render_key(&snap, &loc);
        let new_icon_state = new_key.icon_state;
        let prev_icon_state = match self.last_rendered.lock() {
            Ok(mut guard) => {
                if guard.as_ref() == Some(&new_key) {
                    return;
                }
                let prev_icon = guard.as_ref().map(|k| k.icon_state);
                *guard = Some(new_key);
                prev_icon
            }
            Err(_) => return,
        };

        #[cfg(target_os = "linux")]
        {
            let _ = (prev_icon_state, new_icon_state);
            let handle_opt = self.handle.lock().ok().and_then(|g| g.clone());
            if let Some(h) = handle_opt {
                self.rt.spawn(async move {
                    let _ = h
                        .update(|t| {
                            t.snapshot = snap;
                            t.locale = loc;
                        })
                        .await;
                });
            }
        }

        #[cfg(target_os = "windows")]
        {
            if let Some(ref tray) = self.tray {
                if prev_icon_state != Some(new_icon_state) {
                    if let Some(ic) = self.icons.get(new_icon_state) {
                        let _ = tray.set_icon(Some(ic));
                    }
                }
                let _ = tray.set_tooltip(Some(format_windows_tooltip(&snap, &loc)));
                let menu = build_windows_menu(&snap, &loc);
                tray.set_menu(Some(Box::new(menu)));
            }
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (snap, loc, prev_icon_state, new_icon_state);
        }
    }
}

pub fn spawn_tray(
    rt: &tokio::runtime::Handle,
    sink: EventSink,
    initial_locale: &str,
) -> TrayGuard {
    let available = Arc::new(AtomicBool::new(false));
    let init_loc = normalize_locale(initial_locale);
    let locale = Arc::new(RwLock::new(init_loc.clone()));
    let initial_snap = TraySnapshot::default();
    let last_snapshot = Arc::new(Mutex::new(initial_snap.clone()));
    let initial_key = render_key(&initial_snap, &init_loc);
    let baked = bake_all_rgba_icons();

    #[cfg(target_os = "linux")]
    {
        let icons = LinuxIcons::from_baked(baked);
        let tray = LinuxTray {
            sink,
            locale: init_loc,
            snapshot: initial_snap,
            icons,
        };
        let handle_slot: Arc<Mutex<Option<ksni::Handle<LinuxTray>>>> = Arc::new(Mutex::new(None));
        let handle_c = handle_slot.clone();
        let avail_c = available.clone();
        let snap_c = last_snapshot.clone();
        let loc_c = locale.clone();

        rt.spawn(async move {
            use ksni::TrayMethods;
            match tray.spawn().await {
                Ok(h) => {
                    if let Ok(mut g) = handle_c.lock() {
                        *g = Some(h.clone());
                    }
                    // Sync any state updates that arrived while D-Bus was registering
                    let latest_snap = snap_c.lock().map(|g| g.clone()).unwrap_or_default();
                    let latest_loc = loc_c
                        .read()
                        .map(|g| g.clone())
                        .unwrap_or_else(|_| "tr".into());
                    let _ = h
                        .update(|t| {
                            t.snapshot = latest_snap;
                            t.locale = latest_loc;
                        })
                        .await;

                    // Only report tray as available if desktop has a StatusNotifierWatcher
                    // (e.g. KDE Plasma, Waybar, GNOME+AppIndicator); otherwise hiding the window
                    // would strand the user without a way to bring it back.
                    let has_watcher = has_status_notifier_watcher().await;
                    avail_c.store(has_watcher, Ordering::Relaxed);
                }
                Err(_) => {
                    avail_c.store(false, Ordering::Relaxed);
                }
            }
        });

        TrayGuard {
            available,
            locale,
            last_snapshot,
            last_rendered: Mutex::new(Some(initial_key)),
            rt: rt.clone(),
            handle: handle_slot,
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = rt;
        use tray_icon::menu::MenuEvent;
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let icons = WinIcons::from_baked(baked);
        let menu = build_windows_menu(&initial_snap, &init_loc);
        let tooltip = format_windows_tooltip(&initial_snap, &init_loc);

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(tooltip);
        if let Some(ic) = icons.get(TrayIconState::Idle) {
            builder = builder.with_icon(ic);
        }
        let tray = builder.build().ok();
        available.store(tray.is_some(), Ordering::Relaxed);

        let sink_menu = sink.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            let id = ev.id.0.as_str();
            match id {
                "connect" => sink_menu(AppEvent::ConnectFromTray),
                "disconnect" => sink_menu(AppEvent::DisconnectFromTray),
                "toggle_tun" => sink_menu(AppEvent::ToggleTunFromTray),
                "show" => sink_menu(AppEvent::ShowWindow),
                "quit" => sink_menu(AppEvent::QuitApp),
                _ => {
                    if let Some(node_id) = id.strip_prefix("node:") {
                        sink_menu(AppEvent::SelectNodeFromTray(node_id.to_string()));
                    }
                }
            }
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
            last_snapshot,
            last_rendered: Mutex::new(Some(initial_key)),
            tray,
            icons,
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (rt, sink, baked);
        TrayGuard {
            available,
            locale,
            last_snapshot,
            last_rendered: Mutex::new(Some(initial_key)),
        }
    }
}
