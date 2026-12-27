#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod attachments;
mod autotype;
mod background;
mod breach;
mod bridge;
mod cache;
mod chrome;
mod desktop;
mod fuzzy;
mod generate;
mod health;
mod hello;
mod hotkeys;
mod lang;
mod local;
mod palette;
mod passkey;
mod review;
mod tools;
mod tray;
mod v2;
mod vault;
mod view;
mod workspace;

use api::{Action, Change, Login, Session};
use cpui::{App, Bitmap, Color, Locale, Options, Shortcut, Theme, Ui};
use generate::Generator;
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
use tools::Clip;
use uuid::Uuid;
use vault::{Item, Vault};
use zeroize::{Zeroize, Zeroizing};

#[derive(Default, Clone, PartialEq, Eq)]
enum Page {
    #[default]
    All,
    Favorites,
    Kind(u8),
    Codes,
    Files,
    Passkeys,
    Audit,
    Generator,
    Integrations,
    Trash,
    Archive,
    Folder(String),
    Shared,
    Personal,
}
impl Page {
    fn accepts(&self, i: &Item) -> bool {
        if i.deleted {
            return *self == Self::Trash;
        }
        if i.archived {
            return *self == Self::Archive;
        }
        match self {
            Self::All => true,
            Self::Favorites => i.favorite,
            Self::Kind(k) => i.kind == *k,
            Self::Passkeys => i.has_passkey,
            Self::Files => !i.attachments.is_empty(),
            Self::Codes => !i.get("totp").is_empty(),
            Self::Audit => health::Filter::All.matches(i, health::today()),
            Self::Folder(id) => i.folder == *id,
            Self::Shared => !i.personal(),
            Self::Personal => i.personal(),
            _ => false,
        }
    }
}
#[derive(Default)]
struct Browser {
    page: Page,
    audit: health::Filter,
    scan: breach::Scan,
    review: Option<review::Review>,
    reveal_selection: bool,
    search: String,
    selected: Option<Uuid>,
    reverse: bool,
    reveal: bool,
    confirm: Option<Action>,
    forget: Option<usize>,
    file_prompt: Option<attachments::Prompt>,
    draft: Option<Box<Item>>,
    folder: Option<String>,
    generator: Generator,
    generated: Vec<Zeroizing<String>>,
}
impl Browser {
    fn select(&mut self, id: Option<Uuid>) {
        self.selected = id;
        if matches!(self.review, Some(review::Review::Copies(..))) {
            self.review = None;
        }
        self.forget = None;
        self.file_prompt = None;
        self.reveal = false;
        self.confirm = None;
    }
    fn show_audit(&mut self, filter: health::Filter, selected: Option<Uuid>) {
        self.page = Page::Audit;
        self.audit = filter;
        self.search.clear();
        self.select(selected);
        self.reveal_selection = true;
    }
    fn new_item(&mut self) {
        let mut i = Item::new();
        match &self.page {
            Page::Kind(k) => i.kind = *k,
            Page::Folder(id) => i.folder = id.clone(),
            Page::Favorites => i.favorite = true,
            _ => {}
        }
        self.draft = Some(Box::new(i));
        self.confirm = None;
    }
    fn matches<'a>(&self, v: &'a Vault) -> Vec<&'a Item> {
        self.ranked(v).into_iter().map(|(_, i)| i).collect()
    }
    fn ranked<'a>(&self, v: &'a Vault) -> Vec<(u32, &'a Item)> {
        let query = self.search.trim();
        let mut quoted = false;
        let words = query
            .split(|ch: char| {
                if ch == '"' {
                    quoted = !quoted;
                }
                !quoted && ch.is_whitespace()
            })
            .filter(|s| !s.is_empty())
            .map(|w| w.replace('"', "").to_lowercase())
            .collect::<Vec<_>>();
        let mut list = Vec::new();
        let date = health::today();
        for item in v.items.iter().filter(|i| {
            if self.page == Page::Audit {
                self.audit.matches(i, date)
            } else {
                self.page.accepts(i)
            }
        }) {
            let mut terms = vec![];
            let mut hit = true;
            for word in &words {
                let word = word.as_str();
                hit &= match word {
                    "has:passkey" => item.has_passkey,
                    "has:attachment" => !item.attachments.is_empty(),
                    "has:otp" | "has:code" | "has:2fa" => !item.get("totp").is_empty(),
                    "has:issue" => health::Filter::All.matches(item, date),
                    "is:breached" => health::Filter::Breached.matches(item, date),
                    "is:2fa" => health::Filter::TwoFactor.matches(item, date),
                    "is:duplicate" => item.groups.duplicate.is_some(),
                    "is:old" => item.old_password(date),
                    "is:expiring" => item.expiring(date),
                    "is:weak" => item.weak(),
                    "is:reused" => item.groups.reuse.is_some(),
                    "is:http" => item.insecure_site(),
                    "is:favorite" | "is:fav" | "is:starred" => item.favorite,
                    "type:login" | "type:password" => item.kind == 1,
                    "type:note" => item.kind == 2,
                    "type:card" => item.kind == 3,
                    "type:identity" | "type:id" => item.kind == 4,
                    "type:ssh" | "type:key" => item.kind == 5,
                    "type:bank" => item.kind == 6,
                    "type:license" => item.kind == 7,
                    "type:passport" => item.kind == 8,
                    _ if word.starts_with("vault:") || word.starts_with("in:") => {
                        let target = word.split_once(':').unwrap().1;
                        match target {
                            "personal" => item.personal(),
                            "all" => true,
                            _ => !target.is_empty() && item.org.to_lowercase().contains(target),
                        }
                    }
                    _ if word.starts_with('#') || word.starts_with("folder:") => {
                        let target = word.strip_prefix('#').unwrap_or_else(|| &word[7..]);
                        if target.is_empty()
                            || !v
                                .folders
                                .iter()
                                .any(|(_, name)| name.to_lowercase().contains(target))
                        {
                            terms.push(word);
                            true
                        } else {
                            v.folders.iter().any(|(id, name)| {
                                &item.folder == id && name.to_lowercase().contains(target)
                            })
                        }
                    }
                    _ => {
                        terms.push(word);
                        true
                    }
                };
            }
            if !hit {
                continue;
            }
            let points = if terms.is_empty() {
                Some(0)
            } else {
                let meta = format!(
                    "{} {} {} {} {}",
                    item.subtitle(),
                    item.get("uri"),
                    item.org,
                    item.sites
                        .iter()
                        .map(|(url, _)| url.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                    item.attachments
                        .iter()
                        .map(|a| a.0.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                terms.iter().try_fold(0u32, |total, term| {
                    fuzzy::rank(term, &item.name, &meta).map(|score| total.saturating_add(score))
                })
            };
            if let Some(score) = points {
                list.push((score, item));
            }
        }
        if query.is_empty() && self.page == Page::Audit {
            use health::Filter;
            match self.audit {
                Filter::Breached => list.sort_by_key(|(_, i)| std::cmp::Reverse(i.groups.breaches)),
                Filter::Expiring => list.sort_by_key(|(_, i)| i.card_expiry()),
                Filter::Old => list.sort_by_key(|(_, i)| i.password_since),
                Filter::Duplicate | Filter::SameLogin(_) => list.sort_by_key(|(_, i)| {
                    (
                        i.groups.duplicate.map(|g| g.first),
                        std::cmp::Reverse(i.modified),
                    )
                }),
                Filter::Reused => list.sort_by_key(|(_, i)| {
                    i.groups.reuse.map(|g| (std::cmp::Reverse(g.size), g.first))
                }),
                _ => {}
            }
        }
        if !query.is_empty() {
            list.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        }
        if self.reverse {
            list.reverse();
        }
        list
    }
}

enum Backend {
    Remote(Session),
    Local(local::Store),
}
enum Ticket {
    Remote(api::Ticket),
    Local(local::Ticket),
}
impl Backend {
    fn apply(&self, v: &Vault, change: Change) -> anyhow::Result<(Vault, Option<Uuid>)> {
        match self {
            Self::Remote(s) => s.apply(v, change),
            Self::Local(s) => s.apply(v, change),
        }
    }
    fn offline(&self) -> bool {
        match self {
            Self::Remote(s) => s.offline,
            Self::Local(s) => !s.form.write,
        }
    }
    fn label(&self) -> &'static str {
        match self {
            Self::Local(_) => crate::lang::tr("KeePass · 本機 KDBX"),
            Self::Remote(s) if v2::active(&s.key) => crate::lang::tr("V2 · 帳戶證明已驗證"),
            _ => crate::lang::tr("V1 · 傳統欄位加密"),
        }
    }
}
struct Connection {
    sync: background::Sync,
    session: Arc<Backend>,
    vault: Arc<Vault>,
}
type Job = anyhow::Result<(Connection, Option<Uuid>)>;
struct Cwarden {
    desktop: desktop::Desktop,
    palette: Option<palette::Palette>,
    ticker: Option<Arc<()>>,
    auto_sync: bool,
    logo: Bitmap,
    tabs: Vec<workspace::Tab>,
    index: usize,
    collapsed: bool,
    tab_list: bool,
    watch: workspace::Watch,
    notice: Option<&'static str>,
    server: usize,
    local: local::Form,
    confirm: String,
    save_cache: bool,
    custom: String,
    email: String,
    password: String,
    code: String,
    device_code: bool,
    device: Uuid,
    connection: Option<Connection>,
    ticket: Option<Arc<Ticket>>,
    enrolling: Option<Receiver<anyhow::Result<Ticket>>>,
    pending: Option<Receiver<Job>>,
    error: String,
    browser: Browser,
    bridge: bridge::Bridge,
    signing: Option<(bridge::Request, Receiver<serde_json::Value>, Arc<()>)>,
    last: Instant,
    clipboard: Clip,
    locked: bool,
    epoch: u64,
}
impl Cwarden {
    fn new() -> Self {
        Self {
            tabs: vec![],
            desktop: Default::default(),
            palette: None,
            ticker: None,
            auto_sync: true,
            index: 0,
            collapsed: false,
            tab_list: false,
            watch: Default::default(),
            notice: None,
            logo: Bitmap::from_png(include_bytes!("../assets/cwarden.png")).expect("vault icon"),
            server: 0,
            local: Default::default(),
            confirm: String::new(),
            save_cache: false,
            custom: String::new(),
            email: String::new(),
            password: String::new(),
            code: String::new(),
            device_code: false,
            device: device_id(),
            connection: None,
            ticket: None,
            enrolling: None,
            pending: None,
            error: String::new(),
            browser: Browser::default(),
            bridge: Default::default(),
            signing: None,
            last: Instant::now(),
            clipboard: Clip::default(),
            locked: false,
            epoch: 0,
        }
    }
    fn lock(&mut self) {
        self.palette = None;
        self.bridge.clear_picker();
        self.clipboard.clear(true);
        for t in &mut self.tabs {
            t.lock();
        }
        self.watch = Default::default();
        self.notice = None;
        self.tab_list = false;
        if self.connection.is_none() && !self.locked {
            self.password.zeroize();
            self.confirm.zeroize();
            self.code.zeroize();
            self.pending = None;
            return;
        }
        self.pending = None;
        self.enrolling = None;
        self.connection = None;
        self.confirm.zeroize();
        self.password.zeroize();
        self.code.zeroize();
        self.browser = Browser::default();
        self.bridge.request = None;
        self.signing = None;
        self.locked = true;
        self.error.clear();
        self.epoch += 1;
    }
    fn spawn(&mut self, f: impl FnOnce() -> Job + Send + 'static) {
        self.error.clear();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }
    fn address(&self) -> &str {
        match self.server {
            0 => api::KIRI,
            1 => &self.custom,
            2 => api::US,
            _ => api::EU,
        }
    }
    fn login(&mut self, offline: bool) {
        self.ticket = None;
        if self.server == 4 {
            let form = self.local.clone();
            if let Ok(path) = self.local.path.canonicalize()
                && self
                    .tabs
                    .iter()
                    .any(|t| t.server == 4 && t.local.path.canonicalize().is_ok_and(|p| p == path))
            {
                self.error = crate::lang::tr("這個保險庫已在其他分頁開啟").into();
                return;
            }
            let pass = Zeroizing::new(std::mem::take(&mut self.password));
            let confirm = Zeroizing::new(std::mem::take(&mut self.confirm));
            if form.create && confirm != pass {
                self.error = crate::lang::tr("兩次主密碼不一致").into();
                return;
            }
            self.spawn(move || {
                let (store, v) = form.open(pass)?;
                Ok((
                    Connection {
                        sync: Default::default(),
                        session: Arc::new(Backend::Local(store)),
                        vault: Arc::new(v),
                    },
                    None,
                ))
            });
            return;
        }
        if self.tabs.iter().any(|t| {
            t.server == self.server
                && t.email.trim().eq_ignore_ascii_case(self.email.trim())
                && (t.server != 1 || self.custom.trim() == t.custom.trim())
                && (t.locked || t.connection.is_some())
        }) {
            self.error = crate::lang::tr("這個帳號已在其他分頁開啟").into();
            return;
        }
        let server = self.address();
        let login = Login {
            server: server.to_owned(),
            email: self.email.clone(),
            password: Zeroizing::new(std::mem::take(&mut self.password)),
            code: std::mem::take(&mut self.code),
            device_code: self.device_code,
            device: self.device,
            offline,
            save_cache: self.save_cache,
        };
        self.spawn(move || {
            let (s, v) = api::connect(login)?;
            Ok((
                Connection {
                    sync: Default::default(),
                    session: Arc::new(Backend::Remote(s)),
                    vault: Arc::new(v),
                },
                None,
            ))
        });
    }
    fn change(&mut self, change: Change) {
        let Some(c) = &self.connection else { return };
        self.watch.probe = None;
        self.watch.keep_draft = matches!(change, Change::RefreshDraft(..));
        self.notice = match &change {
            Change::Clean(..) => Some(crate::lang::tr("已將選取的副本移至垃圾桶")),
            Change::Files(_, attachments::Operation::Export(..)) => {
                Some(crate::lang::tr("已匯出未加密的附件"))
            }
            Change::Files(..) => Some(crate::lang::tr("已更新附件")),
            Change::RefreshDraft(..) => Some(crate::lang::tr("已載入其他變更並保留草稿")),
            Change::Sync if self.watch.automatic => Some(crate::lang::tr("已載入外部變更")),
            Change::Sync => None,
            _ if c.vault.local => Some(crate::lang::tr("已儲存 · 備份已建立")),
            _ => None,
        };
        let session = c.session.clone();
        let vault = c.vault.clone();
        self.spawn(move || {
            let (vault, id) = session.apply(&vault, change)?;
            Ok((
                Connection {
                    sync: Default::default(),
                    session,
                    vault: Arc::new(vault),
                },
                id,
            ))
        });
    }
    fn hello_login(&mut self) {
        let Some(ticket) = self.ticket.clone() else {
            return;
        };
        let window = hello::owner();
        self.password.zeroize();
        self.code.zeroize();
        self.spawn(move || {
            let (s, v) = match ticket.as_ref() {
                Ticket::Remote(t) => t.resume(window).map(|(s, v)| (Backend::Remote(s), v))?,
                Ticket::Local(t) => t.resume(window).map(|(s, v)| (Backend::Local(s), v))?,
            };
            Ok((
                Connection {
                    sync: Default::default(),
                    session: Arc::new(s),
                    vault: Arc::new(v),
                },
                None,
            ))
        });
    }
    fn enroll(&mut self) {
        let Some(c) = &self.connection else { return };
        let session = c.session.clone();
        let window = hello::owner();
        let (tx, rx) = mpsc::channel();
        self.enrolling = Some(rx);
        self.error.clear();
        std::thread::spawn(move || {
            let _ = tx.send(match session.as_ref() {
                Backend::Remote(s) => api::Ticket::enroll(s, window).map(Ticket::Remote),
                Backend::Local(s) => s.enroll(window).map(Ticket::Local),
            });
        });
    }
    fn poll(&mut self, ui: &mut Ui<'_>) {
        if let Some(rx) = &self.enrolling {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    ui.request_repaint_after(Duration::from_millis(60));
                    return;
                }
                Ok(Ok(ticket)) => {
                    self.ticket = Some(Arc::new(ticket));
                    ui.toast(crate::lang::tr("Windows Hello 已啟用")).success();
                }
                Ok(Err(e)) => self.error = e.to_string(),
                Err(_) => self.error = "Windows Hello 未完成".into(),
            }
            self.enrolling = None;
        }
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ui.request_repaint_after(Duration::from_millis(40));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("作業中斷，請重新同步")),
            Ok(r) => r,
        };
        self.pending = None;
        if let Some((request, rx, _)) = self.signing.take()
            && result.is_ok()
        {
            match rx
                .try_recv()
                .map_err(|_| anyhow::anyhow!(crate::lang::tr("驗證未完成")))
                .and_then(|reply| request.finish(reply))
            {
                Ok(()) => self.notice = Some(crate::lang::tr("已回覆通行金鑰請求")),
                Err(e) => {
                    self.error = e.to_string();
                    self.notice = Some(crate::lang::tr("請回到網站重試"));
                }
            }
        }
        let automatic = self.watch.automatic;
        let keep_draft = self.watch.keep_draft;
        self.watch.automatic = false;
        if !automatic {
            self.last = Instant::now();
        }
        match result {
            Ok((mut c, id)) => {
                self.watch.reset();
                if self.connection.is_some() {
                    ui.toast(if let Some(notice) = self.notice.take() {
                        notice
                    } else if c.vault.local {
                        crate::lang::tr("已重新讀取 KeePass 檔案")
                    } else {
                        crate::lang::tr("已與伺服器同步")
                    })
                    .success();
                }
                self.locked = false;
                if let Backend::Local(s) = c.session.as_ref() {
                    self.local = s.form.clone();
                    self.email = self.local.label();
                    self.server = 4;
                }
                if matches!(&self.browser.page,Page::Folder(id) if !c.vault.folders.iter().any(|(key,_)|key==id))
                {
                    self.browser.page = Page::All;
                }
                if let Some(old) = &self.connection
                    && let Some(new) = Arc::get_mut(&mut c.vault)
                {
                    self.browser.scan.refresh(&old.vault, new);
                }
                let rotate = matches!(&self.browser.review, Some(review::Review::Rotate(r)) if self.connection.as_ref().and_then(|c|c.vault.get(r.id)).is_some_and(|i|i.groups.reuse.is_some()));
                let next = if rotate
                    && let Some(old) = &self.connection
                    && let Some(group) = id
                        .and_then(|id| old.vault.get(id))
                        .and_then(|i| i.groups.reuse)
                {
                    old.vault
                        .items
                        .iter()
                        .filter(|i| Some(i.id) != id && i.groups.reuse == Some(group))
                        .find_map(|i| {
                            let updated = c.vault.get(i.id)?;
                            updated.groups.reuse.map(|g| (updated.id, g.id))
                        })
                } else {
                    None
                };
                self.browser.review = None;
                self.connection = Some(c);
                self.browser.file_prompt = None;
                if !keep_draft {
                    self.browser.draft = None;
                    self.browser.folder = None;
                }
                if let Some(id) = id {
                    let v = &self.connection.as_ref().unwrap().vault;
                    if !self.browser.matches(v).iter().any(|i| i.id == id) {
                        self.browser.page = Page::All;
                        self.browser.search.clear();
                    }
                    self.browser.select(Some(id));
                    self.browser.reveal_selection = true;
                }
                if let Some((id, group)) = next {
                    self.browser
                        .show_audit(health::Filter::SamePassword(group), Some(id));
                } else if rotate {
                    self.browser.show_audit(health::Filter::Reused, None);
                }
                self.browser.confirm = None;
                self.browser.reveal = false;
                self.epoch += 1;
            }
            Err(e) => {
                if automatic {
                    self.watch.issue = e.to_string();
                    self.watch.stale = true;
                } else {
                    self.error = e.to_string();
                }
            }
        }
    }
}
impl App for Cwarden {
    fn close_requested(&mut self, window: cpui::Window) -> bool {
        if window == palette::window() {
            self.palette = None;
            return true;
        }
        !self.desktop.defer_close()
    }
    fn update(&mut self, app: &mut cpui::AppControl<'_>) {
        if !app.windows().contains(&cpui::Window::MAIN) {
            app.quit();
            return;
        }
        self.desktop_events(app);
        self.tick(app);
        if !self.floating() && app.windows().contains(&palette::window()) {
            app.close_window(palette::window());
        }
        let accept = self
            .connection
            .as_ref()
            .is_some_and(|c| c.vault.local || !c.session.offline())
            && self.pending.is_none()
            && self.enrolling.is_none()
            && !self.browser.editing()
            && !self.watch.stale
            && !self.watch.checking
            && !self.tab_list
            && self.palette.is_none()
            && self.last.elapsed() < self.desktop.time.idle();
        match self.bridge.update(
            app,
            accept,
            self.connection.as_ref().map(|c| &c.vault),
            self.connection
                .as_ref()
                .is_some_and(|c| !c.session.offline()),
        ) {
            Ok(Some(request)) => {
                self.open_palette();
                if let Some(panel) = self.palette.as_mut() {
                    panel.context = Some(palette::Context::Request(Box::new(request)));
                    panel.fill_only = true;
                    panel.floating = true;
                    app.open_window(palette::window(), palette::options(self.logo.clone()));
                }
            }
            Ok(None) => {}
            Err(e) => self.error = e.to_string(),
        }
    }
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.window() == palette::window() {
            self.floating_ui(ui);
            return;
        }
        self.poll(ui);
        if let Some(c) = &mut self.connection
            && self.pending.is_none()
            && let Some(v) = Arc::get_mut(&mut c.vault)
        {
            self.browser.scan.poll(v, ui);
        }
        self.clipboard.clear(false);
        self.expire_tabs();
        if self.connection.is_some() || self.clipboard.pending() || !self.tabs.is_empty() {
            ui.request_repaint_after(Duration::from_secs(1));
        }
        if self.connection.is_none()
            && !self.tabs.is_empty()
            && ui.shortcut_pressed(Shortcut::command('l'))
        {
            self.lock();
        }
        if self.connection.is_some() {
            if self.last.elapsed() >= self.desktop.time.idle()
                || ui.shortcut_pressed(Shortcut::command('l'))
            {
                self.lock();
            } else {
                let input = ui.input();
                if input.pressed
                    || input.scroll != 0.0
                    || !input.text.is_empty()
                    || !input.shortcuts.is_empty()
                    || !input.keys.is_empty()
                {
                    self.last = Instant::now();
                }
            }
        }
        if ui.shortcut_pressed(Shortcut::command('k')) {
            if self.palette.is_some() {
                self.palette = None;
            } else {
                self.open_palette();
            }
        }
        if self.desktop.tray.is_some() && self.idle() && ui.shortcut_pressed(Shortcut::command('h'))
        {
            self.browser.reveal = false;
            self.palette = None;
            self.clipboard.clear(true);
            ui.hide_window();
        }
        self.watch_file(ui);
        ui.set_title(self.title());
        ui.column().fill().gap(0).children(|ui| {
            self.titlebar(ui);
            ui.key(self.epoch, |ui| {
                if self.palette.is_some() && !self.floating() {
                    self.command_menu(ui);
                    return;
                }
                if self.tab_list {
                    self.tab_picker(ui);
                    return;
                }
                if let Some(c) = &self.connection {
                    let vault = c.vault.clone();
                    if self.bridge.request.is_some() {
                        let mut choice = None;
                        let writable = !c.session.offline();
                        if self
                            .bridge
                            .confirm(ui, &vault, &self.email, writable, &mut choice)
                        {
                            match choice {
                                Some(bridge::Decision::Key(choice)) => self.use_passkey(choice),
                                Some(bridge::Decision::Save(target)) if writable => {
                                    if let Some(req) = self.bridge.request.take() {
                                        match req.prepare_save(&vault, target) {
                                            Ok(i) => self.change(Change::Save(Box::new(i))),
                                            Err(e) => self.error = e.to_string(),
                                        }
                                    }
                                }
                                _ => self.bridge.request = None,
                            }
                        }
                    } else {
                        self.workspace(ui, &vault);
                    }
                } else {
                    self.signin(ui);
                }
            });
            self.statusline(ui);
        });
        if self.pending.is_some() || self.enrolling.is_some() {
            ui.request_repaint_after(Duration::from_millis(40));
        }
    }
}
fn device_id() -> Uuid {
    // Keep the same device identifier across logins, independently of the opt-in cache.
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return Uuid::new_v4();
    };
    let dir = std::path::PathBuf::from(root).join("Cwarden");
    let path = dir.join("device-id");
    if let Ok(s) = std::fs::read_to_string(&path)
        && let Ok(id) = s.trim().parse()
    {
        return id;
    }
    let id = Uuid::new_v4();
    if std::fs::create_dir_all(dir).is_ok() {
        let _ = std::fs::write(path, id.to_string());
    }
    id
}
fn theme(dark: bool) -> Theme {
    // DEEIX-AI/Winc winc-theme: Night and Day default palettes.
    let mut t = if dark { Theme::dark() } else { Theme::light() }
        .with_accent(Color::hex(if dark { 0x37567f } else { 0x365b87 }))
        .with_radius(5)
        .with_font_size(14);
    let colors = if dark {
        [
            0x15171b, 0x1c1f24, 0x26292e, 0x303338, 0xd7dae0, 0x989fab, 0x80b4ef, 0x303338,
            0xe48a85, 0xd6b37d, 0x85bbab,
        ]
    } else {
        [
            0xe8e9eb, 0xfafbfc, 0xeff0f2, 0xdadce0, 0x26292d, 0x5f6570, 0x345e93, 0xe1e5eb,
            0xc2373a, 0x9a6200, 0x16805f,
        ]
    };
    [
        t.background,
        t.surface,
        t.muted,
        t.border,
        t.foreground,
        t.muted_foreground,
        t.ring,
        t.selection,
        t.danger,
        t.warning,
        t.success,
    ] = colors.map(Color::hex);
    t.secondary = t.muted;
    t.secondary_foreground = t.foreground;
    t.accent_foreground = Color::hex(0xffffff);
    t
}
fn main() -> Result<(), cpui::Error> {
    if let Some(arg) = std::env::args().nth(1)
        && arg.starts_with("chrome-extension://")
    {
        bridge::native(&arg);
        return Ok(());
    }
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|s| s == "--cli") {
        let command = args.get(2).and_then(|s| s.to_str()).unwrap_or_default();
        match bridge::control::client(command) {
            Err(e)
                if command.starts_with("open ")
                    && e.downcast_ref::<std::io::Error>()
                        .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound) =>
            {
                std::process::exit(3)
            }
            Ok(response) => println!("{response}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if args.len() == 1 && bridge::control::client("show").is_ok() {
        return Ok(());
    }
    let mut app = Cwarden::new();
    app.desktop.init();
    app.clipboard.seconds = app.desktop.time.seconds;
    if let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from)
        && path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("kdbx"))
    {
        app.local.path = path;
        app.server = 4;
    }
    let options = Options::new("Cwarden")
        .decorations(false)
        .size(1190, 800)
        .min_size(960, 640)
        .locale(if lang::english() {
            Locale::en()
        } else {
            Locale::zh_tw()
        })
        .themes(theme(false), theme(true))
        .icon(app.logo.clone());
    cpui::run(options, app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn screen(dark: bool) -> Harness<Cwarden> {
        Harness::with(
            Setup::new()
                .size(1190, 800)
                .fonts(cpui::FontSet::default())
                .theme(theme(dark)),
            Cwarden::new(),
        )
    }
    fn snapshot(h: &Harness<Cwarden>, name: &str) {
        if std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
            h.assert_snapshot(name);
        }
    }
    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn english_ui() {
        lang::set(true);
        let mut h = screen(true);
        h.frame();
        h.get(Role::Button, "Sign in");
        snapshot(&h, "english");
        lang::set(false);
    }
    #[test]
    fn shortcuts_before_login() {
        let mut h = screen(true);
        h.frame();
        h.shortcut(Shortcut::command('k'));
        h.frame();
        h.frame();
        h.type_text("快捷鍵");
        h.frame();
        h.key(cpui::Key::Enter);
        h.frame();
        h.frame();
        h.get(Role::Button, "還原預設");
        snapshot(&h, "hotkeys");
        h.key(cpui::Key::Escape);
        h.frame();
        assert!(h.app.palette.is_none());
    }
    #[test]
    fn sign_in() {
        let mut h = screen(false);
        h.frame();
        snapshot(&h, "signin");
        h.get(Role::Button, "登入");
        h.resize(960, 640);
        h.get(Role::Button, "登入");
    }
    #[test]
    fn keepass_open_edit_lock() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = screen(true);
        h.app.server = 4;
        h.app.local.path = dir.path().join("test.kdbx");
        h.app.local.create = true;
        h.app.password = "test fixture".into();
        h.app.confirm = h.app.password.clone();
        h.frame();
        h.click(Role::Button, "建立 KeePass 保險庫");
        let wait = |h: &mut Harness<Cwarden>| {
            for _ in 0..180 {
                h.frame();
                if h.app.pending.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            assert!(h.app.error.is_empty(), "{}", h.app.error);
            h.frame();
        };
        wait(&mut h);
        assert!(h.app.connection.as_ref().unwrap().vault.local);
        h.shortcut(Shortcut::command('n'));
        h.frame();
        h.app.browser.draft.as_mut().unwrap().name = "Example".into();
        h.shortcut(Shortcut::command('k'));
        h.frame();
        assert!(h.app.palette.is_some());
        h.key(cpui::Key::Escape);
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().name, "Example");
        h.frame();
        h.click(Role::Button, "儲存");
        wait(&mut h);
        assert_eq!(
            h.app.connection.as_ref().unwrap().vault.items[0].name,
            "Example"
        );
        h.shortcut(Shortcut::command('l'));
        h.frame();
        assert!(h.app.connection.is_none() && !h.app.local.create);
        h.app.password = "test fixture".into();
        h.frame();
        h.click(Role::Button, "開啟 KeePass");
        wait(&mut h);
        assert_eq!(h.app.connection.as_ref().unwrap().vault.items.len(), 1);
    }
    #[test]
    fn audit_from_palette_and_related_logins() -> anyhow::Result<()> {
        use health::Filter;
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        let form = local::Form {
            path: dir.path().join("Audit.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        };
        let (store, mut vault) = form.open(Zeroizing::new("only test".into()))?;
        for (name, site) in [
            ("Contoso", "https://contoso.example"),
            ("Contoso · Work", "https://www.contoso.example/login"),
            ("Fabrikam", "https://fabrikam.example"),
        ] {
            let mut i = Item::new();
            i.id = Uuid::new_v4();
            i.name = name.into();
            i.modified =
                chrono::NaiveDate::from_ymd_opt(2024, 4, if name == "Contoso" { 1 } else { 2 })
                    .unwrap()
                    .and_hms_opt(12, 0, 0);
            i.data.insert("uri", site.into());
            i.data.insert("username", "alex@example.org".into());
            i.data.insert("password", "example test password".into());
            vault.items.push(i);
        }
        vault.index();
        h.app.browser.search = "is:duplicate".into();
        assert_eq!(h.app.browser.matches(&vault).len(), 2);
        h.app.server = 4;
        h.app.email = "Audit.kdbx".into();
        h.app.local = store.form.clone();
        h.app.connection = Some(Connection {
            session: Arc::new(Backend::Local(store)),
            vault: Arc::new(vault),
            sync: Default::default(),
        });
        h.frame();
        h.shortcut(Shortcut::command('k'));
        h.frame();
        h.frame();
        h.type_text("重複登入項目");
        h.frame();
        h.key(cpui::Key::Enter);
        h.frame();
        h.frame();
        assert!(h.app.browser.audit == Filter::Duplicate);
        assert!(h.app.browser.search.is_empty());
        h.get(Role::Button, "查看重複項目");
        snapshot(&h, "health");
        let selected = h.app.browser.selected;
        h.click(Role::Button, "查看重複項目");
        h.frame();
        assert!(matches!(h.app.browser.audit, Filter::SameLogin(_)));
        assert_eq!(h.app.browser.selected, selected);
        h.resize(960, 640);
        h.frame();
        snapshot(&h, "health-compact");
        let src = &mut Arc::get_mut(&mut h.app.connection.as_mut().unwrap().vault)
            .unwrap()
            .items[0];
        src.attachments.push(("backup.txt".into(), 64));
        src.history
            .push(("2023-01-01".into(), "test history".into()));
        if let Some(passkey::Edit::Add(c)) = passkey::fixture()
            .register("https://login.example.org", true)?
            .0
            .key_edit
        {
            src.passkeys.push(c);
            src.has_passkey = true;
        }
        h.click(Role::Button, "合併欄位");
        h.frame();
        h.get(Role::Button, "儲存合併");
        h.click(Role::CheckBox, "附件");
        h.click(Role::CheckBox, "通行金鑰");
        h.click(Role::CheckBox, "密碼歷程");
        h.frame();
        snapshot(&h, "merge");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "引導更換密碼");
        h.frame();
        h.get(Role::Button, "更新保險庫");
        snapshot(&h, "rotate");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "保留此筆並清理副本");
        h.frame();
        h.click(Role::CheckBox, "Contoso");
        h.frame();
        assert!(
            matches!(&h.app.browser.review,Some(review::Review::Copies(_,choices)) if choices.len()==1 && choices[0].1)
        );
        snapshot(&h, "health-review");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "檢查密碼洩漏");
        h.frame();
        h.get(Role::Button, "開始檢查");
        snapshot(&h, "health-consent");
        h.key(cpui::Key::Escape);
        h.frame();
        assert!(h.app.browser.review.is_none() && h.app.browser.scan.progress().is_none());
        h.click(Role::Button, "查看重用項目");
        h.frame();
        assert!(matches!(h.app.browser.audit, Filter::SamePassword(_)));
        assert_eq!(
            h.app
                .browser
                .matches(&h.app.connection.as_ref().unwrap().vault)
                .len(),
            3
        );
        h.click(Role::Button, "顯示全部結果");
        h.frame();
        assert!(h.app.browser.audit == Filter::All);
        let v = Arc::get_mut(&mut h.app.connection.as_mut().unwrap().vault).unwrap();
        v.items[0].groups.breaches = Some(470);
        v.items[1].groups.guide = Some("https://docs.github.com/");
        h.app.browser.show_audit(Filter::TwoFactor, None);
        h.frame();
        h.frame();
        h.get(Role::Button, "設定指南");
        snapshot(&h, "health-2fa");
        h.app.browser.show_audit(Filter::Breached, None);
        h.frame();
        h.frame();
        snapshot(&h, "health-exposed");
        h.app.browser.show_audit(Filter::All, None);
        h.frame();
        h.frame();
        snapshot(&h, "health-all");
        h.app.lock();
        assert!(h.app.connection.is_none());
        assert!(h.app.browser.scan.progress().is_none());
        Ok(())
    }
    #[test]
    fn browser_save_and_update() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        h.app.server = 4;
        h.app.local = local::Form {
            path: dir.path().join("Browser.kdbx"),
            write: true,
            create: true,
            ..Default::default()
        };
        h.app.password = "browser-test".into();
        h.app.confirm = h.app.password.clone();
        let wait = |h: &mut Harness<Cwarden>| {
            for _ in 0..300 {
                h.frame();
                if h.app.pending.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            assert!(
                h.app.pending.is_none() && h.app.error.is_empty(),
                "{}",
                h.app.error
            );
            h.frame();
        };
        h.app.login(false);
        wait(&mut h);
        for (password, button, screen) in [
            ("fixture-1", "儲存登入資料", "save"),
            ("fixture-2", "更新密碼", "update"),
        ] {
            let req = bridge::Request::example_save(password);
            assert!(req.needs_prompt(&h.app.connection.as_ref().unwrap().vault));
            h.app.bridge.request = Some(req);
            h.frame();
            h.frame();
            snapshot(&h, screen);
            h.click(Role::Button, button);
            wait(&mut h);
            let vault = &h.app.connection.as_ref().unwrap().vault;
            assert_eq!(vault.items.len(), 1);
            assert_eq!(vault.items[0].get("password"), password);
            assert!(!bridge::Request::example_save(password).needs_prompt(vault));
        }
        h.app.bridge.request = Some(bridge::Request::example_save("discard"));
        h.frame();
        h.frame();
        h.click(Role::Button, "這次不要");
        wait(&mut h);
        assert!(h.app.bridge.request.is_none());
        assert_eq!(
            h.app.connection.as_ref().unwrap().vault.items[0].get("password"),
            "fixture-2"
        );
        let (req, rx) = bridge::Request::example_fill();
        h.app.open_palette();
        let panel = h.app.palette.as_mut().unwrap();
        panel.context = Some(palette::Context::Request(Box::new(req)));
        panel.fill_only = true;
        let selected = h.app.browser.selected;
        h.frame();
        h.frame();
        snapshot(&h, "autofill");
        h.key(cpui::Key::Enter);
        h.frame();
        assert!(h.app.palette.is_none());
        assert_eq!(h.app.browser.selected, selected);
        let response: serde_json::Value = serde_json::from_slice(&rx.try_recv()?)?;
        assert_eq!(response["password"], "fixture-2");
        Ok(())
    }
    #[test]
    fn tabs_and_external_changes() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        let open = |name: &str| -> anyhow::Result<local::Form> {
            let path = dir.path().join(name);
            std::fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
            Ok(local::Form {
                path,
                write: true,
                ..Default::default()
            })
        };
        let wait = |h: &mut Harness<Cwarden>| {
            for _ in 0..300 {
                h.frame();
                if h.app.pending.is_none() && h.app.watch.probe.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            assert!(h.app.error.is_empty(), "{}", h.app.error);
            h.frame();
        };
        let first = open("Personal.kdbx")?;
        h.app.server = 4;
        h.app.local = first.clone();
        h.app.password = "test-interop".into();
        h.app.login(false);
        wait(&mut h);
        h.app.browser.search = "Exam".into();
        h.app.browser.reveal = true;
        h.shortcut(Shortcut::command('t'));
        h.frame();
        assert!(h.app.connection.is_none());
        assert_eq!(h.app.tabs.len(), 1);
        h.app.local = open("Work.kdbx")?;
        h.app.password = "test-interop".into();
        h.app.login(false);
        wait(&mut h);
        assert_eq!(h.app.email, "Work.kdbx");
        assert!(h.app.browser.search.is_empty());
        h.shortcut(Shortcut::command('k'));
        h.frame();
        h.frame();
        h.type_text("has:attachment");
        h.frame();
        h.key(cpui::Key::Down);
        h.frame();
        h.key(cpui::Key::Enter);
        h.frame();
        assert_eq!(h.app.email, "Personal.kdbx");
        h.app.browser.search = "Exam".into();
        h.app.switch(1);
        h.frame();
        assert_eq!(h.app.email, "Work.kdbx");
        snapshot(&h, "attachments");
        h.resize(960, 640);
        h.frame();
        snapshot(&h, "compact-files");
        h.resize(1190, 800);
        h.frame();
        h.click(Role::Button, "重新命名附件");
        h.frame();
        let Some(attachments::Prompt::Rename(_, new)) = &mut h.app.browser.file_prompt else {
            panic!("rename prompt")
        };
        *new = "demo.txt".into();
        h.frame();
        h.click(Role::Button, "重新命名");
        wait(&mut h);
        assert_eq!(
            h.app.connection.as_ref().unwrap().vault.items[0].attachments[0].0,
            "demo.txt"
        );
        h.click(Role::Button, "移除附件");
        h.frame();
        h.click(Role::Button, "確認移除");
        wait(&mut h);
        assert!(
            h.app.connection.as_ref().unwrap().vault.items[0]
                .attachments
                .is_empty()
        );
        let (inactive, existing) = first.clone().open(Zeroizing::new("test-interop".into()))?;
        inactive.apply(&existing, Change::Folder("inactive".into()))?;
        h.app.tabs[0].watch.invalidate();
        for _ in 0..60 {
            h.frame();
            if h.app.tabs[0].watch.stale {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(h.app.tabs[0].watch.stale);
        h.frame();
        h.click(Role::Button, "● Personal.kdbx");
        wait(&mut h);
        assert!(
            h.app
                .connection
                .as_ref()
                .unwrap()
                .vault
                .folders
                .iter()
                .any(|f| f.1 == "inactive")
        );
        assert_eq!(h.app.browser.search, "Exam");
        assert!(!h.app.browser.reveal);
        let (other, v) = first.clone().open(Zeroizing::new("test-interop".into()))?;
        let mut i = v.items[0].clone();
        i.name = "Example updated".into();
        let (v, _) = other.apply(&v, Change::Save(Box::new(i)))?;
        h.app.watch.invalidate();
        wait(&mut h);
        assert_eq!(
            h.app.connection.as_ref().unwrap().vault.items[0].name,
            "Example updated"
        );
        let mut draft = v.items[0].clone();
        draft.name = "draft".into();
        h.app.browser.draft = Some(Box::new(draft));
        other.apply(&v, Change::Folder("external".into()))?;
        h.app.watch.invalidate();
        wait(&mut h);
        assert!(h.app.watch.stale);
        assert_eq!(h.app.browser.draft.as_ref().unwrap().name, "draft");
        snapshot(&h, "external");
        h.app.switch(1);
        assert_eq!(h.app.index, 0);
        h.click(Role::Button, "保留草稿並同步");
        wait(&mut h);
        assert!(!h.app.watch.stale);
        let draft = h.app.browser.draft.as_ref().unwrap();
        assert_eq!(draft.name, "draft");
        let mut conflict = v.items[0].clone();
        conflict.notes = "other program".into();
        other.apply(&v, Change::Save(Box::new(conflict)))?;
        let current = h.app.connection.as_ref().unwrap();
        assert!(
            current
                .session
                .apply(
                    &current.vault,
                    Change::RefreshDraft(draft.id, draft.folder.clone())
                )
                .is_err()
        );
        h.app.browser.draft = None;
        h.app.watch.invalidate();
        wait(&mut h);
        assert!(
            h.app
                .connection
                .as_ref()
                .unwrap()
                .vault
                .folders
                .iter()
                .any(|f| f.1 == "external")
        );
        h.app.lock();
        h.frame();
        assert!(
            h.app
                .tabs
                .iter()
                .all(|t| t.connection.is_none() && t.locked)
        );
        assert!(!h.app.title().contains("Personal"));
        h.app.switch(1);
        assert!(h.app.locked && h.app.connection.is_none());
        h.app.close_tab(1);
        assert!(h.app.tabs.is_empty());
        h.app.close_tab(0);
        assert!(h.app.locked && h.app.local.path == first.path);
        h.frame();
        h.get(Role::Button, "開啟 KeePass");
        Ok(())
    }
    #[test]
    fn keepass_screen() {
        let mut h = screen(false);
        h.app.server = 4;
        h.frame();
        h.frame();
        h.get(Role::Button, "開啟 KeePass");
        snapshot(&h, "keepass");
        h.app.local.create = true;
        h.frame();
        h.get(Role::Button, "建立 KeePass 保險庫");
    }
    #[test]
    fn audit_order_and_date_filters() {
        use health::Filter;
        let mut v = Vault::default();
        for (name, user, password) in [
            ("A", "one", "first"),
            ("B", "two", "first"),
            ("C", "three", "second"),
            ("D", "one", "second"),
            ("E", "four", "second"),
        ] {
            let mut i = Item::new();
            i.id = Uuid::new_v4();
            i.name = name.into();
            i.data.insert("username", user.into());
            i.data.insert("password", password.into());
            i.data.insert("uri", "https://example.org".into());
            v.items.push(i);
        }
        let old = chrono::NaiveDate::from_ymd_opt(2003, 1, 1).unwrap();
        v.items[3].modified = old.and_hms_opt(0, 0, 0);
        v.items[3].password_since = Some(old);
        let mut card = Item::new();
        card.id = Uuid::new_v4();
        card.kind = 3;
        card.data.insert("expMonth", "7".into());
        card.data.insert("expYear", "2001".into());
        v.items.push(card);
        v.index();
        let mut b = Browser::default();
        b.show_audit(Filter::Reused, None);
        let names = |b: &Browser| {
            b.matches(&v)
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&b), ["C", "D", "E", "A", "B"]);
        b.show_audit(Filter::Duplicate, None);
        assert_eq!(names(&b), ["D", "A"]);
        b.show_audit(Filter::All, None);
        b.search = "is:old is:reused".into();
        assert_eq!(names(&b), ["D"]);
        b.search = "type:card is:expiring".into();
        assert_eq!(b.matches(&v).len(), 1);
        assert!(!b.matches(&v)[0].has_risk());
    }
    #[test]
    fn search_and_filter() {
        let mut v = Vault::default();
        let mut i = Item::new();
        i.name = "GitHub".into();
        i.favorite = true;
        i.data.insert("password", "nevermatch".into());
        v.items.push(i);
        let mut b = Browser {
            search: "ghb is:favorite".into(),
            ..Browser::default()
        };
        assert_eq!(b.matches(&v).len(), 1);
        v.items[0].folder = "a".into();
        v.items[0].sites.push(("HTTP://example.org".into(), None));
        v.folders.push(("a".into(), "Home Office/Dev".into()));
        b.search =
            r#"example git folder:"Home Office" has:issue is:http is:fav type:password"#.into();
        assert_eq!(b.matches(&v).len(), 1);
        b.search = "nevermatch".into();
        assert!(b.matches(&v).is_empty());
        b.search = "type:card".into();
        assert!(b.matches(&v).is_empty());
        v.items[0].deleted = true;
        assert!(!Page::All.accepts(&v.items[0]));
        assert!(Page::Trash.accepts(&v.items[0]));
    }
    #[test]
    #[ignore = "requires Kiri DevServer"]
    fn kiri_ui() {
        let mut h = screen(true);
        h.app.email = "usagi@chiikawarden.test".into();
        h.app.password = std::env::var("TRIWARDEN_DEV_PASSWORD")
            .unwrap_or_else(|_| "chiikawa-dev-password".into());
        h.frame();
        h.click(Role::Button, "登入");
        for _ in 0..200 {
            if h.app.pending.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
            h.frame();
        }
        assert!(h.app.connection.is_some(), "{}", h.app.error);
        h.frame();
        snapshot(&h, "vault");
        h.shortcut(Shortcut::command('k'));
        h.frame();
        h.frame();
        assert!(h.app.palette.is_some());
        snapshot(&h, "palette");
        h.type_text("ghb");
        h.frame();
        h.key(cpui::Key::Enter);
        h.frame();
        assert!(h.app.palette.is_none());
        assert_eq!(
            h.app
                .connection
                .as_ref()
                .unwrap()
                .vault
                .get(h.app.browser.selected.unwrap())
                .unwrap()
                .name,
            "GitHub"
        );
        h.shortcut(Shortcut::command('w'));
        h.frame();
        assert!(h.app.locked && h.app.connection.is_none());
        assert_eq!(h.app.email, "usagi@chiikawarden.test");
        h.get(Role::Button, "重新登入");
        snapshot(&h, "last-tab");
        h.app.password = std::env::var("TRIWARDEN_DEV_PASSWORD")
            .unwrap_or_else(|_| "chiikawa-dev-password".into());
        h.click(Role::Button, "重新登入");
        for _ in 0..200 {
            h.frame();
            if h.app.pending.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        assert!(h.app.connection.is_some(), "{}", h.app.error);
        h.app.bridge.request = Some(bridge::Request::example_passkey());
        h.frame();
        h.frame();
        h.get(Role::Button, "以 Windows Hello 確認並新增登入項目");
        snapshot(&h, "passkey");
        h.key(cpui::Key::Escape);
        h.frame();
        assert!(h.app.bridge.request.is_none());
        assert!(h.app.signing.is_none());
        h.app.browser.page = Page::Integrations;
        h.frame();
        h.frame();
        snapshot(&h, "integrations");
        h.app.browser.page = Page::All;
        h.frame();
        h.shortcut(Shortcut::command('f'));
        h.frame();
        h.type_text("ghb");
        h.frame();
        assert_eq!(h.app.browser.search, "ghb");
        h.click(Role::Button, "編輯");
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().name, "GitHub");
        snapshot(&h, "edit");
        h.click(Role::Button, "取消");
        h.frame();
        h.key(cpui::Key::Escape);
        h.resize(960, 640);
        snapshot(&h, "compact");
        h.shortcut(Shortcut::command('n'));
        h.frame();
        assert!(h.app.browser.draft.as_ref().unwrap().id.is_nil());
        h.shortcut(Shortcut::command('l'));
        h.frame();
        assert!(
            h.app.connection.is_none()
                && h.app.browser.draft.is_none()
                && h.app.password.is_empty()
        );
    }
}
