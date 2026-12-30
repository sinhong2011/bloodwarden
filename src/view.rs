use super::*;
use crate::blood::{Align, IconName as I, Key};
use crate::health::Filter;

fn icon_button(ui: &mut Ui<'_>, icon: I, label: &str) -> bool {
    ui.button(label)
        .ghost()
        .icon(icon)
        .icon_only()
        .tooltip(label)
        .clicked()
}
fn small(ui: &mut Ui<'_>, text: &str) {
    ui.text(text).muted().text_sm().font_medium();
}
pub(crate) fn kind_icon(kind: u8) -> I {
    match kind {
        1 => I::Key,
        2 => I::FileText,
        3 => I::CreditCard,
        4 => I::User,
        5 => I::Terminal,
        6 => I::Wallet,
        7 => I::Card,
        8 => I::Globe,
        _ => I::File,
    }
}
use crate::graphite::{edge, panel, strong, tile};
impl Bloodwarden {
    pub fn signin(&mut self, ui: &mut Ui<'_>) {
        if self.locked {
            if self.browser.unlock_options {
                self.unlock_options_view(ui);
            } else {
                self.unlock_view(ui);
            }
            return;
        }
        let t = ui.theme();
        let (w, h) = ui.window_size();
        let h = h - 60.;
        let busy = self.pending.is_some();

        ui.row().fill().gap(6).px(5).pb(5).children(|ui| {
            let previous = self.server;
            if !self.collapsed {
                ui.column()
                    .w(self.sidebar_width(w).max(260.))
                    .h_fill()
                    .p(12)
                    .gap(5)
                    .children(|ui| {
                        ui.row().h(33).gap(8).items_center().children(|ui| {
                            ui.icon(I::Layers).square(17).text_color(t.ring);
                            ui.text(crate::lang::tr("保險庫來源")).font_semibold();
                        });
                        ui.scroll()
                            .fill()
                            .gap(3)
                            .disabled(busy || self.locked)
                            .children(|ui| {
                                ui.with_theme(t.with_radius(12), |ui| {
                                    self.recent_list(ui);
                                    ui.sidebar_label(crate::lang::tr("本機檔案"));
                                    ui.sidebar_item(&mut self.server, 4, "KeePass")
                                        .icon(I::Database);
                                    ui.sidebar_label(crate::lang::tr("線上帳戶"));
                                    ui.sidebar_item(&mut self.server, 2, "Bitwarden US")
                                        .icon(I::Cloud);
                                    ui.sidebar_item(&mut self.server, 3, "Bitwarden EU")
                                        .icon(I::Cloud);
                                    ui.sidebar_item(
                                        &mut self.server,
                                        1,
                                        crate::lang::tr("自架伺服器"),
                                    )
                                    .icon(I::Server);
                                    ui.sidebar_label(crate::lang::tr("開發環境"));
                                    ui.sidebar_item(&mut self.server, 0, "Kiri")
                                        .icon(I::Terminal);
                                })
                            });
                        if !self.tabs.is_empty()
                            && ui
                                .button(crate::lang::tr("所有保險庫"))
                                .icon(I::Layers)
                                .ghost()
                                .w_fill()
                                .disabled(busy)
                                .clicked()
                        {
                            self.tab_list = true;
                        }
                    });
            }
            if self.connection.is_some() || (self.locked && !self.browser.unlock_options) {
                ui.request_repaint();
                return;
            }
            let form = ui
                .scroll()
                .pane(self.server)
                .fill()
                .rounded(18)
                .bg(panel(t));
            form.children(|ui| {
                ui.column()
                    .w_fill()
                    .min_h(h)
                    .center()
                    .py(20)
                    .children(|ui| {
                        ui.column()
                            .w(460)
                            .px(32)
                            .py(30)
                            .rounded(22)
                            .gap(14)
                            .bg(strong(t))
                            .border(1, edge(t))
                            .disabled(busy)
                            .children(|ui| {
                                if self.collapsed {
                                    ui.segmented(&mut self.server)
                                        .w_fill()
                                        .aria_label(crate::lang::tr("伺服器"))
                                        .children(|g| {
                                            g.item(4, "KeePass");
                                            g.item(2, crate::lang::tr("美國"));
                                            g.item(3, crate::lang::tr("歐洲"));
                                            g.item(1, crate::lang::tr("自架"));
                                            g.item(0, "Kiri");
                                        });
                                }
                                if previous != self.server {
                                    self.password.zeroize();
                                    self.confirm.zeroize();
                                    self.code.zeroize();
                                    self.device_code = false;
                                    self.error.clear();
                                    self.save_cache = false;
                                    self.epoch += 1;
                                }
                                ui.row().w_fill().gap(13).items_center().children(|ui| {
                                    ui.brand(44);
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        ui.text(workspace::source(self.server))
                                            .font_semibold()
                                            .text_size(21);
                                        ui.text(match self.server {
                                            4 => crate::lang::tr("本機 KDBX 檔案"),
                                            0 => crate::lang::tr("Vaultwarden 本機測試環境"),
                                            1 => crate::lang::tr("Bitwarden 或 Vaultwarden"),
                                            _ => crate::lang::tr("登入 Bitwarden 保險庫"),
                                        })
                                        .muted()
                                        .text_sm();
                                    });
                                });
                                ui.column().w_fill().gap(9).children(|ui| {
                                    if self.server == 4 {
                                        file_picker(ui, &mut self.local);
                                    } else if self.server == 1 {
                                        text_field(ui, |ui| {
                                            ui.text_input(&mut self.custom)
                                                .w_fill()
                                                .placeholder("https://vault.example.com")
                                                .aria_label(crate::lang::tr("伺服器網址"));
                                        });
                                    } else {
                                        ui.row().gap(7).children(|ui| {
                                            ui.icon(if self.server == 0 {
                                                I::Server
                                            } else {
                                                I::Cloud
                                            })
                                            .square(15)
                                            .text_color(t.muted_foreground);
                                            small(
                                                ui,
                                                match self.server {
                                                    0 => crate::lang::tr(
                                                        "本機開發專用  ·  127.0.0.1:18880",
                                                    ),
                                                    2 => api::US,
                                                    _ => api::EU,
                                                },
                                            );
                                        });
                                    }
                                });
                                if self.server != 4 {
                                    ui.column().gap(7).w_fill().children(|ui| {
                                        small(ui, crate::lang::tr("電子郵件"));
                                        text_field(ui, |ui| {
                                            let input = ui
                                                .text_input(&mut self.email)
                                                .w_fill()
                                                .large()
                                                .icon(I::Mail)
                                                .aria_label(crate::lang::tr("電子郵件"));
                                            if self.server == 0 {
                                                input.placeholder(crate::lang::tr(
                                                    "輸入 Kiri 測試帳號",
                                                ));
                                            } else {
                                                input.placeholder("name@example.com");
                                            }
                                        });
                                    });
                                }
                                let mut submit = false;
                                ui.column().gap(7).w_fill().children(|ui| {
                                    small(ui, crate::lang::tr("主密碼"));
                                    submit |= text_field(ui, |ui| {
                                        ui.text_input(&mut self.password)
                                            .w_fill()
                                            .large()
                                            .password()
                                            .revealable()
                                            .icon(I::LockKeyhole)
                                            .aria_label(crate::lang::tr("主密碼"))
                                            .submitted()
                                    });
                                });
                                let mut file = None;
                                if self.server == 4 {
                                    if self.local.create {
                                        small(ui, crate::lang::tr("確認主密碼"));
                                        submit |= text_field(ui, |ui| {
                                            ui.text_input(&mut self.confirm)
                                                .w_fill()
                                                .password()
                                                .large()
                                                .aria_label(crate::lang::tr("確認主密碼"))
                                                .submitted()
                                        });
                                    } else {
                                        settings::toggle(
                                            ui,
                                            &mut self.local.write,
                                            crate::lang::tr("允許編輯 KDBX 4（實驗性）"),
                                            "",
                                            true,
                                        );
                                        if self.local.write {
                                            small(
                                                ui,
                                                crate::lang::tr(
                                                    "每次儲存會備份原檔，並將格式更新為 KDBX 4.1。",
                                                ),
                                            );
                                        }
                                    }
                                } else {
                                    ui.column().gap(7).w_fill().children(|ui| {
                                        small(ui, crate::lang::tr("驗證碼（選填）"));
                                        ui.row().w_fill().gap(8).children(|ui| {
                                            submit |= text_field(ui, |ui| {
                                                ui.text_input(&mut self.code)
                                                    .aria_label(crate::lang::tr("驗證碼"))
                                                    .w_fill()
                                                    .placeholder(crate::lang::tr("6 位數驗證碼"))
                                                    .submitted()
                                            });
                                            ui.select(
                                                &mut self.device_code,
                                                &[
                                                    (false, crate::lang::tr("驗證器")),
                                                    (true, crate::lang::tr("新裝置郵件")),
                                                ],
                                            )
                                            .w(142);
                                        });
                                    });
                                    file = cache::path(self.address(), &self.email)
                                        .filter(|p| p.is_file());
                                    settings::toggle(
                                        ui,
                                        &mut self.save_cache,
                                        crate::lang::tr("儲存或更新個人保險庫的加密離線副本"),
                                        "",
                                        true,
                                    );
                                }
                                if !self.error.is_empty() {
                                    ui.text(crate::lang::tr(&self.error))
                                        .text_color(t.danger)
                                        .w_fill();
                                }
                                let title = if self.server == 4 {
                                    if self.local.create {
                                        crate::lang::tr("建立 KeePass 保險庫")
                                    } else {
                                        crate::lang::tr("開啟 KeePass")
                                    }
                                } else {
                                    crate::lang::tr("登入")
                                };
                                if (ui
                                    .button(title)
                                    .primary()
                                    .large()
                                    .w_fill()
                                    .loading(busy)
                                    .clicked()
                                    || submit)
                                    && !busy
                                {
                                    self.login(false);
                                }
                                if let Some(path) = file {
                                    ui.row().w_fill().gap(6).children(|ui| {
                                        if ui
                                            .button(crate::lang::tr("以主密碼離線開啟（唯讀）"))
                                            .w_fill()
                                            .outline()
                                            .icon(I::WifiOff)
                                            .clicked()
                                        {
                                            self.login(true);
                                        }
                                        if icon_button(
                                            ui,
                                            I::Trash,
                                            crate::lang::tr("刪除此裝置的離線副本"),
                                        ) {
                                            if std::fs::remove_file(path).is_ok() {
                                                self.save_cache = false;
                                                ui.toast(crate::lang::tr("已移除本機副本"));
                                            } else {
                                                self.error =
                                                    crate::lang::tr("無法移除本機副本").into();
                                            }
                                        }
                                    });
                                }
                                ui.text(crate::lang::localized!(
                                    "閒置 {} 分鐘後鎖定  ·  剪貼簿保留 {} 秒",
                                    "Lock after {} min  ·  Clear clipboard after {}s",
                                    "空闲 {} 分钟后锁定  ·  剪贴板保留 {} 秒",
                                    self.desktop.time.minutes,
                                    self.desktop.time.seconds
                                ))
                                .muted()
                                .text_sm()
                                .w_fill()
                                .text_align(Align::Center);
                            });
                    });
            });
        });
    }
    pub fn workspace(&mut self, ui: &mut Ui<'_>, v: &Vault) {
        let epoch = self.epoch;
        let t = ui.theme();
        let width = ui.window_size().0;
        let narrow = width
            - if self.collapsed {
                0.
            } else {
                self.sidebar_width(width)
            }
            < 858.;
        let busy = self.pending.is_some() || self.enrolling.is_some();
        let offline = self.connection.as_ref().unwrap().session.offline();

        let mut reload = false;
        let server = self.address().to_owned();
        let section = self.section();
        let mut change = None;
        let b = &mut self.browser;
        if !busy && ui.key_pressed(Key::Escape) {
            if let Some(row) = b.draft.as_mut().and_then(|item| {
                item.staged_files
                    .iter_mut()
                    .find(|r| r.rename_from.is_some())
            }) {
                row.name = row.rename_from.take().unwrap();
            } else {
                if b.cloud.take().is_none()
                    && b.review.take().is_none()
                    && b.forget.take().is_none()
                    && b.file_prompt.take().is_none()
                    && b.draft.take().is_none()
                    && b.folder.take().is_none()
                    && b.confirm.take().is_none()
                {
                    b.search.clear();
                    b.reveal = false;
                }
                self.error.clear();
            }
        }
        let editing = b.editing();
        let blocked = self.watch.stale || self.watch.checking;
        if !offline && !blocked && !busy && !editing {
            if ui.shortcut_pressed(Shortcut::command('n')) {
                b.create_kind(1);
            } else if ui.shortcut_pressed(Shortcut::command('n').shift()) {
                b.create_kind(2);
            }
        }
        if (v.local || !offline) && !busy && !editing && ui.shortcut_pressed(Shortcut::command('r'))
        {
            change = Some(Change::Sync);
        }
        let mut sidebar_action = None;
        // Keep the splitter inside the rounded window frame. Let the outer
        // surface paint the gutter all the way around both panes.
        ui.row().fill().px(5).pb(4).children(|ui| {
            let mut content = |app: &mut Self, ui: &mut Ui<'_>| {
                if app.epoch != epoch || app.connection.is_none() {
                    return;
                }
                let b = &mut app.browser;
                ui.column()
                    .pane((
                        &b.page,
                        b.draft.is_some(),
                        b.folder.is_some(),
                        b.cloud.is_some(),
                        b.review.is_some(),
                    ))
                    .fill()
                    .gap(8)
                    .p(4)
                    .disabled(busy)
                    .children(|ui| {
                        if app.watch.stale {
                            ui.row()
                                .w_fill()
                                .px(10)
                                .py(7)
                                .gap(9)
                                .rounded(7)
                                .items_center()
                                .bg(t.surface.mix(t.warning, 0.13))
                                .children(|ui| {
                                    ui.icon(I::Refresh).text_color(t.warning).square(16);
                                    ui.text(if !app.watch.issue.is_empty() {
                                        app.watch.issue.as_str()
                                    } else if editing {
                                        crate::lang::tr("外部檔案已變更。草稿仍在，已暫停儲存。")
                                    } else {
                                        crate::lang::tr("外部檔案已變更，正在重新載入。")
                                    })
                                    .text_sm()
                                    .w_fill();
                                    if app.watch.issue.is_empty()
                                        && let Some(draft) = &b.draft
                                        && ui
                                            .button(crate::lang::tr("保留草稿並同步"))
                                            .small()
                                            .primary()
                                            .clicked()
                                    {
                                        change = Some(Change::RefreshDraft(
                                            draft.id,
                                            draft.folder.clone(),
                                        ));
                                    }
                                    if editing
                                        && app.watch.issue.is_empty()
                                        && ui
                                            .button(crate::lang::tr("放棄變更並重讀"))
                                            .small()
                                            .outline()
                                            .clicked()
                                    {
                                        reload = true;
                                    }
                                    if !editing
                                        && ui
                                            .button(crate::lang::tr("重試"))
                                            .small()
                                            .outline()
                                            .clicked()
                                    {
                                        change = Some(Change::Sync);
                                    }
                                });
                        }
                        if !app.error.is_empty() {
                            ui.row().w_fill().gap(5).children(|ui| {
                                ui.text(crate::lang::tr(&app.error))
                                    .text_color(t.danger)
                                    .w_fill();
                                if icon_button(ui, I::Close, crate::lang::tr("關閉提示")) {
                                    app.error.clear();
                                }
                            });
                        }
                        if let Some(p) = &mut b.cloud {
                            let mut close = false;
                            change = p.draw(
                                ui,
                                app.connection.as_ref().unwrap(),
                                &mut app.clipboard,
                                &server,
                                &mut close,
                            );
                            if close {
                                b.cloud = None;
                            }
                        } else if b.review.is_some() {
                            change = b.review_panel(ui, v, &mut app.clipboard, offline || blocked);
                        } else if let Some(form) = &mut b.folder {
                            let (op, cancel) = form.draw(ui, blocked);
                            change = op;
                            if cancel {
                                b.folder = None;
                            }
                        } else if let Some(item) = &mut b.draft {
                            let (save, cancel) = editor(ui, v, item, blocked, &mut b.editor_focus);
                            if save {
                                change = Some(Change::Save(item.clone()));
                            }
                            if cancel {
                                b.draft = None;
                                app.error.clear();
                            }
                        } else if b.page == Page::Generator {
                            generator(ui, &mut b.generator, &mut b.generated, &mut app.clipboard);
                        } else if b.page == Page::Codes {
                            change = b.codes_page(ui, v, &mut app.clipboard, offline || blocked);
                        } else if b.page == Page::Audit {
                            change = b.health_page(ui, v, &mut app.clipboard, offline || blocked);
                        } else {
                            ui.row().fill().gap(16).children(|ui| {
                                if let Some((id, command)) =
                                    b.list(ui, v, narrow, &section, offline || blocked)
                                    && let Some(i) = v.get(id)
                                {
                                    change = b.run_item_command(ui, &mut app.clipboard, i, command);
                                }

                                if let Some(item) = b.selected.and_then(|id| v.get(id)) {
                                    ui.key(item.id, |ui| {
                                        change = b
                                            .detail(
                                                ui,
                                                v,
                                                item,
                                                &mut app.clipboard,
                                                offline || blocked,
                                            )
                                            .or(change.take());
                                    });
                                } else {
                                    ui.column().fill().center().gap(12).children(|ui| {
                                        ui.icon(I::Search)
                                            .square(32)
                                            .text_color(t.muted_foreground);
                                        ui.heading(b.empty_message(v));
                                        if b.page != Page::Audit
                                            && !offline
                                            && !blocked
                                            && b.search.is_empty()
                                            && ui
                                                .button(crate::lang::tr("新增項目"))
                                                .primary()
                                                .icon(I::Plus)
                                                .clicked()
                                        {
                                            b.new_item();
                                        }
                                        if !offline
                                            && !blocked
                                            && !busy
                                            && matches!(
                                                b.page,
                                                Page::All
                                                    | Page::Kind(1)
                                                    | Page::Personal
                                                    | Page::Folder(_)
                                                    | Page::Favorites
                                            )
                                            && let Some(prefill) =
                                                palette::LoginPrefill::parse(&b.search)
                                            && ui
                                                .button(crate::lang::tr("新增登入資料"))
                                                .icon(I::Plus)
                                                .tooltip(&prefill.name)
                                                .clicked()
                                        {
                                            prefill.start(b);
                                        }
                                        if !b.search.is_empty()
                                            && ui.button(crate::lang::tr("清除搜尋")).clicked()
                                        {
                                            b.search.clear();
                                        }
                                    });
                                }
                            });
                        }
                    });
            };
            if self.collapsed {
                content(self, ui);
            } else {
                let old = self.sidebar_width(width);
                let mut size = old;
                graphite::split(
                    self,
                    ui,
                    &mut size,
                    180,
                    Self::sidebar_limit(width),
                    |app, ui| {
                        ui.column().fill().gap(5).px(8).pt(8).pb(4).children(|ui| {
                            let nav_theme = t.with_radius(8);
                            ui.with_theme(nav_theme, |ui| {
                                ui.scroll()
                                    .fill()
                                    .gap(2)
                                    .pr(9)
                                    .disabled(busy || editing)
                                    .children(|ui| {
                                        sidebar_action =
                                            app.browser.sidebar(ui, v, offline || blocked);
                                    });
                            });
                            app.account_card(ui);
                        });
                    },
                    content,
                );
                if size != old {
                    self.desktop.resize_sidebar(size.round() as u32);
                }
            }
        });
        if self.epoch != epoch || self.connection.is_none() {
            return;
        }
        if let Some(action) = sidebar_action {
            self.sidebar_action(ui, action);
        }

        if reload {
            self.change(Change::Sync);
        } else if let Some(change) = change
            && !busy
        {
            self.change(change);
        }
    }
}

impl Browser {
    pub(crate) fn empty_message(&self, v: &Vault) -> &'static str {
        use crate::lang::tr;
        if !self.search.is_empty() {
            return tr("沒有符合的項目");
        }
        if self.page != Page::Audit {
            return tr("這裡還沒有項目");
        }
        if self.audit == Filter::Breached {
            let (done, total) = breach::coverage(v);
            if self.scan.progress().is_some() {
                return tr("正在比對密碼…");
            }
            if total == 0 {
                return tr("沒有可檢查的密碼");
            }
            if done < total {
                return tr("請先執行密碼洩漏檢查");
            }
            return tr("本次比對未找到洩漏紀錄");
        }
        tr("這個分類沒有健檢結果")
    }
    fn audit_picker(&mut self, ui: &mut Ui<'_>, v: &Vault) {
        let date = health::today();
        let mut options = Vec::new();
        for filter in Filter::CATEGORIES {
            let count = v.items.iter().filter(|i| filter.matches(i, date)).count();
            let label = if filter == Filter::Breached && breach::coverage(v).0 == 0 {
                format!("{}  ·  —", filter.title())
            } else {
                format!("{}  ·  {count}", filter.title())
            };
            options.push((filter, label));
        }
        if matches!(self.audit, Filter::SameLogin(_) | Filter::SamePassword(_)) {
            options.push((self.audit, self.audit.title().to_string()));
        }
        let prev = self.audit;
        ui.select(&mut self.audit, &options)
            .aria_label(crate::lang::tr("健檢篩選"))
            .w_fill();
        if prev != self.audit {
            self.select(None);
            self.reveal_selection = true;
        }
    }
    pub(crate) fn toolbar(
        &mut self,
        ui: &mut Ui<'_>,
        left: i32,
        v: &Vault,
        offline: bool,
        change: &mut Option<Change>,
    ) -> bool {
        let t = ui.theme();
        let mut palette = false;
        let width = (ui.window_size().0 as i32 - left - 468).clamp(240, 380);
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            if !offline {
                self.new_menu(ui, v.local);
            }
            ui.spacer();
            let (_, trigger) = ui
                .row()
                .w(width)
                .h(34)
                .px(12)
                .items_center()
                .rounded(17)
                .bg(strong(t))
                .border(1, edge(t))
                .gap(8)
                .hover(|s| s.bg(t.foreground.alpha(0.14)))
                .children_with_response(|ui| {
                    ui.icon(I::Search).square(15).text_color(t.muted_foreground);
                    ui.text(crate::lang::localized!(
                        "搜尋項目或執行命令",
                        "Find items or run commands",
                        "搜索项目或执行命令"
                    ))
                    .text_sm()
                    .muted()
                    .w_fill()
                    .truncate();
                    ui.row()
                        .px(6)
                        .py(2)
                        .rounded(5)
                        .bg(t.foreground.alpha(0.08))
                        .children(|ui| {
                            ui.text("Ctrl+K").text_sm().muted();
                        });
                });

            palette = trigger.clicked();
            ui.spacer();
            if let Some(i) = self.selected.and_then(|id| v.get(id)) {
                ui.row()
                    .px(9)
                    .rounded(17)
                    .bg(strong(t))
                    .border(1, edge(t))
                    .h(34)
                    .gap(4)
                    .items_center()
                    .children(|ui| {
                        if icon_button(
                            ui,
                            if self.reveal { I::EyeOff } else { I::Eye },
                            if self.reveal {
                                crate::lang::tr("隱藏機密欄位")
                            } else {
                                crate::lang::tr("顯示機密欄位")
                            },
                        ) {
                            self.reveal = !self.reveal;
                        }
                        if !offline && i.editable() {
                            if icon_button(
                                ui,
                                I::Star,
                                if i.favorite {
                                    crate::lang::tr("移除最愛")
                                } else {
                                    crate::lang::tr("加入最愛")
                                },
                            ) {
                                let mut updated = i.clone();
                                updated.favorite = !i.favorite;
                                *change = Some(Change::Save(Box::new(updated)));
                            }
                            if ui
                                .button(crate::lang::tr("編輯"))
                                .icon(I::Edit)
                                .ghost()
                                .icon_only()
                                .tooltip(crate::lang::tr("編輯"))
                                .clicked()
                            {
                                self.reveal = false;
                                self.draft = Some(Box::new(i.clone()));
                                self.confirm = None;
                            }
                        }
                        if !offline && i.can_move() {
                            let actions = if i.deleted {
                                &[(Action::Restore, I::Undo)][..]
                            } else if i.archived {
                                &[(Action::Unarchive, I::Archive)][..]
                            } else if v.local {
                                &[(Action::Trash, I::Trash)][..]
                            } else {
                                &[(Action::Archive, I::Archive), (Action::Trash, I::Trash)][..]
                            };
                            for &(action, icon) in actions {
                                if icon_button(ui, icon, action.label()) {
                                    self.confirm = Some(action);
                                }
                            }
                        }
                    });
            }
        });
        palette
    }
    fn search_filters(&mut self, ui: &mut Ui<'_>) -> bool {
        use crate::lang::tr;
        let choices: &[(&[&str], _, _)] = &[
            (
                &["is:favorite", "is:fav", "is:starred"],
                "我的最愛",
                I::Star,
            ),
            (
                &["has:otp", "has:code", "has:2fa"],
                "有動態驗證碼",
                I::Timer,
            ),
            (&["has:attachment"], "有附件", I::Paperclip),
            (&["has:passkey"], "有通行金鑰", I::Key),
            (&["is:reused"], "重複使用的密碼", I::ShieldCheck),
        ];
        let matches = |part: &str, aliases: &[&str]| {
            aliases.iter().any(|token| part.eq_ignore_ascii_case(token))
        };
        let known = |part: &str| choices.iter().any(|(names, _, _)| matches(part, names));
        let filtered = self.search_parts().any(known);
        let t = ui.theme();
        let label = tr("搜尋篩選條件");
        let button = ui
            .button(label)
            .icon(I::Filter)
            .icon_only()
            .small()
            .tooltip(label);
        let trigger = if filtered {
            button.bg(t.selection).text_color(t.ring)
        } else {
            button.ghost()
        }
        .response();
        let mut changed = false;
        ui.dropdown_menu(&trigger)
            .align(Align::End)
            .w(236)
            .children(|ui| {
                for &(names, title, icon) in choices {
                    let active = self.search_parts().any(|p| matches(p, names));
                    let option = ui.menu_item(tr(title)).icon(icon).tooltip(names[0]);
                    let option = if active {
                        option.icon_end(I::Check).text_color(t.ring)
                    } else {
                        option
                    };
                    if option.clicked() {
                        // Prefix new filters so an unfinished quoted phrase cannot absorb them.
                        self.search = if active {
                            self.search_parts()
                                .filter(|p| !matches(p, names))
                                .collect::<Vec<_>>()
                                .join(" ")
                        } else {
                            format!("{} {}", names[0], self.search.trim())
                                .trim_end()
                                .to_owned()
                        };
                        changed = true;
                    }
                }
                if filtered {
                    ui.menu_separator();
                    if ui.menu_item(tr("移除篩選條件")).icon(I::Close).clicked() {
                        self.search = self
                            .search_parts()
                            .filter(|p| !known(p))
                            .collect::<Vec<_>>()
                            .join(" ");
                        changed = true;
                    }
                }
            });
        if changed {
            self.focus_search = true;
            ui.request_repaint();
        }
        changed
    }
    fn list(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        narrow: bool,
        section: &str,
        readonly: bool,
    ) -> Option<(Uuid, item_menu::Command)> {
        let mut command = None;
        let t = ui.theme();
        ui.column()
            .w(if narrow { 248 } else { 300 })
            .bg(panel(t))
            .border(1, edge(t))
            .rounded(12)
            .p(8)
            .h_fill()
            .gap(7)
            .children(|ui| {
                let searched = ui.row().w_fill().items_center().gap(3).children(|ui| {
                    let search = ui
                        .text_input(&mut self.search)
                        .bg(strong(t))
                        .border(1, edge(t))
                        .w_fill()
                        .icon(I::Search)
                        .clearable()
                        .placeholder(crate::lang::tr("搜尋  Ctrl+F"))
                        .aria_label(crate::lang::tr("搜尋保險庫"))
                        .tooltip(crate::lang::tr(
                            "可使用 has:attachment、has:otp、is:favorite 或 #資料夾",
                        ))
                        .response();
                    if std::mem::take(&mut self.focus_search)
                        || ui.shortcut_pressed(Shortcut::command('f'))
                    {
                        ui.focus(&search);
                        ui.select_text(&search, 0..self.search.len());
                    }
                    let searched = self.search_filters(ui) || search.changed();
                    if searched {
                        self.select(None);
                    }
                    if icon_button(ui, I::Sort, crate::lang::tr("反轉排序")) {
                        self.reverse = !self.reverse;
                        self.reveal_selection = true;
                    }
                    searched
                });
                if self.page == Page::Audit {
                    self.audit_picker(ui, v);
                    self.scan_control(ui, v);
                }
                let items = self.matches(v);
                let mut idx = items
                    .iter()
                    .position(|i| Some(i.id) == self.selected)
                    .unwrap_or_default();
                let down = ui.key_pressed(Key::Down);
                let up = ui.key_pressed(Key::Up);
                if down {
                    idx = (idx + 1).min(items.len().saturating_sub(1));
                }
                if up {
                    idx = idx.saturating_sub(1);
                }
                let selected = items.get(idx).map(|i| i.id);
                if self.selected != selected {
                    self.select(selected);
                }
                ui.column().fill().p(0).gap(3).children(|ui| {
                    ui.row()
                        .px(8)
                        .h(28)
                        .gap(10)
                        .items_center()
                        .w_fill()
                        .children(|ui| {
                            ui.text(section)
                                .font_semibold()
                                .text_sm()
                                .w_fill()
                                .truncate();
                            ui.text(crate::lang::localized!(
                                "{} 筆",
                                "{} results",
                                "{} 笔",
                                items.len()
                            ))
                            .text_sm()
                            .muted();
                            small(
                                ui,
                                if !self.search.is_empty() {
                                    crate::lang::tr("符合度")
                                } else if self.page == Page::Audit && self.audit == Filter::Breached
                                {
                                    crate::lang::tr("次數")
                                } else if self.page == Page::Audit
                                    && matches!(
                                        self.audit,
                                        Filter::Old | Filter::Expiring | Filter::SameLogin(_)
                                    )
                                {
                                    crate::lang::tr("日期")
                                } else if self.page == Page::Audit
                                    && matches!(self.audit, Filter::Reused | Filter::Duplicate)
                                {
                                    crate::lang::tr("分組")
                                } else if self.reverse {
                                    "Z – A"
                                } else {
                                    "A – Z"
                                },
                            );
                        });
                    let response = ui.list(items.len()).show(
                        |j| items[j].id,
                        |ui, j| {
                            let i = items[j];
                            let active = Some(i.id) == self.selected;
                            let bg = if active {
                                t.selection
                            } else {
                                t.surface.alpha(0.)
                            };
                            let (_, r) = ui
                                .row()
                                .w_fill()
                                .h(56)
                                .px(9)
                                .gap(10)
                                .items_center()
                                .rounded(9)
                                .bg(bg)
                                .hover(|s| s.bg(bg.mix(t.foreground, 0.05)))
                                .children_with_response(|ui| {
                                    tile(ui, i, 35);
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        let title = ui.text(&i.name).w_fill().truncate();
                                        if active {
                                            title.font_semibold().text_color(t.ring);
                                        }
                                        ui.text(i.subtitle()).text_sm().muted().w_fill().truncate();
                                    });
                                    if self.page == Page::Audit && self.audit == Filter::All {
                                        let (badge, color) = if i.groups.breaches.unwrap_or(0) > 0 {
                                            ("已洩漏", t.danger)
                                        } else if i.weak() {
                                            ("過短", t.warning)
                                        } else if i.groups.reuse.is_some() {
                                            ("重用", t.warning)
                                        } else if i.insecure_site() {
                                            ("HTTP", t.warning)
                                        } else if i.groups.duplicate.is_some() {
                                            ("副本", t.muted_foreground)
                                        } else if i.expiring(health::today()) {
                                            ("到期", t.muted_foreground)
                                        } else if i.old_password(health::today()) {
                                            ("舊密碼", t.muted_foreground)
                                        } else {
                                            ("2FA", t.muted_foreground)
                                        };
                                        ui.text(crate::lang::tr(badge)).text_sm().text_color(color);
                                    }
                                    if !i.attachments.is_empty() {
                                        ui.icon(I::Paperclip)
                                            .square(14)
                                            .text_color(t.muted_foreground);
                                    }
                                    if i.favorite {
                                        ui.icon(I::Star).square(15).text_color(t.warning);
                                    }
                                });

                            if !self.editing()
                                && let Some(c) = item_menu::menu(ui, &r, i, v.local, readonly)
                            {
                                command = Some((i.id, c));
                            }
                            if r.clicked() {
                                self.select(Some(i.id));
                            }
                        },
                    );
                    let reveal = std::mem::take(&mut self.reveal_selection);
                    if (up || down || searched || reveal) && !items.is_empty() {
                        ui.scroll_to_row(&response, idx);
                    }
                });
            });
        command
    }
}

impl Browser {
    fn detail(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        i: &Item,
        clip: &mut Clip,
        offline: bool,
    ) -> Option<Change> {
        let t = ui.theme();
        let mut change = None;
        ui.column().pane(i.id).fill().gap(12).pb(42).children(|ui| {
            if let Some(action) = self.confirm {
                ui.card().w_fill().gap(8).children(|ui| {
                    ui.text(crate::lang::localized!("確定要將「{}」{}？","“{}” — {}?", "确定要将「{}」{}？", i.name, action.label()))
                        .w_fill();
                    ui.row().gap(8).children(|ui| {
                        if ui.button(crate::lang::tr("取消")).clicked() {
                            self.confirm = None;
                        }
                        if ui.button(crate::lang::tr("確認")).primary().clicked() {
                            change = Some(Change::Move(i.id, action));
                            self.confirm = None;
                        }
                    });
                });
            }
            ui.scroll().fill().gap(8).children(|ui| {
                let hero = graphite::identity(ui, v, i);
                if !self.editing()
                    && let Some(cmd) = item_menu::menu(ui, &hero, i, v.local, offline)
                {
                    change = self.run_item_command(ui, clip, i, cmd);
                }
                graphite::credentials(ui, v, i, clip, self.reveal);
                let extra_fields: Vec<(&str, &str, bool)> = vault::fields(i.kind)
                    .iter()
                    .filter(|&&(field, _, _)| {
                        i.kind != 1
                            && field != "password"
                            && field != "totp"
                            && !i.get(field).is_empty()
                    })
                    .map(|&(field, name, secret)| (crate::lang::tr(name), i.get(field), secret))
                    .collect();
                if !extra_fields.is_empty() {
                    fields_card(ui, clip, &extra_fields, self.reveal);
                }
                if !i.custom.is_empty() {
                    let custom_rows: Vec<(&str, &str, bool)> = i
                        .custom
                        .iter()
                        .map(|(name, val, secret)| (name.as_str(), val.as_str(), *secret))
                        .collect();
                    fields_card(ui, clip, &custom_rows, self.reveal);
                }
                if let Some(filter) = graphite::info_card(ui, v, i, clip) {
                    self.show_audit(filter, Some(i.id));
                }
                if i.has_passkey {
                    ui.column()
                        .w_fill()
                        .p(15)
                        .gap(8)
                        .rounded(18)
                        .bg(strong(t))
                        .border(1, edge(t))
                        .children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                ui.icon(I::Key).square(16).text_color(t.ring);
                                ui.text(crate::lang::tr("通行金鑰")).font_semibold();
                            });
                            if i.passkeys.is_empty() {
                                small(ui, crate::lang::tr("此金鑰已過期或格式不支援"));
                            }
                            for c in &i.passkeys {
                                ui.row().w_fill().items_center().gap(10).children(|ui| {
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        ui.text(&c.rp).w_fill().truncate();
                                        ui.text(&c.name).muted().text_sm().w_fill().truncate();
                                    });
                                    ui.badge("ES256");
                                    if !offline
                                        && i.editable()
                                        && icon_button(
                                            ui,
                                            I::Trash,
                                            crate::lang::tr("移除通行金鑰"),
                                        )
                                    {
                                        self.forget = Some(c.idx);
                                    }
                                });
                                if self.forget == Some(c.idx) {
                                    ui.text(crate::lang::tr(
                                        "移除後可能無法登入。請先確認網站有其他登入方式。此操作不會撤銷網站上的登記。",
                                    ))
                                    .w_fill()
                                    .text_sm()
                                    .text_color(t.warning);
                                    ui.row().gap(8).children(|ui| {
                                        if ui.button(crate::lang::tr("取消")).ghost().clicked() {
                                            self.forget = None;
                                        }
                                        if ui
                                            .button(crate::lang::tr("確認移除金鑰"))
                                            .danger()
                                            .disabled(offline || !i.editable())
                                            .clicked()
                                        {
                                            let mut edited = i.clone();
                                            edited.key_edit = Some(passkey::Edit::Remove(c.idx));
                                            change = Some(Change::Save(Box::new(edited)));
                                            self.forget = None;
                                        }
                                    });
                                }
                            }
                        });
                }
                if (v.local || !i.attachments.is_empty() || (!offline && i.editable()))
                    && let Some(op) = files(
                        ui,
                        i,
                        offline || !i.editable(),
                        v.local,
                        offline && !v.local,
                        &mut self.file_prompt,
                    )
                {
                    change = Some(Change::Files(i.id, op));
                }
                if !i.history.is_empty() {
                    ui.column()
                        .w_fill()
                        .rounded(18)
                        .px(16)
                        .py(10)
                        .bg(strong(t))
                        .border(1, edge(t))
                        .children(|ui| {
                            ui.collapsible(crate::lang::tr("密碼歷程")).children(|ui| {
                                for (idx, (date, password)) in i.history.iter().enumerate() {
                                    if idx > 0 {
                                        ui.separator();
                                    }
                                    data_row(
                                        ui,
                                        clip,
                                        date.get(..10).unwrap_or(date),
                                        password,
                                        true,
                                        !self.reveal,
                                    );
                                }
                            });
                        });
                }
                if (i.notes.is_empty() && i.kind == 2) || !i.editable() {
                    ui.column().w_fill().px(12).gap(6).children(|ui| {
                        if i.notes.is_empty() && i.kind == 2 {
                            small(ui, crate::lang::tr("尚無筆記內容"));
                        }
                        if !i.editable() {
                            small(ui, crate::lang::tr("此項目僅供檢視"));
                        }
                    });
                }
            });
        });
        change
    }
}
pub(crate) fn website_row(ui: &mut Ui<'_>, clip: &mut Clip, value: &str) {
    let t = ui.theme();
    let name = crate::lang::tr("網站");
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        ui.icon(I::Globe).square(14).text_color(t.muted_foreground);
        ui.text(name).text_sm().muted().w(108);
        ui.text(value).w_fill().text_color(t.ring);
        if icon_button(
            ui,
            I::Copy,
            &crate::lang::localized!("複製{name}", "Copy {name}", "复制{name}"),
        ) {
            clip.copy(ui, value);
        }
    });
}

fn fields_card(ui: &mut Ui<'_>, clip: &mut Clip, rows: &[(&str, &str, bool)], reveal: bool) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(18)
        .bg(strong(t))
        .border(1, edge(t))
        .gap(0)
        .children(|ui| {
            for (idx, &(name, value, secret)) in rows.iter().enumerate() {
                if idx > 0 {
                    ui.separator();
                }
                let mut copied = false;
                let (_, r) = ui
                    .row()
                    .w_fill()
                    .px(16)
                    .py(11)
                    .gap(12)
                    .items_center()
                    .hover(|s| s.bg(t.foreground.alpha(0.06)))
                    .children_with_response(|ui| {
                        copied = data_row(ui, clip, name, value, secret, secret && !reveal);
                    });

                if !copied && r.clicked() {
                    clip.copy(ui, value);
                }
            }
        });
}

fn data_row(
    ui: &mut Ui<'_>,
    clip: &mut Clip,
    name: &str,
    value: &str,
    secret: bool,
    masked: bool,
) -> bool {
    let mut clicked = false;
    ui.row().w_fill().gap(10).items_center().children(|ui| {
        ui.column().gap(3).w_fill().children(|ui| {
            ui.text(name).text_size(12).font_medium().muted().w_fill();
            let text = ui
                .text(if masked {
                    "••••••••••"
                } else {
                    value
                })
                .w_fill();
            if secret {
                text.mono();
            }
        });
        if icon_button(
            ui,
            I::Copy,
            &crate::lang::localized!("複製{name}", "Copy {name}", "复制{name}"),
        ) {
            clip.copy(ui, value);
            clicked = true;
        }
    });
    clicked
}

fn form_card(ui: &mut Ui<'_>, fields: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(18)
        .p(16)
        .gap(10)
        .bg(panel(t))
        .border(1, edge(t))
        .children(fields);
}

pub(crate) enum EditorFocus {
    Field,
    Files,
}

fn editor(
    ui: &mut Ui<'_>,
    v: &Vault,
    item: &mut Item,
    blocked: bool,
    focus: &mut Option<EditorFocus>,
) -> (bool, bool) {
    use crate::lang::tr;
    let mut cancel = false;
    let mut save = false;
    let mut added_files = false;
    if item.editor_rows.is_none() {
        item.editor_rows = Some(Box::new(crate::item_fields::Rows::from_item(item)));
    }
    if item.staged_files.is_empty() {
        item.staged_files.extend(
            item.attachments
                .iter()
                .map(|(name, _)| attachments::Row::existing(name)),
        );
    }
    let mut t = ui.theme().with_radius(10);
    t.ring = t.foreground.alpha(0.14);
    t.border = t.foreground.alpha(0.1);
    t.surface = t
        .background
        .mix(t.foreground, if t.is_dark() { 0.105 } else { 0.01 });
    ui.with_theme(t, |ui| {
        ui.column().fill().items_center().children(|ui| {
            ui.column().fill().max_w(696).gap(10).children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .px(12)
                    .py(6)
                    .gap(12)
                    .children(|ui| {
                        tile(ui, item, 40);
                        ui.text(if item.id.is_nil() {
                            tr("新增項目")
                        } else {
                            tr("編輯項目")
                        })
                        .font_bold()
                        .text_size(20);
                        ui.spacer();
                        if item.id.is_nil() {
                            let types = vault::TYPES.map(|(k, n)| (k, tr(n)));
                            if ui
                                .select(&mut item.kind, if v.local { &types[..2] } else { &types })
                                .w(166)
                                .aria_label(tr("項目類型"))
                                .changed()
                            {
                                item.data.clear();
                            }
                        } else {
                            ui.icon(kind_icon(item.kind))
                                .square(16)
                                .text_color(t.muted_foreground);
                            small(ui, vault::label(item.kind));
                        }
                    });
                let picker = ("item-files", item.id);
                if let Some(paths) = ui.file_dialog_result(picker) {
                    let paths = paths.to_vec();
                    added_files = stage_files(ui, item, &paths);
                }
                let reveal = focus.take();
                let mut drop_zone = None;
                let (_, area) = ui
                    .scroll()
                    .fill()
                    .px(12)
                    .py(2)
                    .gap(12)
                    .children_with_response(|ui| {
                        let mut fields = t;
                        fields.ring = t.foreground.alpha(0.);
                        fields.accent = t.foreground.alpha(0.35);
                        ui.with_theme(fields, |ui| {
                            editor_fields(ui, v, item, matches!(reveal, Some(EditorFocus::Field)));
                            let (_, zone) = ui
                                .column()
                                .w_fill()
                                .children_with_response(|ui| editor_files(ui, item));
                            drop_zone = Some(zone.rect());
                        });
                    });
                if reveal.is_some() || added_files {
                    ui.scroll_to_end(&area);
                }
                ui.row()
                    .w_fill()
                    .items_center()
                    .px(12)
                    .pr(78)
                    .py(5)
                    .gap(10)
                    .children(|ui| {
                        if !blocked
                            && !ui.dropped_files().is_empty()
                            && ui.pointer().is_some_and(|(x, y)| {
                                let over = |r: crate::blood::Rect| {
                                    x >= r.x && x < r.right() && y >= r.y && y < r.bottom()
                                };
                                over(area.rect()) && drop_zone.is_some_and(over)
                            })
                        {
                            let paths = ui.dropped_files().to_vec();
                            if stage_files(ui, item, &paths) {
                                *focus = Some(EditorFocus::Files);
                            }
                        }
                        if ui
                            .button(tr("新增自訂欄位"))
                            .icon(I::Plus)
                            .ghost()
                            .clicked()
                        {
                            item.editor_rows
                                .as_mut()
                                .unwrap()
                                .fields
                                .push(crate::item_fields::Field::new("", "", 1));
                            *focus = Some(EditorFocus::Field);
                        }
                        ui.spacer();
                        let invalid = item
                            .editor_rows
                            .as_ref()
                            .unwrap()
                            .error(v.local, item.kind == 1);
                        if let Some(error) = invalid {
                            ui.text(tr(error))
                                .text_sm()
                                .text_color(t.danger)
                                .truncate()
                                .tooltip(tr(error));
                        }
                        cancel = ui.button(tr("取消")).ghost().clicked();
                        let valid = !blocked
                            && invalid.is_none()
                            && !item.name.trim().is_empty()
                            && attachments::invalid(item).is_none();
                        save = ui.button(tr("儲存")).primary().disabled(!valid).clicked()
                            || (valid && ui.shortcut_pressed(Shortcut::command('s')));
                    });
            });
        });
    });
    (save, cancel)
}

fn stage_files(ui: &mut Ui<'_>, item: &mut Item, paths: &[std::path::PathBuf]) -> bool {
    let start = item.staged_files.len();
    for path in paths {
        match attachments::Row::choose(path.clone()) {
            Ok(row) => item.staged_files.push(row),
            Err(_) => {
                ui.toast(crate::lang::tr("無法選取此檔案"));
            }
        }
    }
    start != item.staged_files.len()
}

fn attachment_icon(name: &str) -> I {
    match name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "heic") => I::FileImage,
        Some("7z" | "zip" | "rar" | "tar" | "gz") => I::FileArchive,
        Some("json" | "xml" | "yaml" | "toml" | "html") => I::FileCode,
        Some("txt" | "pdf" | "doc" | "docx" | "md" | "rtf" | "csv") => I::FileText,
        _ => I::File,
    }
}

fn editor_files(ui: &mut Ui<'_>, item: &mut Item) {
    use crate::lang::tr;
    use attachments::Row;
    let t = ui.theme();
    let hovering = ui.files_hovering();
    let picker = ("item-files", item.id);
    ui.column()
        .w_fill()
        .rounded(16)
        .px(16)
        .py(10)
        .gap(8)
        .bg(if hovering { strong(t) } else { panel(t) })
        .border(
            1,
            if hovering {
                t.foreground.alpha(0.28)
            } else {
                edge(t)
            },
        )
        .children(|ui| {
            ui.row().w_fill().items_center().gap(9).children(|ui| {
                ui.text(tr("附件")).font_semibold().text_sm();
                if item.staged_files.is_empty() || hovering {
                    small(ui, tr("拖放檔案至此"));
                }
                ui.spacer();
                if ui
                    .button(tr("新增附件"))
                    .small()
                    .ghost()
                    .icon(I::Plus)
                    .tooltip(tr("儲存時套用變更 · 每次最多 64 MiB"))
                    .clicked()
                {
                    ui.show_file_dialog(picker, crate::blood::FileDialog::open_files());
                }
            });
            let mut discard = None;
            for (idx, row) in item.staged_files.iter_mut().enumerate() {
                let original = item.attachments.get(idx);
                let key = ("replace-file", item.id, idx);
                settings::divider(ui);
                ui.key(idx, |ui| {
                    if let Some(path) = ui.file_dialog_result(key).and_then(|p| p.first()) {
                        match Row::choose(path.clone()) {
                            Ok(next) => *row = next,
                            Err(_) => {
                                ui.toast(tr("無法選取此檔案"));
                            }
                        }
                    }
                    ui.row()
                        .w_fill()
                        .h(42)
                        .gap(11)
                        .items_center()
                        .children(|ui| {
                            ui.icon(attachment_icon(&row.name))
                                .square(22)
                                .text_color(t.muted_foreground);
                            let changed = original.is_some_and(|(name, _)| {
                                row.removed || row.file.is_some() || name != &row.name
                            });
                            if row.rename_from.is_some() {
                                let input = ui
                                    .text_input(&mut row.name)
                                    .w_fill()
                                    .aria_label(tr("附件名稱"))
                                    .autofocus()
                                    .response();
                                // Confirm and Undo can occupy the same button slot on
                                // successive frames. Never replay one activation as the other.
                                let confirm = ui.key("confirm-name", |ui| {
                                    icon_button(ui, I::Check, tr("確認"))
                                });
                                if confirm || input.submitted() || input.lost_focus() {
                                    if row.name.trim().is_empty() {
                                        row.name = row.rename_from.take().unwrap();
                                    }
                                    row.rename_from = None;
                                }
                            } else {
                                ui.column().w_fill().gap(2).children(|ui| {
                                    ui.text(&row.name)
                                        .font_medium()
                                        .text_color(if row.removed {
                                            t.muted_foreground
                                        } else {
                                            t.foreground
                                        })
                                        .w_fill()
                                        .truncate()
                                        .tooltip(&row.name);
                                    if row.removed {
                                        small(ui, tr("儲存時移除"));
                                    } else if let Some(file) = &row.file {
                                        let mut size = attachments::size(file.len as usize);
                                        if original.is_some() {
                                            size.push_str("  ·  ");
                                            size.push_str(tr("儲存時替換"));
                                        }
                                        ui.text(size)
                                            .muted()
                                            .text_sm()
                                            .tooltip(file.path.display().to_string());
                                    } else if let Some((_, len)) = original {
                                        small(ui, &attachments::size(*len));
                                    }
                                });
                                if changed
                                    && ui.key("undo-file", |ui| {
                                        icon_button(ui, I::Undo, tr("復原附件變更"))
                                    })
                                {
                                    *row = Row::existing(&original.unwrap().0);
                                }
                                if !row.removed {
                                    let more = ui
                                        .button(tr("附件操作"))
                                        .icon(I::More)
                                        .icon_only()
                                        .ghost()
                                        .tooltip(tr("附件操作"))
                                        .response();
                                    ui.dropdown_menu(&more).children(|ui| {
                                        if ui.menu_item(tr("重新命名附件")).icon(I::Edit).clicked()
                                        {
                                            row.rename_from = Some(row.name.clone());
                                        }
                                        if ui
                                            .menu_item(tr("替換附件"))
                                            .icon(I::ArrowLeftRight)
                                            .clicked()
                                        {
                                            ui.show_file_dialog(
                                                key,
                                                crate::blood::FileDialog::open_file(),
                                            );
                                        }
                                        ui.menu_separator();
                                        if ui
                                            .menu_item(tr("移除附件"))
                                            .icon(I::Trash)
                                            .danger()
                                            .clicked()
                                        {
                                            if original.is_some() {
                                                row.removed = true;
                                            } else {
                                                discard = Some(idx);
                                            }
                                        }
                                    });
                                }
                            }
                        })
                });
            }
            if let Some(idx) = discard {
                item.staged_files.remove(idx);
            }
            if let Some(error) = attachments::invalid(item) {
                ui.text(tr(error)).text_sm().text_color(t.danger);
            }
        });
}

fn editor_fields(ui: &mut Ui<'_>, v: &Vault, item: &mut Item, reveal: bool) {
    use crate::lang::tr;
    form_card(ui, |ui| {
        ui.row().w_fill().gap(14).items_center().children(|ui| {
            ui.column().w_fill().gap(6).children(|ui| {
                small(ui, tr("名稱"));
                ui.text_input(&mut item.name)
                    .aria_label(tr("名稱"))
                    .placeholder(tr("項目名稱"))
                    .w_fill()
                    .h(36)
                    .autofocus();
            });
            if !v.folders.is_empty() {
                ui.column().w_fill().gap(6).children(|ui| {
                    small(ui, tr("資料夾"));
                    let mut options = vec![(String::new(), tr("無資料夾").to_string())];
                    options.extend(v.folders.clone());
                    ui.select(&mut item.folder, &options)
                        .aria_label(tr("資料夾"))
                        .w_fill();
                });
            }
            ui.column().gap(6).items_center().children(|ui| {
                small(ui, tr("我的最愛"));
                ui.switch(&mut item.favorite, "")
                    .min_h(32)
                    .aria_label(tr("加入我的最愛"));
            });
        });
    });
    let fields = vault::fields(item.kind);
    if !fields.is_empty() {
        ui.key(item.kind, |ui| {
            form_card(ui, |ui| {
                for &(field, label, secret) in fields {
                    if field == "uri" {
                        website_fields(ui, item.editor_rows.as_mut().unwrap());
                        continue;
                    }
                    let name = tr(label);
                    let val = item.data.entry(field).or_default();
                    ui.column().w_fill().gap(6).children(|ui| {
                        small(ui, name);
                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            let input = ui.text_input(val).w_fill().aria_label(name);
                            if field == "privateKey" {
                                input.multiline(4).password().revealable();
                            } else if secret {
                                input.h(36).password().revealable();
                            } else {
                                input.h(36);
                            }
                            if field == "password" && icon_button(ui, I::Shuffle, tr("產生新密碼"))
                            {
                                let mut g = Generator::default();
                                g.roll();
                                *val = g.value;
                            }
                        });
                    });
                }
            })
        });
    }
    form_card(ui, |ui| {
        small(ui, tr("筆記"));
        ui.textarea(&mut item.notes)
            .w_fill()
            .aria_label(tr("筆記"))
            .multiline(if item.kind == 2 { 10 } else { 3 });
    });
    let rows = item.editor_rows.as_mut().unwrap();
    if rows.fields.is_empty() {
        return;
    }
    form_card(ui, |ui| {
        ui.text(tr("自訂欄位")).font_semibold().text_sm();
        let mut action = None;
        let count = rows.fields.len();
        for (idx, field) in rows.fields.iter_mut().enumerate() {
            ui.key(field.id, |ui| {
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    if field.kind > 2 {
                        ui.text(&field.name).w_fill().truncate();
                        small(ui, tr("連結欄位（唯讀）"));
                        return;
                    }
                    let input = ui
                        .text_input(&mut field.name)
                        .placeholder(tr("欄位名稱"))
                        .aria_label(tr("欄位名稱"))
                        .w(160)
                        .response();
                    if reveal && idx + 1 == count {
                        ui.focus(&input);
                    }
                    let kinds = [(0, tr("文字")), (1, tr("隱藏")), (2, tr("布林值"))];
                    let previous = field.kind;
                    if ui
                        .select(&mut field.kind, &kinds)
                        .aria_label(tr("欄位類型"))
                        .w(108)
                        .changed()
                        && field.kind == 2
                    {
                        if field.value.is_empty() {
                            field.value = "false".into();
                        } else if !matches!(field.value.as_str(), "true" | "false") {
                            field.kind = previous;
                            ui.toast(tr("請先清空內容，再改用布林值"));
                        }
                    }
                    if field.kind == 2 {
                        let mut checked = field.value == "true";
                        ui.row().w_fill().items_center().children(|ui| {
                            if ui.switch(&mut checked, "").aria_label(tr("內容")).changed() {
                                field.value = checked.to_string();
                            }
                            small(ui, &field.value);
                        });
                    } else {
                        let value = ui
                            .text_input(&mut field.value)
                            .w_fill()
                            .aria_label(tr("內容"))
                            .placeholder(tr("內容"));
                        if field.kind == 1 {
                            value.password().revealable();
                        }
                    }
                    if let Some(a) = row_actions(ui, idx, count, tr("欄位操作"), tr("移除欄位"))
                    {
                        action = Some(a);
                    }
                })
            });
        }
        apply_row_action(&mut rows.fields, action);
    });
}

fn row_actions(
    ui: &mut Ui<'_>,
    idx: usize,
    len: usize,
    label: &str,
    remove: &str,
) -> Option<(usize, Option<usize>)> {
    use crate::lang::tr;
    let trigger = ui
        .button(label)
        .icon(I::More)
        .small()
        .icon_only()
        .ghost()
        .tooltip(label)
        .response();
    let mut result = None;
    ui.dropdown_menu(&trigger).children(|ui| {
        if len > 1 {
            if ui
                .menu_item(tr("上移"))
                .icon(I::ArrowUp)
                .disabled(idx == 0)
                .clicked()
            {
                result = Some((idx, Some(idx - 1)));
            }
            if ui
                .menu_item(tr("下移"))
                .icon(I::ArrowDown)
                .disabled(idx + 1 == len)
                .clicked()
            {
                result = Some((idx, Some(idx + 1)));
            }
            ui.menu_separator();
        }
        if ui.menu_item(remove).icon(I::Trash).danger().clicked() {
            result = Some((idx, None));
        }
    });
    result
}
fn apply_row_action<T>(rows: &mut Vec<T>, action: Option<(usize, Option<usize>)>) {
    match action {
        Some((idx, Some(next))) => rows.swap(idx, next),
        Some((idx, None)) => {
            rows.remove(idx);
        }
        None => {}
    }
}
fn website_fields(ui: &mut Ui<'_>, rows: &mut crate::item_fields::Rows) {
    use crate::{item_fields::Website, lang::tr};
    let rules = [
        (None, tr("預設（同源）")),
        (Some(0), tr("基礎網域")),
        (Some(1), tr("主機")),
        (Some(3), tr("完全符合")),
        (Some(5), tr("永不符合")),
        (Some(2), tr("開頭符合")),
        (Some(4), tr("正規表示式")),
    ];
    ui.column().w_fill().gap(6).children(|ui| {
        let mut add = false;
        ui.row().items_center().w_fill().children(|ui| {
            small(ui, tr("網站"));
            ui.spacer();
            add = ui
                .button(tr("新增網站"))
                .small()
                .icon(I::Plus)
                .ghost()
                .clicked();
        });
        if add || rows.websites.is_empty() {
            rows.websites.push(Website::new("", None));
        }
        let len = rows.websites.len();
        let mut action = None;
        for (idx, site) in rows.websites.iter_mut().enumerate() {
            ui.key(site.id, |ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    let input = ui
                        .text_input(&mut site.text)
                        .icon(I::Globe)
                        .placeholder(if site.mode == Some(4) {
                            tr("正規表示式")
                        } else {
                            "https://"
                        })
                        .aria_label(tr("網站"))
                        .w_fill()
                        .response();
                    if add && idx + 1 == len {
                        ui.focus(&input);
                    }
                    ui.select(&mut site.mode, &rules)
                        .aria_label(tr("匹配規則"))
                        .w(166);
                    if let Some(a) = row_actions(ui, idx, len, tr("網站操作"), tr("移除網站"))
                    {
                        action = Some(a);
                    }
                })
            });
        }
        apply_row_action(&mut rows.websites, action);
        if rows.websites.iter().any(|s| s.mode == Some(4)) {
            small(ui, tr("正規表示式會比對完整網址，請限制允許的主機。"));
        }
    });
}

fn generator(
    ui: &mut Ui<'_>,
    g: &mut Generator,
    history: &mut Vec<Zeroizing<String>>,
    clip: &mut Clip,
) {
    use crate::lang::tr;
    use generate::Mode;
    let t = ui.theme();
    if g.value.is_empty() && (g.mode != Mode::Password || g.groups.contains(&true)) {
        g.roll();
    }
    ui.scroll().fill().gap(18).p(12).pb(52).children(|ui| {
        ui.title(tr("密碼產生器"));
        let before = g.mode;
        ui.segmented(&mut g.mode)
            .aria_label(tr("密碼產生器"))
            .children(|v| {
                v.item(Mode::Password, tr("密碼"));
                v.item(Mode::Passphrase, tr("密碼片語"));
                v.item(Mode::Pin, "PIN");
                v.item(Mode::Username, tr("使用者名稱"));
            });
        if before != g.mode {
            g.roll();
        }
        ui.column()
            .w_fill()
            .gap(18)
            .bg(t.surface)
            .rounded(8)
            .p(20)
            .children(|ui| {
                if g.value.is_empty() {
                    ui.text(tr(if g.mode == Mode::Username {
                        "請輸入電子郵件或網域"
                    } else {
                        "請至少選擇一種字元"
                    }))
                    .text_color(t.danger);
                } else {
                    ui.text(&g.value).text_size(20).mono().w_fill();
                }
                ui.row().gap(10).children(|ui| {
                    if ui
                        .button(if g.mode == Mode::Password {
                            tr("複製密碼")
                        } else {
                            tr("複製")
                        })
                        .primary()
                        .icon(I::Copy)
                        .disabled(g.value.is_empty())
                        .clicked()
                        && clip.try_copy(ui, &g.value)
                        && history.first().is_none_or(|v| **v != g.value)
                    {
                        history.insert(0, Zeroizing::new(g.value.clone()));
                        history.truncate(10);
                    }
                    if ui
                        .button(crate::lang::tr("重新產生"))
                        .icon(I::Refresh)
                        .clicked()
                    {
                        g.roll();
                    }
                });
                ui.separator();
                if g.mode == Mode::Password {
                    ui.text(crate::lang::localized!(
                        "長度　{} 個字元",
                        "Length  {} characters",
                        "长度　{} 个字元",
                        g.size
                    ))
                    .font_semibold();
                    let mut changed = ui.slider(&mut g.size, 8..=128).changed();
                    for (name, flag) in [
                        crate::lang::tr("小寫字母  a–z"),
                        crate::lang::tr("大寫字母  A–Z"),
                        crate::lang::tr("數字  2–9"),
                        crate::lang::tr("特殊符號  !@#$"),
                    ]
                    .into_iter()
                    .zip(&mut g.groups)
                    {
                        changed |= ui.switch(flag, name).changed();
                    }
                    if changed {
                        g.roll();
                    }
                    small(
                        ui,
                        crate::lang::tr("略過容易混淆的字元，例如大寫 I、小寫 l 和數字 1。"),
                    );
                } else {
                    let mut changed = false;
                    match g.mode {
                        Mode::Pin => {
                            ui.text(format!("PIN · {}", g.digits));
                            changed |= ui.slider(&mut g.digits, 4..=16).changed();
                        }
                        Mode::Passphrase => {
                            ui.text(crate::lang::localized!(
                                "{} 個單字",
                                "{} words",
                                "{} 个单字",
                                g.words
                            ));
                            changed |= ui.slider(&mut g.words, 3..=20).changed();
                            changed |= ui
                                .select(
                                    &mut g.separator,
                                    &[
                                        ("-", "–"),
                                        (" ", "Space"),
                                        (".", "."),
                                        ("_", "_"),
                                        ("/", "/"),
                                    ],
                                )
                                .aria_label(tr("分隔符號"))
                                .changed();
                        }
                        Mode::Username => {
                            changed |= ui
                                .select(
                                    &mut g.username,
                                    &[
                                        (0, tr("隨機單字")),
                                        (1, "name+tag@example.org"),
                                        (2, "name@example.org"),
                                    ],
                                )
                                .aria_label(crate::lang::localized!(
                                    "使用者名稱格式",
                                    "Username format",
                                    "用户名格式"
                                ))
                                .w_fill()
                                .changed();
                            if g.username != 0 {
                                changed |= text_field(ui, |ui| {
                                    ui.text_input(&mut g.address)
                                        .placeholder(if g.username == 1 {
                                            "name@example.org"
                                        } else {
                                            "example.org"
                                        })
                                        .aria_label(tr("電子郵件或網域"))
                                        .w_fill()
                                        .changed()
                                });
                            }
                        }
                        Mode::Password => unreachable!(),
                    }
                    if g.mode == Mode::Passphrase || (g.mode == Mode::Username && g.username == 0) {
                        changed |= ui.switch(&mut g.capital, tr("首字母大寫")).changed();
                        changed |= ui.switch(&mut g.number, tr("加入數字")).changed();
                    }
                    if changed {
                        g.roll();
                    }
                }
            });
        if !history.is_empty() {
            ui.row().items_center().w_fill().children(|ui| {
                ui.text(tr("最近複製 · 鎖定時清除")).font_medium();
                ui.spacer();
                if ui.button(tr("清除歷程")).ghost().small().clicked() {
                    history.clear();
                }
            });
            for (idx, value) in history.iter().enumerate() {
                ui.row().items_center().w_fill().gap(8).children(|ui| {
                    ui.text(format!("{}    ••••••••••••", idx + 1))
                        .mono()
                        .muted();
                    ui.spacer();
                    if ui.button(tr("載入")).small().ghost().clicked() {
                        g.value.zeroize();
                        g.value = (**value).clone();
                    }
                    if ui.button(tr("複製")).small().ghost().clicked() {
                        clip.copy(ui, value);
                    }
                });
            }
        }
    });
}
fn file_picker(ui: &mut Ui<'_>, form: &mut local::Form) {
    use crate::blood::FileDialog;
    if ui
        .segmented(&mut form.create)
        .w_fill()
        .aria_label(crate::lang::tr("KeePass 操作"))
        .children(|g| {
            g.item(false, crate::lang::tr("開啟現有檔案"));
            g.item(true, crate::lang::tr("建立 KDBX 4.1"));
        })
    {
        form.path.clear();
        form.write = false;
    }
    if let Some(p) = ui.file_dialog_result("db").and_then(|a| a.first()) {
        form.path = p.clone();
        if form.create && form.path.extension().is_none() {
            form.path.set_extension("kdbx");
        }
    }
    if ui
        .button(if form.create {
            crate::lang::tr("選擇儲存位置")
        } else {
            crate::lang::tr("選擇 KDBX 檔案")
        })
        .icon(I::Folder)
        .outline()
        .w_fill()
        .clicked()
    {
        let dlg = if form.create {
            FileDialog::save_file().file_name("Vault.kdbx")
        } else {
            FileDialog::open_file()
        };
        ui.show_file_dialog("db", dlg.filter("KeePass", &["kdbx"]));
    }
    if !form.path.as_os_str().is_empty() {
        ui.text(form.path.to_string_lossy())
            .text_sm()
            .w_fill()
            .truncate();
    }
    keyfile_picker(ui, form);
}
pub(crate) fn keyfile_picker(ui: &mut Ui<'_>, form: &mut local::Form) {
    use crate::blood::FileDialog;
    if let Some(p) = ui.file_dialog_result("keyfile").and_then(|a| a.first()) {
        form.keyfile = p.clone();
    }
    ui.row().items_center().w_fill().gap(8).children(|ui| {
        if ui
            .button(crate::lang::tr("金鑰檔（選填）"))
            .icon(I::Key)
            .ghost()
            .clicked()
        {
            ui.show_file_dialog("keyfile", FileDialog::open_file());
        }
        if let Some(name) = form.keyfile.file_name() {
            ui.text(name.to_string_lossy())
                .muted()
                .text_sm()
                .w_fill()
                .truncate();
            if icon_button(ui, I::Close, crate::lang::tr("移除金鑰檔")) {
                form.keyfile.clear();
            }
        }
    });
}
impl bridge::Bridge {
    pub fn confirm(
        &self,
        ui: &mut Ui<'_>,
        v: &Vault,
        destination: &str,
        writable: bool,
        choice: &mut Option<bridge::Decision>,
    ) -> bool {
        let req = self.request.as_ref().unwrap();
        if Instant::now() >= req.until || ui.key_pressed(Key::Escape) {
            return true;
        }
        ui.request_repaint_after(Duration::from_millis(250));
        if let Some(s) = &req.save {
            let remaining = req.until.saturating_duration_since(Instant::now());
            let delay = remaining > Duration::from_millis(89300);
            let count = req.targets(v).count();
            let update = count > 0;
            let mut cancel = false;
            ui.column().fill().center().children(|ui| {
                ui.card().w(548).p(24).gap(14).children(|ui| {
                    ui.row().items_center().gap(10).children(|ui| {
                        let accent = ui.theme().ring;
                        ui.icon(I::Key).square(22).text_color(accent);
                        ui.title(if update {
                            crate::lang::tr("更新已儲存的密碼？")
                        } else {
                            crate::lang::tr("儲存新的登入資料？")
                        });
                    });
                    ui.text(&req.origin).w_fill().font_semibold().text_size(19);
                    let theme = ui.theme();
                    ui.column()
                        .w_fill()
                        .bg(theme.muted)
                        .rounded(8)
                        .p(12)
                        .gap(7)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.icon(if v.local { I::Database } else { I::Cloud })
                                    .square(15)
                                    .text_color(theme.ring);
                                small(ui, crate::lang::tr("保險庫"));
                                ui.text(destination)
                                    .w_fill()
                                    .truncate()
                                    .tooltip(destination);
                            });
                            if !update {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.icon(I::User).square(15).text_color(theme.ring);
                                    small(ui, crate::lang::tr("帳號"));
                                    ui.text(&s.username).w_fill();
                                });
                            }
                        });
                    ui.text(if update {
                        crate::lang::tr("請先確認網站已接受新密碼，再選擇要更新的項目。")
                    } else {
                        crate::lang::tr("請先確認網站已接受這組登入資料。")
                    })
                    .text_sm()
                    .muted()
                    .w_fill();
                    if update {
                        ui.scroll()
                            .w_fill()
                            .h((count.min(3) * 49) as i32)
                            .gap(8)
                            .children(|ui| {
                                for i in req.targets(v) {
                                    ui.row().items_center().w_fill().gap(10).children(|ui| {
                                        tile(ui, i, 34);
                                        ui.column().gap(4).w_fill().children(|ui| {
                                            ui.text(&i.name).font_semibold().w_fill().truncate();
                                            ui.text(i.get("username")).muted().w_fill().truncate();
                                        });
                                        if !i.editable() {
                                            small(ui, crate::lang::tr("唯讀"));
                                        } else if ui
                                            .button(crate::lang::tr("更新密碼"))
                                            .primary()
                                            .disabled(delay || !writable)
                                            .clicked()
                                        {
                                            *choice = Some(bridge::Decision::Save(Some(i.id)));
                                        }
                                    });
                                }
                            });
                    } else if ui
                        .button(crate::lang::tr("儲存登入資料"))
                        .primary()
                        .w_fill()
                        .disabled(delay || !writable)
                        .clicked()
                    {
                        *choice = Some(bridge::Decision::Save(None));
                    }
                    ui.row().items_center().w_fill().children(|ui| {
                        small(
                            ui,
                            &crate::lang::localized!(
                                "{} 秒後捨棄",
                                "Discard in {}s",
                                "{} 秒后舍弃",
                                remaining.as_secs() + 1
                            ),
                        );
                        ui.spacer();
                        cancel = ui.button(crate::lang::tr("這次不要")).outline().clicked();
                    });
                });
            });
            return cancel || choice.is_some();
        }
        if let Some(op) = &req.passkey {
            return passkey_dialog(ui, req, op, v, writable, choice);
        }
        let mut close = false;
        ui.column().fill().center().children(|ui| {
            ui.card().w(580).p(24).gap(14).children(|ui| {
                ui.title(crate::lang::tr("確認填入登入資料"));
                ui.text(&req.origin).w_fill().font_semibold().text_size(20);
                ui.text(crate::lang::localized!(
                    "{} 秒後取消",
                    "Cancel in {}s",
                    "{} 秒后取消",
                    req.until
                        .saturating_duration_since(Instant::now())
                        .as_secs()
                        + 1
                ))
                .muted()
                .text_sm();
                small(
                    ui,
                    crate::lang::tr("請確認網址。選取帳號後，網站就能讀取登入資料。"),
                );
                ui.scroll().h(260).w_fill().gap(8).children(|ui| {
                    let mut found = false;
                    for i in v.items.iter().filter(|i| req.matches(i)) {
                        found = true;
                        ui.row().w_fill().gap(12).items_center().children(|ui| {
                            tile(ui, i, 36);
                            ui.column().w_fill().gap(4).children(|ui| {
                                ui.text(&i.name).w_fill().truncate().font_medium();
                                ui.text(i.get("username")).w_fill().truncate().muted();
                            });
                            if ui
                                .button(crate::lang::tr("填入"))
                                .primary()
                                .disabled(
                                    req.until.saturating_duration_since(Instant::now())
                                        > Duration::from_millis(29500),
                                )
                                .clicked()
                            {
                                if let Err(e) = req.approve(i) {
                                    ui.toast(e.to_string());
                                }
                                close = true;
                            }
                        });
                    }
                    if !found {
                        ui.text(crate::lang::tr("找不到符合此 HTTPS 網址的登入資料。"))
                            .muted();
                    }
                });
                close |= ui
                    .button(crate::lang::tr("取消"))
                    .outline()
                    .w_fill()
                    .clicked();
            });
        });
        close
    }
}

fn files(
    ui: &mut Ui<'_>,
    item: &Item,
    readonly: bool,
    local: bool,
    offline: bool,
    prompt: &mut Option<attachments::Prompt>,
) -> Option<attachments::Operation> {
    use crate::blood::FileDialog;
    use attachments::{Operation, Prompt};
    let mut op = None;
    let t = ui.theme();
    ui.column()
        .w_fill()
        .p(13)
        .gap(6)
        .rounded(18)
        .bg(strong(t))
        .border(1, edge(t))
        .children(|ui| {
            ui.row().w_fill().items_center().gap(7).children(|ui| {
                ui.icon(I::Paperclip)
                    .square(16)
                    .text_color(t.muted_foreground);
                ui.text(crate::lang::localized!(
                    "附件  {}",
                    "Attachments  {}",
                    "附件  {}",
                    item.attachments.len()
                ))
                .font_semibold();
                ui.spacer();
                if !readonly {
                    if ui
                        .button(crate::lang::tr("新增附件"))
                        .small()
                        .icon(I::Plus)
                        .ghost()
                        .clicked()
                    {
                        ui.show_file_dialog(
                            "add-files",
                            if local {
                                FileDialog::open_files()
                            } else {
                                FileDialog::open_file()
                            },
                        );
                    }
                    if let Some(paths) =
                        ui.file_dialog_result("add-files").filter(|p| !p.is_empty())
                    {
                        op = Some(Operation::Add(paths.to_vec()));
                    }
                }
            });
            if !item.attachments.is_empty() {
                small(
                    ui,
                    if offline {
                        crate::lang::tr("連線後可下載附件。")
                    } else if local {
                        crate::lang::tr("匯出時會建立未加密的檔案。")
                    } else {
                        crate::lang::tr("顯示加密後大小。匯出檔案不含加密保護。")
                    },
                );
            }
            for (name, len) in &item.attachments {
                ui.key(name, |ui| {
                    ui.row()
                        .w_fill()
                        .px(10)
                        .h(38)
                        .gap(8)
                        .items_center()
                        .rounded(12)
                        .bg(t.foreground.alpha(0.05))
                        .hover(|s| s.bg(t.foreground.alpha(0.09)))
                        .children(|ui| {
                            ui.icon(I::File).square(16).text_color(t.ring);
                            ui.text(name).w_fill().truncate().tooltip(name);
                            small(ui, &attachments::size(*len));
                            if !offline
                                && icon_button(ui, I::DownloadLine, crate::lang::tr("匯出附件"))
                            {
                                let file = if attachments::safe_name(name) {
                                    name.as_str()
                                } else {
                                    "attachment.bin"
                                };
                                ui.show_file_dialog(
                                    "export",
                                    FileDialog::save_file().file_name(file),
                                );
                            }
                            if let Some(path) =
                                ui.file_dialog_result("export").and_then(|v| v.first())
                            {
                                op = Some(Operation::Export(name.clone(), path.clone()));
                            }
                            if !readonly {
                                if icon_button(ui, I::Edit, crate::lang::tr("重新命名附件")) {
                                    *prompt = Some(Prompt::Rename(name.clone(), name.clone()));
                                }
                                if icon_button(ui, I::Trash, crate::lang::tr("移除附件")) {
                                    *prompt = Some(Prompt::Remove(name.clone()));
                                }
                            }
                        });
                });
            }
            let mut cancel = false;
            match prompt {
                Some(Prompt::Remove(name)) => {
                    ui.text(if local {
                        crate::lang::localized!(
                            "從目前項目移除「{name}」？歷史版本與備份仍會保留附件。",
                            "Remove “{name}”? History and backups will retain the file.",
                            "从目前项目移除「{name}」？历史版本与备份仍会保留附件。"
                        )
                    } else {
                        crate::lang::localized!(
                            "從伺服器永久刪除附件「{name}」？",
                            "Permanently delete “{name}” from the server?",
                            "从服务器永久删除附件「{name}」？"
                        )
                    })
                    .text_sm()
                    .w_fill();
                    ui.row().w_fill().gap(8).children(|ui| {
                        cancel = ui.button(crate::lang::tr("取消")).ghost().clicked();
                        if ui
                            .button(crate::lang::tr("確認移除"))
                            .danger()
                            .disabled(readonly)
                            .clicked()
                        {
                            op = Some(Operation::Remove(name.clone()));
                        }
                    });
                }
                Some(Prompt::Rename(old, new)) => {
                    ui.row().w_fill().items_center().gap(7).children(|ui| {
                        let enter = text_field(ui, |ui| {
                            ui.text_input(new)
                                .aria_label(crate::lang::tr("附件名稱"))
                                .autofocus()
                                .w_fill()
                                .submitted()
                        });
                        let valid = !readonly && new != old && attachments::safe_name(new);
                        cancel = ui.button(crate::lang::tr("取消")).ghost().clicked();
                        if (ui
                            .button(crate::lang::tr("重新命名"))
                            .primary()
                            .disabled(!valid)
                            .clicked()
                            || enter)
                            && valid
                        {
                            op = Some(Operation::Rename(old.clone(), new.clone()));
                        }
                    });
                }
                None => {}
            }
            if cancel {
                *prompt = None;
            }
        });
    op
}

fn passkey_dialog(
    ui: &mut Ui<'_>,
    req: &bridge::Request,
    op: &passkey::Ceremony,
    v: &Vault,
    writable: bool,
    choice: &mut Option<bridge::Decision>,
) -> bool {
    let mut cancel = false;
    let remaining = req.until.saturating_duration_since(Instant::now());
    let delay = remaining > Duration::from_millis(89400);
    ui.column().fill().center().children(|ui| {
        ui.card().w(580).p(24).gap(13).children(|ui| {
            ui.title(if op.create {
                crate::lang::tr("建立通行金鑰")
            } else {
                crate::lang::tr("使用通行金鑰登入")
            });
            ui.text(&req.origin).w_fill().font_semibold().text_size(19);
            ui.text(crate::lang::localized!(
                "憑證網域  ·  {}",
                "Relying party  ·  {}",
                "凭证网域  ·  {}",
                op.rp
            ))
            .w_fill();
            if op.create {
                ui.text(crate::lang::localized!(
                    "帳號  ·  {}",
                    "Account  ·  {}",
                    "账号  ·  {}",
                    op.username
                ))
                .w_fill();
                if !writable {
                    small(ui, crate::lang::tr("請開啟可編輯的保險庫"));
                } else if op.excluded(v) {
                    small(ui, crate::lang::tr("保險庫已有符合的通行金鑰"));
                } else if ui
                    .button(crate::lang::tr("以 Windows Hello 確認並新增登入項目"))
                    .w_fill()
                    .primary()
                    .disabled(delay)
                    .clicked()
                {
                    *choice = Some(bridge::Decision::Key(passkey::Choice::Create));
                }
            } else {
                ui.scroll().w_fill().h(165).gap(8).children(|ui| {
                    let mut count = 0;
                    for item in v.items.iter().filter(|i| !i.archived && !i.deleted) {
                        for (idx, c) in item
                            .passkeys
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| op.matches(c))
                        {
                            count += 1;
                            ui.row().w_fill().gap(10).items_center().children(|ui| {
                                ui.column().w_fill().gap(4).children(|ui| {
                                    ui.text(&c.name).w_fill().truncate().font_semibold();
                                    ui.text(&item.name).muted().text_sm().w_fill().truncate();
                                });
                                if ui
                                    .button(crate::lang::tr("Windows Hello 登入"))
                                    .primary()
                                    .disabled(delay)
                                    .clicked()
                                {
                                    *choice = Some(bridge::Decision::Key(passkey::Choice::Sign(
                                        item.id, idx,
                                    )));
                                }
                            });
                        }
                    }
                    if count == 0 {
                        small(ui, crate::lang::tr("目前保險庫沒有符合網站要求的通行金鑰"));
                    }
                });
            }
            small(
                ui,
                &crate::lang::localized!(
                    "請核對網址及帳號。{} 秒後逾時",
                    "Verify the site and account. Expires in {}s",
                    "请核对网址及账号。{} 秒后逾时",
                    remaining.as_secs() + 1
                ),
            );
            cancel = ui
                .button(crate::lang::tr("取消"))
                .outline()
                .w_fill()
                .clicked();
        });
    });
    cancel || choice.is_some()
}
// Keep Blood's one-pixel focus border. The outer ring is still useful on buttons
// and other controls, so only override the theme while building a text field.
fn text_field<R>(ui: &mut Ui<'_>, draw: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    let mut t = ui.theme();
    t.ring = t.ring.alpha(0.);
    t.accent = t.border.mix(t.ring.alpha(1.), 0.72);
    ui.with_theme(t, draw)
}
