use super::*;
use crate::lang::localized;

impl Bloodwarden {
    pub(super) fn site_rows(
        &self,
        ui: &mut Ui<'_>,
        p: &Palette,
        chosen: &mut Option<Target>,
    ) -> i32 {
        if !p.query.trim().is_empty() {
            return 0;
        }
        let t = ui.theme();
        let Some(c) = self.connection.as_ref() else {
            return 0;
        };
        if p.failed
            || p.site
                .as_ref()
                .is_some_and(|s| s.expired() || !self.can_fill_from(self.index))
        {
            ui.row()
                .w_fill()
                .items_center()
                .h(30)
                .gap(8)
                .children(|ui| {
                    ui.icon(I::Refresh)
                        .square(14)
                        .text_color(t.muted_foreground);
                    ui.text(tr("填入中止，請回到原欄位再試一次。"))
                        .text_sm()
                        .muted()
                        .w_fill()
                        .truncate();
                });
            return 39;
        }
        let Some(site) = p.site.as_ref() else {
            return 0;
        };
        ui.request_repaint_after(Duration::from_secs(1));
        let mut matches: Vec<_> = c
            .vault
            .items
            .iter()
            .filter(|i| site.items.contains(&i.id))
            .collect();
        if matches.is_empty() {
            return 0;
        }
        matches.sort_by_key(|i| !i.favorite);
        let height = matches.len().min(3) as i32 * 46;
        ui.column()
            .w_fill()
            .p(7)
            .rounded(11)
            .gap(4)
            .bg(graphite::panel(t))
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .px(6)
                    .gap(6)
                    .h(22)
                    .children(|ui| {
                        ui.icon(I::Link).square(14).text_color(t.muted_foreground);
                        ui.text(&site.origin)
                            .text_sm()
                            .font_semibold()
                            .w_fill()
                            .truncate()
                            .tooltip(&site.origin);
                        ui.text(localized!("點選填入", "Click to fill", "点选填入"))
                            .text_sm()
                            .muted();
                    });
                ui.scroll().w_fill().h(height).gap(2).children(|ui| {
                    for i in matches {
                        let (_, hit) = ui
                            .row()
                            .w_fill()
                            .h(44)
                            .items_center()
                            .px(7)
                            .gap(9)
                            .rounded(8)
                            .hover(|s| s.bg(t.selection))
                            .children_with_response(|ui| {
                                graphite::tile(ui, i, 30);
                                ui.column().gap(0).w_fill().children(|ui| {
                                    ui.text(&i.name).w_fill().truncate().font_medium();
                                    ui.text(i.get("username"))
                                        .text_sm()
                                        .muted()
                                        .w_fill()
                                        .truncate();
                                });
                                ui.icon(I::ChevronRight)
                                    .square(15)
                                    .text_color(t.muted_foreground);
                            });

                        if hit.clicked() {
                            *chosen = Some(Target::Site(i.id));
                        }
                    }
                });
            });
        height + 49
    }
    pub(super) fn tray_save(&mut self, ui: &mut Ui<'_>, mut p: Palette) {
        let t = ui.theme();
        if p.saving {
            let success = self.pending.is_none() && self.error.is_empty();
            if success
                && p.saved_at.get_or_insert_with(Instant::now).elapsed()
                    >= Duration::from_millis(1200)
            {
                return;
            }
            p.resize(ui, 400, if self.error.is_empty() { 62 } else { 120 });
            let mut done = ui.take_key(Key::Escape);
            ui.column()
                .fill()
                .rounded(frame::RADIUS)
                .border(1, t.border)
                .bg(t.surface)
                .p(16)
                .gap(8)
                .children(|ui| {
                    if success {
                        ui.row()
                            .items_center()
                            .w_fill()
                            .gap(10)
                            .h(28)
                            .children(|ui| {
                                ui.icon(I::ShieldCheck).square(18);
                                ui.text(localized!("已儲存", "Saved", "已保存"))
                                    .font_medium();
                                ui.text(&self.email).muted().text_sm().w_fill().truncate();
                            });
                        ui.request_repaint_after(Duration::from_millis(150));
                    } else if self.pending.is_some() {
                        ui.text(localized!("正在儲存…", "Saving…", "正在保存…"))
                            .font_medium();
                        ui.request_repaint_after(Duration::from_millis(50));
                    } else {
                        ui.text(tr(&self.error))
                            .w_fill()
                            .text_sm()
                            .text_color(t.danger);
                        done |= ui
                            .button(localized!("關閉", "Close", "关闭"))
                            .small()
                            .clicked();
                    }
                });
            if !done {
                self.palette = Some(p);
            }
            return;
        }
        let (Some(req), Some(c)) = (&self.bridge.request, &self.connection) else {
            return;
        };
        let Some(save) = &req.save else { return };
        let left = req.until.saturating_duration_since(Instant::now());
        if left.is_zero() || ui.take_key(Key::Escape) || !req.needs_prompt(&c.vault) {
            self.bridge.request = None;
            return;
        }
        let blocked = left > Duration::from_millis(89300)
            || c.session.offline()
            || self.watch.stale
            || self.watch.checking
            || self.pending.is_some()
            || self.browser.editing()
            || self.locked
            || self.dev.busy()
            || self.last.elapsed() >= self.desktop.time.idle();
        ui.request_repaint_after(Duration::from_millis(250));
        let matches = req.targets(&c.vault).collect::<Vec<_>>();
        let new = matches.is_empty();
        let height = matches.len().min(3) as i32 * 50;
        p.resize(ui, 440, 218 + height);
        let mut cancel = false;
        let mut choice = None;
        ui.column()
            .fill()
            .rounded(frame::RADIUS)
            .border(1, t.border)
            .bg(t.surface)
            .p(16)
            .gap(10)
            .children(|ui| {
                ui.row().items_center().gap(9).w_fill().children(|ui| {
                    ui.icon(I::Key).square(18);
                    ui.text(tr(if new {
                        "儲存新的登入資料？"
                    } else {
                        "更新已儲存的密碼？"
                    }))
                    .font_semibold()
                    .text_size(17);
                    ui.spacer();
                    ui.text(format!("{}s", left.as_secs())).text_sm().muted();
                });
                ui.column()
                    .w_fill()
                    .rounded(10)
                    .bg(graphite::panel(t))
                    .p(10)
                    .gap(3)
                    .children(|ui| {
                        ui.text(&req.origin)
                            .w_fill()
                            .font_medium()
                            .truncate()
                            .tooltip(&req.origin);
                        if !save.username.is_empty() {
                            ui.text(&save.username)
                                .w_fill()
                                .text_sm()
                                .truncate()
                                .tooltip(&save.username);
                        }
                        ui.text(format!("{}  ·  {}", tr("保險庫"), self.email))
                            .text_sm()
                            .muted()
                            .w_fill()
                            .truncate();
                    });
                if !new {
                    ui.scroll().w_fill().h(height).gap(4).children(|ui| {
                        for item in matches {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(8)
                                .h(46)
                                .children(|ui| {
                                    graphite::tile(ui, item, 30);
                                    ui.column().w_fill().gap(0).children(|ui| {
                                        ui.text(&item.name).w_fill().truncate().tooltip(&item.name);
                                        ui.text(item.get("username"))
                                            .text_sm()
                                            .muted()
                                            .w_fill()
                                            .truncate();
                                    });
                                    if !item.editable() {
                                        ui.text(tr("唯讀")).text_sm().muted();
                                    } else if ui
                                        .button(tr("更新密碼"))
                                        .small()
                                        .primary()
                                        .disabled(blocked)
                                        .clicked()
                                    {
                                        choice = Some(Some(item.id));
                                    }
                                });
                        }
                    });
                }
                ui.text(tr("請先確認網站已接受這組登入資料。"))
                    .muted()
                    .text_sm()
                    .w_fill();
                ui.spacer();
                ui.row().w_fill().items_center().gap(9).children(|ui| {
                    ui.spacer();
                    cancel = ui
                        .button(localized!("暫時不要", "Not now", "暂时不要"))
                        .ghost()
                        .clicked();
                    if new
                        && ui
                            .button(tr("儲存登入資料"))
                            .primary()
                            .disabled(blocked)
                            .clicked()
                    {
                        choice = Some(None);
                    }
                });
            });
        if cancel {
            self.bridge.request = None;
            return;
        }
        if let Some(id) = choice
            && !blocked
        {
            let result = req.prepare_save(&c.vault, id);
            self.bridge.request = None;
            p.saving = true;
            match result {
                Ok(item) => self.change(Change::Save(Box::new(item))),
                Err(e) => self.error = e.to_string(),
            }
            ui.request_repaint();
        }
        self.palette = Some(p);
    }
}
