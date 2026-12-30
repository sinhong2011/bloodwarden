//! Borderless Windows frame, account switcher and floating controls.
use super::*;
use crate::blood::IconName as I;
use crate::lang::tr;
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
pub(crate) fn account_avatar(ui: &mut Ui<'_>, name: &str, side: i32) {
    let t = ui.theme();
    let initial = name
        .trim_start_matches("● ")
        .chars()
        .next()
        .unwrap_or('?')
        .to_ascii_uppercase();
    ui.column()
        .size(side, side)
        .rounded(side / 2)
        .bg(Color::hex(0x8275d6).alpha(if t.is_dark() { 0.32 } else { 0.16 }))
        .border(1, Color::hex(0x9285eb).alpha(0.68))
        .center()
        .children(|ui| {
            ui.text(initial.to_string())
                .text_size(side * 42 / 100)
                .font_semibold()
                .text_color(if t.is_dark() {
                    Color::hex(0xe5e1ff)
                } else {
                    Color::hex(0x473c81)
                });
        });
}
impl Bloodwarden {
    pub fn section(&self) -> String {
        if self.browser.draft.is_some() {
            return crate::lang::tr("編輯項目").into();
        }
        if let Some(form) = &self.browser.folder {
            return form.title().into();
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
            Page::Trash => crate::lang::tr("垃圾桶"),
            Page::Archive => crate::lang::tr("封存"),
            Page::Shared => crate::lang::tr("共用保險庫"),
            Page::Personal => crate::lang::tr("個人保險庫"),
            Page::Branch(path) => return path.clone(),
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
                title: if server == 4 {
                    form.label()
                } else {
                    email.trim().into()
                },
                subtitle: if server == 1 {
                    reqwest::Url::parse(custom.trim())
                        .ok()
                        .map(|url| url.origin().ascii_serialization())
                        .unwrap_or_else(|| source(server).into())
                } else {
                    source(server).into()
                },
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
        let mut palette = false;
        let mut change = None;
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
        let workspace =
            self.connection.is_some() && !self.tab_list && self.bridge.request.is_none();
        if workspace && enabled && ui.shortcut_pressed(Shortcut::command('f')) {
            if self.browser.page == Page::Codes {
                self.browser.focus_search = true;
            } else if self.browser.page != Page::All {
                self.browser.navigate(Page::All);
            }
        }
        let tools = workspace
            && !self.browser.editing()
            && !matches!(
                self.browser.page,
                Page::Generator | Page::Codes | Page::Audit
            );
        let left = if self.collapsed {
            48
        } else {
            self.sidebar_width(w) as i32
        };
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
                    .px(6)
                    .items_center()
                    .gap(7)
                    .children(|ui| {
                        if !self.collapsed {
                            ui.brand(21);
                            ui.text("Bloodwarden").font_semibold().text_size(15);
                            ui.spacer();
                        }
                        if !self.locked
                            && tool(
                                ui,
                                if self.collapsed {
                                    I::SidebarCollapsed
                                } else {
                                    I::Sidebar
                                },
                                crate::lang::tr("切換側欄  Ctrl+B"),
                                true,
                            )
                        {
                            self.collapsed = !self.collapsed;
                        }
                    });
                ui.row()
                    .h(40)
                    .w_fill()
                    .rounded(9)
                    .px(5)
                    .items_center()
                    .gap(3)
                    .drag_window()
                    .children(|ui| {
                        if tools && let Some(c) = &self.connection {
                            let readonly =
                                c.session.offline() || self.watch.stale || self.watch.checking;
                            ui.key(("vault-tools", self.epoch), |ui| {
                                ui.row()
                                    .w_fill()
                                    .items_center()
                                    .disabled(!enabled)
                                    .children(|ui| {
                                        palette = self.browser.toolbar(
                                            ui,
                                            left,
                                            &c.vault,
                                            readonly,
                                            &mut change,
                                        );
                                    });
                            });
                        } else {
                            ui.spacer();
                        }
                        if workspace && self.browser.editing() && self.clipboard.remaining() > 0 {
                            ui.text(crate::lang::localized!(
                                "剪貼簿 {} 秒",
                                "Clipboard {}s",
                                "剪贴板 {} 秒",
                                self.clipboard.remaining()
                            ))
                            .text_sm()
                            .muted();
                        }
                        if palette
                            || !tools
                                && tool(
                                    ui,
                                    I::Search,
                                    crate::lang::tr("命令面板  Ctrl+K"),
                                    self.idle(),
                                )
                        {
                            self.toggle_palette(ui);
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
        } else if let Some(change) = change {
            self.change(change);
        }
    }
    fn notice_count(&self) -> usize {
        let Some(c) = &self.connection else {
            return 0;
        };
        let offline = c.session.offline();
        let v = &c.vault;
        let mut n = 0;
        if v.skipped > 0 && !self.browser.dismissed_notices.contains("skipped") {
            n += 1;
        }
        if v.cache_error && !self.browser.dismissed_notices.contains("cache_error") {
            n += 1;
        }
        if offline && !v.local && !self.browser.dismissed_notices.contains("offline") {
            n += 1;
        }
        n
    }
    fn notifications_bell(&mut self, ui: &mut Ui<'_>) {
        let Some(c) = &self.connection else {
            return;
        };
        let t = ui.theme();
        let offline = c.session.offline();
        let v = &c.vault;

        let mut notices: Vec<(&'static str, I, Color, &'static str, String)> = Vec::new();
        if v.skipped > 0 && !self.browser.dismissed_notices.contains("skipped") {
            notices.push((
                "skipped",
                I::Alert,
                t.warning,
                tr("已略過部分項目"),
                crate::lang::localized!(
                    "有 {} 筆項目需要額外驗證或無法解密，已略過。",
                    "Skipped {} items that need verification or could not be decrypted.",
                    "有 {} 笔项目需要额外验证或无法解密，已略过。",
                    v.skipped
                ),
            ));
        }
        if v.cache_error && !self.browser.dismissed_notices.contains("cache_error") {
            notices.push((
                "cache_error",
                I::Alert,
                t.danger,
                tr("離線副本錯誤"),
                tr("無法更新離線副本，請檢查本機儲存空間。").into(),
            ));
        }
        if offline && !v.local && !self.browser.dismissed_notices.contains("offline") {
            notices.push((
                "offline",
                I::WifiOff,
                t.muted_foreground,
                tr("離線模式"),
                tr("正在查閱個人保險庫的離線副本。鎖定後重新登入即可同步。").into(),
            ));
        }

        let count = notices.len();
        let trigger = if count > 0 {
            ui.button(count.to_string())
                .icon(I::Bell)
                .small()
                .ghost()
                .aria_label(tr("通知"))
                .tooltip(tr("通知"))
                .response()
        } else {
            ui.button(tr("通知"))
                .icon(I::Bell)
                .small()
                .ghost()
                .icon_only()
                .tooltip(tr("通知"))
                .response()
        };

        let mut dismiss_keys: Vec<&'static str> = Vec::new();
        ui.with_theme(t.with_radius(12), |ui| {
            ui.popover(&trigger)
                .side(crate::blood::Side::Top)
                .align(crate::blood::Align::End)
                .w(330)
                .children(|ui| {
                    ui.column().w_fill().gap(10).p(4).children(|ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text(tr("通知")).font_semibold();
                            if count > 0 {
                                ui.badge(count.to_string());
                            }
                            ui.spacer();
                            if !notices.is_empty()
                                && ui.button(tr("清除")).small().ghost().clicked()
                            {
                                for (key, ..) in &notices {
                                    dismiss_keys.push(*key);
                                }
                            }
                        });
                        if notices.is_empty() {
                            ui.text(tr("沒有待處理的通知")).text_sm().muted().my(8);
                        } else {
                            for (key, icon, color, title, body) in &notices {
                                ui.row()
                                    .w_fill()
                                    .p(10)
                                    .gap(10)
                                    .rounded(12)
                                    .bg(graphite::strong(t))
                                    .border(1, graphite::edge(t))
                                    .children(|ui| {
                                        ui.icon(*icon).square(16).text_color(*color);
                                        ui.column().w_fill().gap(2).children(|ui| {
                                            ui.text(*title).font_semibold().text_sm();
                                            ui.text(body).text_sm().muted().w_fill();
                                        });
                                        if ui
                                            .button(tr("關閉通知"))
                                            .icon(I::Close)
                                            .small()
                                            .ghost()
                                            .icon_only()
                                            .tooltip(tr("關閉通知"))
                                            .clicked()
                                        {
                                            dismiss_keys.push(*key);
                                        }
                                    });
                            }
                        }
                    });
                });
        });
        for key in dismiss_keys {
            self.browser.dismissed_notices.insert(key);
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
                        ui.icon(I::Layers).text_color(t.ring).square(20);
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
                            || ui.key_pressed(crate::blood::Key::Escape)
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
                                    graphite::panel(t)
                                } else {
                                    t.muted
                                })
                                .children(|ui| {
                                    ui.icon(l.icon).square(18).text_color(t.ring);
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
                                        tool(ui, I::Close, crate::lang::tr("關閉保險庫"), true)
                                    };
                                    if closing {
                                        close = Some(i);
                                    }
                                });
                        }
                    });
                    ui.text(crate::lang::localized!(
                        "Ctrl+1–9 切換保險庫     Ctrl+L 鎖定全部     閒置 {} 分鐘自動鎖定",
                        "Ctrl+1–9 Switch vaults     Ctrl+L Lock all     Auto-lock after {} min",
                        "Ctrl+1–9 切换密码库     Ctrl+L 锁定全部     空闲 {} 分钟自动锁定",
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
    pub(crate) fn account_identity(&self, i: usize) -> (String, String) {
        let label = self.tab_label(i);
        let (host, count) = self.account_summary(i, &label);
        (
            label.title,
            if let Some(count) = count {
                format!("{host}  ·  {count}")
            } else {
                host
            },
        )
    }
    fn account_summary(&self, index: usize, label: &Label) -> (String, Option<String>) {
        let (server, connection) = if index == self.index {
            (self.server, &self.connection)
        } else {
            let other = &self.tabs[if index < self.index { index } else { index - 1 }];
            (other.server, &other.connection)
        };
        let Some(c) = connection else {
            return (label.subtitle.clone(), None);
        };
        let count = c.vault.items.iter().filter(|i| !i.deleted).count();
        let host = if server == 1 {
            reqwest::Url::parse(&label.subtitle)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_else(|| source(server).into())
        } else {
            source(server).into()
        };
        (
            host,
            Some(crate::lang::localized!(
                "{} 個項目",
                "{} items",
                "{} 个项目",
                count
            )),
        )
    }
    pub(crate) fn account_card(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let label = self.tab_label(self.index);
        let enabled = self.can_switch() && !self.tab_list && self.palette.is_none();
        let width = if self.collapsed {
            208
        } else {
            self.sidebar_width(ui.window_size().0) as i32 - 16
        };
        let card = if label.locked && !self.tab_list {
            ui.with_theme(t.with_radius(18), |ui| {
                ui.button(crate::lang::localized!(
                    "切換帳戶",
                    "Switch account",
                    "切换账户"
                ))
                .icon(I::Layers)
                .icon_end(I::ChevronUpDown)
                .disabled(!enabled)
                .response()
            })
        } else {
            ui.row()
                .w(width)
                .h(50)
                .px(8)
                .gap(8)
                .rounded(14)
                .items_center()
                .bg(graphite::panel(t))
                .hover(|s| s.bg(graphite::strong(t)))
                .disabled(!enabled)
                .children_with_response(|ui| {
                    account_avatar(ui, &label.title, 30);
                    ui.column().w_fill().gap(1).children(|ui| {
                        ui.text(&label.title)
                            .tooltip(&label.title)
                            .font_semibold()
                            .text_sm()
                            .w_fill()
                            .truncate();
                        if let Some(c) = &self.connection {
                            ui.row()
                                .h(16)
                                .items_center()
                                .w_fill()
                                .gap(3)
                                .children(|ui| {
                                    if !self.idle() || self.watch.checking {
                                        ui.spinner().square(13);
                                        ui.text(crate::lang::tr("處理中"))
                                            .text_size(11)
                                            .w_fill()
                                            .truncate();
                                    } else if self.watch.stale {
                                        ui.text(crate::lang::tr("正在等待檔案更新"))
                                            .text_size(11)
                                            .w_fill()
                                            .truncate()
                                            .text_color(t.warning);
                                    } else if c.session.offline() {
                                        ui.icon(I::Lock).square(11).text_color(t.muted_foreground);
                                        let detail = if c.vault.local {
                                            format!("KeePass · {}", tr("唯讀"))
                                        } else {
                                            tr("唯讀").to_owned()
                                        };
                                        ui.text(&detail)
                                            .text_size(11)
                                            .muted()
                                            .w_fill()
                                            .truncate()
                                            .tooltip(if c.vault.local {
                                                tr("自動同步")
                                            } else {
                                                tr("唯讀")
                                            });
                                    } else if c.vault.local {
                                        ui.text(crate::lang::tr("自動同步"))
                                            .muted()
                                            .text_size(11)
                                            .w_fill()
                                            .truncate();
                                    } else {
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
                                                "同步检查 · {} 秒前",
                                                c.sync.last.elapsed().as_secs()
                                            )
                                        };
                                        ui.text(label)
                                            .text_size(11)
                                            .w_fill()
                                            .truncate()
                                            .text_color(if c.sync.error.is_some() {
                                                t.warning
                                            } else {
                                                t.muted_foreground
                                            })
                                            .tooltip(c.sync.error.as_deref().unwrap_or(
                                                crate::lang::tr("每 30 秒檢查伺服器版本"),
                                            ));
                                    }
                                });
                        } else {
                            ui.text(&label.subtitle)
                                .text_size(11)
                                .muted()
                                .w_fill()
                                .truncate();
                        }
                    });
                    ui.icon(I::ChevronUpDown)
                        .square(14)
                        .text_color(t.muted_foreground);
                })
                .1
        };
        if !enabled {
            return;
        }

        let mut menu = t.with_radius(12);
        menu.spacing = 4.;
        menu.font_size_sm = 13.;
        menu.border = t.foreground.alpha(0.14);
        menu.surface = t.surface.mix(t.foreground, 0.03);
        ui.with_theme(menu, |ui| {
            ui.popover(&card)
                .side(crate::blood::Side::Top)
                .align(if self.locked {
                    crate::blood::Align::Center
                } else {
                    crate::blood::Align::Start
                })
                .w(328)
                .children(|ui| {
                    let mut switch = None;
                    let mut lock = None;
                    let mut close = None;
                    ui.scroll()
                        .w_fill()
                        .h(((self.tabs.len() + 1).min(2) * 64) as i32)
                        .gap(2)
                        .children(|ui| {
                            for i in 0..=self.tabs.len() {
                                let l = self.tab_label(i);
                                ui.row()
                                    .w_fill()
                                    .h(62)
                                    .rounded(10)
                                    .items_center()
                                    .px(10)
                                    .gap(6)
                                    .bg(if i == self.index {
                                        graphite::panel(t)
                                    } else {
                                        t.background.alpha(0.)
                                    })
                                    .children(|ui| {
                                        let (_, row) = ui
                                            .row()
                                            .w_fill()
                                            .gap(8)
                                            .items_center()
                                            .rounded(9)
                                            .hover(|s| s.bg(t.foreground.alpha(0.06)))
                                            .children_with_response(|ui| {
                                                account_avatar(ui, &l.title, 36);
                                                ui.column().w_fill().gap(1).children(|ui| {
                                                    let short = if l.title.chars().count() > 28 {
                                                        format!(
                                                            "{}…",
                                                            l.title
                                                                .chars()
                                                                .take(27)
                                                                .collect::<String>()
                                                        )
                                                    } else {
                                                        l.title.clone()
                                                    };
                                                    if ui
                                                        .button(short)
                                                        .aria_label(&l.title)
                                                        .small()
                                                        .ghost()
                                                        .tooltip(&l.title)
                                                        .clicked()
                                                    {
                                                        switch = Some(i);
                                                    }
                                                    let (_, summary) = self.account_identity(i);
                                                    let host = summary
                                                        .strip_prefix("https://")
                                                        .unwrap_or(&summary);
                                                    ui.row()
                                                        .px(8)
                                                        .gap(6)
                                                        .items_center()
                                                        .w_fill()
                                                        .children(|ui| {
                                                            if l.locked {
                                                                ui.icon(I::Lock)
                                                                    .square(12)
                                                                    .text_color(t.muted_foreground);
                                                            }
                                                            ui.text(host)
                                                                .text_size(12)
                                                                .muted()
                                                                .w_fill()
                                                                .truncate()
                                                                .tooltip(&summary);
                                                        });
                                                });
                                            });
                                        if row.clicked() {
                                            switch = Some(i);
                                        }
                                        if i == self.index {
                                            ui.icon(I::Check)
                                                .square(16)
                                                .text_color(t.muted_foreground);
                                        }
                                        ui.context_menu(&row).children(|ui| {
                                            if !l.locked
                                                && l.icon != I::Key
                                                && ui
                                                    .menu_item(tr("鎖定保險庫"))
                                                    .icon(I::Lock)
                                                    .clicked()
                                            {
                                                lock = Some(i);
                                            }
                                            if !self.tabs.is_empty()
                                                && ui
                                                    .menu_item(tr("關閉保險庫"))
                                                    .icon(I::Close)
                                                    .danger()
                                                    .clicked()
                                            {
                                                close = Some(i);
                                            }
                                        });
                                    });
                            }
                        });
                    ui.menu_separator();
                    if self.locked && self.other_destinations(ui) {
                        ui.close_popover();
                        return;
                    }
                    if ui
                        .menu_item(tr("新增帳號…"))
                        .icon(I::User)
                        .shortcut(Shortcut::command('t'))
                        .disabled(!self.locked && self.connection.is_none())
                        .clicked()
                    {
                        self.new_tab();
                        return;
                    }
                    if let Some(i) = switch {
                        ui.close_popover();
                        self.switch(i);
                        return;
                    }
                    if let Some(i) = lock {
                        ui.close_popover();
                        self.lock_account(i);
                        return;
                    }
                    if let Some(i) = close {
                        ui.close_popover();
                        self.close_tab(i);
                        return;
                    }
                    if ui
                        .menu_item(tr("開啟 KeePass…"))
                        .icon(I::Database)
                        .clicked()
                    {
                        ui.show_file_dialog(
                            ("open-vault", self.epoch),
                            crate::blood::FileDialog::open_file().filter("KeePass", &["kdbx"]),
                        );
                    }
                    if !self.locked {
                        ui.menu_separator();
                    }
                    if !self.locked
                        && ui
                            .menu_item(tr("立即同步"))
                            .icon(I::Refresh)
                            .shortcut(Shortcut::command('r'))
                            .disabled(!self.can_sync())
                            .clicked()
                    {
                        self.change(Change::Sync);
                    }
                    if self
                        .connection
                        .as_ref()
                        .is_some_and(|c| !c.vault.local && !c.session.offline())
                    {
                        use cloud_ui::Screen;
                        for (title, icon, screen) in [
                            ("匯入保險庫", I::File, Screen::Import),
                            ("匯出保險庫", I::DownloadLine, Screen::Export(None)),
                            ("分享連結", I::Link, Screen::Links),
                            ("組織與集合", I::Layers, Screen::Organizations),
                        ] {
                            if ui.menu_item(tr(title)).icon(icon).clicked() {
                                self.browser.reveal = false;
                                self.browser.cloud = Some(cloud_ui::Panel::new(screen));
                            }
                        }
                    }
                    if self.connection.as_ref().is_some_and(|c| c.vault.local)
                        && ui
                            .menu_item(tr("匯出加密副本…"))
                            .icon(I::DownloadLine)
                            .disabled(self.watch.stale)
                            .clicked()
                    {
                        ui.show_file_dialog(
                            ("backup", self.epoch),
                            crate::blood::FileDialog::save_file()
                                .file_name("Backup.kdbx")
                                .filter("KeePass", &["kdbx"]),
                        );
                    }
                    if !self.locked
                        && ui
                            .menu_item(tr("帳號設定…"))
                            .icon(I::Gear)
                            .disabled(self.connection.is_none())
                            .clicked()
                    {
                        self.open_settings(ui);
                    }
                    ui.menu_separator();
                    if !self.locked
                        && ui
                            .menu_item(tr("鎖定全部"))
                            .icon(I::Lock)
                            .shortcut(Shortcut::command('l'))
                            .clicked()
                    {
                        self.lock();
                    }
                    if ui.menu_item(tr("登出…")).icon(I::Close).danger().clicked() {
                        ui.open_dialog(("logout", self.epoch));
                    }
                });
        });
        let dialog = ("logout", self.epoch);
        ui.dialog(dialog).title(tr("登出")).children(|ui|{
            ui.text(&label.title).font_semibold();
            ui.text(crate::lang::localized!("將關閉這個帳號並清除本次 Windows Hello 解鎖狀態。已儲存的加密離線副本會保留。","Close this account and clear its Windows Hello session. Saved encrypted offline copies will remain.", "将关闭这个账号并清除本次 Windows Hello 解锁状态。已保存的加密离线副本会保留。")).w_fill();
            ui.row().w_fill().items_center().children(|ui|{
                ui.spacer();
                if ui.button(tr("取消")).ghost().clicked(){ui.close_dialog();}
                if ui.button(tr("登出")).danger().clicked(){ui.close_dialog();self.sign_out_current();}
            });
        });
        if let Some(path) = ui
            .file_dialog_result(("open-vault", self.epoch))
            .and_then(|p| p.first())
            .cloned()
        {
            self.new_tab();
            self.server = 4;
            self.local = local::Form {
                path,
                ..Default::default()
            };
        }
        if let Some(path) = ui
            .file_dialog_result(("backup", self.epoch))
            .and_then(|p| p.first())
            && let Some(c) = &self.connection
            && let Backend::Local(store) = c.session.as_ref()
        {
            if store.export_copy(path).is_ok() {
                ui.toast(crate::lang::localized!(
                    "已匯出加密副本",
                    "Encrypted copy saved",
                    "已导出加密副本"
                ))
                .success();
            } else {
                ui.toast(crate::lang::localized!(
                    "匯出失敗，請同步並選擇新檔名",
                    "Sync and choose a new filename to export",
                    "导出失败，请同步并选择新文件名"
                ))
                .danger();
            }
        }
    }
    pub fn statusline(&mut self, ui: &mut Ui<'_>, workspace: bool) {
        let t = ui.theme();
        if !workspace {
            if self.locked && self.connection.is_none() && !self.tab_list {
                ui.row()
                    .w_fill()
                    .h(68)
                    .center()
                    .children(|ui| self.account_card(ui));
            } else if self.connection.is_some() || !self.tabs.is_empty() {
                ui.row()
                    .w_fill()
                    .h(62)
                    .px(12)
                    .items_center()
                    .children(|ui| self.account_card(ui));
            }
            return;
        }
        if self.connection.is_none() {
            return;
        }
        let (w, h) = ui.window_size();
        let editing = self.browser.editing();
        if self.collapsed && !editing {
            let x = if w < 1080. { 274. } else { 326. };
            ui.overlay(crate::blood::Place::At(x, h - 62.))
                .rounded(14)
                .bg(t.background)
                .children(|ui| self.account_card(ui));
        }
        let badge = self.dev.access_badge();
        let notices = self.notice_count();
        let bell_width = if editing {
            0.
        } else if notices > 0 {
            44.
        } else {
            28.
        };
        let width = if editing { 34. } else { 90. } + if badge { 28. } else { 0. } + bell_width;
        let seconds = self.clipboard.remaining();
        if seconds > 0 && !editing {
            ui.overlay(crate::blood::Place::At(w - width - 142., h - 41.))
                .rounded(14)
                .bg(t.background)
                .children(|ui| {
                    ui.row().h(28).px(8).items_center().children(|ui| {
                        ui.text(crate::lang::localized!(
                            "剪貼簿 {} 秒",
                            "Clipboard {}s",
                            "剪贴板 {} 秒",
                            seconds
                        ))
                        .text_sm()
                        .muted();
                    });
                });
        }
        ui.overlay(crate::blood::Place::At(w - width - 12., h - 44.))
            .rounded(16)
            .bg(t.background)
            .children(|ui| {
                ui.row()
                    .w(width)
                    .h(32)
                    .center()
                    .gap(2)
                    .rounded(16)
                    .bg(graphite::strong(t))
                    .border(1, graphite::edge(t))
                    .children(|ui| {
                        let button = |ui: &mut Ui<'_>, icon, label: &str, enabled: bool| {
                            ui.button(label)
                                .icon(icon)
                                .small()
                                .ghost()
                                .icon_only()
                                .tooltip(label)
                                .disabled(!enabled)
                                .clicked()
                        };
                        if badge && button(ui, I::Terminal, tr("開發者"), true) {
                            self.settings_tab = settings::Pane::Developer;
                            self.open_settings(ui);
                        }
                        if !editing {
                            self.notifications_bell(ui);
                            if button(ui, I::Refresh, tr("重新同步  Ctrl+R"), self.can_sync()) {
                                self.change(Change::Sync);
                            }
                            if button(ui, I::Gear, tr("解鎖與瀏覽器設定"), self.can_switch())
                            {
                                self.open_settings(ui);
                            }
                        }
                        if button(ui, I::Lock, tr("鎖定全部  Ctrl+L"), true) {
                            self.lock();
                        }
                    });
            });
    }
}
