#![allow(dead_code)]

use egui::{
    Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Mesh,
    Pos2, Rect, Sense, Shadow, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::VecDeque;
use std::sync::Arc;

use crate::spring::{hex_rgb, lerp_color, rgb_to_color32, with_alpha};

// Embedded lean Solstice fonts (Inter matches Electron --font-sans; DejaVuSansMono for crisp tabular/mono)
const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const FONT_LIGHT: &[u8] = include_bytes!("../assets/fonts/Inter-Light.ttf");
const FONT_MONO: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");

pub const MOOD_IDS: [&str; 4] = ["sage", "apricot", "pearl", "rose"];

#[derive(Clone, Copy)]
pub struct MoodDef {
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    pub c3: [f32; 3],
    pub accent_dark: [f32; 3],
    pub on_accent_dark: [f32; 3],
    pub accent_light: [f32; 3],
    pub on_accent_light: [f32; 3],
}

pub fn mood_def(id: &str) -> MoodDef {
    match id {
        "apricot" => MoodDef {
            c1: hex_rgb(0xfb923c),
            c2: hex_rgb(0xf472b6),
            c3: hex_rgb(0xfde68a),
            accent_dark: hex_rgb(0xfba465),
            on_accent_dark: hex_rgb(0x2c1104),
            accent_light: hex_rgb(0xb74112),
            on_accent_light: hex_rgb(0xffffff),
        },
        "pearl" => MoodDef {
            c1: hex_rgb(0x7dd3fc),
            c2: hex_rgb(0xc4b5fd),
            c3: hex_rgb(0x99f6e4),
            accent_dark: hex_rgb(0x7dd3fc),
            on_accent_dark: hex_rgb(0x062030),
            accent_light: hex_rgb(0x036499),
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
            c1: hex_rgb(0x59f2ce),
            c2: hex_rgb(0xf59e0b),
            c3: hex_rgb(0x6ee7b7),
            accent_dark: hex_rgb(0x59f2ce),
            on_accent_dark: hex_rgb(0x042419),
            accent_light: hex_rgb(0x056e60),
            on_accent_light: hex_rgb(0xffffff),
        },
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub light: f32,
    pub bg_rgb: [f32; 3],
    pub c1_rgb: [f32; 3],
    pub c2_rgb: [f32; 3],
    pub c3_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
    pub text: Color32,
    pub sub: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub well: Color32,
    pub well_hover: Color32,
    pub pillow_bg: Color32,
    pub pillow_sheen: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub drawer_bg: Color32,
    pub shadow_tint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub c1: Color32,
    pub c2: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub warn_border: Color32,
    pub err: Color32,
    pub err_bg: Color32,
    pub err_border: Color32,
}

pub fn build_palette(
    light: f32,
    cur_c1: [f32; 3],
    cur_c2: [f32; 3],
    cur_c3: [f32; 3],
    cur_accent: [f32; 3],
    cur_on_accent: [f32; 3],
) -> Palette {
    let l = light.clamp(0.0, 1.0);
    // Midnight and ice surfaces
    let bg_dark = hex_rgb(0x090d1c);
    let bg_light = hex_rgb(0xf2f5fc);
    let bg_rgb = [
        bg_dark[0] + (bg_light[0] - bg_dark[0]) * l,
        bg_dark[1] + (bg_light[1] - bg_dark[1]) * l,
        bg_dark[2] + (bg_light[2] - bg_dark[2]) * l,
    ];
    Palette {
        light: l,
        bg_rgb,
        c1_rgb: cur_c1,
        c2_rgb: cur_c2,
        c3_rgb: cur_c3,
        accent_rgb: cur_accent,
        text: lerp_color(
            Color32::from_rgb(242, 244, 247),
            Color32::from_rgb(19, 22, 27),
            l,
        ),
        sub: lerp_color(
            Color32::from_rgb(180, 191, 214),
            Color32::from_rgb(74, 82, 96),
            l,
        ),
        muted: lerp_color(
            Color32::from_rgb(149, 163, 192),
            Color32::from_rgb(82, 94, 119),
            l,
        ),
        border: lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 19),
            Color32::from_rgba_unmultiplied(19, 22, 27, 22),
            l,
        ),
        border_strong: lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 36),
            Color32::from_rgba_unmultiplied(19, 22, 27, 42),
            l,
        ),
        well: lerp_color(
            Color32::from_rgb(15, 21, 39),
            Color32::from_rgb(232, 237, 249),
            l,
        ),
        well_hover: lerp_color(
            Color32::from_rgb(34, 43, 69),
            Color32::from_rgb(219, 227, 246),
            l,
        ),
        pillow_bg: lerp_color(
            Color32::from_rgba_unmultiplied(23, 31, 54, 246),
            Color32::from_rgba_unmultiplied(255, 255, 255, 250),
            l,
        ),
        pillow_sheen: lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            Color32::from_rgba_unmultiplied(255, 255, 255, 180),
            l,
        ),
        sidebar_bg: lerp_color(
            Color32::from_rgb(14, 19, 36),
            Color32::from_rgb(230, 235, 248),
            l,
        ),
        card_bg: lerp_color(
            Color32::from_rgba_unmultiplied(21, 28, 49, 248),
            Color32::from_rgba_unmultiplied(255, 255, 255, 252),
            l,
        ),
        drawer_bg: lerp_color(
            Color32::from_rgba_unmultiplied(14, 20, 38, 250),
            Color32::from_rgba_unmultiplied(252, 252, 250, 250),
            l,
        ),
        shadow_tint: lerp_color(
            Color32::from_rgb(0, 0, 0),
            Color32::from_rgb(24, 22, 18),
            l,
        ),
        accent: rgb_to_color32(cur_accent, 255),
        on_accent: rgb_to_color32(cur_on_accent, 255),
        c1: rgb_to_color32(cur_c1, 255),
        c2: rgb_to_color32(cur_c2, 255),
        ok: lerp_color(
            Color32::from_rgb(52, 211, 153),
            Color32::from_rgb(15, 138, 95),
            l,
        ),
        warn: lerp_color(
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(180, 83, 9),
            l,
        ),
        warn_border: lerp_color(
            Color32::from_rgba_unmultiplied(245, 158, 11, 96),
            Color32::from_rgba_unmultiplied(180, 83, 9, 89),
            l,
        ),
        err: lerp_color(
            Color32::from_rgb(251, 113, 133),
            Color32::from_rgb(190, 18, 60),
            l,
        ),
        err_bg: lerp_color(
            Color32::from_rgba_unmultiplied(251, 113, 133, 28),
            Color32::from_rgba_unmultiplied(190, 18, 60, 22),
            l,
        ),
        err_border: lerp_color(
            Color32::from_rgba_unmultiplied(251, 113, 133, 88),
            Color32::from_rgba_unmultiplied(190, 18, 60, 74),
            l,
        ),
    }
}

/// Calm Electron-calibrated Solstice silk orb intensity
#[inline]
pub fn silk_target_intensity(running: bool, busy: bool, is_light: bool) -> f32 {
    if running {
        if is_light { 0.34 } else { 0.28 }
    } else if busy {
        if is_light { 0.24 } else { 0.20 }
    } else if is_light {
        0.16
    } else {
        0.13
    }
}

/// Calm Electron-calibrated silk ribbon opacity (zero when idle)
#[inline]
pub fn silk_target_wave_alpha(running: bool, busy: bool, is_light: bool) -> f32 {
    if running {
        if is_light { 0.24 } else { 0.19 }
    } else if busy {
        if is_light { 0.14 } else { 0.11 }
    } else {
        0.0
    }
}

#[inline]
pub fn st(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

#[inline]
pub fn font_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

#[inline]
pub fn font_light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}

#[inline]
pub fn font_reg(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

#[inline]
pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert(
        "inter_reg".into(),
        Arc::new(FontData::from_static(FONT_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_semi".into(),
        Arc::new(FontData::from_static(FONT_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "inter_light".into(),
        Arc::new(FontData::from_static(FONT_LIGHT)),
    );
    fonts.font_data.insert(
        "dejavu_mono".into(),
        Arc::new(FontData::from_static(FONT_MONO)),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["inter_reg".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["inter_semi".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Name("light".into()),
        vec!["inter_light".into(), "dejavu_mono".into()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["dejavu_mono".into(), "inter_reg".into()],
    );
    ctx.set_fonts(fonts);
}

/// Subtle Electron `.pillow` surface (soft contact shadow, whisper 1px top inset sheen, clean 1px border)
pub fn paint_pillow(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    pal: &Palette,
    border_col: Option<Color32>,
) {
    let cr = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
    let ambient = Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 18 } else { 68 }),
    };
    let contact = Shadow {
        offset: [0, 2],
        blur: 5,
        spread: 0,
        color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 10 } else { 36 }),
    };
    painter.add(ambient.as_shape(rect, cr));
    painter.add(contact.as_shape(rect, cr));

    // Matte velvet / morning porcelain pillow fill
    painter.rect_filled(rect, cr, pal.pillow_bg);

    // Gentle 1px top inset sheen (matches CSS inset 0 1px 0, zero glossy glare)
    paint_top_specular(
        painter,
        rect,
        radius,
        with_alpha(pal.pillow_sheen, if pal.light > 0.5 { 180 } else { 22 }),
    );

    painter.rect_stroke(
        rect,
        cr,
        st(1.0, border_col.unwrap_or(pal.border)),
        StrokeKind::Inside,
    );
}

/// Clean Electron `.proto-slider` / `.mode-slider` accent lozenge (crisp solid fill + subtle soft shadow, NO neon halo or white stroke)
pub fn paint_accent_pill(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    pal: &Palette,
) {
    let cr = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
    let shadow = Shadow {
        offset: [0, 6],
        blur: 14,
        spread: 0,
        color: with_alpha(pal.accent, if pal.light > 0.5 { 28 } else { 36 }),
    };
    painter.add(shadow.as_shape(rect, cr));
    painter.rect_filled(rect, cr, pal.accent);
}

/// Clean Electron `drawSpeedChart()` parity: thin smooth curves + gentle vertical gradient fill, zero neon under-glow or lightbulb tips
pub fn draw_sparkline(
    painter: &egui::Painter,
    rect: Rect,
    pal: &Palette,
    running: bool,
    pebble_time: f32,
    hist_down: &VecDeque<f32>,
    hist_up: &VecDeque<f32>,
) {
    if !running {
        // Calm subtle idle horizon line (matches Electron rgba(255,255,255,0.14) / rgba(28,25,22,0.14))
        let y = rect.bottom() - 5.0;
        let breath = 0.88 + 0.12 * (pebble_time * 1.1).sin();
        let peak_a = ((if pal.light > 0.5 { 36.0 } else { 34.0 }) * breath) as u8;
        let segs = 20usize;
        let mut mesh = Mesh::default();
        let half_w = 0.65_f32;
        for i in 0..=segs {
            let f = i as f32 / segs as f32;
            let x = rect.left() + f * rect.width();
            let env = (f * std::f32::consts::PI).sin().powf(0.65);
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

    let mut max_peak = 256.0 * 1024.0_f32;
    for &v in hist_down {
        if v > max_peak {
            max_peak = v;
        }
    }
    for &v in hist_up {
        if v > max_peak {
            max_peak = v;
        }
    }
    let max_val = max_peak * 1.18;

    let plot = |arr: &VecDeque<f32>, stroke_col: Color32, fill_alpha: u8, lw: f32| {
        let n = arr.len();
        if n < 2 {
            return;
        }
        let pad = 4.0;
        let span = (rect.height() - pad * 2.4).max(1.0);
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

        // Gentle translucent vertical gradient fill under curve
        if fill_alpha > 0 && pts.len() >= 2 {
            let mut mesh = Mesh::default();
            let top_c = with_alpha(stroke_col, fill_alpha);
            let bot_c = with_alpha(stroke_col, 0);
            for (idx, pt) in pts.iter().enumerate() {
                let base = (idx * 2) as u32;
                mesh.colored_vertex(*pt, top_c);
                mesh.colored_vertex(Pos2::new(pt.x, rect.bottom()), bot_c);
                if idx + 1 < pts.len() {
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base + 1, base + 3, base + 2);
                }
            }
            painter.add(Shape::mesh(mesh));
        }

        // Clean thin curve stroke (zero thick neon under-glow)
        painter.add(Shape::line(pts.clone(), st(lw, stroke_col)));

        // Subtle crisp leading dot (no giant lightbulb halo)
        if let Some(&tip) = pts.last() {
            painter.circle_filled(tip, 2.0, stroke_col);
        }
    };

    plot(hist_up, pal.c2, 32, 1.4);
    plot(hist_down, pal.c1, 50, 1.9);
}

// ============================================================================
// SHARED DRAWING & INTERACTIVE UI PRIMITIVES
// ============================================================================

/// Smooth vertical gradient fill mesh inside `rect`
pub fn paint_vertical_fade_rect(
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

/// Tapered 1px top inset highlight that fades softly to 0 near rounded corners
pub fn paint_top_specular(painter: &egui::Painter, rect: Rect, radius: f32, col: Color32) {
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
    for (i, &(x, c)) in [(x0, zero), (x1, col), (x2, col), (x3, zero)]
        .iter()
        .enumerate()
    {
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

/// Smooth horizontal rounded gradient bar (`c_left` -> `c_right`)
pub fn paint_gradient_bar(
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
    painter.circle_filled(Pos2::new(x0, rect.center().y), r, c_left);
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
pub fn draw_copy_glyph(painter: &egui::Painter, center: Pos2, col: Color32) {
    let front = Rect::from_min_size(center + Vec2::new(-2.0, -2.5), Vec2::new(6.2, 7.2));
    painter.rect_stroke(
        front,
        CornerRadius::same(1),
        st(1.15, col),
        StrokeKind::Middle,
    );
    let p_back = [
        center + Vec2::new(-4.2, 2.2),
        center + Vec2::new(-4.2, -4.4),
        center + Vec2::new(1.8, -4.4),
    ];
    painter.add(Shape::line(p_back.to_vec(), st(1.15, with_alpha(col, 175))));
}

/// Smooth 135-degree diagonal gradient circle (matches CSS linear-gradient(135deg, c1, c2))
pub fn draw_gradient_circle(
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
pub fn draw_rounded_arc(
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
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    if let Some(&first) = pts.first() {
        painter.circle_filled(first, width * 0.5, color);
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, width * 0.5, color);
    }
    painter.add(Shape::line(pts, st(width, color)));
}

/// Crisp closed vector crescent moon icon
pub fn draw_crescent_moon(painter: &egui::Painter, center: Pos2, r: f32, stroke: Stroke) {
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

/// Dual-arrow spinning refresh icon
pub fn draw_refresh_icon(
    painter: &egui::Painter,
    center: Pos2,
    r: f32,
    angle: f32,
    col: Color32,
) {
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

/// Single-line text layout with clean ellipsis truncation (zero wrapping, zero overflow)
pub fn layout_single_line_ellipsis(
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

/// Calm circular drawer icon button matching Electron `.drawer-icon-btn`
pub fn paint_circle_icon<F: FnOnce(&egui::Painter, Pos2, Color32)>(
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
        st(1.0, lerp_color(pal.border_strong, pal.text, hover * 0.16)),
    );
    draw_icon(p, rect.center(), lerp_color(pal.sub, pal.text, hover));
}

pub fn pill_btn(
    ui: &mut Ui,
    label: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(11.5), fg);
    let size = Vec2::new(gal.size().x + 22.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        lerp_color(bg, Color32::WHITE, if bg == fg { 0.0 } else { 0.05 })
    } else {
        bg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    if let Some(b) = border {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            st(1.0, b),
            StrokeKind::Inside,
        );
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

/// Full-height (36px) crisp architectural CTA button for forms and primary actions
pub fn primary_btn(
    ui: &mut Ui,
    label: &str,
    width: Option<f32>,
    enabled: bool,
    pal: &Palette,
) -> egui::Response {
    let fg = if enabled { pal.on_accent } else { pal.muted };
    let bg = if enabled { pal.accent } else { pal.well };
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(12.6), fg);
    let w = width.unwrap_or(gal.size().x + 32.0).max(80.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if enabled && resp.hovered() {
        lerp_color(bg, Color32::WHITE, 0.08)
    } else {
        bg
    };
    let cr = CornerRadius::same(8);
    if enabled {
        let shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: with_alpha(pal.accent, if pal.light > 0.5 { 34 } else { 32 }),
        };
        ui.painter().add(shadow.as_shape(rect, cr));
    }
    ui.painter().rect_filled(rect, cr, fill);
    if !enabled {
        ui.painter().rect_stroke(rect, cr, st(1.0, pal.border), StrokeKind::Inside);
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

/// Native-feeling custom-framed singleline input (36px height, crisp focus ring, proper padding)
#[allow(clippy::too_many_arguments)]
pub fn styled_input(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    width: f32,
    hint: &str,
    is_mono: bool,
    is_password: bool,
    pal: &Palette,
) -> egui::Response {
    let w = width.max(80.0);
    let h = 40.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let cr = CornerRadius::same(8);
    // Paint recessed inset fill behind the TextEdit before creating child UI
    ui.painter().rect_filled(rect, cr, pal.well);

    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 11.0, rect.top() + 3.0),
        Pos2::new((rect.right() - 11.0).max(rect.left() + 24.0), rect.bottom() - 3.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let font = if is_mono { font_mono(12.0) } else { font_reg(12.4) };
    let resp = child.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .password(is_password)
            .desired_width(inner.width())
            .font(font.clone())
            .text_color(pal.text)
            .hint_text(egui::RichText::new(hint).font(font).color(pal.muted)),
    );

    let focused = resp.has_focus();
    let p = ui.painter();
    if focused {
        p.rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(9),
            st(2.5, with_alpha(pal.accent, 44)),
            StrokeKind::Outside,
        );
    }
    p.rect_stroke(
        rect,
        cr,
        st(
            1.0,
            if focused {
                pal.accent
            } else if resp.hovered() {
                pal.border_strong
            } else {
                pal.border
            },
        ),
        StrokeKind::Inside,
    );
    resp
}

pub fn ghost_btn(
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

pub fn icon_x_btn(ui: &mut Ui, id: Id, pal: &Palette, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let resp = resp.on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().circle_filled(rect.center(), 12.0, pal.err_bg);
    }
    let c = rect.center();
    let col = if resp.hovered() { pal.err } else { pal.muted };
    ui.painter().line_segment(
        [c + Vec2::new(-3.8, -3.8), c + Vec2::new(3.8, 3.8)],
        st(1.5, col),
    );
    ui.painter().line_segment(
        [c + Vec2::new(3.8, -3.8), c + Vec2::new(-3.8, 3.8)],
        st(1.5, col),
    );
    let _ = id;
    resp
}

/// Tactile Solstice pill toggle switch (`36x20`) for Settings/Drawer panels
pub fn toggle_switch(ui: &mut Ui, id: Id, on: bool, pal: &Palette) -> egui::Response {
    let size = Vec2::new(36.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let t = ui.ctx().animate_bool_with_time(id, on, 0.16);
    let cr = CornerRadius::same(10);
    let off_bg = if resp.hovered() {
        pal.well_hover
    } else {
        pal.well
    };
    let track_bg = lerp_color(off_bg, pal.accent, t);
    let track_bd = lerp_color(pal.border_strong, pal.accent, t);

    let p = ui.painter();
    p.rect_filled(rect, cr, track_bg);
    p.rect_stroke(rect, cr, st(1.0, track_bd), StrokeKind::Inside);

    let knob_r = 7.0;
    let x_off = rect.left() + 10.0;
    let x_on = rect.right() - 10.0;
    let knob_x = x_off + (x_on - x_off) * t;
    let knob_c = Pos2::new(knob_x, rect.center().y);
    let knob_off = if pal.light > 0.5 {
        Color32::from_rgb(255, 255, 255)
    } else {
        pal.text
    };
    let knob_col = lerp_color(knob_off, pal.on_accent, t);

    if pal.light > 0.5 {
        p.circle_filled(
            knob_c + Vec2::new(0.0, 1.0),
            knob_r,
            with_alpha(pal.shadow_tint, 24),
        );
    }
    p.circle_filled(knob_c, knob_r, knob_col);
    resp
}

/// Clean subtle segmented chip button for Settings/Drawer controls
pub fn seg_btn(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> egui::Response {
    let fg = if active { pal.on_accent } else { pal.sub };
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(11.5), fg);
    let size = Vec2::new(gal.size().x + 22.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let cr = CornerRadius::same(8);
    let p = ui.painter();
    if active {
        p.rect_filled(rect, cr, pal.accent);
        p.galley(
            Pos2::new(
                rect.center().x - gal.size().x * 0.5,
                rect.center().y - gal.size().y * 0.5,
            ),
            gal,
            pal.on_accent,
        );
    } else {
        let bg = if resp.hovered() {
            pal.well_hover
        } else {
            pal.well
        };
        let bd = if resp.hovered() {
            pal.border_strong
        } else {
            pal.border
        };
        let text_col = if resp.hovered() { pal.text } else { pal.sub };
        p.rect_filled(rect, cr, bg);
        p.rect_stroke(rect, cr, st(1.0, bd), StrokeKind::Inside);
        let gal_draw = if resp.hovered() {
            p.layout_no_wrap(label.into(), font_semi(11.5), text_col)
        } else {
            gal
        };
        p.galley(
            Pos2::new(
                rect.center().x - gal_draw.size().x * 0.5,
                rect.center().y - gal_draw.size().y * 0.5,
            ),
            gal_draw,
            text_col,
        );
    }
    resp
}

// ============================================================================
// MINIMALIST VECTOR NAVIGATION & VPN ICONS
// ============================================================================

/// Minimalist power button glyph (open circle + vertical bar)
pub fn draw_power_icon(painter: &egui::Painter, center: Pos2, r: f32, stroke_w: f32, col: Color32) {
    let gap = 0.56_f32;
    let start = -std::f32::consts::FRAC_PI_2 + gap;
    let sweep = std::f32::consts::TAU - gap * 2.0;
    draw_rounded_arc(painter, center, r, start, sweep, 28, stroke_w, col);
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - r * 1.08),
            Pos2::new(center.x, center.y - r * 0.12),
        ],
        st(stroke_w, col),
    );
    painter.circle_filled(Pos2::new(center.x, center.y - r * 1.08), stroke_w * 0.5, col);
    painter.circle_filled(Pos2::new(center.x, center.y - r * 0.12), stroke_w * 0.5, col);
}

/// Crisp shield outline icon for Connect nav / status
pub fn draw_shield_icon(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let w = size * 0.44;
    let h = size * 0.50;
    let pts = vec![
        Pos2::new(center.x, center.y - h),
        Pos2::new(center.x + w, center.y - h * 0.55),
        Pos2::new(center.x + w * 0.88, center.y + h * 0.22),
        Pos2::new(center.x, center.y + h),
        Pos2::new(center.x - w * 0.88, center.y + h * 0.22),
        Pos2::new(center.x - w, center.y - h * 0.55),
        Pos2::new(center.x, center.y - h),
    ];
    painter.add(Shape::line(pts, st(1.45, col)));
}

/// Crisp server/globe stack icon for Servers nav
pub fn draw_servers_icon(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let w = size * 0.86;
    let h = size * 0.34;
    let top_r = Rect::from_center_size(Pos2::new(center.x, center.y - size * 0.24), Vec2::new(w, h));
    let bot_r = Rect::from_center_size(Pos2::new(center.x, center.y + size * 0.24), Vec2::new(w, h));
    painter.rect_stroke(top_r, CornerRadius::same(2), st(1.35, col), StrokeKind::Middle);
    painter.rect_stroke(bot_r, CornerRadius::same(2), st(1.35, col), StrokeKind::Middle);
    painter.circle_filled(Pos2::new(top_r.left() + 3.2, top_r.center().y), 1.15, col);
    painter.circle_filled(Pos2::new(bot_r.left() + 3.2, bot_r.center().y), 1.15, col);
}

/// Crisp sliders icon for Settings nav
pub fn draw_settings_icon(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let hw = size * 0.44;
    let dy = size * 0.28;
    let rows = [
        (center.y - dy, center.x - hw * 0.35),
        (center.y, center.x + hw * 0.38),
        (center.y + dy, center.x - hw * 0.10),
    ];
    for (y, kx) in rows {
        painter.line_segment(
            [Pos2::new(center.x - hw, y), Pos2::new(center.x + hw, y)],
            st(1.35, col),
        );
        painter.circle_filled(Pos2::new(kx, y), 2.1, col);
    }
}

/// Crisp pulse/waveform icon for Diagnostics nav
pub fn draw_diag_icon(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let hw = size * 0.48;
    let hh = size * 0.38;
    let pts = vec![
        Pos2::new(center.x - hw, center.y),
        Pos2::new(center.x - hw * 0.42, center.y),
        Pos2::new(center.x - hw * 0.16, center.y - hh),
        Pos2::new(center.x + hw * 0.16, center.y + hh * 0.85),
        Pos2::new(center.x + hw * 0.44, center.y),
        Pos2::new(center.x + hw, center.y),
    ];
    painter.add(Shape::line(pts, st(1.45, col)));
}

/// Crisp right chevron (`›`)
pub fn draw_chevron_right(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let pts = vec![
        Pos2::new(center.x - size * 0.28, center.y - size * 0.48),
        Pos2::new(center.x + size * 0.28, center.y),
        Pos2::new(center.x - size * 0.28, center.y + size * 0.48),
    ];
    painter.add(Shape::line(pts, st(1.5, col)));
}

/// Crisp user profile icon for Account nav
pub fn draw_account_icon(painter: &egui::Painter, center: Pos2, size: f32, col: Color32) {
    let head_r = size * 0.23;
    let head_c = Pos2::new(center.x, center.y - size * 0.21);
    painter.circle_stroke(head_c, head_r, st(1.4, col));
    let arc_c = Pos2::new(center.x, center.y + size * 0.48);
    let arc_r = size * 0.44;
    let start = -std::f32::consts::PI * 0.84;
    let sweep = std::f32::consts::PI * 0.68;
    draw_rounded_arc(painter, arc_c, arc_r, start, sweep, 14, 1.4, col);
}

/// Crisp geometric Aether shield + reticle brand emblem
pub fn draw_brand_mark(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    let c = rect.center();
    let u = rect.width() / 28.0;
    for (i, (a, b)) in [((-12.,10.),(-2.,-10.)), ((-3.,10.),(3.,-2.)), ((3.,-2.),(10.,10.))].into_iter().enumerate() {
        let col = if i == 1 { pal.sub } else { pal.accent };
        painter.line_segment([c+Vec2::new(a.0,a.1)*u,c+Vec2::new(b.0,b.1)*u],st(4.2*u,col));
    }
    painter.circle_filled(c+Vec2::new(9.,-9.)*u,2.5*u,pal.accent);
}

/// Crisp vector device icon for active session rows (`desktop`, `web`, `mobile`)
pub fn draw_device_icon(painter: &egui::Painter, center: Pos2, client: &str, col: Color32) {
    let lower = client.to_ascii_lowercase();
    if lower.contains("web") {
        painter.circle_stroke(center, 5.8, st(1.3, col));
        painter.line_segment(
            [center + Vec2::new(-5.6, 0.0), center + Vec2::new(5.6, 0.0)],
            st(1.15, col),
        );
        painter.line_segment(
            [center + Vec2::new(0.0, -5.6), center + Vec2::new(0.0, 5.6)],
            st(1.15, col),
        );
    } else if lower.contains("mobile") || lower.contains("android") || lower.contains("ios") {
        let r = Rect::from_center_size(center, Vec2::new(7.6, 12.0));
        painter.rect_stroke(r, CornerRadius::same(2), st(1.3, col), StrokeKind::Middle);
        painter.circle_filled(Pos2::new(center.x, r.bottom() - 2.3), 0.9, col);
    } else {
        let mon = Rect::from_center_size(center + Vec2::new(0.0, -1.6), Vec2::new(11.6, 7.6));
        painter.rect_stroke(mon, CornerRadius::same(2), st(1.3, col), StrokeKind::Middle);
        painter.line_segment(
            [Pos2::new(center.x, mon.bottom()), Pos2::new(center.x, mon.bottom() + 2.6)],
            st(1.3, col),
        );
        painter.line_segment(
            [
                Pos2::new(center.x - 3.2, mon.bottom() + 2.6),
                Pos2::new(center.x + 3.2, mon.bottom() + 2.6),
            ],
            st(1.3, col),
        );
    }
}
