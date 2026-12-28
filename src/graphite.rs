//! Triwarden's adaptive materials, composited by CPUI.
use super::*;
use crate::lang::tr;
use cpui::IconName as I;

// Only the handle inherits this theme. Preserve CPUI's drag area,
// keyboard resizing and accessibility role without a permanent rule.
pub fn split<'a>(
    app: &mut Cwarden,
    ui: &mut Ui<'a>,
    width: &mut f32,
    min: i32,
    max: f32,
    left: impl FnOnce(&mut Cwarden, &mut Ui<'a>),
    right: impl FnOnce(&mut Cwarden, &mut Ui<'a>),
) {
    let t = ui.theme();
    let mut handle = t;
    handle.border = t.foreground.alpha(0.);
    handle.accent = t.foreground.alpha(0.32);
    handle.ring = t.foreground.alpha(0.20);
    ui.with_theme(handle, |ui| {
        ui.resizable(width)
            .min(min)
            .max(max)
            .first(|ui| ui.with_theme(t, |ui| left(app, ui)))
            .second(|ui| ui.with_theme(t, |ui| right(app, ui)));
    });
}

pub fn panel(t: Theme) -> Color {
    Color::hex(0xffffff).alpha(if t.is_dark() { 0.05 } else { 0.58 })
}
pub fn strong(t: Theme) -> Color {
    Color::hex(0xffffff).alpha(if t.is_dark() { 0.09 } else { 0.78 })
}
pub fn edge(t: Theme) -> Color {
    Color::hex(0xffffff).alpha(if t.is_dark() { 0.08 } else { 0.90 })
}
pub fn tile(ui: &mut Ui<'_>, item: &Item, side: i32) {
    ui.column()
        .size(side, side)
        .rounded((side as f32 * 0.29).round() as i32)
        .center()
        .bg(Color::hex(0xf5f5f7).alpha(0.96))
        .children(|ui| {
            let ink = Color::hex(0x202026);
            if item.kind == 1 && !item.name.trim().is_empty() {
                let initial = item
                    .name
                    .trim()
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_ascii_uppercase();
                ui.text(initial.to_string())
                    .text_size(side / 2)
                    .font_bold()
                    .text_color(ink);
            } else {
                ui.icon(crate::view::kind_icon(item.kind))
                    .size(side / 2)
                    .text_color(ink);
            }
        });
}
fn meter(ui: &mut Ui<'_>, i: &Item) {
    let t = ui.theme();
    let secret = i.get("password");
    let length = secret.chars().count();
    let classes = [
        secret.chars().any(|c| c.is_uppercase()),
        secret.chars().any(|c| c.is_lowercase()),
        secret.chars().any(|c| c.is_numeric()),
        secret.chars().any(|c| !c.is_alphanumeric()),
    ]
    .into_iter()
    .filter(|b| *b)
    .count();
    let count = if i.groups.breaches.unwrap_or(0) > 0 || length < 8 || classes < 2 {
        1
    } else if length < 12 {
        2
    } else if length < 16 || classes < 3 {
        3
    } else {
        4
    };
    let color = match count {
        1 => t.danger,
        2 => t.warning,
        _ => t.success,
    };
    ui.row().w_fill().gap(4).children(|ui| {
        for n in 0..4 {
            ui.column()
                .w_fill()
                .h(4)
                .rounded(2)
                .bg(if n < count {
                    color
                } else {
                    t.muted_foreground.alpha(0.25)
                })
                .children(|_| {});
        }
    });
}
fn ring(ui: &mut Ui<'_>, left: u64, period: u64) {
    let t = ui.theme();
    ui.canvas(32, 32).paint(|p| {
        p.circle((16., 16.), 13., 3., t.muted_foreground.alpha(0.25));
        let point = |n: usize| {
            let a = std::f32::consts::TAU * (left as f32 / period as f32) * n as f32 / 80.;
            (16. + 13. * a.sin(), 16. - 13. * a.cos())
        };
        for n in 0..80 {
            p.line(point(n), point(n + 1), 3., Color::hex(0x589cd6));
        }
    });
}
fn copy_surface(ui: &mut Ui<'_>, clip: &mut Clip, value: &str, r: cpui::Response, button: bool) {
    if r.hovered() {
        ui.set_cursor(cpui::CursorIcon::Pointer);
    }
    if button || r.clicked() {
        clip.copy(ui, value);
    }
}
fn vault_name<'a>(v: &'a Vault, i: &'a Item) -> &'a str {
    if v.local {
        v.folders
            .iter()
            .find(|f| f.0 == i.folder)
            .map_or("KeePass", |f| f.1.as_str())
    } else if i.personal() {
        tr("個人保險庫")
    } else {
        &i.org
    }
}
pub fn identity(ui: &mut Ui<'_>, v: &Vault, i: &Item) -> cpui::Response {
    let t = ui.theme();
    let host = reqwest::Url::parse(i.get("uri"))
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned));
    let vault = vault_name(v, i);
    ui.row()
        .w_fill()
        .items_center()
        .p(17)
        .gap(15)
        .rounded(18)
        .bg(strong(t))
        .border(1, edge(t))
        .children_with_response(|ui| {
            tile(ui, i, 54);
            ui.column().w_fill().gap(4).children(|ui| {
                ui.text(&i.name)
                    .text_size(23)
                    .font_bold()
                    .w_fill()
                    .line_clamp(2);
                ui.text(host.as_deref().unwrap_or(vault))
                    .muted()
                    .w_fill()
                    .truncate();
            });
            if i.favorite {
                ui.icon(I::Star).size(18).text_color(t.foreground);
            }
        })
        .1
}

pub fn credentials(ui: &mut Ui<'_>, _v: &Vault, i: &Item, clip: &mut Clip, reveal: bool) {
    let t = ui.theme();
    let user = i.get("username");
    if i.kind == 1 && !user.is_empty() {
        let mut button = false;
        let (_, r) = ui
            .row()
            .w_fill()
            .gap(10)
            .items_center()
            .px(16)
            .h(63)
            .rounded(18)
            .bg(strong(t))
            .border(1, edge(t))
            .hover(|s| s.bg(t.foreground.alpha(0.14)))
            .children_with_response(|ui| {
                ui.column().w_fill().gap(3).children(|ui| {
                    ui.text(tr("使用者名稱")).text_sm().muted();
                    ui.text(user).font_medium().w_fill().truncate();
                });
                button = ui
                    .button(tr("複製帳號"))
                    .icon(I::Copy)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip(tr("複製帳號"))
                    .clicked();
            });
        copy_surface(ui, clip, user, r, button);
    }
    let pw = i.get("password");
    let otp = i.get("totp");
    if !pw.is_empty() || !otp.is_empty() {
        ui.row().w_fill().gap(8).children(|ui| {
            if !pw.is_empty() {
                let mut button = false;
                let surface = ui.column().w_fill();
                let surface = if reveal { surface } else { surface.h(116) };
                let (_, r) = surface
                    .p(15)
                    .gap(7)
                    .rounded(18)
                    .bg(strong(t))
                    .border(1, edge(t))
                    .hover(|s| s.bg(t.foreground.alpha(0.14)))
                    .children_with_response(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(tr("密碼")).muted().text_sm();
                            ui.spacer();
                            button = ui
                                .button(tr("複製密碼"))
                                .icon(I::Copy)
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip(tr("複製密碼"))
                                .clicked();
                        });
                        ui.spacer();
                        ui.text(if reveal {
                            pw
                        } else {
                            "••••••••••••"
                        })
                        .mono()
                        .text_size(17)
                        .w_fill();
                        ui.spacer();
                        meter(ui, i);
                    });
                copy_surface(ui, clip, pw, r, button);
            }
            if !otp.is_empty() {
                let current = tools::otp(otp);
                let mut button = false;
                let (_, r) = ui
                    .column()
                    .w_fill()
                    .h(116)
                    .p(15)
                    .gap(7)
                    .rounded(18)
                    .bg(strong(t))
                    .border(1, edge(t))
                    .hover(|s| s.bg(t.foreground.alpha(0.14)))
                    .children_with_response(|ui| {
                        ui.row().w_fill().items_center().children(|ui| {
                            ui.text(tr("動態驗證碼")).muted().text_sm();
                            if let Some((_, left, _)) = &current {
                                ui.text(format!("  {left}s"))
                                    .muted()
                                    .text_sm()
                                    .tabular_nums(true);
                            }
                            ui.spacer();
                            button = ui
                                .button(tr("複製驗證碼"))
                                .icon(I::Copy)
                                .icon_only()
                                .small()
                                .ghost()
                                .tooltip(tr("複製驗證碼"))
                                .clicked();
                        });
                        ui.spacer();
                        if let Some((code, left, period)) = &current {
                            let split = code.len() / 2;
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(format!("{}  {}", &code[..split], &code[split..]))
                                    .text_size(22)
                                    .tabular_nums(true)
                                    .font_semibold();
                                ui.spacer();
                                ring(ui, *left, *period);
                            });
                        } else {
                            ui.text(tr("無法產生驗證碼，請檢查金鑰格式"))
                                .text_sm()
                                .w_fill()
                                .text_color(t.danger);
                        }
                        ui.spacer();
                    });
                if let Some((code, _, _)) = current {
                    copy_surface(ui, clip, &code, r, button);
                }
            }
        });
    }
}

/// Triwarden-style unified metadata card: Websites, Type, Vault, Folder (breadcrumbs),
/// Card expiry, Password health, and Notes — separated cleanly by dividers.
pub fn info_card(ui: &mut Ui<'_>, v: &Vault, i: &Item, clip: &mut Clip) -> Option<health::Filter> {
    let t = ui.theme();
    let date = health::today();
    let vault = vault_name(v, i);
    let folder_path = v
        .folders
        .iter()
        .find(|(id, _)| id == &i.folder)
        .map(|(_, path)| path.as_str());

    let mut open_health = None;
    let mut row_count = 0usize;
    let mut sep = |ui: &mut Ui<'_>| {
        if row_count > 0 {
            ui.separator();
        }
        row_count += 1;
    };

    ui.column()
        .w_fill()
        .rounded(18)
        .bg(strong(t))
        .border(1, edge(t))
        .gap(0)
        .children(|ui| {
            // Websites
            if !i.get("uri").is_empty() {
                sep(ui);
                ui.row()
                    .w_fill()
                    .px(16)
                    .py(8)
                    .items_center()
                    .children(|ui| {
                        crate::view::website_row(ui, clip, i.get("uri"));
                    });
            }
            for (uri, _) in i.sites.iter().skip(1) {
                sep(ui);
                ui.row()
                    .w_fill()
                    .px(16)
                    .py(8)
                    .items_center()
                    .children(|ui| {
                        crate::view::website_row(ui, clip, uri);
                    });
            }

            // Type
            sep(ui);
            ui.row()
                .w_fill()
                .px(16)
                .py(9)
                .items_center()
                .gap(10)
                .children(|ui| {
                    ui.icon(crate::view::kind_icon(i.kind))
                        .size(14)
                        .text_color(t.muted_foreground);
                    ui.text(tr("類型")).w(108).text_sm().muted();
                    ui.text(vault::label(i.kind))
                        .font_medium()
                        .w_fill()
                        .truncate();
                });

            // Vault
            sep(ui);
            ui.row()
                .w_fill()
                .px(16)
                .py(9)
                .items_center()
                .gap(10)
                .children(|ui| {
                    ui.icon(if i.personal() { I::User } else { I::Users })
                        .size(14)
                        .text_color(t.muted_foreground);
                    ui.text(tr("保險庫")).w(108).text_sm().muted();
                    ui.text(vault).font_medium().w_fill().truncate();
                });

            // Folder (with › breadcrumbs, right under Vault like Triwarden)
            if let Some(path) = folder_path {
                let sep_str = if v.local { " / " } else { "/" };
                let parts: Vec<&str> = path
                    .split(sep_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                sep(ui);
                ui.row()
                    .w_fill()
                    .px(16)
                    .py(9)
                    .items_center()
                    .gap(10)
                    .children(|ui| {
                        ui.icon(I::Folder).size(14).text_color(t.muted_foreground);
                        ui.text(tr("資料夾")).w(108).text_sm().muted();
                        ui.row().w_fill().items_center().gap(5).children(|ui| {
                            for (idx, part) in parts.iter().enumerate() {
                                if idx > 0 {
                                    ui.icon(I::ChevronRight)
                                        .size(11)
                                        .text_color(t.muted_foreground);
                                }
                                let is_last = idx + 1 == parts.len();
                                let text = ui.text(*part).text_sm();
                                if is_last {
                                    text.font_medium();
                                } else {
                                    text.muted();
                                }
                            }
                        });
                    });
            }

            // Card expiry warning
            if i.expiring(date)
                && let Some(expiry) = i.card_expiry()
            {
                let expired = expiry < date;
                let msg = if expired {
                    crate::lang::localized!("付款卡已於 {expiry} 到期", "Card expired on {expiry}")
                } else {
                    crate::lang::localized!("付款卡將於 {expiry} 到期", "Card expires on {expiry}")
                };
                sep(ui);
                ui.row()
                    .w_fill()
                    .px(16)
                    .py(9)
                    .items_center()
                    .gap(10)
                    .children(|ui| {
                        ui.icon(I::CreditCard)
                            .size(14)
                            .text_color(t.muted_foreground);
                        ui.text(tr("卡片")).w(108).text_sm().muted();
                        ui.column()
                            .size(7, 7)
                            .rounded(4)
                            .bg(if expired { t.danger } else { t.warning })
                            .children(|_| {});
                        ui.text(msg).text_sm().w_fill().truncate();
                    });
            }

            // Password health (for logins with a password)
            if i.kind == 1 && !i.get("password").is_empty() {
                let (health_dot, health_text, health_filter) =
                    if let Some(n) = i.groups.breaches.filter(|&n| n > 0) {
                        (
                            t.danger,
                            crate::lang::localized!(
                                "在洩漏紀錄中出現 {n} 次",
                                "Seen in {n} data breaches"
                            ),
                            Some(health::Filter::Breached),
                        )
                    } else if let Some(g) = i.groups.reuse {
                        (
                            t.warning,
                            crate::lang::localized!(
                                "重複使用（共 {} 筆）",
                                "Reused in {} items",
                                g.size
                            ),
                            Some(health::Filter::SamePassword(g.id)),
                        )
                    } else if i.weak() {
                        (
                            t.warning,
                            tr("密碼過短").to_owned(),
                            Some(health::Filter::Weak),
                        )
                    } else if i.insecure_site() {
                        (
                            t.warning,
                            tr("未加密網站（HTTP）").to_owned(),
                            Some(health::Filter::Http),
                        )
                    } else if let Some(g) = i.groups.duplicate {
                        (
                            t.muted_foreground,
                            crate::lang::localized!(
                                "重複登入項目（共 {} 筆）",
                                "Duplicate login ({} items)",
                                g.size
                            ),
                            Some(health::Filter::SameLogin(g.id)),
                        )
                    } else if i.old_password(date) {
                        (
                            t.muted_foreground,
                            tr("超過三年未更換").to_owned(),
                            Some(health::Filter::Old),
                        )
                    } else if i.groups.guide.is_some() {
                        (
                            t.ring,
                            tr("可開啟兩步驟驗證").to_owned(),
                            Some(health::Filter::TwoFactor),
                        )
                    } else {
                        (t.success, tr("強度良好 · 獨立密碼").to_owned(), None)
                    };
                let clickable = !i.deleted && !i.archived && health_filter.is_some();
                sep(ui);
                let row = ui.row().w_fill().px(16).py(9).items_center().gap(10);
                let row = if clickable {
                    row.hover(|s| s.bg(t.foreground.alpha(0.06)))
                } else {
                    row
                };
                let (_, r) = row.children_with_response(|ui| {
                    ui.icon(I::ShieldCheck)
                        .size(14)
                        .text_color(t.muted_foreground);
                    ui.text(tr("密碼健檢")).w(108).text_sm().muted();
                    ui.column()
                        .size(7, 7)
                        .rounded(4)
                        .bg(health_dot)
                        .children(|_| {});
                    ui.text(&health_text).text_sm().w_fill().truncate();
                    if clickable {
                        ui.icon(I::ChevronRight)
                            .size(14)
                            .text_color(t.muted_foreground);
                    }
                });
                if clickable {
                    if r.hovered() {
                        ui.set_cursor(cpui::CursorIcon::Pointer);
                    }
                    if r.clicked() {
                        open_health = health_filter;
                    }
                }
            }

            // Notes (inside the bottom of the info card, matching Triwarden)
            if !i.notes.is_empty() {
                sep(ui);
                ui.column().w_fill().px(16).py(12).gap(6).children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.text(tr("筆記")).text_size(12).font_semibold().muted();
                        ui.spacer();
                        if ui
                            .button(tr("複製筆記"))
                            .icon(I::Copy)
                            .small()
                            .ghost()
                            .icon_only()
                            .tooltip(tr("複製筆記"))
                            .clicked()
                        {
                            clip.copy(ui, &i.notes);
                        }
                    });
                    ui.text(&i.notes).w_fill();
                });
            }
        });
    open_health
}
