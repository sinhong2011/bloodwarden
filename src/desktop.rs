//! The tray, CLI and palette share command handling and the current vault's guards.
use super::*;
use crate::blood::{AppControl, Window};
use crate::{
    lang::{self, tr},
    tray::Tray,
};
use std::sync::mpsc::SyncSender;
#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Run(String),
    Show,
    Open(std::path::PathBuf),
    Hide,
    Lock,
    Sync,
    Palette,
    GlobalPalette,
    GlobalFill,
    TrayPanel(i32, i32, Option<autotype::Window>),
    Sleep,
    Generate,
    Status,
    Quit,
}
pub struct Event(pub Command, pub Option<SyncSender<String>>);
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub minutes: u32,
    pub seconds: u32,
    pub sleep: bool,
}
impl Default for Timeouts {
    fn default() -> Self {
        Self {
            minutes: 5,
            seconds: 30,
            sleep: true,
        }
    }
}
impl Timeouts {
    pub fn idle(&self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }
    fn load(k: &winreg::RegKey) -> Self {
        let mut values = Self::default();
        if let Ok(n @ (1 | 2 | 5 | 10 | 15 | 30 | 60)) = k.get_value::<u32, _>("IdleMinutes") {
            values.minutes = n;
        }
        if let Ok(n @ (10 | 15 | 30 | 60 | 90)) = k.get_value::<u32, _>("ClipboardSeconds") {
            values.seconds = n;
        }
        values.sleep = k.get_value::<u32, _>("LockOnSleep").unwrap_or(1) != 0;
        values
    }
}
#[derive(Default)]
pub struct Desktop {
    pub settings_width: Option<u32>,
    // Dracula resolves legacy tags (including zh-TW) before the first tick.
    pub initial_language: Option<String>,
    pub sidebar_width: Option<u32>,
    pub(super) start: bool,
    pub time: Timeouts,
    pub keys: hotkeys::Bindings,
    pub tray: Option<Tray>,
    rx: Option<Receiver<Event>>,
    wake: Option<crate::blood::Waker>,
    pub hide_next: bool,
    pub close_to_tray: bool,
}
impl Desktop {
    pub fn init(&mut self) {
        self.start = true;
        if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Cwarden")
        {
            self.settings_width = k
                .get_value::<u32, _>("SettingsWidth")
                .ok()
                .filter(|v| (200..=280).contains(v));
            self.sidebar_width = k.get_value("SidebarWidth").ok();
            self.keys.load(&k);
            self.time = Timeouts::load(&k);
            self.close_to_tray = k.get_value::<u32, _>("CloseToTray").unwrap_or(0) == 1;
            self.initial_language = k
                .get_value::<String, _>("Language")
                .ok()
                .filter(|s| !s.is_empty() && s.len() <= 128);
        }
    }
    pub fn initialized(&self) -> bool {
        self.start || self.rx.is_some()
    }
    pub fn resize_sidebar(&mut self, width: u32) {
        if self.sidebar_width == Some(width) {
            return;
        }
        self.sidebar_width = Some(width);
        if self.initialized()
            && let Ok((key, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                .create_subkey(r"Software\Cwarden")
        {
            let _ = key.set_value("SidebarWidth", &width);
        }
    }
    pub fn persist(&self) -> std::io::Result<()> {
        let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Cwarden")?;
        k.set_value("Language", &lang::current().tag())?;
        k.set_value("IdleMinutes", &self.time.minutes)?;
        k.set_value("ClipboardSeconds", &self.time.seconds)?;
        k.set_value("LockOnSleep", &u32::from(self.time.sleep))?;
        k.set_value("CloseToTray", &u32::from(self.close_to_tray))
    }
    pub fn defer_close(&mut self) -> bool {
        if self.close_to_tray
            && self.tray.is_some()
            && let Some(w) = &self.wake
        {
            self.hide_next = true;
            w.wake();
            true
        } else {
            false
        }
    }
}
impl Bloodwarden {
    pub fn desktop_events(&mut self, app: &mut AppControl<'_>) {
        let d = &mut self.desktop;
        if std::mem::take(&mut d.start) {
            let (tx, rx) = mpsc::channel();
            d.rx = Some(rx);
            d.wake = Some(app.waker());
            d.tray = Tray::start(tx.clone(), app.waker());
            if let Some(tray) = &d.tray {
                d.keys.start(tray);
            } else {
                self.error = tr("無法啟動系統匣").into();
            }
            if let Err(e) = bridge::control::listen(tx, app.waker()) {
                self.error = e.to_string();
            }
        }
        if std::mem::take(&mut self.desktop.hide_next) {
            self.dispatch(Command::Hide, app);
        }
        while let Some(Event(cmd, reply)) = self.desktop.rx.as_ref().and_then(|r| r.try_recv().ok())
        {
            if !self.dev.controls_enabled()
                && !matches!(cmd, Command::Show)
                && let Some(tx) = &reply
            {
                let _ = tx.try_send("error: command line disabled in Developer settings".into());
                continue;
            }
            let result = self.dispatch(cmd, app);
            if let Some(tx) = reply {
                let _ = tx.try_send(result);
            } else if result.starts_with("error") && result != "error: busy" {
                self.error = tr("先儲存或取消目前操作。").into();
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
            }
        }
    }
    pub(crate) fn status(&self, visible: bool) -> String {
        // Status can arrive just before the periodic lock check runs. Never
        // count an expired connection, or refresh its timer by polling.
        let now = Instant::now();
        let limit = self.desktop.time.idle();
        let remaining = limit.saturating_sub(now.duration_since(self.last));
        let active = self.connection.is_some() && !remaining.is_zero();
        let inactive = self
            .tabs
            .iter()
            .filter(|t| {
                t.connection.is_some() && t.last.is_none_or(|last| now.duration_since(last) < limit)
            })
            .count();
        serde_json::json!({
            "version":env!("CARGO_PKG_VERSION"),
            "pid":std::process::id(),
            "visible":visible,
            "unlocked":active,
            "active_tab":self.index+1,
            "active_state":if active {"unlocked"} else if self.connection.is_some() || self.locked {"locked"} else {"sign_in"},
            "unlocked_tabs":inactive+usize::from(active),
            "auto_lock_seconds":limit.as_secs(),
            "idle_locked":!active && (self.connection.is_some() || (self.locked && self.timed_out)),
            "locks_in_seconds":active.then(|| remaining.as_secs()+u64::from(remaining.subsec_nanos()!=0)),
            "tabs":1+self.tabs.len(),
            "tray":self.desktop.tray.is_some(),
            "palette":self.palette.is_some(),
            "floating":self.floating(),
            "hotkeys":self.desktop.keys.active.map(|c|c.map(|k|k.label()).filter(|s|!s.is_empty())),
            "language":lang::current().tag()
        }).to_string()
    }
    fn dispatch(&mut self, cmd: Command, app: &mut AppControl<'_>) -> String {
        match cmd {
            Command::Run(name) => {
                if !self.request_tool(&name, true) {
                    return "error: unlock the matching vault and enable the profile and cw run"
                        .into();
                }
                self.present_approval(app);
                return "Approval requested in Bloodwarden".into();
            }
            Command::Status => return self.status(app.is_window_visible(Window::MAIN)),
            Command::Hide
                if self.desktop.tray.is_some()
                    && self.bridge.request.is_none()
                    && self.signing.is_none() =>
            {
                self.browser.reveal = false;
                self.dismiss_palette();
                self.clipboard.clear(true);
                app.hide_window(Window::MAIN);
            }
            Command::Open(path) => {
                if !self.open_keepass(path) {
                    return "error: finish the current operation first".into();
                }
                self.palette = None;
                self.tab_list = false;
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
            }
            Command::Generate => {
                if !self.clipboard.generate() {
                    return "error: clipboard unavailable".into();
                }
            }
            Command::Show => {
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
            }
            Command::TrayPanel(x, y, window) => {
                if !self.can_switch() && !self.dev.ssh_pending() && !self.bridge.saving() {
                    app.show_window(Window::MAIN);
                    app.focus_window(Window::MAIN);
                } else if self.floating() {
                    self.palette = None;
                    app.close_window(palette::window());
                } else {
                    self.open_tray(app, (x, y), window);
                }
            }
            Command::GlobalPalette | Command::GlobalFill | Command::Palette => {
                if !self.idle() {
                    return "error: busy".into();
                }
                if cmd != Command::Palette && self.floating() {
                    self.palette = None;
                    app.close_window(palette::window());
                } else {
                    let context = (cmd != Command::Palette)
                        .then(|| self.fill_context())
                        .flatten();
                    self.open_palette();
                    if let Some(p) = &mut self.palette {
                        p.fill_only = cmd == Command::GlobalFill;
                        p.context = context;
                    }
                    app.open_window(palette::window(), palette::options());
                }
            }
            Command::Sleep => {
                if self.desktop.time.sleep {
                    self.lock();
                }
            }
            Command::Lock => self.lock(),
            Command::Sync if self.can_sync() => self.change(Change::Sync),
            Command::Quit if self.can_switch() => {
                self.lock();
                app.quit();
            }
            _ => return "error: command unavailable in the current state".into(),
        }
        "ok".into()
    }
    pub fn can_sync(&self) -> bool {
        self.can_switch()
            && self
                .connection
                .as_ref()
                .is_some_and(|c| c.vault.local || !c.session.offline())
    }
}
impl Desktop {
    pub fn preferences(&mut self, ui: &mut Ui<'_>) {
        let mut language = lang::current();
        let before = self.close_to_tray;
        ui.row().items_center().gap(8).w_fill().children(|ui| {
            ui.text(tr("語言")).font_medium();
            ui.spacer();
            ui.segmented(&mut language)
                .aria_label(tr("語言"))
                .children(|g| {
                    g.item(lang::Language::Hant, "繁體中文");
                    g.item(lang::Language::Hans, "简体中文");
                    g.item(lang::Language::English, "English");
                });
        });
        crate::settings::divider(ui);
        crate::settings::toggle(
            ui,
            &mut self.close_to_tray,
            tr("關閉視窗時隱藏到系統匣"),
            tr("隱藏視窗時仍會自動鎖定。可從系統匣選單結束程式。"),
            self.tray.is_some(),
        );
        if language != lang::current() || before != self.close_to_tray {
            lang::select(language);
            if let Err(e) = self.persist() {
                ui.toast(e.to_string());
            }
            ui.request_repaint();
        }
    }
    pub fn security(&mut self, ui: &mut Ui<'_>, clip: &mut Clip) {
        let old = self.time;
        ui.row().items_center().w_fill().gap(8).children(|ui| {
            ui.text(tr("閒置鎖定")).text_sm();
            ui.spacer();
            let choices = [1, 2, 5, 10, 15, 30, 60]
                .map(|n| (n, lang::localized!("{} 分鐘", "{} min", "{} 分钟", n)));
            ui.select(&mut self.time.minutes, &choices)
                .w(118)
                .aria_label(tr("閒置鎖定"));
        });
        ui.row().items_center().w_fill().gap(8).children(|ui| {
            ui.text(tr("清除剪貼簿")).text_sm();
            ui.spacer();
            let delays =
                [10, 15, 30, 60, 90].map(|n| (n, lang::localized!("{} 秒", "{} sec", "{} 秒", n)));
            ui.select(&mut self.time.seconds, &delays)
                .w(118)
                .aria_label(tr("清除剪貼簿"));
        });
        crate::settings::toggle(
            ui,
            &mut self.time.sleep,
            tr("電腦進入睡眠時鎖定所有保險庫"),
            "",
            self.tray.is_some(),
        );
        if self.time != old {
            if let Err(e) = self.persist() {
                self.time = old;
                ui.toast(e.to_string());
            } else {
                clip.seconds = self.time.seconds;
            }
        }
    }
}
