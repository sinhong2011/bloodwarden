use super::*;

const POLL: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Tab {
    pub server: usize,
    pub email: String,
    pub local: local::Form,
    pub custom: String,
    pub locked: bool,
    pub timed_out: bool,
    pub connection: Option<Connection>,
    pub ticket: Option<Arc<Ticket>>,
    pub browser: Browser,
    pub save_cache: bool,
    pub last: Option<Instant>,
    pub watch: Watch,
}
impl Tab {
    pub fn lock(&mut self) {
        if self.connection.take().is_some() {
            self.locked = true;
        }
        self.browser = Browser::default();
        self.watch = Watch::default();
    }
}
#[derive(Default)]
pub struct Watch {
    pub stale: bool,
    pub issue: String,
    pub automatic: bool,
    pub keep_draft: bool,
    pub checking: bool,
    next: Option<Instant>,
    pub probe: Option<Receiver<anyhow::Result<Probe>>>,
    last_check: Option<Probe>,
}
#[derive(Clone, Copy)]
pub struct Probe {
    stamp: (u64, std::time::SystemTime),
    hashed: Instant,
    changed: bool,
}
impl Probe {
    fn inspect(
        path: &std::path::Path,
        expected: [u8; 32],
        last: Option<Self>,
    ) -> anyhow::Result<Self> {
        use anyhow::Context;
        use sha2::{Digest, Sha256};
        let mut file =
            std::fs::File::open(path).context(crate::lang::tr("檔案無法存取，正在等待重新連線"))?;
        let meta = file.metadata()?;
        let stamp = (meta.len(), meta.modified()?);
        if let Some(old) = last
            && old.stamp == stamp
            && old.hashed.elapsed() < Duration::from_secs(60)
            && !old.changed
        {
            return Ok(old);
        }
        let mut sha = Sha256::new();
        std::io::copy(&mut file, &mut sha)?;
        Ok(Self {
            stamp,
            hashed: Instant::now(),
            changed: sha.finalize()[..] != expected,
        })
    }
}
impl Watch {
    // Only the file path and expected ciphertext hash go to this worker.
    fn poll(&mut self, store: &local::Store) -> Option<bool> {
        let now = Instant::now();
        if let Some(rx) = &self.probe {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(_) => Err(anyhow::anyhow!(crate::lang::tr("檔案檢查中斷"))),
                Ok(result) => result,
            };
            self.probe = None;
            self.checking = false;
            self.next = Some(now + POLL);
            match result {
                Err(e) => {
                    self.stale = true;
                    self.issue = e.to_string();
                    self.last_check = None;
                    return None;
                }
                Ok(p) => {
                    self.last_check = Some(p);
                    self.stale = p.changed;
                    self.issue.clear();
                    return Some(p.changed);
                }
            }
        }
        if self.next.is_some_and(|t| t > now) {
            return None;
        }
        let expected = store.fingerprint()?;
        let path = store.form.path.clone();
        let last = self.last_check;
        let (tx, rx) = mpsc::channel();
        self.probe = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(Probe::inspect(&path, expected, last));
        });
        None
    }
    pub fn reset(&mut self) {
        *self = Self {
            next: Some(Instant::now() + POLL),
            ..Default::default()
        };
    }
    pub fn invalidate(&mut self) {
        *self = Self {
            checking: true,
            ..Default::default()
        };
    }
}
impl Browser {
    pub fn editing(&self) -> bool {
        self.cloud.is_some()
            || self.review.is_some()
            || self.forget.is_some()
            || self.folder.is_some()
            || self.draft.is_some()
            || self.file_prompt.is_some()
            || self.confirm.is_some()
    }
}
impl Bloodwarden {
    pub(crate) fn other_keepass(&self, path: &std::path::Path) -> Option<usize> {
        self.tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.server == 4 && t.local.matches_file(path))
            .max_by_key(|(_, t)| (t.connection.is_some(), t.locked))
            .map(|(i, _)| i + usize::from(i >= self.index))
    }

    pub(crate) fn open_keepass(&mut self, path: std::path::PathBuf) -> bool {
        if !self.can_switch() {
            return false;
        }
        if self.server == 4 && self.local.matches_file(&path) {
            return true;
        }
        if self.connection.is_none()
            && !self.locked
            && (!self.password.is_empty()
                || !self.local.path.as_os_str().is_empty()
                || !self.local.keyfile.as_os_str().is_empty()
                || self.local.create
                || self.device_code)
        {
            return false;
        }
        self.choose_recent_file(path);
        true
    }
    pub fn idle(&self) -> bool {
        !self.dev.busy()
            && self.pending.is_none()
            && self.enrolling.is_none()
            && self.bridge.request.is_none()
    }
    pub fn can_switch(&self) -> bool {
        self.idle() && !self.browser.editing()
    }
    pub fn title(&self) -> String {
        if self.locked {
            return crate::lang::tr("已鎖定  —  Bloodwarden").into();
        }
        if let Some(req) = &self.bridge.request {
            return if req.save.is_some() {
                crate::lang::tr("確認儲存密碼  —  Bloodwarden")
            } else if req.passkey.is_some() {
                crate::lang::tr("確認通行金鑰  —  Bloodwarden")
            } else {
                crate::lang::tr("確認自動填入  —  Bloodwarden")
            }
            .into();
        }
        let Some(c) = &self.connection else {
            return crate::lang::tr("開啟保險庫  —  Bloodwarden").into();
        };
        let state = if self.watch.stale {
            crate::lang::tr(" · 外部變更")
        } else if self.browser.editing() {
            crate::lang::tr(" · 編輯中")
        } else if c.session.offline() {
            crate::lang::tr(" · 唯讀")
        } else {
            ""
        };
        let name = if c.vault.local {
            self.email.as_str()
        } else {
            source(self.server)
        };
        format!("{name}{state}  —  Bloodwarden")
    }
    fn take_tab(&mut self) -> Tab {
        self.dev.clear();
        self.bridge.clear_picker();
        self.browser.reveal = false;
        self.browser.generator.value.zeroize();
        self.password.zeroize();
        self.confirm.zeroize();
        self.code.zeroize();
        self.device_code = false;
        self.error.clear();
        self.clipboard.clear(true);
        self.watch = Watch::default();
        self.notice = None;
        self.epoch += 1;
        Tab {
            server: std::mem::take(&mut self.server),
            email: std::mem::take(&mut self.email),
            local: std::mem::take(&mut self.local),
            custom: std::mem::take(&mut self.custom),
            locked: std::mem::take(&mut self.locked),
            timed_out: std::mem::take(&mut self.timed_out),
            connection: self.connection.take(),
            ticket: self.ticket.take(),
            browser: std::mem::take(&mut self.browser),
            save_cache: std::mem::take(&mut self.save_cache),
            last: Some(self.last),
            watch: Watch::default(),
        }
    }
    fn restore(&mut self, mut tab: Tab) {
        if tab.connection.is_some()
            && tab
                .last
                .is_some_and(|t| t.elapsed() >= self.desktop.time.idle())
        {
            tab.lock();
            tab.timed_out = true;
        }
        self.server = tab.server;
        self.local = tab.local;
        self.custom = tab.custom;
        self.email = tab.email;
        self.ticket = tab.ticket;
        self.locked = tab.locked;
        self.timed_out = tab.timed_out;
        self.connection = tab.connection;
        self.browser = tab.browser;
        self.save_cache = tab.save_cache;
        self.last = Instant::now();
        if self.connection.as_ref().is_some_and(|c| c.vault.local) {
            self.watch.invalidate();
        }
    }
    pub fn sign_out_current(&mut self) {
        if !self.can_switch() {
            return;
        }
        if self.locked || self.connection.is_some() {
            self.remember_current(false);
        }
        if self.tabs.is_empty() {
            let server = self.server;
            drop(self.take_tab());
            self.server = server;
        } else {
            self.close_tab(self.index);
        }
    }
    pub fn lock_account(&mut self, index: usize) {
        if !self.can_switch() || index > self.tabs.len() {
            return;
        }
        if index == self.index {
            let mut current = self.take_tab();
            current.lock();
            self.restore(current);
        } else {
            self.tabs[if index < self.index { index } else { index - 1 }].lock();
        }
    }
    pub fn new_tab(&mut self) {
        if !self.can_switch() || (self.connection.is_none() && !self.locked) {
            return;
        }
        let tab = self.take_tab();
        let server = tab.server;
        self.tabs.insert(self.index, tab);
        self.index = self.tabs.len();
        self.server = server;
        self.last = Instant::now();
    }
    pub fn switch(&mut self, index: usize) {
        if !self.can_switch() || index == self.index || index > self.tabs.len() {
            return;
        }
        let tab = self.take_tab();
        self.tabs.insert(self.index, tab);
        let target = self.tabs.remove(index);
        self.index = index;
        self.restore(target);
    }
    pub fn close_tab(&mut self, index: usize) {
        if !self.can_switch() || index > self.tabs.len() {
            return;
        }
        // The last tab is also the unlock destination. Never discard the
        // account, local file or Hello ticket on an incidental Ctrl+W.
        if self.tabs.is_empty() {
            if self.connection.is_some() {
                self.lock();
            }
            return;
        }
        if index != self.index {
            self.tabs
                .remove(if index > self.index { index - 1 } else { index });
            if index < self.index {
                self.index -= 1;
            }
            return;
        }
        let _ = self.take_tab();
        if !self.tabs.is_empty() {
            self.index = index.min(self.tabs.len() - 1);
            let target = self.tabs.remove(self.index);
            self.restore(target);
        }
    }
    pub fn expire_tabs(&mut self) {
        for t in &mut self.tabs {
            if t.connection.is_some()
                && t.last
                    .is_some_and(|v| v.elapsed() >= self.desktop.time.idle())
            {
                t.lock();
                t.timed_out = true;
            } else if let Some(c) = &t.connection
                && let Backend::Local(store) = c.session.as_ref()
                && !t.watch.stale
            {
                t.watch.poll(store);
            }
        }
    }
    pub fn watch_file(&mut self, ui: &mut Ui<'_>) {
        if !self.idle() {
            return;
        }
        let Some(c) = &self.connection else {
            return;
        };
        let Backend::Local(store) = c.session.as_ref() else {
            return;
        };
        let update = self.watch.poll(store);
        if self.watch.probe.is_some() {
            ui.request_repaint_after(Duration::from_millis(90));
        }
        if self.watch.stale {
            self.browser.reveal = false;
        }
        if update == Some(true) && !self.browser.editing() {
            self.watch.automatic = true;
            self.change(Change::Sync);
        }
    }
}
pub fn source(server: usize) -> &'static str {
    match server {
        0 => "Kiri",
        1 => crate::lang::tr("自架伺服器"),
        2 => "Bitwarden US",
        3 => "Bitwarden EU",
        _ => "KeePass",
    }
}
