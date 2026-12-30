use super::*;
use crate::blood::FileDialog;
use settings::{Pane, group, small};
pub(super) fn l(zh: &'static str, en: &'static str) -> &'static str {
    if lang::current() == lang::Language::English {
        en
    } else {
        lang::tr(zh)
    }
}
fn input(ui: &mut Ui<'_>, title: &str, value: &mut String) {
    ui.text(title).text_sm().muted();
    ui.text_input(value).aria_label(title).w_fill();
}
fn dialog(ui: &mut Ui<'_>, title: &str, value: &mut String, id: &'static str, exe: bool) {
    ui.text(title).text_sm().muted();
    ui.row().items_center().gap(6).w_fill().children(|ui| {
        ui.text_input(value).aria_label(title).w_fill();
        if ui.button(l("選擇…", "Choose…")).outline().clicked() {
            ui.show_file_dialog(
                id,
                if exe {
                    FileDialog::open_file().filter("Windows", &["exe"])
                } else {
                    FileDialog::open_folder()
                },
            );
        }
        if let Some(p) = ui.file_dialog_result(id).and_then(|s| s.first()) {
            *value = p.to_string_lossy().into_owned();
        }
    });
}
pub(crate) fn key_item(service: &str, variable: &str, key: String) -> Item {
    Item {
        kind: 2,
        name: service.trim().into(),
        additions: vec![
            ("api-key".into(), key, true),
            ("service".into(), service.trim().into(), false),
            ("environment-variable".into(), variable.into(), false),
        ],
        ..Default::default()
    }
}
impl Bloodwarden {
    pub(crate) fn developer_ui(&mut self, ui: &mut Ui<'_>) {
        let mut prefs = self.dev.prefs.clone();
        if self.dev.broken {
            small(ui, tr("無法讀取本機設定"));
            return;
        }
        if !self.dev.error.is_empty() {
            small(ui, &self.dev.error);
        }
        use settings::{divider, toggle};
        group(ui, |ui| {
            toggle(
                ui,
                &mut prefs.show,
                l("顯示 Secrets", "Show Secrets"),
                l(
                    "隱藏此頁會保留金鑰與啟動設定。",
                    "Hiding this page keeps your keys and launch profiles.",
                ),
                true,
            );
            if prefs.show
                && ui
                    .button(l("開啟設定指南", "Start setup guide"))
                    .small()
                    .ghost()
                    .icon(crate::blood::IconName::ChevronRight)
                    .clicked()
            {
                self.settings_tab = Pane::Secrets;
            }
        });
        ui.text(l("命令列", "Command line")).font_semibold();
        group(ui, |ui| {
            let mut controls = !prefs.disable_control;
            toggle(
                ui,
                &mut controls,
                l("接受 cw 桌面指令", "Allow cw desktop commands"),
                "",
                true,
            );
            prefs.disable_control = !controls;
            divider(ui);
            toggle(
                ui,
                &mut prefs.reads,
                l("允許 cw list、get 和 code", "Allow cw list, get and code"),
                l(
                    "每次讀取都須 Windows Hello 核准。終端機會收到明文。",
                    "Windows Hello is required for each read. Output is plain text.",
                ),
                controls,
            );
            divider(ui);
            toggle(
                ui,
                &mut prefs.cli,
                l("接受 cw run 啟動請求", "Allow cw run requests"),
                "",
                controls,
            );
            divider(ui);
            ui.column().w_fill().gap(5).children(|ui|{
                ui.row().items_center().w_fill().gap(8).children(|ui|{
                    ui.text(l("每個工具的 Hello 驗證","Windows Hello per tool")).w_fill().font_medium();
                    ui.segmented(&mut prefs.seconds).small().aria_label("Windows Hello").children(|g|{
                        g.item(0,l("每次","Always"));
                        g.item(60,l("1 分鐘","1 min"));
                        g.item(600,l("10 分鐘","10 min"));
                    });
                });
                small(ui,l("啟動前仍須確認。鎖定、切換帳戶或改動設定後須重新驗證。","Confirm every launch. Locking, switching accounts or changing settings resets approval."));
            });
        });
        ui.text(l("終端機", "Terminal")).font_semibold();
        group(ui, |ui| {
            if let Ok(path) = std::env::current_exe()
                && let Some(dir) = path.parent()
            {
                let helper = dir.join("cw.exe");
                if cfg!(test) || helper.is_file() {
                    let installed = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                        .open_subkey("Software\\Cwarden")
                        .and_then(|k| k.get_value::<String, _>("TerminalPath"))
                        .ok()
                        .is_some_and(|s| s.eq_ignore_ascii_case(&dir.to_string_lossy()));
                    let mut clicked = false;
                    ui.row().w_fill().gap(10).items_center().children(|ui| {
                        ui.column().w_fill().gap(3).children(|ui| {
                            ui.text(l("使用者 PATH", "User PATH")).font_medium();
                            ui.text(if installed {
                                l("已安裝 cw", "cw installed")
                            } else {
                                l("在新終端機中使用 cw", "Run cw in new terminals")
                            })
                            .muted()
                            .text_sm()
                            .tooltip(helper.display().to_string());
                        });
                        let label = if installed {
                            l("移除", "Remove")
                        } else {
                            l("安裝 cw", "Install cw")
                        };
                        clicked = ui.button(label).small().w(108).clicked();
                    });
                    if clicked {
                        use std::os::windows::process::CommandExt;
                        let command = if installed { "uninstall" } else { "install" };
                        self.dev.error = match std::process::Command::new(&helper)
                            .arg(command)
                            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
                            .output()
                        {
                            Ok(r) if r.status.success() => {
                                l("請重新開啟終端機。", "Reopen your terminal.").into()
                            }
                            Ok(r) => String::from_utf8_lossy(&r.stderr).trim().to_owned(),
                            Err(e) => e.to_string(),
                        };
                    }
                    divider(ui);
                    ui.row().w_fill().gap(10).items_center().children(|ui| {
                        ui.column().w_fill().gap(3).children(|ui| {
                            ui.text("PowerShell").font_medium();
                            small(
                                ui,
                                l(
                                    "只在目前工作階段使用別名",
                                    "Alias for the current session only",
                                ),
                            );
                        });
                        if ui
                            .button(l("複製設定", "Copy setup"))
                            .small()
                            .w(108)
                            .icon(crate::blood::IconName::Copy)
                            .clicked()
                        {
                            self.clipboard.copy(
                                ui,
                                &format!(
                                    "Set-Alias -Name cw -Value '{}' -Scope Global",
                                    helper.display().to_string().replace('\'', "''")
                                ),
                            );
                        }
                    });
                } else {
                    small(
                        ui,
                        l(
                            "請將 cw.exe 放在 Bloodwarden.exe 旁。",
                            "Place cw.exe beside Bloodwarden.exe.",
                        ),
                    );
                }
            }
        });
        ui.text("SSH agent").font_semibold();
        group(ui, |ui| {
            toggle(
                ui,
                &mut prefs.ssh,
                l(
                    "使用 Bloodwarden 作為 SSH 代理",
                    "Use Bloodwarden as SSH agent",
                ),
                l(
                    "使用目前保險庫的 Ed25519 和 RSA 金鑰。每次簽署都須 Windows Hello。",
                    "Use Ed25519 and RSA keys from this vault. Each signature requires Windows Hello.",
                ),
                true,
            );
            if self.dev.agent_error {
                small(
                    ui,
                    l(
                        "無法啟動代理，請確認其他執行個體已關閉。",
                        "Agent unavailable. Check for another instance.",
                    ),
                );
            }
            small(ui, agent::PIPE);
            ui.row().gap(8).children(|ui| {
                if ui
                    .button(l("複製 SSH 設定", "Copy SSH config"))
                    .outline()
                    .clicked()
                {
                    self.clipboard
                        .copy(ui, "Host *\n  IdentityAgent //./pipe/Bloodwarden.SSH");
                }
                if ui
                    .button(l("複製 PowerShell 指令", "Copy PowerShell"))
                    .outline()
                    .clicked()
                {
                    self.clipboard
                        .copy(ui, &format!("$env:SSH_AUTH_SOCK = '{}'", agent::PIPE));
                }
            });
        });
        toggle(
            ui,
            &mut prefs.indicator,
            l(
                "在主視窗顯示臨時授權狀態",
                "Show active access in the main window",
            ),
            "",
            true,
        );
        if prefs != self.dev.prefs {
            let hide = !prefs.show;
            if self.dev.save(prefs).is_err() {
                self.dev.error = tr("無法儲存本機設定").into();
            } else {
                self.dev.agent_error = false;
                self.dev.terminal_error = false;
                ui.waker().wake();
                if hide {
                    self.dev.clear_form();
                }
                ui.request_repaint();
            }
        }
        ui.text(l("應用程式存取權", "App access")).font_semibold();
        group(ui, |ui| {
            if self.dev.grants.is_empty() {
                small(ui, l("沒有臨時授權", "No temporary access"));
            }
            self.dev.grants.retain(|(p, end)| {
                let mut keep = true;
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(format!(
                        "{} · {} s",
                        p.name,
                        end.saturating_duration_since(Instant::now()).as_secs()
                    ))
                    .w_fill()
                    .truncate();
                    keep = !ui
                        .button(l("撤銷臨時授權", "Revoke access"))
                        .outline()
                        .clicked();
                });
                ui.request_repaint_after(Duration::from_secs(1));
                keep
            });
            small(
                ui,
                l(
                    "撤銷會要求下次重新驗證，不會終止已啟動的程式。",
                    "Revocation requires a new verification. Running tools are unaffected.",
                ),
            );
            for event in &self.dev.history {
                small(ui, event);
            }
            if !self.dev.history.is_empty()
                && ui.button(l("清除紀錄", "Clear history")).ghost().clicked()
            {
                self.dev.history.clear();
            }
        });
    }
    pub(crate) fn secrets_ui(&mut self, ui: &mut Ui<'_>) {
        if !self.dev.error.is_empty() {
            small(ui, &self.dev.error);
        }
        let scope = self.scope();
        let c = self.connection.as_ref().unwrap();
        let v = c.vault.clone();
        let writable = !c.session.offline() && self.can_switch() && !self.watch.stale;
        if self.import_ui(ui, writable) {
            return;
        }
        if let Some(id) = self.dev.rotate {
            let Some(item) = v.get(id).filter(|i| i.api_key_index().is_ok()) else {
                self.dev.clear_form();
                return;
            };
            group(ui, |ui| {
                ui.text(&item.name).font_semibold();
                small(
                    ui,
                    l(
                        "請先向服務商取得新金鑰。儲存後使用此項目的工具會在下次啟動時讀取新值。",
                        "Create a new key with the provider first. Bound tools will use the replacement on their next launch.",
                    ),
                );
                ui.text_input(&mut self.dev.key)
                    .password()
                    .revealable()
                    .aria_label("API key")
                    .w_fill();
                ui.row().gap(8).children(|ui| {
                    if ui.button(tr("取消")).ghost().clicked() {
                        self.dev.clear_form();
                    }
                    if ui
                        .button(l("更新金鑰", "Update key"))
                        .primary()
                        .disabled(!writable || self.dev.key.trim().is_empty())
                        .clicked()
                    {
                        let mut next = item.clone();
                        next.api_key_update = Some(std::mem::take(&mut self.dev.key));
                        self.dev.clear_form();
                        self.dev.grants.clear();
                        self.change(Change::Save(Box::new(next)));
                    }
                });
            });
            return;
        }
        if self.dev.create {
            group(ui, |ui| {
                ui.text(l("新增 API 金鑰", "New API key")).font_semibold();
                let old = self.dev.service.clone();
                input(ui, l("服務名稱", "Service"), &mut self.dev.service);
                if self.dev.service != old
                    && matches!(
                        self.dev.variable.as_str(),
                        "API_KEY" | "OPENAI_API_KEY" | "ANTHROPIC_API_KEY"
                    )
                {
                    self.dev.variable = match self.dev.service.trim().to_ascii_lowercase().as_str()
                    {
                        "openai" => "OPENAI_API_KEY",
                        "anthropic" => "ANTHROPIC_API_KEY",
                        _ => "API_KEY",
                    }
                    .into();
                }
                input(
                    ui,
                    l("環境變數", "Environment variable"),
                    &mut self.dev.variable,
                );
                ui.text_input(&mut self.dev.key)
                    .password()
                    .revealable()
                    .placeholder("API key")
                    .aria_label("API key")
                    .w_fill();
                small(
                    ui,
                    l(
                        "存成目前保險庫的安全筆記，金鑰放在隱藏欄位 api-key。",
                        "Saved in this vault as a secure note with a hidden api-key field.",
                    ),
                );
                ui.row().gap(8).children(|ui| {
                    if ui.button(tr("取消")).ghost().clicked() {
                        self.dev.clear_form();
                    }
                    if ui
                        .button(tr("儲存"))
                        .primary()
                        .disabled(
                            !writable
                                || self.dev.key.trim().is_empty()
                                || self.dev.service.trim().is_empty()
                                || !profile::variable(&self.dev.variable),
                        )
                        .clicked()
                    {
                        let item = key_item(
                            &self.dev.service,
                            &self.dev.variable,
                            std::mem::take(&mut *self.dev.key),
                        );
                        self.dev.clear_form();
                        self.change(Change::Save(Box::new(item)));
                        ui.request_repaint();
                    }
                });
            });
            return;
        }
        if let Some(mut p) = self.dev.draft.take() {
            let existing = self
                .dev
                .prefs
                .profiles
                .iter()
                .any(|x| x.scope == scope && x.name == p.name);
            let mut done = false;
            let accounts = self.accounts();
            editor(ui, &mut p, &accounts, self.dev.remove.is_some());
            ui.row().gap(8).children(|ui| {
                if ui.button(tr("取消")).ghost().clicked() {
                    done = true
                }
                if ui.button(tr("儲存")).primary().clicked() {
                    let result = (|| -> Result<()> {
                        ensure!(self.dev.remove.is_some() || !existing, "捷徑名稱已使用");
                        p.validate(&accounts)?;
                        p.digest = p.capture().map_err(|_| anyhow::anyhow!("程式檔案無效"))?.1;
                        let mut prefs = self.dev.prefs.clone();
                        prefs
                            .profiles
                            .retain(|x| x.scope != scope || x.name != p.name);
                        prefs.profiles.push(p.clone());
                        self.dev
                            .save(prefs)
                            .map_err(|_| anyhow::anyhow!("無法儲存本機設定"))
                    })();
                    match result {
                        Ok(()) => done = true,
                        Err(e) => self.dev.error = tr(&e.to_string()).into(),
                    }
                }
            });
            if done {
                self.dev.clear_form();
                self.dev.error.clear();
            } else {
                self.dev.draft = Some(p);
            }
            return;
        }
        group(ui, |ui| {
            ui.text(l("本機工具設定", "Local tool setup"))
                .font_semibold();
            small(
                ui,
                l(
                    "1   新增 API 金鑰，或使用既有登入密碼和隱藏欄位。",
                    "1   Save an API key or use an existing password or hidden field.",
                ),
            );
            small(
                ui,
                l(
                    "2   選擇程式、工作目錄及環境變數。",
                    "2   Choose a program, working directory and environment variables.",
                ),
            );
            small(
                ui,
                l(
                    "3   啟用並儲存設定，在此啟動或從終端機提出請求。",
                    "3   Enable and save the profile. Launch here or request it from your terminal.",
                ),
            );
            ui.row().gap(8).children(|ui| {
                if ui
                    .button(l("新增 API 金鑰", "New API key"))
                    .disabled(!writable)
                    .outline()
                    .clicked()
                {
                    self.dev.create = true;
                    self.dev.variable = "API_KEY".into();
                }
                if ui.button(l("新增工具", "New tool")).primary().clicked() {
                    self.dev.draft = Some(Profile {
                        scope: scope.clone(),
                        bindings: vec![Binding {
                            variable: "API_KEY".into(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    });
                    self.dev.remove = None;
                }
                if ui
                    .button(l("終端機設定", "Terminal setup"))
                    .ghost()
                    .clicked()
                {
                    self.settings_tab = Pane::Developer;
                }
            });
        });
        ui.row().gap(8).items_center().children(|ui| {
            if ui
                .button(l("匯入 .env…", "Import .env…"))
                .disabled(!writable)
                .outline()
                .clicked()
            {
                ui.show_file_dialog("dotenv", FileDialog::open_file());
            }
            if ui
                .button(l("自動偵測工具", "Detect tools"))
                .outline()
                .clicked()
            {
                self.dev.detected = Some(detect::discover());
            }
        });
        if self.dev.detected.is_some() {
            ui.row().w_fill().items_center().children(|ui| {
                ui.text(l("已偵測的工具", "Detected tools"))
                    .font_semibold()
                    .w_fill();
                if ui.button(l("收起", "Hide")).ghost().clicked() {
                    self.dev.detected = None;
                }
            });
            if let Some(tools) = &self.dev.detected {
                if tools.is_empty() {
                    small(
                        ui,
                        l(
                            "未找到支援的工具，可手動新增。",
                            "No supported tools found. Add a program manually.",
                        ),
                    );
                }
                for tool in tools {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.column().w_fill().gap(3).children(|ui| {
                            ui.text(tool.title).font_medium();
                            ui.text(&tool.profile.exe)
                                .text_sm()
                                .muted()
                                .w_fill()
                                .truncate()
                                .tooltip(&tool.profile.exe);
                        });
                        if ui.button(l("設定工具", "Set up")).outline().clicked() {
                            let mut p = tool.profile.clone();
                            p.scope = scope.clone();
                            p.directory = std::env::var("USERPROFILE").unwrap_or_default();
                            self.dev.remove = None;
                            self.dev.draft = Some(p);
                        }
                    });
                }
            }
        }
        for i in v.items.iter().filter(|i| {
            i.kind == 2
                && profile::fields(i)
                    .iter()
                    .any(|x| x.as_deref() == Some("api-key"))
        }) {
            ui.row().items_center().w_fill().children(|ui| {
                ui.text(&i.name).truncate().w_fill();
                if ui
                    .button(l("更新金鑰", "Update key"))
                    .ghost()
                    .disabled(!writable || i.api_key_index().is_err())
                    .clicked()
                {
                    self.dev.rotate = Some(i.id);
                }
                if ui
                    .button(l("在保險庫開啟", "Open in vault"))
                    .ghost()
                    .disabled(!self.can_switch())
                    .clicked()
                {
                    self.browser.navigate(Page::All);
                    self.browser.select(Some(i.id));
                    ui.close_window();
                }
            });
        }
        for p in self
            .dev
            .prefs
            .profiles
            .clone()
            .into_iter()
            .filter(|p| p.scope == scope)
        {
            ui.key(&p.name, |ui| {
                group(ui, |ui| {
                    ui.text(&p.name).font_semibold();
                    small(ui, &p.exe);
                    let cmd = format!("cw run --profile {}", p.name);
                    small(ui, &cmd);
                    ui.row().gap(6).children(|ui| {
                        if self.dev.remove.as_ref() == Some(&p.name) {
                            if ui.button(tr("取消")).ghost().clicked() {
                                self.dev.remove = None;
                            }
                            if ui
                                .button(l("確認移除設定", "Remove profile"))
                                .outline()
                                .clicked()
                            {
                                let mut next = self.dev.prefs.clone();
                                next.profiles.retain(|x| x != &p);
                                if self.dev.save(next).is_err() {
                                    self.dev.error = tr("無法儲存本機設定").into();
                                }
                                self.dev.remove = None;
                            }
                        } else {
                            if ui
                                .button(l("啟動", "Launch"))
                                .disabled(!p.enabled || !self.dev_ready() || self.dev.busy())
                                .clicked()
                            {
                                if self.request_tool(&p.name, false) {
                                    ui.open_window(approval::window(), approval::options());
                                } else {
                                    self.dev.error = tr("金鑰欄位無法使用").into();
                                }
                            }
                            if ui.button(tr("編輯")).outline().clicked() {
                                self.dev.draft = Some(p.clone());
                                self.dev.remove = Some(p.name.clone());
                            }
                            if ui.button(l("複製指令", "Copy command")).ghost().clicked() {
                                self.clipboard.copy(ui, &cmd);
                            }
                            if ui.button(tr("移除")).ghost().clicked() {
                                self.dev.remove = Some(p.name.clone());
                            }
                        }
                    });
                })
            });
        }
    }
}

fn editor(ui: &mut Ui<'_>, p: &mut Profile, accounts: &Accounts, existing: bool) {
    group(ui, |ui| {
        if existing {
            ui.text(&p.name).font_semibold();
        } else {
            input(ui, l("捷徑名稱", "Command shortcut"), &mut p.name);
        }
        ui.checkbox(&mut p.enabled, l("啟用本機啟動", "Enable local launches"));
        ui.checkbox(
            &mut p.console,
            l(
                "在新主控台開啟命令列工具",
                "Open command-line tools in a new console",
            ),
        );
        dialog(ui, l("執行檔", "Executable"), &mut p.exe, "exe", true);
        if p.directory.is_empty()
            && let Some(path) = std::path::Path::new(&p.exe).parent()
        {
            p.directory = path.to_string_lossy().into_owned();
        }
        dialog(
            ui,
            l("工作目錄", "Working directory"),
            &mut p.directory,
            "dir",
            false,
        );
        small(
            ui,
            l(
                "每列一個參數。請勿填入金鑰或加入 shell 引號。",
                "One argument per row. Do not enter secrets or shell quotes.",
            ),
        );
        let mut drop = None;
        for (j, arg) in p.arguments.iter_mut().enumerate() {
            ui.key(j, |ui| {
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text_input(arg)
                        .w_fill()
                        .aria_label(format!("Argument {}", j + 1));
                    if ui.button(tr("移除")).ghost().clicked() {
                        drop = Some(j);
                    }
                })
            });
        }
        if let Some(j) = drop {
            p.arguments.remove(j);
        }
        if ui
            .button(l("新增參數", "Add argument"))
            .disabled(p.arguments.len() >= 128)
            .outline()
            .clicked()
        {
            p.arguments.push(String::new());
        }
    });
    let account_choices: Vec<_> = accounts
        .iter()
        .map(|(id, s)| {
            (
                if id == &p.scope {
                    String::new()
                } else {
                    id.clone()
                },
                s.label.clone(),
            )
        })
        .collect();
    let mut drop = None;
    let multiple = p.bindings.len() > 1;
    for (j, b) in p.bindings.iter_mut().enumerate() {
        ui.key(("binding", j), |ui| {
            group(ui, |ui| {
                let before = b.account.clone();
                ui.select(&mut b.account, &account_choices)
                    .aria_label(l("來源帳戶", "Source account"))
                    .w_fill();
                if b.account != before {
                    b.item.clear();
                    b.hidden = None;
                }
                let Some(source) = accounts.get(if b.account.is_empty() {
                    &p.scope
                } else {
                    &b.account
                }) else {
                    small(
                        ui,
                        l(
                            "請解鎖來源帳戶或重新選擇。",
                            "Unlock the source account or choose another.",
                        ),
                    );
                    if multiple && ui.button(tr("移除")).ghost().clicked() {
                        drop = Some(j);
                    }
                    return;
                };
                let v = &source.vault;
                let mut choices: Vec<_> = v
                    .items
                    .iter()
                    .filter(|i| !profile::fields(i).is_empty())
                    .map(|i| {
                        (
                            i.id.to_string(),
                            format!("{}  ·  {}", i.name, &i.id.to_string()[..8]),
                        )
                    })
                    .collect();
                choices.sort_by(|a, b| a.1.cmp(&b.1));
                choices.insert(
                    0,
                    (
                        String::new(),
                        l("選擇保險庫項目", "Choose a vault item").into(),
                    ),
                );

                let old = b.item.clone();
                ui.select(&mut b.item, &choices)
                    .aria_label(l("保險庫項目", "Vault item"))
                    .w_fill();
                if let Some(i) = b.item.parse().ok().and_then(|id| v.get(id)) {
                    let fields: Vec<_> = profile::fields(i)
                        .into_iter()
                        .map(|k| {
                            let label = k.clone().unwrap_or_else(|| tr("密碼").into());
                            (k, label)
                        })
                        .collect();
                    if old != b.item {
                        b.hidden = fields.first().and_then(|f| f.0.clone());
                        if let Some((_, var, _)) = i.custom.iter().find(|(k, v, h)| {
                            !h && k == "environment-variable" && profile::variable(v)
                        }) {
                            b.variable = var.clone();
                        }
                    }
                    if !fields.is_empty() {
                        ui.select(&mut b.hidden, &fields)
                            .aria_label(l("欄位", "Field"))
                            .w_fill();
                    }
                }
                if !b.item.is_empty() && b.value(v).is_none() {
                    small(ui, tr("金鑰欄位無法使用"));
                }
                input(ui, l("環境變數", "Environment variable"), &mut b.variable);
                if multiple && ui.button(tr("移除")).ghost().clicked() {
                    drop = Some(j);
                }
            })
        });
    }
    if let Some(j) = drop {
        p.bindings.remove(j);
    }
    if ui
        .button(l("新增金鑰綁定", "Add binding"))
        .outline()
        .disabled(p.bindings.len() >= 16)
        .clicked()
    {
        p.bindings.push(Default::default());
    }
}
impl Bloodwarden {
    fn import_ui(&mut self, ui: &mut Ui<'_>, writable: bool) -> bool {
        if let Some(path) = ui.file_dialog_result("dotenv").and_then(|p| p.first()) {
            self.dev.error.clear();
            match env::read(path) {
                Ok(rows) => self.dev.import = Some(rows),
                Err(_) => self.dev.error = l(
                    "無法讀取 .env。請檢查 UTF-8 格式、重複變數和引號，最多 256 行設定及 256 KiB。",
                    "Check UTF-8, duplicate names and quotes. Limit 256 assignments and 256 KiB.",
                )
                .into(),
            }
            ui.request_repaint();
        }
        let Some(rows) = self.dev.import.as_mut() else {
            return false;
        };
        ui.text(l("匯入 .env", "Import .env")).font_semibold();
        small(
            ui,
            l(
                "每個選取的變數會新增一則安全筆記。原始檔案與既有項目會保留。",
                "Each selected variable creates a new secure note. Existing items and the source file stay unchanged.",
            ),
        );
        small(
            ui,
            l(
                "無法選取的列含有非金鑰名稱、空值、參照、過大或不支援的內容。",
                "Disabled rows contain unsupported names or values, empty values, references or oversized entries.",
            ),
        );
        group(ui, |ui| {
            for entry in rows.iter_mut() {
                let disabled = !entry.available();
                ui.checkbox(&mut entry.selected, &entry.name)
                    .disabled(disabled);
            }
        });
        let selection = env::selection(rows);
        if let Some(n) = selection {
            small(
                ui,
                &lang::localized!("已選 {} 項", "{} selected", "已选 {} 项", n),
            );
        } else {
            small(
                ui,
                l(
                    "請選 1 至 16 項，合計不超過 32 KiB。",
                    "Select 1 to 16 keys, up to 32 KiB in total.",
                ),
            );
        }
        ui.row().gap(8).children(|ui| {
            if ui.button(tr("取消")).ghost().clicked() {
                self.dev.import = None;
            }
            if ui
                .button(l("匯入至目前保險庫", "Import into current vault"))
                .primary()
                .disabled(!writable || selection.is_none())
                .clicked()
                && let Some(entries) = self.dev.import.take()
                && let Ok(change) = env::import(entries)
            {
                self.change(change);
                ui.request_repaint();
            }
        });
        true
    }
}
