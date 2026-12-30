use super::*;
use crate::blood::{FileDialog, IconName as I};
use crate::lang::{localized, tr};
use api::cloud::{Import, Operation};
use std::path::PathBuf;

pub enum Screen {
    Import,
    Export(Option<Uuid>),
    Compose,
    File(Option<Uuid>),
    Invite(Uuid),
    Links,
    Organizations,
    Assign(Uuid),
}
#[derive(Default)]
pub struct Form {
    title: String,
    csv: bool,
    acknowledge: bool,
    source: Option<api::cloud::Source>,
    text: Zeroizing<String>,
    password: Zeroizing<String>,
    confirm: Zeroizing<String>,
    hours: String,
    limit: String,
    path: Option<PathBuf>,
    preview: Option<Import>,
    org: Option<Uuid>,
    ids: Vec<Uuid>,
    confirm_id: Option<Uuid>,
    error: String,
    task: Option<Receiver<anyhow::Result<Option<Import>>>>,
    done: bool,
    report: Option<Receiver<anyhow::Result<Vec<String>>>>,
    lines: Vec<String>,
}
pub struct Panel(pub Screen, Form);
impl Panel {
    pub fn new(screen: Screen) -> Box<Self> {
        Box::new(Self(
            screen,
            Form {
                hours: "24".into(),
                limit: "1".into(),
                ..Default::default()
            },
        ))
    }
    pub fn csv(id: Uuid) -> Box<Self> {
        let mut p = Self::new(Screen::Export(Some(id)));
        p.1.csv = true;
        p
    }
    pub fn share(i: &Item) -> Box<Self> {
        let mut p = Self::new(Screen::Compose);
        p.1.title = i.name.clone();
        let mut lines = vec![i.name.clone()];
        for key in ["uri", "username", "password"] {
            if !i.get(key).is_empty() {
                lines.push(i.get(key).to_owned());
            }
        }
        if i.kind == 2 {
            lines.push(i.notes.clone());
        }
        p.1.text = Zeroizing::new(lines.join("\n"));
        p
    }
    pub fn after(&self) -> Option<Box<Self>> {
        match self.0 {
            Screen::Compose | Screen::File(_) | Screen::Links => Some(Self::new(Screen::Links)),
            Screen::Organizations | Screen::Invite(_) => Some(Self::new(Screen::Organizations)),
            _ => None,
        }
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        c: &Connection,
        clip: &mut Clip,
        server: &str,
        close: &mut bool,
    ) -> Option<Change> {
        let v = &c.vault;
        let Self(screen, f) = self;
        let mut op = None;
        let mut next = None;
        let danger = ui.theme().danger;
        ui.column().fill().p(16).gap(12).children(|ui| {
            ui.row().w_fill().items_center().children(|ui| {
                ui.heading(match screen {
                    Screen::Import => tr("匯入保險庫"),
                    Screen::Export(_) => tr("匯出保險庫"),
                    Screen::File(_) => tr("分享檔案"),
                    Screen::Invite(_) => tr("邀請成員"),
                    Screen::Compose => tr("建立分享連結"),
                    Screen::Links => tr("分享連結"),
                    Screen::Organizations => tr("組織與集合"),
                    Screen::Assign(_) => tr("管理共享集合"),
                });
                ui.spacer();
                if ui.button(tr("返回")).icon(I::Close).ghost().disabled(f.task.is_some()).clicked() {
                    *close = true;
                }
            });
            if let Some(rx) = &f.task {
                match rx.try_recv() {
                    Ok(Ok(Some(import))) => f.preview = Some(import),
                    Ok(Ok(None)) => f.done = true,
                    Ok(Err(e)) => f.error = e.to_string(),
                    Err(mpsc::TryRecvError::Empty) => {
                        ui.spinner();
                        ui.request_repaint_after(Duration::from_millis(60));
                        return;
                    }
                    _ => f.error = tr("作業中斷，請重新同步").into(),
                }
                f.task = None;
            }
            if !f.error.is_empty() {
                ui.text(tr(&f.error)).text_color(danger).w_fill();
            }
            ui.scroll().fill().pb(48).gap(12).children(|ui| match screen {
                Screen::Import | Screen::Export(_) => {
                    let export = matches!(screen, Screen::Export(_));
                    if f.done {
                        ui.text(if f.csv { tr("已儲存明文 CSV") } else { tr("已儲存加密 JSON") });
                        return;
                    }
                    if let Some(preview) = &f.preview {
                        ui.text(localized!("新增 {} 筆，略過 {} 筆。只會新增，不會覆寫。", "{} new, {} skipped. Existing items will not be replaced.", "添加 {} 笔，略过 {} 笔。只会添加，不会覆写。", preview.items.len(), preview.skipped));
                        if ui.button(tr("確認匯入")).primary().disabled(preview.items.is_empty()).clicked() {
                            op = f.preview.take().map(Operation::Import);
                            return;
                        }
                        for i in preview.items.iter().take(100) {
                            ui.text(&i.name).w_fill().truncate();
                        }
                        return;
                    }
                    let previous = f.csv;
                    ui.segmented(&mut f.csv).children(|g| {
                        g.item(false, "Bitwarden JSON");
                        g.item(true, "Bitwarden CSV");
                    });
                    if previous != f.csv {
                        f.path = None;
                        f.acknowledge = false;
                        f.error.clear();
                        f.password.zeroize();
                        f.confirm.zeroize();
                    }
                    let csv = f.csv;
                    if csv {
                        ui.text(localized!(
                            "CSV 只支援個人登入與安全筆記，不含附件、通行金鑰或密碼歷程。自訂欄位類型與網站匹配規則不會保留。",
                            "CSV covers personal logins and notes only. It omits files, passkeys, password history, field types and URI match rules.", "CSV 只支援个人登录与安全笔记，不含附件、通行密钥或密码历程。自订字段类型与网站匹配规则不会保留。"
                        ))
                        .w_fill()
                        .muted();
                        if export {
                            ui.checkbox(&mut f.acknowledge, tr("我了解 CSV 含明文密碼及驗證碼金鑰"));
                        }
                    } else {
                        ui.text(if export {
                            localized!(
                                "密碼保護的個人項目，不含附件、組織項目、垃圾桶或未解密的項目。請使用至少 12 個字元。",
                                "Password-protected personal items. Excludes attachments, shared, deleted and unreadable items. Use at least 12 characters.", "密码保护的个人项目，不含附件、组织项目、回收站或未解密的项目。请使用至少 12 个字元。"
                            )
                        } else {
                            localized!(
                                "選取 Bitwarden 明文或密碼保護的 JSON。略過相同 ID、組織項目、垃圾桶和需再次驗證的項目。",
                                "Choose plain or password-protected Bitwarden JSON. Existing IDs, shared, deleted and reprompt items are skipped.", "选取 Bitwarden 明文或密码保护的 JSON。略过相同 ID、组织项目、回收站和需再次验证的项目。"
                            )
                        })
                        .w_fill()
                        .muted();
                        ui.text_input(&mut f.password).password().revealable().w_fill().placeholder(tr("檔案密碼"));
                        if export {
                            ui.text_input(&mut f.confirm).password().w_fill().placeholder(tr("確認密碼"));
                        }
                    }
                    let dialog = ("transfer", csv, export);
                    if ui.button(tr("選擇檔案")).clicked() {
                        let dlg = if export { FileDialog::save_file().file_name(if csv { "Bitwarden.csv" } else { "Bitwarden.json" }) } else { FileDialog::open_file() };
                        ui.show_file_dialog(dialog, if csv { dlg.filter("Bitwarden CSV", &["csv"]) } else { dlg.filter("Bitwarden JSON", &["json"]) });
                    }
                    if let Some(path) = ui.file_dialog_result(dialog).and_then(|p| p.first()) {
                        f.path = Some(path.clone());
                    }
                    if let Some(path) = &f.path {
                        ui.text(path.to_string_lossy()).w_fill().truncate();
                        if ui
                            .button(if export && csv {
                                tr("儲存明文 CSV")
                            } else if export {
                                tr("儲存加密檔案")
                            } else {
                                tr("預覽匯入")
                            })
                            .disabled(export && csv && !f.acknowledge)
                            .primary()
                            .clicked()
                        {
                            if export && !csv && (f.password != f.confirm || f.password.chars().count() < 12) {
                                f.error = localized!("請確認兩次密碼相同且至少 12 個字元", "Use matching passwords of at least 12 characters", "请确认两次密码相同且至少 12 个字元");
                                return;
                            }
                            let path = path.clone();
                            let v = v.clone();
                            let pw = f.password.clone();
                            let only = if let Screen::Export(id) = screen { *id } else { None };
                            f.error.clear();
                            let (tx, rx) = mpsc::channel();
                            f.task = Some(rx);
                            std::thread::spawn(move || {
                                let result = (|| -> anyhow::Result<Option<Import>> {
                                    if export {
                                        let bytes = if csv { api::cloud::export_csv(&v, only)? } else { Zeroizing::new(api::cloud::export(&v, only, &pw)?) };
                                        crate::attachments::write_new(&path, &bytes)?;
                                        Ok(None)
                                    } else {
                                        use std::io::Read;
                                        let mut bytes = Zeroizing::new(vec![]);
                                        std::fs::File::open(path)?.take(32 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
                                        Ok(Some(if csv { api::cloud::parse_csv(&bytes, &v)? } else { Import::parse(&bytes, &pw, &v)? }))
                                    }
                                })();
                                let _ = tx.send(result);
                            });
                            ui.request_repaint();
                        }
                    }
                }
                Screen::Invite(org) => {
                    if let Some(group) = v.cloud.orgs.iter().find(|g| g.id == *org) {
                        ui.heading(&group.name);
                        ui.text(localized!(
                            "邀請一般成員。只授予勾選集合的唯讀權限，成員能查看其中的密碼。",
                            "Invite a regular member. Selected collections grant read-only access, including viewing passwords.", "邀请一般成员。只授予勾选集合的唯读权限，成员能查看其中的密码。"
                        ))
                        .w_fill()
                        .muted();
                        ui.text_input(&mut f.title).w_fill().disabled(f.confirm_id.is_some()).placeholder(tr("電子郵件"));
                        for (cid, name, write) in &group.collections {
                            let mut on = f.ids.contains(cid);
                            if ui.checkbox(&mut on, name).disabled(!write || f.confirm_id.is_some()).changed() {
                                if on {
                                    f.ids.push(*cid);
                                } else {
                                    f.ids.retain(|x| x != cid);
                                }
                            }
                        }
                        if f.confirm_id.is_some() {
                            ui.text(localized!("傳送至 {} · {} 個集合", "Send to {} · {} collections", "传送至 {} · {} 个集合", f.title.trim(), f.ids.len())).w_fill();
                            if ui.button(tr("確認傳送邀請")).primary().clicked() {
                                op = Some(Operation::Invite {
                                    org: *org,
                                    email: f.title.clone(),
                                    ids: f.ids.clone(),
                                });
                            }
                            if ui.button(tr("取消")).ghost().clicked() {
                                f.confirm_id = None;
                            }
                        } else if ui.button(tr("檢查邀請")).disabled(f.title.trim().is_empty()).clicked() {
                            f.confirm_id = Some(*org);
                        }
                    }
                }
                Screen::Compose | Screen::File(_) => {
                    let is_file = matches!(screen, Screen::File(_));
                    if let Screen::File(item) = screen {
                        use api::cloud::Source;
                        if let Some(i) = item.and_then(|id| v.get(id)) {
                            for ((name, _), fid) in i.attachments.iter().zip(&i.file_ids) {
                                let selected = matches!(&f.source,Some(Source::Attachment(_,selected)) if selected==fid);
                                if ui.button(name).icon(if selected { I::Check } else { I::Paperclip }).ghost().clicked() {
                                    f.title = name.clone();
                                    f.source = Some(Source::Attachment(i.id, fid.clone()));
                                    f.path = None;
                                }
                            }
                        }
                        if ui.button(tr("選擇檔案")).clicked() {
                            ui.show_file_dialog("send-file", FileDialog::open_file());
                        }
                        if let Some(p) = ui.file_dialog_result("send-file").and_then(|p| p.first()) {
                            f.path = Some(p.clone());
                            f.source = Some(Source::Disk(p.clone()));
                            f.title = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        }
                        if let Some(p) = &f.path {
                            ui.text(p.to_string_lossy()).w_fill().truncate();
                        }
                        ui.text(localized!("上限 64 MiB。持有連結與所需密碼的人可以下載檔案。", "Up to 64 MiB. Anyone with the link and any required password can download the file.", "上限 64 MiB。持有链接与所需密码的人可以下载文件。"))
                            .w_fill()
                            .muted();
                    } else {
                        ui.text(localized!("請檢查以下文字。持有連結及所需密碼的人可讀取全部內容。", "Review the text below. Anyone with the link and any required password can read it.", "请检查以下文字。持有链接及所需密码的人可读取全部内容。"))
                            .w_fill();
                    }
                    ui.text_input(&mut f.title).placeholder(tr("名稱")).w_fill();
                    if !is_file {
                        ui.text_input(&mut f.text).multiline(6).w_fill();
                    }
                    ui.text_input(&mut f.password).password().revealable().placeholder(tr("連結密碼（選填）")).w_fill();
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text(tr("有效小時"));
                        ui.text_input(&mut f.hours).w(80);
                        ui.text(tr("讀取上限"));
                        ui.text_input(&mut f.limit).w(80);
                    });
                    if ui.button(tr("建立分享連結")).disabled(is_file && f.source.is_none()).primary().clicked() {
                        if let Some(source) = f.source.clone() {
                            op = Some(Operation::File {
                                title: f.title.clone(),
                                source,
                                password: f.password.clone(),
                                hours: f.hours.parse().unwrap_or(0),
                                limit: f.limit.parse().unwrap_or(0),
                            });
                            return;
                        }
                        op = Some(Operation::Send {
                            title: f.title.clone(),
                            text: f.text.clone(),
                            password: f.password.clone(),
                            hours: f.hours.parse().unwrap_or(0),
                            limit: f.limit.parse().unwrap_or(0),
                        });
                    }
                }
                Screen::Links => {
                    ui.row().gap(8).children(|ui| {
                        if ui.button(tr("建立分享連結")).icon(I::Plus).clicked() {
                            next = Some(Screen::Compose);
                        }
                        if ui.button(tr("分享檔案")).icon(I::Paperclip).clicked() {
                            next = Some(Screen::File(None));
                        }
                    });
                    for l in &v.cloud.links {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.icon(if l.file { I::Paperclip } else { I::Link }).square(16);
                            ui.column().w_fill().gap(4).children(|ui| {
                                ui.text(&l.name).font_semibold().w_fill().truncate();
                                ui.text(localized!("已讀取 {} 次 · {}", "{} accesses · {}", "已读取 {} 次 · {}", l.count, l.expires)).text_sm().muted();
                            });
                            if ui.button(tr("複製連結")).ghost().disabled(l.disabled).clicked() {
                                clip.copy(ui, &l.url(server));
                            }
                            if f.confirm_id == Some(l.id) {
                                if ui.button(tr("確認撤銷")).danger().clicked() {
                                    op = Some(Operation::Revoke(l.id));
                                }
                                if ui.button(tr("取消")).ghost().clicked() {
                                    f.confirm_id = None;
                                }
                            } else if ui.button(tr("撤銷")).ghost().clicked() {
                                f.confirm_id = Some(l.id);
                            }
                        });
                    }
                }
                Screen::Organizations => {
                    if v.cloud.orgs.is_empty() {
                        ui.text(tr("沒有可用的組織"));
                    }
                    for org in &v.cloud.orgs {
                        ui.row().items_center().gap(8).w_fill().children(|ui| {
                            ui.text(&org.name).font_bold().w_fill().truncate();
                            if ui.button(tr("邀請成員")).small().ghost().clicked() {
                                next = Some(Screen::Invite(org.id));
                            }
                            for (events, label) in [(false, tr("成員")), (true, tr("近七日活動"))] {
                                if ui.button(label).small().ghost().disabled(f.report.is_some()).clicked() {
                                    let session = c.session.clone();
                                    let oid = org.id;
                                    let (tx, rx) = mpsc::channel();
                                    f.report = Some(rx);
                                    f.lines.clear();
                                    f.org = Some(oid);
                                    std::thread::spawn(move || {
                                        if let Backend::Remote(s) = session.as_ref() {
                                            let _ = tx.send(s.organization_report(oid, events));
                                        }
                                    });
                                }
                            }
                            if ui.button(tr("離開組織…")).small().ghost().clicked() {
                                f.confirm_id = Some(org.id);
                            }
                        });
                        if f.confirm_id == Some(org.id) {
                            ui.text(localized!("離開後將失去「{}」所有資料的存取權，需重新受邀才能加入。", "Leaving {} removes access to its data until you are invited again.", "离开后将失去「{}」所有资料的访问权，需重新受邀才能加入。", org.name))
                                .w_fill()
                                .text_color(danger);
                            ui.row().gap(8).children(|ui| {
                                if ui.button(tr("取消")).ghost().clicked() {
                                    f.confirm_id = None;
                                }
                                if ui.button(tr("確認離開")).danger().clicked() {
                                    op = Some(Operation::Leave(org.id));
                                }
                            });
                        }
                        if f.org == Some(org.id) {
                            if let Some(rx) = &f.report {
                                if let Ok(result) = rx.try_recv() {
                                    f.report = None;
                                    f.lines = result.unwrap_or_else(|e| vec![e.to_string()]);
                                    if f.lines.is_empty() {
                                        f.lines.push(localized!("沒有紀錄", "No results", "没有纪录"));
                                    }
                                } else {
                                    ui.spinner();
                                    ui.request_repaint_after(Duration::from_millis(80));
                                }
                            }
                            for line in &f.lines {
                                ui.text(line).text_sm().w_fill();
                            }
                        }
                        ui.separator();
                        for (_, name, write) in &org.collections {
                            ui.text(if *write { name.clone() } else { format!("{} · {}", name, tr("唯讀")) }).muted();
                        }
                        for i in v.items.iter().filter(|i| i.raw["organizationId"] == org.id.to_string() && !i.deleted) {
                            if ui.button(&i.name).icon(I::Layers).ghost().clicked() {
                                next = Some(Screen::Assign(i.id));
                            }
                        }
                    }
                }
                Screen::Assign(id) => {
                    let Some(i) = v.get(*id) else {
                        *close = true;
                        return;
                    };
                    ui.text(&i.name).font_semibold();
                    if i.personal() {
                        ui.text(localized!("轉移後由組織擁有，集合成員可存取此項目。", "The organization will own this item. Collection members can access it.", "转移后由组织拥有，集合成员可访问此项目。")).w_fill();
                    }
                    if v.cloud.orgs.is_empty() {
                        ui.text(tr("沒有可用的組織"));
                    }
                    for org in &v.cloud.orgs {
                        if !i.personal() && i.raw["organizationId"] != org.id.to_string() {
                            continue;
                        }
                        if f.org.is_none() {
                            f.org = Some(org.id);
                            f.ids = serde_json::from_value(i.raw["collectionIds"].clone()).unwrap_or_default();
                        }
                        if ui.button(&org.name).icon(if f.org == Some(org.id) { I::Check } else { I::Layers }).ghost().clicked() && f.org != Some(org.id) {
                            f.org = Some(org.id);
                            f.ids.clear();
                            f.confirm_id = None;
                        }
                        if f.org != Some(org.id) {
                            continue;
                        }
                        for (cid, name, writable) in &org.collections {
                            let mut on = f.ids.contains(cid);
                            if ui.checkbox(&mut on, name).disabled(!writable).changed() {
                                if on {
                                    f.ids.push(*cid);
                                } else {
                                    f.ids.retain(|x| x != cid);
                                }
                                f.confirm_id = None;
                            }
                        }
                        if ui.button(if f.confirm_id == Some(org.id) { tr("確認變更") } else { tr("套用集合") }).disabled(f.ids.is_empty()).clicked() {
                            if f.confirm_id == Some(org.id) {
                                op = Some(Operation::Collections { item: *id, org: org.id, ids: f.ids.clone() });
                            } else {
                                f.confirm_id = Some(org.id);
                            }
                        }
                    }
                }
            });
        });
        if let Some(s) = next {
            *self = *Self::new(s);
        }
        op.map(|o| Change::Cloud(Box::new(o)))
    }
}
