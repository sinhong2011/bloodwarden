//! A separate, short-lived window. No secrets in the window title or preview.
use super::ui::l;
use super::*;
use cpui::IconName as I;

pub(crate) fn window() -> cpui::Window {
    cpui::Window::named("tool-access")
}
pub(crate) fn options(logo: Bitmap) -> Options {
    Options::new(l("確認工具存取 — Cwarden", "Review tool access — Cwarden"))
        .size(480, 302)
        .centered()
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .focused(true)
        .icon(logo)
}

fn heading(action: &Action) -> String {
    match action {
        Action::Read(r) => match r.field.as_deref() {
            None => format!(
                "{} ({})",
                l("列出保險庫項目？", "List vault items?"),
                r.targets.len()
            ),
            Some("code" | "totp") => l("允許讀取驗證碼？", "Share verification code?").into(),
            Some("password") => l("允許讀取密碼？", "Share password?").into(),
            Some("username") => l("允許讀取使用者名稱？", "Share username?").into(),
            Some(f) => format!("{} · {f}", l("允許讀取欄位？", "Share field?")),
        },
        Action::Sign(s) if s.operation == "Git SSHSIG" => {
            l("允許 Git 簽署？", "Sign with Git?").into()
        }
        Action::Sign(_) => l("允許 SSH 登入？", "Allow SSH login?").into(),
        Action::Launch(p) => format!("{} · {}", l("啟動工具？", "Launch tool?"), p.name),
    }
}
fn detail(ui: &mut Ui<'_>, label: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    ui.column().w_fill().gap(2).children(|ui| {
        ui.text(label).muted().text_sm();
        ui.text(value).w_fill().text_sm();
    });
}
fn details(ui: &mut Ui<'_>, action: &Action, accounts: &Accounts, v: &Vault) {
    match action {
        Action::Read(r) => {
            detail(ui, l("呼叫程式", "Caller path"), &r.request.peer);
            detail(ui, l("要求", "Request"), &r.summary);
            if r.field.is_some() {
                detail(ui, l("項目 ID", "Item ID"), &r.targets[0].1.to_string());
            } else {
                for (scope, a) in accounts {
                    if r.uses(scope) {
                        detail(ui, l("帳戶", "Account"), &a.label);
                    }
                }
            }
        }
        Action::Sign(s) => {
            detail(ui, l("呼叫程式", "Caller path"), &s.message.peer);
            detail(
                ui,
                l("操作與主機指紋", "Operation and host fingerprint"),
                &s.operation,
            );
            if let Some(i) = v.get(s.item) {
                detail(
                    ui,
                    l("金鑰指紋", "Key fingerprint"),
                    i.get("keyFingerprint"),
                );
            }
        }
        Action::Launch(p) => {
            detail(ui, l("執行檔", "Executable"), &p.exe);
            detail(ui, l("工作目錄", "Working directory"), &p.directory);
            for (index, arg) in p.arguments.iter().enumerate() {
                detail(
                    ui,
                    &format!("{} {}", l("參數", "Argument"), index + 1),
                    &format!("{arg:?}"),
                );
            }
            for b in &p.bindings {
                let Some(a) = accounts.get(b.source(p)) else {
                    continue;
                };
                let name = b
                    .item
                    .parse()
                    .ok()
                    .and_then(|id| a.vault.get(id))
                    .map(|i| i.name.as_str())
                    .unwrap_or("—");
                detail(
                    ui,
                    &b.variable,
                    &format!(
                        "{} · {} / {}",
                        a.label,
                        name,
                        b.hidden.as_deref().unwrap_or(tr("密碼"))
                    ),
                );
            }
        }
    }
}

impl Cwarden {
    pub(crate) fn approval_ui(&mut self, ui: &mut Ui<'_>) {
        if ui.shortcut_pressed(Shortcut::command('l')) {
            self.lock();
        }
        if ui.key_pressed(cpui::Key::Escape) || ui.shortcut_pressed(Shortcut::command('w')) {
            self.dev.cancel();
        }
        let (Some(p), Some(c)) = (&self.dev.pending, &self.connection) else {
            ui.close_window();
            return;
        };
        let waiting = p.prepared.is_some();
        let accounts = self.accounts();
        let v = &c.vault;
        let expanded = p.expanded;
        let height = if expanded { 506 } else { 302 };
        if (ui.window_size().1 - height as f32).abs() > 1. {
            ui.set_window_size(480, height);
        }
        ui.request_repaint_after(Duration::from_secs(1));
        let (item, name, account, peer, warning) = match &p.action {
            Action::Read(r) => {
                let target = r.targets.first().filter(|_| r.field.is_some());
                let a = target.and_then(|t| accounts.get(&t.0));
                let item = target.and_then(|t| a?.vault.get(t.1));
                let name = target.map_or_else(
                    || {
                        if r.detail.is_empty() {
                            l("所有符合資格的項目", "All eligible items")
                        } else {
                            &r.detail
                        }
                    },
                    |t| &t.2,
                );
                let account = a.map_or_else(
                    || l("已解鎖的保險庫", "Unlocked vaults"),
                    |a| a.label.rsplit_once("  ·  ").map_or(&*a.label, |x| x.0),
                );
                (
                    item,
                    name,
                    account,
                    &*r.request.peer,
                    l(
                        "程式會收到明文，並可儲存或轉送。只允許自己發起的請求。",
                        "The app can save or forward this plain text. Approve only requests you started.",
                    ),
                )
            }
            Action::Sign(s) => {
                let i = v.get(s.item);
                (
                    i,
                    i.map_or("—", |i| i.name.as_str()),
                    s.operation.as_str(),
                    s.message.peer.as_str(),
                    l(
                        "請核對金鑰與指紋。僅核准自己發起的簽署請求。",
                        "Check the key and fingerprints. Approve only signing requests you started.",
                    ),
                )
            }
            Action::Launch(tool) => (
                None,
                tool.name.as_str(),
                tool.directory.as_str(),
                tool.exe.as_str(),
                l(
                    "程式與子程序均可讀取金鑰。請核對路徑、參數與工作目錄。",
                    "This tool and its children can read credentials. Check the paths and arguments.",
                ),
            ),
        };
        let (path, pid) = peer.rsplit_once(" · PID ").unwrap_or((peer, ""));
        let caller = std::path::Path::new(path)
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or(path);
        let title = heading(&p.action);
        let button = if waiting {
            l("驗證中…", "Verifying…")
        } else if matches!(&p.action,Action::Launch(t) if self.dev.granted(t)) {
            l("允許一次", "Allow once")
        } else {
            l("使用 Windows Hello 核准", "Approve with Windows Hello")
        };
        let t = ui.theme();
        let (mut toggle, mut cancel, mut allow) = (false, false, false);
        ui.column()
            .fill()
            .rounded(16)
            .bg(t.background)
            .border(1, t.foreground.alpha(0.18))
            .px(20)
            .py(16)
            .gap(12)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(8)
                    .drag_window()
                    .children(|ui| {
                        ui.image(&self.logo).size(18, 18).alt("Cwarden");
                        ui.text("Cwarden").font_semibold();
                        ui.text(l("工具存取", "Tool access")).muted().text_sm();
                        ui.spacer();
                        ui.text(format!(
                            "{}s",
                            85u64.saturating_sub(p.started.elapsed().as_secs())
                        ))
                        .muted()
                        .text_sm();
                    });
                ui.text(&title)
                    .text_size(21)
                    .font_semibold()
                    .w_fill()
                    .truncate()
                    .tooltip(&title);
                ui.column()
                    .w_fill()
                    .rounded(14)
                    .bg(graphite::panel(t))
                    .border(1, graphite::edge(t))
                    .px(14)
                    .py(11)
                    .gap(10)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(12).children(|ui| {
                            if let Some(i) = item {
                                graphite::tile(ui, i, 38);
                            } else {
                                ui.icon(I::ShieldCheck).size(24);
                            }
                            ui.column().w_fill().gap(2).children(|ui| {
                                ui.text(name)
                                    .font_semibold()
                                    .w_fill()
                                    .truncate()
                                    .tooltip(name);
                                ui.text(account)
                                    .text_sm()
                                    .muted()
                                    .w_fill()
                                    .truncate()
                                    .tooltip(account);
                            });
                        });
                        ui.row().w_fill().h(1).bg(t.foreground.alpha(0.09));
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.icon(I::Terminal).size(16).text_color(t.muted_foreground);
                            ui.text(caller).w_fill().truncate().tooltip(path);
                            if !pid.is_empty() {
                                ui.text(format!("PID {pid}")).muted().text_sm();
                            }
                        });
                    });
                if expanded {
                    ui.scroll()
                        .fill()
                        .gap(10)
                        .pr(12)
                        .children(|ui| details(ui, &p.action, &accounts, v));
                }
                ui.text(warning).w_fill().text_sm().muted();
                if !expanded {
                    ui.spacer();
                }
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    toggle = ui
                        .button(l("詳細資料", "Details"))
                        .icon(if expanded {
                            I::ChevronDown
                        } else {
                            I::ChevronRight
                        })
                        .ghost()
                        .clicked();
                    ui.spacer();
                    cancel = ui.button(tr("取消")).outline().clicked();
                    let delay = ui.window() == palette::window()
                        && p.started.elapsed() < Duration::from_millis(700);
                    if delay {
                        ui.request_repaint_after(Duration::from_millis(100));
                    }
                    allow = ui
                        .button(button)
                        .primary()
                        .disabled(waiting || delay)
                        .clicked();
                });
            });
        if toggle {
            self.dev.pending.as_mut().unwrap().expanded = !expanded;
        }
        if cancel {
            self.dev.cancel();
            ui.close_window();
        } else if allow {
            self.approve_dev(ui.waker());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    #[test]
    #[ignore = "changes process locale, run with --test-threads=1"]
    fn approval_window() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (store, mut vault) = local::Form {
            path: dir.path().join("Demo.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        }
        .open(Zeroizing::new("fixture".into()))?;
        let mut item = Item::new();
        item.name = "Cloudflare".into();
        item.id = Uuid::new_v4();
        vault.items.push(item);
        let session = Arc::new(Backend::Local(store));
        let vault = Arc::new(vault);
        for english in [true, false] {
            lang::set(english);
            let mut app = Cwarden::new();
            app.email = "usagi@chiikawarden.test".into();
            app.connection = Some(Connection {
                session: session.clone(),
                vault: vault.clone(),
                sync: Default::default(),
            });
            let (mut req, rx) = bridge::terminal::Request::fixture(&["code", "Cloudflare"]);
            req.peer=r"C:\Program Files\WindowsApps\Example_1234567890.1234_x64__3k8sg7r9htsxt\dependencies\native\powershell\pwsh.exe · PID 157544".into();
            let read = reads::Read::plan(req, &app.accounts())?;
            app.dev.queue(Action::Read(read));
            let mut h = Harness::with(
                Setup::new().size(480, 302).scale(1.5).theme(theme(true)),
                app,
            );
            h.ctx.set_windows(window(), &[cpui::Window::MAIN, window()]);
            h.frame();
            h.frame();
            h.get(
                Role::Button,
                l("使用 Windows Hello 核准", "Approve with Windows Hello"),
            );
            if std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
                h.assert_snapshot(if english { "approval" } else { "approval-zh" });
            }
            h.click(Role::Button, l("詳細資料", "Details"));
            h.resize(480, 506);
            h.frame();
            assert!(h.app.dev.pending.as_ref().unwrap().expanded);
            if english && std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
                h.assert_snapshot("approval-expanded");
            }
            h.key(cpui::Key::Escape);
            h.frame();
            assert!(!h.app.dev.busy() && h.app.connection.is_some());
            assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        }
        lang::set(false);
        Ok(())
    }
}
