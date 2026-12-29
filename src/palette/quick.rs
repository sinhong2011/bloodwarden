use super::*;
use crate::item_menu::Command as Cmd;
pub(super) fn actions_button(ui: &mut Ui<'_>) -> bool {
    ui.button(crate::lang::localized!("操作  →", "Actions  →"))
        .small()
        .ghost()
        .tooltip("Tab")
        .clicked()
}
impl Bloodwarden {
    pub(super) fn quick_actions(&self, p: &Palette, index: usize, i: &Item) -> Vec<Row> {
        let mut rows = vec![];
        let id = i.id;
        let mut push = |title: String, icon, target| {
            rows.push(Row {
                title,
                icon,
                target,
                detail: String::new(),
                score: 0,
            })
        };
        if let Some(ctx) = &p.context {
            if !ctx.expired() && !p.failed {
                push(
                    tr("自動填入").into(),
                    I::Key,
                    Target::Fill(index, id, Part::Login),
                );
                if matches!(ctx,Context::App(a) if !a.password_only()) {
                    for (field, label, part) in [
                        ("username", "只填帳號", Part::Username),
                        ("password", "只填密碼", Part::Password),
                    ] {
                        if !i.get(field).is_empty() {
                            push(
                                tr(label).into(),
                                I::ChevronRight,
                                Target::Fill(index, id, part),
                            );
                        }
                    }
                }
            }
            if p.fill_only || !matches!(ctx, Context::App(_)) {
                return rows;
            }
        }
        let copy = |f| Target::Copy(index, id, f);
        let run = |c| Target::Run(index, id, c);
        push(
            crate::lang::localized!("在保險庫中開啟", "Open in vault"),
            I::Layers,
            Target::Item(index, id),
        );
        for (field, label, icon) in [
            ("username", "複製帳號", I::User),
            ("password", "複製密碼", I::Key),
            ("totp", "複製驗證碼", I::Timer),
        ] {
            if !i.get(field).is_empty() {
                push(tr(label).into(), icon, copy(field));
            }
        }
        if item_menu::website(i).is_some() {
            push(tr("開啟網站").into(), I::Link, Target::Visit(index, id));
        }
        if !i.get("uri").is_empty() {
            push(tr("複製網站").into(), I::Copy, copy("uri"));
        }
        if !i.notes.is_empty() {
            push(tr("複製筆記").into(), I::Copy, copy("notes"));
        }
        for &(key, label, secret) in vault::fields(i.kind) {
            if !matches!(key, "username" | "password" | "totp" | "uri") && !i.get(key).is_empty() {
                push(
                    format!("{} {}", tr("複製"), tr(label)),
                    if secret { I::Lock } else { I::Copy },
                    copy(key),
                );
            }
        }
        for (n, (name, value, secret)) in i.custom.iter().enumerate() {
            if !value.is_empty() {
                push(
                    format!("{} {}", tr("複製"), name),
                    if *secret { I::Lock } else { I::Copy },
                    Target::Custom(index, id, n),
                );
            }
        }
        push(tr("複製名稱").into(), I::Copy, copy("name"));
        if !i.get("password").is_empty() {
            push(
                crate::lang::localized!("放大顯示密碼", "Show password in large type"),
                I::Eye,
                Target::Large,
            );
        }
        let conn = if index == self.index {
            self.connection.as_ref()
        } else {
            self.tabs[index - usize::from(index > self.index)]
                .connection
                .as_ref()
        };
        if let Some(c) = conn
            && self.can_switch()
            && !c.session.offline()
            && !self.watch.stale
            && !self.watch.checking
        {
            if i.editable() {
                push(tr("編輯").into(), I::Edit, run(Cmd::Edit));
                push(tr("建立副本").into(), I::Plus, run(Cmd::Clone));
                push(
                    tr(if i.favorite {
                        "移除最愛"
                    } else {
                        "加入最愛"
                    })
                    .into(),
                    I::Star,
                    run(Cmd::Favorite),
                );
                if i.kind == 1 && !i.get("password").is_empty() {
                    push(tr("引導更換密碼").into(), I::Key, run(Cmd::Rotate));
                }
            }
            if i.can_move() && !i.deleted && !i.archived {
                if !c.vault.local {
                    push(
                        Action::Archive.label().into(),
                        I::Archive,
                        run(Cmd::Move(Action::Archive)),
                    );
                }
                push(
                    format!("{}…", Action::Trash.label()),
                    I::Trash,
                    run(Cmd::Move(Action::Trash)),
                );
            }
        }
        rows
    }
    pub(super) fn quick_menu(&self, ui: &mut Ui<'_>, p: &mut Palette) -> Option<Target> {
        let (idx, id, previous) = p.actions?;
        let Some(i) = self.palette_item(idx, id) else {
            return Some(Target::Dismiss);
        };
        if p.context.as_ref().is_some_and(Context::expired) || p.failed {
            return Some(Target::Dismiss);
        }
        if p.context.is_some() {
            ui.request_repaint_after(Duration::from_secs(1));
        }
        let rows = self.quick_actions(p, idx, i);
        let mut back = ui.take_key(Key::Escape) || ui.take_key(Key::Left);
        let mut chosen = None;
        let t = ui.theme();
        if ui.take_key(Key::Down) || ui.input().scroll < 0. {
            p.selected += 1;
        }
        if ui.take_key(Key::Up) || ui.input().scroll > 0. {
            p.selected = p.selected.saturating_sub(1);
        }
        p.selected = p.selected.min(rows.len().saturating_sub(1));
        if ui.take_key(Key::Enter) && !p.large {
            chosen = rows.get(p.selected).map(|r| r.target.clone());
        }
        let w = if p.anchor.is_some() { 400 } else { 614 };
        p.resize(
            ui,
            w,
            if p.large {
                274
            } else {
                98 + 36 * rows.len().min(8) as i32
            },
        );
        ui.column()
            .fill()
            .gap(2)
            .p(10)
            .bg(t.surface)
            .rounded(frame::RADIUS)
            .border(1, t.border)
            .children(|ui| {
                ui.row()
                    .items_center()
                    .w_fill()
                    .h(36)
                    .gap(8)
                    .children(|ui| {
                        back |= ui
                            .button(tr("返回"))
                            .icon(I::ChevronLeft)
                            .small()
                            .ghost()
                            .clicked();
                        ui.text(&i.name).font_semibold().w_fill().truncate();
                        if !p.large {
                            ui.text(format!("{} / {}", p.selected + 1, rows.len()))
                                .muted()
                                .text_sm();
                        }
                    });
                ui.separator();
                if p.large {
                    ui.scroll().w_fill().h(214).children(|ui| {
                        let chars = Zeroizing::new(i.get("password").chars().collect::<Vec<_>>());
                        for line in chars.chunks(if w == 400 { 16 } else { 26 }) {
                            ui.text(line.iter().collect::<String>())
                                .mono()
                                .text_size(28);
                        }
                    });
                    return;
                }
                for (n, row) in rows
                    .iter()
                    .enumerate()
                    .skip(p.selected.saturating_sub(7))
                    .take(8)
                {
                    let (_, hit) = ui
                        .row()
                        .h(34)
                        .w_fill()
                        .gap(10)
                        .px(10)
                        .items_center()
                        .rounded(7)
                        .bg(if n == p.selected {
                            t.selection
                        } else {
                            t.surface
                        })
                        .hover(|s| s.bg(t.selection))
                        .children_with_response(|ui| {
                            ui.icon(row.icon).square(16).text_color(
                                if matches!(row.target, Target::Run(_, _, Cmd::Move(Action::Trash)))
                                {
                                    t.danger
                                } else {
                                    t.muted_foreground
                                },
                            );
                            ui.text(&row.title).w_fill().truncate();
                        });
                    if hit.clicked() {
                        chosen = Some(row.target.clone());
                    }
                }
                ui.separator();
                ui.text(crate::lang::localized!(
                    "  ↑↓ 選擇     Enter 執行     ← 返回",
                    "  ↑↓ Select     Enter Run     ← Back"
                ))
                .text_sm()
                .muted();
            });
        if back {
            if !p.large {
                p.actions = None;
                p.selected = previous;
            }
            p.large = false;
            ui.request_repaint();
            return None;
        }
        chosen
    }
}
