//! Winc-style docked vault tabs and borderless Windows frame.
use super::*;
use cpui::IconName as I;
use workspace::source;
fn tool(ui: &mut Ui<'_>, icon: I, label: &str, enabled: bool) -> bool {
    ui.button(label)
        .icon(icon)
        .ghost()
        .icon_only()
        .tooltip(label)
        .disabled(!enabled)
        .clicked()
}
struct Label {
    title: String,
    subtitle: String,
    icon: I,
    locked: bool,
}
impl Cwarden {
    pub fn section(&self) -> String {
        if self.browser.draft.is_some() {
            return crate::lang::tr("編輯項目").into();
        }
        if self.browser.folder.is_some() {
            return crate::lang::tr("新增資料夾").into();
        }
        match &self.browser.page {
            Page::All => crate::lang::tr("所有項目"),
            Page::Favorites => crate::lang::tr("我的最愛"),
            Page::Kind(k) => vault::label(*k),
            Page::Passkeys => crate::lang::tr("通行金鑰"),
            Page::Files => crate::lang::tr("附件"),
            Page::Codes => crate::lang::tr("動態驗證碼"),
            Page::Audit => crate::lang::tr("密碼健檢"),
            Page::Generator => crate::lang::tr("密碼產生器"),
            Page::Integrations => crate::lang::tr("解鎖與瀏覽器"),
            Page::Trash => crate::lang::tr("垃圾桶"),
            Page::Archive => crate::lang::tr("封存"),
            Page::Shared => crate::lang::tr("共用保險庫"),
            Page::Personal => crate::lang::tr("個人保險庫"),
            Page::Folder(id) => {
                return self
                    .connection
                    .as_ref()
                    .and_then(|c| c.vault.folders.iter().find(|f| &f.0 == id))
                    .map(|f| f.1.clone())
                    .unwrap_or_default();
            }
        }
        .into()
    }
    fn tab_label(&self, i: usize) -> Label {
        let (server, email, form, locked, open, custom) = if i == self.index {
            (
                self.server,
                &self.email,
                &self.local,
                self.locked,
                self.connection.is_some(),
                &self.custom,
            )
        } else {
            let t = &self.tabs[if i < self.index { i } else { i - 1 }];
            (
                t.server,
                &t.email,
                &t.local,
                t.locked,
                t.connection.is_some(),
                &t.custom,
            )
        };
        if locked {
            return Label {
                title: crate::lang::localized!("已鎖定 · {}", "Locked · {}", i + 1),
                subtitle: source(server).into(),
                icon: I::Lock,
                locked,
            };
        }
        if !open {
            return Label {
                title: crate::lang::tr("開啟保險庫").into(),
                subtitle: crate::lang::tr("登入或選擇檔案").into(),
                icon: I::Key,
                locked,
            };
        }
        let mut title = if server == 4 {
            form.label()
        } else {
            email.clone()
        };
        let changed = if i == self.index {
            self.watch.stale
        } else {
            self.tabs[if i < self.index { i } else { i - 1 }]
                .watch
                .stale
        };
        if changed {
            title.insert_str(0, "● ");
        }
        let subtitle = match server {
            4 => form.path.to_string_lossy().into_owned(),
            1 => custom.clone(),
            _ => source(server).into(),
        };
        Label {
            title,
            subtitle,
            icon: if server == 4 {
                I::Database
            } else if server < 2 {
                I::Server
            } else {
                I::Cloud
            },
            locked,
        }
    }
    pub fn titlebar(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let w = ui.window_size().0;
        let enabled = self.can_switch() && self.palette.is_none();
        let can_add = enabled && (self.connection.is_some() || self.locked);
        let mut goto = None;
        let mut close = None;
        let mut add = false;
        if enabled {
            if ui.shortcut_pressed(Shortcut::command('t')) {
                add = can_add;
            }
            if ui.shortcut_pressed(Shortcut::command('w')) {
                close = Some(self.index);
            }
            for i in 0..=self.tabs.len().min(8) {
                if ui.shortcut_pressed(Shortcut::command((b'1' + i as u8) as char)) {
                    goto = Some(i);
                }
            }
        }
        if ui.shortcut_pressed(Shortcut::command('b')) {
            self.collapsed = !self.collapsed;
        }
        let left = if self.collapsed {
            48
        } else if w < 1080. {
            195
        } else {
            222
        };
        let capacity = (((w - left as f32 - 285.) / 185.) as usize).max(1);
        let first = (self.index + 1).saturating_sub(capacity);
        let end = (first + capacity).min(self.tabs.len() + 1);
        ui.row()
            .w_fill()
            .h(47)
            .px(5)
            .gap(6)
            .items_center()
            .drag_window()
            .children(|ui| {
                ui.row()
                    .w(left)
                    .h(40)
                    .rounded(9)
                    .bg(t.surface)
                    .px(6)
                    .items_center()
                    .gap(7)
                    .children(|ui| {
                        if tool(
                            ui,
                            if self.collapsed {
                                I::SidebarCollapsed
                            } else {
                                I::Sidebar
                            },
                            crate::lang::tr("切換側欄  Ctrl+B"),
                            true,
                        ) {
                            self.collapsed = !self.collapsed;
                        }
                        if !self.collapsed {
                            ui.image(&self.logo).size(21, 21).alt("Cwarden");
                            ui.text("Cwarden").font_semibold().text_size(15);
                            ui.spacer();
                            if tool(ui, I::Layers, crate::lang::tr("所有保險庫"), enabled) {
                                self.tab_list = !self.tab_list;
                            }
                        }
                    });
                ui.row()
                    .h(40)
                    .w_fill()
                    .bg(t.surface)
                    .rounded(9)
                    .px(5)
                    .items_center()
                    .gap(3)
                    .drag_window()
                    .children(|ui| {
                        for i in first..end {
                            let l = self.tab_label(i);
                            let active = i == self.index;
                            let bg = if active {
                                if t.is_dark() {
                                    Color::hex(0x243249)
                                } else {
                                    Color::hex(0xdbe6f6)
                                }
                            } else {
                                t.surface
                            };
                            ui.key(("vault-tab", i), |ui| {
                                ui.row()
                                    .h(31)
                                    .rounded(8)
                                    .px(3)
                                    .gap(0)
                                    .items_center()
                                    .bg(bg)
                                    .hover(|s| s.bg(bg.mix(t.ring, 0.09)))
                                    .children(|ui| {
                                        let label = if l.title.chars().count() > 16 {
                                            format!(
                                                "{}…",
                                                l.title.chars().take(15).collect::<String>()
                                            )
                                        } else {
                                            l.title.clone()
                                        };
                                        if ui
                                            .button(&label)
                                            .aria_label(&l.title)
                                            .icon(l.icon)
                                            .small()
                                            .w(138)
                                            .ghost()
                                            .tooltip(format!("{}  ·  {}", l.title, l.subtitle))
                                            .disabled(!enabled)
                                            .clicked()
                                        {
                                            goto = Some(i);
                                        }
                                        if active
                                            && enabled
                                            && (self.connection.is_some() || !self.tabs.is_empty())
                                            && ui
                                                .button(if self.tabs.is_empty() {
                                                    crate::lang::tr("鎖定保險庫")
                                                } else {
                                                    crate::lang::tr("關閉分頁")
                                                })
                                                .icon(if self.tabs.is_empty() {
                                                    I::Lock
                                                } else {
                                                    I::Close
                                                })
                                                .small()
                                                .ghost()
                                                .icon_only()
                                                .tooltip(if self.tabs.is_empty() {
                                                    crate::lang::tr("鎖定並保留此保險庫  Ctrl+W")
                                                } else {
                                                    crate::lang::tr("關閉分頁  Ctrl+W")
                                                })
                                                .clicked()
                                        {
                                            close = Some(i);
                                        }
                                    });
                            });
                        }
                        if can_add
                            && tool(
                                ui,
                                I::Plus,
                                crate::lang::tr("開啟另一個保險庫  Ctrl+T"),
                                can_add,
                            )
                        {
                            add = true;
                        }
                        if (self.collapsed || end <= self.tabs.len() || first != 0)
                            && tool(ui, I::ChevronDown, crate::lang::tr("選擇保險庫"), enabled)
                        {
                            self.tab_list = !self.tab_list;
                        }
                        ui.spacer();
                        if tool(
                            ui,
                            I::Search,
                            crate::lang::tr("命令面板  Ctrl+K"),
                            self.idle(),
                        ) {
                            if self.palette.is_some() {
                                self.palette = None;
                            } else {
                                self.open_palette();
                            }
                        }
                        if self.desktop.tray.is_some()
                            && tool(
                                ui,
                                I::ChevronDown,
                                crate::lang::tr("隱藏到系統匣  Ctrl+H"),
                                self.idle(),
                            )
                        {
                            self.browser.reveal = false;
                            self.palette = None;
                            self.clipboard.clear(true);
                            ui.hide_window();
                        }
                        if tool(ui, I::Minus, crate::lang::tr("最小化"), true) {
                            ui.minimize_window();
                        }
                        let max = ui.window_maximized();
                        if tool(
                            ui,
                            if max {
                                I::WindowRestore
                            } else {
                                I::WindowMaximize
                            },
                            if max {
                                crate::lang::tr("還原視窗")
                            } else {
                                crate::lang::tr("最大化")
                            },
                            true,
                        ) {
                            ui.set_window_maximized(!max);
                        }
                        if tool(ui, I::Close, crate::lang::tr("關閉視窗"), true) {
                            ui.request_close();
                        }
                    });
            });
        if add {
            self.new_tab();
            self.tab_list = false;
            ui.request_repaint();
        } else if let Some(i) = close {
            self.close_tab(i);
            self.tab_list = false;
            ui.request_repaint();
        } else if let Some(i) = goto {
            self.switch(i);
            self.tab_list = false;
            ui.request_repaint();
        }
    }
    pub fn tab_picker(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let mut goto = None;
        let mut close = None;
        ui.column().fill().center().children(|ui| {
            let h = (ui.window_size().1 - 132.).min(520.);
            ui.column()
                .w(660)
                .h(h)
                .bg(t.surface)
                .rounded(12)
                .p(20)
                .gap(12)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                        ui.icon(I::Layers).text_color(t.ring).size(20);
                        ui.title(crate::lang::tr("所有保險庫"));
                        ui.spacer();
                        if ui
                            .button(crate::lang::tr("開啟另一個保險庫"))
                            .primary()
                            .icon(I::Plus)
                            .disabled(!self.locked && self.connection.is_none())
                            .clicked()
                        {
                            self.new_tab();
                            self.tab_list = false;
                        }
                        if tool(ui, I::Close, crate::lang::tr("返回"), true)
                            || ui.key_pressed(cpui::Key::Escape)
                        {
                            self.tab_list = false;
                        }
                    });
                    ui.scroll().fill().gap(4).children(|ui| {
                        for i in 0..=self.tabs.len() {
                            let l = self.tab_label(i);
                            ui.row()
                                .w_fill()
                                .h(58)
                                .px(10)
                                .gap(10)
                                .items_center()
                                .rounded(8)
                                .bg(if i == self.index {
                                    t.selection
                                } else {
                                    t.muted
                                })
                                .children(|ui| {
                                    ui.icon(l.icon).size(18).text_color(t.ring);
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        ui.text(l.title).font_semibold().w_fill().truncate();
                                        ui.text(l.subtitle).text_sm().muted().w_fill().truncate();
                                    });
                                    if ui
                                        .button(if i == self.index {
                                            crate::lang::tr("返回")
                                        } else if l.locked {
                                            crate::lang::tr("解鎖")
                                        } else {
                                            crate::lang::tr("切換")
                                        })
                                        .outline()
                                        .clicked()
                                    {
                                        goto = Some(i);
                                    }
                                    let closing = if self.tabs.is_empty() {
                                        self.connection.is_some()
                                            && tool(
                                                ui,
                                                I::Lock,
                                                crate::lang::tr("鎖定保險庫"),
                                                true,
                                            )
                                    } else {
                                        tool(ui, I::Close, crate::lang::tr("關閉此分頁"), true)
                                    };
                                    if closing {
                                        close = Some(i);
                                    }
                                });
                        }
                    });
                    ui.text(crate::lang::localized!(
                        "Ctrl+1–9 切換分頁     Ctrl+L 鎖定全部     閒置 {} 分鐘自動鎖定",
                        "Ctrl+1–9 Switch tabs     Ctrl+L Lock all     Auto-lock after {} min",
                        self.desktop.time.minutes
                    ))
                    .text_sm()
                    .muted();
                });
        });
        if let Some(i) = goto {
            self.switch(i);
            self.tab_list = false;
        }
        if let Some(i) = close {
            self.close_tab(i);
            self.tab_list = false;
        }
    }
    pub fn statusline(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.row()
            .h(27)
            .px(13)
            .gap(8)
            .items_center()
            .w_fill()
            .children(|ui| {
                ui.icon(if self.locked { I::Lock } else { I::ShieldCheck })
                    .size(14)
                    .text_color(if self.watch.stale { t.warning } else { t.ring });
                let seconds = self.clipboard.remaining();
                if seconds > 0 {
                    ui.text(crate::lang::localized!(
                        "剪貼簿 {} 秒",
                        "Clipboard {}s",
                        seconds
                    ))
                    .text_sm()
                    .text_color(t.ring);
                }
                if let Some(c) = &self.connection {
                    ui.text(source(self.server)).text_sm().muted();
                    ui.icon(I::ChevronRight)
                        .size(12)
                        .text_color(t.muted_foreground);
                    ui.text(self.section()).text_sm().w_fill().truncate();
                    if !self.idle() || self.watch.checking {
                        ui.spinner().size(13);
                        ui.text(crate::lang::tr("處理中")).text_sm();
                    } else if self.watch.stale {
                        ui.text(crate::lang::tr("正在等待檔案更新"))
                            .text_sm()
                            .text_color(t.warning);
                    } else if c.vault.local {
                        ui.text(crate::lang::tr("自動同步")).muted().text_sm();
                    } else if !c.session.offline() {
                        let label = if !self.auto_sync {
                            crate::lang::tr("自動同步已暫停").to_string()
                        } else if c.sync.running() {
                            crate::lang::tr("同步中").into()
                        } else if c.sync.error.is_some() {
                            crate::lang::tr("同步失敗 · 將重試").into()
                        } else if self.browser.editing() {
                            crate::lang::tr("編輯中 · 暫停同步").into()
                        } else {
                            crate::lang::localized!(
                                "同步檢查 · {} 秒前",
                                "Checked {}s ago",
                                c.sync.last.elapsed().as_secs()
                            )
                        };
                        ui.text(label)
                            .text_sm()
                            .text_color(if c.sync.error.is_some() {
                                t.warning
                            } else {
                                t.muted_foreground
                            })
                            .tooltip(
                                c.sync
                                    .error
                                    .as_deref()
                                    .unwrap_or(crate::lang::tr("每 30 秒檢查伺服器版本")),
                            );
                    }
                    if c.session.offline() {
                        ui.text(crate::lang::tr("唯讀"))
                            .text_sm()
                            .text_color(t.warning);
                    }
                    ui.text(crate::lang::localized!(
                        "{} 個項目",
                        "{} items",
                        c.vault.items.len()
                    ))
                    .muted()
                    .text_sm();
                    if !self.tab_list && self.bridge.request.is_none() {
                        if tool(
                            ui,
                            I::Gear,
                            crate::lang::tr("解鎖與瀏覽器設定"),
                            self.can_switch(),
                        ) {
                            self.browser.page = Page::Integrations;
                            self.browser.select(None);
                        }
                        if tool(ui, I::Lock, crate::lang::tr("鎖定全部  Ctrl+L"), true) {
                            self.lock();
                        }
                    }
                } else {
                    ui.text(if self.locked {
                        crate::lang::tr("保險庫已鎖定")
                    } else {
                        "Cwarden"
                    })
                    .text_sm();
                    ui.spacer();
                    ui.text(concat!("Windows  ·  ", env!("CARGO_PKG_VERSION")))
                        .text_sm()
                        .muted();
                }
            });
    }
}
