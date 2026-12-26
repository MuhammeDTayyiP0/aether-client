use egui::{
    Align, Color32, CornerRadius, CursorIcon, Id, Key, Layout, Mesh, Pos2, Rect, RichText, Sense,
    Shape, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::i18n::Strings;
use crate::models::{DiagnosticReport, SubInfo, Subscription, VpnSettings};
use crate::spring::{blend_tint, lerp_color, with_alpha};
use crate::store::mask_subscription;
use crate::style::{
    font_mono, font_reg, font_semi, ghost_btn, layout_single_line_ellipsis, paint_top_specular,
    pill_btn, seg_btn, st, toggle_switch, Palette,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerTab {
    Nodes,
    Settings,
    Logs,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum DrawerAction {
    SelectNode(String),
    DeleteNode(String),
    PingAll,
    PingOne(String),
    ConnectFastest,
    ToggleSortByPing,
    SaveSettings(VpnSettings),
    RepairNetwork,
    RunDiagnostics,
    CopyLogs,
    ClearLogs,
    ToggleFavorite(String),
    ShowQr(String),
    RemoveExtraSub(usize),
}

/// Clean 3-column matte-velvet segmented tab bar (`Nodes (N)` | `Settings` | `Logs`).
pub fn draw_drawer_tabs(
    ui: &mut Ui,
    width: f32,
    active: &mut DrawerTab,
    node_count: usize,
    pal: &Palette,
    t: &Strings,
) {
    let bar_h = 34.0;
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(width.max(120.0), bar_h), Sense::hover());

    {
        let p = ui.painter();
        p.rect_filled(track_rect, CornerRadius::same(13), pal.well);
        p.rect_stroke(
            track_rect,
            CornerRadius::same(13),
            st(1.0, pal.border),
            StrokeKind::Inside,
        );
    }

    let inner = track_rect.shrink2(Vec2::new(3.0, 3.0));
    let gap = 3.0;
    let avail_w = (inner.width() - gap * 2.0).max(60.0);

    // Slightly wider first tab so `"Düğümler (99)"` never crowds on narrow drawers.
    let w0 = (avail_w * 0.39).floor();
    let w1 = (avail_w * 0.31).floor();
    let w2 = (avail_w - w0 - w1).max(20.0);

    let nodes_lbl = if node_count > 0 {
        format!("{} ({})", t.tab_nodes, node_count)
    } else {
        t.tab_nodes.to_string()
    };

    let tabs: [(DrawerTab, &str, f32, f32); 3] = [
        (DrawerTab::Nodes, nodes_lbl.as_str(), inner.left(), w0),
        (DrawerTab::Settings, t.tab_settings, inner.left() + w0 + gap, w1),
        (DrawerTab::Logs, t.tab_logs, inner.left() + w0 + w1 + gap * 2.0, w2),
    ];

    for (tab, label, x, w) in tabs {
        let r = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(w, inner.height()));
        let id = Id::new(("drawer_tab", tab as u8));
        let resp = ui.interact(r, id, Sense::click());
        let is_active = *active == tab;

        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let p = ui.painter();
        if is_active {
            let fill = blend_tint(
                pal.well_hover,
                pal.accent,
                if pal.light > 0.5 { 0.14 } else { 0.18 },
            );
            p.rect_filled(r, CornerRadius::same(10), fill);
            paint_top_specular(
                p,
                r,
                10.0,
                with_alpha(Color32::WHITE, if pal.light > 0.5 { 170 } else { 32 }),
            );
            p.rect_stroke(
                r,
                CornerRadius::same(10),
                st(
                    1.0,
                    with_alpha(pal.accent, if pal.light > 0.5 { 115 } else { 105 }),
                ),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(10), pal.well_hover);
        }

        let fg = if is_active || resp.hovered() {
            pal.text
        } else {
            pal.sub
        };
        let gal = layout_single_line_ellipsis(
            p,
            label,
            if is_active { font_semi(11.5) } else { font_reg(11.5) },
            fg,
            (r.width() - 10.0).max(16.0),
        );
        p.galley(
            Pos2::new(
                r.center().x - gal.size().x * 0.5,
                r.center().y - gal.size().y * 0.5,
            ),
            gal,
            fg,
        );

        if resp.clicked() {
            *active = tab;
        }
    }
}

/// Compact node-list action toolbar: `Ping All`, `⚡ Fastest`, and `↕ ms` sort toggle chip.
#[allow(clippy::too_many_arguments)]
pub fn draw_nodes_toolbar(
    ui: &mut Ui,
    width: f32,
    pinging: bool,
    sort_by_ping: bool,
    has_profiles: bool,
    has_any_ping: bool,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<DrawerAction>,
) {
    let row_w = width.max(120.0);
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::hover());
    let mut row_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    row_ui.spacing_mut().item_spacing.x = 6.0;

    // 1. Ping All button
    let ping_lbl = if pinging { t.pinging } else { t.ping_all };
    let (ping_bg, ping_fg, ping_bd) = if !has_profiles {
        (pal.well, pal.muted, Some(pal.border))
    } else if pinging {
        (
            blend_tint(pal.well, pal.accent, if pal.light > 0.5 { 0.10 } else { 0.14 }),
            pal.accent,
            Some(with_alpha(pal.accent, if pal.light > 0.5 { 110 } else { 95 })),
        )
    } else {
        (pal.well, pal.text, Some(pal.border_strong))
    };
    let ping_resp = toolbar_chip(&mut row_ui, ping_lbl, ping_bg, ping_fg, ping_bd, has_profiles && !pinging, pal);
    if ping_resp.clicked() && has_profiles && !pinging {
        actions.push(DrawerAction::PingAll);
    }

    // 2. Fastest button
    let (fast_bg, fast_fg, fast_bd) = if !has_profiles {
        (pal.well, pal.muted, Some(pal.border))
    } else if has_any_ping {
        (
            blend_tint(pal.well, pal.accent, if pal.light > 0.5 { 0.14 } else { 0.18 }),
            pal.accent,
            Some(with_alpha(pal.accent, if pal.light > 0.5 { 125 } else { 110 })),
        )
    } else {
        (pal.well, pal.sub, Some(pal.border_strong))
    };
    let fast_resp = toolbar_chip(
        &mut row_ui,
        t.fastest_btn,
        fast_bg,
        fast_fg,
        fast_bd,
        has_profiles,
        pal,
    );
    if fast_resp.clicked() && has_profiles {
        actions.push(DrawerAction::ConnectFastest);
    }

    // 3. Right-aligned Sort-by-ping toggle chip
    row_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (sort_bg, sort_fg, sort_bd) = if sort_by_ping {
            (
                blend_tint(pal.well, pal.accent, if pal.light > 0.5 { 0.14 } else { 0.18 }),
                pal.accent,
                Some(with_alpha(pal.accent, if pal.light > 0.5 { 125 } else { 110 })),
            )
        } else {
            (pal.well, pal.muted, Some(pal.border))
        };
        let sort_resp = toolbar_chip(ui, t.sort_ping, sort_bg, sort_fg, sort_bd, true, pal)
            .on_hover_text(t.ping_tip);
        if sort_resp.clicked() {
            actions.push(DrawerAction::ToggleSortByPing);
        }
    });
}

/// Draws a crisp, color-coded latency pill right-aligned to `right_x` and centered on `center_y`.
/// Returns total horizontal width consumed (pill width + 6px left margin), or `0.0` when hidden.
pub fn draw_node_row_ping_badge(
    painter: &egui::Painter,
    right_x: f32,
    center_y: f32,
    ping: Option<&Option<u64>>,
    pinging: bool,
    pal: &Palette,
) -> f32 {
    let (label, fg, bg, border) = match ping {
        Some(Some(ms)) => {
            let ms_val = *ms;
            let col = if ms_val < 90 {
                pal.ok
            } else if ms_val < 200 {
                pal.warn
            } else {
                pal.err
            };
            let txt = format!("{ms_val}ms");
            (
                txt,
                col,
                with_alpha(col, if pal.light > 0.5 { 24 } else { 26 }),
                with_alpha(col, if pal.light > 0.5 { 70 } else { 64 }),
            )
        }
        Some(None) => (
            "×".to_string(),
            with_alpha(pal.err, if pal.light > 0.5 { 215 } else { 205 }),
            pal.err_bg,
            with_alpha(pal.err_border, 155),
        ),
        None if pinging => (
            "…".to_string(),
            pal.muted,
            pal.well,
            pal.border,
        ),
        None => return 0.0,
    };

    let gal = painter.layout_no_wrap(label, font_mono(10.0), fg);
    let pill_w = (gal.size().x + 12.0).max(24.0);
    let pill_h = 19.0;
    let rect = Rect::from_min_size(
        Pos2::new(right_x - pill_w, center_y - pill_h * 0.5),
        Vec2::new(pill_w, pill_h),
    );

    painter.rect_filled(rect, CornerRadius::same(9), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(9),
        st(1.0, border),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - gal.size().x * 0.5,
            rect.center().y - gal.size().y * 0.5,
        ),
        gal,
        fg,
    );

    pill_w + 6.0
}

/// Sleek compact search bar (`28px` height) with clear `×` button and favorites-only star filter chip.
#[allow(clippy::too_many_arguments)]
pub fn draw_nodes_search_bar(
    ui: &mut Ui,
    width: f32,
    search_query: &mut String,
    only_favorites: &mut bool,
    fav_count: usize,
    pal: &Palette,
    t: &Strings,
) {
    let row_w = width.max(140.0);
    let row_h = 28.0;
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

    // Compute right-aligned star filter chip width
    let count_str = if fav_count > 0 {
        Some(fav_count.to_string())
    } else {
        None
    };
    let count_gal = count_str
        .as_ref()
        .map(|s| ui.painter().layout_no_wrap(s.clone(), font_semi(10.5), pal.text));
    let chip_w = match &count_gal {
        Some(g) => (26.0 + g.size().x + 6.0).max(40.0),
        None => 30.0,
    };
    let gap = 6.0;
    let input_w = (row_w - chip_w - gap).max(80.0);

    let input_rect = Rect::from_min_size(bar_rect.min, Vec2::new(input_w, row_h));
    let chip_rect = Rect::from_min_size(
        Pos2::new(input_rect.right() + gap, bar_rect.top()),
        Vec2::new(chip_w, row_h),
    );

    // 1. Search input shell + frameless TextEdit + clear button
    let clear_w = if search_query.is_empty() { 0.0 } else { 22.0 };
    let icon_pad = 24.0;
    let te_rect = Rect::from_min_max(
        Pos2::new(input_rect.left() + icon_pad, input_rect.top() + 3.0),
        Pos2::new((input_rect.right() - clear_w - 6.0).max(input_rect.left() + icon_pad + 20.0), input_rect.bottom() - 3.0),
    );

    // Paint search box background before TextEdit so text sits crisply on top
    {
        let p = ui.painter();
        p.rect_filled(input_rect, CornerRadius::same(11), pal.well);
        p.rect_stroke(input_rect, CornerRadius::same(11), st(1.0, pal.border), StrokeKind::Inside);

        // Minimalist vector magnifying glass on the left
        let lc = Pos2::new(input_rect.left() + 12.0, input_rect.center().y - 0.8);
        let glass_col = if search_query.is_empty() { pal.muted } else { pal.sub };
        p.circle_stroke(lc, 3.8, st(1.25, glass_col));
        p.line_segment(
            [lc + Vec2::new(2.7, 2.7), lc + Vec2::new(5.4, 5.4)],
            st(1.35, glass_col),
        );
    }

    let mut te_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(te_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let te_resp = te_ui.add(
        TextEdit::singleline(search_query)
            .id(Id::new("nodes_search_input"))
            .frame(false)
            .desired_width(te_rect.width())
            .font(font_reg(11.2))
            .text_color(pal.text)
            .hint_text(
                RichText::new(t.search_nodes_hint)
                    .font(font_reg(11.0))
                    .color(pal.muted),
            ),
    );
    if te_resp.has_focus() {
        ui.painter().rect_stroke(
            input_rect,
            CornerRadius::same(11),
            st(1.0, with_alpha(pal.accent, if pal.light > 0.5 { 135 } else { 120 })),
            StrokeKind::Inside,
        );
    }

    if !search_query.is_empty() {
        let clr_rect = Rect::from_min_size(
            Pos2::new(input_rect.right() - 22.0, input_rect.center().y - 10.0),
            Vec2::splat(20.0),
        );
        let clr_resp = ui.interact(clr_rect, Id::new("nodes_search_clear_btn"), Sense::click());
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().circle_filled(clr_rect.center(), 8.5, pal.well_hover);
        }
        let c = clr_rect.center();
        let xcol = if clr_resp.hovered() { pal.text } else { pal.muted };
        ui.painter()
            .line_segment([c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)], st(1.3, xcol));
        ui.painter()
            .line_segment([c + Vec2::new(3.0, -3.0), c + Vec2::new(-3.0, 3.0)], st(1.3, xcol));
        if clr_resp.clicked() {
            search_query.clear();
        }
    }

    // 2. Right star filter chip
    let chip_resp = ui
        .interact(chip_rect, Id::new("nodes_fav_filter_chip"), Sense::click())
        .on_hover_text(t.fav_filter_tip);
    if chip_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if chip_resp.clicked() {
        *only_favorites = !*only_favorites;
    }

    let active = *only_favorites;
    let (chip_bg, chip_bd, star_col, txt_col) = if active {
        (
            blend_tint(pal.well, pal.warn, if pal.light > 0.5 { 0.14 } else { 0.18 }),
            with_alpha(pal.warn, if pal.light > 0.5 { 120 } else { 110 }),
            pal.warn,
            pal.warn,
        )
    } else if chip_resp.hovered() {
        (pal.well_hover, pal.border_strong, pal.warn, pal.text)
    } else {
        (pal.well, pal.border, pal.muted, pal.sub)
    };

    let p = ui.painter();
    p.rect_filled(chip_rect, CornerRadius::same(11), chip_bg);
    p.rect_stroke(chip_rect, CornerRadius::same(11), st(1.0, chip_bd), StrokeKind::Inside);

    if let Some(cnt_str) = count_str {
        let gal = p.layout_no_wrap(cnt_str, font_semi(10.5), txt_col);
        let total_w = 11.0 + 4.0 + gal.size().x;
        let start_x = chip_rect.center().x - total_w * 0.5;
        paint_vector_star(
            p,
            Pos2::new(start_x + 5.5, chip_rect.center().y),
            5.2,
            2.25,
            active,
            star_col,
        );
        p.galley(
            Pos2::new(start_x + 14.5, chip_rect.center().y - gal.size().y * 0.5),
            gal,
            txt_col,
        );
    } else {
        paint_vector_star(p, chip_rect.center(), 5.5, 2.35, active, star_col);
    }
}

/// Crisp vector 5-point favorite star button (`22x22` hit rect) — zero emoji font glitches.
pub fn draw_star_btn(
    ui: &mut Ui,
    id: Id,
    is_fav: bool,
    pal: &Palette,
    tip: &str,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        let hover_bg = if is_fav {
            with_alpha(pal.warn, if pal.light > 0.5 { 28 } else { 26 })
        } else {
            pal.well_hover
        };
        ui.painter().circle_filled(rect.center(), 10.0, hover_bg);
    }
    let col = if is_fav || resp.hovered() {
        pal.warn
    } else {
        pal.muted
    };
    paint_vector_star(ui.painter(), rect.center(), 6.0, 2.55, is_fav, col);
    resp
}

/// Crisp minimalist vector 2x2 QR finder glyph button (`22x22` hit rect).
pub fn draw_qr_btn(ui: &mut Ui, id: Id, pal: &Palette, tip: &str) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().circle_filled(rect.center(), 10.0, pal.well_hover);
    }
    let col = if resp.hovered() { pal.accent } else { pal.muted };
    let p = ui.painter();
    let c = rect.center();
    let finder = 4.4_f32;
    let gap = 1.6_f32;
    let half = finder + gap * 0.5;
    let tl = Pos2::new(c.x - half, c.y - half);

    // Top-left finder
    let r_tl = Rect::from_min_size(tl, Vec2::splat(finder));
    p.rect_stroke(r_tl, CornerRadius::same(1), st(1.2, col), StrokeKind::Middle);
    p.rect_filled(Rect::from_center_size(r_tl.center(), Vec2::splat(1.5)), CornerRadius::ZERO, col);

    // Top-right finder
    let r_tr = Rect::from_min_size(Pos2::new(tl.x + finder + gap, tl.y), Vec2::splat(finder));
    p.rect_stroke(r_tr, CornerRadius::same(1), st(1.2, col), StrokeKind::Middle);

    // Bottom-left finder
    let r_bl = Rect::from_min_size(Pos2::new(tl.x, tl.y + finder + gap), Vec2::splat(finder));
    p.rect_stroke(r_bl, CornerRadius::same(1), st(1.2, col), StrokeKind::Middle);

    // Bottom-right data modules
    let br_x = tl.x + finder + gap;
    let br_y = tl.y + finder + gap;
    p.rect_filled(
        Rect::from_min_size(Pos2::new(br_x, br_y), Vec2::splat(1.8)),
        CornerRadius::ZERO,
        col,
    );
    p.rect_filled(
        Rect::from_min_size(Pos2::new(br_x + 2.5, br_y + 2.5), Vec2::splat(1.9)),
        CornerRadius::ZERO,
        col,
    );
    p.rect_filled(
        Rect::from_min_size(Pos2::new(br_x + 2.6, br_y), Vec2::splat(1.6)),
        CornerRadius::ZERO,
        with_alpha(col, 195),
    );
    resp
}

/// Renders calm server-provided metadata pills (WARP mode, Speed Limit) and admin notice card.
/// Renders nothing (allocates zero space) when none of these fields are populated.
pub fn draw_server_meta_badges(
    ui: &mut Ui,
    width: f32,
    info: &SubInfo,
    pal: &Palette,
    t: &Strings,
) {
    let warp_label = match info.warp_mode.trim().to_ascii_lowercase().as_str() {
        "domains" => Some(t.server_warp_domains),
        "all" => Some(t.server_warp_all),
        _ => None,
    };
    let has_speed = info.speed_limit_mbps > 0;
    let notice = info.notice.trim();
    let has_notice = !notice.is_empty();

    if warp_label.is_none() && !has_speed && !has_notice {
        return;
    }

    let box_w = width.max(120.0);

    if warp_label.is_some() || has_speed {
        ui.allocate_ui(Vec2::new(box_w, 0.0), |ui| {
            ui.set_width(box_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                if let Some(lbl) = warp_label {
                    let bg = with_alpha(pal.c1, if pal.light > 0.5 { 30 } else { 24 });
                    let bd = with_alpha(pal.c1, if pal.light > 0.5 { 95 } else { 75 });
                    let fg = if pal.light > 0.5 { pal.text } else { pal.c1 };
                    meta_badge_pill(ui, lbl, Some(pal.c1), bg, bd, fg);
                }

                if has_speed {
                    let lbl = format!("{}: {} Mbps", t.server_speed_limit, info.speed_limit_mbps);
                    let bg = with_alpha(pal.warn, if pal.light > 0.5 { 26 } else { 22 });
                    let bd = with_alpha(pal.warn, if pal.light > 0.5 { 88 } else { 72 });
                    meta_badge_pill(ui, &lbl, None, bg, bd, pal.warn);
                }
            });
        });
    }

    if has_notice {
        if warp_label.is_some() || has_speed {
            ui.add_space(6.0);
        }
        let inner_w = (box_w - 24.0).max(90.0);
        let resp = egui::Frame::NONE
            .fill(pal.well)
            .stroke(st(1.0, pal.border))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(egui::Margin {
                left: 14,
                right: 10,
                top: 8,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.spacing_mut().item_spacing.y = 2.5;
                ui.label(
                    RichText::new(t.server_notice_label)
                        .font(font_semi(9.8))
                        .color(pal.accent),
                );
                ui.label(
                    RichText::new(notice)
                        .font(font_reg(11.0))
                        .color(pal.sub),
                );
            });

        // Subtle vertical accent bar along the left inner edge
        let r = resp.response.rect;
        if r.height() > 14.0 {
            let bar = Rect::from_min_max(
                Pos2::new(r.left() + 5.0, r.top() + 7.0),
                Pos2::new(r.left() + 7.5, r.bottom() - 7.0),
            );
            ui.painter().rect_filled(
                bar,
                CornerRadius::same(2),
                with_alpha(pal.accent, if pal.light > 0.5 { 205 } else { 185 }),
            );
        }
    }
}

/// Compact list of extra subscriptions with masked host/label and `×` remove action.
/// Renders nothing when `subs` is empty.
pub fn draw_extra_subs_list(
    ui: &mut Ui,
    width: f32,
    subs: &[Subscription],
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<DrawerAction>,
) {
    if subs.is_empty() {
        return;
    }

    let box_w = width.max(120.0);
    ui.label(
        RichText::new(format!("{} ({})", t.extra_subs_title, subs.len()))
            .font(font_semi(10.0))
            .color(pal.muted),
    );
    ui.add_space(4.0);

    for (idx, sub) in subs.iter().enumerate() {
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(box_w, 28.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(row_rect, CornerRadius::same(10), pal.well);
        p.rect_stroke(row_rect, CornerRadius::same(10), st(1.0, pal.border), StrokeKind::Inside);

        // Subtle indicator dot
        p.circle_filled(
            Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
            2.5,
            with_alpha(pal.accent, 185),
        );

        let masked = mask_subscription(&sub.url);
        let display = if !sub.name.trim().is_empty() {
            format!("{} · {}", sub.name.trim(), masked)
        } else {
            masked
        };
        let max_txt_w = (row_rect.width() - 46.0).max(40.0);
        let gal = layout_single_line_ellipsis(
            p,
            &display,
            if !sub.name.trim().is_empty() {
                font_reg(10.8)
            } else {
                font_mono(10.2)
            },
            pal.sub,
            max_txt_w,
        );
        p.galley(
            Pos2::new(row_rect.left() + 18.0, row_rect.center().y - gal.size().y * 0.5),
            gal,
            pal.sub,
        );

        // Right remove button (`×`)
        let x_rect = Rect::from_min_size(
            Pos2::new(row_rect.right() - 24.0, row_rect.center().y - 10.0),
            Vec2::splat(20.0),
        );
        let x_resp = ui
            .interact(x_rect, Id::new(("extra_sub_remove", idx)), Sense::click())
            .on_hover_text(t.clear_sub);
        if x_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().circle_filled(x_rect.center(), 9.0, pal.err_bg);
        }
        let c = x_rect.center();
        let xcol = if x_resp.hovered() { pal.err } else { pal.muted };
        ui.painter()
            .line_segment([c + Vec2::new(-3.2, -3.2), c + Vec2::new(3.2, 3.2)], st(1.35, xcol));
        ui.painter()
            .line_segment([c + Vec2::new(3.2, -3.2), c + Vec2::new(-3.2, 3.2)], st(1.35, xcol));
        if x_resp.clicked() {
            actions.push(DrawerAction::RemoveExtraSub(idx));
        }

        if idx + 1 < subs.len() {
            ui.add_space(4.0);
        }
    }
}

/// Scrollable Settings tab: Routing, DNS & Privacy, Connection & System, and Network Recovery.
#[allow(clippy::too_many_arguments)]
pub fn draw_settings_panel(
    ui: &mut Ui,
    width: f32,
    height: f32,
    settings: &mut VpnSettings,
    running: bool,
    repairing: bool,
    repair_msg: Option<&str>,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<DrawerAction>,
) {
    let card_w = (width - 8.0).max(160.0);
    let mut dirty = false;

    egui::ScrollArea::vertical()
        .id_salt("drawer_settings_scroll")
        .max_height(height.max(120.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);

            if running {
                egui::Frame::NONE
                    .fill(blend_tint(
                        pal.well,
                        pal.accent,
                        if pal.light > 0.5 { 0.08 } else { 0.11 },
                    ))
                    .stroke(st(1.0, with_alpha(pal.accent, if pal.light > 0.5 { 75 } else { 65 })))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(11, 7))
                    .show(ui, |ui| {
                        ui.set_width((card_w - 22.0).max(120.0));
                        ui.label(
                            RichText::new(t.settings_apply_note)
                                .font(font_reg(10.8))
                                .color(pal.sub),
                        );
                    });
                ui.add_space(9.0);
            }

            // 1. ROUTING CARD
            settings_card(ui, card_w, t.sec_routing, pal, |ui, inner_w| {
                let modes: [(&str, &str); 3] = [
                    ("global", t.route_global),
                    ("smart_tr", t.route_smart_tr),
                    ("bypass", t.route_bypass),
                ];
                if draw_equal_seg_bar(
                    ui,
                    inner_w,
                    Id::new("route_mode_bar"),
                    &modes,
                    settings.routing_mode.as_str(),
                    pal,
                )
                .map(|picked| {
                    if settings.routing_mode != picked {
                        settings.routing_mode = picked.to_string();
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false)
                {
                    dirty = true;
                }

                ui.add_space(7.0);
                let hint = match settings.routing_mode.as_str() {
                    "smart_tr" => t.route_hint_smart_tr,
                    "bypass" => t.route_hint_bypass,
                    _ => t.route_hint_global,
                };
                ui.label(RichText::new(hint).font(font_reg(11.0)).color(pal.sub));

                if settings.routing_mode == "bypass" || settings.routing_mode == "smart_tr" {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t.bypass_label)
                            .font(font_semi(10.8))
                            .color(pal.muted),
                    );
                    ui.add_space(4.0);
                    let te = ui.add(
                        TextEdit::multiline(&mut settings.bypass_domains)
                            .desired_rows(3)
                            .desired_width(inner_w)
                            .font(font_mono(10.8))
                            .hint_text(t.bypass_hint),
                    );
                    if te.lost_focus() {
                        dirty = true;
                    }
                    ui.add_space(6.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_w, 25.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            if pill_btn(
                                ui,
                                t.apply_btn,
                                blend_tint(
                                    pal.well_hover,
                                    pal.accent,
                                    if pal.light > 0.5 { 0.14 } else { 0.18 },
                                ),
                                pal.text,
                                Some(with_alpha(pal.accent, if pal.light > 0.5 { 115 } else { 105 })),
                            )
                            .clicked()
                            {
                                dirty = true;
                            }
                        },
                    );
                }
            });

            ui.add_space(10.0);

            // 2. DNS & PRIVACY CARD
            settings_card(ui, card_w, t.sec_dns, pal, |ui, inner_w| {
                let presets: [(&str, &str); 5] = [
                    ("cloudflare", t.dns_cloudflare),
                    ("google", t.dns_google),
                    ("quad9", t.dns_quad9),
                    ("system", t.dns_system),
                    ("custom", t.dns_custom),
                ];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    for (key, lbl) in presets {
                        let active = settings.dns_preset == key;
                        if seg_btn(ui, lbl, active, pal).clicked() && !active {
                            settings.dns_preset = key.to_string();
                            dirty = true;
                        }
                    }
                });

                if settings.dns_preset == "custom" {
                    ui.add_space(7.0);
                    let btn_reserve = 74.0;
                    let te_w = (inner_w - btn_reserve).max(90.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let te = ui.add(
                            TextEdit::singleline(&mut settings.custom_dns)
                                .desired_width(te_w)
                                .font(font_mono(10.8))
                                .hint_text(t.custom_dns_hint),
                        );
                        if te.lost_focus()
                            || (te.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            dirty = true;
                        }
                        if pill_btn(
                            ui,
                            t.apply_btn,
                            blend_tint(
                                pal.well_hover,
                                pal.accent,
                                if pal.light > 0.5 { 0.14 } else { 0.18 },
                            ),
                            pal.text,
                            Some(with_alpha(pal.accent, if pal.light > 0.5 { 115 } else { 105 })),
                        )
                        .clicked()
                        {
                            dirty = true;
                        }
                    });
                }

                card_divider(ui, inner_w, pal);

                if settings_toggle_row(
                    ui,
                    inner_w,
                    Id::new("set_block_ads"),
                    t.adblock_label,
                    Some(t.adblock_desc),
                    &mut settings.block_ads,
                    pal,
                ) {
                    dirty = true;
                }

                ui.add_space(8.0);

                if settings_toggle_row(
                    ui,
                    inner_w,
                    Id::new("set_ipv6_enabled"),
                    t.ipv6_label,
                    None,
                    &mut settings.ipv6_enabled,
                    pal,
                ) {
                    dirty = true;
                }
            });

            ui.add_space(10.0);

            // 3. CONNECTION & SYSTEM CARD
            settings_card(ui, card_w, t.sec_connection, pal, |ui, inner_w| {
                if settings_toggle_row(
                    ui,
                    inner_w,
                    Id::new("set_autostart"),
                    t.autostart_label,
                    None,
                    &mut settings.autostart,
                    pal,
                ) {
                    dirty = true;
                }
                ui.add_space(8.0);
                if settings_toggle_row(
                    ui,
                    inner_w,
                    Id::new("set_autoconnect"),
                    t.autoconnect_label,
                    None,
                    &mut settings.auto_connect,
                    pal,
                ) {
                    dirty = true;
                }
                ui.add_space(8.0);
                if settings_toggle_row(
                    ui,
                    inner_w,
                    Id::new("set_autoreconnect"),
                    t.autoreconnect_label,
                    None,
                    &mut settings.auto_reconnect,
                    pal,
                ) {
                    dirty = true;
                }

                card_divider(ui, inner_w, pal);

                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(t.mtu_label)
                                .font(font_semi(11.8))
                                .color(pal.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            for &mtu in &[1500u16, 1400u16, 1280u16] {
                                let active = settings.tun_mtu == mtu;
                                let lbl = mtu.to_string();
                                if seg_btn(ui, &lbl, active, pal).clicked() && !active {
                                    settings.tun_mtu = mtu;
                                    dirty = true;
                                }
                            }
                        });
                    },
                );

                #[cfg(target_os = "linux")]
                {
                    ui.add_space(7.0);
                    ui.label(
                        RichText::new(t.proxy_linux_hint)
                            .font(font_reg(10.5))
                            .color(pal.muted),
                    );
                }
            });

            ui.add_space(10.0);

            // 4. NETWORK RECOVERY CARD
            settings_card(ui, card_w, t.sec_recovery, pal, |ui, inner_w| {
                ui.label(
                    RichText::new(t.repair_desc)
                        .font(font_reg(11.0))
                        .color(pal.sub),
                );
                ui.add_space(8.0);
                let btn_lbl = if repairing { t.repair_busy } else { t.repair_btn };
                let (bg, fg, bd) = if repairing {
                    (pal.well, pal.muted, Some(pal.border))
                } else {
                    (pal.well_hover, pal.text, Some(pal.border_strong))
                };
                if pill_btn(ui, btn_lbl, bg, fg, bd).clicked() && !repairing {
                    actions.push(DrawerAction::RepairNetwork);
                }

                if let Some(msg) = repair_msg {
                    if !msg.trim().is_empty() {
                        ui.add_space(6.0);
                        let lower = msg.to_ascii_lowercase();
                        let is_err = lower.contains("error")
                            || lower.contains("fail")
                            || lower.contains("hata");
                        ui.allocate_ui(Vec2::new(inner_w, 0.0), |ui| {
                            ui.label(
                                RichText::new(msg)
                                    .font(font_mono(10.5))
                                    .color(if is_err { pal.err } else { pal.ok }),
                            );
                        });
                    }
                }
            });

            ui.add_space(14.0);
        });

    if dirty {
        actions.push(DrawerAction::SaveSettings(settings.clone()));
    }
}

/// Logs & Diagnostics tab: compact leak/connectivity diagnostics card + filterable live log viewer.
#[allow(clippy::too_many_arguments)]
pub fn draw_logs_panel(
    ui: &mut Ui,
    width: f32,
    height: f32,
    logs: &[String],
    filter: &mut String,
    diag_running: bool,
    diag_report: Option<&DiagnosticReport>,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<DrawerAction>,
) {
    let start_y = ui.cursor().top();
    let card_w = (width - 6.0).max(160.0);

    // 1. TOP DIAGNOSTICS CARD
    settings_card(ui, card_w, "", pal, |ui, inner_w| {
        ui.allocate_ui_with_layout(
            Vec2::new(inner_w, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(t.diag_title)
                        .font(font_semi(10.0))
                        .color(pal.muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let lbl = if diag_running { t.diag_busy } else { t.diag_btn };
                    let (bg, fg, bd) = if diag_running {
                        (pal.well_hover, pal.muted, Some(pal.border))
                    } else {
                        (pal.accent, pal.on_accent, None)
                    };
                    if pill_btn(ui, lbl, bg, fg, bd).clicked() && !diag_running {
                        actions.push(DrawerAction::RunDiagnostics);
                    }
                });
            },
        );

        if let Some(rep) = diag_report {
            card_divider(ui, inner_w, pal);

            // Row 1: Tunnel status + latency
            let tunnel_val = if rep.tunnel_ok {
                if rep.latency_ms > 0 {
                    format!("{} · {} ms", t.diag_tunnel_ok, rep.latency_ms)
                } else {
                    t.diag_tunnel_ok.to_string()
                }
            } else {
                t.diag_tunnel_off.to_string()
            };
            diag_kv_row(
                ui,
                inner_w,
                t.diag_tunnel_label,
                &tunnel_val,
                if rep.tunnel_ok { pal.ok } else { pal.err },
                Some(if rep.tunnel_ok { pal.ok } else { pal.err }),
                pal,
            );

            // Row 2: Exit IP + Geo + ISP
            if let Some(ref geo) = rep.exit_geo {
                let mut loc_parts: Vec<&str> = Vec::new();
                if !geo.city.is_empty() {
                    loc_parts.push(geo.city.as_str());
                }
                if !geo.country_code.is_empty() {
                    loc_parts.push(geo.country_code.as_str());
                } else if !geo.country.is_empty() {
                    loc_parts.push(geo.country.as_str());
                }
                let exit_val = if !geo.ip.is_empty() && !loc_parts.is_empty() {
                    format!("{} · {}", geo.ip, loc_parts.join(", "))
                } else if !geo.ip.is_empty() {
                    geo.ip.clone()
                } else if !loc_parts.is_empty() {
                    loc_parts.join(", ")
                } else {
                    "—".to_string()
                };
                ui.add_space(3.0);
                diag_kv_row(ui, inner_w, t.diag_exit_label, &exit_val, pal.text, None, pal);
                if !geo.isp.is_empty() {
                    let (isp_r, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 14.0), Sense::hover());
                    let gal = layout_single_line_ellipsis(
                        ui.painter(),
                        &geo.isp,
                        font_mono(9.8),
                        pal.muted,
                        (inner_w - 64.0).max(40.0),
                    );
                    ui.painter().galley(
                        Pos2::new(isp_r.right() - gal.size().x, isp_r.center().y - gal.size().y * 0.5),
                        gal,
                        pal.muted,
                    );
                }
            }

            // Row 3: DNS
            ui.add_space(3.0);
            let dns_status = if rep.dns_ok { t.diag_dns_ok } else { t.diag_dns_fail };
            let dns_val = if rep.dns_resolver.is_empty() {
                dns_status.to_string()
            } else {
                format!("{} · {}", dns_status, rep.dns_resolver)
            };
            diag_kv_row(
                ui,
                inner_w,
                t.diag_dns_label,
                &dns_val,
                if rep.dns_ok { pal.ok } else { pal.err },
                Some(if rep.dns_ok { pal.ok } else { pal.err }),
                pal,
            );

            // Row 4: IPv6 Leak
            ui.add_space(3.0);
            let ipv6_val = if rep.ipv6_leak {
                t.diag_ipv6_leak
            } else {
                t.diag_ipv6_safe
            };
            let ipv6_col = if rep.ipv6_leak { pal.warn } else { pal.ok };
            diag_kv_row(
                ui,
                inner_w,
                t.diag_ipv6_label,
                ipv6_val,
                ipv6_col,
                Some(ipv6_col),
                pal,
            );

            if !rep.summary.trim().is_empty() {
                ui.add_space(5.0);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                ui.label(
                    RichText::new(rep.summary.trim())
                        .font(font_reg(10.5))
                        .color(pal.muted),
                );
            }
        }
    });

    ui.add_space(8.0);

    // 2. LOGS FILTER & ACTIONS ROW
    let (tools_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 28.0), Sense::hover());
    {
        let mut tools_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tools_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        tools_ui.spacing_mut().item_spacing.x = 4.0;

        if ghost_btn(&mut tools_ui, t.logs_btn, pal.sub, pal.text, pal.well).clicked() {
            actions.push(DrawerAction::CopyLogs);
        }
        if ghost_btn(&mut tools_ui, t.logs_clear, pal.muted, pal.err, pal.err_bg).clicked() {
            actions.push(DrawerAction::ClearLogs);
        }

        let rem_w = (tools_ui.available_width() - 4.0).max(70.0);
        tools_ui.add(
            TextEdit::singleline(filter)
                .desired_width(rem_w)
                .font(font_mono(10.8))
                .hint_text(t.logs_filter_hint),
        );
    }

    ui.add_space(6.0);

    // 3. LIVE MONOSPACE LOG VIEWER
    let used_h = (ui.cursor().top() - start_y).max(0.0);
    let log_box_h = (height - used_h).max(96.0);
    let inner_scroll_h = (log_box_h - 18.0).max(74.0);

    let q = filter.trim().to_ascii_lowercase();
    let filtered: Vec<&String> = if q.is_empty() {
        logs.iter().collect()
    } else {
        logs.iter()
            .filter(|line| line.to_ascii_lowercase().contains(&q))
            .collect()
    };
    let tail_start = filtered.len().saturating_sub(400);
    let visible_lines = &filtered[tail_start..];

    egui::Frame::NONE
        .fill(pal.well)
        .stroke(st(1.0, pal.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width((card_w - 20.0).max(120.0));
            egui::ScrollArea::vertical()
                .id_salt("drawer_logs_scroll")
                .max_height(inner_scroll_h)
                .min_scrolled_height(inner_scroll_h)
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    if visible_lines.is_empty() {
                        ui.add_space(14.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(t.logs_empty)
                                    .font(font_reg(11.5))
                                    .color(pal.muted),
                            );
                        });
                    } else {
                        ui.spacing_mut().item_spacing.y = 2.5;
                        for line in visible_lines {
                            let col = log_line_color(line, pal);
                            ui.label(RichText::new(line.as_str()).font(font_mono(10.0)).color(col));
                        }
                    }
                });
        });
}

// ============================================================================
// PRIVATE MATTE-VELVET SOLSTICE HELPERS
// ============================================================================

fn settings_card<F>(ui: &mut Ui, width: f32, title: &str, pal: &Palette, body: F)
where
    F: FnOnce(&mut Ui, f32),
{
    let inner_w = (width - 24.0).max(120.0);
    let resp = egui::Frame::NONE
        .fill(pal.well)
        .stroke(st(1.0, pal.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(12, 12))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            if !title.is_empty() {
                ui.label(RichText::new(title).font(font_semi(10.0)).color(pal.muted));
                ui.add_space(8.0);
            }
            body(ui, inner_w);
        });

    paint_top_specular(
        ui.painter(),
        resp.response.rect,
        14.0,
        with_alpha(Color32::WHITE, if pal.light > 0.5 { 165 } else { 24 }),
    );
}

fn card_divider(ui: &mut Ui, width: f32, pal: &Palette) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(width.max(20.0), 1.0), Sense::hover());
    ui.painter()
        .line_segment([r.left_center(), r.right_center()], st(1.0, pal.border));
    ui.add_space(8.0);
}

fn settings_toggle_row(
    ui: &mut Ui,
    width: f32,
    id: Id,
    label: &str,
    desc: Option<&str>,
    value: &mut bool,
    pal: &Palette,
) -> bool {
    let mut changed = false;
    let text_w = (width - 52.0).max(80.0);
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.allocate_ui(Vec2::new(text_w, 0.0), |ui| {
            ui.set_width(text_w);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).font(font_semi(11.8)).color(pal.text));
                if let Some(d) = desc {
                    ui.label(RichText::new(d).font(font_reg(10.5)).color(pal.muted));
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if toggle_switch(ui, id, *value, pal).clicked() {
                *value = !*value;
                changed = true;
            }
        });
    });
    changed
}

fn draw_equal_seg_bar<'a>(
    ui: &mut Ui,
    width: f32,
    id_base: Id,
    items: &[(&'a str, &'a str)],
    current: &str,
    pal: &Palette,
) -> Option<&'a str> {
    if items.is_empty() {
        return None;
    }
    let bar_h = 30.0;
    let (track, _) = ui.allocate_exact_size(Vec2::new(width.max(80.0), bar_h), Sense::hover());
    {
        let p = ui.painter();
        let bg = with_alpha(pal.drawer_bg, if pal.light > 0.5 { 180 } else { 150 });
        p.rect_filled(track, CornerRadius::same(11), bg);
        p.rect_stroke(track, CornerRadius::same(11), st(1.0, pal.border), StrokeKind::Inside);
    }

    let inner = track.shrink2(Vec2::new(2.5, 2.5));
    let gap = 2.5;
    let n = items.len();
    let seg_w = ((inner.width() - gap * (n.saturating_sub(1) as f32)) / n as f32).max(20.0);
    let mut clicked: Option<&'a str> = None;

    for (idx, &(key, label)) in items.iter().enumerate() {
        let x = inner.left() + idx as f32 * (seg_w + gap);
        let r = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(seg_w, inner.height()));
        let resp = ui.interact(r, id_base.with(idx), Sense::click());
        let active = current == key;

        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let p = ui.painter();
        if active {
            let fill = blend_tint(
                pal.well_hover,
                pal.accent,
                if pal.light > 0.5 { 0.14 } else { 0.18 },
            );
            p.rect_filled(r, CornerRadius::same(8), fill);
            p.rect_stroke(
                r,
                CornerRadius::same(8),
                st(1.0, with_alpha(pal.accent, if pal.light > 0.5 { 115 } else { 105 })),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(8), pal.well_hover);
        }

        let fg = if active || resp.hovered() {
            pal.text
        } else {
            pal.sub
        };
        let gal = layout_single_line_ellipsis(
            p,
            label,
            if active { font_semi(11.0) } else { font_reg(11.0) },
            fg,
            (r.width() - 8.0).max(14.0),
        );
        p.galley(
            Pos2::new(
                r.center().x - gal.size().x * 0.5,
                r.center().y - gal.size().y * 0.5,
            ),
            gal,
            fg,
        );

        if resp.clicked() {
            clicked = Some(key);
        }
    }

    clicked
}

fn toolbar_chip(
    ui: &mut Ui,
    label: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
    enabled: bool,
    pal: &Palette,
) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(11.0), fg);
    let size = Vec2::new(gal.size().x + 18.0, 24.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let fill = if hovered {
        lerp_color(bg, pal.well_hover, 0.55)
    } else {
        bg
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(12), fill);
    if let Some(bd) = border {
        let stroke_col = if hovered {
            lerp_color(bd, pal.accent, 0.4)
        } else {
            bd
        };
        p.rect_stroke(rect, CornerRadius::same(12), st(1.0, stroke_col), StrokeKind::Inside);
    }
    p.galley(
        Pos2::new(
            rect.center().x - gal.size().x * 0.5,
            rect.center().y - gal.size().y * 0.5,
        ),
        gal,
        fg,
    );
    resp
}

fn diag_kv_row(
    ui: &mut Ui,
    width: f32,
    key: &str,
    val: &str,
    val_col: Color32,
    dot_col: Option<Color32>,
    pal: &Palette,
) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width.max(80.0), 18.0), Sense::hover());
    let p = ui.painter();
    let k_gal = p.layout_no_wrap(key.into(), font_reg(11.0), pal.muted);
    let k_w = k_gal.size().x;
    p.galley(
        Pos2::new(r.left(), r.center().y - k_gal.size().y * 0.5),
        k_gal,
        pal.muted,
    );

    let dot_space = if dot_col.is_some() { 11.0 } else { 0.0 };
    let max_val_w = (r.width() - k_w - 12.0 - dot_space).max(40.0);
    let v_gal = layout_single_line_ellipsis(p, val, font_mono(10.8), val_col, max_val_w);
    let v_x = r.right() - v_gal.size().x;

    if let Some(dc) = dot_col {
        p.circle_filled(Pos2::new(v_x - 6.5, r.center().y), 3.0, dc);
    }
    p.galley(
        Pos2::new(v_x, r.center().y - v_gal.size().y * 0.5),
        v_gal,
        val_col,
    );
}

fn log_line_color(line: &str, pal: &Palette) -> Color32 {
    let lower = line.to_ascii_lowercase();
    if lower.contains("error")
        || lower.contains("[err]")
        || lower.contains("failed")
        || lower.contains("fatal")
        || lower.contains("panic")
    {
        pal.err
    } else if lower.contains("warn") || lower.contains("timeout") || lower.contains("retry") {
        pal.warn
    } else {
        pal.sub
    }
}

fn paint_vector_star(
    painter: &egui::Painter,
    center: Pos2,
    outer_r: f32,
    inner_r: f32,
    filled: bool,
    col: Color32,
) {
    let mut pts = Vec::with_capacity(11);
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * (std::f32::consts::TAU / 10.0);
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        pts.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
    }

    if filled {
        // Regular 5-point star is strictly star-shaped from center -> exact triangle fan mesh
        let mut mesh = Mesh::default();
        mesh.colored_vertex(center, col);
        for &pt in &pts {
            mesh.colored_vertex(pt, col);
        }
        for i in 0..10u32 {
            let next = if i == 9 { 1 } else { i + 2 };
            mesh.add_triangle(0, i + 1, next);
        }
        painter.add(Shape::mesh(mesh));
    }

    pts.push(pts[0]);
    painter.add(Shape::line(pts, st(if filled { 0.85 } else { 1.25 }, col)));
}

fn meta_badge_pill(
    ui: &mut Ui,
    label: &str,
    dot_col: Option<Color32>,
    bg: Color32,
    border: Color32,
    fg: Color32,
) {
    let gal = ui.painter().layout_no_wrap(label.into(), font_semi(10.2), fg);
    let dot_pad = if dot_col.is_some() { 10.0 } else { 0.0 };
    let size = Vec2::new(gal.size().x + 16.0 + dot_pad, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), bg);
    p.rect_stroke(rect, CornerRadius::same(10), st(1.0, border), StrokeKind::Inside);

    let mut x = rect.left() + 8.0;
    if let Some(dc) = dot_col {
        p.circle_filled(Pos2::new(x + 2.6, rect.center().y), 2.6, dc);
        x += dot_pad;
    }
    p.galley(
        Pos2::new(x, rect.center().y - gal.size().y * 0.5),
        gal,
        fg,
    );
}
