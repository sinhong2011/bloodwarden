use super::*;
mod popover;
mod query;
mod quick;
mod secret;
#[cfg(test)]
mod tests;
mod tray_cards;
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
use crate::blood::{IconName as I, Key};
#[test]
fn prefill_recognizes_origins_and_skips_filters() {
    for text in [
        "",
        "> login",
        "has:attachment",
        "work type:note",
        "#private",
        "IS:weak",
        "https://alice:secret@example.org/",
        "ftp://files.example.org",
        "https://",
    ] {
        assert!(LoginPrefill::parse(text).is_none());
    }
    for text in [
        "www.Example.org",
        "http://www.example.org/reset?x=1#fragment",
    ] {
        let draft = LoginPrefill::parse(text).unwrap();
        assert_eq!(draft.name, "example.org");
        assert_eq!(draft.uri.as_deref(), Some("https://www.example.org"));
    }
    for text in ["Alice Smith", "alice@example.org", "公司帳號"] {
        let draft = LoginPrefill::parse(text).unwrap();
        assert_eq!(draft.name, text);
        assert!(draft.uri.is_none());
    }
}
#[derive(Clone)]
pub(crate) struct LoginPrefill {
    pub name: String,
    uri: Option<String>,
}
impl LoginPrefill {
    pub fn parse(query: &str) -> Option<Self> {
        let text = query.trim();
        if text.is_empty()
            || text.starts_with('>')
            || text.len() > 2048
            || text.contains(char::is_control)
            || text.split_whitespace().any(|word| {
                let token = word.to_ascii_lowercase();
                token.starts_with('#')
                    || ["has:", "is:", "type:", "vault:", "folder:", "in:"]
                        .iter()
                        .any(|p| token.starts_with(p))
            })
        {
            return None;
        }
        let explicit = text.contains("://");
        if text.contains('@') && !explicit && text.contains(':') {
            return None;
        }
        if !explicit
            && (text.contains(char::is_whitespace)
                || text.contains('@')
                || !text.split(['/', '?', '#']).next()?.contains('.'))
        {
            return (text.chars().count() <= 200).then(|| Self {
                name: text.into(),
                uri: None,
            });
        }
        // A pasted sign-in link may contain a reset token. Keep only its origin.
        let mut url = if explicit {
            reqwest::Url::parse(text).ok()?
        } else {
            reqwest::Url::parse(&format!("https://{text}")).ok()?
        };
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || text.contains('\\')
        {
            return None;
        }
        url.set_scheme("https").ok()?;
        let host = url.host_str()?;
        if !explicit && host.rsplit('.').next()?.len() < 2 && url.domain().is_some() {
            return None;
        }
        Some(Self {
            name: host.strip_prefix("www.").unwrap_or(host).into(),
            uri: Some(url.origin().ascii_serialization()),
        })
    }
    pub fn start(self, browser: &mut Browser) {
        browser.create_kind(1);
        if let Some(item) = &mut browser.draft {
            item.name = self.name;
            if let Some(uri) = self.uri {
                item.data.insert("uri", uri);
            }
        }
    }
}
pub fn window() -> crate::blood::Window {
    crate::blood::Window::named("command-palette")
}
fn palette_height(rows: usize, filling: bool) -> i32 {
    94 + if filling { 31 } else { 0 } + 37 * rows.clamp(1, 8) as i32
}
pub fn options() -> Options {
    Options::new(tr("命令面板"))
        .size(614, 382)
        .always_on_top(true)
}
#[derive(Default)]
pub struct Palette {
    // Changing a panel page must not remount the vault behind it.
    revision: u64,
    pub anchor: Option<(i32, i32)>,
    site: Option<bridge::Site>,
    saving: bool,
    saved_at: Option<Instant>,
    shelf: u8,
    unlock: popover::Unlock,
    actions: Option<(usize, Uuid, usize)>,
    large: bool,
    pub fill_only: bool,
    pub context: Option<Context>,
    failed: bool,
    focused: bool,
    focus_requested: bool,
    shortcuts: bool,
    pub(crate) query: String,
    generated: Option<secret::Generated>,
    selected: usize,
}
#[derive(Clone)]
enum Target {
    Site(Uuid),
    Developer,
    Send,
    Dismiss,
    Visit(usize, Uuid),
    Quit,
    Actions(usize, Uuid),
    Run(usize, Uuid, item_menu::Command),
    Custom(usize, Uuid, usize),
    Large,
    Generator,
    Complete(String),
    CopyGenerated,
    SaveGenerated,
    Settings,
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
    Create(u8),
    FromSearch(LoginPrefill),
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

fn keycap(ui: &mut Ui<'_>, key: &str) {
    let t = ui.theme();
    ui.row()
        .h(20)
        .px(6)
        .center()
        .rounded(5)
        .bg(t.muted)
        .border(1, t.border)
        .children(|ui| {
            ui.text(key).text_sm().font_medium();
        });
}

fn hint(ui: &mut Ui<'_>, key: &str, label: &str) {
    ui.row().items_center().gap(5).children(|ui| {
        keycap(ui, key);
        ui.text(label).text_sm().muted();
    });
}

fn navigation_hint(ui: &mut Ui<'_>) {
    ui.row().items_center().gap(3).children(|ui| {
        keycap(ui, "↑");
        keycap(ui, "↓");
    });
    ui.text(crate::lang::localized!("選擇", "Select", "选择"))
        .text_sm()
        .muted();
}

// The shortcut and its caption share one hit target and one tab stop.
fn shortcut_action(ui: &mut Ui<'_>, label: &str, key: &str) -> bool {
    let t = ui.theme();
    let (_, response) = ui
        .row()
        .items_center()
        .h(26)
        .gap(5)
        .px(5)
        .rounded(6)
        .hover(|s| s.bg(t.muted))
        .aria_label(label)
        .tooltip(key)
        .children_with_response(|ui| {
            ui.text(label).text_sm().font_medium();
            keycap(ui, key);
        });
    response.clicked()
}

fn result_row(ui: &mut Ui<'_>, row: &Row, active: bool, generated: Option<&str>) -> bool {
    let t = ui.theme();
    let destructive = matches!(
        row.target,
        Target::Run(_, _, item_menu::Command::Move(Action::Trash))
    );
    let icon = if destructive {
        t.danger
    } else if active {
        t.ring
    } else {
        t.muted_foreground
    };
    let bg = if active { t.selection } else { t.surface };
    let (_, response) = ui
        .row()
        .w_fill()
        .h(34)
        .items_center()
        .rounded(7)
        .px(10)
        .gap(10)
        .bg(bg)
        .border(i32::from(active), t.ring.alpha(0.24))
        .hover(|s| s.bg(bg.mix(t.accent, 0.08)))
        .children_with_response(|ui| {
            ui.icon(row.icon).square(16).text_color(icon);
            if let Some(secret) = generated {
                ui.text(secret).mono().w_fill().truncate();
            } else {
                let title = ui.text(&row.title).w_fill().truncate();
                if active {
                    title.font_semibold();
                }
            }
            if row.detail.is_empty() {
                return;
            }
            // Only command metadata represents keys. An account or username
            // resembling a hotkey must stay ordinary, bounded text.
            if matches!(
                row.target,
                Target::Add
                    | Target::Create(_)
                    | Target::Sync
                    | Target::Lock
                    | Target::Tab
                    | Target::Tabs
                    | Target::Resume
                    | Target::Shortcuts
                    | Target::Hide
            ) {
                keycap(ui, &row.detail);
            } else {
                ui.text(&row.detail)
                    .w(208)
                    .text_align(crate::blood::Align::End)
                    .text_size(13)
                    .text_color(if active {
                        t.foreground.mix(t.muted_foreground, 0.55)
                    } else {
                        t.muted_foreground
                    })
                    .truncate();
            }
        });
    response.clicked()
}

fn empty_search(ui: &mut Ui<'_>, height: i32) {
    ui.row()
        .h(height)
        .w_fill()
        .items_center()
        .px(10)
        .gap(10)
        .children(|ui| {
            ui.text(tr("沒有符合的項目")).font_semibold();
            ui.text(crate::lang::localized!(
                "試試較短的關鍵字或移除篩選條件。",
                "Try a shorter search or remove a filter.",
                "试试较短的关键词或移除筛选条件。"
            ))
            .text_sm()
            .muted()
            .w_fill()
            .truncate();
        });
}

impl Bloodwarden {
    pub(crate) fn tray_open(&self) -> bool {
        self.palette.as_ref().is_some_and(|p| p.anchor.is_some())
    }
    pub(crate) fn tray_saving(&self) -> bool {
        self.palette.as_ref().is_some_and(|p| p.saving)
    }
    pub(crate) fn tray_idle(&self) -> bool {
        self.palette.as_ref().is_some_and(|p| {
            p.anchor.is_some()
                && !p.saving
                && p.actions.is_none()
                && p.generated.is_none()
                && !p.shortcuts
                && p.query.is_empty()
        })
    }
    pub(crate) fn open_tray(
        &mut self,
        app: &mut crate::blood::AppControl<'_>,
        anchor: (i32, i32),
        foreground: Option<autotype::Window>,
    ) {
        self.browser.reveal = false;
        let site = foreground.and_then(|w| self.bridge.site(w, &self.connection.as_ref()?.vault));
        self.palette = Some(Palette {
            anchor: Some(anchor),
            site,
            ..Default::default()
        });
        app.open_window(
            window(),
            options().size(400, if self.locked { 178 } else { 320 }),
        );
    }
    pub fn floating(&self) -> bool {
        self.palette.is_some()
    }
    pub(crate) fn dismiss_palette(&mut self) {
        if self.palette.take().is_some_and(|p| p.unlock.waiting) && self.locked {
            // Drop the receiver so a late authentication result cannot unlock a dismissed panel.
            self.pending = None;
        }
    }
    pub fn floating_ui(&mut self, ui: &mut Ui<'_>) {
        if self.pending.is_some() {
            self.poll(ui);
        }
        if let Some(panel) = &mut self.palette {
            // The tray owner is on another thread. Ask for focus once the
            // palette itself has a native window, never on subsequent redraws.
            if !std::mem::replace(&mut panel.focus_requested, true) && !ui.window_focused() {
                ui.focus_window();
            }
            if ui.window_focused() {
                panel.focused = true;
                let input = ui.input();
                if input.pressed
                    || input.edited()
                    || !input.shortcuts.is_empty()
                    || !input.keys.is_empty()
                {
                    self.last = Instant::now();
                }
            } else if panel.focused && !panel.unlock.hello && !self.dev.ssh_verifying() {
                self.dismiss_palette();
                ui.close_window();
                return;
            }
            if ui.shortcut_pressed(Shortcut::command('l')) {
                self.lock();
            } else if ui.shortcut_pressed(Shortcut::command('k')) {
                self.dismiss_palette();
            } else {
                ui.key((self.epoch, panel.revision), |ui| self.command_menu(ui));
            }
        }
        if !self.floating() {
            ui.close_window();
        }
    }
    pub fn open_palette(&mut self) {
        if self.idle() {
            self.browser.reveal = false;
            self.palette = Some(Palette::default());
        }
    }
    pub fn toggle_palette(&mut self, ui: &mut Ui<'_>) {
        if self.palette.is_some() {
            self.dismiss_palette();
        } else if self.idle() {
            self.open_palette();
            ui.open_window(window(), options());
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
    #[cfg(feature = "ui-fixture")]
    pub(crate) fn palette_fixture_options(&self) -> Options {
        let panel = self.palette.as_ref().unwrap();
        let count = self.options(&panel.query, panel).len();
        options().size(614, palette_height(count, false))
    }
    fn options(&self, q: &str, panel: &Palette) -> Vec<Row> {
        let commands_only = !panel.fill_only && panel.context.is_none() && q.starts_with('>');
        let q = if commands_only {
            q[1..].trim_start()
        } else {
            q
        };
        let accounts = self.search_accounts(panel);
        let mut scopes = if commands_only {
            query::Query::default()
        } else {
            query::Query::parse(q, &accounts)
        };
        let q = if commands_only {
            q
        } else {
            scopes.text.as_str()
        };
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
        let writable = self
            .connection
            .as_ref()
            .is_some_and(|c| !c.session.offline())
            && self.can_switch()
            && !self.locked
            && !self.watch.stale
            && !self.watch.checking;
        let create = writable
            && !scopes.scoped
            && panel.generated.is_none()
            && !panel.fill_only
            && panel.context.is_none()
            && (commands_only || !q.is_empty());
        if editing {
            add("繼續編輯", "Esc", I::FileText, Target::Resume);
        } else if let Some(c) = &self.connection {
            if writable {
                add("新增項目", "Ctrl+N", I::Plus, Target::Add);
                if create {
                    for kind in sidebar::available_kinds(c.vault.local) {
                        add(
                            sidebar::new_label(kind),
                            match kind {
                                1 => "Ctrl+N",
                                2 => "Ctrl+Shift+N",
                                _ => "",
                            },
                            view::kind_icon(kind),
                            Target::Create(kind),
                        );
                    }
                }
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
            add("設定", "", I::Gear, Target::Settings);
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
        add(
            "語言",
            lang::current().next().name(),
            I::Globe,
            Target::Language,
        );
        if self.desktop.tray.is_some() {
            add("隱藏到系統匣", "Ctrl+H", I::Minus, Target::Hide);
        }
        if scopes.scoped || panel.fill_only {
            rows.clear();
            if panel.fill_only && panel.context.is_none() {
                return rows;
            }
        }
        rows.append(&mut scopes.suggestions);
        if let Some(g) = &panel.generated
            && !g.value.is_empty()
        {
            rows.insert(0, g.row());
        }
        if !commands_only
            && !editing
            && (scopes.scoped || !q.is_empty() || panel.context.is_some())
            && self.connection.is_some()
        {
            let query = Browser {
                search: q.into(),
                ..Default::default()
            };
            for (idx, account, vault) in accounts {
                if scopes.account.is_some_and(|n| n != idx) {
                    continue;
                }
                let folders = scopes.folder_ids(vault);
                for (mut score, i) in query.rank_items(vault, false) {
                    if scopes.kind.is_some_and(|k| k != i.kind)
                        || folders
                            .as_ref()
                            .is_some_and(|ids| !ids.contains(i.folder.as_str()))
                    {
                        continue;
                    }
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
                        if rank == 0 && q.is_empty() && !scopes.scoped && !panel.fill_only {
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
                        icon: view::kind_icon(i.kind),
                        target,
                        score,
                    });
                }
            }
        }
        if create
            && !commands_only
            && !rows.iter().any(|r| matches!(r.target, Target::Item(..)))
            && let Some(prefill) = LoginPrefill::parse(q)
        {
            rows.push(Row {
                title: crate::lang::localized!(
                    "新增登入資料「{}」",
                    "New Login “{}”",
                    "添加登录信息「{}」",
                    prefill.name
                ),
                detail: prefill
                    .uri
                    .clone()
                    .filter(|uri| uri.chars().count() <= 36)
                    .unwrap_or_default(),
                icon: I::Plus,
                target: Target::FromSearch(prefill),
                score: 0,
            });
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        rows
    }
    fn palette_item(&self, index: usize, id: Uuid) -> Option<&Item> {
        if self.locked || self.connection.is_none() || self.browser.editing() {
            return None;
        }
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
        if self.locked && !state.unlock.commands {
            self.panel_unlock(ui, state);
            return;
        }
        if state.unlock.waiting {
            state.unlock = Default::default();
            state.focus_requested = false;
            state.focused = false;
            ui.focus_window();
        }
        if state.actions.is_some() {
            let target = self.quick_menu(ui, &mut state);
            if state.actions.is_none() {
                state.revision += 1;
            }
            self.run_palette(ui, state, target);
            return;
        }
        if state.anchor.is_some() && state.generated.is_none() {
            if self.dev.ssh_pending() {
                state.resize(ui, 480, self.dev.ssh_height());
                self.approval_ui(ui);
                if self.dev.ssh_pending() {
                    self.palette = Some(state);
                }
                return;
            }
            if self.bridge.saving() || state.saving {
                self.tray_save(ui, state);
                return;
            }
            let target = self.tray_menu(ui, &mut state);
            self.run_palette(ui, state, target);
            return;
        }
        if ui.key_pressed(Key::Escape) {
            if state.anchor.is_some() {
                state.generated = None;
                state.query.clear();
                state.revision += 1;
                self.palette = Some(state);
            }
            return;
        }
        if state.shortcuts {
            let mut done = false;
            if (ui.window_size().1 - 622.).abs() > 1. {
                ui.set_window_size(615, 622);
            }
            let surface = ui.theme().surface;
            let border = ui.theme().border;
            let page = ui.column().pane("shortcuts").fill().items_center();
            page.children(|ui| {
                ui.column()
                    .fill()
                    .gap(10)
                    .p(18)
                    .rounded(frame::RADIUS)
                    .border(1, border)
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
                                keycap(ui, key);
                            });
                        }
                        done = ui.button(tr("返回命令面板")).ghost().clicked();
                    });
            });
            if done {
                state.shortcuts = false;
                state.revision += 1;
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
        let page = ui.column().pane("commands").fill().items_center();
        page.children(|ui| {
            ui.column()
                .fill()
                .bg(t.surface)
                .rounded(frame::RADIUS)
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
                    // The focused search input claims Enter before shortcut_pressed.
                    // Preserve modifiers before take_key removes named shortcuts.
                    let copy = actions
                        .iter()
                        .find(|(_, shortcut, _, _)| ui.input().shortcuts.contains(shortcut))
                        .map(|a| a.0);
                    let enter = ui.take_key(Key::Enter);
                    let tab = ui.take_key(Key::Tab);
                    let right = ui.take_key(Key::Right);
                    let reroll = ui.shortcut_pressed(Shortcut::command('r'));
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
                            ui.icon(I::Search).square(16).text_color(t.ring);
                            let field = ui.text_input(&mut state.query)
                                .unframed()
                                .clearable()
                                .placeholder(tr(if state.fill_only {
                                    "搜尋登入帳號"
                                } else if self.locked || self.connection.is_none() || self.browser.editing() {
                                    "搜尋項目或輸入 > 查找命令"
                                } else {
                                    "搜尋項目、#資料夾、@帳戶、type: 或 > 命令"
                                }))
                                .aria_label(tr("命令面板"))
                                .w_fill()
                                .h(36)
                                .text_size(16)
                                .autofocus()
                                .response();
                            if state.query.is_empty() {
                                keycap(ui, "Esc");
                            }
                            field
                        });
                    ui.separator();
                    if tab { ui.focus(&search); }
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
                    let allow_generate = self.connection.is_some() && !self.locked && self.can_switch() && !expired && !state.failed;
                    let allow_save = allow_generate && !self.watch.stale && !self.watch.checking && self.connection.as_ref().is_some_and(|c| !c.session.offline());
                    state.refresh_secret(&self.browser.generator,allow_generate,reroll);
                    let rows = if expired || state.failed {vec![]}else{self.options(state.query.trim_start(),&state)};
                    state.resize(ui, 614, palette_height(rows.len(), filling));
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
                    if (tab || right) && let Some(Target::Item(index,id)|Target::Fill(index,id,_))=rows.get(state.selected).map(|r| &r.target) {
                        chosen=Some(Target::Actions(*index,*id));
                    }
                    if (enter && copy.is_none() && !ui.input().command) || (tab && rows.get(state.selected).is_some_and(|r| matches!(r.target,Target::Complete(_)))) {
                        chosen = rows.get(state.selected).map(|r| r.target.clone());
                    }
                    if rows.is_empty() && (!filling || (state.context.is_some() && !expired && !state.failed)) {
                        if state.generated.is_some() {
                            ui.text(tr("請至少選擇一種字元")).h(34).px(10).muted();
                        } else {
                            empty_search(ui, 34);
                        }
                    }
                    let start = state.selected.saturating_sub(7);
                    for (idx, row) in rows.iter().enumerate().skip(start).take(8) {
                        let generated = state.generated.as_ref()
                            .filter(|g| g.reveal && matches!(row.target, Target::CopyGenerated))
                            .map(|g| g.value.as_str());
                        if result_row(ui, row, idx == state.selected, generated) {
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
                            let selected = rows.get(state.selected).map(|r| &r.target);
                            if matches!(selected, Some(Target::Complete(_))) {
                                hint(ui, "Tab", &crate::lang::localized!("補全", "Complete", "补全"));
                                ui.separator();
                                navigation_hint(ui);
                            } else if matches!(selected, Some(Target::CopyGenerated)) {
                                if let Some(g) = &mut state.generated {
                                    let label = crate::lang::localized!("顯示或隱藏密碼", "Show or hide password", "显示或隐藏密码");
                                    if ui.button(&label).icon(if g.reveal { I::EyeOff } else { I::Eye })
                                        .icon_only().small().ghost().tooltip(&label).clicked()
                                    {
                                        g.reveal = !g.reveal;
                                    }
                                }
                                if shortcut_action(ui, tr("複製"), "Enter") {
                                    chosen = Some(Target::CopyGenerated);
                                }
                                if shortcut_action(ui, tr("重新產生"), "Ctrl+R") {
                                    state.refresh_secret(&self.browser.generator, allow_generate, true);
                                }
                                if allow_save && (shortcut_action(ui, tr("新增登入資料"), "Ctrl+Enter")
                                    || copy == Some("username") || (enter && ui.input().command && !ui.input().shift))
                                {
                                    chosen = Some(Target::SaveGenerated);
                                }
                            }else if let Some(Target::Fill(index,id,_))=selected {
                                let password_only=matches!(&state.context,Some(Context::App(app)) if app.password_only());
                                let label = if password_only {
                                    crate::lang::localized!("填入密碼", "Fill password", "填入密码")
                                } else {
                                    tr("填入").to_owned()
                                };
                                hint(ui, "Enter", &label);
                                ui.separator();
                                if quick::actions_button(ui){chosen=Some(Target::Actions(*index,*id));}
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
                                hint(ui, "Enter", &crate::lang::localized!("開啟", "Open", "打开"));
                                ui.separator();
                                if quick::actions_button(ui){chosen=Some(Target::Actions(*index,*id));}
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
                            } else if rows.is_empty() {
                                if !state.query.is_empty() {
                                    hint(ui, "Esc", &crate::lang::localized!("關閉", "Close", "关闭"));
                                }
                                return;
                            } else {
                                navigation_hint(ui);
                                ui.separator();
                                hint(ui, "Enter", &crate::lang::localized!("執行", "Run", "执行"));
                                if state.query.is_empty() && allow_generate && !filling {
                                    ui.separator();
                                    ui.text("gen 24").mono().text_sm();
                                    ui.text(tr("密碼")).text_sm().muted();
                                    ui.separator();
                                    ui.text("words 5").mono().text_sm();
                                    ui.text(tr("通關片語")).text_sm().muted();
                                }
                            }
                            ui.spacer();
                            ui.text(format!("{} / {}", state.selected + 1, rows.len()))
                                .text_sm()
                                .muted();
                        });
                });
        });
        self.run_palette(ui, state, chosen);
    }
    fn run_palette(&mut self, ui: &mut Ui<'_>, mut state: Palette, chosen: Option<Target>) {
        let Some(target) = chosen else {
            self.palette = Some(state);
            return;
        };
        state.revision += 1;
        if matches!(
            target,
            Target::Page(_)
                | Target::Audit(_)
                | Target::Item(..)
                | Target::Tab
                | Target::Tabs
                | Target::Add
                | Target::Create(_)
                | Target::FromSearch(_)
                | Target::SaveGenerated
                | Target::Send
                | Target::Run(..)
                | Target::Resume
        ) {
            self.epoch += 1;
            self.tab_list = false;
            ui.open_window(crate::blood::Window::MAIN, Options::new("Bloodwarden"));
        }
        match target {
            Target::Developer => {
                self.settings_tab = settings::Pane::Developer;
                self.open_settings(ui);
            }
            Target::Site(id) => {
                if !state.site.take().is_some_and(|site| {
                    self.fill(&Context::Browser(site), self.index, id, Part::Login)
                }) {
                    state.failed = true;
                    self.palette = Some(state);
                }
            }
            Target::Send => {
                self.browser.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Compose))
            }
            Target::Dismiss => {}
            Target::Quit => {
                if self.can_switch() {
                    self.lock();
                    ui.quit();
                }
            }
            Target::Visit(index, id) => {
                if let Some(url) = self.palette_item(index, id).and_then(item_menu::website) {
                    review::open_guide(&url);
                }
            }
            Target::Generator => {
                state.query = "gen".into();
                state.selected = 0;
                state.refresh_secret(&self.browser.generator, true, false);
                self.palette = Some(state);
            }
            Target::Actions(index, id) => {
                state.actions = Some((index, id, state.selected));
                state.selected = 0;
                self.palette = Some(state);
            }
            Target::Large => {
                state.large = true;
                self.palette = Some(state);
            }
            Target::Custom(index, id, n) => {
                if let Some(value) = self
                    .palette_item(index, id)
                    .and_then(|i| i.custom.get(n))
                    .map(|f| Zeroizing::new(f.1.clone()))
                    && !self.clipboard.try_copy(ui, &value)
                {
                    self.palette = Some(state);
                }
            }
            Target::Complete(text) => {
                state.query = text;
                state.selected = 0;
                self.palette = Some(state);
            }
            Target::CopyGenerated => {
                if let Some(g) = &state.generated
                    && !self.clipboard.try_copy(ui, &g.value)
                {
                    self.palette = Some(state);
                }
            }
            Target::SaveGenerated => {
                if let Some(mut g) = state.generated {
                    self.browser.create_kind(1);
                    if let Some(draft) = &mut self.browser.draft {
                        draft.data.insert("password", std::mem::take(&mut *g.value));
                    }
                }
            }
            Target::Audit(filter) => self.browser.show_audit(filter, None),
            Target::Settings => self.open_settings(ui),
            Target::Page(page) => self.browser.navigate(page),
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
                    } else if field == "notes" {
                        Some(item.notes.clone())
                    } else if field == "name" {
                        Some(item.name.clone())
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
            Target::Item(index, id) | Target::Run(index, id, _) => {
                if self.palette_item(index, id).is_none() {
                    return;
                }
                if self.index != index {
                    self.switch(index);
                }
                if self.index != index || self.connection.is_none() {
                    return;
                }
                self.browser.navigate_to(Page::All, Some(id));
                if let Target::Run(_, _, command) = target
                    && let Some(c) = &self.connection
                    && !c.session.offline()
                    && !self.watch.stale
                    && !self.watch.checking
                    && let Some(item) = c.vault.get(id)
                    && let Some(change) =
                        self.browser
                            .run_item_command(ui, &mut self.clipboard, item, command)
                {
                    self.change(change);
                }
            }
            Target::Sync => self.change(Change::Sync),
            Target::Add => self.browser.new_item(),
            Target::Create(kind) => self.browser.create_kind(kind),
            Target::FromSearch(prefill) => prefill.start(&mut self.browser),
            Target::Tab => self.new_tab(),
            Target::Tabs => self.tab_list = true,
            Target::Lock => self.lock(),
            Target::Hide => {
                self.clipboard.clear(true);
                self.desktop.hide_next = true;
                ui.waker().wake();
            }
            Target::Language => {
                lang::select(lang::current().next());
                if let Err(e) = self.desktop.persist() {
                    self.error = e.to_string();
                }
            }
        }
        ui.request_repaint();
    }
}
