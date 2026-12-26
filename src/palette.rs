use super::*;
use crate::lang::tr;
use cpui::{IconName as I, Key};
#[derive(Default)]
pub struct Palette {
    pub was_hidden: bool,
    shortcuts: bool,
    query: String,
    selected: usize,
}
#[derive(Clone)]
enum Target {
    Page(Page),
    Item(usize, Uuid),
    Resume,
    Shortcuts,
    Generate,
    Sync,
    Lock,
    Add,
    Tab,
    Tabs,
    Hide,
    Language,
}
struct Row {
    title: String,
    detail: String,
    icon: I,
    target: Target,
    score: u32,
}
impl Cwarden {
    pub fn open_palette(&mut self) {
        if self.idle() {
            self.tab_list = false;
            self.browser.reveal = false;
            self.palette = Some(Palette::default());
            self.epoch += 1;
        }
    }
    fn options(&self, q: &str) -> Vec<Row> {
        let mut rows = vec![];
        let mut add = |title: &str, keys: &str, icon, target| {
            let label = tr(title);
            if let Some(score) = if q.is_empty() {
                Some(0)
            } else {
                fuzzy::rank(q, label, &format!("{title} {keys}"))
            } {
                rows.push(Row {
                    title: label.into(),
                    detail: keys.into(),
                    icon,
                    target,
                    score,
                });
            }
        };
        let editing = self.browser.editing();
        if editing {
            add("繼續編輯", "Esc", I::FileText, Target::Resume);
        } else if let Some(c) = &self.connection {
            if !c.session.offline() && !self.watch.stale {
                add("新增項目", "Ctrl+N", I::Plus, Target::Add);
            }
            if self.can_sync() {
                add("立即同步", "Ctrl+R", I::Refresh, Target::Sync);
            }
            add("密碼產生器", "", I::Shuffle, Target::Page(Page::Generator));
            add("我的最愛", "", I::Star, Target::Page(Page::Favorites));
            add("通行金鑰", "", I::Key, Target::Page(Page::Passkeys));
            add("動態驗證碼", "", I::Timer, Target::Page(Page::Codes));
            add("密碼健檢", "", I::ShieldCheck, Target::Page(Page::Audit));
            add("附件", "", I::Paperclip, Target::Page(Page::Files));
            add("設定", "", I::Gear, Target::Page(Page::Integrations));
            add("鎖定所有保險庫", "Ctrl+L", I::Lock, Target::Lock);
        }
        if !editing && (self.connection.is_some() || self.locked) {
            add("開啟另一個保險庫", "Ctrl+T", I::Plus, Target::Tab);
        }
        if !editing {
            add("所有保險庫", "Ctrl+1–9", I::Layers, Target::Tabs);
        }
        add(
            "全域快捷鍵",
            &self.desktop.keys.active[0]
                .map(|k| k.label())
                .unwrap_or_default(),
            I::Gear,
            Target::Shortcuts,
        );
        add("複製新密碼", "", I::Shuffle, Target::Generate);
        add("語言", "English / 繁中", I::Globe, Target::Language);
        if self.desktop.tray.is_some() {
            add("隱藏到系統匣", "Ctrl+H", I::Minus, Target::Hide);
        }
        if !editing && !q.is_empty() && self.connection.is_some() {
            let query = Browser {
                search: q.into(),
                ..Default::default()
            };
            let mut collect = |idx: usize, c: &Connection, account: &str| {
                for (score, i) in query.ranked(&c.vault) {
                    let user = i.get("username");
                    let detail = if self.tabs.is_empty() {
                        user.into()
                    } else {
                        format!("{} · {}", account, user)
                    };
                    rows.push(Row {
                        title: i.name.clone(),
                        detail,
                        icon: I::FileText,
                        target: Target::Item(idx, i.id),
                        score,
                    });
                }
            };
            if let Some(c) = &self.connection {
                collect(self.index, c, &self.email);
            }
            for (i, tab) in self.tabs.iter().enumerate() {
                if let Some(c) = &tab.connection
                    && !tab.locked
                {
                    collect(i + usize::from(i >= self.index), c, &tab.email);
                }
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        rows
    }
    pub fn command_menu(&mut self, ui: &mut Ui<'_>) {
        let mut state = self.palette.take().unwrap();
        if ui.key_pressed(Key::Escape) {
            if state.was_hidden {
                ui.hide_window();
            }
            self.epoch += 1;
            return;
        }
        if state.shortcuts {
            let mut done = false;
            let surface = ui.theme().surface;
            ui.column().fill().items_center().children(|ui| {
                ui.row().h(55);
                ui.column()
                    .w(615)
                    .gap(10)
                    .p(18)
                    .rounded(8)
                    .bg(surface)
                    .children(|ui| {
                        self.desktop.keys.settings(ui, self.desktop.tray.as_ref());
                        ui.separator();
                        for (name, key) in [
                            ("命令面板", "Ctrl+K"),
                            ("鎖定所有保險庫", "Ctrl+L"),
                            ("隱藏到系統匣", "Ctrl+H"),
                            ("搜尋保險庫", "Ctrl+F"),
                            ("新增項目", "Ctrl+N"),
                            ("立即同步", "Ctrl+R"),
                            ("開啟另一個保險庫", "Ctrl+T"),
                            ("所有保險庫", "Ctrl+1–9"),
                        ] {
                            ui.row().w_fill().items_center().children(|ui| {
                                ui.text(tr(name)).text_sm();
                                ui.spacer();
                                ui.text(key).text_sm().muted();
                            });
                        }
                        done = ui.button(tr("返回命令面板")).ghost().clicked();
                    });
            });
            if done {
                state.shortcuts = false;
                self.epoch += 1;
            }
            self.palette = Some(state);
            return;
        }
        let mut chosen = None;
        let t = ui.theme();
        ui.column().fill().items_center().children(|ui| {
            ui.row().h(68);
            ui.column()
                .w(614)
                .bg(t.surface)
                .rounded(8)
                .border(1, t.border)
                .gap(3)
                .p(10)
                .children(|ui| {
                    let enter = ui.take_key(Key::Enter);
                    let down = ui.take_key(Key::Down);
                    let up = ui.take_key(Key::Up);
                    let search = ui
                        .row()
                        .items_center()
                        .gap(10)
                        .px(10)
                        .h(36)
                        .w_fill()
                        .children(|ui| {
                            ui.icon(I::Search).size(16).text_color(t.muted_foreground);
                            ui.text_input(&mut state.query)
                                .unframed()
                                .placeholder(tr("搜尋命令或項目"))
                                .aria_label(tr("命令面板"))
                                .w_fill()
                                .large()
                                .autofocus()
                                .response()
                        });
                    ui.separator();
                    if search.changed() {
                        state.selected = 0;
                    }
                    let rows = self.options(state.query.trim());
                    if down {
                        state.selected += 1;
                    }
                    if up {
                        state.selected = state.selected.saturating_sub(1);
                    }
                    if ui.input().scroll < 0.0 {
                        state.selected += 1;
                    }
                    if ui.input().scroll > 0.0 {
                        state.selected = state.selected.saturating_sub(1);
                    }
                    state.selected = state.selected.min(rows.len().saturating_sub(1));
                    if enter {
                        chosen = rows.get(state.selected).map(|r| r.target.clone());
                    }
                    if rows.is_empty() {
                        ui.text(tr("沒有符合的項目")).muted();
                    }
                    let start = state.selected.saturating_sub(7);
                    for (idx, row) in rows.iter().enumerate().skip(start).take(8) {
                        let active = idx == state.selected;
                        let bg = if active { t.selection } else { t.surface };
                        let (_, hit) = ui
                            .row()
                            .w_fill()
                            .items_center()
                            .rounded(6)
                            .px(11)
                            .gap(10)
                            .h(34)
                            .bg(bg)
                            .hover(|s| s.bg(bg.mix(t.accent, 0.08)))
                            .children_with_response(|ui| {
                                ui.icon(row.icon).size(16).text_color(if active {
                                    t.ring
                                } else {
                                    t.muted_foreground
                                });
                                ui.text(&row.title).w_fill().truncate();
                                if !row.detail.is_empty() {
                                    ui.text(&row.detail).muted().text_sm().truncate();
                                }
                            });
                        if hit.hovered() {
                            ui.set_cursor(cpui::CursorIcon::Pointer);
                        }
                        if hit.clicked() {
                            chosen = Some(row.target.clone());
                        }
                    }
                    ui.separator();
                    ui.row().items_center().px(7).w_fill().children(|ui| {
                        ui.text(tr("↑↓ 選擇     Enter 執行     Esc 關閉"))
                            .muted()
                            .text_sm();
                        ui.spacer();
                        ui.text(format!(
                            "{} / {}",
                            if rows.is_empty() {
                                0
                            } else {
                                state.selected + 1
                            },
                            rows.len()
                        ))
                        .text_sm()
                        .muted();
                    });
                });
        });
        let Some(target) = chosen else {
            self.palette = Some(state);
            return;
        };
        self.epoch += 1;
        match target {
            Target::Page(page) => {
                self.browser.page = page;
                self.browser.search.clear();
                self.browser.select(None);
            }
            Target::Shortcuts => {
                state.shortcuts = true;
                self.palette = Some(state);
            }
            Target::Resume => {}
            Target::Generate => {
                let mut g = Generator::default();
                g.roll();
                self.clipboard.copy(ui, &Zeroizing::new(g.value));
            }
            Target::Item(index, id) => {
                if self.index != index {
                    self.switch(index);
                }
                if self.index != index || self.connection.is_none() {
                    return;
                }
                self.browser.page = Page::All;
                self.browser.search.clear();
                self.browser.select(Some(id));
            }
            Target::Sync => self.change(Change::Sync),
            Target::Add => self.browser.new_item(),
            Target::Tab => self.new_tab(),
            Target::Tabs => self.tab_list = true,
            Target::Lock => self.lock(),
            Target::Hide => {
                self.clipboard.clear(true);
                ui.hide_window();
            }
            Target::Language => {
                lang::set(!lang::english());
                ui.set_locale(if lang::english() {
                    Locale::en()
                } else {
                    Locale::zh_tw()
                });
                if let Err(e) = self.desktop.persist() {
                    self.error = e.to_string();
                }
            }
        }
        ui.request_repaint();
    }
}
