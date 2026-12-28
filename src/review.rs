//! Explicit, reversible decisions for the active vault.
use super::*;
use crate::lang::{localized, tr};
use anyhow::{Context, Result, ensure};

pub enum Review {
    Breaches,
    Merge(Uuid, Uuid, Vec<(Field, bool)>),
    Rotate(Rotation),
    Copies(Uuid, Vec<(Uuid, bool)>),
}

pub fn validate(previous: &Vault, current: &Vault, keep: Uuid, remove: &[Uuid]) -> Result<()> {
    let stale = tr("項目已變更，請重新同步後再檢查。");
    ensure!(previous.owner == current.owner && !remove.is_empty(), stale);
    let group = current
        .get(keep)
        .and_then(|i| i.groups.duplicate)
        .context(stale)?;
    let mut seen = std::collections::HashSet::new();
    for id in std::iter::once(&keep).chain(remove) {
        let item = current.get(*id).context(stale)?;
        let old = previous.get(*id).context(stale)?;
        ensure!(
            seen.insert(*id)
                && item.kind == 1
                && item.editable()
                && item.groups.duplicate == Some(group)
                && old.groups.duplicate.is_some()
                && old.raw == item.raw
                && old.modified == item.modified
                && old.data == item.data
                && old.name == item.name,
            stale
        );
    }
    Ok(())
}

fn summary(ui: &mut Ui<'_>, v: &Vault, i: &Item, keep: &Item) {
    let t = ui.theme();
    let folder = v
        .folders
        .iter()
        .find(|(id, _)| *id == i.folder)
        .map(|f| f.1.as_str())
        .unwrap_or("");
    let time = i
        .modified
        .map(|dt| {
            dt.and_utc()
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "—".into());
    ui.text(
        [i.get("username"), i.get("uri"), folder, time.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("   ·   "),
    )
    .w_fill()
    .truncate()
    .text_sm()
    .muted();
    if i.id != keep.id {
        let mut flags = vec![];
        if i.get("password") != keep.get("password") {
            flags.push(tr("密碼不同"))
        }
        if i.has_passkey {
            flags.push(tr("通行金鑰"))
        }
        if !i.get("totp").is_empty() {
            flags.push(tr("動態驗證碼"))
        }
        if !i.attachments.is_empty() {
            flags.push(tr("附件"))
        }
        if !i.notes.is_empty() && i.notes != keep.notes {
            flags.push(tr("筆記不同"))
        }
        if !i.custom.is_empty() || i.sites.len() > 1 {
            flags.push(tr("其他欄位"))
        }
        if !i.history.is_empty() {
            flags.push(tr("密碼歷程"))
        }
        if flags.is_empty() {
            ui.text(tr("密碼相同")).text_sm().muted();
        } else {
            ui.text(flags.join("   ·   "))
                .text_color(t.warning)
                .text_sm()
                .w_fill();
        }
    }
}

impl Browser {
    pub fn review_panel(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        clip: &mut Clip,
        readonly: bool,
    ) -> Option<Change> {
        let t = ui.theme();
        let mut close = false;
        let mut start = false;
        let mut change = None;
        ui.column().fill().p(17).gap(14).children(|ui|{
            match self.review.as_mut().unwrap(){
                Review::Rotate(rotation)=>{
                    if let Some(item)=v.get(rotation.id){change=rotation.panel(ui,item,clip,readonly);}
                    if ui.button(tr("取消")).ghost().clicked(){close=true;}
                }
                Review::Merge(keep,source,fields)=>{
                    let (Some(a),Some(b))=(v.get(*keep),v.get(*source)) else{close=true;return};
                    ui.heading(localized!("合併至「{}」","Merge into “{}”",a.name));
                    ui.text(localized!("從「{}」選取要套用的欄位。來源會保留。附件同名時另行編號，密碼歷程只補入缺少的紀錄。","Choose fields from “{}”. The source stays intact. File conflicts are numbered and history is deduplicated.",b.name)).w_fill().muted();
                    if b.has_passkey && (b.passkeys.is_empty() || (v.local && a.has_passkey)){
                        ui.text(localized!("無法加入通行金鑰，來源格式不支援或目標已有 KPEX 金鑰。","Passkey unavailable. Unsupported source or occupied KPEX slot.")).text_sm().muted().w_fill();
                    }
                    ui.scroll().fill().gap(12).children(|ui|{
                        for (field,on) in fields.iter_mut(){
                            let extra;
                            let (name,old,new)=match *field{
                                Field::File(n)=>{extra=file_name(a,b,n);(tr("附件"),if extra==b.attachments[n].0{""}else{b.attachments[n].0.as_str()},extra.as_str())}
                                Field::Key(n)=>{let c=&b.passkeys[n];extra=format!("{} · {}",c.rp,c.name);(tr("通行金鑰"),"",extra.as_str())}
                                Field::History=>{let n=history(a,b).len();extra=localized!("加入 {n} 筆","Add {n} entries");(tr("密碼歷程"),"",extra.as_str())}
                                Field::Name=>(tr("名稱"),a.name.as_str(),b.name.as_str()),
                                Field::Value(key)=>{
                                    let name=vault::fields(1).iter().find(|f|f.0==key).unwrap().1;
                                    if matches!(key,"password"|"totp"){(tr(name),"",tr("使用來源的機密值"))}
                                    else{(tr(name),a.get(key),b.get(key))}
                                }
                                Field::Favorite=>(tr("我的最愛"),"",""),
                                Field::Notes=>(tr("附加筆記"),"",b.notes.as_str()),
                                Field::Custom(n)=>(b.custom[n].0.as_str(),"",tr("新增欄位，同名時自動編號")),
                            };
                            ui.row().items_center().w_fill().gap(12).children(|ui|{
                                ui.checkbox(on,name);
                                ui.text(if old.is_empty(){new.to_string()}else{format!("{old}  →  {new}")}).muted().w_fill().line_clamp(3);
                            });
                        }
                    });
                    ui.row().gap(10).children(|ui|{
                        if ui.button(tr("取消")).ghost().clicked(){close=true;}
                        if ui.button(tr("儲存合併")).primary().disabled(readonly || !fields.iter().any(|f|f.1)).clicked(){
                            change=Some(Change::Save(Box::new(merged(a,b,fields))));
                        }
                    });
                }
                Review::Breaches=>{
                    let (_,total)=breach::coverage(v);
                    ui.heading(tr("檢查密碼洩漏"));
                    ui.separator();
                    ui.text(localized!("使用 Have I Been Pwned 檢查目前保險庫的 {total} 筆登入資料。","Check {total} logins in this vault with Have I Been Pwned.")).w_fill();
                    ui.text(tr("只傳送密碼 SHA-1 雜湊的前五碼，不會傳送完整雜湊、密碼、帳號或網站。服務會看到你的 IP 位址。")).w_fill();
                    ui.text(tr("查詢結果只保留在本次解鎖期間。查無紀錄不代表密碼安全。")).muted().w_fill();
                    ui.row().gap(10).children(|ui|{
                        if ui.button(tr("開始檢查")).primary().disabled(total==0).clicked(){start=true;}
                        if ui.button(tr("取消")).ghost().clicked(){close=true;}
                    });
                }
                Review::Copies(id,choices)=>{
                    let Some(keep)=v.get(*id) else{close=true;return};
                    ui.heading(tr("清理重複登入項目"));
                    ui.text(tr("只將勾選的副本移至垃圾桶，可從垃圾桶還原。附件、驗證碼和其他資料不會合併。")).text_sm().muted().w_fill();
                    ui.separator();
                    ui.row().w_fill().gap(12).items_center().children(|ui|{
                        ui.text(tr("保留")).text_color(t.ring).text_sm();
                        ui.text(&keep.name).font_semibold().w_fill().truncate();
                    });
                    summary(ui,v,keep,keep);
                    ui.separator();
                    ui.scroll().fill().gap(10).children(|ui|{
                        for (candidate,checked) in choices.iter_mut() {
                            let Some(i)=v.get(*candidate) else {close=true;return};
                            ui.key(i.id,|ui|{
                                ui.checkbox(checked, &i.name).disabled(readonly||!i.editable());
                                summary(ui,v,i,keep);
                                ui.separator();
                            });
                        }
                    });
                    let remove:Vec<_>=choices.iter().filter_map(|(id,on)|on.then_some(*id)).collect();
                    let n=remove.len();
                    ui.row().w_fill().pr(68).gap(10).items_center().children(|ui|{
                        ui.text(localized!("已選取 {n} 筆","Selected · {n}")).muted().text_sm();
                        ui.spacer();
                        if ui.button(tr("取消")).ghost().clicked(){close=true;}
                        if ui.button(tr("確認移至垃圾桶")).danger().disabled(n==0||readonly).clicked(){
                            change=Some(Change::Clean(*id,remove));close=true;
                        }
                    });
                }
            }
        });
        if close || start {
            self.review = None;
        }
        if start {
            self.show_audit(health::Filter::Breached, None);
            self.scan.start(v);
        }
        change
    }

    pub fn scan_control(&mut self, ui: &mut Ui<'_>, v: &Vault) {
        let t = ui.theme();
        let (done, total) = breach::coverage(v);
        if let Some((n, total)) = self.scan.progress() {
            ui.row().w_fill().items_center().children(|ui| {
                ui.text(localized!(
                    "檢查中   {n} / {total}",
                    "Checking   {n} / {total}"
                ))
                .muted()
                .text_sm();
                ui.spacer();
                if ui.button(tr("停止")).small().ghost().clicked() {
                    self.scan.cancel();
                }
            });
        } else {
            ui.row().w_fill().items_center().gap(5).children(|ui| {
                if ui
                    .button(tr("檢查密碼洩漏"))
                    .small()
                    .ghost()
                    .icon(cpui::IconName::ShieldCheck)
                    .disabled(total == 0)
                    .clicked()
                {
                    self.reveal = false;
                    self.review = Some(Review::Breaches);
                }
                ui.spacer();
                ui.text(if done == 0 {
                    tr("未檢查").to_string()
                } else {
                    format!("{done} / {total}")
                })
                .text_sm()
                .muted();
            });
            if self.scan.failed {
                ui.text(tr("本次查詢失敗，結果未更新。"))
                    .text_color(t.warning)
                    .text_sm()
                    .w_fill();
            }
        }
    }
}

pub(crate) fn open_guide(url: &reqwest::Url) -> bool {
    use std::ptr::null;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    let wide: Vec<_> = url.as_str().encode_utf16().chain([0]).collect();
    // Pass only a parsed HTTPS URL without embedded credentials to the shell.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}
pub fn findings(ui: &mut Ui<'_>, i: &Item) {
    let t = ui.theme();
    if let Some(n) = i.groups.breaches
        && n > 0
    {
        ui.text(localized!(
            "Have I Been Pwned 收錄這組密碼 {n} 次。請在網站更換密碼。",
            "This password appears {n} times in Have I Been Pwned. Change it on the site."
        ))
        .text_color(t.danger)
        .text_sm()
        .w_fill();
    }
    if let Some(guide) = i.groups.guide
        && let Ok(url) = reqwest::Url::parse(guide)
    {
        ui.row().w_fill().gap(8).items_center().children(|ui| {
            ui.text(tr("網站支援兩步驟驗證。此筆未存驗證碼或通行金鑰。"))
                .text_sm()
                .muted()
                .w_fill();
            if ui
                .button(tr("設定指南"))
                .small()
                .ghost()
                .tooltip(guide)
                .clicked()
                && !open_guide(&url)
            {
                ui.toast(tr("無法開啟設定指南"));
            }
        });
    }
}

#[derive(Clone, Copy)]
pub enum Field {
    File(usize),
    Key(usize),
    History,
    Name,
    Value(&'static str),
    Notes,
    Custom(usize),
    Favorite,
}
pub fn differences(a: &Item, b: &Item, local: bool) -> Vec<(Field, bool)> {
    let mut fields = Vec::new();
    for n in 0..b.attachments.len() {
        fields.push((Field::File(n), false))
    }
    for (n, c) in b.passkeys.iter().enumerate() {
        if !(local && a.has_passkey || a.passkeys.iter().any(|k| k.same_id(c))) {
            fields.push((Field::Key(n), false))
        }
    }
    if !history(a, b).is_empty() {
        fields.push((Field::History, false))
    }
    if a.name != b.name {
        fields.push((Field::Name, false))
    }
    for key in ["username", "uri", "password", "totp"] {
        if !b.get(key).is_empty() && a.get(key) != b.get(key) {
            fields.push((Field::Value(key), false))
        }
    }
    if !b.notes.trim().is_empty() && a.notes != b.notes {
        fields.push((Field::Notes, false))
    }
    if b.favorite && !a.favorite {
        fields.push((Field::Favorite, false))
    }
    for (n, (key, _, _)) in b.custom.iter().enumerate() {
        if !key.trim().is_empty()
            && !crate::passkey::reserved(key)
            && !a.custom.contains(&b.custom[n])
        {
            fields.push((Field::Custom(n), false))
        }
    }
    fields
}
pub fn merged(a: &Item, b: &Item, fields: &[(Field, bool)]) -> Item {
    let mut out = a.clone();
    let mut import = Import {
        source: b.id,
        ..Default::default()
    };
    for &(field, on) in fields {
        if !on {
            continue;
        }
        match field {
            Field::File(n) => import
                .files
                .push((b.attachments[n].0.clone(), file_name(a, b, n))),
            Field::Key(n) => import.keys.push(b.passkeys[n].clone()),
            Field::History => import.history = history(a, b),
            Field::Name => out.name = b.name.clone(),
            Field::Favorite => out.favorite = true,
            Field::Value(key) => {
                out.data.insert(key, b.get(key).to_string());
            }
            Field::Notes => {
                if !out.notes.is_empty() {
                    out.notes.push_str("\n\n");
                }
                out.notes.push_str(&b.notes);
            }
            Field::Custom(n) => {
                let (key, value, secret) = &b.custom[n];
                let mut name = key.clone();
                let mut count = 1;
                while out
                    .custom
                    .iter()
                    .chain(out.additions.iter())
                    .any(|(k, _, _)| k.eq_ignore_ascii_case(&name))
                {
                    count += 1;
                    name = format!("{key} ({count})");
                }
                out.additions.push((name, value.clone(), *secret));
            }
        }
    }
    if fields.iter().any(|f| f.1) {
        out.merge = Some(import);
    }
    out
}
fn destination(i: &Item) -> Option<reqwest::Url> {
    let mut url = reqwest::Url::parse(i.get("uri").trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    url.set_scheme("https").ok()?;
    url.set_query(None);
    url.set_fragment(None);
    url.set_path("/.well-known/change-password");
    Some(url)
}

pub struct Rotation {
    pub id: Uuid,
    password: Zeroizing<String>,
    copied: bool,
    confirmed: bool,
}
impl Rotation {
    pub fn new(id: Uuid) -> Self {
        Self {
            id,
            password: Generator::fresh(),
            copied: false,
            confirmed: false,
        }
    }
    fn panel(
        &mut self,
        ui: &mut Ui<'_>,
        i: &Item,
        clip: &mut Clip,
        readonly: bool,
    ) -> Option<Change> {
        ui.heading(localized!("更換密碼 · {}", "Change password · {}", i.name));
        ui.text(i.get("username")).muted().w_fill().truncate();
        ui.text(tr("先在網站更換密碼，成功後再更新這筆登入。"))
            .w_fill();
        if let Some(url) = destination(i) {
            ui.row().w_fill().gap(10).items_center().children(|ui| {
                ui.text(url.as_str()).text_sm().w_fill().truncate();
                if ui.button(tr("開啟更改頁")).ghost().clicked() && !open_guide(&url) {
                    ui.toast(tr("無法開啟設定指南"));
                }
            });
            ui.text(tr("若網站未提供此頁面，請從網站的帳戶設定更改。"))
                .muted()
                .text_sm()
                .w_fill();
        }
        ui.row().gap(12).items_center().children(|ui| {
            if ui.button(tr("複製目前密碼")).ghost().clicked() {
                clip.copy(ui, i.get("password"));
            }
            if ui.button(tr("複製新密碼")).outline().clicked() {
                self.copied = clip.try_copy(ui, &self.password);
            }
        });
        ui.checkbox(&mut self.confirmed, tr("已在網站成功設定這組新密碼"))
            .disabled(!self.copied);
        if ui
            .button(tr("更新保險庫"))
            .primary()
            .disabled(!self.copied || !self.confirmed || readonly)
            .clicked()
        {
            let mut edited = i.clone();
            edited.data.insert("password", self.password.to_string());
            return Some(Change::Save(Box::new(edited)));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_fields_only() {
        let mut a = Item::new();
        a.data.insert("password", "keep".into());
        a.notes = "a".into();
        a.custom.push(("PIN".into(), "123".into(), true));
        let mut b = a.clone();
        b.notes = "b".into();
        b.data.insert("password", "different".into());
        b.custom[0].1 = "456".into();
        let mut fields = differences(&a, &b, false);
        assert!(merged(&a, &b, &fields) == a);
        for (f, on) in &mut fields {
            *on = !matches!(f, Field::Value("password"))
        }
        let result = merged(&a, &b, &fields);
        assert_eq!(result.notes, "a\n\nb");
        assert_eq!(result.get("password"), "keep");
        assert_eq!(result.additions[0], ("PIN (2)".into(), "456".into(), true));
    }
    #[test]
    fn change_link_uses_only_https_origin() {
        let mut i = Item::new();
        i.data
            .insert("uri", "http://example.org/login?a=secret#private".into());
        assert_eq!(
            destination(&i).unwrap().as_str(),
            "https://example.org/.well-known/change-password"
        );
        for uri in [
            "file:///example",
            "https://user@host.example/",
            "javascript:alert(1)",
        ] {
            i.data.insert("uri", uri.into());
            assert!(destination(&i).is_none());
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Import {
    pub source: Uuid,
    pub files: Vec<(String, String)>,
    pub history: Vec<(String, String)>,
    pub keys: Vec<crate::passkey::Credential>,
}
impl Import {
    pub fn verify(&self, dest: &Item) -> Result<()> {
        ensure!(
            self.files
                .iter()
                .all(|(_, name)| dest.attachments.iter().any(|a| a.0 == *name))
                && self
                    .keys
                    .iter()
                    .all(|key| dest.passkeys.iter().any(|c| c.same_id(key)))
                && self
                    .history
                    .iter()
                    .all(|(_, pw)| dest.get("password") == pw
                        || dest.history.iter().any(|h| h.1 == *pw)),
            localized!(
                "合併結果不完整，請保留來源並重新同步檢查。",
                "Merge incomplete. Keep the source and sync before reviewing."
            )
        );
        Ok(())
    }
}
fn history(a: &Item, b: &Item) -> Vec<(String, String)> {
    let mut seen: std::collections::HashSet<&str> =
        a.history.iter().map(|h| h.1.as_str()).collect();
    seen.insert(a.get("password"));
    b.history
        .iter()
        .filter(|(_, p)| !p.is_empty() && seen.insert(p.as_str()))
        .cloned()
        .collect()
}
fn file_name(a: &Item, b: &Item, n: usize) -> String {
    let name = &b.attachments[n].0;
    let exists = |x: &str| a.attachments.iter().any(|f| f.0.eq_ignore_ascii_case(x));
    if !exists(name) {
        return name.clone();
    }
    let (stem, ext) = name
        .rsplit_once('.')
        .map_or((name.as_str(), String::new()), |(s, e)| {
            (s, format!(".{e}"))
        });
    for j in 2.. {
        let candidate = format!("{stem} ({j}){ext}");
        if !exists(&candidate)
            && !b
                .attachments
                .iter()
                .any(|f| f.0.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
    unreachable!()
}

#[cfg(test)]
pub fn exercise(
    v: Vault,
    ids: &mut Vec<Uuid>,
    apply: impl Fn(&Vault, Change) -> Result<(Vault, Option<Uuid>)>,
) -> Result<Vault> {
    use crate::attachments::Operation;
    let mut vault = v;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("file.bin");
    let user = Uuid::new_v4().to_string();
    let origin = "https://login.example.org";
    let mut op = crate::passkey::fixture();
    op.username = user.clone();
    let (registered, registration) = op.register(origin, vault.local)?;
    for n in 0..2u8 {
        let mut i = Item::new();
        i.name = format!("merge {user} {n}");
        i.data.insert("username", user.clone());
        i.data.insert("uri", origin.into());
        i.data.insert("password", format!("previous {n}"));
        let (v, id) = apply(&vault, Change::Save(Box::new(i)))?;
        let id = id.context("id")?;
        ensure!(v.get(id).unwrap().get("username") == user, "fixture");
        ids.push(id);
        let mut edited = v.get(id).unwrap().clone();
        edited.data.insert("password", format!("current {n}"));
        if n == 1 {
            edited.key_edit = registered.key_edit.clone();
        }
        let (v, _) = apply(&v, Change::Save(Box::new(edited)))?;
        std::fs::write(&path, [n, 255, 42])?;
        vault = apply(&v, Change::Files(id, Operation::Add(vec![path.clone()])))?.0;
    }
    let a = vault.get(ids[0]).unwrap();
    let b = vault.get(ids[1]).unwrap();
    let mut choices = differences(a, b, vault.local);
    for (field, on) in &mut choices {
        *on = matches!(field, Field::File(_) | Field::History | Field::Key(_));
    }
    let item = merged(a, b, &choices);
    let (v, _) = apply(&vault, Change::Save(Box::new(item)))?;
    let (v, _) = apply(&v, Change::Sync)?;
    let dest = v.get(ids[0]).unwrap();
    let source = v.get(ids[1]).unwrap();
    assert_eq!(dest.get("password"), "current 0");
    assert_eq!(source.get("password"), "current 1");
    for n in 0..2 {
        ensure!(
            dest.history.iter().any(|h| h.1 == format!("previous {n}")),
            "history {n}"
        );
    }
    assert_eq!(dest.attachments.len(), 2);
    assert_eq!(source.attachments.len(), 1);
    assert!(dest.passkeys[0].same_id(&source.passkeys[0]));
    op.create = false;
    op.assertion(origin, &dest.passkeys[0])?;
    for (n, name) in ["file.bin", "file (2).bin"].iter().enumerate() {
        let out = dir.path().join(format!("out{n}"));
        apply(
            &v,
            Change::Files(ids[0], Operation::Export(name.to_string(), out.clone())),
        )?;
        assert_eq!(std::fs::read(out)?, vec![n as u8, 255, 42]);
    }
    let (v, _) = apply(&v, Change::Clean(ids[0], vec![ids[1]]))?;
    assert!(v.get(ids[1]).unwrap().deleted);
    let (_, assertion) = op.assertion(origin, &v.get(ids[0]).unwrap().passkeys[0])?;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as URL};
    use sha2::{Digest, Sha256};
    let decode = |field: &str| URL.decode(assertion[field].as_str().unwrap());
    let mut signed = decode("authenticatorData")?;
    signed.extend(Sha256::digest(decode("clientDataJSON")?));
    ring::signature::UnparsedPublicKey::new(
        &ring::signature::ECDSA_P256_SHA256_ASN1,
        URL.decode(registration["publicPoint"].as_str().unwrap())?,
    )
    .verify(&signed, &decode("signature")?)
    .unwrap();
    Ok(v)
}
#[test]
fn kdbx_merge_roundtrip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let form = local::Form {
        path: dir.path().join("merge.kdbx"),
        create: true,
        write: true,
        ..Default::default()
    };
    let pass = || Zeroizing::new("merge fixture".into());
    let (store, v) = form.open(pass())?;
    let mut ids = vec![];
    exercise(v, &mut ids, |v, ch| store.apply(v, ch))?;
    let (_, v) = store.form.clone().open(pass())?;
    assert_eq!(v.get(ids[0]).unwrap().attachments.len(), 2);
    Ok(())
}
