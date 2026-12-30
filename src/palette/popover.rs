use super::*;

#[derive(Default)]
pub(super) struct Unlock {
    pub(super) password: Zeroizing<String>,
    code: Zeroizing<String>,
    pub waiting: bool,
    pub hello: bool,
    pub commands: bool,
}
impl Palette {
    pub(super) fn resize(&self, ui: &mut Ui<'_>, w: i32, h: i32) {
        let (width, height) = ui.window_size();
        if (width - w as f32).abs() > 1. || (height - h as f32).abs() > 1. {
            ui.set_window_size(w, h);
        }
        if let Some((x, y)) = self.anchor {
            let scale = ui.scale_factor();
            let (x, y) = (x as f32 / scale, y as f32 / scale);
            if let Some(m) = ui
                .monitors()
                .iter()
                .find(|m| m.bounds.contains(x, y))
                .copied()
                .or_else(|| ui.window_monitor())
            {
                let a = m.work_area;
                let left = (x - w as f32 / 2.)
                    .min(a.right() - w as f32 - 8.)
                    .max(a.x + 8.);
                let top = if y < a.y + a.h / 2. {
                    a.y + 8.
                } else {
                    a.bottom() - h as f32 - 8.
                };
                let top = top.max(a.y);
                if ui
                    .window_position()
                    .is_none_or(|(l, t)| (l - left).abs() > 1. || (t - top).abs() > 1.)
                {
                    ui.set_window_position(left, top);
                }
            }
        }
    }
}
fn icon(ui: &mut Ui<'_>, symbol: I, label: &str) -> bool {
    ui.button(tr(label))
        .icon(symbol)
        .icon_only()
        .ghost()
        .small()
        .tooltip(tr(label))
        .clicked()
}

impl Bloodwarden {
    pub(super) fn panel_unlock(&mut self, ui: &mut Ui<'_>, mut p: Palette) {
        let busy = self.pending.is_some();
        if ui.take_key(Key::Escape) {
            if p.unlock.waiting {
                self.pending = None;
            }
            return;
        }
        if p.unlock.waiting && !busy {
            p.unlock.waiting = false;
            p.unlock.hello = false;
            p.focus_requested = false;
            p.focused = false;
            ui.focus_window();
        }
        let (name, host) = self.account_identity(self.index);
        let second = self.server != 4 && self.browser.unlock_options;
        let t = ui.theme();
        let mut submit = false;
        let mut hello = false;
        let mut offline = false;
        let mut target = None;
        let w = if p.anchor.is_some() { 400 } else { 480 };
        let error = !self.error.is_empty() && !busy;
        p.resize(
            ui,
            w,
            178 + if second { 48 } else { 0 } + if error { 30 } else { 0 },
        );
        ui.column()
            .fill()
            .p(16)
            .gap(10)
            .rounded(frame::RADIUS)
            .bg(t.surface)
            .border(1, t.border)
            .children(|ui| {
                ui.row()
                    .items_center()
                    .gap(10)
                    .w_fill()
                    .h(44)
                    .children(|ui| {
                        chrome::account_avatar(ui, &name, 36);
                        ui.column().w_fill().gap(1).children(|ui| {
                            ui.text(&name).w_fill().font_semibold().truncate();
                            ui.text(&host).text_sm().muted().w_fill().truncate();
                        });
                        if icon(ui, I::Layers, "所有保險庫") && !busy {
                            target = Some(Target::Tabs);
                        }
                    });
                ui.row()
                    .items_center()
                    .gap(8)
                    .w_fill()
                    .h(42)
                    .rounded(21)
                    .px(10)
                    .bg(graphite::strong(t))
                    .children(|ui| {
                        ui.icon(I::LockKeyhole)
                            .square(16)
                            .text_color(t.muted_foreground);
                        submit = ui
                            .text_input(&mut p.unlock.password)
                            .unframed()
                            .password()
                            .revealable()
                            .autofocus()
                            .disabled(busy)
                            .aria_label(tr("主密碼"))
                            .placeholder(tr("主密碼"))
                            .w_fill()
                            .submitted();
                        submit |= ui
                            .button(tr("解鎖保險庫"))
                            .icon(I::ChevronRight)
                            .icon_only()
                            .small()
                            .primary()
                            .loading(busy)
                            .disabled(p.unlock.password.is_empty())
                            .tooltip(tr("解鎖保險庫"))
                            .clicked();
                    });
                if second {
                    let label = tr(if self.device_code {
                        "裝置驗證碼"
                    } else {
                        "驗證碼"
                    });
                    submit |= ui
                        .text_input(&mut p.unlock.code)
                        .w_fill()
                        .password()
                        .disabled(busy)
                        .placeholder(label)
                        .aria_label(label)
                        .submitted();
                }
                if error {
                    ui.text(tr(&self.error))
                        .text_color(t.danger)
                        .text_sm()
                        .w_fill()
                        .truncate()
                        .tooltip(tr(&self.error));
                }
                ui.row().items_center().gap(5).w_fill().children(|ui| {
                    if self.ticket.is_some() {
                        hello = ui
                            .button("Windows Hello")
                            .icon(I::ShieldCheck)
                            .small()
                            .ghost()
                            .disabled(busy)
                            .clicked();
                    } else if p.anchor.is_some() {
                        if ui
                            .button(tr("複製新密碼"))
                            .icon(I::Shuffle)
                            .small()
                            .ghost()
                            .disabled(busy)
                            .clicked()
                        {
                            target = Some(Target::Generate);
                        }
                    } else if ui
                        .button(tr("命令面板"))
                        .small()
                        .ghost()
                        .disabled(busy)
                        .clicked()
                    {
                        p.unlock = Unlock {
                            commands: true,
                            ..Default::default()
                        };
                        p.query = ">".into();
                        self.epoch += 1;
                    }
                    ui.spacer();
                    if self.server != 4
                        && cache::path(self.address(), &self.email)
                            .is_some_and(|path| path.is_file())
                    {
                        offline = icon(ui, I::WifiOff, "以主密碼離線開啟（唯讀）");
                    }
                    if ui
                        .button(tr("更多解鎖選項"))
                        .small()
                        .ghost()
                        .disabled(busy)
                        .clicked()
                    {
                        self.browser.unlock_options = true;
                        target = Some(Target::Resume);
                    }
                });
            });
        if !busy && self.idle() {
            if hello {
                p.unlock.hello = true;
                self.hello_login();
            } else if (submit || offline)
                && (!p.unlock.password.is_empty()
                    || (self.server == 4 && !self.local.keyfile.as_os_str().is_empty()))
            {
                self.password.zeroize();
                self.code.zeroize();
                self.password = std::mem::take(&mut *p.unlock.password);
                self.code = std::mem::take(&mut *p.unlock.code);
                self.login(offline);
            }
            p.unlock.waiting = self.pending.is_some();
            if p.unlock.waiting {
                ui.request_repaint();
            }
        }
        self.run_palette(ui, p, target);
    }

    pub(super) fn tray_menu(&self, ui: &mut Ui<'_>, p: &mut Palette) -> Option<Target> {
        if ui.take_key(Key::Escape) {
            return Some(Target::Dismiss);
        }
        let t = ui.theme();
        let mut chosen = None;
        let (name, host) = self.account_identity(self.index);
        let live = self.connection.is_some() && !self.locked && !self.browser.editing();
        if !live {
            p.resize(ui, 400, 164);
        }
        ui.column()
            .fill()
            .p(12)
            .gap(9)
            .rounded(frame::RADIUS)
            .border(1, t.border)
            .bg(t.surface)
            .children(|ui| {
                ui.row()
                    .items_center()
                    .w_fill()
                    .h(44)
                    .gap(9)
                    .px(4)
                    .children(|ui| {
                        chrome::account_avatar(ui, &name, 34);
                        ui.column().w_fill().gap(1).children(|ui| {
                            ui.text(if live { &name } else { "Bloodwarden" })
                                .font_semibold()
                                .w_fill()
                                .truncate();
                            ui.text(if live { &host } else { tr("開啟保險庫") })
                                .text_sm()
                                .muted()
                                .w_fill()
                                .truncate();
                        });
                        if live && icon(ui, I::Lock, "鎖定所有保險庫") {
                            chosen = Some(Target::Lock);
                        }
                    });
                if let Some(c) = self.connection.as_ref().filter(|_| live) {
                    let enter = ui.take_key(Key::Enter);
                    let up = ui.take_key(Key::Up);
                    let down = ui.take_key(Key::Down);
                    let tab = ui.take_key(Key::Tab);
                    ui.row()
                        .h(36)
                        .px(10)
                        .gap(8)
                        .w_fill()
                        .items_center()
                        .rounded(18)
                        .bg(graphite::strong(t))
                        .children(|ui| {
                            ui.icon(I::Search).square(16).text_color(t.ring);
                            if ui
                                .text_input(&mut p.query)
                                .w_fill()
                                .unframed()
                                .clearable()
                                .autofocus()
                                .placeholder(crate::lang::localized!(
                                    "搜尋此保險庫",
                                    "Search this vault",
                                    "搜索此密码库"
                                ))
                                .aria_label(tr("搜尋登入帳號"))
                                .response()
                                .changed()
                            {
                                p.selected = 0;
                            }
                        });
                    let site_height = self.site_rows(ui, p, &mut chosen);
                    let ssh = self.dev.ssh_status(&c.vault);
                    let old = p.shelf;
                    ui.segmented(&mut p.shelf)
                        .w_fill()
                        .aria_label(tr("項目"))
                        .children(|g| {
                            g.item(0, tr("我的最愛"));
                            g.item(1, tr("動態驗證碼"));
                            g.item(2, tr("最近使用"));
                        });
                    if old != p.shelf {
                        p.query.clear();
                        p.selected = 0;
                    }
                    let mut items = Browser {
                        search: p.query.clone(),
                        ..Default::default()
                    }
                    .rank_items(&c.vault, true);
                    if p.query.trim().is_empty() {
                        match p.shelf {
                            0 => items.retain(|(_, i)| i.favorite),
                            1 => items.retain(|(_, i)| !i.get("totp").is_empty()),
                            _ => items.sort_by_key(|(_, i)| std::cmp::Reverse(i.modified)),
                        }
                        items.truncate(6);
                    }
                    if up || ui.input().scroll > 0. {
                        p.selected = p.selected.saturating_sub(1);
                    }
                    if down || ui.input().scroll < 0. {
                        p.selected += 1;
                    }
                    p.selected = p.selected.min(items.len().saturating_sub(1));
                    let visible = if site_height > 0 { 3 } else { 6 };
                    let height = items.len().clamp(1, visible) as i32 * 46;
                    p.resize(
                        ui,
                        400,
                        248 + height + site_height + if ssh.is_some() { 43 } else { 0 },
                    );
                    ui.column().w_fill().h(height).gap(2).children(|ui| {
                        if items.is_empty() && !p.query.trim().is_empty() {
                            empty_search(ui, height);
                        } else if items.is_empty() {
                            let empty = match p.shelf {
                                0 => crate::lang::localized!(
                                    "還沒有我的最愛",
                                    "No favorites yet",
                                    "暂无收藏"
                                ),
                                1 => crate::lang::localized!(
                                    "還沒有動態驗證碼",
                                    "No verification codes yet",
                                    "暂无动态验证码"
                                ),
                                _ => tr("沒有符合的項目").to_owned(),
                            };
                            ui.spacer();
                            ui.text(empty)
                                .muted()
                                .text_sm()
                                .w_fill()
                                .text_align(crate::blood::Align::Center);
                            ui.spacer();
                        }
                        for (n, (_, i)) in items
                            .iter()
                            .enumerate()
                            .skip(p.selected.saturating_sub(visible - 1))
                            .take(visible)
                        {
                            let selected = p.selected == n;
                            let bg = if selected { t.selection } else { t.surface };
                            let (_, hit) = ui
                                .row()
                                .items_center()
                                .h(44)
                                .px(9)
                                .gap(7)
                                .w_fill()
                                .rounded(9)
                                .bg(bg)
                                .border(i32::from(selected), t.ring.alpha(0.24))
                                .hover(|s| s.bg(bg.mix(t.accent, 0.08)))
                                .children_with_response(|ui| {
                                    graphite::tile(ui, i, 28);
                                    ui.column().w_fill().gap(0).children(|ui| {
                                        let title =
                                            ui.text(&i.name).w_fill().truncate().tooltip(&i.name);
                                        if selected {
                                            title.font_semibold();
                                        }
                                        if !i.get("username").is_empty() {
                                            ui.text(i.get("username"))
                                                .w_fill()
                                                .text_sm()
                                                .muted()
                                                .truncate();
                                        }
                                    });
                                    if p.shelf == 1
                                        && p.query.is_empty()
                                        && let Some((code, _, _)) = tools::otp(i.get("totp"))
                                    {
                                        ui.text(code).mono();
                                        ui.request_repaint_after(Duration::from_secs(1));
                                        if icon(ui, I::Copy, "複製驗證碼") {
                                            chosen = Some(Target::Copy(self.index, i.id, "totp"));
                                        }
                                    } else {
                                        if !i.get("username").is_empty()
                                            && icon(ui, I::User, "複製帳號")
                                        {
                                            chosen =
                                                Some(Target::Copy(self.index, i.id, "username"));
                                        }
                                        if !i.get("password").is_empty()
                                            && icon(ui, I::Key, "複製密碼")
                                        {
                                            chosen =
                                                Some(Target::Copy(self.index, i.id, "password"));
                                        }
                                    }
                                    if icon(ui, I::More, "更多操作") {
                                        chosen = Some(Target::Actions(self.index, i.id));
                                    }
                                });
                            if chosen.is_none() && (hit.clicked() || selected && (tab || enter)) {
                                chosen = Some(Target::Actions(self.index, i.id));
                            }
                        }
                    });
                    ui.row().items_center().w_fill().gap(4).children(|ui| {
                        if !c.session.offline()
                            && !self.watch.stale
                            && !self.watch.checking
                            && ui
                                .button(tr("新增登入資料"))
                                .small()
                                .ghost()
                                .icon(I::Plus)
                                .clicked()
                        {
                            chosen = Some(Target::Create(1));
                        }
                        if ui
                            .button(tr("密碼產生器"))
                            .icon(I::Shuffle)
                            .small()
                            .ghost()
                            .clicked()
                        {
                            chosen = Some(Target::Generator);
                        }
                        ui.spacer();
                        if !c.vault.local
                            && !c.session.offline()
                            && icon(ui, I::Link, "建立分享連結")
                        {
                            chosen = Some(Target::Send);
                        }
                        if icon(ui, I::ShieldCheck, "密碼健檢") {
                            chosen = Some(Target::Audit(health::Filter::All));
                        }
                    });
                    if let Some(status) = ssh {
                        let (_, hit) = ui
                            .row()
                            .items_center()
                            .w_fill()
                            .rounded(8)
                            .px(9)
                            .gap(8)
                            .h(34)
                            .bg(graphite::panel(t))
                            .hover(|s| s.bg(t.selection))
                            .children_with_response(|ui| {
                                ui.icon(I::Terminal).square(15);
                                ui.text("SSH Agent").text_sm().font_medium();
                                ui.spacer();
                                ui.text(status).text_sm().muted();
                                ui.icon(I::ChevronRight)
                                    .square(14)
                                    .text_color(t.muted_foreground);
                            });
                        if hit.clicked() {
                            chosen = Some(Target::Developer);
                        }
                    }
                } else if ui.button(tr("開啟保險庫")).w_fill().clicked() {
                    chosen = Some(Target::Resume);
                }
                ui.separator();
                ui.row().items_center().gap(6).w_fill().children(|ui| {
                    if self.can_sync() && icon(ui, I::Refresh, "立即同步") {
                        chosen = Some(Target::Sync);
                    }
                    if let Some(c) = self.connection.as_ref().filter(|_| live) {
                        let status = if c.session.offline() {
                            tr("唯讀").to_owned()
                        } else if c.sync.error.is_some() {
                            tr("同步失敗 · 將重試").into()
                        } else if !self.auto_sync {
                            tr("自動同步已暫停").into()
                        } else if c.sync.running() {
                            tr("同步中").into()
                        } else if c.vault.local {
                            tr("自動同步").into()
                        } else {
                            crate::lang::localized!(
                                "同步檢查 · {} 秒前",
                                "Checked {}s ago",
                                "同步检查 · {} 秒前",
                                c.sync.last.elapsed().as_secs()
                            )
                        };
                        ui.text(status).text_sm().muted().w_fill().truncate();
                        ui.request_repaint_after(Duration::from_secs(1));
                    } else {
                        ui.spacer();
                    }
                    if icon(ui, I::WindowRestore, "顯示 Bloodwarden") {
                        chosen = Some(Target::Resume);
                    }
                    if live && icon(ui, I::Gear, "設定") {
                        chosen = Some(Target::Settings);
                    }
                    if icon(ui, I::Power, "結束 Bloodwarden") {
                        chosen = Some(Target::Quit);
                    }
                });
            });
        chosen
    }
}
