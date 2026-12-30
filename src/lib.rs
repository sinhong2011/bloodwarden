mod api;
mod attachments;
mod autotype;
mod background;
mod blood;
mod breach;
mod bridge;
mod cache;
mod chrome;
mod cloud_ui;
mod codes_view;
mod desktop;
mod developer;
mod frame;
mod fuzzy;
mod generate;
mod graphite;
mod health;
mod health_view;
mod hello;
mod hotkeys;
mod item_fields;
mod item_menu;
mod lang;
mod local;
mod lock_view;
mod palette;
mod passkey;
mod recent;
mod review;
mod settings;
mod sidebar;
mod tools;
mod tray;
mod v2;
mod vault;
mod view;
mod workspace;

use crate::blood::{App, Color, Options, Shortcut, Theme, Ui};
use api::{Action, Change, Login, Session};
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

#[derive(Default, Clone, PartialEq, Eq, Hash)]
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
    Trash,
    Archive,
    Folder(String),
    Branch(String),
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
    unlock_options: bool,
    page: Page,
    audit: health::Filter,
    audit_show_all_reuse: bool,
    codes_filter: codes_view::Filter,
    codes_recent: Vec<Uuid>,
    codes_copied: Option<(Uuid, Instant)>,
    dismissed_notices: std::collections::HashSet<&'static str>,
    scan: breach::Scan,
    review: Option<review::Review>,
    cloud: Option<Box<cloud_ui::Panel>>,
    reveal_selection: bool,
    search: String,
    selected: Option<Uuid>,
    reverse: bool,
    reveal: bool,
    confirm: Option<Action>,
    forget: Option<usize>,
    file_prompt: Option<attachments::Prompt>,
    draft: Option<Box<Item>>,
    editor_focus: Option<view::EditorFocus>,
    folder: Option<sidebar::FolderForm>,
    focus_search: bool,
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
        self.navigate_to(Page::Audit, selected);
        self.audit = filter;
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
        self.rank_items(v, true)
    }
    // Keep quoted folder names intact when applying or removing a quick filter.
    fn search_parts(&self) -> impl Iterator<Item = &str> {
        let mut quoted = false;
        self.search
            .split(move |ch: char| {
                if ch == '"' {
                    quoted = !quoted;
                }
                !quoted && ch.is_whitespace()
            })
            .filter(|s| !s.is_empty())
    }
    fn rank_items<'a>(&self, v: &'a Vault, hash_folder: bool) -> Vec<(u32, &'a Item)> {
        let query = self.search.trim();
        let words = self
            .search_parts()
            .map(|w| w.replace('"', "").to_lowercase())
            .collect::<Vec<_>>();
        let mut list = Vec::new();
        let date = health::today();
        for item in v.items.iter().filter(|i| {
            if let Page::Branch(prefix) = &self.page {
                !i.archived
                    && !i.deleted
                    && v.folders.iter().any(|(id, path)| {
                        id == &i.folder
                            && path
                                .strip_prefix(prefix)
                                .is_some_and(|p| p.starts_with('/'))
                    })
            } else if self.page == Page::Audit {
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
                    _ if (hash_folder && word.starts_with('#')) || word.starts_with("folder:") => {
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
struct Bloodwarden {
    #[cfg(any(test, feature = "ui-fixture"))]
    fixture_dir: Option<tempfile::TempDir>,
    dev: developer::Developer,
    settings_tab: settings::Pane,
    recent: recent::Recent,
    backdrop: lock_view::Backdrop,
    corners: frame::Corners,
    desktop: desktop::Desktop,
    palette: Option<palette::Palette>,
    ticker: Option<Arc<()>>,
    auto_sync: bool,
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
    timed_out: bool,
    epoch: u64,
}
impl Bloodwarden {
    fn new() -> Self {
        Self {
            settings_tab: Default::default(),
            dev: Default::default(),
            recent: Default::default(),
            backdrop: Default::default(),
            corners: Default::default(),
            tabs: vec![],
            #[cfg(any(test, feature = "ui-fixture"))]
            fixture_dir: None,
            desktop: Default::default(),
            palette: None,
            ticker: None,
            auto_sync: true,
            index: 0,
            collapsed: false,
            tab_list: false,
            watch: Default::default(),
            notice: None,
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
            timed_out: false,
            epoch: 0,
        }
    }
    fn lock_if_expired(&mut self) -> bool {
        if self.connection.is_none() || self.last.elapsed() < self.desktop.time.idle() {
            return false;
        }
        self.lock();
        self.timed_out = true;
        true
    }
    fn lock(&mut self) {
        self.dev.clear();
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
            if !form.create
                && let Some(index) = self.other_keepass(&form.path)
                && self.tabs[index - usize::from(index > self.index)]
                    .connection
                    .is_some()
            {
                self.switch(index);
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
            self.error = crate::lang::tr("這個帳號已開啟").into();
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
            Change::Cloud(op) if matches!(op.as_ref(), api::cloud::Operation::Import(_)) => {
                Some(crate::lang::tr("匯入完成"))
            }
            Change::Cloud(_) => Some(crate::lang::tr("已更新 Bitwarden")),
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
                if self.tray_saving() {
                    self.notice = None;
                } else if self.connection.is_some() {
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
                self.timed_out = false;
                if let Backend::Local(s) = c.session.as_ref() {
                    // Only retire stale unlock forms after successful authentication.
                    if self.connection.is_none() {
                        for i in (0..self.tabs.len()).rev() {
                            let t = &self.tabs[i];
                            if t.server == 4
                                && t.connection.is_none()
                                && t.local.matches_file(&s.form.path)
                            {
                                self.tabs.remove(i);
                                self.index -= usize::from(i < self.index);
                            }
                        }
                    }
                    self.local = s.form.clone();
                    self.email = self.local.label();
                    self.server = 4;
                }
                if self.connection.is_none() {
                    self.remember_current(true);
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
                self.browser.cloud = self.browser.cloud.take().and_then(|p| p.after());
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
                        self.browser.navigate_to(Page::All, Some(id));
                    } else {
                        self.browser.select(Some(id));
                        self.browser.reveal_selection = true;
                    }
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
                if e.is::<attachments::PartialSave>() {
                    // Never retry a successful create as a second new item.
                    self.browser.draft = None;
                }
                if let Some(challenge) = e.downcast_ref::<api::Challenge>()
                    && matches!(
                        challenge,
                        api::Challenge::Device | api::Challenge::Authenticator
                    )
                {
                    self.device_code = matches!(challenge, api::Challenge::Device);
                    self.browser.unlock_options = self.locked;
                }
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
impl App for Bloodwarden {
    fn close_requested(&mut self, window: crate::blood::Window) -> bool {
        if window == developer::approval::window() {
            self.dev.cancel();
            return true;
        }
        if window == settings::window() {
            self.dev.clear_form();
            return true;
        }
        if window == palette::window() {
            self.dismiss_palette();
            return true;
        }
        !self.desktop.defer_close()
    }
    fn update(&mut self, app: &mut crate::blood::AppControl<'_>) {
        if !app.windows().contains(&crate::blood::Window::MAIN) {
            app.quit();
            return;
        }
        self.clipboard.clear(false);
        self.desktop_events(app);
        self.tick(app);
        self.developer_events(app);
        let tray_open = self.tray_open();
        if (!self.dev.busy() || (tray_open && self.dev.ssh_pending()))
            && app.windows().contains(&developer::approval::window())
        {
            app.close_window(developer::approval::window());
        } else if self.dev.ssh_pending()
            && !tray_open
            && !app.windows().contains(&developer::approval::window())
        {
            self.present_approval(app);
        }
        if self.connection.is_none() && app.windows().contains(&settings::window()) {
            app.close_window(settings::window());
        }
        if !self.floating() && app.windows().contains(&palette::window()) {
            app.close_window(palette::window());
        }
        if self.bridge.saving()
            && self
                .bridge
                .request
                .as_ref()
                .is_some_and(|r| Instant::now() >= r.until)
        {
            self.bridge.request = None;
        }
        let saving = self.bridge.saving();
        let accept = !self.dev.busy()
            && self
                .connection
                .as_ref()
                .is_some_and(|c| c.vault.local || !c.session.offline())
            && self.pending.is_none()
            && self.enrolling.is_none()
            && !self.browser.editing()
            && !self.watch.stale
            && !self.watch.checking
            && !self.tab_list
            && (self.palette.is_none() || self.tray_idle())
            && self.last.elapsed() < self.desktop.time.idle();
        match self.bridge.update(
            app,
            accept,
            self.connection.as_ref().map(|c| &c.vault),
            self.connection
                .as_ref()
                .is_some_and(|c| !c.session.offline()),
            tray_open,
        ) {
            Ok(Some(request)) => {
                self.open_palette();
                if let Some(panel) = self.palette.as_mut() {
                    panel.context = Some(palette::Context::Request(Box::new(request)));
                    panel.fill_only = true;
                    app.open_window(palette::window(), palette::options());
                }
            }
            Ok(None) if !saving && self.bridge.saving() && !tray_open => {
                if let Some(tray) = &self.desktop.tray {
                    self.open_tray(app, tray.anchor(), None);
                } else {
                    app.show_window(crate::blood::Window::MAIN);
                    app.focus_window(crate::blood::Window::MAIN);
                }
            }
            Ok(None) => {}
            Err(e) => self.error = e.to_string(),
        }
    }
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.window() == developer::approval::window() {
            self.corners.sync(ui, 16);
            self.approval_ui(ui);
            return;
        }
        if ui.window() == settings::window() {
            self.corners.sync(ui, frame::RADIUS);
            self.settings_ui(ui);
            return;
        }
        if ui.window() == palette::window() {
            self.corners.sync(ui, frame::RADIUS);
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
        if self.connection.is_some() && !self.lock_if_expired() {
            if ui.shortcut_pressed(Shortcut::command('l')) {
                self.lock();
            } else {
                let input = ui.input();
                if input.pressed
                    || input.scroll != 0.0
                    || input.edited()
                    || !input.shortcuts.is_empty()
                    || !input.keys.is_empty()
                {
                    self.last = Instant::now();
                }
            }
        }
        if ui.shortcut_pressed(Shortcut::command('k')) {
            self.toggle_palette(ui);
        }
        if self.desktop.tray.is_some() && self.idle() && ui.shortcut_pressed(Shortcut::command('h'))
        {
            self.browser.reveal = false;
            self.palette = None;
            self.clipboard.clear(true);
            ui.hide_window();
        }
        if ui.shortcut_pressed(Shortcut::command(',')) && self.can_switch() {
            self.open_settings(ui);
        }
        self.watch_file(ui);
        ui.set_title(self.title());
        self.main_frame(ui);
    }
}
impl Bloodwarden {
    // The command palette also draws this frame behind its own input scope.
    // Only the foreground surface polls work and handles window shortcuts.
    fn main_frame(&mut self, ui: &mut Ui<'_>) {
        let glass = self.locked && self.connection.is_none() && !self.tab_list;
        let background = self.backdrop.background(ui, glass);
        self.corners.sync(ui, frame::RADIUS);
        // Windows leaves layered windows square. Shape the alpha of the outer
        // surface itself, keeping every edge filled when maximized.
        let maximized = ui.window_maximized();
        let edge = if ui.theme().is_dark() {
            Color::hex(0x3c3d45)
        } else {
            Color::hex(0x15151a).alpha(0.22)
        };
        let frame = ui.column().fill().bg(background);
        let frame = if maximized {
            frame
        } else {
            frame.rounded(frame::RADIUS).border(1, edge)
        };
        frame.gap(0).children(|ui| {
            self.titlebar(ui);
            let mut workspace = false;
            ui.key(self.epoch, |ui| {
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
                        workspace = true;
                        self.workspace(ui, &vault);
                    }
                } else {
                    self.signin(ui);
                }
            });
            self.statusline(ui, workspace);
        });
        if self.pending.is_some() || self.enrolling.is_some() {
            ui.request_repaint_after(Duration::from_millis(40));
        }
    }
}
fn device_id() -> Uuid {
    // Offline UI exercises must not read or create a user's device ID.
    if cfg!(test)
        || cfg!(feature = "ui-fixture") && std::env::var_os("BLOODWARDEN_UI_FIXTURE").is_some()
    {
        return Uuid::new_v4();
    }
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
    let mut t = Theme {
        dark,
        accent: Color::hex(if dark { 0xb82d50 } else { 0xad2145 }),
        font_size: 14,
        font_size_sm: 12.,
        radius: 8,
        control_height: 34.,
        spacing: 6.,
        ..Default::default()
    };
    let colors = if dark {
        [
            0x17181d, 0x23252c, 0x2c2e36, 0x38383d, 0xf3f3f5, 0xaaaab4, 0xff8eaa, 0x4c2736,
            0xe06c68, 0xe0a458, 0x59c682,
        ]
    } else {
        [
            0xf1f2f6, 0xfafbfc, 0xeff0f2, 0xdadce0, 0x26292d, 0x5f6570, 0xa12244, 0xf7dee6,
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
fn startup() -> Option<Bloodwarden> {
    #[cfg(feature = "ui-fixture")]
    if !cfg!(feature = "autotype-fixture") || std::env::var_os("BLOODWARDEN_UI_FIXTURE").is_some() {
        // Do not fall through to a real vault or native messaging if the
        // synthetic renderer is launched without a scenario.
        return std::env::var("BLOODWARDEN_UI_FIXTURE")
            .ok()
            .map(|mode| ui_fixture(&mode));
    }

    if let Some(arg) = std::env::args().nth(1)
        && arg.starts_with("chrome-extension://")
    {
        bridge::native(&arg);
        return None;
    }
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|s| s == "--read") {
        if let Err(e) =
            bridge::terminal::client(args.get(2).and_then(|s| s.to_str()).unwrap_or_default())
        {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return None;
    }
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
        return None;
    }
    if args.len() == 1 && bridge::control::client("show").is_ok() {
        return None;
    }
    #[cfg(feature = "autotype-fixture")]
    if std::env::var_os("BLOODWARDEN_AUTOTYPE_FIXTURE").is_some() {
        return Some(autotype_fixture());
    }
    let mut app = Bloodwarden::new();
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        app.dev.init(std::path::PathBuf::from(&dir).join("Cwarden"));
        app.recent = recent::Recent::open(std::path::PathBuf::from(dir).join("Cwarden/recent.dat"));
    }
    app.desktop.init();
    app.settings_tab = settings::load_pane();
    app.clipboard.seconds = app.desktop.time.seconds;
    app.restore_destination(args.get(1).map(std::path::PathBuf::from));
    Some(app)
}
#[cfg(feature = "autotype-fixture")]
include!("../tests/fixtures/autotype.rs");
#[cfg(any(test, feature = "ui-fixture"))]
include!("../tests/fixtures/ui.rs");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::test::{Harness, Role, Setup};
    fn palette_window(h: &mut Harness<Bloodwarden>) {
        assert!(h.app.floating());
        h.show(palette::window());
        h.resize(614, 382);
    }
    fn primary(h: &mut Harness<Bloodwarden>) {
        h.show(crate::blood::Window::MAIN);
        h.resize(1190, 800);
        h.frame();
    }
    fn screen(dark: bool) -> Harness<Bloodwarden> {
        Harness::with(
            Setup::new().size(1190, 800).theme(theme(dark)),
            Bloodwarden::new(),
        )
    }

    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn i18n_sign_in_and_language_changes_preserve_user_input() {
        let mut h = screen(true);
        h.app.email = "帳戶 + Password".into();
        h.app.password = "test-only".into();
        for (lang, login, tray) in [
            (lang::Language::Hant, "登入", "搜尋登入帳號"),
            (lang::Language::Hans, "登录", "搜索登录账号"),
            (lang::Language::English, "Sign in", "Search logins"),
        ] {
            lang::select(lang);
            assert_eq!(lang::Language::canonical(lang.tag()), Some(lang));
            assert_eq!(lang.next().next().next(), lang);
            h.frame();
            h.get(Role::Button, login);
            assert_eq!(lang::tr("搜尋登入帳號"), tray);
            assert_eq!(h.app.email, "帳戶 + Password");
            assert_eq!(h.app.password, "test-only");
            let user = "設定";
            assert!(
                lang::localized!("收合「{}」", "Collapse {}", "折叠「{}」", user).contains(user)
            );
        }
        lang::select(lang::Language::Hant);
    }
    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn i18n_open_tray_panel_and_settings_follow_language() {
        let mut h = Harness::with(Setup::new().size(680, 460), ui_fixture("zh-vault"));
        h.app.settings_tab = crate::settings::Pane::General;
        h.show(crate::settings::window());
        h.frame();
        for label in ["繁體中文", "简体中文", "English"] {
            h.get(Role::Button, label);
        }
        h.show(crate::blood::Window::MAIN);
        h.app.open_palette();
        h.app.palette.as_mut().unwrap().anchor = Some((0, 0));
        h.show(palette::window());
        h.resize(400, 460);
        for (lang, search, generator, exit) in [
            (
                lang::Language::Hant,
                "搜尋登入帳號",
                "密碼產生器",
                "結束 Bloodwarden",
            ),
            (
                lang::Language::Hans,
                "搜索登录账号",
                "密码生成器",
                "退出 Bloodwarden",
            ),
            (
                lang::Language::English,
                "Search logins",
                "Generator",
                "Quit Bloodwarden",
            ),
        ] {
            lang::select(lang);
            h.frame();
            h.get(Role::TextInput, search);
            h.get(Role::Button, generator);
            h.get(Role::Button, exit);
        }
        lang::select(lang::Language::Hant);
    }
    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn english_ui() {
        lang::set(true);
        let mut h = screen(true);
        h.frame();
        h.get(Role::Button, "Sign in");
        h.assert_scene("english");
        lang::set(false);
    }
    #[test]
    fn shortcuts_before_login() {
        let mut h = screen(true);
        h.frame();
        let result = h.shortcut(Shortcut::command('k'));
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        palette_window(&mut h);
        h.frame();
        h.frame();
        h.type_text("快捷鍵");
        h.frame();
        h.key(crate::blood::Key::Enter);
        h.frame();
        h.frame();
        h.get(Role::Button, "還原預設");
        h.assert_scene("hotkeys");
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert!(h.app.palette.is_none());
    }
    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn expanded_unlock_options() -> anyhow::Result<()> {
        lang::set(true);
        let mut h = screen(true);
        h.app.server = 1;
        h.app.locked = true;
        h.app.custom = format!("https://vault.example.test/{}", Uuid::new_v4());
        h.app.email = "sample@example.test".into();
        let file = cache::path(h.app.address(), &h.app.email).unwrap();
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::File::create_new(&file)?;
        let _cleanup = tempfile::TempPath::try_from_path(&file)?;
        h.frame();
        h.app.password = "fixture-only".into();
        h.click(Role::Button, "More unlock options");
        h.frame();
        h.get(Role::Button, "Open offline (read-only)");
        h.assert_scene("unlock-options");
        h.click(Role::Button, "Vault actions");
        h.frame();
        h.click(Role::MenuItem, "Delete local offline copy");
        h.frame();
        h.click(Role::Button, "Cancel");
        h.frame();
        assert!(file.exists());
        h.click(Role::Button, "Back");
        h.frame();
        assert!(!h.app.browser.unlock_options && h.app.password == "fixture-only");
        lang::set(false);
        h.resize(960, 640);
        h.frame();
        h.click(Role::Button, "更多解鎖選項");
        h.frame();
        h.assert_scene("unlock-options-zh");
        Ok(())
    }
    #[test]
    fn recent_accounts_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recent.dat");
        let mut app = Bloodwarden::new();
        app.recent = recent::Recent::open(path.clone());
        app.server = 4;
        app.local.path = dir.path().join("Personal.kdbx");
        app.local.keyfile = dir.path().join("private.key");
        app.remember_current(true);
        app.server = 1;
        app.email = "sample@example.test".into();
        app.custom = "https://vault.example.test/".into();
        app.remember_current(true);
        app.remember_current(true);
        drop(app);
        let saved = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&saved).contains("example.test"));
        let mut restart = screen(true);
        restart.app.recent = recent::Recent::open(path.clone());
        restart.app.restore_destination(None);
        restart.frame();
        assert!(
            restart.app.locked && restart.app.connection.is_none() && restart.app.ticket.is_none()
        );
        assert_eq!(restart.app.email, "sample@example.test");
        assert_eq!(restart.app.address(), "https://vault.example.test");
        restart.get(Role::Button, "重新登入");
        restart.assert_scene("startup-locked");
        restart.click(Role::Button, "切換帳戶");
        restart.frame();
        restart.assert_scene("startup-picker");
        restart.click(
            Role::Button,
            format!("Personal.kdbx · {}", dir.path().display()).as_str(),
        );
        restart.frame();
        assert!(restart.app.locked && restart.app.server == 4 && restart.app.tabs.len() == 1);
        restart.click(Role::Button, "更多解鎖選項");
        restart.frame();
        restart.get(Role::Button, "金鑰檔（選填）");
        let mut explicit = Bloodwarden::new();
        explicit.recent = recent::Recent::open(path.clone());
        explicit.restore_destination(Some(dir.path().join("Other.kdbx")));
        assert_eq!(explicit.local.label(), "Other.kdbx");
        assert!(explicit.locked && explicit.email == "Other.kdbx");
        let mut h = screen(true);
        h.app.recent = recent::Recent::open(path.clone());
        h.app.password = "previous".into();
        h.app.code = "123".into();
        h.frame();
        h.assert_scene("source-picker");
        h.click(Role::Button, "sample@example.test · vault.example.test");
        h.frame();
        assert_eq!(h.app.email, "sample@example.test");
        assert_eq!(h.app.address(), "https://vault.example.test");
        assert!(h.app.password.is_empty() && h.app.code.is_empty());
        h.assert_scene("recent-accounts");
        h.resize(960, 640);
        h.frame();
        h.assert_scene("recent-compact");
        assert!(h.app.locked);
        h.app.sign_out_current();
        h.app.recent = recent::Recent::open(path);
        h.frame();
        h.click(
            Role::Button,
            format!("Personal.kdbx · {}", dir.path().display()).as_str(),
        );
        h.frame();
        assert_eq!(h.app.local.path, dir.path().join("Personal.kdbx"));
        assert!(h.app.local.keyfile.as_os_str().is_empty());
        assert!(h.app.locked);
        h.app.sign_out_current();
        h.app.restore_destination(None);
        assert!(!h.app.locked);
    }
    #[test]
    fn sign_in() {
        let mut h = screen(false);
        h.frame();
        h.assert_scene("signin");
        h.get(Role::Button, "登入");
        h.resize(960, 640);
        h.get(Role::Button, "登入");
    }
    #[test]
    fn local_editor_uses_the_drop_target_and_matching_native_dialog() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        h.app.server = 4;
        h.app.local = local::Form {
            path: dir.path().join("Attachments.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        };
        let (store, vault) = h.app.local.clone().open(Zeroizing::new("fixture".into()))?;
        h.app.connection = Some(Connection {
            session: Arc::new(Backend::Local(store)),
            vault: Arc::new(vault),
            sync: Default::default(),
        });
        h.resize(960, 640);
        h.shortcut(Shortcut::command('n'));
        h.frame();
        h.assert_edit_footer();
        let first = dir.path().join("First.txt");
        let replacement = dir.path().join("Second.txt");
        std::fs::write(&first, "first")?;
        std::fs::write(&replacement, "second")?;
        h.drop_on("新增附件", first);
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().staged_files.len(), 1);
        h.click(Role::Button, "附件操作");
        h.frame();
        let (dialog, _) = h.click(Role::MenuItem, "替換附件").file_dialog.unwrap();
        h.choose(dialog, replacement);
        h.frame();
        let rows = &h.app.browser.draft.as_ref().unwrap().staged_files;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Second.txt");
        h.click(Role::Button, "取消");
        assert!(h.app.browser.draft.is_none());
        Ok(())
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
        let wait = |h: &mut Harness<Bloodwarden>| {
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
        let result = h.shortcut(Shortcut::command('k'));
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        palette_window(&mut h);
        h.frame();
        assert!(h.app.palette.is_some());
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().name, "Example");
        primary(&mut h);
        h.click(Role::Button, "儲存");
        wait(&mut h);
        assert_eq!(
            h.app.connection.as_ref().unwrap().vault.items[0].name,
            "Example"
        );
        h.shortcut(Shortcut::command('l'));
        h.frame();
        assert!(h.app.connection.is_none() && !h.app.local.create);
        h.resize(960, 640);
        h.frame();
        h.assert_scene("locked-keepass");
        h.app.password = "test fixture".into();
        h.frame();
        h.click(Role::Button, "開啟 KeePass");
        wait(&mut h);
        assert_eq!(h.app.connection.as_ref().unwrap().vault.items.len(), 1);
    }
    #[test]
    fn bottom_frame_at_windows_scale() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let (store, vault) = local::Form {
            path: dir.path().join("Frame.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        }
        .open(Zeroizing::new("fixture".into()))?;
        let session = Arc::new(Backend::Local(store));
        let vault = Arc::new(vault);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut h = Harness::with(
                Setup::new().size(1190, 800).scale(scale).theme(theme(true)),
                Bloodwarden::new(),
            );
            h.app.connection = Some(Connection {
                session: session.clone(),
                vault: vault.clone(),
                sync: Default::default(),
            });
            for collapsed in [false, true] {
                h.app.collapsed = collapsed;
                h.frame();
                h.assert_window_frame(frame::RADIUS);
            }
        }
        Ok(())
    }
    #[test]
    fn create_from_palette_and_empty_search() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        let path = dir.path().join("Palette.kdbx");
        let (store, vault) = local::Form {
            path: path.clone(),
            create: true,
            write: true,
            ..Default::default()
        }
        .open(Zeroizing::new("example".into()))?;
        h.app.server = 4;
        h.app.email = store.form.label();
        h.app.local = store.form.clone();
        h.app.connection = Some(Connection {
            session: Arc::new(Backend::Local(store)),
            vault: Arc::new(vault),
            sync: Default::default(),
        });
        let original = std::fs::read(&path)?;
        h.frame();
        let run = |h: &mut Harness<Bloodwarden>, query: &str| {
            h.shortcut(Shortcut::command('k'));
            palette_window(h);
            h.frame();
            h.frame();
            h.type_text(query);
            h.frame();
            h.key(crate::blood::Key::Enter);
            h.frame();
            assert!(!h.app.floating());
            primary(h);
        };
        run(
            &mut h,
            "https://www.example.test:8443/login?code=discard#private",
        );
        let draft = h.app.browser.draft.as_ref().unwrap();
        assert_eq!(draft.kind, 1);
        assert_eq!(draft.name, "example.test");
        assert_eq!(
            draft.editor_rows.as_ref().unwrap().websites[0].text,
            "https://www.example.test:8443"
        );
        h.click(Role::Button, "取消");
        h.frame();
        run(&mut h, "> 新增安全筆記");
        assert_eq!(h.app.browser.draft.as_ref().unwrap().kind, 2);
        h.click(Role::Button, "取消");
        h.frame();
        h.app.browser.page = Page::Favorites;
        h.app.browser.search = "Office account".into();
        h.frame();
        h.frame();
        h.click(Role::Button, "新增登入資料");
        h.frame();
        let draft = h.app.browser.draft.as_ref().unwrap();
        assert!(draft.favorite && draft.get("uri").is_empty());
        assert_eq!(draft.name, "Office account");
        assert!(original == std::fs::read(&path)?);
        h.click(Role::Button, "取消");
        h.frame();
        run(&mut h, "www.example.test/login?discard=1");
        h.click(Role::Button, "儲存");
        for _ in 0..300 {
            h.frame();
            if h.app.pending.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(h.app.browser.draft.is_none(), "{}", h.app.error);
        let (_, saved) = h.app.local.clone().open(Zeroizing::new("example".into()))?;
        assert_eq!(saved.items.len(), 1);
        assert_eq!(saved.items[0].name, "example.test");
        assert_eq!(saved.items[0].get("uri"), "https://www.example.test");
        assert!(saved.items[0].favorite);
        Ok(())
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
        let result = h.shortcut(Shortcut::command('k'));
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        palette_window(&mut h);
        h.frame();
        h.frame();
        h.type_text("重複登入項目");
        h.frame();
        h.key(crate::blood::Key::Enter);
        h.frame();
        h.frame();
        primary(&mut h);
        assert!(h.app.browser.audit == Filter::Duplicate);
        assert!(h.app.browser.search.is_empty());
        h.get(Role::Button, "查看重複項目");
        h.assert_scene("health");
        let selected = h.app.browser.selected;
        h.click(Role::Button, "查看重複項目");
        h.frame();
        assert!(matches!(h.app.browser.audit, Filter::SameLogin(_)));
        assert_eq!(h.app.browser.selected, selected);
        h.resize(960, 640);
        h.frame();
        h.assert_scene("health-compact");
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
        h.frame();
        h.click(Role::Button, "合併欄位");
        h.frame();
        h.get(Role::Button, "儲存合併");
        h.click(Role::CheckBox, "附件");
        h.click(Role::CheckBox, "通行金鑰");
        h.click(Role::CheckBox, "密碼歷程");
        h.frame();
        h.assert_scene("merge");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "引導更換密碼");
        h.frame();
        h.get(Role::Button, "更新保險庫");
        h.assert_scene("rotate");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "保留此筆並清理副本");
        h.frame();
        h.click(Role::CheckBox, "Contoso");
        h.frame();
        assert!(
            matches!(&h.app.browser.review,Some(review::Review::Copies(_,choices)) if choices.len()==1 && choices[0].1)
        );
        h.assert_scene("health-review");
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "檢查密碼洩漏");
        h.frame();
        h.get(Role::Button, "開始檢查");
        h.assert_scene("health-consent");
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert!(h.app.browser.review.is_none() && h.app.browser.scan.progress().is_none());
        h.click(Role::Button, "顯示全部結果");
        h.frame();
        assert!(h.app.browser.audit == Filter::All);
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
        h.assert_scene("health-2fa");
        h.app.browser.show_audit(Filter::Breached, None);
        h.frame();
        h.frame();
        h.assert_scene("health-exposed");
        h.app.browser.show_audit(Filter::All, None);
        h.frame();
        h.frame();
        h.assert_scene("health-all");
        h.app.lock();
        assert!(h.app.connection.is_none());
        assert!(h.app.browser.scan.progress().is_none());
        Ok(())
    }
    #[test]
    fn codes_and_health_sidebar_pages() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut h = screen(true);
        let form = local::Form {
            path: dir.path().join("Tools.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        };
        let (store, mut vault) = form.open(Zeroizing::new("only test".into()))?;
        let mut totp_item = Item::new();
        totp_item.id = Uuid::new_v4();
        totp_item.name = "GitHub".into();
        totp_item.data.insert("username", "octocat".into());
        totp_item.data.insert("password", "short".into());
        totp_item.data.insert("uri", "http://example.org".into());
        totp_item.data.insert(
            "totp",
            "otpauth://totp/GitHub:octocat?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into(),
        );
        vault.items.push(totp_item);
        vault.index();
        h.app.server = 4;
        h.app.email = "Tools.kdbx".into();
        h.app.local = store.form.clone();
        h.app.connection = Some(Connection {
            session: Arc::new(Backend::Local(store)),
            vault: Arc::new(vault),
            sync: Default::default(),
        });
        h.frame();

        // Click Verification codes in the sidebar
        h.click(Role::Link, "動態驗證碼");
        h.frame();
        assert!(h.app.browser.page == Page::Codes);
        h.get(Role::TextInput, "篩選驗證碼");
        h.get(Role::Button, "開啟項目");

        // Click Password health in the sidebar
        h.click(Role::Link, "密碼健檢");
        h.frame();
        assert!(h.app.browser.page == Page::Audit);
        h.get(Role::Button, "檢查密碼洩漏");
        h.click(Role::Button, "開啟項目");
        h.frame();
        assert!(h.app.browser.page == Page::All);
        assert!(h.app.browser.selected.is_some());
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
        let wait = |h: &mut Harness<Bloodwarden>| {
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
            h.assert_scene(screen);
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
        palette_window(&mut h);
        let selected = h.app.browser.selected;
        h.frame();
        h.frame();
        h.assert_scene("autofill");
        h.key(crate::blood::Key::Enter);
        h.frame();
        assert!(h.app.palette.is_none());
        assert_eq!(h.app.browser.selected, selected);
        let response: serde_json::Value = serde_json::from_slice(&rx.try_recv()?)?;
        assert_eq!(response["password"], "fixture-2");
        Ok(())
    }
    #[test]
    fn keepass_reopen_reuses_locked_and_live_tabs() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("QA.kdbx");
        std::fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
        let mut h = screen(true);
        h.app.recent = recent::Recent::open(dir.path().join("recent.dat"));
        h.app.restore_destination(Some(path.clone()));
        h.app.remember_current(true);
        h.app.restore_destination(None);
        h.app.password = "partial".into();
        assert!(h.app.open_keepass(path.canonicalize()?));
        assert_eq!(h.app.password, "partial");
        assert!(h.app.locked && h.app.tabs.is_empty());
        assert!(h.app.open_keepass(dir.path().join("Other.kdbx")));
        assert!(h.app.open_keepass(path.clone()));
        assert_eq!((h.app.index, h.app.tabs.len()), (0, 1));
        // Reproduce the old CLI adding a second, unfinished form.
        h.app.new_tab();
        h.app.local.path = path.clone();
        h.app.switch(0);
        for password in ["incorrect", "test-interop"] {
            h.app.password = password.into();
            h.app.login(false);
            assert!(h.app.pending.is_some());
            for _ in 0..300 {
                h.frame();
                if h.app.pending.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            assert!(h.app.pending.is_none());
            if password == "incorrect" {
                assert!(h.app.locked && h.app.connection.is_none());
                assert_eq!(h.app.tabs.len(), 2);
            }
        }
        assert!(h.app.connection.is_some(), "{}", h.app.error);
        assert_eq!(h.app.tabs.len(), 1);
        assert_eq!(h.app.tabs[0].local.label(), "Other.kdbx");
        h.app.switch(1);
        assert!(h.app.open_keepass(path));
        assert!(h.app.connection.is_some() && h.app.index == 0);
        assert_eq!(h.app.tabs.len(), 1);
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
        let wait = |h: &mut Harness<Bloodwarden>| {
            for _ in 0..300 {
                h.frame();
                if h.app.pending.is_none() && h.app.watch.probe.is_none() && !h.app.watch.checking {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            assert!(
                h.app.pending.is_none() && !h.app.watch.checking,
                "vault operation timed out"
            );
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
        let status = |app: &Bloodwarden| {
            serde_json::from_str::<serde_json::Value>(&app.status(true)).unwrap()
        };
        assert_eq!(status(&h.app)["unlocked_tabs"], 2);
        let original = h.app.last;
        h.app.last = Instant::now() - h.app.desktop.time.idle();
        let expired = status(&h.app);
        assert_eq!(expired["unlocked"], false);
        assert_eq!(expired["unlocked_tabs"], 1);
        assert!(expired["locks_in_seconds"].is_null());
        h.app.last = original;
        assert_eq!(status(&h.app)["unlocked"], true);
        assert_eq!(h.app.last, original);
        let result = h.shortcut(Shortcut::command('k'));
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        palette_window(&mut h);
        h.frame();
        h.frame();
        h.type_text("has:attachment");
        h.frame();
        h.key(crate::blood::Key::Down);
        h.frame();
        h.key(crate::blood::Key::Enter);
        h.frame();
        assert_eq!(h.app.email, "Personal.kdbx");
        primary(&mut h);
        h.app.browser.search = "Exam".into();
        h.app.switch(1);
        // A restored local tab remains read-only until the background file check finishes.
        wait(&mut h);
        assert_eq!(h.app.email, "Work.kdbx");
        h.assert_scene("attachments");
        h.resize(1190, 1000);
        h.frame();
        h.click(Role::Button, "編輯");
        h.frame();
        h.click(Role::Button, "附件操作");
        h.frame();
        h.click(Role::MenuItem, "重新命名附件");
        h.frame();
        h.type_text("2");
        h.frame();
        let renamed = h.app.browser.draft.as_ref().unwrap().staged_files[0]
            .name
            .clone();
        assert_ne!(renamed, "sample.txt");
        h.click(Role::Button, "確認");
        h.frame();
        assert_eq!(
            h.app.browser.draft.as_ref().unwrap().staged_files[0].name,
            renamed
        );
        h.click(Role::Button, "復原附件變更");
        h.frame();
        assert_eq!(
            h.app.browser.draft.as_ref().unwrap().staged_files[0].name,
            "sample.txt"
        );
        h.click(Role::Button, "取消");
        h.frame();
        h.resize(960, 640);
        h.frame();
        h.assert_scene("compact-files");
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
        h.click_row("Work.kdbx", false);
        h.frame();
        h.assert_scene("account-switcher");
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
        h.assert_scene("external");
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
        h.app.last = Instant::now() - h.app.desktop.time.idle();
        assert!(h.app.lock_if_expired());
        assert_eq!(status(&h.app)["idle_locked"], true);
        assert_eq!(status(&h.app)["unlocked_tabs"], 0);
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
        h.assert_scene("keepass");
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
        h.assert_scene("vault");
        h.click(Role::Button, "新增項目");
        h.frame();
        h.assert_scene("new-menu");
        h.click(Role::MenuItem, "新增安全筆記");
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().kind, 2);
        h.assert_scene("add-note");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Receipt.txt");
        std::fs::write(&path, "Test").unwrap();
        h.drop_on("新增附件", path.clone());
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().staged_files.len(), 1);
        h.click(Role::Button, "附件操作");
        h.frame();
        h.click(Role::MenuItem, "重新命名附件");
        h.frame();
        h.type_text("2");
        h.frame();
        assert_ne!(
            h.app.browser.draft.as_ref().unwrap().staged_files[0].name,
            "Receipt.txt"
        );
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert_eq!(
            h.app.browser.draft.as_ref().unwrap().staged_files[0].name,
            "Receipt.txt"
        );
        h.click(Role::Button, "附件操作");
        h.frame();
        let dialog = h.click(Role::MenuItem, "替換附件").file_dialog.unwrap();
        let replacement = dir.path().join("Invoice.txt");
        std::fs::write(&replacement, "Changed").unwrap();
        h.choose(dialog.0, replacement);
        h.frame();
        h.assert_scene("add-attachment");
        assert_eq!(
            h.app.browser.draft.as_ref().unwrap().staged_files[0].name,
            "Invoice.txt"
        );
        h.click(Role::Button, "附件操作");
        h.frame();
        h.assert_scene("attachment-menu");
        h.click(Role::MenuItem, "移除附件");
        h.frame();
        assert!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .staged_files
                .is_empty()
        );
        h.click(Role::Button, "新增自訂欄位");
        h.frame();
        assert_eq!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .editor_rows
                .as_ref()
                .unwrap()
                .fields
                .len(),
            1
        );
        h.type_text("Reference");
        h.frame();
        assert_eq!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .editor_rows
                .as_ref()
                .unwrap()
                .fields[0]
                .name,
            "Reference"
        );
        h.click(Role::Button, "欄位操作");
        h.frame();
        h.click(Role::MenuItem, "移除欄位");
        h.frame();
        assert!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .editor_rows
                .as_ref()
                .unwrap()
                .fields
                .is_empty()
        );
        h.key(crate::blood::Key::Escape);
        h.frame();
        h.secondary_click(Role::Link, "登入資料");
        h.frame();
        h.assert_scene("sidebar-menu");
        h.click(Role::MenuItem, "在此搜尋");
        h.frame();
        assert!(matches!(h.app.browser.page, Page::Kind(1)));
        h.click(Role::Link, "所有項目");
        h.frame();
        h.click_row("usagi@chiikawarden.test", false);
        h.frame();
        h.assert_scene("account-menu");
        h.click(Role::MenuItem, "匯入保險庫");
        h.frame();
        assert!(matches!(
            h.app.browser.cloud.as_deref().map(|p| &p.0),
            Some(cloud_ui::Screen::Import)
        ));
        h.key(crate::blood::Key::Escape);
        h.frame();
        h.click_row("usagi@chiikawarden.test", false);
        h.frame();
        h.click(Role::MenuItem, "組織與集合");
        h.frame();
        h.assert_scene("organizations");
        h.click(Role::Button, "邀請成員");
        h.frame();
        h.assert_scene("invite");
        h.key(crate::blood::Key::Escape);
        h.frame();
        h.click_row("usagi@chiikawarden.test", false);
        h.frame();
        h.click(Role::MenuItem, "登出…");
        h.frame();
        h.click(Role::Button, "取消");
        h.frame();
        assert!(h.app.connection.is_some());
        h.click_row("Cloudflare", true);
        h.frame();
        h.assert_scene("item-menu");
        for (action, screen) in [
            ("匯出 Bitwarden JSON", "export-json"),
            ("匯出 CSV", "export-csv"),
            ("分享檔案", "file-send"),
            ("建立分享連結", "send-preview"),
            ("移至組織…", "assign-organization"),
        ] {
            h.click(Role::MenuItem, action);
            h.frame();
            assert!(h.app.browser.cloud.is_some());
            if screen != "send-preview" {
                h.assert_scene(screen);
            }
            h.key(crate::blood::Key::Escape);
            h.frame();
            assert!(h.app.browser.cloud.is_none());
            h.click_row("Cloudflare", true);
            h.frame();
        }
        h.click(Role::MenuItem, "建立副本");
        h.frame();
        assert!(
            h.app
                .browser
                .draft
                .as_ref()
                .is_some_and(|d| d.id.is_nil() && d.name.contains("Cloudflare"))
        );
        h.click(Role::Button, "取消");
        h.frame();
        let result = h.click_row("搜尋項目或執行命令", false);
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        h.frame();
        h.get(Role::Link, "所有項目");
        palette_window(&mut h);
        h.frame();
        assert!(h.app.palette.is_some());
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert!(h.app.palette.is_none());
        primary(&mut h);
        let result = h.shortcut(Shortcut::command('k'));
        assert!(
            result
                .open_windows
                .iter()
                .any(|(id, _)| *id == palette::window())
        );
        palette_window(&mut h);
        h.frame();
        h.frame();
        assert!(h.app.palette.is_some());
        h.assert_scene("palette");
        h.type_text("ghb");
        h.frame();
        h.key(crate::blood::Key::Enter);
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
        primary(&mut h);
        h.shortcut(Shortcut::command('w'));
        h.frame();
        assert!(h.app.locked && h.app.connection.is_none());
        assert_eq!(h.app.email, "usagi@chiikawarden.test");
        h.get(Role::Button, "重新登入");
        h.assert_scene("last-tab");
        h.click(Role::Button, "更多解鎖選項");
        h.frame();
        h.get(Role::Button, "重新登入");
        h.click(Role::Button, "返回");
        h.frame();
        assert!(!h.app.browser.unlock_options);
        h.app.password = std::env::var("TRIWARDEN_DEV_PASSWORD")
            .unwrap_or_else(|_| "chiikawa-dev-password".into());
        h.frame();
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
        h.assert_scene("passkey");
        h.key(crate::blood::Key::Escape);
        h.frame();
        assert!(h.app.bridge.request.is_none());
        assert!(h.app.signing.is_none());
        let selected = h.app.browser.selected;
        let output = h.click(Role::Button, "解鎖與瀏覽器設定");
        assert!(
            output
                .open_windows
                .iter()
                .any(|(id, _)| *id == settings::window())
        );
        h.show(settings::window());
        h.resize(820, 640);
        h.frame();
        h.assert_scene("settings");
        for &(label, pane) in &[
            ("帳戶", settings::Pane::Accounts),
            ("安全性", settings::Pane::Security),
            ("快捷鍵", settings::Pane::Shortcuts),
            ("伺服器", settings::Pane::Server),
            ("開發者", settings::Pane::Developer),
            ("授權條款", settings::Pane::License),
            ("關於", settings::Pane::About),
            ("瀏覽器", settings::Pane::Browser),
        ] {
            h.click(Role::Link, label);
            h.frame();
            assert_eq!(h.app.settings_tab, pane);
            if pane == settings::Pane::Developer {
                h.click(Role::Switch, "顯示 Secrets");
                h.frame();
                h.assert_scene("developer");
                h.click(Role::Link, "Secrets");
                h.frame();
                assert_eq!(h.app.settings_tab, settings::Pane::Secrets);
                h.assert_scene("secrets");
                h.click(Role::Button, "自動偵測工具");
                h.frame();
                h.get(Role::Button, "收起");
                h.click(Role::Button, "收起");
                h.frame();
                h.click(Role::Button, "新增工具");
                h.frame();
                h.assert_scene("secrets-editor");
                h.click(Role::Link, "開發者");
                h.frame();
                h.click(Role::Switch, "顯示 Secrets");
                h.frame();
                assert!(!h.app.dev.visible());
            }
        }
        h.frame();
        h.assert_scene("integrations");
        h.key(crate::blood::Key::Escape);
        h.show(crate::blood::Window::MAIN);
        h.resize(1190, 800);
        assert_eq!(h.app.browser.selected, selected);
        h.frame();
        h.shortcut(Shortcut::command('f'));
        h.frame();
        h.type_text("ghb");
        h.frame();
        assert_eq!(h.app.browser.search, "ghb");
        h.click(Role::Button, "編輯");
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().name, "GitHub");
        let edited_id = h.app.browser.draft.as_ref().unwrap().id;
        h.assert_scene("edit");
        h.resize(1190, 1060);
        h.frame();
        h.click(Role::Button, "新增網站");
        h.frame();
        h.type_text("https://accounts.example.test/login");
        h.frame();
        let rows = h
            .app
            .browser
            .draft
            .as_mut()
            .unwrap()
            .editor_rows
            .as_mut()
            .unwrap();
        assert_eq!(rows.websites[1].text, "https://accounts.example.test/login");
        rows.websites[1].mode = Some(3);
        rows.fields
            .push(item_fields::Field::new("Team", "Engineering", 0));
        rows.fields.push(item_fields::Field::new("PIN", "1234", 1));
        h.frame();
        h.assert_scene("editor-fields");
        h.click(Role::Button, "欄位操作");
        h.frame();
        h.click(Role::MenuItem, "下移");
        h.frame();
        assert_eq!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .editor_rows
                .as_ref()
                .unwrap()
                .fields[0]
                .name,
            "PIN"
        );
        h.resize(1190, 800);
        h.frame();
        h.click(Role::Button, "取消");
        h.frame();
        h.click(Role::Button, "編輯");
        h.frame();
        assert_eq!(
            h.app
                .browser
                .draft
                .as_ref()
                .unwrap()
                .editor_rows
                .as_ref()
                .unwrap()
                .websites
                .len(),
            1
        );
        let dialog = h.click(Role::Button, "新增附件").file_dialog.unwrap();
        h.choose(dialog.0, path);
        h.frame();
        assert_eq!(h.app.browser.draft.as_ref().unwrap().staged_files.len(), 1);
        h.assert_scene("edit-attachment");
        h.resize(960, 640);
        h.frame();
        h.assert_edit_footer();
        h.assert_scene("edit-compact");
        h.resize(1190, 800);
        h.frame();
        h.click(Role::Button, "取消");
        h.frame();
        assert!(h.app.browser.draft.is_none());
        assert!(
            h.app
                .connection
                .as_ref()
                .unwrap()
                .vault
                .get(edited_id)
                .unwrap()
                .attachments
                .is_empty()
        );
        h.key(crate::blood::Key::Escape);
        h.resize(960, 640);
        h.assert_scene("compact");
        h.resize(1190, 920);
        h.frame();
        h.drag_split(56.);
        h.frame();
        assert!(h.app.desktop.sidebar_width.is_some_and(|w| w > 255));
        let v = Arc::get_mut(&mut h.app.connection.as_mut().unwrap().vault).unwrap();
        v.folders = vec![
            ("1".into(), "Dev/Git".into()),
            ("2".into(), "Dev".into()),
            ("3".into(), "Dev/Triwarden".into()),
            ("4".into(), "Home/Travel".into()),
        ];
        h.frame();
        h.frame();
        h.assert_scene("folder-tree");
        h.secondary_click(Role::TreeItem, "Git");
        h.frame();
        h.assert_scene("folder-menu");
        h.click(Role::MenuItem, "新增子資料夾");
        h.frame();
        assert!(h.app.browser.folder.is_some());
        h.key(crate::blood::Key::Escape);
        h.frame();
        h.click(Role::TreeItem, "Git");
        h.frame();
        assert!(matches!(&h.app.browser.page,Page::Folder(id) if id=="1"));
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

#[cfg(test)]
#[path = "../tests/fixtures/ui_cases.rs"]
mod ui_cases;
