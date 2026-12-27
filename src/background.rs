//! Each unlocked online tab owns one poller. Discard a result if a foreground
//! operation replaced the connection. Network reads never update the idle timer.
use super::*;

const PERIOD: Duration = Duration::from_secs(30);
type Update = anyhow::Result<(Option<String>, Option<(Vault, serde_json::Value)>)>;
pub struct Sync {
    pub last: Instant,
    next: Instant,
    full: Instant,
    revision: Option<String>,
    pub error: Option<String>,
    failures: u32,
    job: Option<Receiver<Update>>,
}
impl Default for Sync {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            last: now,
            next: now + PERIOD,
            full: now,
            revision: None,
            error: None,
            failures: 0,
            job: None,
        }
    }
}
impl Sync {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }
    fn fail(&mut self, error: String) {
        self.error = Some(error);
        self.failures = (self.failures + 1).min(3);
        self.next = Instant::now() + PERIOD * (1 << self.failures);
    }
}
impl Connection {
    pub fn background(&mut self, browser: &mut Browser, wake: &cpui::Waker) -> bool {
        let Backend::Remote(s) = self.session.as_ref() else {
            return false;
        };
        if s.offline || browser.editing() {
            return false;
        }
        let now = Instant::now();
        let state = &mut self.sync;
        if let Some(rx) = &state.job {
            let res = match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(_) => Err(anyhow::anyhow!("同步工作中斷")),
                Ok(res) => res,
            };
            state.job = None;
            match res {
                Err(e) => state.fail(e.to_string()),
                Ok((rev, update)) => {
                    if let Some((v, _)) = &update
                        && v.owner != self.vault.owner
                    {
                        state.fail("帳戶識別碼已變更，請重新登入".into());
                        return false;
                    }
                    state.next = now + PERIOD;
                    state.last = now;
                    state.error = None;
                    state.failures = 0;
                    state.revision = rev;
                    if let Some(snapshot) = update {
                        let mut updated = s.accept(snapshot);
                        browser.scan.refresh(&self.vault, &mut updated);
                        self.vault = Arc::new(updated);
                        state.full = now;
                        if matches!(&browser.page,Page::Folder(id) if !self.vault.folders.iter().any(|f|&f.0==id))
                        {
                            browser.page = Page::All;
                        }
                        browser.reveal = false;
                        if browser
                            .selected
                            .is_some_and(|id| self.vault.get(id).is_none())
                        {
                            browser.select(None);
                        }
                        return true;
                    }
                }
            }
        } else if now >= state.next {
            let session = self.session.clone();
            let previous = state.revision.clone();
            let force = state.full.elapsed() >= Duration::from_secs(180);
            let (tx, rx) = mpsc::channel();
            state.job = Some(rx);
            let wake = wake.clone();
            std::thread::spawn(move || {
                let Backend::Remote(s) = session.as_ref() else {
                    return;
                };
                let _ = tx.send((|| -> Update {
                    let rev = s.revision()?;
                    let snapshot = if force || rev.is_none() || rev != previous {
                        Some(s.snapshot()?)
                    } else {
                        None
                    };
                    Ok((rev, snapshot))
                })());
                wake.wake();
            });
        }
        false
    }
}
impl Cwarden {
    pub fn tick(&mut self, app: &mut cpui::AppControl<'_>) {
        let has_unlocked =
            self.connection.is_some() || self.tabs.iter().any(|tab| tab.connection.is_some());
        if !has_unlocked {
            self.ticker = None;
            return;
        }
        if self.ticker.is_none() {
            let lease = Arc::new(());
            let guard = Arc::downgrade(&lease);
            let wake = app.waker();
            self.ticker = Some(lease);
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(3));
                    if guard.upgrade().is_none() {
                        break;
                    }
                    wake.wake();
                }
            });
        }
        if self.connection.is_some() && self.last.elapsed() >= self.desktop.time.idle() {
            self.lock();
        }
        self.expire_tabs();
        if !self.auto_sync {
            // Drop pending snapshots, including any from before the pause.
            for c in self
                .connection
                .iter_mut()
                .chain(self.tabs.iter_mut().filter_map(|t| t.connection.as_mut()))
            {
                c.sync.job = None;
            }
            return;
        }
        let wake = app.waker();
        for tab in &mut self.tabs {
            if let Some(c) = &mut tab.connection {
                c.background(&mut tab.browser, &wake);
            }
        }
        if self.idle()
            && let Some(c) = &mut self.connection
            && c.background(&mut self.browser, &wake)
        {
            self.clipboard.clear(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Kiri dev server"]
    fn kiri_background() -> anyhow::Result<()> {
        let (s, mut v) = crate::api::connect(crate::api::kiri_tests::account("usagi"))?;
        let n = v.items.len();
        assert!(n > 0);
        v.items.clear();
        let mut c = Connection {
            session: Arc::new(Backend::Remote(s)),
            vault: Arc::new(v),
            sync: Default::default(),
        };
        let wake = cpui::Waker::new(|| {});
        let mut b = Browser {
            draft: Some(Box::new(Item::new())),
            ..Default::default()
        };
        c.sync.next = Instant::now();
        assert!(!c.background(&mut b, &wake) && !c.sync.running());
        b.draft = None;
        c.background(&mut b, &wake);
        assert!(c.sync.running());
        let until = Instant::now() + Duration::from_secs(20);
        while c.sync.running() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            c.background(&mut b, &wake);
        }
        assert_eq!(c.sync.error, None);
        assert_eq!(c.vault.items.len(), n);
        assert!(!c.sync.running());
        assert!(!c.background(&mut b, &wake) && !c.sync.running());
        Ok(())
    }
}
