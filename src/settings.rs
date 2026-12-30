use super::*;
use crate::blood::{IconName as I, Key, Window};
use crate::lang::tr;

fn extension_dir(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    // Packaged builds ship extension/ next to the binary. A local Cargo build
    // runs from target/release even if launched from another working directory.
    let sibling = dir.join("extension");
    if sibling.join("manifest.json").is_file() {
        return Some(sibling);
    }
    let target = dir.parent()?;
    if target.file_name()? != "target" {
        return None;
    }
    let source = target.parent()?.join("extension");
    source.join("manifest.json").is_file().then_some(source)
}

pub fn window() -> Window {
    Window::named("settings")
}
fn title() -> String {
    format!("{} — Bloodwarden", tr("設定"))
}
pub(crate) fn small(ui: &mut Ui<'_>, text: &str) {
    ui.text(text).muted().text_sm().w_fill();
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum Pane {
    #[default]
    General,
    Accounts,
    Security,
    Shortcuts,
    Server,
    Browser,
    Developer,
    Secrets,
    License,
    About,
}
use Pane::*;
const PANES: &[(Pane, &str, I)] = &[
    (General, "一般", I::Settings),
    (Accounts, "帳戶", I::Users),
    (Security, "安全性", I::ShieldCheck),
    (Shortcuts, "快捷鍵", I::Key),
    (Server, "伺服器", I::Server),
    (Browser, "瀏覽器", I::Globe),
    (Developer, "開發者", I::Terminal),
    (Secrets, "Secrets", I::LockKeyhole),
    (License, "授權條款", I::FileText),
    (About, "關於", I::Info),
];
pub fn load_pane() -> Pane {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Cwarden")
        .ok()
        .and_then(|k| k.get_value::<String, _>("SettingsPane").ok())
        .and_then(|name| {
            PANES
                .iter()
                .find(|(p, _, _)| format!("{p:?}") == name)
                .map(|x| x.0)
        })
        .unwrap_or_default()
}
fn line(ui: &mut Ui<'_>, label: &str, value: &str) {
    ui.row().w_fill().gap(10).items_center().children(|ui| {
        ui.text(tr(label)).w_fill().truncate();
        ui.text(value).muted().text_sm();
    });
}
pub(crate) fn group(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.column()
        .w_fill()
        .rounded(15)
        .bg(graphite::panel(t))
        .border(1, graphite::edge(t))
        .px(16)
        .py(13)
        .gap(12)
        .children(body);
}
pub(crate) fn toggle(ui: &mut Ui<'_>, value: &mut bool, label: &str, hint: &str, enabled: bool) {
    let mut theme = ui.theme();
    theme.ring = theme.foreground.alpha(0.28);
    ui.row().w_fill().items_center().gap(16).children(|ui| {
        ui.column().w_fill().gap(3).children(|ui| {
            ui.text(label).w_fill().font_medium();
            if !hint.is_empty() {
                small(ui, hint);
            }
        });
        ui.with_theme(theme, |ui| {
            ui.switch(value, "")
                .aria_label(label)
                .min_h(26)
                .disabled(!enabled);
        });
    });
}
pub(crate) fn divider(ui: &mut Ui<'_>) {
    let edge = ui.theme().border;
    ui.row().h(1).w_fill().bg(edge);
}
pub(crate) fn options() -> Options {
    Options::new(title()).size(820, 640).min_size(680, 460)
}
impl Bloodwarden {
    pub(crate) fn open_settings(&mut self, ui: &mut Ui<'_>) {
        if self.connection.is_none() {
            return;
        }
        ui.open_window(window(), options());
    }
    pub(crate) fn settings_ui(&mut self, ui: &mut Ui<'_>) {
        if ui.shortcut_pressed(Shortcut::command('l')) {
            self.lock();
        }
        if self.connection.is_none()
            || ui.key_pressed(Key::Escape)
            || ui.shortcut_pressed(Shortcut::command('w'))
        {
            self.dev.clear_form();
            ui.close_window();
            return;
        }
        ui.set_title(title());
        let input = ui.input();
        if input.pressed || input.scroll != 0. || input.edited() || !input.keys.is_empty() {
            self.last = Instant::now();
        }
        if self.enrolling.is_some() {
            self.poll(ui);
        }
        if self.settings_tab == Secrets && !self.dev.visible() {
            self.settings_tab = Developer;
        }
        let mut enroll = false;
        let t = ui.theme();

        let mut width = self.desktop.settings_width.unwrap_or(230) as f32;
        let limit = (ui.available_width() - 510.).clamp(200., 280.);
        width = width.min(limit);
        let old = (width, self.settings_tab);
        graphite::split(
            self,
            ui,
            &mut width,
            200,
            limit,
            |app, ui| {
                ui.with_theme(t.with_radius(12), |ui| {
                    ui.scroll().fill().p(12).gap(3).children(|ui| {
                        for &(pane, label, icon) in PANES {
                            if pane == Secrets && !app.dev.visible() {
                                continue;
                            }
                            ui.sidebar_item(&mut app.settings_tab, pane, tr(label))
                                .icon(icon)
                                .response();
                        }
                    });
                });
            },
            |app, ui| {
                let pane = app.settings_tab;
                ui.column().pane(pane).fill().p(18).gap(16).children(|ui| {
                    ui.heading(tr(PANES.iter().find(|x| x.0 == pane).unwrap().1));
                    ui.key(pane, |ui| {
                        ui.scroll().fill().gap(12).pr(12).children(|ui| {
                            if !app.error.is_empty() {
                                ui.text(tr(&app.error)).text_color(t.danger).w_fill();
                            }
                            app.pane_body(ui, pane, &mut enroll);
                        });
                    });
                });
            },
        );
        if self.desktop.initialized()
            && old != (width, self.settings_tab)
            && let Ok((k, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                .create_subkey(r"Software\Cwarden")
        {
            if old.0 != width {
                self.desktop.settings_width = Some(width.round() as u32);
                let _ = k.set_value("SettingsWidth", &self.desktop.settings_width.unwrap());
            }
            let _ = k.set_value("SettingsPane", &format!("{:?}", self.settings_tab));
        }
        if enroll {
            self.enroll();
            ui.request_repaint();
        }
    }

    fn pane_body(&mut self, ui: &mut Ui<'_>, pane: Pane, enroll: &mut bool) {
        let t = ui.theme();
        let Some(c) = self.connection.as_ref() else {
            return;
        };
        let local = c.vault.local;
        let offline = c.session.offline();

        match pane {
            General => {
                ui.text(tr("桌面行為")).font_semibold();
                group(ui, |ui| self.desktop.preferences(ui));
                ui.text(tr("目前的保險庫")).font_semibold();
                group(ui, |ui| {
                    let (name, summary) = self.account_identity(self.index);
                    ui.text(name).font_medium().w_fill().truncate();
                    small(ui, &summary);
                    if ui.button(tr("帳戶")).icon(I::Users).ghost().clicked() {
                        self.settings_tab = Accounts;
                    }
                });
            }
            Accounts => {
                for i in 0..=self.tabs.len() {
                    let (name, summary) = self.account_identity(i);
                    ui.key(i, |ui| {
                        group(ui, |ui| {
                            ui.row().w_fill().gap(12).items_center().children(|ui| {
                                ui.column().w_fill().gap(3).children(|ui| {
                                    ui.text(name).font_semibold().w_fill().truncate();
                                    small(ui, &summary);
                                });
                                if i == self.index {
                                    ui.icon(I::Check);
                                } else if ui
                                    .button(tr("切換"))
                                    .disabled(!self.can_switch())
                                    .clicked()
                                {
                                    self.switch(i);
                                }
                            });
                        })
                    });
                }
            }
            Security => {
                ui.text(tr("保險庫鎖定")).font_semibold();
                group(ui, |ui| self.desktop.security(ui, &mut self.clipboard));
                group(ui, |ui| {
                    ui.heading("Windows Hello");
                    ui.text(tr("啟用後，鎖定時可用 Windows 的臉部、指紋或 PIN 驗證，重新開啟保險庫。關閉程式或登入過期後，請重新輸入主密碼。")).w_fill().muted();
                    if self.ticket.is_some() {
                        if ui.button(tr("停用 Windows Hello")).outline().clicked() {
                            self.ticket = None;
                        }
                    } else if ui
                        .button(tr("啟用 Windows Hello"))
                        .icon(I::ShieldCheck)
                        .primary()
                        .disabled(!self.idle() || (offline && !local))
                        .clicked()
                    {
                        *enroll = true;
                    }
                    if offline && !local {
                        small(ui, tr("請先連線登入以啟用此功能"));
                    }
                });
            }
            Shortcuts => {
                group(ui, |ui| {
                    self.desktop.keys.settings(ui, self.desktop.tray.as_ref())
                });
                ui.text(tr("視窗快捷鍵")).font_semibold();
                group(ui, |ui| {
                    for (name, key) in [
                        ("命令面板", "Ctrl+K"),
                        ("設定", "Ctrl+,"),
                        ("鎖定全部保險庫", "Ctrl+L"),
                        ("關閉設定", "Ctrl+W"),
                    ] {
                        line(ui, name, key);
                    }
                });
            }
            Server => {
                let (name, summary) = self.account_identity(self.index);
                group(ui, |ui| {
                    ui.text(name).font_semibold().w_fill().truncate();
                    small(ui, &summary);
                    if let Some(c) = &self.connection {
                        ui.text(c.session.label()).w_fill();
                        if let Some(e) = &c.sync.error {
                            ui.text(e).text_color(t.warning).w_fill();
                        }
                    }
                    if ui
                        .button(tr("立即同步"))
                        .disabled(!self.can_sync())
                        .clicked()
                    {
                        self.change(Change::Sync);
                    }
                });
                if !local {
                    ui.text(tr("同步設定")).font_semibold();
                    group(ui, |ui| {
                        toggle(
                            ui,
                            &mut self.auto_sync,
                            tr("自動同步已解鎖的線上保險庫（本次執行）"),
                            tr("每 30 秒檢查一次。編輯期間與鎖定後暫停。"),
                            true,
                        );
                    });
                }
            }
            Browser => group(ui, |ui| {
                ui.heading(tr("瀏覽器自動填入與通行金鑰"));
                ui.text(tr(
                    "先載入擴充套件，再從 HTTPS 網站的右鍵選單啟用需要的功能。",
                ))
                .muted()
                .w_fill();
                ui.text(tr("欄位填入與儲存提示")).font_semibold();
                ui.text(tr("允許此網站後，點欄位右側的鑰匙或按 Alt + ↓。送出表單後可在桌面確認儲存或更新密碼。")).w_fill().text_sm();
                ui.text(tr("通行金鑰")).font_semibold();
                ui.text(tr("選擇「本頁使用 Bloodwarden 通行金鑰」，再點網站的建立或登入按鈕。每次都需要 Windows Hello。")).text_sm().w_fill();
                ui.text(tr("在 Chrome 或 Edge 擴充功能頁開啟開發人員模式，載入下方資料夾。只想填入一次時，可直接點工具列的 Bloodwarden。")).muted().w_fill();
                if let Ok(exe) = std::env::current_exe()
                    && let Some(dir) = exe.parent()
                {
                    if let Some(path) = extension_dir(dir) {
                        ui.text(path.to_string_lossy()).text_sm().w_fill();
                    } else {
                        ui.text(crate::lang::localized!(
                            "找不到瀏覽器擴充套件。請將 extension 資料夾放在 Bloodwarden.exe 旁。",
                            "Browser extension missing. Place the extension folder beside Bloodwarden.exe.", "找不到浏览器扩充套件。请将 extension 文件夹放在 Bloodwarden.exe 旁。"
                        )).text_sm().w_fill().text_color(t.warning);
                    }
                }
                if ui
                    .button(if self.bridge.enabled {
                        tr("停用瀏覽器連線")
                    } else {
                        tr("啟用 Chrome 與 Edge 連線")
                    })
                    .outline()
                    .clicked()
                {
                    if let Err(e) = bridge::configure(!self.bridge.enabled)
                        .and_then(|_| self.bridge.start(ui.waker()))
                    {
                        self.error = e.to_string();
                    } else {
                        ui.toast(tr("已更新瀏覽器設定")).success();
                    }
                }
            }),
            Secrets => self.secrets_ui(ui),
            Developer => {
                self.developer_ui(ui);
                ui.text(tr("桌面指令")).font_semibold();
                group(ui, |ui| {
                    for (label, cmd) in [
                        ("目前的保險庫", "cw status"),
                        ("命令面板", "cw palette"),
                        ("立即同步", "cw sync"),
                        ("鎖定全部保險庫", "cw lock"),
                    ] {
                        line(ui, label, cmd);
                    }
                });
            }
            License => group(ui, |ui| {
                ui.text("Bloodwarden  ·  GNU GPL v3").font_semibold();
                for block in include_str!("../LICENSE").split("\n\n") {
                    ui.text(block.trim()).text_sm().w_fill();
                }
            }),
            About => group(ui, |ui| {
                ui.brand(52);
                ui.heading(concat!("Bloodwarden  ", env!("CARGO_PKG_VERSION")));
                small(ui, "Windows x64  ·  Rust / Blood");
                if ui.button(tr("來源程式碼")).outline().clicked() {
                    review::open_guide(
                        &reqwest::Url::parse("https://github.com/sinhong2011/bloodwarden").unwrap(),
                    );
                }
            }),
        }
    }
}
