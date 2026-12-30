use egui::{
    Align, Color32, CornerRadius, CursorIcon, Id, Key, Layout, Mesh, Pos2, Rect, RichText, Sense,
    Shape, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::i18n::Strings;
use crate::models::{
    AccountSession, AuthConfig, DiagnosticReport, SessionItem, SubInfo, Subscription, UpdateInfo,
    VpnSettings, LOCAL_PORT,
};
use crate::spring::{blend_tint, lerp_color, rgb_to_color32, with_alpha};
use crate::store::mask_subscription;
use crate::style::{
    draw_device_icon, draw_gradient_circle, font_light, font_mono, font_reg, font_semi, ghost_btn,
    layout_single_line_ellipsis, mood_def, paint_top_specular, pill_btn, primary_btn, seg_btn, st,
    styled_input, toggle_switch, Palette, MOOD_IDS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPage {
    Connect,
    Servers,
    Account,
    Settings,
    Diagnostics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthTab {
    Login,
    Register,
    Recover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerFilter {
    All,
    Favorites,
    Meb,
    Direct,
}

#[derive(Debug, Clone)]
pub enum PageAction {
    SelectAutoNode,
    SelectNode(String),
    DeleteNode(String),
    PingAll,
    PingOne(String),
    ConnectFastest,
    ToggleSortByPing,
    SaveSettings(VpnSettings),
    ReconnectNow,
    SetLocale(String),
    SetTheme(String),
    SetMood(String),
    InstallTun,
    RepairNetwork,
    CheckUpdate,
    ApplyUpdate,
    OpenReleasePage,
    RunDiagnostics,
    CopyLogs,
    ClearLogs,
    ToggleFavorite(String),
    ShowQr(String),
    RemoveExtraSub(usize),
    AccountLogin,
    AccountRegister,
    AccountRecover,
    AccountRefreshMe,
    AccountLogout,
    AccountLogoutOthers,
    AccountRevokeSession(String),
    AccountChangePassword,
    AccountRotateMobile,
    AccountShowMobileQr,
    AccountCopyMobileLink,
    AccountCopyRecovery,
    AccountDismissRecovery,
    AccountRedeemCoupon,
    AccountFetchConfig,
    AccountSetWarp(bool),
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
    actions: &mut Vec<PageAction>,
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
            blend_tint(
                pal.well,
                pal.accent,
                if pal.light > 0.5 { 0.10 } else { 0.14 },
            ),
            pal.accent,
            Some(with_alpha(
                pal.accent,
                if pal.light > 0.5 { 110 } else { 95 },
            )),
        )
    } else {
        (pal.well, pal.text, Some(pal.border_strong))
    };
    let ping_resp = toolbar_chip(
        &mut row_ui,
        ping_lbl,
        ping_bg,
        ping_fg,
        ping_bd,
        has_profiles && !pinging,
        pal,
    );
    if ping_resp.clicked() && has_profiles && !pinging {
        actions.push(PageAction::PingAll);
    }

    // 2. Fastest button
    let (fast_bg, fast_fg, fast_bd) = if !has_profiles {
        (pal.well, pal.muted, Some(pal.border))
    } else if has_any_ping {
        (
            blend_tint(
                pal.well,
                pal.accent,
                if pal.light > 0.5 { 0.14 } else { 0.18 },
            ),
            pal.accent,
            Some(with_alpha(
                pal.accent,
                if pal.light > 0.5 { 125 } else { 110 },
            )),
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
        actions.push(PageAction::ConnectFastest);
    }

    // 3. Right-aligned Sort-by-ping toggle chip
    row_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (sort_bg, sort_fg, sort_bd) = if sort_by_ping {
            (
                blend_tint(
                    pal.well,
                    pal.accent,
                    if pal.light > 0.5 { 0.14 } else { 0.18 },
                ),
                pal.accent,
                Some(with_alpha(
                    pal.accent,
                    if pal.light > 0.5 { 125 } else { 110 },
                )),
            )
        } else {
            (pal.well, pal.muted, Some(pal.border))
        };
        let sort_resp = toolbar_chip(ui, t.sort_ping, sort_bg, sort_fg, sort_bd, true, pal)
            .on_hover_text(t.ping_tip);
        if sort_resp.clicked() {
            actions.push(PageAction::ToggleSortByPing);
        }
    });
}

/// Draws a crisp, color-coded latency pill right-aligned to `right_x` and centered on `center_y`.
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
        None if pinging => ("…".to_string(), pal.muted, pal.well, pal.border),
        None => return 0.0,
    };

    let gal = painter.layout_no_wrap(label, font_mono(10.0), fg);
    let pill_w = (gal.size().x + 12.0).max(26.0);
    let pill_h = 20.0;
    let rect = Rect::from_min_size(
        Pos2::new(right_x - pill_w, center_y - pill_h * 0.5),
        Vec2::new(pill_w, pill_h),
    );

    painter.rect_filled(rect, CornerRadius::same(10), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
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

/// Sleek search input (`30px` height) with clear `×` button.
pub fn draw_nodes_search_bar(
    ui: &mut Ui,
    width: f32,
    search_query: &mut String,
    focus_requested: bool,
    pal: &Palette,
    t: &Strings,
) {
    let row_w = width.max(140.0);
    let row_h = 30.0;
    let (input_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

    let clear_w = if search_query.is_empty() { 0.0 } else { 24.0 };
    let icon_pad = 28.0;
    let te_rect = Rect::from_min_max(
        Pos2::new(input_rect.left() + icon_pad, input_rect.top() + 3.0),
        Pos2::new(
            (input_rect.right() - clear_w - 6.0).max(input_rect.left() + icon_pad + 20.0),
            input_rect.bottom() - 3.0,
        ),
    );

    {
        let p = ui.painter();
        p.rect_filled(input_rect, CornerRadius::same(10), pal.card_bg);
        p.rect_stroke(
            input_rect,
            CornerRadius::same(10),
            st(1.0, pal.border),
            StrokeKind::Inside,
        );

        let lc = Pos2::new(input_rect.left() + 14.0, input_rect.center().y - 0.8);
        let glass_col = if search_query.is_empty() {
            pal.muted
        } else {
            pal.sub
        };
        p.circle_stroke(lc, 4.0, st(1.25, glass_col));
        p.line_segment(
            [lc + Vec2::new(2.8, 2.8), lc + Vec2::new(5.8, 5.8)],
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
            .font(font_reg(11.8))
            .text_color(pal.text)
            .hint_text(
                RichText::new(t.search_nodes_hint)
                    .font(font_reg(11.5))
                    .color(pal.muted),
            ),
    );
    if focus_requested {
        te_resp.request_focus();
    }
    if te_resp.has_focus() {
        ui.painter().rect_stroke(
            input_rect,
            CornerRadius::same(10),
            st(
                1.0,
                with_alpha(pal.accent, if pal.light > 0.5 { 145 } else { 130 }),
            ),
            StrokeKind::Inside,
        );
    }

    if !search_query.is_empty() {
        let clr_rect = Rect::from_min_size(
            Pos2::new(input_rect.right() - 24.0, input_rect.center().y - 10.0),
            Vec2::splat(20.0),
        );
        let clr_resp = ui.interact(clr_rect, Id::new("nodes_search_clear_btn"), Sense::click());
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter()
                .circle_filled(clr_rect.center(), 8.5, pal.well_hover);
        }
        let c = clr_rect.center();
        let xcol = if clr_resp.hovered() {
            pal.text
        } else {
            pal.muted
        };
        ui.painter().line_segment(
            [c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)],
            st(1.3, xcol),
        );
        ui.painter().line_segment(
            [c + Vec2::new(3.0, -3.0), c + Vec2::new(-3.0, 3.0)],
            st(1.3, xcol),
        );
        if clr_resp.clicked() {
            search_query.clear();
        }
    }
}

/// Crisp vector 5-point favorite star button (`24x24` hit rect).
pub fn draw_star_btn(
    ui: &mut Ui,
    id: Id,
    is_fav: bool,
    pal: &Palette,
    tip: &str,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        let hover_bg = if is_fav {
            with_alpha(pal.warn, if pal.light > 0.5 { 28 } else { 26 })
        } else {
            pal.well_hover
        };
        ui.painter().circle_filled(rect.center(), 11.0, hover_bg);
    }
    let col = if is_fav || resp.hovered() {
        pal.warn
    } else {
        pal.muted
    };
    paint_vector_star(ui.painter(), rect.center(), 6.2, 2.65, is_fav, col);
    resp
}

/// Crisp minimalist vector 2x2 QR finder glyph button (`24x24` hit rect).
pub fn draw_qr_btn(ui: &mut Ui, id: Id, pal: &Palette, tip: &str) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .circle_filled(rect.center(), 11.0, pal.well_hover);
    }
    let col = if resp.hovered() {
        pal.accent
    } else {
        pal.muted
    };
    let p = ui.painter();
    let c = rect.center();
    let finder = 4.4_f32;
    let gap = 1.6_f32;
    let half = finder + gap * 0.5;
    let tl = Pos2::new(c.x - half, c.y - half);

    let r_tl = Rect::from_min_size(tl, Vec2::splat(finder));
    p.rect_stroke(
        r_tl,
        CornerRadius::same(1),
        st(1.2, col),
        StrokeKind::Middle,
    );
    p.rect_filled(
        Rect::from_center_size(r_tl.center(), Vec2::splat(1.5)),
        CornerRadius::ZERO,
        col,
    );

    let r_tr = Rect::from_min_size(Pos2::new(tl.x + finder + gap, tl.y), Vec2::splat(finder));
    p.rect_stroke(
        r_tr,
        CornerRadius::same(1),
        st(1.2, col),
        StrokeKind::Middle,
    );

    let r_bl = Rect::from_min_size(Pos2::new(tl.x, tl.y + finder + gap), Vec2::splat(finder));
    p.rect_stroke(
        r_bl,
        CornerRadius::same(1),
        st(1.2, col),
        StrokeKind::Middle,
    );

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

/// Renders calm server-provided metadata pills (WARP mode) and admin notice card.
/// Speed limit is displayed directly inside the Package Summary Card above.
pub fn draw_server_meta_badges(
    ui: &mut Ui,
    width: f32,
    info: &SubInfo,
    pal: &Palette,
    t: &Strings,
) {
    let warp_label = match info.warp_mode.trim().to_ascii_lowercase().as_str() {
        "domains" | "cloudflare" => Some(t.server_warp_domains),
        "all" => Some(t.server_warp_all),
        _ => None,
    };
    let notice = info.notice.trim();
    let has_notice = !notice.is_empty();

    if warp_label.is_none() && !has_notice {
        return;
    }

    let box_w = width.max(120.0);

    if let Some(lbl) = warp_label {
        ui.allocate_ui(Vec2::new(box_w, 0.0), |ui| {
            ui.set_width(box_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                let bg = with_alpha(pal.c1, if pal.light > 0.5 { 30 } else { 24 });
                let bd = with_alpha(pal.c1, if pal.light > 0.5 { 95 } else { 75 });
                let fg = if pal.light > 0.5 { pal.text } else { pal.c1 };
                meta_badge_pill(ui, lbl, Some(pal.c1), bg, bd, fg);
            });
        });
    }

    if has_notice {
        if warp_label.is_some() {
            ui.add_space(6.0);
        }
        let inner_w = (box_w - 24.0).max(90.0);
        let resp = egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(st(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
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
                        .font(font_semi(11.))
                        .color(pal.accent),
                );
                ui.label(RichText::new(notice).font(font_reg(11.2)).color(pal.sub));
            });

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
    ui.add_space(6.0);
}

/// Compact list of extra subscriptions with masked host/label and `×` remove action.
pub fn draw_extra_subs_list(
    ui: &mut Ui,
    width: f32,
    subs: &[Subscription],
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<PageAction>,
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
        p.rect_filled(row_rect, CornerRadius::same(9), pal.card_bg);
        p.rect_stroke(
            row_rect,
            CornerRadius::same(9),
            st(1.0, pal.border),
            StrokeKind::Inside,
        );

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
                font_reg(12.0)
            } else {
                font_mono(10.4)
            },
            pal.sub,
            max_txt_w,
        );
        p.galley(
            Pos2::new(
                row_rect.left() + 18.0,
                row_rect.center().y - gal.size().y * 0.5,
            ),
            gal,
            pal.sub,
        );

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
        ui.painter().line_segment(
            [c + Vec2::new(-3.2, -3.2), c + Vec2::new(3.2, 3.2)],
            st(1.35, xcol),
        );
        ui.painter().line_segment(
            [c + Vec2::new(3.2, -3.2), c + Vec2::new(-3.2, 3.2)],
            st(1.35, xcol),
        );
        if x_resp.clicked() {
            actions.push(PageAction::RemoveExtraSub(idx));
        }

        if idx + 1 < subs.len() {
            ui.add_space(4.0);
        }
    }
    ui.add_space(6.0);
}

pub struct SettingsViewState<'a> {
    pub locale: &'a str,
    pub theme: &'a str,
    pub mood: &'a str,
    pub settings: &'a mut VpnSettings,
    pub port_input: &'a mut String,
    pub running: bool,
    pub settings_dirty_while_running: bool,
    pub can_install_tun_service: bool,
    pub tun_passwordless: bool,
    pub installing_tun: bool,
    pub repairing: bool,
    pub repair_msg: Option<&'a str>,
    pub app_version: &'a str,
    pub update_info: Option<&'a UpdateInfo>,
    pub checking_update: bool,
    pub updating: bool,
    pub update_status: Option<&'a str>,
    pub update_error: Option<&'a str>,
    pub update_checked_at: Option<&'a str>,
    pub update_progress: (u64, u64),
}

pub struct AccountViewState<'a> {
    pub english: bool,
    pub tide_time: f32,
    pub auth: Option<&'a AccountSession>,
    pub sub_info: Option<&'a SubInfo>,
    pub auth_config: Option<&'a AuthConfig>,
    pub sessions: &'a [SessionItem],
    pub auth_tab: &'a mut AuthTab,
    pub server: &'a mut String,
    pub server_open: &'a mut bool,
    pub username: &'a mut String,
    pub password: &'a mut String,
    pub email: &'a mut String,
    pub coupon_reg: &'a mut String,
    pub recovery_in: &'a mut String,
    pub show_pw: &'a mut bool,
    pub auth_busy: bool,
    pub auth_feedback: Option<(&'a str, bool)>,
    pub recovery_banner: Option<&'a str>,
    pub recovery_copied: bool,
    pub mobile_copied: bool,
    pub coupon_input: &'a mut String,
    pub coupon_busy: bool,
    pub coupon_feedback: Option<(&'a str, bool)>,
    pub pw_cur: &'a mut String,
    pub pw_new: &'a mut String,
    pub pw_revoke_others: &'a mut bool,
    pub pw_busy: bool,
    pub warp_busy: bool,
}

fn fmt_acct_bytes(n: u64) -> String {
    if n == 0 {
        return "0 GB".into();
    }
    let gb = n as f64 / 1_073_741_824.0;
    if gb < 0.01 {
        format!("{:.1} MB", n as f64 / 1_048_576.0)
    } else if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

fn fmt_acct_expiry(expire: u64, t: &Strings) -> String {
    if expire == 0 {
        return t.no_expiry.to_string();
    }
    let now_s = chrono::Utc::now().timestamp().max(0) as u64;
    if expire < now_s {
        return t.expired.to_string();
    }
    chrono::DateTime::from_timestamp(expire as i64, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%d.%m.%Y")
                .to_string()
        })
        .unwrap_or_else(|| t.no_expiry.to_string())
}

fn initials_of(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|s| !s.is_empty()).collect();
    if parts.len() >= 2 {
        let a = parts[0].chars().next().unwrap_or('A');
        let b = parts[1].chars().next().unwrap_or(' ');
        format!("{a}{b}").to_uppercase()
    } else if let Some(first) = parts.first() {
        first.chars().take(2).collect::<String>().to_uppercase()
    } else {
        "A".into()
    }
}

/// Full-page Account view: Architectural Sign In / Register / Recover stage when signed out,
/// and Identity Passport + Coupon + Hairline Sessions + Mobile Bridge + Security when signed in.
pub fn draw_account_page(
    ui: &mut Ui,
    width: f32,
    height: f32,
    state: AccountViewState<'_>,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<PageAction>,
) {
    let full_w = (width - 14.0).max(260.0);
    let section = if state.auth.is_some() {
        let labels = if state.english {
            ["Overview", "Devices", "Mobile", "Password"]
        } else {
            ["Genel bakış", "Cihazlar", "Mobil", "Şifre"]
        };
        page_tabs(
            ui,
            full_w,
            t.nav_account,
            &labels,
            Id::new("account_section"),
            pal,
        )
    } else {
        0
    };
    let available = height - if state.auth.is_some() { 98. } else { 0. };
    egui::ScrollArea::vertical()
        .id_salt(("page_account_scroll", state.auth.is_some(), section))
        .max_height(available.max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);

            // One-time Recovery Code Banner (shown right after Register or Recover)
            if let Some(code) = state.recovery_banner {
                let banner_resp = egui::Frame::NONE
                    .fill(blend_tint(
                        pal.card_bg,
                        pal.warn,
                        if pal.light > 0.5 { 0.10 } else { 0.12 },
                    ))
                    .stroke(st(1.0, pal.warn_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 16,
                        top: 14,
                        bottom: 14,
                    })
                    .show(ui, |ui| {
                        let iw = (full_w - 34.0).max(160.0);
                        ui.set_width(iw);
                        ui.label(
                            RichText::new(t.auth_rec_banner_title)
                                .font(font_semi(13.0))
                                .color(pal.warn),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t.auth_rec_banner_desc)
                                .font(font_reg(12.2))
                                .color(pal.sub),
                        );
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            egui::Frame::NONE
                                .fill(pal.well)
                                .stroke(st(1.0, pal.warn_border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(code).font(font_mono(13.4)).color(pal.warn),
                                    );
                                });
                            let cp_lbl = if state.recovery_copied {
                                t.copied
                            } else {
                                t.copy_uri
                            };
                            if pill_btn(ui, cp_lbl, pal.accent, pal.on_accent, None).clicked() {
                                actions.push(PageAction::AccountCopyRecovery);
                            }
                            if pill_btn(
                                ui,
                                t.auth_rec_saved,
                                pal.well,
                                pal.text,
                                Some(pal.border_strong),
                            )
                            .clicked()
                            {
                                actions.push(PageAction::AccountDismissRecovery);
                            }
                        });
                    });
                let br = banner_resp.response.rect;
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        Pos2::new(br.left() + 4.0, br.top() + 8.0),
                        Pos2::new(br.left() + 7.0, br.bottom() - 8.0),
                    ),
                    CornerRadius::same(2),
                    pal.warn,
                );
                ui.add_space(12.0);
            }

            // Inline Feedback Banner (success / error)
            if let Some((msg, ok)) = state.auth_feedback {
                let (bg, bd, fg) = if ok {
                    (
                        with_alpha(pal.ok, if pal.light > 0.5 { 24 } else { 20 }),
                        with_alpha(pal.ok, 100),
                        pal.ok,
                    )
                } else {
                    (pal.err_bg, pal.err_border, pal.err)
                };
                let fb_resp = egui::Frame::NONE
                    .fill(bg)
                    .stroke(st(1.0, bd))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 14,
                        top: 9,
                        bottom: 9,
                    })
                    .show(ui, |ui| {
                        ui.set_width((full_w - 30.0).max(160.0));
                        ui.label(RichText::new(msg).font(font_semi(11.6)).color(fg));
                    });
                let fr = fb_resp.response.rect;
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        Pos2::new(fr.left() + 4.0, fr.top() + 6.0),
                        Pos2::new(fr.left() + 6.8, fr.bottom() - 6.0),
                    ),
                    CornerRadius::same(2),
                    fg,
                );
                ui.add_space(12.0);
            }

            // A panoramic illustration and a separate, keyboard-friendly form.
            let Some(auth) = state.auth else {
                let auth_w = (full_w * 0.60).clamp(376., 470.);
                let art_w = full_w - auth_w - 16.;
                let panel_h = (height - 16.).clamp(410., 660.);
                ui.add_space(((height - panel_h) * 0.5).max(0.));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.;
                    let (art, _) =
                        ui.allocate_exact_size(Vec2::new(art_w, panel_h), Sense::hover());
                    let p = ui.painter();
                    crate::scenes::landscape(p, art, state.tide_time, pal.light > 0.5);
                    let origin = art.left_bottom() + Vec2::new(18., -110.);
                    p.text(
                        origin,
                        egui::Align2::LEFT_TOP,
                        "Aether",
                        font_semi(27.),
                        Color32::WHITE,
                    );
                    let caption = p.layout(
                        t.account_subtitle.into(),
                        font_reg(12.),
                        Color32::from_rgb(211, 222, 252),
                        art.width() - 34.,
                    );
                    p.galley(origin + Vec2::new(0., 38.), caption, Color32::WHITE);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        ui.set_width(auth_w);
                        if *state.auth_tab == AuthTab::Login && !*state.server_open {
                            ui.add_space(((panel_h - 386.) * 0.5).max(0.));
                        }
                        let inner_w = (auth_w - 42.0).max(200.0);
                        let resp = egui::Frame::NONE
                            .fill(pal.card_bg)
                            .stroke(st(1.0, pal.border_strong))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(egui::Margin::symmetric(20, 20))
                            .show(ui, |ui| {
                                ui.set_width(inner_w);

                                let heading = match *state.auth_tab {
                                    AuthTab::Login => {
                                        if state.english {
                                            "Welcome back"
                                        } else {
                                            "Tekrar hoş geldin"
                                        }
                                    }
                                    AuthTab::Register => t.auth_tab_register,
                                    AuthTab::Recover => t.auth_tab_recover,
                                };
                                ui.label(
                                    RichText::new(heading).font(font_semi(23.)).color(pal.text),
                                );
                                ui.add_space(12.);

                                let cur_key = match *state.auth_tab {
                                    AuthTab::Login => "login",
                                    AuthTab::Register => "register",
                                    AuthTab::Recover => "recover",
                                };
                                if let Some(next_key) = draw_equal_seg_bar(
                                    ui,
                                    inner_w,
                                    Id::new("auth_mode_tabs"),
                                    &[
                                        ("login", t.auth_tab_login),
                                        ("register", t.auth_tab_register),
                                        ("recover", t.auth_tab_recover),
                                    ],
                                    cur_key,
                                    pal,
                                ) {
                                    *state.auth_tab = match next_key {
                                        "register" => AuthTab::Register,
                                        "recover" => AuthTab::Recover,
                                        _ => AuthTab::Login,
                                    };
                                    if next_key == "register" && state.auth_config.is_none() {
                                        actions.push(PageAction::AccountFetchConfig);
                                    }
                                }

                                ui.add_space(16.0);

                                // Registration policy hint on Register tab
                                if *state.auth_tab == AuthTab::Register {
                                    let mode = state
                                        .auth_config
                                        .map(|c| c.registration_mode.as_str())
                                        .unwrap_or("invite");
                                    let (note_txt, note_col) = match mode {
                                        "closed" => (t.auth_mode_closed.to_string(), pal.err),
                                        "open" => {
                                            if let Some(tp) = state
                                                .auth_config
                                                .and_then(|c| c.trial_plan.as_ref())
                                            {
                                                let q = if tp.quota_gb > 0 {
                                                    format!("{} GB", tp.quota_gb)
                                                } else {
                                                    t.unlimited.to_string()
                                                };
                                                (
                                                    format!(
                                                        "{} ({} · {q})",
                                                        t.auth_mode_open, tp.name
                                                    ),
                                                    pal.ok,
                                                )
                                            } else {
                                                (t.auth_mode_open.to_string(), pal.ok)
                                            }
                                        }
                                        _ => (t.auth_mode_invite.to_string(), pal.warn),
                                    };
                                    let nresp = egui::Frame::NONE
                                        .fill(pal.well)
                                        .stroke(st(1.0, pal.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin {
                                            left: 14,
                                            right: 11,
                                            top: 8,
                                            bottom: 8,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width((inner_w - 25.0).max(120.0));
                                            ui.label(
                                                RichText::new(note_txt)
                                                    .font(font_reg(11.2))
                                                    .color(note_col),
                                            );
                                        });
                                    let nr = nresp.response.rect;
                                    ui.painter().rect_filled(
                                        Rect::from_min_max(
                                            Pos2::new(nr.left() + 4.0, nr.top() + 5.0),
                                            Pos2::new(nr.left() + 6.5, nr.bottom() - 5.0),
                                        ),
                                        CornerRadius::same(2),
                                        note_col,
                                    );
                                    ui.add_space(12.0);
                                }

                                // Activation Coupon input (Register tab unless closed)
                                let reg_closed = *state.auth_tab == AuthTab::Register
                                    && state
                                        .auth_config
                                        .map(|c| c.registration_mode == "closed")
                                        .unwrap_or(false);
                                if *state.auth_tab == AuthTab::Register && !reg_closed {
                                    ui.label(
                                        RichText::new(t.auth_coupon_lbl)
                                            .font(font_semi(11.5))
                                            .color(pal.sub),
                                    );
                                    ui.add_space(5.0);
                                    styled_input(
                                        ui,
                                        Id::new("auth_coupon_in"),
                                        state.coupon_reg,
                                        inner_w,
                                        "AETH-XXXX-XXXX",
                                        true,
                                        false,
                                        pal,
                                    );
                                    ui.add_space(12.0);
                                }

                                // Username field
                                ui.label(
                                    RichText::new(t.auth_username_lbl)
                                        .font(font_semi(11.5))
                                        .color(pal.sub),
                                );
                                ui.add_space(5.0);
                                styled_input(
                                    ui,
                                    Id::new("auth_username_in"),
                                    state.username,
                                    inner_w,
                                    "kullanici_adi",
                                    true,
                                    false,
                                    pal,
                                );
                                ui.add_space(12.0);

                                // Recovery Code field (Recover tab only)
                                if *state.auth_tab == AuthTab::Recover {
                                    ui.label(
                                        RichText::new(t.auth_recovery_code_lbl)
                                            .font(font_semi(11.5))
                                            .color(pal.sub),
                                    );
                                    ui.add_space(5.0);
                                    styled_input(
                                        ui,
                                        Id::new("auth_recovery_in"),
                                        state.recovery_in,
                                        inner_w,
                                        "REC-XXXX-XXXX-XXXX",
                                        true,
                                        false,
                                        pal,
                                    );
                                    ui.add_space(12.0);
                                }

                                // Password field + Show/Hide toggle
                                let pw_lbl = if *state.auth_tab == AuthTab::Recover {
                                    t.auth_new_password_lbl
                                } else {
                                    t.auth_password_lbl
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(pw_lbl).font(font_semi(11.5)).color(pal.sub),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let eye_lbl = if *state.show_pw {
                                            t.auth_hide_pw
                                        } else {
                                            t.auth_show_pw
                                        };
                                        if ghost_btn(
                                            ui,
                                            eye_lbl,
                                            pal.muted,
                                            pal.accent,
                                            pal.well_hover,
                                        )
                                        .clicked()
                                        {
                                            *state.show_pw = !*state.show_pw;
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                let pw_resp = styled_input(
                                    ui,
                                    Id::new("auth_password_in"),
                                    state.password,
                                    inner_w,
                                    "••••••••",
                                    false,
                                    !*state.show_pw,
                                    pal,
                                );
                                let enter_hit =
                                    pw_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

                                // Optional Email on Register tab
                                if *state.auth_tab == AuthTab::Register && !reg_closed {
                                    ui.add_space(12.0);
                                    ui.label(
                                        RichText::new(t.auth_email_lbl)
                                            .font(font_semi(11.5))
                                            .color(pal.sub),
                                    );
                                    ui.add_space(5.0);
                                    styled_input(
                                        ui,
                                        Id::new("auth_email_in"),
                                        state.email,
                                        inner_w,
                                        "ornek@mail.com",
                                        false,
                                        false,
                                        pal,
                                    );
                                }

                                ui.add_space(16.0);

                                // Full-width primary submit CTA
                                let submit_lbl = if state.auth_busy {
                                    t.auth_busy
                                } else {
                                    match *state.auth_tab {
                                        AuthTab::Login => t.auth_login_btn,
                                        AuthTab::Register => t.auth_register_btn,
                                        AuthTab::Recover => t.auth_recover_btn,
                                    }
                                };
                                let can_submit = !state.auth_busy && !reg_closed;
                                let clicked =
                                    primary_btn(ui, submit_lbl, Some(inner_w), can_submit, pal)
                                        .clicked();

                                if (clicked || enter_hit) && can_submit {
                                    match *state.auth_tab {
                                        AuthTab::Login => actions.push(PageAction::AccountLogin),
                                        AuthTab::Register => {
                                            actions.push(PageAction::AccountRegister)
                                        }
                                        AuthTab::Recover => {
                                            actions.push(PageAction::AccountRecover)
                                        }
                                    }
                                }

                                ui.add_space(10.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(inner_w, 26.),
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        if ghost_btn(
                                            ui,
                                            t.auth_server_toggle,
                                            pal.muted,
                                            pal.text,
                                            pal.well_hover,
                                        )
                                        .clicked()
                                        {
                                            *state.server_open = !*state.server_open;
                                        }
                                    },
                                );

                                if *state.server_open {
                                    card_divider(ui, inner_w, pal);
                                    ui.label(
                                        RichText::new(t.auth_server_lbl)
                                            .font(font_semi(11.0))
                                            .color(pal.muted),
                                    );
                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        let te_w = (inner_w - 86.0).max(120.0);
                                        styled_input(
                                            ui,
                                            Id::new("auth_server_in"),
                                            state.server,
                                            te_w,
                                            "server.example.com",
                                            true,
                                            false,
                                            pal,
                                        );
                                        if pill_btn(
                                            ui,
                                            t.refresh_sub_btn,
                                            pal.well,
                                            pal.text,
                                            Some(pal.border_strong),
                                        )
                                        .clicked()
                                        {
                                            actions.push(PageAction::AccountFetchConfig);
                                        }
                                    });
                                }
                            });
                        paint_top_specular(
                            ui.painter(),
                            resp.response.rect,
                            16.0,
                            with_alpha(Color32::WHITE, if pal.light > 0.5 { 160 } else { 20 }),
                        );
                    });
                });
                return;
            };

            if section != 0 && (section != 1 || state.sessions.len() < 4) {
                let (r, _) = ui.allocate_exact_size(Vec2::new(full_w, 158.), Sense::hover());
                crate::scenes::account_art(ui.painter(), r, section, pal);
                ui.add_space(12.);
            }
            if section == 0 {
                let inner_w = (full_w - 36.0).max(200.0);
                let resp = egui::Frame::NONE
                    .fill(pal.card_bg)
                    .stroke(st(1.0, pal.border_strong))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(18, 18))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);

                        // Top Identity Row
                        ui.horizontal(|ui| {
                            let display_name = if !auth.name.trim().is_empty() {
                                auth.name.as_str()
                            } else {
                                auth.username.as_str()
                            };

                            // Monogram Avatar Circle
                            let (av_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                            {
                                let p = ui.painter();
                                p.circle_filled(av_rect.center(), 20.0, pal.well);
                                p.circle_stroke(av_rect.center(), 20.0, st(1.0, pal.border_strong));
                                p.text(
                                    av_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    initials_of(display_name),
                                    font_semi(14.0),
                                    pal.accent,
                                );
                            }
                            ui.add_space(6.0);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    ui.label(
                                        RichText::new(display_name)
                                            .font(font_semi(16.5))
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(format!("@{}", auth.username))
                                            .font(font_mono(11.6))
                                            .color(pal.muted),
                                    );
                                    if let Some(info) = state.sub_info {
                                        if !info.plan.trim().is_empty() {
                                            meta_badge_pill(
                                                ui,
                                                info.plan.trim(),
                                                None,
                                                with_alpha(pal.accent, 22),
                                                with_alpha(pal.accent, 88),
                                                pal.accent,
                                            );
                                        }
                                        let (st_lbl, st_col) =
                                            match info.status.to_ascii_lowercase().as_str() {
                                                "akk" => (t.acct_status_akk, pal.warn),
                                                "quota" => (t.acct_status_quota, pal.err),
                                                "expired" => (t.acct_status_expired, pal.err),
                                                "suspended" => (t.acct_status_suspended, pal.err),
                                                _ => (t.acct_status_active, pal.ok),
                                            };
                                        meta_badge_pill(
                                            ui,
                                            st_lbl,
                                            Some(st_col),
                                            with_alpha(st_col, 20),
                                            with_alpha(st_col, 80),
                                            st_col,
                                        );
                                    }
                                });
                                let server_line = if !auth.email.trim().is_empty() {
                                    format!("{}  ·  {}", auth.server, auth.email)
                                } else {
                                    auth.server.clone()
                                };
                                ui.label(
                                    RichText::new(server_line)
                                        .font(font_mono(10.5))
                                        .color(pal.muted),
                                );
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if pill_btn(
                                    ui,
                                    t.acct_sign_out,
                                    pal.err_bg,
                                    pal.err,
                                    Some(pal.err_border),
                                )
                                .clicked()
                                    && !state.auth_busy
                                {
                                    actions.push(PageAction::AccountLogout);
                                }
                                if pill_btn(
                                    ui,
                                    if state.auth_busy {
                                        t.fetching
                                    } else {
                                        t.refresh_sub_btn
                                    },
                                    pal.well,
                                    pal.text,
                                    Some(pal.border_strong),
                                )
                                .clicked()
                                    && !state.auth_busy
                                {
                                    actions.push(PageAction::AccountRefreshMe);
                                }
                            });
                        });

                        if let Some(info) = state.sub_info {
                            ui.add_space(16.0);
                            let used = info.upload.saturating_add(info.download);
                            let total = info.total;
                            let pct = if total > 0 {
                                (used as f64 / total as f64).clamp(0.0, 1.0) as f32
                            } else {
                                0.0
                            };
                            let quota_str = if total > 0 {
                                format!("{} / {}", fmt_acct_bytes(used), fmt_acct_bytes(total),)
                            } else {
                                format!("{} / {}", fmt_acct_bytes(used), t.unlimited)
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&quota_str)
                                        .font(font_light(17.5))
                                        .color(pal.text),
                                );
                                if total > 0 {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!("{:.0}%", pct * 100.0))
                                            .font(font_mono(11.0))
                                            .color(if pct >= 0.90 {
                                                pal.err
                                            } else if pct >= 0.75 {
                                                pal.warn
                                            } else {
                                                pal.accent
                                            }),
                                    );
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let reset_txt =
                                        match info.quota_reset.to_ascii_lowercase().as_str() {
                                            "daily" => Some(t.pkg_reset_daily),
                                            "monthly" => Some(t.pkg_reset_monthly),
                                            _ => None,
                                        };
                                    if let Some(rt) = reset_txt {
                                        ui.label(
                                            RichText::new(rt).font(font_reg(12.0)).color(pal.muted),
                                        );
                                    }
                                });
                            });
                            if total > 0 {
                                ui.add_space(7.0);
                                let (tr, _) =
                                    ui.allocate_exact_size(Vec2::new(inner_w, 6.0), Sense::hover());
                                ui.painter()
                                    .rect_filled(tr, CornerRadius::same(3), pal.well);
                                ui.painter().rect_stroke(
                                    tr,
                                    CornerRadius::same(3),
                                    st(1.0, pal.border),
                                    StrokeKind::Inside,
                                );
                                let fill_col = if pct >= 0.90 {
                                    pal.err
                                } else if pct >= 0.75 {
                                    pal.warn
                                } else {
                                    pal.accent
                                };
                                let fr = Rect::from_min_size(
                                    tr.min,
                                    Vec2::new((tr.width() * pct).max(6.0), 6.0),
                                );
                                ui.painter()
                                    .rect_filled(fr, CornerRadius::same(3), fill_col);
                            }

                            // Hairline-divided 3-metric bar (NO nested boxes)
                            card_divider(ui, inner_w, pal);
                            let speed_str = if info.speed_limit_mbps > 0 {
                                if info.status.eq_ignore_ascii_case("akk") {
                                    format!("{} · {} Mbps", t.pkg_akk, info.speed_limit_mbps)
                                } else {
                                    format!("{} Mbps", info.speed_limit_mbps)
                                }
                            } else {
                                t.pkg_speed_unlimited.to_string()
                            };
                            let speed_col = if info.speed_limit_mbps > 0 {
                                pal.warn
                            } else {
                                pal.ok
                            };
                            let exp_str = fmt_acct_expiry(info.expire, t);
                            let exp_col = if exp_str == t.expired {
                                pal.err
                            } else {
                                pal.text
                            };
                            let dev_str = if info.max_devices > 0 {
                                format!("{} / {}", info.devices_used, info.max_devices)
                            } else {
                                format!(
                                    "{} / ∞",
                                    info.devices_used.max(state.sessions.len() as u32)
                                )
                            };
                            let dev_col =
                                if info.max_devices > 0 && info.devices_used >= info.max_devices {
                                    pal.err
                                } else {
                                    pal.text
                                };

                            let (strip_r, _) =
                                ui.allocate_exact_size(Vec2::new(inner_w, 40.0), Sense::hover());
                            let p = ui.painter();
                            let col_w = inner_w / 3.0;
                            let items = [
                                (t.pkg_speed, speed_str.as_str(), speed_col),
                                (t.pkg_expiry, exp_str.as_str(), exp_col),
                                (t.pkg_devices_unit, dev_str.as_str(), dev_col),
                            ];
                            for (i, (k, v, vc)) in items.iter().enumerate() {
                                let x = strip_r.left() + i as f32 * col_w;
                                if i > 0 {
                                    p.line_segment(
                                        [
                                            Pos2::new(x - 8.0, strip_r.top() + 3.0),
                                            Pos2::new(x - 8.0, strip_r.bottom() - 3.0),
                                        ],
                                        st(1.0, pal.border),
                                    );
                                }
                                let tx = if i > 0 { x + 4.0 } else { x };
                                let mw = (col_w - 16.0).max(50.0);
                                let kg = layout_single_line_ellipsis(
                                    p,
                                    k,
                                    font_reg(10.8),
                                    pal.muted,
                                    mw,
                                );
                                p.galley(Pos2::new(tx, strip_r.top() + 2.0), kg, pal.muted);
                                let vg =
                                    layout_single_line_ellipsis(p, v, font_mono(13.2), *vc, mw);
                                p.galley(Pos2::new(tx, strip_r.top() + 20.0), vg, *vc);
                            }
                        }
                    });
                paint_top_specular(
                    ui.painter(),
                    resp.response.rect,
                    16.0,
                    with_alpha(Color32::WHITE, if pal.light > 0.5 { 160 } else { 20 }),
                );

                ui.add_space(14.0);

                // 1b. Cloudflare WARP Per-Account Toggle Card
                {
                    let warp_avail = state
                        .sub_info
                        .map(|i| {
                            (!i.server_warp_mode.is_empty() && i.server_warp_mode != "off")
                                || (!i.warp_mode.is_empty() && i.warp_mode != "off")
                        })
                        .unwrap_or(false);
                    let mut warp_on = state.sub_info.map(|i| i.warp_enabled).unwrap_or(true);
                    let effective_on = warp_avail && warp_on;
                    settings_card(ui, full_w, "", pal, |ui, inner_w| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.warp_toggle_title)
                                    .font(font_semi(13.2))
                                    .color(pal.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (badge_txt, badge_col) = if state.warp_busy {
                                    (t.warp_pill_busy, pal.muted)
                                } else if !warp_avail {
                                    (t.warp_pill_off, pal.muted)
                                } else if effective_on {
                                    (t.warp_pill_on, pal.ok)
                                } else {
                                    (t.warp_pill_off, pal.warn)
                                };
                                meta_badge_pill(
                                    ui,
                                    badge_txt,
                                    Some(badge_col),
                                    with_alpha(badge_col, 20),
                                    with_alpha(badge_col, 80),
                                    badge_col,
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let desc = if !warp_avail {
                            t.warp_toggle_desc_unavail
                        } else if effective_on {
                            t.warp_toggle_desc_on
                        } else {
                            t.warp_toggle_desc_off
                        };
                        if warp_avail {
                            let prev = warp_on;
                            if settings_toggle_row(
                                ui,
                                inner_w,
                                Id::new("acct_warp_toggle"),
                                t.warp_toggle_lbl,
                                Some(desc),
                                &mut warp_on,
                                pal,
                            ) && !state.warp_busy
                                && warp_on != prev
                            {
                                actions.push(PageAction::AccountSetWarp(warp_on));
                            }
                        } else {
                            ui.label(RichText::new(desc).font(font_reg(12.0)).color(pal.muted));
                        }
                    });
                }

                ui.add_space(14.0);

                // 2. Coupon / Plan Upgrade Card
                settings_card(ui, full_w, t.acct_coupon_title, pal, |ui, inner_w| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let btn_lbl = if state.coupon_busy {
                            t.coupon_busy
                        } else {
                            t.coupon_btn
                        };
                        let btn_w = 104.0;
                        let te_w = (inner_w - btn_w - 8.0).max(120.0);
                        let resp = styled_input(
                            ui,
                            Id::new("acct_coupon_in"),
                            state.coupon_input,
                            te_w,
                            t.coupon_placeholder,
                            true,
                            false,
                            pal,
                        );
                        let hit = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        let clicked =
                            primary_btn(ui, btn_lbl, Some(btn_w), !state.coupon_busy, pal)
                                .clicked();
                        if (clicked || hit) && !state.coupon_busy {
                            actions.push(PageAction::AccountRedeemCoupon);
                        }
                    });
                    if let Some((msg, ok)) = state.coupon_feedback {
                        ui.add_space(6.0);
                        ui.label(RichText::new(msg).font(font_reg(11.2)).color(if ok {
                            pal.ok
                        } else {
                            pal.err
                        }));
                    }
                });
            } else if section == 1 {
                // 3. Active Devices & Sessions Card (Clean hairline-divided rows with vector device icons)
                settings_card(ui, full_w, "", pal, |ui, inner_w| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} ({})",
                                t.acct_sessions_title,
                                state.sessions.len()
                            ))
                            .font(font_semi(13.2))
                            .color(pal.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let has_others = state.sessions.iter().any(|s| !s.current);
                            if has_others
                                && pill_btn(
                                    ui,
                                    t.acct_logout_others,
                                    pal.err_bg,
                                    pal.err,
                                    Some(pal.err_border),
                                )
                                .clicked()
                                && !state.auth_busy
                            {
                                actions.push(PageAction::AccountLogoutOthers);
                            }
                        });
                    });
                    ui.add_space(10.0);
                    if state.sessions.is_empty() {
                        ui.label(
                            RichText::new(if state.english {
                                "No sessions to display."
                            } else {
                                "Görüntülenecek oturum yok."
                            })
                            .font(font_reg(12.2))
                            .color(pal.muted),
                        );
                    } else {
                        for (idx, ses) in state.sessions.iter().enumerate() {
                            if idx > 0 {
                                let (dr, _) =
                                    ui.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
                                ui.painter().line_segment(
                                    [dr.left_center(), dr.right_center()],
                                    st(1.0, pal.border),
                                );
                            }
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.set_width(inner_w);
                                // Vector device icon tile
                                let (ico_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                                {
                                    let p = ui.painter();
                                    let fill = if ses.current {
                                        with_alpha(pal.accent, 22)
                                    } else {
                                        pal.well
                                    };
                                    let bd = if ses.current {
                                        with_alpha(pal.accent, 95)
                                    } else {
                                        pal.border
                                    };
                                    p.rect_filled(ico_r, CornerRadius::same(8), fill);
                                    p.rect_stroke(
                                        ico_r,
                                        CornerRadius::same(8),
                                        st(1.0, bd),
                                        StrokeKind::Inside,
                                    );
                                    draw_device_icon(
                                        p,
                                        ico_r.center(),
                                        &ses.client,
                                        if ses.current { pal.accent } else { pal.sub },
                                    );
                                }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&ses.device_name)
                                                .font(font_semi(12.2))
                                                .color(pal.text),
                                        );
                                        if ses.current {
                                            meta_badge_pill(
                                                ui,
                                                t.acct_this_device,
                                                Some(pal.ok),
                                                with_alpha(pal.ok, 20),
                                                with_alpha(pal.ok, 80),
                                                pal.ok,
                                            );
                                        }
                                    });
                                    let stamp = ses
                                        .last_used_at
                                        .get(..16)
                                        .unwrap_or(&ses.last_used_at)
                                        .replace('T', " ");
                                    let sub = if ses.client.is_empty() {
                                        stamp
                                    } else {
                                        format!("{}  {stamp}", ses.client)
                                    };
                                    ui.label(
                                        RichText::new(sub).font(font_mono(10.3)).color(pal.muted),
                                    );
                                });
                                if !ses.current {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if pill_btn(
                                            ui,
                                            t.acct_kick_device,
                                            pal.err_bg,
                                            pal.err,
                                            Some(pal.err_border),
                                        )
                                        .clicked()
                                            && !state.auth_busy
                                        {
                                            actions.push(PageAction::AccountRevokeSession(
                                                ses.id.clone(),
                                            ));
                                        }
                                    });
                                }
                            });
                            ui.add_space(8.0);
                        }
                    }
                });
            } else if section == 2 {
                // 4. Mobile App Bridge Card (QR + Copy + Rotate)
                settings_card(ui, full_w, t.acct_mobile_title, pal, |ui, _inner_w| {
                    ui.label(
                        RichText::new(t.acct_mobile_desc)
                            .font(font_reg(12.2))
                            .color(pal.sub),
                    );
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let has_url = !auth.mobile_sub_url.trim().is_empty();
                        if pill_btn(
                            ui,
                            t.acct_mobile_qr,
                            if has_url { pal.accent } else { pal.well },
                            if has_url { pal.on_accent } else { pal.muted },
                            None,
                        )
                        .clicked()
                            && has_url
                        {
                            actions.push(PageAction::AccountShowMobileQr);
                        }
                        let cp_lbl = if state.mobile_copied {
                            t.copied
                        } else {
                            t.acct_mobile_copy
                        };
                        if pill_btn(
                            ui,
                            cp_lbl,
                            pal.well,
                            if has_url { pal.text } else { pal.muted },
                            Some(pal.border_strong),
                        )
                        .clicked()
                            && has_url
                        {
                            actions.push(PageAction::AccountCopyMobileLink);
                        }
                        if pill_btn(
                            ui,
                            t.acct_mobile_rotate,
                            pal.well,
                            pal.warn,
                            Some(pal.warn_border),
                        )
                        .clicked()
                            && !state.auth_busy
                        {
                            actions.push(PageAction::AccountRotateMobile);
                        }
                    });
                });
            } else {
                // 5. Change Password Card
                settings_card(ui, full_w, t.acct_pw_title, pal, |ui, inner_w| {
                    let half_w = ((inner_w - 12.0) * 0.5).max(120.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(t.auth_cur_password_lbl)
                                    .font(font_semi(11.2))
                                    .color(pal.sub),
                            );
                            ui.add_space(5.0);
                            styled_input(
                                ui,
                                Id::new("acct_pw_cur_in"),
                                state.pw_cur,
                                half_w,
                                "••••••••",
                                false,
                                true,
                                pal,
                            );
                        });
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(t.auth_new_password_lbl)
                                    .font(font_semi(11.2))
                                    .color(pal.sub),
                            );
                            ui.add_space(5.0);
                            styled_input(
                                ui,
                                Id::new("acct_pw_new_in"),
                                state.pw_new,
                                half_w,
                                "••••••••",
                                false,
                                true,
                                pal,
                            );
                        });
                    });
                    ui.add_space(12.0);
                    settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("acct_pw_revoke_others"),
                        t.acct_pw_revoke_others,
                        None,
                        state.pw_revoke_others,
                        pal,
                    );
                    ui.add_space(12.0);
                    let pw_lbl = if state.pw_busy {
                        t.auth_busy
                    } else {
                        t.acct_pw_submit
                    };
                    if pill_btn(
                        ui,
                        pw_lbl,
                        pal.well,
                        if state.pw_busy { pal.muted } else { pal.text },
                        Some(pal.border_strong),
                    )
                    .clicked()
                        && !state.pw_busy
                    {
                        actions.push(PageAction::AccountChangePassword);
                    }
                });
            }
            ui.add_space(20.0);
        });
}

/// Full-page categorized Settings view: General & Appearance, Tunnel & Network,
/// Routing & Split Tunneling, DNS & Privacy, and Updates & Recovery.
pub fn draw_settings_page(
    ui: &mut Ui,
    width: f32,
    height: f32,
    state: SettingsViewState<'_>,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<PageAction>,
) {
    let card_w = (width - 14.).max(240.);
    let mut dirty = false;
    let labels = if state.locale == "en" {
        ["General", "Tunnel", "Routing", "DNS", "Updates", "Recovery"]
    } else {
        [
            "Genel",
            "Tünel",
            "Yönlendirme",
            "DNS",
            "Güncelleme",
            "Onarım",
        ]
    };
    let section = page_tabs(
        ui,
        card_w,
        t.nav_settings,
        &labels,
        Id::new("settings_section"),
        pal,
    );

    // Live Reconnect Action Bar when user modified settings during an active VPN tunnel
    if state.running && state.settings_dirty_while_running {
        egui::Frame::NONE
            .fill(blend_tint(
                pal.card_bg,
                pal.accent,
                if pal.light > 0.5 { 0.08 } else { 0.14 },
            ))
            .stroke(st(
                1.0,
                with_alpha(pal.accent, if pal.light > 0.5 { 115 } else { 110 }),
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(14, 9))
            .show(ui, |ui| {
                ui.set_width((card_w - 28.0).max(160.0));
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_btn(ui, t.reconnect_now_btn, pal.accent, pal.on_accent, None)
                            .clicked()
                        {
                            actions.push(PageAction::ReconnectNow);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                            ui.label(
                                RichText::new(t.settings_apply_note)
                                    .font(font_reg(11.5))
                                    .color(pal.text),
                            );
                        });
                    });
                });
            });
        ui.add_space(10.0);
    }

    let scroll_h = (height
        - 96.
        - if state.running && state.settings_dirty_while_running {
            62.
        } else {
            0.
        })
    .max(120.);
    egui::ScrollArea::vertical()
        .id_salt(("page_settings_scroll", section))
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);

            if section == 4 || section == 5 {
                let (r, _) = ui.allocate_exact_size(Vec2::new(card_w, 118.), Sense::hover());
                crate::scenes::emblem(ui.painter(), r, pal, section == 4);
                ui.add_space(12.);
            }
            if section == 0 {
                settings_card(ui, card_w, t.sec_general, pal, |ui, inner_w| {
                    // Language row
                    settings_row_lr(ui, inner_w, t.lang_label, None, pal, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if seg_btn(ui, "EN", state.locale == "en", pal).clicked()
                            && state.locale != "en"
                        {
                            actions.push(PageAction::SetLocale("en".into()));
                        }
                        if seg_btn(ui, "TR", state.locale != "en", pal).clicked()
                            && state.locale == "en"
                        {
                            actions.push(PageAction::SetLocale("tr".into()));
                        }
                    });

                    card_divider(ui, inner_w, pal);

                    let system = if state.locale == "en" {
                        "System"
                    } else {
                        "Sistem"
                    };
                    let themes = [
                        ("dark", t.theme_dark),
                        ("system", system),
                        ("light", t.theme_light),
                    ];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.;
                        for (mode, label) in themes {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new((inner_w - 20.) / 3., 92.),
                                Sense::click(),
                            );
                            let active = state.theme == mode;
                            crate::scenes::theme_preview(
                                ui.painter(),
                                r,
                                pal,
                                mode,
                                label,
                                active,
                                resp.hovered(),
                            );
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !active {
                                actions.push(PageAction::SetTheme(mode.into()));
                            }
                        }
                    });
                    card_divider(ui, inner_w, pal);

                    // Accent color swatches
                    settings_row_lr(ui, inner_w, t.accent_label, None, pal, |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (idx, mid) in MOOD_IDS.iter().enumerate().rev() {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            let resp = resp.on_hover_text(t.mood_names[idx]);
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let active = state.mood == *mid;
                            let md = mood_def(mid);
                            let p = ui.painter();
                            if active {
                                p.circle_stroke(
                                    r.center(),
                                    9.5,
                                    st(1.6, with_alpha(pal.text, 220)),
                                );
                            } else if resp.hovered() {
                                p.circle_stroke(
                                    r.center(),
                                    9.2,
                                    st(1.1, with_alpha(pal.text, 110)),
                                );
                            }
                            draw_gradient_circle(
                                p,
                                r.center(),
                                6.5,
                                rgb_to_color32(md.c1, 255),
                                rgb_to_color32(md.c2, 255),
                            );
                            if resp.clicked() && !active {
                                actions.push(PageAction::SetMood((*mid).to_string()));
                            }
                        }
                    });

                    card_divider(ui, inner_w, pal);

                    let tr = state.locale == "tr";
                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_reduce_motion"),
                        if tr {
                            "Hareketi azalt"
                        } else {
                            "Reduce motion"
                        },
                        Some(if tr {
                            "Sürekli dalgaları ve canlı arka planı durdurur"
                        } else {
                            "Pause continuous waves and the animated background"
                        }),
                        &mut state.settings.reduce_motion,
                        pal,
                    ) {
                        dirty = true;
                    }
                    ui.add_space(9.0);

                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_ambient_bg"),
                        t.ambient_bg_label,
                        Some(t.ambient_bg_desc),
                        &mut state.settings.ambient_bg,
                        pal,
                    ) {
                        dirty = true;
                    }

                    card_divider(ui, inner_w, pal);

                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_autostart"),
                        t.autostart_label,
                        None,
                        &mut state.settings.autostart,
                        pal,
                    ) {
                        dirty = true;
                    }
                    ui.add_space(9.0);
                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_autoconnect"),
                        t.autoconnect_label,
                        None,
                        &mut state.settings.auto_connect,
                        pal,
                    ) {
                        dirty = true;
                    }

                    card_divider(ui, inner_w, pal);

                    // Auto-refresh subscription interval
                    settings_row_lr(ui, inner_w, t.sub_refresh_label, None, pal, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for &(hrs, lbl) in &[
                            (24u16, "24h"),
                            (12u16, "12h"),
                            (6u16, "6h"),
                            (0u16, t.sub_refresh_off),
                        ] {
                            let active = state.settings.sub_refresh_hours == hrs;
                            if seg_btn(ui, lbl, active, pal).clicked() && !active {
                                state.settings.sub_refresh_hours = hrs;
                                dirty = true;
                            }
                        }
                    });
                });
            } else if section == 1 {
                settings_card(ui, card_w, t.sec_tunnel, pal, |ui, inner_w| {
                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_autoreconnect"),
                        t.autoreconnect_label,
                        None,
                        &mut state.settings.auto_reconnect,
                        pal,
                    ) {
                        dirty = true;
                    }

                    ui.add_space(9.0);

                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_kill_switch"),
                        t.kill_switch_label,
                        Some(t.kill_switch_desc),
                        &mut state.settings.kill_switch,
                        pal,
                    ) {
                        dirty = true;
                    }

                    card_divider(ui, inner_w, pal);

                    settings_row_lr(ui, inner_w, t.mtu_label, None, pal, |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for &mtu in &[1500u16, 1400u16, 1280u16] {
                            let active = state.settings.tun_mtu == mtu;
                            let lbl = mtu.to_string();
                            if seg_btn(ui, &lbl, active, pal).clicked() && !active {
                                state.settings.tun_mtu = mtu;
                                dirty = true;
                            }
                        }
                    });

                    card_divider(ui, inner_w, pal);

                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_allow_lan"),
                        t.allow_lan_label,
                        Some(t.allow_lan_desc),
                        &mut state.settings.allow_lan,
                        pal,
                    ) {
                        dirty = true;
                    }

                    ui.add_space(9.0);

                    // Local Proxy Port row
                    settings_row_lr(ui, inner_w, t.local_port_label, None, pal, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if pill_btn(
                            ui,
                            t.apply_btn,
                            blend_tint(
                                pal.well_hover,
                                pal.accent,
                                if pal.light > 0.5 { 0.14 } else { 0.18 },
                            ),
                            pal.text,
                            Some(with_alpha(
                                pal.accent,
                                if pal.light > 0.5 { 115 } else { 105 },
                            )),
                        )
                        .clicked()
                        {
                            if let Ok(p) = state.port_input.trim().parse::<u16>() {
                                if p >= 1024 {
                                    state.settings.local_port = p;
                                    dirty = true;
                                } else {
                                    *state.port_input = LOCAL_PORT.to_string();
                                }
                            } else {
                                *state.port_input = state.settings.local_port.to_string();
                            }
                        }
                        let te = ui.add(
                            TextEdit::singleline(state.port_input)
                                .desired_width(74.0)
                                .font(font_mono(11.2)),
                        );
                        if te.lost_focus()
                            || (te.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            if let Ok(p) = state.port_input.trim().parse::<u16>() {
                                if p >= 1024 {
                                    if p != state.settings.local_port {
                                        state.settings.local_port = p;
                                        dirty = true;
                                    }
                                } else {
                                    *state.port_input = state.settings.local_port.to_string();
                                }
                            } else {
                                *state.port_input = state.settings.local_port.to_string();
                            }
                        }
                    });

                    if state.can_install_tun_service && !state.tun_passwordless {
                        card_divider(ui, inner_w, pal);
                        let lbl = if state.installing_tun {
                            t.setup_tun_busy
                        } else {
                            t.setup_tun
                        };
                        if pill_btn(ui, lbl, pal.well_hover, pal.text, Some(pal.border_strong))
                            .clicked()
                            && !state.installing_tun
                        {
                            actions.push(PageAction::InstallTun);
                        }
                    }
                });
            } else if section == 2 {
                settings_card(ui, card_w, t.sec_routing, pal, |ui, inner_w| {
                    let modes: [(&str, &str); 3] = [
                        ("global", t.route_global),
                        ("smart_tr", t.route_smart_tr),
                        ("bypass", t.route_bypass),
                    ];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        for (key, label) in modes {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new((inner_w - 16.) / 3., 95.),
                                Sense::click(),
                            );
                            let active = state.settings.routing_mode == key;
                            let ink = if active {
                                pal.accent
                            } else if resp.hovered() {
                                pal.text
                            } else {
                                pal.sub
                            };
                            let p = ui.painter();
                            p.rect_filled(
                                r,
                                12.,
                                if active {
                                    with_alpha(ink, 22)
                                } else {
                                    pal.well
                                },
                            );
                            p.rect_stroke(
                                r,
                                12.,
                                st(1., if active { ink } else { pal.border }),
                                StrokeKind::Inside,
                            );
                            crate::scenes::route(p, r.translate(Vec2::new(0., -13.)), key, ink);
                            p.text(
                                r.center_bottom() - Vec2::new(0., 19.),
                                egui::Align2::CENTER_CENTER,
                                label,
                                font_semi(12.5),
                                ink,
                            );
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !active {
                                state.settings.routing_mode = key.to_string();
                                dirty = true;
                            }
                        }
                    });
                    ui.add_space(7.0);
                    let hint = match state.settings.routing_mode.as_str() {
                        "smart_tr" => t.route_hint_smart_tr,
                        "bypass" => t.route_hint_bypass,
                        _ => t.route_hint_global,
                    };
                    ui.label(RichText::new(hint).font(font_reg(11.2)).color(pal.sub));

                    if state.settings.routing_mode == "bypass"
                        || state.settings.routing_mode == "smart_tr"
                    {
                        ui.add_space(9.0);
                        ui.label(
                            RichText::new(t.bypass_label)
                                .font(font_semi(10.8))
                                .color(pal.muted),
                        );
                        ui.add_space(4.0);
                        let te = ui.add(
                            TextEdit::multiline(&mut state.settings.bypass_domains)
                                .desired_rows(2)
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
                                    Some(with_alpha(
                                        pal.accent,
                                        if pal.light > 0.5 { 115 } else { 105 },
                                    )),
                                )
                                .clicked()
                                {
                                    dirty = true;
                                }
                            },
                        );
                    }

                    card_divider(ui, inner_w, pal);

                    // Per-App Split Tunneling (process_name bypass)
                    ui.label(
                        RichText::new(t.bypass_apps_label)
                            .font(font_semi(11.2))
                            .color(pal.text),
                    );
                    ui.add_space(4.0);
                    let btn_reserve = 78.0;
                    let te_w = (inner_w - btn_reserve).max(120.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let te = ui.add(
                            TextEdit::singleline(&mut state.settings.bypass_apps)
                                .desired_width(te_w)
                                .font(font_mono(10.8))
                                .hint_text(t.bypass_apps_hint),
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
                            Some(with_alpha(
                                pal.accent,
                                if pal.light > 0.5 { 115 } else { 105 },
                            )),
                        )
                        .clicked()
                        {
                            dirty = true;
                        }
                    });
                });
            } else if section == 3 {
                settings_card(ui, card_w, t.sec_dns, pal, |ui, inner_w| {
                    let presets: [(&str, &str); 5] = [
                        ("cloudflare", t.dns_cloudflare),
                        ("google", t.dns_google),
                        ("quad9", t.dns_quad9),
                        ("system", t.dns_system),
                        ("custom", t.dns_custom),
                    ];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.;
                        for (index, (key, label)) in presets.into_iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new((inner_w - 24.) / 5., 80.),
                                Sense::click(),
                            );
                            let active = state.settings.dns_preset == key;
                            let ink = if active {
                                pal.accent
                            } else if resp.hovered() {
                                pal.text
                            } else {
                                pal.sub
                            };
                            let p = ui.painter();
                            p.rect_filled(
                                r,
                                10.,
                                if active {
                                    with_alpha(ink, 22)
                                } else {
                                    pal.well
                                },
                            );
                            p.rect_stroke(
                                r,
                                10.,
                                st(1., if active { ink } else { pal.border }),
                                StrokeKind::Inside,
                            );
                            let c = r.center() - Vec2::new(0., 12.);
                            if index < 3 {
                                p.text(
                                    c,
                                    egui::Align2::CENTER_CENTER,
                                    ["CF", "G", "Q9"][index],
                                    font_semi(20.),
                                    ink,
                                );
                            } else if index == 3 {
                                draw_device_icon(p, c, "desktop", ink);
                            } else {
                                crate::style::draw_settings_icon(p, c, 20., ink);
                            }
                            p.text(
                                r.center_bottom() - Vec2::new(0., 17.),
                                egui::Align2::CENTER_CENTER,
                                label,
                                font_semi(12.),
                                ink,
                            );
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !active {
                                state.settings.dns_preset = key.to_string();
                                dirty = true;
                            }
                        }
                    });

                    if state.settings.dns_preset == "custom" {
                        ui.add_space(8.0);
                        let btn_reserve = 78.0;
                        let te_w = (inner_w - btn_reserve).max(120.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let te = ui.add(
                                TextEdit::singleline(&mut state.settings.custom_dns)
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
                                Some(with_alpha(
                                    pal.accent,
                                    if pal.light > 0.5 { 115 } else { 105 },
                                )),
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
                        &mut state.settings.block_ads,
                        pal,
                    ) {
                        dirty = true;
                    }

                    ui.add_space(9.0);

                    if settings_toggle_row(
                        ui,
                        inner_w,
                        Id::new("set_ipv6_enabled"),
                        t.ipv6_label,
                        None,
                        &mut state.settings.ipv6_enabled,
                        pal,
                    ) {
                        dirty = true;
                    }
                });
            } else if section == 4 {
                settings_card(ui, card_w, "", pal, |ui, inner_w| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t.sec_update)
                                .font(font_semi(13.2))
                                .color(pal.text),
                        );
                        ui.add_space(6.0);
                        meta_badge_pill(
                            ui,
                            &format!("v{}", state.app_version),
                            None,
                            pal.well,
                            pal.border,
                            pal.sub,
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (badge_txt, badge_col) = if state.checking_update {
                                (t.update_checking, pal.warn)
                            } else if state.update_info.is_some() {
                                (t.update_found_badge, pal.accent)
                            } else if state.update_error.is_some() {
                                (t.update_err_badge, pal.err)
                            } else {
                                (t.update_ok_badge, pal.ok)
                            };
                            meta_badge_pill(
                                ui,
                                badge_txt,
                                Some(badge_col),
                                with_alpha(badge_col, 20),
                                with_alpha(badge_col, 85),
                                badge_col,
                            );
                        });
                    });

                    ui.add_space(10.0);

                    if let Some(upd) = state.update_info {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                            ui.label(
                                RichText::new(format!("v{}  →  v{}", upd.current, upd.latest))
                                    .font(font_mono(13.5))
                                    .color(pal.accent),
                            );
                            if !upd.asset_name.is_empty() {
                                meta_badge_pill(
                                    ui,
                                    &upd.asset_name,
                                    None,
                                    pal.well,
                                    pal.border,
                                    pal.sub,
                                );
                            }
                        });

                        if !upd.notes.trim().is_empty() {
                            ui.add_space(8.0);
                            egui::Frame::NONE
                                .fill(pal.well)
                                .stroke(st(1.0, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(12, 9))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 24.0).max(120.0));
                                    ui.label(
                                        RichText::new(upd.notes.trim())
                                            .font(font_reg(11.2))
                                            .color(pal.sub),
                                    );
                                });
                        }

                        if state.updating {
                            ui.add_space(10.0);
                            let (dl, tot) = state.update_progress;
                            let pct = if tot > 0 {
                                (dl as f32 / tot as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let prog_lbl = if tot > 0 {
                                format!(
                                    "{:.1} / {:.1} MB ({:.0}%)",
                                    dl as f64 / 1_048_576.0,
                                    tot as f64 / 1_048_576.0,
                                    pct * 100.0
                                )
                            } else if dl > 0 {
                                format!("{:.1} MB…", dl as f64 / 1_048_576.0)
                            } else {
                                t.update_busy.to_string()
                            };
                            ui.label(
                                RichText::new(prog_lbl)
                                    .font(font_mono(11.0))
                                    .color(pal.accent),
                            );
                            ui.add_space(5.0);
                            let (tr, _) =
                                ui.allocate_exact_size(Vec2::new(inner_w, 6.0), Sense::hover());
                            ui.painter()
                                .rect_filled(tr, CornerRadius::same(3), pal.well);
                            ui.painter().rect_stroke(
                                tr,
                                CornerRadius::same(3),
                                st(1.0, pal.border),
                                StrokeKind::Inside,
                            );
                            let fill_w = if tot > 0 {
                                (tr.width() * pct).max(6.0)
                            } else {
                                tr.width() * 0.25
                            };
                            ui.painter().rect_filled(
                                Rect::from_min_size(tr.min, Vec2::new(fill_w, 6.0)),
                                CornerRadius::same(3),
                                pal.accent,
                            );
                        }

                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            let lbl = if state.updating {
                                t.update_busy
                            } else {
                                t.update_download_btn
                            };
                            if primary_btn(ui, lbl, None, !state.updating, pal).clicked() {
                                actions.push(PageAction::ApplyUpdate);
                            }
                            if pill_btn(
                                ui,
                                t.update_open_page,
                                pal.well,
                                pal.text,
                                Some(pal.border_strong),
                            )
                            .clicked()
                            {
                                actions.push(PageAction::OpenReleasePage);
                            }
                        });
                    } else {
                        if let Some(err) = state.update_error {
                            let eresp = egui::Frame::NONE
                                .fill(pal.err_bg)
                                .stroke(st(1.0, pal.err_border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin {
                                    left: 14,
                                    right: 11,
                                    top: 8,
                                    bottom: 8,
                                })
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 25.0).max(120.0));
                                    ui.label(
                                        RichText::new(err).font(font_reg(11.2)).color(pal.err),
                                    );
                                });
                            let er = eresp.response.rect;
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(er.left() + 4.0, er.top() + 5.0),
                                    Pos2::new(er.left() + 6.5, er.bottom() - 5.0),
                                ),
                                CornerRadius::same(2),
                                pal.err,
                            );
                            ui.add_space(10.0);
                        } else {
                            let status_line = if state.checking_update {
                                t.update_checking.to_string()
                            } else if let Some(msg) = state.update_status {
                                msg.to_string()
                            } else if let Some(at) = state.update_checked_at {
                                format!("{} · {}: {at}", t.update_latest_ok, t.update_last_check)
                            } else {
                                t.update_latest_ok.to_string()
                            };
                            ui.label(
                                RichText::new(status_line)
                                    .font(font_reg(11.5))
                                    .color(pal.sub),
                            );
                            ui.add_space(10.0);
                        }

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            let chk_lbl = if state.checking_update {
                                t.update_checking
                            } else {
                                t.update_check_now
                            };
                            if pill_btn(
                                ui,
                                chk_lbl,
                                pal.well_hover,
                                if state.checking_update {
                                    pal.muted
                                } else {
                                    pal.text
                                },
                                Some(pal.border_strong),
                            )
                            .clicked()
                                && !state.checking_update
                            {
                                actions.push(PageAction::CheckUpdate);
                            }
                            if pill_btn(ui, t.update_open_page, pal.well, pal.sub, Some(pal.border))
                                .clicked()
                            {
                                actions.push(PageAction::OpenReleasePage);
                            }
                        });
                    }
                });
            } else if section == 5 {
                settings_card(ui, card_w, t.sec_recovery, pal, |ui, inner_w| {
                    ui.label(
                        RichText::new(t.repair_desc)
                            .font(font_reg(11.2))
                            .color(pal.sub),
                    );
                    ui.add_space(10.0);
                    let btn_lbl = if state.repairing {
                        t.repair_busy
                    } else {
                        t.repair_btn
                    };
                    let (bg, fg, bd) = if state.repairing {
                        (pal.well, pal.muted, Some(pal.border))
                    } else {
                        (pal.well_hover, pal.text, Some(pal.border_strong))
                    };
                    if pill_btn(ui, btn_lbl, bg, fg, bd).clicked() && !state.repairing {
                        actions.push(PageAction::RepairNetwork);
                    }

                    if let Some(msg) = state.repair_msg {
                        if !msg.trim().is_empty() {
                            ui.add_space(6.0);
                            let lower = msg.to_ascii_lowercase();
                            let is_err = lower.contains("error")
                                || lower.contains("fail")
                                || lower.contains("hata");
                            ui.allocate_ui(Vec2::new(inner_w, 0.0), |ui| {
                                ui.label(
                                    RichText::new(msg).font(font_mono(10.6)).color(if is_err {
                                        pal.err
                                    } else {
                                        pal.ok
                                    }),
                                );
                            });
                        }
                    }
                });
            }
            ui.add_space(18.0);
        });

    if dirty {
        actions.push(PageAction::SaveSettings(state.settings.clone()));
    }
}

/// Full-width Diagnostics & Live Logs page.
#[allow(clippy::too_many_arguments)]
pub fn draw_diagnostics_page(
    ui: &mut Ui,
    width: f32,
    height: f32,
    logs: &[String],
    filter: &mut String,
    logs_copied: bool,
    diag_running: bool,
    diag_report: Option<&DiagnosticReport>,
    time: f32,
    pal: &Palette,
    t: &Strings,
    actions: &mut Vec<PageAction>,
) {
    let start_y = ui.cursor().top();
    let card_w = (width - 8.0).max(200.0);

    let hero_h = if diag_report.is_some() { 101. } else { 148. };
    let (r, _) = ui.allocate_exact_size(Vec2::new(card_w, hero_h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 18., blend_tint(pal.card_bg, pal.accent, 0.055));
    p.rect_stroke(r, 18., st(1., pal.border), StrokeKind::Inside);
    let scope = Rect::from_center_size(
        r.right_center() - Vec2::new(hero_h * 0.64, 0.),
        Vec2::splat(hero_h - 10.),
    );
    crate::scenes::scope(p, scope, pal, time, diag_running);
    let pos = r.min + Vec2::new(21., if diag_report.is_some() { 11. } else { 21. });
    p.text(
        pos,
        egui::Align2::LEFT_TOP,
        t.diag_title,
        font_semi(24.),
        pal.text,
    );
    p.text(
        pos + Vec2::new(0., 31.),
        egui::Align2::LEFT_TOP,
        t.diag_subtitle,
        font_reg(12.),
        pal.sub,
    );
    let mut controls = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
        Pos2::new(
            pos.x,
            r.bottom() - if diag_report.is_some() { 36. } else { 53. },
        ),
        Vec2::new(220., 32.),
    )));
    if pill_btn(
        &mut controls,
        if diag_running {
            t.diag_busy
        } else {
            t.diag_btn
        },
        if diag_running { pal.well } else { pal.accent },
        if diag_running { pal.sub } else { pal.on_accent },
        None,
    )
    .clicked()
        && !diag_running
    {
        actions.push(PageAction::RunDiagnostics);
    }
    if let Some(rep) = diag_report {
        ui.add_space(8.);
        let inner_w = card_w;

        // Responsive 2x2 metric grid for crisp scannability
        let gap = 8.0;
        let col_w = ((inner_w - gap) * 0.5).max(110.0);

        let tunnel_val = if rep.tunnel_ok {
            if rep.latency_ms > 0 {
                format!("{} · {} ms", t.diag_tunnel_ok, rep.latency_ms)
            } else {
                t.diag_tunnel_ok.to_string()
            }
        } else {
            t.diag_tunnel_off.to_string()
        };

        let exit_val = if let Some(ref geo) = rep.exit_geo {
            let mut loc_parts: Vec<&str> = Vec::new();
            if !geo.city.is_empty() {
                loc_parts.push(geo.city.as_str());
            }
            if !geo.country_code.is_empty() {
                loc_parts.push(geo.country_code.as_str());
            } else if !geo.country.is_empty() {
                loc_parts.push(geo.country.as_str());
            }
            if !geo.ip.is_empty() && !loc_parts.is_empty() {
                format!("{} · {}", geo.ip, loc_parts.join(", "))
            } else if !geo.ip.is_empty() {
                geo.ip.clone()
            } else {
                "—".to_string()
            }
        } else {
            "—".to_string()
        };

        let dns_status = if rep.dns_ok {
            t.diag_dns_ok
        } else {
            t.diag_dns_fail
        };
        let dns_val = if rep.dns_resolver.is_empty() {
            dns_status.to_string()
        } else {
            format!("{} · {}", dns_status, rep.dns_resolver)
        };

        let ipv6_val = if !rep.ipv6_checked {
            "—"
        } else if rep.ipv6_leak {
            t.diag_ipv6_leak
        } else {
            t.diag_ipv6_safe
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            diag_metric_tile(
                ui,
                col_w,
                t.diag_tunnel_label,
                &tunnel_val,
                if rep.tunnel_ok { pal.ok } else { pal.err },
                pal,
            );
            diag_metric_tile(ui, col_w, t.diag_exit_label, &exit_val, pal.text, pal);
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            diag_metric_tile(
                ui,
                col_w,
                t.diag_dns_label,
                &dns_val,
                if rep.dns_ok { pal.ok } else { pal.err },
                pal,
            );
            diag_metric_tile(ui, col_w, t.diag_ipv6_label, ipv6_val, pal.text, pal);
        });

        if !rep.summary.trim().is_empty() {
            ui.add_space(6.0);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.label(
                RichText::new(rep.summary.trim())
                    .font(font_reg(10.8))
                    .color(pal.muted),
            );
        }
    } else {
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            for label in [
                t.diag_tunnel_label,
                t.diag_exit_label,
                t.diag_dns_label,
                t.diag_ipv6_label,
            ] {
                diag_metric_tile(
                    ui,
                    (card_w - 24.) / 4.,
                    label,
                    if diag_running { "…" } else { "—" },
                    pal.muted,
                    pal,
                );
            }
        });
    }
    ui.add_space(12.);
    ui.label(
        RichText::new(t.tab_logs)
            .font(font_semi(16.))
            .color(pal.text),
    );
    ui.add_space(3.);

    // 2. LOGS FILTER & ACTIONS ROW
    let (tools_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 30.0), Sense::hover());
    {
        let mut tools_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tools_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        tools_ui.spacing_mut().item_spacing.x = 6.0;

        let copy_lbl = if logs_copied {
            t.logs_copied
        } else {
            t.logs_btn
        };
        if ghost_btn(&mut tools_ui, copy_lbl, pal.sub, pal.text, pal.well).clicked() {
            actions.push(PageAction::CopyLogs);
        }
        if ghost_btn(&mut tools_ui, t.logs_clear, pal.muted, pal.err, pal.err_bg).clicked() {
            actions.push(PageAction::ClearLogs);
        }

        let rem_w = (tools_ui.available_width() - 6.0).max(100.0);
        tools_ui.add(
            TextEdit::singleline(filter)
                .desired_width(rem_w)
                .font(font_mono(11.0))
                .hint_text(t.logs_filter_hint),
        );
    }

    ui.add_space(8.0);

    // 3. LIVE MONOSPACE LOG VIEWER
    let used_h = (ui.cursor().top() - start_y).max(0.0);
    let log_box_h = (height - used_h - 4.0).max(120.0);
    let inner_scroll_h = (log_box_h - 18.0).max(96.0);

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
        .fill(pal.card_bg)
        .stroke(st(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width((card_w - 24.0).max(140.0));
            egui::ScrollArea::vertical()
                .id_salt("page_logs_scroll")
                .max_height(inner_scroll_h)
                .min_scrolled_height(inner_scroll_h)
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    if visible_lines.is_empty() {
                        ui.add_space((inner_scroll_h * 0.5 - 12.).max(0.));
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(t.logs_empty)
                                    .font(font_reg(11.8))
                                    .color(pal.muted),
                            );
                        });
                    } else {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for (index, line) in visible_lines.iter().enumerate() {
                            let col = log_line_color(line, pal);
                            ui.horizontal_top(|ui| {
                                let (num, _) =
                                    ui.allocate_exact_size(Vec2::new(34., 15.), Sense::hover());
                                crate::scenes::log_index(
                                    ui.painter(),
                                    num.right_top(),
                                    tail_start + index + 1,
                                    pal,
                                );
                                ui.label(
                                    RichText::new(line.as_str())
                                        .font(font_mono(11.5))
                                        .color(col),
                                );
                            });
                        }
                    }
                });
        });
}

// ============================================================================
// PRIVATE CLEAN UI HELPERS
// ============================================================================

fn settings_card<F>(ui: &mut Ui, width: f32, title: &str, pal: &Palette, body: F)
where
    F: FnOnce(&mut Ui, f32),
{
    let inner_w = (width - 32.0).max(140.0);
    let resp = egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(st(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(16, 15))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            if !title.is_empty() {
                ui.label(RichText::new(title).font(font_semi(15.0)).color(pal.accent));
                ui.add_space(10.0);
            }
            body(ui, inner_w);
        });

    paint_top_specular(
        ui.painter(),
        resp.response.rect,
        12.0,
        with_alpha(Color32::WHITE, if pal.light > 0.5 { 145 } else { 18 }),
    );
}

fn card_divider(ui: &mut Ui, width: f32, pal: &Palette) {
    ui.add_space(9.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(width.max(20.0), 1.0), Sense::hover());
    ui.painter()
        .line_segment([r.left_center(), r.right_center()], st(1.0, pal.border));
    ui.add_space(9.0);
}

fn settings_row_lr<F>(
    ui: &mut Ui,
    width: f32,
    label: &str,
    desc: Option<&str>,
    pal: &Palette,
    right: F,
) where
    F: FnOnce(&mut Ui),
{
    let text_w = (width * 0.50).max(120.0);
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.allocate_ui(Vec2::new(text_w, 0.0), |ui| {
            ui.set_width(text_w);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).font(font_semi(12.0)).color(pal.text));
                if let Some(d) = desc {
                    ui.label(RichText::new(d).font(font_reg(10.6)).color(pal.muted));
                }
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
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
    let text_w = (width - 54.0).max(100.0);
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.allocate_ui(Vec2::new(text_w, 0.0), |ui| {
            ui.set_width(text_w);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).font(font_semi(12.0)).color(pal.text));
                if let Some(d) = desc {
                    ui.label(RichText::new(d).font(font_reg(10.6)).color(pal.muted));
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
    let bar_h = 32.0;
    let (track, _) = ui.allocate_exact_size(Vec2::new(width.max(80.0), bar_h), Sense::hover());
    {
        let p = ui.painter();
        p.rect_filled(track, CornerRadius::same(10), pal.well);
        p.rect_stroke(
            track,
            CornerRadius::same(10),
            st(1.0, pal.border),
            StrokeKind::Inside,
        );
    }

    let inner = track.shrink2(Vec2::new(3.0, 3.0));
    let gap = 3.0;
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
            p.rect_filled(r, CornerRadius::same(8), pal.accent);
        } else if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(8), pal.well_hover);
        }

        let fg = if active {
            pal.on_accent
        } else if resp.hovered() {
            pal.text
        } else {
            pal.sub
        };
        let gal = layout_single_line_ellipsis(
            p,
            label,
            if active {
                font_semi(11.4)
            } else {
                font_reg(12.2)
            },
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
    let gal = ui
        .painter()
        .layout_no_wrap(label.into(), font_semi(11.2), fg);
    let size = Vec2::new(gal.size().x + 20.0, 26.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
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
    p.rect_filled(rect, CornerRadius::same(10), fill);
    if let Some(bd) = border {
        let stroke_col = if hovered {
            lerp_color(bd, pal.accent, 0.4)
        } else {
            bd
        };
        p.rect_stroke(
            rect,
            CornerRadius::same(10),
            st(1.0, stroke_col),
            StrokeKind::Inside,
        );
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

fn diag_metric_tile(
    ui: &mut Ui,
    width: f32,
    key: &str,
    val: &str,
    val_col: Color32,
    pal: &Palette,
) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width.max(80.0), 46.0), Sense::hover());
    resp.on_hover_text(val);
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(10), pal.well);
    p.rect_stroke(
        r,
        CornerRadius::same(10),
        st(1.0, pal.border),
        StrokeKind::Inside,
    );
    p.text(
        Pos2::new(r.left() + 11.0, r.top() + 14.0),
        egui::Align2::LEFT_CENTER,
        key,
        font_semi(11.),
        pal.muted,
    );
    let max_val_w = (r.width() - 22.0).max(40.0);
    let v_gal = layout_single_line_ellipsis(p, val, font_mono(11.4), val_col, max_val_w);
    p.galley(
        Pos2::new(r.left() + 11.0, r.bottom() - 18.0),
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
    let gal = ui
        .painter()
        .layout_no_wrap(label.into(), font_semi(10.2), fg);
    let dot_pad = if dot_col.is_some() { 10.0 } else { 0.0 };
    let size = Vec2::new(gal.size().x + 16.0 + dot_pad, 21.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(10),
        st(1.0, border),
        StrokeKind::Inside,
    );

    let mut x = rect.left() + 8.0;
    if let Some(dc) = dot_col {
        p.circle_filled(Pos2::new(x + 2.6, rect.center().y), 2.6, dc);
        x += dot_pad;
    }
    p.galley(Pos2::new(x, rect.center().y - gal.size().y * 0.5), gal, fg);
}

pub fn tab_strip(ui: &mut Ui, width: f32, labels: &[&str], current: usize, pal: &Palette) -> usize {
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, 37.), Sense::hover());
    let w = bar.width() / labels.len() as f32;
    let mut selected = current;
    ui.painter()
        .line_segment([bar.left_bottom(), bar.right_bottom()], st(1., pal.border));
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            bar.min + Vec2::new(w * i as f32, 0.),
            Vec2::new(w, bar.height()),
        );
        let id = ui.id().with(("section_tab", i));
        let resp = ui
            .interact(r, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            selected = i;
        }
        let p = ui.painter();
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(r.shrink(2.), 9., pal.well_hover);
        }
        let active = i == current;
        let ink = if active {
            pal.accent
        } else if resp.hovered() {
            pal.text
        } else {
            pal.sub
        };
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            if active {
                font_semi(13.)
            } else {
                font_reg(13.)
            },
            ink,
        );
        if active {
            p.rect_filled(
                Rect::from_center_size(r.center_bottom(), Vec2::new(w - 14., 3.)),
                2.,
                ink,
            );
        }
    }
    selected
}

fn page_tabs(ui: &mut Ui, w: f32, title: &str, labels: &[&str], key: Id, pal: &Palette) -> usize {
    let current = ui.ctx().data(|d| d.get_temp::<usize>(key)).unwrap_or(0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 33.), Sense::hover());
    ui.painter().text(
        r.left_center(),
        egui::Align2::LEFT_CENTER,
        title,
        font_semi(25.),
        pal.text,
    );
    let selected = ui
        .push_id(key, |ui| tab_strip(ui, w, labels, current, pal))
        .inner;
    if selected != current {
        ui.ctx().data_mut(|d| d.insert_temp(key, selected));
    }
    ui.add_space(12.);
    selected
}
