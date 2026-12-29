//! Direct local KeePass access. Keep the original database model when editing.
use crate::{Action, Change, Item, Vault, hello};
use anyhow::{Context, Result, bail, ensure};
use keepass::{
    Database, DatabaseKey,
    config::DatabaseVersion,
    db::{GroupId, Times},
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;
use zeroize::Zeroizing;

#[derive(Default, Clone)]
pub struct Form {
    pub path: PathBuf,
    pub keyfile: PathBuf,
    pub create: bool,
    pub write: bool,
}
impl Form {
    pub fn matches_file(&self, path: &Path) -> bool {
        !self.create
            && !path.as_os_str().is_empty()
            && !self.path.as_os_str().is_empty()
            && (self.path == path
                || matches!((self.path.canonicalize(), path.canonicalize()),
                (Ok(a), Ok(b)) if a == b))
    }
    fn key(&self, password: &str) -> Result<DatabaseKey> {
        let mut key = DatabaseKey::new();
        if !password.is_empty() {
            key = key.with_password(password);
        }
        if !self.keyfile.as_os_str().is_empty() {
            key = key.with_keyfile(&mut File::open(&self.keyfile).context("無法開啟金鑰檔")?)?;
        }
        Ok(key)
    }
    pub fn label(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn open(mut self, password: Zeroizing<String>) -> Result<(Store, Vault)> {
        ensure!(
            self.path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("kdbx")),
            "請選取 .kdbx 檔案"
        );
        ensure!(
            !password.is_empty() || (!self.create && !self.keyfile.as_os_str().is_empty()),
            "請輸入主密碼或選擇金鑰檔"
        );
        let key = self.key(&password)?;
        let (bytes, db) = if self.create {
            let mut db = Database::new();
            // RFC 9106 section 4, second recommended Argon2id profile. KDBX stores bytes.
            db.config.kdf_config = keepass::config::KdfConfig::Argon2id {
                iterations: 3,
                memory: 64 * 1024 * 1024,
                parallelism: 4,
                version: Default::default(),
            };
            db.root_mut().name = "Bloodwarden".into();
            self.write = true;
            self.create = false;
            publish(&self.path, &db, &key, None)?
        } else {
            let bytes = fs::read(&self.path).context("無法讀取 KeePass 檔案")?;
            let db = read(&bytes, &key)?;
            (bytes, db)
        };
        self.write &= matches!(db.config.version, DatabaseVersion::KDB4(0 | 1));
        let vault = project(&db);
        Ok((
            Store {
                form: self,
                password,
                stamp: Mutex::new(Sha256::digest(bytes).into()),
            },
            vault,
        ))
    }
}
fn read(bytes: &[u8], key: &DatabaseKey) -> Result<Database> {
    Database::open(&mut &bytes[..], key.clone())
        .context("無法開啟 KDBX，請檢查主密碼、金鑰檔或檔案格式")
}

pub struct Store {
    pub form: Form,
    password: Zeroizing<String>,
    stamp: Mutex<[u8; 32]>,
}
pub struct Ticket(Form, hello::Protected);
impl Ticket {
    pub fn resume(&self, window: usize) -> Result<(Store, Vault)> {
        let data = self.1.unlock(window, &self.0.label())?;
        self.0
            .clone()
            .open(Zeroizing::new(std::str::from_utf8(&data)?.to_owned()))
    }
}
impl Store {
    pub fn enroll(&self, window: usize) -> Result<Ticket> {
        Ok(Ticket(
            self.form.clone(),
            hello::Protected::enroll(
                window,
                &self.form.label(),
                Zeroizing::new(self.password.as_bytes().to_vec()),
            )?,
        ))
    }
    pub fn export_copy(&self, path: &Path) -> Result<()> {
        let bytes = fs::read(&self.form.path)?;
        ensure!(
            self.fingerprint() == Some(Sha256::digest(&bytes).into()),
            "檔案已變更，請重新整理"
        );
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("無效的檔案路徑")?)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
        Ok(())
    }
    pub fn developer_snapshot(&self, vault: &Vault) -> Result<Vault> {
        let bytes = fs::read(&self.form.path)?;
        let stamp: [u8; 32] = Sha256::digest(&bytes).into();
        ensure!(self.fingerprint() == Some(stamp), "請先同步檔案");
        let fresh = project(&read(&bytes, &self.form.key(&self.password)?)?);
        ensure!(fresh.owner == vault.owner);
        Ok(fresh)
    }
    pub fn fingerprint(&self) -> Option<[u8; 32]> {
        self.stamp.try_lock().ok().map(|s| *s)
    }
    pub fn apply(&self, vault: &Vault, change: Change) -> Result<(Vault, Option<Uuid>)> {
        let mut stamp = self
            .stamp
            .lock()
            .map_err(|_| anyhow::anyhow!("請重新開啟保險庫"))?;
        let bytes = fs::read(&self.form.path).context("無法讀取原始檔案")?;
        let key = self.form.key(&self.password)?;
        let mut db = read(&bytes, &key)?;
        ensure!(
            db.root().id().uuid() == vault.owner,
            "路徑指向不同保險庫，請從帳號選單開啟另一個保險庫"
        );
        if let Change::RefreshDraft(id, ref folder) = change {
            let latest = project(&db);
            // The draft only updates editable fields. The database used for the next
            // write is loaded again, preserving unrelated metadata and binaries.
            if !id.is_nil() {
                let old = vault.get(id).context("找不到原始項目")?;
                let current = latest.get(id).context("原始項目已被移除，已保留草稿")?;
                let mut compare = current.clone();
                compare.groups = old.groups;
                ensure!(
                    old == &compare,
                    "這筆項目也被其他程式修改，無法合併。草稿仍在，請先保留需要的內容。"
                );
            }
            ensure!(
                folder.is_empty() || latest.folders.iter().any(|f| f.0 == *folder),
                "選取的群組已不存在，請更換群組"
            );
            *stamp = Sha256::digest(bytes).into();
            return Ok((latest, None));
        }
        if matches!(change, Change::Sync) {
            *stamp = Sha256::digest(bytes).into();
            return Ok((project(&db), None));
        }

        ensure!(
            Sha256::digest(&bytes)[..] == *stamp,
            "檔案已由其他程式修改，請取消編輯後重新整理"
        );
        if let Change::Files(id, crate::attachments::Operation::Export(name, path)) = change {
            crate::attachments::export(&db, id, &name, &path)?;
            return Ok((project(&db), Some(id)));
        }
        ensure!(
            self.form.write && matches!(db.config.version, DatabaseVersion::KDB4(0 | 1)),
            "此 KeePass 檔案為唯讀"
        );
        if let Change::Clean(keep, ref remove) = change {
            crate::review::validate(vault, &project(&db), keep, remove)?;
        }
        if let Change::Save(i) = &change
            && let Some(m) = &i.merge
        {
            crate::review::validate(vault, &project(&db), i.id, &[m.source])?;
        }
        db.upgrade().context("此版本僅支援讀取")?;
        let check = if let Change::Save(i) = &change {
            i.merge.clone()
        } else {
            None
        };
        let id = modify(&mut db, change)?;
        if let Some(m) = check {
            m.verify(
                project(&db)
                    .get(id.context("找不到項目")?)
                    .context("找不到項目")?,
            )?;
        }
        let (bytes, verified) = publish(&self.form.path, &db, &key, Some(&bytes))?;
        *stamp = Sha256::digest(bytes).into();
        Ok((project(&verified), id))
    }
}
// Stage on the same volume, check the encrypted round trip and recheck the
// source with concurrent writers excluded before replacing it.
fn publish(
    path: &Path,
    db: &Database,
    key: &DatabaseKey,
    old: Option<&[u8]>,
) -> Result<(Vec<u8>, Database)> {
    let dir = path.parent().context("無效的檔案路徑")?;
    let mut bytes = vec![];
    db.save(&mut bytes, key.clone()).context("無法加密 KDBX")?;
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(&bytes)?;
    staged.as_file().sync_all()?;
    let check = read(&fs::read(staged.path())?, key)?;
    ensure!(equivalent(db, &check), "重新開啟後資料不一致，已取消儲存");
    if let Some(original) = old {
        let mut file = File::options()
            .read(true)
            .share_mode(1 | 4)
            .open(path)
            .context("檔案正被使用，請關閉其他編輯器")?;
        let mut latest = vec![];
        file.read_to_end(&mut latest)?;
        ensure!(latest == original, "檔案已變更，請重新整理");
        let backup = path.with_extension(format!("{}.bak.kdbx", Uuid::new_v4()));
        let mut out = File::create_new(backup).context("無法建立加密備份")?;
        out.write_all(original)?;
        out.sync_all()?;
        // Windows requires the destination handle to be closed for replacement.
        drop(file);
        let tmp = staged.into_temp_path();
        let wide = |p: &Path| {
            std::os::windows::ffi::OsStrExt::encode_wide(p.as_os_str())
                .chain([0])
                .collect::<Vec<_>>()
        };
        let dest = wide(path);
        let src = wide(&tmp);
        for retry in 0..=3 {
            ensure!(fs::read(path)? == original, "檔案已變更，請重新整理");
            // Preserve Windows file ACLs. Both null-terminated path buffers live through the call.
            if unsafe {
                windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
                    dest.as_ptr(),
                    src.as_ptr(),
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                )
            } != 0
            {
                break;
            }
            // A short-lived scanner handle may deny deletion. Never retry other
            // ReplaceFile errors or reuse a changed destination or staging file.
            let err = std::io::Error::last_os_error();
            if retry == 3 || !matches!(err.raw_os_error(), Some(32 | 1175)) {
                return Err(err).context("無法取代原始檔案");
            }
            std::thread::sleep(std::time::Duration::from_millis(50 << retry));
            ensure!(fs::read(&tmp)? == bytes, "暫存檔已變更，已取消儲存");
        }
    } else {
        staged
            .persist_noclobber(path)
            .context("無法建立檔案，請選擇尚未使用的檔名")?;
    }
    Ok((bytes, check))
}

// KDBX history has no parent pointer. On reload the library associates every
// history version with the current group, including versions before a move.
fn equivalent(a: &Database, b: &Database) -> bool {
    if a == b {
        return true;
    }
    let mut expected = a.clone();
    for e in a.iter_all_entries() {
        let Some(other) = b.entry(e.id()) else {
            return false;
        };
        if other.history == e.history {
            continue;
        }
        let (Some(h), Some(k)) = (&e.history, &other.history) else {
            return false;
        };
        if h.get_entries().len() != k.get_entries().len() {
            return false;
        }
        for (index, (x, y)) in h.get_entries().iter().zip(k.get_entries()).enumerate() {
            if x.id() != y.id()
                || x.fields != y.fields
                || x.tags != y.tags
                || x.times != y.times
                || x.autotype != y.autotype
                || x.custom_data != y.custom_data
                || x.icon() != y.icon()
                || x.foreground_color != y.foreground_color
                || x.background_color != y.background_color
                || x.override_url != y.override_url
                || x.quality_check != y.quality_check
            {
                return false;
            }
            let (Some(p), Some(q)) = (e.historical(index), other.historical(index)) else {
                return false;
            };
            if p.previous_parent().map(|g| g.id()) != q.previous_parent().map(|g| g.id())
                || p.attachments_named().count() != q.attachments_named().count()
                || p.attachments_named()
                    .any(|(n, att)| q.attachment_by_name(n).is_none_or(|v| v.id() != att.id()))
            {
                return false;
            }
        }
        expected.entry_mut(e.id()).unwrap().history = other.history.clone();
    }
    &expected == b
}
fn modify(db: &mut Database, change: Change) -> Result<Option<Uuid>> {
    let root = db.root().id();
    match change {
        Change::Files(id, op) => {
            crate::attachments::modify(db, id, op)?;
            Ok(Some(id))
        }
        Change::Subfolder(id, name) => {
            let mut parent = db
                .group_mut(GroupId::from(Uuid::parse_str(&id)?))
                .context("找不到資料夾")?;
            parent.add_group().name = name;
            Ok(None)
        }
        Change::RenameFolder(id, name) => {
            db.group_mut(GroupId::from(Uuid::parse_str(&id)?))
                .context("找不到資料夾")?
                .name = name;
            Ok(None)
        }
        Change::DeleteFolder(id) => {
            let group = db
                .group_mut(GroupId::from(Uuid::parse_str(&id)?))
                .context("找不到資料夾")?;
            ensure!(
                group.entry_ids().next().is_none() && group.group_ids().next().is_none(),
                "資料夾已變更或非空"
            );
            ensure!(group.id() != root, "無法刪除根資料夾");
            group.remove();
            Ok(None)
        }
        Change::Folder(name) => {
            db.root_mut().add_group().name = name;
            Ok(None)
        }
        Change::Clean(keep, remove) => {
            for id in remove {
                modify(db, Change::Move(id, Action::Trash))?;
            }
            Ok(Some(keep))
        }
        Change::Move(id, action) => {
            let dest = match action {
                Action::Trash => {
                    ensure!(
                        db.meta.recyclebin_enabled != Some(false),
                        "此保險庫已停用垃圾桶"
                    );
                    if let Some(bin) = db.recycle_bin() {
                        bin.id()
                    } else {
                        let id = {
                            let mut r = db.root_mut();
                            let mut bin = r.add_group();
                            bin.name = "Recycle Bin".into();
                            bin.id()
                        };
                        db.meta.recyclebin_enabled = Some(true);
                        db.meta.recyclebin_uuid = Some(id.uuid());
                        db.meta.recyclebin_changed = Some(Times::now());
                        id
                    }
                }
                Action::Restore => db
                    .entry(id.into())
                    .and_then(|e| e.previous_parent().map(|g| g.id()))
                    .unwrap_or(root),
                _ => bail!("KeePass 不支援封存"),
            };
            db.entry_mut(id.into())
                .context("找不到項目")?
                .track_changes()
                .move_to(dest)?;
            Ok(None)
        }
        Change::Save(i) => {
            ensure!(matches!(i.kind, 1 | 2), "不支援此項目類型");
            let dest = if i.folder.is_empty() {
                root
            } else {
                GroupId::from(Uuid::parse_str(&i.folder)?)
            };
            let id = if i.id.is_nil() {
                db.group_mut(dest).context("找不到群組")?.add_entry().id()
            } else {
                i.id.into()
            };
            let moved = db.entry(id).is_some_and(|e| e.parent().id() != dest);
            let mut copies = Vec::new();
            let mut kpex = Vec::new();
            if let Some(m) = &i.merge {
                let source = db.entry(m.source.into()).context("找不到來源")?;
                if !m.keys.is_empty() {
                    ensure!(m.keys.len() == 1 && !i.has_passkey, "已有通行金鑰");
                    for (name, value) in &source.fields {
                        if crate::passkey::reserved(name) {
                            kpex.push((name.clone(), value.clone()));
                        }
                    }
                    ensure!(!kpex.is_empty(), "找不到通行金鑰");
                }
                let mut budget = 64 * 1024 * 1024usize;
                for (name, next) in &m.files {
                    let file = source.attachment_by_name(name).context("找不到附件")?;
                    let bytes = file.data.get();
                    budget = budget
                        .checked_sub(bytes.len())
                        .context("附件總大小超過 64 MiB")?;
                    copies.push((next.clone(), keepass::db::Value::protected(bytes.to_vec())));
                }
            }
            let mut entry = db.entry_mut(id).context("找不到項目")?;
            if let Some(m) = &i.merge
                && !m.history.is_empty()
            {
                let original = entry.fields.clone();
                let times = entry.times.clone();
                for (date, pw) in m.history.iter().rev() {
                    entry.set_protected("Password", pw.as_str());
                    entry.times.last_modification =
                        date.parse::<chrono::NaiveDateTime>().ok().or_else(|| {
                            chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S").ok()
                        });
                    let _ = entry.track_changes();
                }
                entry.fields = original;
                entry.times = times;
            }
            let mut e = entry.track_changes();
            for change in crate::attachments::prepare(&i)? {
                let original = i.attachments.get(change.index);
                let value = if let Some((name, _)) = original {
                    let original = e
                        .as_mut()
                        .as_ref()
                        .attachment_by_name(name)
                        .context("找不到附件")?
                        .data
                        .clone();
                    e.as_mut().remove_attachment_by_name(name);
                    Some(original)
                } else {
                    None
                };
                if !change.removed {
                    ensure!(
                        e.as_mut()
                            .as_ref()
                            .attachment_by_name(change.name)
                            .is_none(),
                        "已有同名附件"
                    );
                    let value = match change.data {
                        Some(mut bytes) => {
                            keepass::db::Value::protected(std::mem::take(&mut *bytes))
                        }
                        None => value.context("找不到附件")?,
                    };
                    e.add_attachment(change.name, value);
                }
            }
            if moved {
                e.move_to(dest)?;
            }
            if let Some(rows) = &i.editor_rows {
                use keepass::db::{CustomDataItem, CustomDataValue};
                if let Some(error) = rows.error(true, i.kind == 1) {
                    anyhow::bail!(error);
                }
                if rows.fields_changed(&i) {
                    for (name, _, _) in &i.custom {
                        ensure!(!crate::item_fields::reserved(name), "欄位名稱重複或無效");
                        e.fields.remove(name);
                    }
                    let mut order = Vec::new();
                    for f in &rows.fields {
                        let name = f.name.trim();
                        ensure!(!e.fields.contains_key(name), "欄位名稱重複或無效");
                        if f.kind == 1 {
                            e.set_protected(name, &f.value);
                        } else {
                            e.set_unprotected(name, &f.value);
                        }
                        order.push((name, f.kind));
                    }
                    e.custom_data.insert(
                        "Cwarden.Fields".into(),
                        CustomDataItem {
                            value: Some(CustomDataValue::String(serde_json::to_string(&order)?)),
                            ..Default::default()
                        },
                    );
                }
                if let Some(sites) = i.changed_sites() {
                    e.fields
                        .retain(|key, _| crate::item_fields::extra_index(key).is_none());
                    e.fields.remove("URL");
                    let mut rules = Vec::new();
                    for (n, (url, mode)) in sites.iter().enumerate() {
                        let key = if n == 0 {
                            "URL".to_owned()
                        } else {
                            format!("KP2A_URL_{n}")
                        };
                        e.set_protected(key, url);
                        rules.push(*mode);
                    }
                    e.custom_data.insert(
                        "Cwarden.Matches".into(),
                        CustomDataItem {
                            value: Some(CustomDataValue::String(serde_json::to_string(&rules)?)),
                            ..Default::default()
                        },
                    );
                }
            }
            for (k, v) in [
                ("Title", i.name.as_str()),
                ("Notes", &i.notes),
                ("UserName", i.get("username")),
                ("Password", i.get("password")),
                ("URL", i.get("uri")),
                ("otp", i.get("totp")),
            ] {
                if k == "URL" && i.editor_rows.is_some() {
                    continue;
                }
                if k == "otp"
                    && e.get("otp").is_none()
                    && let Some(original) = native_otp(&e)
                {
                    ensure!(v == original, "請在 KeePass 中編輯此項目的 TimeOtp 設定");
                    continue;
                }
                if (i.kind == 2 && !matches!(k, "Title" | "Notes"))
                    || e.get(k).unwrap_or_default() == v
                {
                    continue;
                }
                if matches!(k, "Password" | "otp")
                    || e.fields.get(k).is_some_and(|v| v.is_protected())
                {
                    e.set_protected(k, v);
                } else {
                    e.set_unprotected(k, v);
                }
            }
            for (name, value) in copies {
                ensure!(
                    e.as_mut().as_ref().attachment_by_name(&name).is_none(),
                    "附件已存在"
                );
                e.add_attachment(name, value);
            }
            if !kpex.is_empty() {
                ensure!(
                    !e.fields.keys().any(|k| crate::passkey::reserved(k)),
                    "已有通行金鑰"
                );
                e.fields.extend(kpex);
                if !e.tags.iter().any(|t| t == "Passkey") {
                    e.tags.push("Passkey".into());
                }
            }
            if let Some(edit) = &i.key_edit {
                edit.local(&mut e)?;
            }
            if i.kind == 2 {
                e.set_unprotected("Cwarden.Type", "Note");
            }
            e.tags.retain(|x| x != "Favorite");
            if i.favorite {
                e.tags.push("Favorite".into());
            }
            if let Some(value) = &i.api_key_update {
                i.api_key_index()?;
                ensure!(e.fields.get("api-key").is_some_and(|v| v.is_protected()));
                e.set_protected("api-key", value.as_str());
            }
            for (name, value, hidden) in &i.additions {
                ensure!(
                    !crate::passkey::reserved(name)
                        && !name.trim().is_empty()
                        && !e.fields.contains_key(name)
                        && !matches!(
                            name.as_str(),
                            "Title"
                                | "Notes"
                                | "Password"
                                | "UserName"
                                | "URL"
                                | "otp"
                                | "Cwarden.Type"
                        ),
                    "欄位名稱重複或無效"
                );
                if *hidden {
                    e.set_protected(name, value);
                } else {
                    e.set_unprotected(name, value);
                }
            }
            if i.id.is_nil() {
                entry.history = Some(Default::default());
            }
            Ok(Some(id.uuid()))
        }
        Change::Cloud(op) => {
            let crate::api::cloud::Operation::Import(import) = *op else {
                anyhow::bail!("僅支援 Bitwarden")
            };
            ensure!(import.folders.is_empty() && (1..=16).contains(&import.items.len()));
            let mut last = None;
            for item in import.items {
                ensure!(
                    item.id.is_nil()
                        && item.kind == 2
                        && item.folder.is_empty()
                        && item.additions.iter().any(|(k, _, h)| k == "api-key" && *h)
                );
                last = modify(db, Change::Save(Box::new(item)))?;
            }
            Ok(last)
        }
        Change::Sync | Change::RefreshDraft(..) => unreachable!(),
    }
}
// KeePass 2.x native TOTP fields. Preserve those fields verbatim on unrelated edits.
fn native_otp(e: &keepass::db::Entry) -> Option<String> {
    let secret = e
        .get("TimeOtp-Secret-Base32")?
        .replace([' ', '-'], "")
        .trim_end_matches('=')
        .to_ascii_uppercase();
    if !secret
        .bytes()
        .all(|b| b.is_ascii_uppercase() || matches!(b, b'2'..=b'7'))
    {
        return None;
    }
    let algorithm = match e.get("TimeOtp-Algorithm").unwrap_or("HMAC-SHA-1") {
        "HMAC-SHA-1" => "SHA1",
        "HMAC-SHA-256" => "SHA256",
        "HMAC-SHA-512" => "SHA512",
        _ => return None,
    };
    let period = e
        .get("TimeOtp-Period")
        .unwrap_or("30")
        .parse::<u32>()
        .ok()?;
    let digits = e.get("TimeOtp-Length").unwrap_or("6").parse::<u8>().ok()?;
    Some(format!(
        "otpauth://totp/KeePass?secret={secret}&algorithm={algorithm}&digits={digits}&period={period}"
    ))
}
fn project(db: &Database) -> Vault {
    let root = db.root().id();
    let mut v = Vault {
        owner: root.uuid(),
        local: true,
        ..Default::default()
    };
    let mut trash = std::collections::HashSet::new();
    for g in db.iter_all_groups() {
        if g.id() == root {
            continue;
        }
        let mut path = vec![];
        let mut id = g.id();
        while id != root {
            if Some(id.uuid()) == db.meta.recyclebin_uuid {
                trash.insert(g.id());
                break;
            }
            let Some(group) = db.group(id) else { break };
            path.push(group.name.clone());
            let Some(p) = group.parent() else { break };
            id = p.id();
        }
        path.reverse();
        if !trash.contains(&g.id()) {
            v.folders
                .push((g.id().uuid().to_string(), path.join(" / ")));
        }
    }
    for e in db.iter_all_entries() {
        let mut i = Item::new();
        i.id = e.id().uuid();
        i.modified = e.times.last_modification;
        i.attachments = e
            .attachments_named()
            .map(|(name, data)| (name.to_owned(), data.data.get().len()))
            .collect();
        i.attachments.sort();
        i.name = e.get_title().unwrap_or("未命名").into();
        i.notes = e.get("Notes").unwrap_or_default().into();
        let parent = e.parent().id();
        if parent != root {
            i.folder = parent.uuid().to_string();
        }
        i.deleted = trash.contains(&parent);
        if e.get("Cwarden.Type") == Some("Note") {
            i.kind = 2;
        }
        i.favorite = e.tags.iter().any(|x| x == "Favorite");
        for (field, key) in [
            ("username", "UserName"),
            ("password", "Password"),
            ("uri", "URL"),
            ("totp", "otp"),
        ] {
            if let Some(x) = e.get(key) {
                i.data.insert(field, x.into());
            }
        }
        if !i.data.contains_key("totp")
            && let Some(otp) = native_otp(&e)
        {
            i.data.insert("totp", otp);
        }
        i.expired = e.times.expires == Some(true) && e.times.expiry <= Times::now();
        let metadata = |key: &str| match e.custom_data.get(key)?.value.as_ref()? {
            keepass::db::CustomDataValue::String(s) => Some(s.as_str()),
            _ => None,
        };
        let rules: Vec<Option<u64>> = metadata("Cwarden.Matches")
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let order: Vec<(String, u64)> = metadata("Cwarden.Fields")
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        if i.kind == 1 {
            if let Some(url) = e.get_url().filter(|s| !s.is_empty()) {
                i.sites.push((url.into(), rules.first().copied().flatten()));
            }
            let mut extra: Vec<_> = e
                .fields
                .iter()
                .filter_map(|(k, v)| Some((crate::item_fields::extra_index(k)?, v.get())))
                .collect();
            extra.sort_by_key(|(n, _)| *n);
            for (n, url) in extra {
                i.sites.push((url.clone(), rules.get(n).copied().flatten()));
            }
        }
        i.has_passkey = e.fields.keys().any(|name| crate::passkey::reserved(name));
        if i.has_passkey
            && (e.times.expires != Some(true) || e.times.expiry > Times::now())
            && let Ok(c) = crate::passkey::Credential::local(&e)
        {
            i.passkeys.push(c);
        }
        for (k, value) in &e.fields {
            if crate::item_fields::reserved(k) {
                continue;
            }
            if !matches!(
                k.as_str(),
                "Title" | "Notes" | "UserName" | "Password" | "URL" | "otp" | "Cwarden.Type"
            ) {
                i.custom.push((
                    k.clone(),
                    value.get().clone(),
                    value.is_protected()
                        || k.starts_with("TimeOtp-Secret")
                        || k.starts_with("HmacOtp-Secret"),
                ));
            }
        }
        let pos = |name: &str| {
            order
                .iter()
                .position(|(n, _)| n == name)
                .unwrap_or(usize::MAX)
        };
        i.custom
            .sort_by(|a, b| pos(&a.0).cmp(&pos(&b.0)).then(a.0.cmp(&b.0)));
        i.custom_types = i
            .custom
            .iter()
            .map(|(name, v, hidden)| {
                if *hidden {
                    1
                } else if order.get(pos(name)).is_some_and(|x| x.1 == 2)
                    && matches!(v.as_str(), "true" | "false")
                {
                    2
                } else {
                    0
                }
            })
            .collect();
        // A previous version with the same password is evidence that the
        // password was already in use then. Don't infer age from creation alone.
        if i.kind == 1 && !i.get("password").is_empty() {
            let mut since = i.modified;
            if let Some(history) = &e.history {
                for prior in history.get_entries() {
                    if prior.get_password() != Some(i.get("password")) {
                        break;
                    }
                    if let Some(at) = prior.times.last_modification {
                        since = Some(at)
                    }
                }
            }
            i.password_since =
                since.map(|t| t.and_utc().with_timezone(&chrono::Local).date_naive());
        }
        if let Some(history) = &e.history {
            let mut last = i.get("password").to_owned();
            for prev in history.get_entries() {
                if let Some(p) = prev.get_password()
                    && p != last
                    && !p.is_empty()
                {
                    i.history.push((
                        prev.times
                            .last_modification
                            .map(|d| d.to_string())
                            .unwrap_or_default(),
                        p.into(),
                    ));
                    last = p.into();
                }
            }
        }
        v.items.push(i);
    }
    v.index();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn password_age_stops_at_the_last_change() {
        let mut db = Database::new();
        let at = |year| {
            chrono::NaiveDate::from_ymd_opt(year, 6, 12)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap()
        };
        {
            let mut root = db.root_mut();
            let mut entry = root.add_entry();
            entry.set_protected("Password", "original");
            entry.times.last_modification = Some(at(2018));
            entry.edit_tracking(|e| e.set_protected("Password", "other"));
            entry.times.last_modification = Some(at(2020));
            entry.edit_tracking(|e| e.set_protected("Password", "original"));
            entry.times.last_modification = Some(at(2021));
            entry.edit_tracking(|e| e.set_unprotected("Title", "renamed"));
            entry.times.last_modification = Some(at(2025));
        }
        let vault = project(&db);
        assert_eq!(
            vault.items[0].password_since,
            Some(
                at(2021)
                    .and_utc()
                    .with_timezone(&chrono::Local)
                    .date_naive()
            )
        );
        assert_eq!(vault.items[0].modified, Some(at(2025)));
    }
    #[test]
    fn folder_commands() -> Result<()> {
        let mut db = Database::new();
        modify(&mut db, Change::Folder("Dev".into()))?;
        let parent = project(&db).folders[0].0.clone();
        modify(&mut db, Change::Subfolder(parent.clone(), "Git".into()))?;
        let child = project(&db)
            .folders
            .into_iter()
            .find(|f| f.1 == "Dev / Git")
            .unwrap()
            .0;
        assert!(modify(&mut db, Change::DeleteFolder(parent.clone())).is_err());
        modify(&mut db, Change::RenameFolder(child.clone(), "Tools".into()))?;
        assert!(project(&db).folders.iter().any(|f| f.1 == "Dev / Tools"));
        modify(&mut db, Change::DeleteFolder(child))?;
        assert_eq!(project(&db).folders.len(), 1);
        Ok(())
    }
    #[test]
    fn native_code_and_groups() -> Result<()> {
        let mut db = Database::new();
        let id = {
            let mut root = db.root_mut();
            let mut folder = root.add_group();
            folder.name = "Web".into();
            let mut e = folder.add_entry();
            e.set_unprotected("Title", "OTP");
            e.set_protected("TimeOtp-Secret-Base32", "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP");
            e.id()
        };
        let v = project(&db);
        let mut i = v.get(id.uuid()).unwrap().clone();
        assert!(crate::tools::otp(i.get("totp")).is_some());
        assert_eq!(v.folders[0].1, "Web");
        i.favorite = true;
        modify(&mut db, Change::Save(Box::new(i)))?;
        assert!(db.entry(id).unwrap().get("otp").is_none());
        Ok(())
    }
    #[test]
    fn external_database() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("interop.kdbx");
        fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
        let form = Form {
            path: path.clone(),
            write: true,
            ..Default::default()
        };
        let (store, v) = form.open(Zeroizing::new("test-interop".into()))?;
        let mut i = v
            .items
            .iter()
            .find(|i| i.name == "Example")
            .unwrap()
            .clone();
        assert_eq!(i.get("password"), "secret-1");
        assert!(
            i.custom
                .iter()
                .any(|x| x.0 == "custom" && x.1 == "preserved" && x.2)
        );
        i.data.insert("password", "secret-2".into());
        let (v, id) = store.apply(&v, Change::Save(Box::new(i)))?;
        assert_eq!(v.get(id.unwrap()).unwrap().history[0].1, "secret-1");
        if std::env::var_os("BLOODWARDEN_INTEROP_TEST").is_some() {
            fs::copy(path, ".build/interop-edited.kdbx")?;
        }
        Ok(())
    }
    #[test]
    fn kpex_passkey() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let form = Form {
            path: dir.path().join("passkey.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        };
        let pass = || Zeroizing::new("test passkey".to_string());
        let (store, v) = form.open(pass())?;
        let mut op = crate::passkey::fixture();
        let origin = "https://login.example.org";
        let (item, _) = op.register(origin, true)?;
        let (_, id) = store.apply(&v, Change::Save(Box::new(item)))?;
        let (store, v) = store.form.clone().open(pass())?;
        let mut item = v.get(id.unwrap()).unwrap().clone();
        assert!(item.custom.is_empty());
        op.create = false;
        op.assertion(origin, &item.passkeys[0])?;
        item.key_edit = Some(crate::passkey::Edit::Remove(0));
        let (v, _) = store.apply(&v, Change::Save(Box::new(item)))?;
        assert!(!v.get(id.unwrap()).unwrap().has_passkey);
        Ok(())
    }
    #[test]
    fn duplicate_cleanup_preserves_unchecked_and_can_restore() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let form = Form {
            path: dir.path().join("duplicates.kdbx"),
            create: true,
            write: true,
            ..Default::default()
        };
        let (store, mut v) = form.open(Zeroizing::new("test".into()))?;
        let mut ids = vec![];
        for n in 0..4 {
            let mut i = Item::new();
            i.name = format!("Copy {n}");
            i.data.insert("uri", "https://example.org".into());
            i.data.insert("username", "tester".into());
            i.data.insert("password", format!("test password {n}"));
            let (next, id) = store.apply(&v, Change::Save(Box::new(i)))?;
            ids.push(id.unwrap());
            v = next;
        }
        assert!(
            store
                .apply(&v, Change::Clean(ids[0], vec![ids[0]]))
                .is_err()
        );
        let (v, selected) = store.apply(&v, Change::Clean(ids[0], vec![ids[1], ids[2]]))?;
        assert_eq!(selected, Some(ids[0]));
        for (n, id) in ids.iter().enumerate() {
            assert_eq!(v.get(*id).unwrap().deleted, n == 1 || n == 2);
        }
        let (v, _) = store.apply(&v, Change::Move(ids[1], Action::Restore))?;
        assert!(!v.get(ids[1]).unwrap().deleted);
        assert_eq!(v.get(ids[1]).unwrap().get("password"), "test password 1");
        Ok(())
    }
    #[test]
    fn file_roundtrip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let keyfile = dir.path().join("test.key");
        fs::write(&keyfile, [37; 32])?;
        let form = Form {
            path: dir.path().join("test.kdbx"),
            keyfile,
            create: true,
            write: true,
        };
        let pass = || Zeroizing::new("Cwarden fixture".to_string());
        let (store, v) = form.clone().open(pass())?;
        let copy = dir.path().join("Backup.kdbx");
        store.export_copy(&copy)?;
        assert_eq!(fs::read(&copy)?, fs::read(&form.path)?);
        assert!(store.export_copy(&copy).is_err());
        assert!(form.open(pass()).is_err());
        let mut i = Item::new();
        i.name = "Entry".into();
        i.data.insert("password", "test-password".into());
        i.additions.push(("Custom".into(), "Value".into(), true));
        let (v, id) = store.apply(&v, Change::Save(Box::new(i)))?;
        let id = id.unwrap();
        let i = v.get(id).unwrap();
        assert_eq!(i.custom[0].1, "Value");
        assert!(i.custom[0].2);
        let mut f = store.form.clone();
        f.write = false;
        let (ro, v) = f.clone().open(pass())?;
        assert!(ro.apply(&v, Change::Folder("test".into())).is_err());
        f.keyfile.clear();
        assert!(f.open(pass()).is_err());
        let (v, _) = store.apply(&v, Change::Move(id, Action::Trash))?;
        assert!(v.get(id).unwrap().deleted);
        let (v, _) = store.apply(&v, Change::Move(id, Action::Restore))?;
        assert!(!v.get(id).unwrap().deleted);
        let backup = fs::read_dir(dir.path())?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().ends_with(".bak.kdbx"))
            .unwrap();
        let old = fs::read(backup.path())?;
        fs::write(&store.form.path, &old)?;
        assert!(store.apply(&v, Change::Folder("conflict".into())).is_err());
        assert_eq!(fs::read(&store.form.path)?, old);
        Ok(())
    }
}
