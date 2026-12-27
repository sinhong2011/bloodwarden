use super::*;
use crate::{
    autotype::{Native, Part},
    lang::tr,
};
pub enum Context {
    App(Native),
    Browser(bridge::Site),
    Request(Box<bridge::Request>),
}
impl Context {
    fn label(&self) -> String {
        match self {
            Self::App(app) => app.label(),
            Self::Browser(site) => site.origin.clone(),
            Self::Request(req) => req.origin.clone(),
        }
    }
    fn expired(&self) -> bool {
        match self {
            Self::App(app) => app.expired(),
            Self::Browser(site) => site.expired(),
            Self::Request(req) => Instant::now() >= req.until,
        }
    }
}
use cpui::{IconName as I, Key};
pub fn window() -> cpui::Window {
    cpui::Window::named("command-palette")
}
pub fn options(logo: Bitmap) -> Options {
    Options::new(tr("命令面板"))
        .size(614, 382)
        .centered()
        .resizable(false)
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(true)
        .icon(logo)
}
#[derive(Default)]
pub struct Palette {
    pub floating: bool,
    pub fill_only: bool,
    pub context: Option<Context>,
    failed: bool,
    focused: bool,
    focus_requested: bool,
    shortcuts: bool,
    query: String,
    selected: usize,
}
#[derive(Clone)]
enum Target {
    Page(Page),
    Audit(health::Filter),
    Item(usize, Uuid),
    Fill(usize, Uuid, Part),
    Copy(usize, Uuid, &'static str),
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
    pub fn floating(&self) -> bool {
        self.palette.as_ref().is_some_and(|p| p.floating)
    }
    pub fn floating_ui(&mut self, ui: &mut Ui<'_>) {
        if let Some(panel) = &mut self.palette
            && panel.floating
        {
            // The tray owner is on another thread. Ask for focus once the
            // palette itself has a native window, never on subsequent redraws.
            if !std::mem::replace(&mut panel.focus_requested, true) && !ui.window_focused() {
                ui.focus_window();
            }
            if ui.window_focused() {
                panel.focused = true;
                let input = ui.input();
                if input.pressed
                    || !input.text.is_empty()
                    || !input.shortcuts.is_empty()
                    || !input.keys.is_empty()
                {
                    self.last = Instant::now();
                }
            } else if panel.focused {
                self.palette = None;
                ui.close_window();
                return;
            }
            if ui.shortcut_pressed(Shortcut::command('l')) {
                self.lock();
            } else if ui.shortcut_pressed(Shortcut::command('k')) {
                self.palette = None;
            } else {
                ui.key(self.epoch, |ui| self.command_menu(ui));
            }
        }
        if !self.floating() {
            ui.close_window();
        }
    }
    pub fn open_palette(&mut self) {
        if self.idle() {
            self.tab_list = false;
            self.browser.reveal = false;
            self.palette = Some(Palette::default());
            self.epoch += 1;
        }
    }
    pub fn fill_context(&self) -> Option<Context> {
        if self.browser.editing() || self.locked {
            return None;
        }
        let window = autotype::Window::foreground()?;
        if window.browser() {
            self.bridge
                .site(window, &self.connection.as_ref()?.vault)
                .map(Context::Browser)
        } else {
            window.native(self.desktop.keys.titles).map(Context::App)
        }
    }
    fn can_fill_from(&self, index: usize) -> bool {
        if !self.idle() || self.browser.editing() || self.locked {
            return false;
        }
        let (watch, c) = if index == self.index {
            (&self.watch, self.connection.as_ref())
        } else if let Some(tab) = self.tabs.get(index - usize::from(index > self.index)) {
            if tab.locked
                || tab.browser.editing()
                || tab
                    .last
                    .is_some_and(|last| last.elapsed() >= self.desktop.time.idle())
            {
                return false;
            }
            (&tab.watch, tab.connection.as_ref())
        } else {
            return false;
        };
        !watch.stale && c.is_some_and(|c| c.vault.local || !c.session.offline())
    }
    fn fill(&mut self, context: &Context, index: usize, id: Uuid, part: Part) -> bool {
        if !self.can_fill_from(index) || context.expired() {
            return false;
        }
        let Some(item) = self.palette_item(index, id).filter(|i| i.kind == 1) else {
            return false;
        };
        match context {
            Context::App(app) => app.fill(item, part),
            Context::Request(req) => {
                index == self.index && part == Part::Login && req.approve(item).is_ok()
            }
            Context::Browser(site) => {
                index == self.index
                    && part == Part::Login
                    && self
                        .connection
                        .as_ref()
                        .is_some_and(|c| self.bridge.choose(site, id, &c.vault))
            }
        }
    }
    fn options(&self, q: &str, panel: &Palette) -> Vec<Row> {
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
            add(
                "密碼健檢",
                "",
                I::ShieldCheck,
                Target::Audit(health::Filter::All),
            );
            if !q.is_empty() && !panel.fill_only {
                for filter in health::Filter::CATEGORIES.into_iter().skip(1) {
                    add(
                        filter.title(),
                        tr("密碼健檢"),
                        I::ShieldCheck,
                        Target::Audit(filter),
                    );
                }
            }
            add("附件", "", I::Paperclip, Target::Page(Page::Files));
            add("設定", "", I::Gear, Target::Page(Page::Integrations));
            add("鎖定所有保險庫", "Ctrl+L", I::Lock, Target::Lock);
        }
        if !editing && self.connection.is_none() {
            add(
                if self.locked {
                    "解鎖保險庫"
                } else {
                    "開啟保險庫"
                },
                "",
                I::Lock,
                Target::Resume,
            );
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
        if panel.fill_only {
            rows.clear();
            if panel.context.is_none() {
                return rows;
            }
        }
        if !editing && (!q.is_empty() || panel.context.is_some()) && self.connection.is_some() {
            let query = Browser {
                search: q.into(),
                ..Default::default()
            };
            let mut collect = |idx: usize, c: &Connection, account: &str| {
                if panel.context.is_some() && !self.can_fill_from(idx) {
                    return;
                }
                for (mut score, i) in query.ranked(&c.vault) {
                    let target = if let Some(ctx) = &panel.context {
                        if i.kind != 1 || i.get("password").is_empty() {
                            continue;
                        }
                        let rank = match ctx {
                            Context::Browser(site)
                                if idx == self.index && site.items.contains(&i.id) =>
                            {
                                5
                            }
                            Context::Request(req) if idx == self.index && req.matches(i) => 5,
                            Context::Browser(_) | Context::Request(_) => continue,
                            Context::App(app) => app.rank(i),
                        };
                        if rank == 0 && q.is_empty() && !panel.fill_only {
                            continue;
                        }
                        score = score.saturating_add(if q.is_empty() {
                            rank * 100 + u32::from(i.favorite)
                        } else {
                            rank
                        });
                        Target::Fill(idx, i.id, Part::Login)
                    } else {
                        Target::Item(idx, i.id)
                    };
                    let user = i.get("username");
                    let detail = if self.tabs.is_empty() {
                        user.into()
                    } else {
                        format!("{} · {}", account, user)
                    };
                    rows.push(Row {
                        title: i.name.clone(),
                        detail,
                        icon: if panel.context.is_some() {
                            I::Key
                        } else {
                            I::FileText
                        },
                        target,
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
    fn palette_item(&self, index: usize, id: Uuid) -> Option<&Item> {
        let c = if index == self.index {
            self.connection.as_ref()?
        } else {
            let tab = self.tabs.get(index - usize::from(index > self.index))?;
            if tab.locked
                || tab
                    .last
                    .is_some_and(|t| t.elapsed() >= self.desktop.time.idle())
            {
                return None;
            }
            tab.connection.as_ref()?
        };
        c.vault.get(id).filter(|item| Page::All.accepts(item))
    }
    pub fn command_menu(&mut self, ui: &mut Ui<'_>) {
        let mut state = self.palette.take().unwrap();
        if ui.key_pressed(Key::Escape) {
            self.epoch += 1;
            return;
        }
        if state.shortcuts {
            let mut done = false;
            if state.floating && (ui.window_size().1 - 622.).abs() > 1. {
                ui.set_window_size(615, 622);
            }
            let surface = ui.theme().surface;
            ui.column().fill().items_center().children(|ui| {
                if !state.floating {
                    ui.row().h(55);
                }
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
        let filling = state.fill_only || state.context.is_some();
        let expired = state.context.as_ref().is_some_and(Context::expired);
        if filling {
            ui.request_repaint_after(Duration::from_secs(1));
        }
        let t = ui.theme();
        ui.column().fill().items_center().children(|ui| {
            if !state.floating {
                ui.row().h(68);
            }
            ui.column()
                .w(614)
                .bg(t.surface)
                .rounded(8)
                .border(1, t.border)
                .gap(3)
                .p(10)
                .children(|ui| {
                    let actions = [
                        (
                            "username",
                            Shortcut::command(Key::Enter),
                            "複製帳號",
                            "Ctrl+Enter",
                        ),
                        (
                            "password",
                            Shortcut::new(Key::Enter).alt(),
                            "複製密碼",
                            "Alt+Enter",
                        ),
                        (
                            "totp",
                            Shortcut::command(Key::Enter).shift(),
                            "複製驗證碼",
                            "Ctrl+Shift+Enter",
                        ),
                    ];
                    let copy = actions
                        .iter()
                        .find(|(_, shortcut, _, _)| ui.shortcut_pressed(*shortcut))
                        .map(|a| a.0);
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
                                .placeholder(tr(if state.fill_only{"搜尋登入帳號"}else{"搜尋命令或項目"}))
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
                    if filling {
                        let label=if state.failed{tr("填入中止，請回到原欄位再試一次。").to_string()}
                            else if expired{tr("已逾時，請回到登入欄位再按快捷鍵。").to_string()}
                            else if self.connection.is_none(){tr("請先解鎖保險庫").to_string()}
                            else if let Some(ctx)=&state.context {ctx.label()}
                            else{tr("請先點選登入欄位，瀏覽器需啟用網站填入。").to_string()};
                        ui.row().w_fill().px(10).gap(9).items_center().h(28).children(|ui|{
                            ui.text(tr("自動填入")).text_sm().text_color(t.ring);
                            ui.text(&label).text_sm().muted().w_fill().truncate().tooltip(&label);
                        });
                    }
                    let rows = if expired || state.failed {vec![]}else{self.options(state.query.trim(),&state)};
                    if state.floating {
                        let height = (94 + if filling{31}else{0} + 37 * rows.len().clamp(1, 8)) as f32;
                        if (ui.window_size().1 - height).abs() > 1. {
                            ui.set_window_size(614, height);
                        }
                    }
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
                    if enter && copy.is_none() {
                        chosen = rows.get(state.selected).map(|r| r.target.clone());
                    }
                    if rows.is_empty() && (!filling || (state.context.is_some() && !expired && !state.failed)) {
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
                    ui.row()
                        .items_center()
                        .px(7)
                        .h(26)
                        .gap(6)
                        .w_fill()
                        .children(|ui| {
                            if let Some(Target::Fill(index,id,_))=rows.get(state.selected).map(|r|&r.target) {
                                let password_only=matches!(&state.context,Some(Context::App(app)) if app.password_only());
                                ui.text(tr(if password_only{"Enter 填入密碼"}else{"Enter 填入"})).text_sm().muted();
                                if matches!(state.context,Some(Context::App(_))) && !password_only {
                                    for (field,key,label,part) in [
                                        ("username","Ctrl+Enter","只填帳號",Part::Username),
                                        ("password","Alt+Enter","只填密碼",Part::Password)]{
                                        if ui.button(tr(label)).small().ghost().tooltip(key).clicked() || copy==Some(field) {
                                            chosen=Some(Target::Fill(*index,*id,part));
                                        }
                                    }
                                }
                            }else if let Some(Target::Item(index, id)) =
                                rows.get(state.selected).map(|r| &r.target)
                                && let Some(item) = self.palette_item(*index, *id)
                            {
                                ui.text(tr("Enter 開啟")).text_sm().muted();
                                for (field, _, label, hint) in actions {
                                    if !item.get(field).is_empty()
                                        && (ui
                                            .button(tr(label))
                                            .small()
                                            .ghost()
                                            .tooltip(hint)
                                            .clicked()
                                            || copy == Some(field))
                                    {
                                        chosen = Some(Target::Copy(*index, *id, field));
                                    }
                                }
                            } else {
                                ui.text(tr(if rows.is_empty(){"Esc 關閉"}else{"↑↓ 選擇     Enter 執行     Esc 關閉"}))
                                    .muted()
                                    .text_sm();
                            }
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
        if state.floating
            && matches!(
                target,
                Target::Page(_)
                    | Target::Audit(_)
                    | Target::Item(..)
                    | Target::Tab
                    | Target::Tabs
                    | Target::Add
                    | Target::Resume
            )
        {
            ui.open_window(cpui::Window::MAIN, Options::new("Cwarden"));
        }
        match target {
            Target::Audit(filter) => self.browser.show_audit(filter, None),
            Target::Page(page) => {
                self.browser.page = page;
                self.browser.search.clear();
                self.browser.select(None);
            }
            Target::Shortcuts => {
                state.shortcuts = true;
                self.palette = Some(state);
            }
            Target::Fill(index, id, part) => {
                if !state
                    .context
                    .as_ref()
                    .is_some_and(|ctx| self.fill(ctx, index, id, part))
                {
                    state.failed = true;
                    self.palette = Some(state);
                }
            }
            Target::Copy(index, id, field) => {
                if let Some(item) = self.palette_item(index, id) {
                    let value = if field == "totp" {
                        tools::otp(item.get(field)).map(|v| v.0)
                    } else {
                        Some(item.get(field).to_owned())
                    };
                    if let Some(value) = value.filter(|s| !s.is_empty()) {
                        if !self.clipboard.try_copy(ui, &Zeroizing::new(value)) {
                            self.palette = Some(state);
                        }
                    } else {
                        ui.toast(tr("無法產生驗證碼")).danger();
                        self.palette = Some(state);
                    }
                }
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
                self.browser.reveal_selection = true;
            }
            Target::Sync => self.change(Change::Sync),
            Target::Add => self.browser.new_item(),
            Target::Tab => self.new_tab(),
            Target::Tabs => self.tab_list = true,
            Target::Lock => self.lock(),
            Target::Hide => {
                self.clipboard.clear(true);
                if state.floating {
                    self.desktop.hide_next = true;
                    ui.waker().wake();
                } else {
                    ui.hide_window();
                }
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
