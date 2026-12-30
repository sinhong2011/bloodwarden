//! Per-user developer configuration. Store references only, never credential values.
use super::*;
use crate::lang::tr;
use anyhow::{Context, Result, ensure};
use profile::{Binding, Profile};
use std::path::PathBuf;
mod accounts;
mod agent;
pub(crate) mod approval;
mod detect;
pub(crate) mod env;
mod reads;
use accounts::Accounts;
pub(crate) mod profile;
#[cfg(test)]
mod tests;
pub(crate) mod ui;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
struct Preferences {
    show: bool,
    ssh: bool,
    cli: bool,
    reads: bool,
    disable_control: bool,
    seconds: u32,
    indicator: bool,
    profiles: Vec<Profile>,
}
#[derive(Default)]
pub struct Developer {
    prefs: Preferences,
    path: Option<PathBuf>,
    broken: bool,
    agent: Option<Receiver<agent::Message>>,
    agent_error: bool,
    terminal: Option<Receiver<bridge::terminal::Request>>,
    terminal_error: bool,
    draft: Option<Profile>,
    import: Option<Vec<env::Entry>>,
    detected: Option<Vec<detect::Tool>>,
    key: Zeroizing<String>,
    service: String,
    variable: String,
    create: bool,
    rotate: Option<Uuid>,
    remove: Option<String>,
    history: Vec<String>,
    grants: Vec<(Profile, Instant)>,
    pending: Option<Pending>,
    error: String,
}
enum Action {
    Read(reads::Read),
    Launch(Profile),
    Sign(agent::Request),
}
struct Pending {
    expanded: bool,
    action: Action,
    started: Instant,
    prepared: Option<Receiver<Result<Prepared>>>,
}
struct Prepared {
    accounts: Accounts,
    _guard: Option<std::fs::File>,
    verified: bool,
}
impl Developer {
    pub fn init(&mut self, base: PathBuf) {
        let path = base.join("developer.dat");
        if path.exists() {
            match std::fs::read(&path)
                .ok()
                .and_then(|d| recent::dpapi(d, false).ok())
                .and_then(|d| serde_json::from_slice::<Preferences>(&d).ok())
            {
                Some(p) => self.prefs = p,
                None => self.broken = true,
            }
        }
        self.path = Some(path);
    }
    fn save(&mut self, prefs: Preferences) -> Result<()> {
        ensure!(!self.broken, "無法讀取本機設定");
        if let Some(path) = &self.path {
            let data = recent::dpapi(serde_json::to_vec(&prefs)?, true)?;
            let dir = path.parent().context("directory")?;
            std::fs::create_dir_all(dir)?;
            let tmp = tempfile::NamedTempFile::new_in(dir)?;
            std::fs::write(tmp.path(), data)?;
            tmp.persist(path)?;
        }
        self.prefs = prefs;
        self.grants.clear();
        Ok(())
    }
    pub fn visible(&self) -> bool {
        self.prefs.show
    }
    pub fn controls_enabled(&self) -> bool {
        !self.prefs.disable_control
    }
    pub fn access_badge(&self) -> bool {
        self.prefs.indicator && !self.grants.is_empty()
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn ssh_pending(&self) -> bool {
        matches!(
            self.pending.as_ref().map(|p| &p.action),
            Some(Action::Sign(_))
        )
    }
    pub(crate) fn ssh_verifying(&self) -> bool {
        self.ssh_pending() && self.pending.as_ref().is_some_and(|p| p.prepared.is_some())
    }
    pub(crate) fn ssh_height(&self) -> i32 {
        if self.pending.as_ref().is_some_and(|p| p.expanded) {
            506
        } else {
            302
        }
    }
    pub(crate) fn ssh_status(&self, v: &Vault) -> Option<String> {
        let count = agent::key_count(v);
        if !self.prefs.ssh && count == 0 {
            return None;
        }
        Some(if !self.prefs.ssh {
            crate::lang::localized!(
                "已停用 · {} 把金鑰",
                "Off · {} keys",
                "已禁用 · {} 把密钥",
                count
            )
        } else if self.agent_error {
            crate::lang::localized!("無法啟動", "Unavailable", "无法启动")
        } else if self.agent.is_none() {
            crate::lang::localized!("啟動中", "Starting", "启动中")
        } else {
            crate::lang::localized!("{} 把金鑰可用", "{} keys ready", "{} 把密钥可用", count)
        })
    }
    pub fn clear(&mut self) {
        self.cancel();
        self.grants.clear();
        self.history.clear();
        self.error.clear();
        self.clear_form();
    }
    pub fn clear_form(&mut self) {
        self.draft = None;
        self.import = None;
        self.detected = None;
        self.key.zeroize();
        self.service.clear();
        self.variable.clear();
        self.create = false;
        self.rotate = None;
        self.remove = None;
    }
    pub fn cancel(&mut self) {
        if let Some(p) = self.pending.take() {
            let name = match p.action {
                Action::Sign(s) => s.operation,
                Action::Read(_) => "cw".into(),
                Action::Launch(p) => p.name,
            };
            self.record(&format!("{name} · {}", tr("已拒絕")));
        }
    }
    fn record(&mut self, event: &str) {
        self.history.insert(
            0,
            format!("{}   {}", chrono::Local::now().format("%H:%M:%S"), event),
        );
        self.history.truncate(30);
    }
    fn granted(&self, p: &Profile) -> bool {
        self.grants
            .iter()
            .any(|(saved, until)| saved == p && *until > Instant::now())
    }
    fn queue(&mut self, action: Action) {
        self.error.clear();
        let started = match &action {
            Action::Launch(_) => Instant::now(),
            Action::Sign(s) => s.message.started,
            Action::Read(r) => r.request.started,
        };
        self.pending = Some(Pending {
            expanded: false,
            action,
            started,
            prepared: None,
        });
    }
}
impl Bloodwarden {
    fn scope(&self) -> String {
        let Some(c) = &self.connection else {
            return String::new();
        };
        let source = if c.vault.local {
            self.local.path.to_string_lossy().into_owned()
        } else {
            self.address().to_owned()
        };
        format!("{}|{}", c.vault.owner, source)
    }
    fn dev_ready(&self) -> bool {
        self.dev_available(false)
    }
    fn dev_available(&self, ssh: bool) -> bool {
        self.connection
            .as_ref()
            .is_some_and(|c| c.vault.local || !c.session.offline())
            && self.pending.is_none()
            && self.enrolling.is_none()
            && self.bridge.request.is_none()
            && (self.palette.is_none() || (ssh && self.tray_idle()))
            && !self.browser.editing()
            && !self.watch.stale
            && self.last.elapsed() < self.desktop.time.idle()
    }
    pub fn request_tool(&mut self, name: &str, from_cli: bool) -> bool {
        if !self.dev_ready()
            || self.dev.busy()
            || (from_cli && (!self.dev.controls_enabled() || !self.dev.prefs.cli))
        {
            return false;
        }
        let Some(p) = self
            .dev
            .prefs
            .profiles
            .iter()
            .find(|p| p.name == name && p.scope == self.scope() && p.enabled)
            .cloned()
        else {
            return false;
        };
        if p.validate(&self.accounts()).is_err() {
            return false;
        }
        self.dev.queue(Action::Launch(p));
        true
    }
    pub fn developer_events(&mut self, app: &mut crate::blood::AppControl<'_>) {
        let reads = self.dev.prefs.reads && self.dev.controls_enabled();
        if reads && self.dev.terminal.is_none() && !self.dev.terminal_error {
            match bridge::terminal::listen(app.waker()) {
                Ok(rx) => self.dev.terminal = Some(rx),
                Err(_) => self.dev.terminal_error = true,
            }
        }
        if let Some(req) = self.dev.terminal.as_ref().and_then(|r| r.try_recv().ok())
            && reads
            && self.dev_ready()
            && !self.dev.busy()
            && let Ok(r) = reads::Read::plan(req, &self.accounts())
        {
            self.dev.queue(Action::Read(r));
            self.present_approval(app);
        }
        if self.dev.prefs.ssh && !self.dev.agent_error && self.dev.agent.is_none() {
            match agent::listen(app.waker()) {
                Ok(rx) => self.dev.agent = Some(rx),
                Err(_) => self.dev.agent_error = true,
            }
        }
        if let Some(msg) = self.dev.agent.as_ref().and_then(|r| r.try_recv().ok())
            && self.dev.prefs.ssh
            && self.dev_available(true)
            && !self.dev.busy()
        {
            let vault = &self.connection.as_ref().unwrap().vault;
            if msg.bytes == [11] {
                let _ = msg.reply.try_send(agent::identities(vault));
            } else if let Ok(sign) = agent::Request::parse(msg, vault) {
                self.dev.queue(Action::Sign(sign));
                if !self.tray_open()
                    && !app.is_window_visible(crate::blood::Window::MAIN)
                    && let Some(tray) = &self.desktop.tray
                {
                    self.open_tray(app, tray.anchor(), None);
                }
            }
        }
        if !self.dev.grants.is_empty() {
            let active = self.accounts();
            self.dev
                .grants
                .retain(|(p, end)| *end > Instant::now() && p.sources(&active));
        }
        if !self.dev.busy() {
            return;
        }
        if !self.dev_available(self.dev.ssh_pending())
            || matches!(self.dev.pending.as_ref().map(|p|&p.action),Some(Action::Launch(p)) if !p.sources(&self.accounts()))
            || self.dev.pending.as_ref().unwrap().started.elapsed() >= Duration::from_secs(85)
        {
            self.dev.cancel();
            return;
        }
        if let Some(rx) = self.dev.pending.as_ref().and_then(|p| p.prepared.as_ref()) {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(r) => r,
                Err(_) => Err(anyhow::anyhow!("cancelled")),
            };
            let action = self.dev.pending.take().unwrap().action;
            let name = match &action {
                Action::Launch(p) => p.name.clone(),
                Action::Sign(s) => s.operation.clone(),
                Action::Read(_) => "cw".into(),
            };
            let success = result
                .and_then(|prepared| {
                    let v = prepared.accounts;
                    let live = self.accounts();
                    ensure!(v.iter().all(|(scope, a)| {
                        live.get(scope)
                            .is_some_and(|b| Arc::ptr_eq(&a.session, &b.session))
                    }));
                    match action {
                        Action::Read(r) => {
                            ensure!(reads && prepared.verified);
                            r.deliver(&v)?;
                        }
                        Action::Launch(p) => {
                            ensure!(
                                p.scope == self.scope() && self.dev.prefs.profiles.contains(&p)
                            );
                            p.validate(&v)?;
                            ensure!(prepared.verified || self.dev.granted(&p));
                            let mut child = p.command(&v)?.spawn()?;
                            std::thread::spawn(move || {
                                let _ = child.wait();
                            });
                            if matches!(self.dev.prefs.seconds, 60 | 600) && prepared.verified {
                                self.dev.grants.push((
                                    p,
                                    Instant::now()
                                        + Duration::from_secs(self.dev.prefs.seconds as u64),
                                ));
                            }
                        }
                        Action::Sign(s) => {
                            ensure!(prepared.verified && self.dev.prefs.ssh);
                            s.sign(&v.get(&self.scope()).context("locked")?.vault)?
                        }
                    }
                    Ok(())
                })
                .is_ok();
            let status = if success {
                tr("已核准")
            } else {
                tr("驗證、同步或程式檢查失敗")
            };
            self.dev.record(&format!("{name} · {status}"));
            self.dev.error = format!("{name} · {status}");
        }
    }
    pub fn present_approval(&self, app: &mut crate::blood::AppControl<'_>) {
        app.open_window(approval::window(), approval::options());
        app.focus_window(approval::window());
    }
    fn approve_dev(&mut self, wake: crate::blood::Waker) {
        if !self.dev_ready() {
            self.dev.cancel();
            return;
        }
        let Some(pending) = self.dev.pending.as_ref() else {
            return;
        };
        let (profile, verify, summary) = match &pending.action {
            Action::Launch(p) => (Some(p.clone()), !self.dev.granted(p), p.name.clone()),
            Action::Sign(s) => (None, true, s.operation.clone()),
            Action::Read(r) => (None, true, r.summary.clone()),
        };
        let owner = self.scope();
        let mut sources = self.accounts();
        sources.retain(|id, _| {
            *id == owner
                || matches!(&pending.action,Action::Read(r) if r.uses(id))
                || profile
                    .as_ref()
                    .is_some_and(|p| p.bindings.iter().any(|b| b.source(p) == id))
        });
        if profile.as_ref().is_some_and(|p| !p.sources(&sources)) {
            self.dev.cancel();
            return;
        }
        let window = hello::owner();
        let (tx, rx) = mpsc::channel();
        self.dev.pending.as_mut().unwrap().prepared = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                if verify {
                    hello::verify(window, &format!("Bloodwarden · {summary}"))?;
                }
                accounts::refresh(&mut sources)?;
                let handle = profile.map(|p| p.prepare(&sources)).transpose()?;
                Ok(Prepared {
                    accounts: sources,
                    _guard: handle,
                    verified: verify,
                })
            })();
            let _ = tx.send(result);
            wake.wake();
        });
    }
}
