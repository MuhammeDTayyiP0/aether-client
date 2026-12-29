//! Parametric light ribbons shared by the connection dial and sign-in sheet.
use crate::spring::{blend_tint, lerp_color, with_alpha};
use crate::style::{st, Palette};
use egui::{Color32, Painter, Rect, Shape, Vec2};
use std::f32::consts::TAU;

pub fn ribbons(p: &Painter, rect: Rect, pal: &Palette, time: f32, energy: f32) {
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    let center = rect.center();
    let span = rect.width() * 0.5;
    let amp = rect.height() * (0.21 + energy * 0.04);
    let blue = if pal.light > 0.5 {
        Color32::from_rgb(70, 58, 193)
    } else {
        Color32::from_rgb(127, 112, 255)
    };
    for i in 0..28 {
        let f = i as f32 / 27.0;
        let phase = time * 0.65;
        let mut line = Vec::with_capacity(129);
        for j in 0..=128 {
            let u = j as f32 / 64.0 - 1.0;
            let wave =
                (u * 5.0 - phase + f * 2.3).sin() * 0.76 + (u * 8.0 + phase + f * 3.2).cos() * 0.38;
            let height = (wave + (f - 0.5) * 0.8) * (1.0 - u * u).sqrt();
            line.push(center + Vec2::new(u * span, amp * height));
        }
        let color = lerp_color(blue, pal.accent, f);
        let alpha = 38.0 + 110.0 * (f * 4.0 + phase).sin().powi(8);
        p.add(Shape::line(line, st(1.0, with_alpha(color, alpha as u8))));
    }
}

pub struct Dial {
    pub time: f32,
    pub connected: f32,
    pub busy: f32,
    pub hover: f32,
    pub scale: f32,
}

impl Dial {
    pub fn paint(&self, p: &Painter, rect: Rect, pal: &Palette) -> Color32 {
        let c = rect.center();
        let time = self.time;
        let accent = lerp_color(pal.accent, pal.warn, self.busy);
        let iris = if pal.light > 0.5 {
            Color32::from_rgb(88, 57, 202)
        } else {
            Color32::from_rgb(149, 127, 255)
        };
        let energy = self.connected.max(self.busy);
        // Soft radial light under the dial, fading all the way to transparent.
        let mut glow = egui::Mesh::default();
        glow.colored_vertex(c, with_alpha(accent, if pal.light > 0.5 { 25 } else { 52 }));
        for i in 0..=64 {
            let a = TAU * i as f32 / 64.0;
            let point = c + Vec2::new(a.cos() * rect.width() * 0.50, a.sin() * 136.0);
            glow.colored_vertex(point, Color32::TRANSPARENT);
            if i > 0 {
                glow.add_triangle(0, i, i + 1);
            }
        }
        p.add(Shape::mesh(glow));
        // Deliberately sparse points leave a clear area around the text and action.
        for i in 1..78 {
            let x = (i * 61 % 79) as f32 / 79.0 - 0.5;
            let y = (i * i * 7 % 83) as f32 / 83.0 - 0.5;
            let offset = Vec2::new(x * rect.width(), y * rect.height());
            if offset.length() > 121.0 {
                let pulse = (time + i as f32).sin() * 0.5 + 0.5;
                p.circle_filled(
                    c + offset,
                    if i % 5 == 0 { 1.3 } else { 0.85 },
                    with_alpha(pal.sub, (32.0 + 98.0 * pulse) as u8),
                );
            }
        }
        ribbons(p, rect, pal, time, energy);
        let r = 65.0 * self.scale;
        // A dark (or porcelain) core keeps moving threads clear of the text.
        let base = crate::spring::rgb_to_color32(pal.bg_rgb, 255);
        p.circle_filled(c, r + 8.0, base);
        for i in (1..=12).rev() {
            p.circle_stroke(
                c,
                r + i as f32 * 3.0,
                st(
                    3.3,
                    with_alpha(
                        accent,
                        ((13 - i) as f32 * (1.6 + energy + self.hover)) as u8,
                    ),
                ),
            );
        }
        for layer in 0..24 {
            let f = layer as f32 / 23.0;
            let phase = f * 3.8 + time * 0.73;
            let mut path = Vec::with_capacity(121);
            for j in 0..=120 {
                let a = TAU * j as f32 / 120.0;
                let radius = r
                    + 20.0
                    + 11.0 * f
                    + (3.0 * a + phase).sin() * (7.0 + energy * 3.0)
                    + (2.0 * a - phase * 1.6).cos() * 5.0;
                path.push(c + Vec2::angled(a) * radius);
            }
            let col = lerp_color(iris, accent, f);
            p.add(Shape::line(
                path,
                st(1.1, with_alpha(col, if layer % 6 == 0 { 190 } else { 83 })),
            ));
        }
        for k in 0..3 {
            let a = time * 0.52 + TAU * k as f32 / 3.0;
            let point = c + Vec2::angled(a) * 110.0;
            p.circle_filled(point, 4.5, with_alpha(accent, 32));
            p.circle_filled(point, 1.9, accent);
        }
        let fill = blend_tint(
            base,
            accent,
            0.055 + self.hover * 0.09 + self.connected * 0.08,
        );
        p.circle_filled(c, r, fill);
        p.circle_stroke(c, r, st(1.4, with_alpha(accent, 180)));
        accent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{build_palette, mood_def, MOOD_IDS};

    #[test]
    fn dial_geometry_stays_inside_the_hero() {
        let ctx = egui::Context::default();
        for id in MOOD_IDS {
            let m = mood_def(id);
            for light in [false, true] {
                let (accent, fg) = if light {
                    (m.accent_light, m.on_accent_light)
                } else {
                    (m.accent_dark, m.on_accent_dark)
                };
                let pal =
                    build_palette(if light { 1.0 } else { 0.0 }, m.c1, m.c2, m.c3, accent, fg);
                for (time, busy, connected) in [(0.0, 0.0, 0.0), (1.8, 1.0, 0.0), (4.2, 0.0, 1.0)] {
                    let bounds =
                        Rect::from_center_size(egui::pos2(300.0, 180.0), Vec2::new(498.0, 232.0));
                    let out = ctx.run(Default::default(), |ctx| {
                        let dial = Dial {
                            time,
                            connected,
                            busy,
                            hover: 1.0,
                            scale: 1.015,
                        };
                        dial.paint(&ctx.debug_painter(), bounds, &pal);
                    });
                    let mesh = ctx.tessellate(out.shapes, 1.0);
                    assert!(!mesh.is_empty());
                    let allowed = bounds.expand2(Vec2::new(3.0, 22.0));
                    for item in mesh {
                        if let egui::epaint::Primitive::Mesh(m) = item.primitive {
                            assert!(m.vertices.iter().all(|v| allowed.contains(v.pos)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn old_preferences_and_reduced_motion_round_trip() {
        let mut settings: crate::models::VpnSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.reduce_motion);
        settings.reduce_motion = true;
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(settings, serde_json::from_str(&json).unwrap());
    }
}
