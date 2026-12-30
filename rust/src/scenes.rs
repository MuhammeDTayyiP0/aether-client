//! Resolution-independent illustrations for the native client. All animation uses
//! the existing motion clock, which pauses when reduced motion is enabled.
use crate::spring::with_alpha;
use crate::style::{draw_gradient_circle, font_mono, font_semi, st, Palette};
use egui::{Align2, Color32 as C, Mesh, Painter, Pos2, Rect, Shape, StrokeKind, Vec2};

fn stars(p: &Painter, r: Rect, time: f32) {
    for i in 0..95 {
        let x = (i * 179 + 7) % 211;
        let y = (i * i * 29 + 19 * i + 5) % 197;
        let pos = r.min + Vec2::new(r.width() * x as f32 / 211., r.height() * y as f32 / 197.);
        p.circle_filled(
            pos,
            if i % 8 == 0 { 1.15 } else { 0.65 },
            with_alpha(C::WHITE, (140. + 85. * (time + i as f32).sin()) as u8),
        );
    }
}

// A sky, a luminous sun, and six ridgelines built as triangle strips.
pub fn landscape(p: &Painter, r: Rect, time: f32, light: bool) {
    let p = &p.with_clip_rect(r.intersect(p.clip_rect()));
    let sky = if light {
        [0x5295cc, 0xffcfad, 0x765084]
    } else {
        [0x111837, 0x6463c6, 0xffb69f]
    };
    let rgb = |v: u32| C::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let mut m = Mesh::default();
    for (i, (y, c)) in [(0., sky[0]), (0.38, sky[1]), (0.64, sky[2]), (1., sky[0])]
        .into_iter()
        .enumerate()
    {
        for x in [r.left(), r.right()] {
            m.colored_vertex(Pos2::new(x, r.top() + y * r.height()), rgb(c));
        }
        if i > 0 {
            let a = i as u32 * 2;
            m.add_triangle(a - 2, a - 1, a);
            m.add_triangle(a - 1, a, a + 1);
        }
    }
    p.add(Shape::mesh(m));
    stars(p, Rect::from_min_max(r.min, r.right_center()), time);
    let sun = r.min + r.size() * Vec2::new(0.65, 0.44 + 0.012 * (time * 0.7).sin());
    let radius = r.width().min(r.height()) * 0.18;
    for k in 1..8 {
        p.circle_filled(
            sun,
            radius * (1. + k as f32 * 0.078),
            C::from_rgba_premultiplied(9, 7, 5, 10),
        );
    }
    draw_gradient_circle(p, sun, radius, rgb(0xffffe7), rgb(0xffbc8b));
    for (j, tone) in [0x9b74aa, 0x685fa0, 0x414e8b, 0x2b396d, 0x17264f, 0x0c1634]
        .into_iter()
        .enumerate()
    {
        let mut mesh = Mesh::default();
        let j = j as f32;
        for i in 0..=116 {
            let u = i as f32 / 116.;
            let a = u * 6. + j * 1.8;
            let h = 0.52
                + j * 0.076
                + 0.084 * a.sin()
                + 0.032 * (a * 2.7).cos()
                + 0.011 * (a * 8.).sin()
                + 0.005 * (a * 39.).sin();
            let x = r.left() + u * r.width();
            mesh.colored_vertex(Pos2::new(x, r.top() + r.height() * h), rgb(tone));
            mesh.colored_vertex(Pos2::new(x, r.bottom()), rgb(0x09132f));
            if i > 0 {
                let a = i * 2;
                mesh.add_triangle(a - 2, a - 1, a);
                mesh.add_triangle(a - 1, a, a + 1);
            }
        }
        p.add(Shape::mesh(mesh));
    }
}

// The curved tracks are decorative and never imply a measured location.
pub fn globe(p: &Painter, r: Rect, pal: &Palette, time: f32) {
    let p = &p.with_clip_rect(r.intersect(p.clip_rect()));
    let radius = (r.height() * 0.78).min(r.width() * 0.30);
    let c = r.center() + Vec2::new(0., (radius - r.height() * 0.42).max(0.));
    let col = pal.accent;
    for i in 0..3 {
        p.circle_filled(
            c,
            radius + i as f32 * 4.,
            C::from_rgba_premultiplied(1, 5, 5, 8),
        );
    }
    p.circle_stroke(c, radius, st(1.3, with_alpha(col, 155)));
    for iy in -20..=20 {
        let a = iy as f32 * 0.075;
        for ix in 0..54 {
            let b = (ix as f32 + time * 1.4).rem_euclid(54.) * std::f32::consts::PI / 54.;
            let v = egui::emath::Rot2::from_angle(-0.32) * Vec2::new(a.cos() * b.cos(), a.sin());
            let z = b.sin() * a.cos();
            p.circle_filled(
                c + v * radius,
                0.55 + 0.65 * z,
                with_alpha(col, (46. + 125. * z) as u8),
            );
        }
    }
    for i in 0..3 {
        let dir = egui::emath::Rot2::from_angle(i as f32 * 0.36 - 0.55);
        let point = |t: f32| c + dir * Vec2::new(t.cos() * radius * 1.55, t.sin() * radius * 0.46);
        let arc = (0..=90).map(|k| point(k as f32 * 0.0698)).collect();
        let ink = if i == 1 { pal.c2 } else { col };
        p.add(Shape::line(arc, st(1., with_alpha(ink, 140))));
        let pos = point(time * (0.5 + i as f32 * 0.1) + i as f32 * 1.8);
        p.circle_filled(pos, 6., with_alpha(ink, 48));
        p.circle_filled(pos, 2.8, ink);
    }
}

pub fn scope(p: &Painter, r: Rect, pal: &Palette, time: f32, running: bool) {
    let c = r.center();
    let radius = r.height() * 0.43;
    for k in 1..=4 {
        p.circle_stroke(
            c,
            radius * k as f32 / 4.,
            st(1., with_alpha(pal.accent, 65)),
        );
    }
    for k in 0..60 {
        let d = Vec2::angled(k as f32 * std::f32::consts::TAU / 60.);
        p.line_segment(
            [
                c + d * radius,
                c + d * (radius + if k % 5 == 0 { 5. } else { 2. }),
            ],
            st(1., pal.sub),
        );
    }
    let a = if running { time * 4. } else { -0.74 };
    for k in 0..48 {
        p.line_segment(
            [c, c + Vec2::angled(a - k as f32 * 0.025) * radius],
            st(1.3, with_alpha(pal.accent, 100 - 2 * k)),
        );
    }
    p.line_segment([c, c + Vec2::angled(a) * radius], st(1.8, pal.accent));
    p.circle_filled(c, 3.5, pal.accent);
}

pub fn theme_preview(
    p: &Painter,
    r: Rect,
    pal: &Palette,
    mode: &str,
    label: &str,
    selected: bool,
    hover: bool,
) {
    let ink = if selected {
        pal.accent
    } else if hover {
        pal.text
    } else {
        pal.sub
    };
    p.rect_filled(
        r,
        10.,
        if selected {
            with_alpha(ink, 24)
        } else {
            pal.well
        },
    );
    p.rect_stroke(
        r,
        10.,
        st(1., if selected || hover { ink } else { pal.border }),
        StrokeKind::Inside,
    );
    let image = Rect::from_min_max(r.min + Vec2::splat(6.), r.max - Vec2::new(6., 27.));
    landscape(p, image, 0., mode == "light");
    if mode == "system" {
        let mut half = image;
        half.set_right(image.center().x);
        landscape(
            &p.with_clip_rect(half.intersect(p.clip_rect())),
            image,
            0.,
            true,
        );
    }
    p.text(
        r.center_bottom() - Vec2::new(0., 14.),
        Align2::CENTER_CENTER,
        label,
        font_semi(12.),
        ink,
    );
    if selected {
        let c = image.right_top() + Vec2::new(-12., 12.);
        p.circle_filled(c, 8., pal.accent);
        p.add(Shape::line(
            vec![
                c + Vec2::new(-4., 0.),
                c + Vec2::new(-1., 3.),
                c + Vec2::new(4., -3.),
            ],
            st(1.8, pal.on_accent),
        ));
    }
}

pub fn log_index(p: &Painter, pos: Pos2, index: usize, pal: &Palette) {
    p.text(
        pos,
        Align2::RIGHT_TOP,
        format!("{:03}", index),
        font_mono(10.5),
        pal.muted,
    );
}

/// Illustrate which paths split, without assuming that a tunnel is connected.
pub fn route(p: &Painter, r: Rect, mode: &str, ink: C) {
    let c = r.center();
    let split = mode != "global";
    let a = c - Vec2::new(49., 0.);
    let b = c + Vec2::new(49., if split { -12. } else { 0. });
    let path = |to: Pos2, col: C| {
        let mut points = Vec::new();
        for i in 0..=32 {
            let t = i as f32 / 32.;
            points.push(Pos2::new(
                a.x + 98. * t,
                a.y + (to.y - a.y) * t * t * (3. - 2. * t),
            ));
        }
        p.add(Shape::line(points, st(1.7, col)));
        p.circle_filled(to, 4., col);
    };
    path(b, ink);
    if split {
        path(c + Vec2::new(49., 12.), with_alpha(ink, 130));
    }
    p.circle_filled(a, 4., ink);
    let mid = if mode == "bypass" {
        c + Vec2::new(0., 6.)
    } else {
        c - Vec2::new(0., if split { 6. } else { 0. })
    };
    p.circle_filled(mid, 10., C::from_rgb(22, 34, 54));
    crate::style::draw_shield_icon(p, mid, 13., C::WHITE);
}

pub fn emblem(p: &Painter, r: Rect, pal: &Palette, update: bool) {
    let c = r.center();
    let accent = if update { pal.accent } else { pal.warn };
    for k in 0..3 {
        let radius = 29. + k as f32 * 11.;
        p.circle_stroke(c, radius, st(1., with_alpha(accent, 90 - 24 * k)));
        let d = Vec2::angled(k as f32 * 2.4 + 0.6) * radius;
        p.circle_filled(c + d, 3., accent);
    }
    if update {
        crate::style::draw_brand_mark(p, Rect::from_center_size(c, Vec2::splat(34.)), pal);
    } else {
        crate::style::draw_refresh_icon(p, c, 14., 0., accent);
    }
}

/// Device handoff and account security illustrations, without real device data.
pub fn account_art(p: &Painter, r: Rect, section: usize, pal: &Palette) {
    let c = r.center();
    for k in 1..=4 {
        p.circle_stroke(
            c,
            18. + k as f32 * 15.,
            st(1., with_alpha(pal.accent, 60 - 10 * k)),
        );
    }
    if section == 3 {
        crate::style::draw_shield_icon(p, c, 72., pal.accent);
        p.circle_filled(c - Vec2::new(0., 6.), 6., pal.accent);
        p.line_segment([c, c + Vec2::new(0., 9.)], st(4., pal.accent));
        return;
    }
    let left = c - Vec2::new(61., 0.);
    let right = c + Vec2::new(61., 0.);
    let screen = Rect::from_center_size(left, Vec2::new(74., 48.));
    p.rect_filled(screen, 6., pal.card_bg);
    p.rect_stroke(screen, 6., st(2., pal.sub), StrokeKind::Inside);
    p.line_segment(
        [left + Vec2::new(-43., 28.), left + Vec2::new(43., 28.)],
        st(3., pal.sub),
    );
    let phone = Rect::from_center_size(right, Vec2::new(38., 72.));
    p.rect_filled(phone, 8., pal.card_bg);
    p.rect_stroke(phone, 8., st(2., pal.accent), StrokeKind::Inside);
    p.line_segment(
        [right + Vec2::new(-5., 30.), right + Vec2::new(5., 30.)],
        st(2., pal.accent),
    );
    crate::style::draw_brand_mark(p, Rect::from_center_size(left, Vec2::splat(26.)), pal);
    crate::style::draw_shield_icon(p, right, 19., pal.accent);
    for i in 0..6 {
        p.circle_filled(
            c + Vec2::new(-15. + i as f32 * 9., 0.),
            2.,
            with_alpha(pal.accent, 70 + i * 32),
        );
    }
}
