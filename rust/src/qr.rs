use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use egui::{
    Align, Color32, CornerRadius, CursorIcon, Id, Key, Layout, Order, Pos2, Rect, RichText, Sense,
    Shadow, StrokeKind, Ui, Vec2,
};
use qrcode::{Color as QrColor, EcLevel, QrCode};
use serde_json::{json, Value};

use crate::i18n::Strings;
use crate::models::Profile;
use crate::spring::{blend_tint, lerp_color, with_alpha};
use crate::style::{
    font_mono, font_reg, font_semi, icon_x_btn, layout_single_line_ellipsis, paint_top_specular,
    st, Palette,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrModalAction {
    None,
    Copy,
    Close,
}

/// Returns `profile.raw_uri` if present; otherwise reconstructs a clean shareable URI
/// (`vless://`, `trojan://`, `vmess://`, `ss://`, `hy2://`, `tuic://`, `wg://`) from `profile.outbound`.
pub fn profile_to_share_uri(p: &Profile) -> String {
    let raw = p.raw_uri.trim();
    if !raw.is_empty() {
        return raw.to_string();
    }

    let ob = &p.outbound;
    let proto = ob
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let name = p.name.trim();

    match proto.as_str() {
        "vless" | "trojan" => build_vless_or_trojan(&proto, ob, name),
        "vmess" => build_vmess(ob, name),
        "shadowsocks" => build_shadowsocks(ob, name),
        "hysteria2" => build_hysteria2(ob, name),
        "tuic" => build_tuic(ob, name),
        "wireguard" => build_wireguard(ob, name),
        _ => String::new(),
    }
}

/// Draws a calm centered glass modal overlay containing a high-contrast scannable QR code
/// (white quiet-zone card with crisp dark modules so phone cameras scan instantly in both Dark & Light themes),
/// node title, truncated URI preview, Copy URI button, and Close button / backdrop-click-to-close.
pub fn draw_qr_modal(
    ctx: &egui::Context,
    screen: Rect,
    title: &str,
    payload: &str,
    copied: bool,
    pal: &Palette,
    t: &Strings,
) -> QrModalAction {
    let mut action = QrModalAction::None;

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        action = QrModalAction::Close;
    }

    let trimmed_payload = payload.trim();
    let qr_result = if trimmed_payload.is_empty() {
        Err("empty")
    } else {
        QrCode::with_error_correction_level(trimmed_payload.as_bytes(), EcLevel::M)
            .or_else(|_| {
                QrCode::with_error_correction_level(trimmed_payload.as_bytes(), EcLevel::L)
            })
            .map_err(|_| "too_long")
    };

    let card_w = (screen.width() - 36.0).min(324.0).max(236.0);
    let inner_w = (card_w - 36.0).max(160.0);
    let qr_card_side = inner_w.min(224.0).max(148.0);
    // Header (~42) + gap (12) + QR card + gap (10) + hint (~28) + gap (8) + URI pill (26) + gap (12) + buttons (32) + pad (34)
    let card_h = (qr_card_side + 206.0).min(screen.height() - 28.0).max(320.0);
    let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

    egui::Area::new(Id::new("qr_share_modal_area"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            // Full-screen scrim that absorbs clicks and closes modal when clicked outside card
            let (scrim_rect, scrim_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let scrim_alpha = if pal.light > 0.5 { 108 } else { 172 };
            ui.painter().rect_filled(
                scrim_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(6, 8, 12, scrim_alpha),
            );

            // Paint Solstice matte-velvet glass modal card
            {
                let p = ui.painter();
                let cr = CornerRadius::same(20);
                let ambient = Shadow {
                    offset: [0, 14],
                    blur: 36,
                    spread: 0,
                    color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 46 } else { 150 }),
                };
                let contact = Shadow {
                    offset: [0, 3],
                    blur: 8,
                    spread: 0,
                    color: with_alpha(pal.shadow_tint, if pal.light > 0.5 { 22 } else { 80 }),
                };
                p.add(ambient.as_shape(card_rect, cr));
                p.add(contact.as_shape(card_rect, cr));
                p.rect_filled(card_rect, cr, pal.drawer_bg);
                paint_top_specular(
                    p,
                    card_rect,
                    20.0,
                    with_alpha(pal.pillow_sheen, if pal.light > 0.5 { 185 } else { 30 }),
                );
                p.rect_stroke(card_rect, cr, st(1.0, pal.border_strong), StrokeKind::Inside);
            }

            // Card contents
            let content_rect = card_rect.shrink2(Vec2::new(18.0, 16.0));
            let mut card_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            card_ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

            // 1. Header: Eyebrow + Node Title + Close button
            let cw = content_rect.width();
            let (hdr_rect, _) = card_ui.allocate_exact_size(Vec2::new(cw, 36.0), Sense::hover());
            let mut close_clicked = false;
            {
                let x_rect = Rect::from_min_size(
                    Pos2::new(hdr_rect.right() - 26.0, hdr_rect.top() + 2.0),
                    Vec2::splat(26.0),
                );
                {
                    let mut x_ui = card_ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(x_rect)
                            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                    );
                    if icon_x_btn(&mut x_ui, Id::new("qr_modal_close_x"), pal, t.close_tip)
                        .clicked()
                    {
                        close_clicked = true;
                    }
                }

                let text_max_w = (cw - 34.0).max(80.0);
                let p = card_ui.painter();
                let eyebrow = layout_single_line_ellipsis(
                    p,
                    t.qr_title,
                    font_semi(10.0),
                    pal.muted,
                    text_max_w,
                );
                p.galley(Pos2::new(hdr_rect.left(), hdr_rect.top() + 1.0), eyebrow, pal.muted);

                let display_title = if title.trim().is_empty() { "—" } else { title.trim() };
                let title_gal = layout_single_line_ellipsis(
                    p,
                    display_title,
                    font_semi(13.5),
                    pal.text,
                    text_max_w,
                );
                p.galley(Pos2::new(hdr_rect.left(), hdr_rect.top() + 16.0), title_gal, pal.text);
            }
            if close_clicked {
                action = QrModalAction::Close;
            }

            card_ui.add_space(12.0);

            // 2. High-contrast white quiet-zone QR card (always dark modules on white for reliable scanning)
            let actual_qr_side = qr_card_side
                .min((content_rect.bottom() - card_ui.cursor().top() - 114.0).max(120.0));
            let (qr_row_rect, _) =
                card_ui.allocate_exact_size(Vec2::new(cw, actual_qr_side), Sense::hover());
            let qr_card_rect = Rect::from_center_size(
                qr_row_rect.center(),
                Vec2::splat(actual_qr_side),
            );
            paint_qr_card(&card_ui, qr_card_rect, &qr_result, pal);

            card_ui.add_space(10.0);

            // 3. Scan hint
            card_ui.allocate_ui(Vec2::new(cw, 0.0), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(t.qr_hint)
                            .font(font_reg(10.8))
                            .color(pal.muted),
                    );
                });
            });

            card_ui.add_space(8.0);

            // 4. Truncated URI preview strip
            let (uri_rect, _) = card_ui.allocate_exact_size(Vec2::new(cw, 26.0), Sense::hover());
            {
                let p = card_ui.painter();
                p.rect_filled(uri_rect, CornerRadius::same(9), pal.well);
                p.rect_stroke(uri_rect, CornerRadius::same(9), st(1.0, pal.border), StrokeKind::Inside);
                let preview = if trimmed_payload.is_empty() {
                    "—"
                } else {
                    trimmed_payload
                };
                let gal = layout_single_line_ellipsis(
                    p,
                    preview,
                    font_mono(10.0),
                    pal.sub,
                    (uri_rect.width() - 16.0).max(40.0),
                );
                p.galley(
                    Pos2::new(
                        uri_rect.left() + 8.0,
                        uri_rect.center().y - gal.size().y * 0.5,
                    ),
                    gal,
                    pal.sub,
                );
            }

            card_ui.add_space(12.0);

            // 5. Action row: Copy URI + Close
            let (btn_row_rect, _) = card_ui.allocate_exact_size(Vec2::new(cw, 32.0), Sense::hover());
            let gap = 8.0;
            let close_w = (cw * 0.34).clamp(74.0, 96.0);
            let copy_w = (cw - close_w - gap).max(90.0);

            let copy_rect = Rect::from_min_size(btn_row_rect.min, Vec2::new(copy_w, 32.0));
            let close_rect = Rect::from_min_size(
                Pos2::new(copy_rect.right() + gap, btn_row_rect.top()),
                Vec2::new(close_w, 32.0),
            );

            let can_copy = !trimmed_payload.is_empty();
            let copy_lbl = if copied { t.copied } else { t.copy_uri };
            let (copy_bg, copy_fg, copy_bd) = if !can_copy {
                (pal.well, pal.muted, Some(pal.border))
            } else if copied {
                (
                    blend_tint(pal.well_hover, pal.ok, if pal.light > 0.5 { 0.16 } else { 0.22 }),
                    pal.ok,
                    Some(with_alpha(pal.ok, if pal.light > 0.5 { 115 } else { 105 })),
                )
            } else {
                (pal.accent, pal.on_accent, None)
            };
            if modal_action_btn(
                &mut card_ui,
                copy_rect,
                Id::new("qr_modal_copy_btn"),
                copy_lbl,
                copy_bg,
                copy_fg,
                copy_bd,
                can_copy,
                pal,
            )
            .clicked()
                && can_copy
            {
                action = QrModalAction::Copy;
            }

            if modal_action_btn(
                &mut card_ui,
                close_rect,
                Id::new("qr_modal_close_btn"),
                t.close_tip,
                pal.well,
                pal.sub,
                Some(pal.border_strong),
                true,
                pal,
            )
            .clicked()
            {
                action = QrModalAction::Close;
            }

            // Backdrop click outside the centered modal closes it
            if action == QrModalAction::None && scrim_resp.clicked() {
                if let Some(pos) = scrim_resp.interact_pointer_pos() {
                    if !card_rect.contains(pos) {
                        action = QrModalAction::Close;
                    }
                }
            }
        });

    action
}

// ============================================================================
// QR RENDERING HELPERS
// ============================================================================

fn paint_qr_card(
    ui: &Ui,
    card_rect: Rect,
    qr_result: &Result<QrCode, &str>,
    pal: &Palette,
) {
    let p = ui.painter();
    let cr = CornerRadius::same(14);
    let border_col = Color32::from_rgba_unmultiplied(
        20,
        22,
        28,
        if pal.light > 0.5 { 34 } else { 22 },
    );

    // Always pure white quiet-zone card for instant phone camera scanning in Dark & Light modes
    p.rect_filled(card_rect, cr, Color32::WHITE);
    p.rect_stroke(card_rect, cr, st(1.0, border_col), StrokeKind::Inside);

    let quiet = 14.0_f32;
    let draw_area = card_rect.shrink(quiet);
    if draw_area.width() <= 8.0 || draw_area.height() <= 8.0 {
        return;
    }

    let dark_mod = Color32::from_rgb(16, 18, 24);

    match qr_result {
        Ok(code) => {
            let n = code.width();
            if n == 0 {
                return;
            }
            let colors = code.to_colors();
            let avail = draw_area.width().min(draw_area.height());
            let exact_cell = avail / n as f32;
            let (cell, overlap) = if exact_cell >= 2.0 {
                (exact_cell.floor(), 0.0_f32)
            } else {
                (exact_cell, 0.12_f32)
            };
            let grid_side = cell * n as f32;
            let ox = (draw_area.center().x - grid_side * 0.5).round();
            let oy = (draw_area.center().y - grid_side * 0.5).round();

            // Merge consecutive horizontal dark modules into single crisp rectangles
            for y in 0..n {
                let row_off = y * n;
                let mut x = 0usize;
                while x < n {
                    if colors[row_off + x] == QrColor::Dark {
                        let start = x;
                        while x < n && colors[row_off + x] == QrColor::Dark {
                            x += 1;
                        }
                        let r = Rect::from_min_max(
                            Pos2::new(ox + start as f32 * cell, oy + y as f32 * cell),
                            Pos2::new(
                                ox + x as f32 * cell + overlap,
                                oy + (y + 1) as f32 * cell + overlap,
                            ),
                        );
                        p.rect_filled(r, CornerRadius::ZERO, dark_mod);
                    } else {
                        x += 1;
                    }
                }
            }
        }
        Err(_) => {
            let msg = "QR unavailable";
            let gal = p.layout_no_wrap(msg.to_string(), font_semi(11.5), Color32::from_rgb(90, 94, 108));
            p.galley(
                Pos2::new(
                    draw_area.center().x - gal.size().x * 0.5,
                    draw_area.center().y - gal.size().y * 0.5,
                ),
                gal,
                Color32::from_rgb(90, 94, 108),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn modal_action_btn(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    label: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
    enabled: bool,
    pal: &Palette,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, id, sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let fill = if hovered {
        if border.is_none() {
            lerp_color(bg, Color32::WHITE, if pal.light > 0.5 { 0.08 } else { 0.12 })
        } else {
            lerp_color(bg, pal.well_hover, 0.7)
        }
    } else {
        bg
    };

    let text_col = if hovered && border.is_some() {
        pal.text
    } else {
        fg
    };

    let p = ui.painter();
    let cr = CornerRadius::same(12);
    p.rect_filled(rect, cr, fill);
    if let Some(bd) = border {
        p.rect_stroke(
            rect,
            cr,
            st(1.0, if hovered { pal.border_strong } else { bd }),
            StrokeKind::Inside,
        );
    }
    let gal = layout_single_line_ellipsis(
        p,
        label,
        font_semi(11.5),
        text_col,
        (rect.width() - 14.0).max(20.0),
    );
    p.galley(
        Pos2::new(
            rect.center().x - gal.size().x * 0.5,
            rect.center().y - gal.size().y * 0.5,
        ),
        gal,
        text_col,
    );
    resp
}

// ============================================================================
// URI RECONSTRUCTION HELPERS
// ============================================================================

fn ob_str<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn ptr_str<'a>(v: &'a Value, ptr: &str) -> &'a str {
    v.pointer(ptr).and_then(|x| x.as_str()).unwrap_or("")
}

fn ob_port(v: &Value, default: u16) -> u16 {
    v.get("server_port")
        .and_then(|x| x.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p > 0)
        .unwrap_or(default)
}

fn ptr_str_list(v: &Value, ptr: &str) -> Vec<String> {
    v.pointer(ptr)
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn format_host(server: &str) -> String {
    let s = server.trim();
    if s.contains(':') && !s.starts_with('[') {
        format!("[{s}]")
    } else {
        s.to_string()
    }
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn build_query(params: &[(&str, String)]) -> String {
    params
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{k}={}", pct_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn append_fragment(mut base: String, name: &str) -> String {
    if !name.is_empty() {
        base.push('#');
        base.push_str(&pct_encode(name));
    }
    base
}

fn build_vless_or_trojan(proto: &str, ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let cred = if proto == "vless" {
        ob_str(ob, "uuid").trim()
    } else {
        ob_str(ob, "password").trim()
    };
    if server.is_empty() || cred.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 443);

    let mut params: Vec<(&str, String)> = Vec::new();
    if proto == "vless" {
        let enc = ob_str(ob, "encryption").trim();
        params.push((
            "encryption",
            if enc.is_empty() { "none".into() } else { enc.to_string() },
        ));
        let flow = ob_str(ob, "flow").trim();
        if !flow.is_empty() {
            params.push(("flow", flow.to_string()));
        }
    }

    // Security / TLS / Reality
    let reality_on = ob
        .pointer("/tls/reality/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let tls_on = ob
        .pointer("/tls/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if reality_on {
        params.push(("security", "reality".into()));
        let sni = ptr_str(ob, "/tls/server_name").trim();
        if !sni.is_empty() {
            params.push(("sni", sni.to_string()));
        }
        let fp = ptr_str(ob, "/tls/utls/fingerprint").trim();
        if !fp.is_empty() {
            params.push(("fp", fp.to_string()));
        }
        let pbk = ptr_str(ob, "/tls/reality/public_key").trim();
        if !pbk.is_empty() {
            params.push(("pbk", pbk.to_string()));
        }
        let sid = ptr_str(ob, "/tls/reality/short_id").trim();
        if !sid.is_empty() {
            params.push(("sid", sid.to_string()));
        }
        let spx = ptr_str(ob, "/tls/reality/spider_x").trim();
        if !spx.is_empty() {
            params.push(("spx", spx.to_string()));
        }
    } else if tls_on {
        params.push(("security", "tls".into()));
        let sni = ptr_str(ob, "/tls/server_name").trim();
        if !sni.is_empty() {
            params.push(("sni", sni.to_string()));
        }
        let fp = ptr_str(ob, "/tls/utls/fingerprint").trim();
        if !fp.is_empty() {
            params.push(("fp", fp.to_string()));
        }
        let alpn = ptr_str_list(ob, "/tls/alpn");
        if !alpn.is_empty() {
            params.push(("alpn", alpn.join(",")));
        }
        if ob.pointer("/tls/insecure").and_then(|v| v.as_bool()).unwrap_or(false) {
            params.push(("allowInsecure", "1".into()));
        }
        let pins = ptr_str_list(ob, "/tls/pins");
        if !pins.is_empty() {
            params.push(("pcs", pins.join(",")));
        }
    } else {
        params.push(("security", "none".into()));
    }

    // Transport
    let tr_type = ptr_str(ob, "/transport/type").trim().to_ascii_lowercase();
    match tr_type.as_str() {
        "xhttp" => {
            params.push(("type", "xhttp".into()));
            let host = ptr_str(ob, "/transport/host").trim();
            if !host.is_empty() {
                params.push(("host", host.to_string()));
            }
            let path = ptr_str(ob, "/transport/path").trim();
            if !path.is_empty() {
                params.push(("path", path.to_string()));
            }
            let mode = ptr_str(ob, "/transport/mode").trim();
            if !mode.is_empty() {
                params.push(("mode", mode.to_string()));
            }
            if let Some(extra) = ob.pointer("/transport/extra").filter(|v| v.is_object()) {
                if let Ok(s) = serde_json::to_string(extra) {
                    params.push(("extra", s));
                }
            }
        }
        "ws" => {
            params.push(("type", "ws".into()));
            let host = ptr_str(ob, "/transport/headers/Host").trim();
            if !host.is_empty() {
                params.push(("host", host.to_string()));
            }
            let raw_path = ptr_str(ob, "/transport/path").trim();
            let mut path = if raw_path.is_empty() {
                "/".to_string()
            } else {
                raw_path.to_string()
            };
            if let Some(ed) = ob
                .pointer("/transport/max_early_data")
                .and_then(|v| v.as_u64())
                .filter(|&n| n > 0)
            {
                if !path.contains("ed=") {
                    if path.contains('?') {
                        path.push_str(&format!("&ed={ed}"));
                    } else {
                        path.push_str(&format!("?ed={ed}"));
                    }
                }
            }
            params.push(("path", path));
        }
        "httpupgrade" => {
            params.push(("type", "httpupgrade".into()));
            let host = ptr_str(ob, "/transport/host").trim();
            if !host.is_empty() {
                params.push(("host", host.to_string()));
            }
            let path = ptr_str(ob, "/transport/path").trim();
            if !path.is_empty() {
                params.push(("path", path.to_string()));
            }
        }
        "grpc" => {
            params.push(("type", "grpc".into()));
            let svc = ptr_str(ob, "/transport/service_name").trim();
            if !svc.is_empty() {
                params.push(("serviceName", svc.to_string()));
            }
        }
        _ => {
            params.push(("type", "tcp".into()));
        }
    }

    let query = build_query(&params);
    let mut uri = format!("{proto}://{}@{}:{port}", pct_encode(cred), format_host(server));
    if !query.is_empty() {
        uri.push('?');
        uri.push_str(&query);
    }
    append_fragment(uri, name)
}

fn build_vmess(ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let uuid = ob_str(ob, "uuid").trim();
    if server.is_empty() || uuid.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 443);
    let aid = ob.get("alter_id").and_then(|v| v.as_u64()).unwrap_or(0);
    let scy = ob_str(ob, "security").trim();
    let net = ptr_str(ob, "/transport/type").trim();
    let net = if net.is_empty() { "tcp" } else { net };

    let host = match net {
        "ws" => ptr_str(ob, "/transport/headers/Host").trim(),
        "httpupgrade" | "xhttp" => ptr_str(ob, "/transport/host").trim(),
        _ => "",
    };
    let path = match net {
        "grpc" => ptr_str(ob, "/transport/service_name").trim().to_string(),
        "ws" => {
            let raw = ptr_str(ob, "/transport/path").trim();
            let mut p = if raw.is_empty() { "/".to_string() } else { raw.to_string() };
            if let Some(ed) = ob
                .pointer("/transport/max_early_data")
                .and_then(|v| v.as_u64())
                .filter(|&n| n > 0)
            {
                if !p.contains("ed=") {
                    if p.contains('?') {
                        p.push_str(&format!("&ed={ed}"));
                    } else {
                        p.push_str(&format!("?ed={ed}"));
                    }
                }
            }
            p
        }
        "httpupgrade" | "xhttp" => ptr_str(ob, "/transport/path").trim().to_string(),
        _ => String::new(),
    };

    let tls_on = ob
        .pointer("/tls/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let sni = if tls_on {
        ptr_str(ob, "/tls/server_name").trim()
    } else {
        ""
    };
    let fp = if tls_on {
        ptr_str(ob, "/tls/utls/fingerprint").trim()
    } else {
        ""
    };
    let alpn = if tls_on {
        ptr_str_list(ob, "/tls/alpn").join(",")
    } else {
        String::new()
    };

    let payload = json!({
        "v": "2",
        "ps": if name.is_empty() { server } else { name },
        "add": server,
        "port": port.to_string(),
        "id": uuid,
        "aid": aid.to_string(),
        "scy": if scy.is_empty() { "auto" } else { scy },
        "net": net,
        "type": "none",
        "host": host,
        "path": path,
        "tls": if tls_on { "tls" } else { "" },
        "sni": sni,
        "alpn": alpn,
        "fp": fp
    });

    match serde_json::to_string(&payload) {
        Ok(json_str) => format!("vmess://{}", STANDARD.encode(json_str.as_bytes())),
        Err(_) => String::new(),
    }
}

fn build_shadowsocks(ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let method = ob_str(ob, "method").trim();
    let password = ob_str(ob, "password");
    if server.is_empty() || method.is_empty() || password.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 8388);
    let userinfo = URL_SAFE_NO_PAD.encode(format!("{method}:{password}").as_bytes());
    let uri = format!("ss://{userinfo}@{}:{port}", format_host(server));
    append_fragment(uri, name)
}

fn build_hysteria2(ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let password = ob_str(ob, "password");
    if server.is_empty() || password.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 443);

    let mut params: Vec<(&str, String)> = Vec::new();
    let sni = ptr_str(ob, "/tls/server_name").trim();
    if !sni.is_empty() {
        params.push(("sni", sni.to_string()));
    }
    if ob.pointer("/tls/insecure").and_then(|v| v.as_bool()).unwrap_or(false) {
        params.push(("insecure", "1".into()));
    }
    let alpn = ptr_str_list(ob, "/tls/alpn");
    if !alpn.is_empty() {
        params.push(("alpn", alpn.join(",")));
    }
    let obfs_type = ptr_str(ob, "/obfs/type").trim();
    if !obfs_type.is_empty() && obfs_type != "none" {
        params.push(("obfs", obfs_type.to_string()));
        let obfs_pw = ptr_str(ob, "/obfs/password");
        if !obfs_pw.is_empty() {
            params.push(("obfs-password", obfs_pw.to_string()));
        }
    }
    if let Some(up) = ob.get("up_mbps").and_then(|v| v.as_u64()).filter(|&n| n > 0) {
        params.push(("upmbps", up.to_string()));
    }
    if let Some(down) = ob.get("down_mbps").and_then(|v| v.as_u64()).filter(|&n| n > 0) {
        params.push(("downmbps", down.to_string()));
    }

    let query = build_query(&params);
    let mut uri = format!("hy2://{}@{}:{port}", pct_encode(password), format_host(server));
    if !query.is_empty() {
        uri.push('?');
        uri.push_str(&query);
    }
    append_fragment(uri, name)
}

fn build_tuic(ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let uuid = ob_str(ob, "uuid").trim();
    let password = ob_str(ob, "password");
    if server.is_empty() || uuid.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 443);

    let mut params: Vec<(&str, String)> = Vec::new();
    let cc = ob_str(ob, "congestion_control").trim();
    if !cc.is_empty() {
        params.push(("congestion_control", cc.to_string()));
    }
    let udp = ob_str(ob, "udp_relay_mode").trim();
    if !udp.is_empty() {
        params.push(("udp_relay_mode", udp.to_string()));
    }
    let sni = ptr_str(ob, "/tls/server_name").trim();
    if !sni.is_empty() {
        params.push(("sni", sni.to_string()));
    }
    let alpn = ptr_str_list(ob, "/tls/alpn");
    if !alpn.is_empty() {
        params.push(("alpn", alpn.join(",")));
    }
    if ob.pointer("/tls/insecure").and_then(|v| v.as_bool()).unwrap_or(false) {
        params.push(("allow_insecure", "1".into()));
    }

    let auth = if password.is_empty() {
        pct_encode(uuid)
    } else {
        format!("{}:{}", pct_encode(uuid), pct_encode(password))
    };
    let query = build_query(&params);
    let mut uri = format!("tuic://{auth}@{}:{port}", format_host(server));
    if !query.is_empty() {
        uri.push('?');
        uri.push_str(&query);
    }
    append_fragment(uri, name)
}

fn build_wireguard(ob: &Value, name: &str) -> String {
    let server = ob_str(ob, "server").trim();
    let priv_key = ob_str(ob, "private_key").trim();
    let pub_key = ob_str(ob, "peer_public_key").trim();
    if server.is_empty() || priv_key.is_empty() || pub_key.is_empty() {
        return String::new();
    }
    let port = ob_port(ob, 51820);

    let mut params: Vec<(&str, String)> = Vec::new();
    params.push(("publickey", pub_key.to_string()));

    let addrs = ptr_str_list(ob, "/local_address");
    if !addrs.is_empty() {
        params.push(("address", addrs.join(",")));
    }
    if let Some(mtu) = ob.get("mtu").and_then(|v| v.as_u64()).filter(|&m| m > 0) {
        params.push(("mtu", mtu.to_string()));
    }
    let psk = ob_str(ob, "pre_shared_key").trim();
    if !psk.is_empty() {
        params.push(("presharedkey", psk.to_string()));
    }
    if let Some(res) = ob.get("reserved").and_then(|v| v.as_array()) {
        let nums: Vec<String> = res
            .iter()
            .filter_map(|x| x.as_u64())
            .map(|n| n.to_string())
            .collect();
        if nums.len() == 3 {
            params.push(("reserved", nums.join(",")));
        }
    }

    let query = build_query(&params);
    let mut uri = format!("wg://{}@{}:{port}", pct_encode(priv_key), format_host(server));
    if !query.is_empty() {
        uri.push('?');
        uri.push_str(&query);
    }
    append_fragment(uri, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::parse_link;
    use crate::models::ProfileMeta;

    fn dummy_profile(name: &str, outbound: Value, raw_uri: &str) -> Profile {
        Profile {
            id: "test-id".into(),
            name: name.into(),
            domain: "example.com".into(),
            outbound,
            meta: ProfileMeta {
                proto: "vless".into(),
                net: "tcp".into(),
                server: "example.com".into(),
                cred: "cred".into(),
                encrypted: true,
            },
            source: "sub".into(),
            raw_uri: raw_uri.into(),
            sub_name: String::new(),
        }
    }

    #[test]
    fn raw_uri_takes_precedence() {
        let raw = "vless://11111111-2222-3333-4444-555555555555@vpn.example.com:443?security=tls#MyNode";
        let p = dummy_profile("Ignored", json!({"type": "vless"}), raw);
        assert_eq!(profile_to_share_uri(&p), raw);
    }

    #[test]
    fn reconstructs_vless_xhttp_and_reality_uris() {
        let xhttp_ob = json!({
            "type": "vless",
            "tag": "proxy",
            "server": "cdn.example.com",
            "server_port": 443,
            "uuid": "11111111-2222-3333-4444-555555555555",
            "encryption": "mlkem768x25519plus.native.0rtt.abc",
            "tls": {
                "enabled": true,
                "server_name": "cdn.example.com",
                "insecure": false,
                "alpn": ["h2", "http/1.1"],
                "utls": { "enabled": true, "fingerprint": "chrome" }
            },
            "transport": {
                "type": "xhttp",
                "host": "cdn.example.com",
                "path": "/xh",
                "mode": "packet-up"
            }
        });
        let p = dummy_profile("DE XHTTP", xhttp_ob, "");
        let uri = profile_to_share_uri(&p);
        assert!(uri.starts_with("vless://11111111-2222-3333-4444-555555555555@cdn.example.com:443?"));
        assert!(uri.contains("type=xhttp"));
        assert!(uri.contains("security=tls"));
        assert!(uri.ends_with("#DE%20XHTTP"));
        let (parsed_name, parsed_ob) = parse_link(&uri).expect("reconstructed vless xhttp should parse");
        assert_eq!(parsed_name, "DE XHTTP");
        assert_eq!(parsed_ob.pointer("/transport/type").and_then(|v| v.as_str()), Some("xhttp"));

        let reality_ob = json!({
            "type": "vless",
            "tag": "proxy",
            "server": "1.2.3.4",
            "server_port": 443,
            "uuid": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "flow": "xtls-rprx-vision",
            "tls": {
                "enabled": true,
                "server_name": "www.microsoft.com",
                "utls": { "enabled": true, "fingerprint": "chrome" },
                "reality": {
                    "enabled": true,
                    "public_key": "PUBKEY123",
                    "short_id": "abcd"
                }
            }
        });
        let p_rel = dummy_profile("Direct Reality", reality_ob, "");
        let uri_rel = profile_to_share_uri(&p_rel);
        assert!(uri_rel.contains("security=reality"));
        assert!(uri_rel.contains("pbk=PUBKEY123"));
        assert!(uri_rel.contains("sid=abcd"));
        let (_, parsed_rel) = parse_link(&uri_rel).expect("reconstructed reality should parse");
        assert_eq!(
            parsed_rel.pointer("/tls/reality/public_key").and_then(|v| v.as_str()),
            Some("PUBKEY123")
        );
    }

    #[test]
    fn reconstructs_all_other_protocols_and_encodes_qr() {
        let cases = [
            (
                "Trojan WS",
                json!({
                    "type": "trojan",
                    "server": "tr.example.com",
                    "server_port": 443,
                    "password": "secret-password",
                    "tls": { "enabled": true, "server_name": "tr.example.com" },
                    "transport": { "type": "ws", "path": "/ws", "headers": { "Host": "tr.example.com" } }
                }),
                "trojan://",
            ),
            (
                "VMess Node",
                json!({
                    "type": "vmess",
                    "server": "vm.example.com",
                    "server_port": 443,
                    "uuid": "11111111-2222-3333-4444-555555555555",
                    "security": "chacha20-poly1305",
                    "alter_id": 0,
                    "tls": { "enabled": true, "server_name": "vm.example.com" },
                    "transport": { "type": "ws", "path": "/vm", "headers": { "Host": "vm.example.com" } }
                }),
                "vmess://",
            ),
            (
                "SS Node",
                json!({
                    "type": "shadowsocks",
                    "server": "ss.example.com",
                    "server_port": 8388,
                    "method": "2022-blake3-aes-128-gcm",
                    "password": "base64password=="
                }),
                "ss://",
            ),
            (
                "HY2 Node",
                json!({
                    "type": "hysteria2",
                    "server": "hy.example.com",
                    "server_port": 443,
                    "password": "hy2-pass",
                    "tls": { "enabled": true, "server_name": "hy.example.com", "insecure": false, "alpn": ["h3"] }
                }),
                "hy2://",
            ),
            (
                "TUIC Node",
                json!({
                    "type": "tuic",
                    "server": "tuic.example.com",
                    "server_port": 443,
                    "uuid": "11111111-2222-3333-4444-555555555555",
                    "password": "tuic-pass",
                    "congestion_control": "bbr",
                    "udp_relay_mode": "native",
                    "tls": { "enabled": true, "server_name": "tuic.example.com", "alpn": ["h3"] }
                }),
                "tuic://",
            ),
            (
                "WG Node",
                json!({
                    "type": "wireguard",
                    "server": "wg.example.com",
                    "server_port": 51820,
                    "local_address": ["10.0.0.2/32"],
                    "private_key": "PRIVKEYBASE64=",
                    "peer_public_key": "PUBKEYBASE64=",
                    "mtu": 1408
                }),
                "wg://",
            ),
        ];

        for (label, ob, prefix) in cases {
            let p = dummy_profile(label, ob, "");
            let uri = profile_to_share_uri(&p);
            assert!(uri.starts_with(prefix), "expected {prefix}, got {uri}");
            let (parsed_name, _) = parse_link(&uri).expect("reconstructed URI should parse");
            assert_eq!(parsed_name, label);
            let qr = QrCode::with_error_correction_level(uri.as_bytes(), EcLevel::M);
            assert!(qr.is_ok(), "QR encoding should succeed for {uri}");
        }
    }
}
