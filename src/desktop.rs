//! The tray, CLI and palette share command handling and the current vault's guards.
use super::*;
use crate::{
    lang::{self, tr},
    tray::Tray,
};
use cpui::{AppControl, Window};
use std::sync::mpsc::SyncSender;
#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Show,
    Open(std::path::PathBuf),
    Hide,
    Lock,
    Sync,
    Palette,
    GlobalPalette,
    Generate,
    Status,
    Quit,
}
pub struct Event(pub Command, pub Option<SyncSender<String>>);
#[derive(Default)]
pub struct Desktop {
    pub start: bool,
    pub keys: hotkeys::Bindings,
    pub tray: Option<Tray>,
    rx: Option<Receiver<Event>>,
    wake: Option<cpui::Waker>,
    pub hide_next: bool,
    pub close_to_tray: bool,
}
impl Desktop {
    pub fn init(&mut self) {
        self.start = true;
        if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Cwarden")
        {
            self.keys.load(&k);
            self.close_to_tray = k.get_value::<u32, _>("CloseToTray").unwrap_or(0) == 1;
            lang::set(
                k.get_value::<String, _>("Language")
                    .is_ok_and(|s| s == "en"),
            );
        }
    }
    pub fn persist(&self) -> std::io::Result<()> {
        let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Cwarden")?;
        k.set_value("Language", &if lang::english() { "en" } else { "zh-TW" })?;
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
impl Cwarden {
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
            let result = self.dispatch(cmd, app);
            if let Some(tx) = reply {
                let _ = tx.try_send(result);
            } else if result.starts_with("error") {
                self.error = tr("先儲存或取消目前操作。").into();
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
            }
        }
    }
    fn dispatch(&mut self, cmd: Command, app: &mut AppControl<'_>) -> String {
        match cmd {
            Command::Status => {
                return serde_json::json!({
                    "version":env!("CARGO_PKG_VERSION"),
                    "visible":app.is_window_visible(Window::MAIN),
                    "unlocked":self.connection.is_some(),
                    "tabs":1+self.tabs.len(),
                    "tray":self.desktop.tray.is_some(),
                    "palette":self.palette.is_some(),
                    "hotkeys":self.desktop.keys.active.map(|c|c.map(|k|k.label()).filter(|s|!s.is_empty())),
                    "language":if lang::english(){"en"}else{"zh-TW"}
                })
                .to_string();
            }
            Command::Hide
                if self.desktop.tray.is_some()
                    && self.bridge.request.is_none()
                    && self.signing.is_none() =>
            {
                self.browser.reveal = false;
                self.palette = None;
                self.clipboard.clear(true);
                app.hide_window(Window::MAIN);
            }
            Command::Open(path) => {
                if !self.can_switch()
                    || (self.connection.is_none()
                        && !self.locked
                        && (!self.password.is_empty()
                            || !self.local.path.as_os_str().is_empty()
                            || !self.local.keyfile.as_os_str().is_empty()
                            || self.local.create
                            || self.device_code))
                {
                    return "error: finish the current operation first".into();
                }
                self.new_tab();
                self.palette = None;
                self.tab_list = false;
                self.local = local::Form {
                    path,
                    ..Default::default()
                };
                self.server = 4;
                self.error.clear();
                self.epoch += 1;
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
            }
            Command::Generate => {
                if !self.clipboard.generate() {
                    return "error: clipboard unavailable".into();
                }
            }
            Command::Show | Command::GlobalPalette | Command::Palette => {
                let hidden = !app.is_window_visible(Window::MAIN);
                app.show_window(Window::MAIN);
                app.focus_window(Window::MAIN);
                if cmd != Command::Show {
                    if !self.idle() {
                        return if cmd == Command::GlobalPalette {
                            "ok"
                        } else {
                            "error: busy"
                        }
                        .into();
                    }
                    if cmd == Command::GlobalPalette && self.palette.is_some() {
                        if self.palette.take().is_some_and(|p| p.was_hidden) {
                            app.hide_window(Window::MAIN);
                        }
                        self.epoch += 1;
                    } else {
                        self.open_palette();
                        if let Some(p) = &mut self.palette {
                            p.was_hidden = hidden;
                        }
                    }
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
        let mut en = lang::english();
        let before = self.close_to_tray;
        ui.row().items_center().gap(8).w_fill().children(|ui| {
            ui.text(tr("語言")).font_medium();
            ui.spacer();
            ui.segmented(&mut en).aria_label("Language").children(|g| {
                g.item(false, "繁體中文");
                g.item(true, "English");
            });
        });
        ui.checkbox(&mut self.close_to_tray, tr("關閉視窗時隱藏到系統匣"))
            .disabled(self.tray.is_none());
        ui.text(tr("隱藏視窗時仍會自動鎖定。可從系統匣選單結束程式。"))
            .text_sm()
            .muted()
            .w_fill();
        ui.separator();
        self.keys.settings(ui, self.tray.as_ref());
        if en != lang::english() || before != self.close_to_tray {
            lang::set(en);
            ui.set_locale(if en { Locale::en() } else { Locale::zh_tw() });
            if let Err(e) = self.persist() {
                ui.toast(e.to_string());
            }
            ui.request_repaint();
        }
    }
}
