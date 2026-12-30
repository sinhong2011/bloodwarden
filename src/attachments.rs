//! Only names and sizes enter the browser model. Read bytes from the
//! authenticated database on demand, never launch a file or derive its destination.
use anyhow::{Context, Result, ensure};
use keepass::{
    Database,
    db::{Times, Value},
};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;
use zeroize::Zeroizing;

pub enum Operation {
    Add(Vec<PathBuf>),
    Rename(String, String),
    Remove(String),
    Export(String, PathBuf),
}
pub enum Prompt {
    Rename(String, String),
    Remove(String),
}
#[derive(Debug)]
pub struct PartialSave;
impl std::fmt::Display for PartialSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(crate::lang::tr(
            "項目已儲存，附件未全部確認。請重新同步並檢查附件。",
        ))
    }
}

// The first N rows correspond to the original N attachments. Keep removed
// originals in place so undo and server-side deletes always use the same ID.
#[derive(Clone, PartialEq)]
pub struct Row {
    pub name: String,
    pub rename_from: Option<String>,
    pub removed: bool,
    pub file: Option<Chosen>,
}
#[derive(Clone, PartialEq)]
pub struct Chosen {
    pub path: PathBuf,
    pub len: u64,
    modified: std::time::SystemTime,
}
impl Row {
    pub fn existing(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            removed: false,
            file: None,
            rename_from: None,
        }
    }
    pub fn choose(path: PathBuf) -> Result<Self> {
        let meta = path.symlink_metadata()?;
        ensure!(meta.is_file(), "請選取一般檔案");
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .context("附件名稱無效")?
            .to_owned();
        Ok(Self {
            name,
            removed: false,
            file: Some(Chosen {
                path,
                len: meta.len(),
                modified: meta.modified()?,
            }),
            rename_from: None,
        })
    }
}
pub struct Prepared<'a> {
    pub index: usize,
    pub name: &'a str,
    pub data: Option<Zeroizing<Vec<u8>>>,
    pub removed: bool,
}
const LIMIT: u64 = 64 * 1024 * 1024;
pub fn invalid(item: &crate::Item) -> Option<&'static str> {
    let mut seen = std::collections::HashSet::new();
    let mut budget = LIMIT;
    for (idx, row) in item.staged_files.iter().enumerate() {
        if row.removed {
            continue;
        }
        let changed =
            row.file.is_some() || item.attachments.get(idx).is_none_or(|a| a.0 != row.name);
        if changed && !safe_name(&row.name) {
            return Some("附件名稱無效");
        }
        if !seen.insert(&row.name)
            || (changed
                && item
                    .attachments
                    .iter()
                    .enumerate()
                    .any(|(j, a)| j != idx && a.0 == row.name))
        {
            return Some("已有同名附件");
        }
        if let Some(file) = &row.file {
            if file.len > budget {
                return Some("附件總大小超過 64 MiB");
            }
            budget -= file.len;
        }
    }
    None
}
pub fn prepare(item: &crate::Item) -> Result<Vec<Prepared<'_>>> {
    if let Some(msg) = invalid(item) {
        anyhow::bail!(msg);
    }
    let mut changes = Vec::new();
    for (index, row) in item.staged_files.iter().enumerate() {
        let original = item.attachments.get(index);
        let data = if row.removed {
            ensure!(original.is_some(), "找不到附件");
            None
        } else if let Some(file) = &row.file {
            let mut bytes = Zeroizing::new(Vec::new());
            ensure!(file.path.symlink_metadata()?.is_file(), "請選取一般檔案");
            let mut f = File::open(&file.path).context("無法開啟附件")?;
            ensure!(f.metadata()?.is_file(), "請選取一般檔案");
            (&mut f).take(file.len + 1).read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() as u64 == file.len && f.metadata()?.modified()? == file.modified,
                "附件已變更，請重新選取"
            );
            Some(bytes)
        } else {
            if original.context("找不到附件")?.0 == row.name {
                continue;
            }
            None
        };
        changes.push(Prepared {
            index,
            name: &row.name,
            data,
            removed: row.removed,
        });
    }
    Ok(changes)
}
pub fn safe_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    !stem.is_empty()
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()))
}
pub fn size(n: usize) -> String {
    if n >= 1048576 {
        format!("{:.1} MB", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{:.1} KB", n as f64 / 1024.)
    } else {
        format!("{n} B")
    }
}
pub fn export(db: &Database, id: Uuid, name: &str, dest: &Path) -> Result<()> {
    let entry = db.entry(id.into()).context("找不到項目")?;
    let data = entry.attachment_by_name(name).context("找不到附件")?;
    write_new(dest, data.data.get())
}
pub fn write_new(dest: &Path, data: &[u8]) -> Result<()> {
    ensure!(
        dest.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(safe_name),
        "請選擇有效的檔名"
    );
    let mut out = File::create_new(dest).context("無法建立檔案，請選擇尚未使用的檔名")?;
    if let Err(e) = out.write_all(data).and_then(|_| out.sync_all()) {
        drop(out);
        let _ = std::fs::remove_file(dest);
        return Err(e).context("附件匯出失敗");
    }
    Ok(())
}
pub fn modify(db: &mut Database, id: Uuid, action: Operation) -> Result<()> {
    let mut entry = db.entry_mut(id.into()).context("找不到項目")?;
    let mut e = entry.track_changes();
    match action {
        Operation::Add(paths) => {
            let mut budget = 64 * 1024 * 1024_u64;
            ensure!(!paths.is_empty(), "請選擇附件");
            for path in paths {
                let name = path
                    .file_name()
                    .and_then(|a| a.to_str())
                    .filter(|s| safe_name(s))
                    .context("附件檔名無效")?;
                ensure!(
                    e.as_mut().as_ref().attachment_by_name(name).is_none(),
                    crate::lang::localized!(
                        "附件「{name}」已存在，請先重新命名",
                        "An attachment named “{name}” already exists. Rename it first.",
                        "附件“{name}”已存在，请先重命名"
                    )
                );
                let mut data = Zeroizing::new(Vec::new());
                let file = File::open(&path).context("無法開啟附件")?;
                ensure!(file.metadata()?.is_file(), "請選取一般檔案");
                file.take(budget + 1).read_to_end(&mut data)?;
                budget = budget
                    .checked_sub(data.len() as u64)
                    .context("每次新增附件的總大小上限為 64 MB")?;
                e.add_attachment(name, Value::protected(std::mem::take(&mut *data)));
            }
        }
        Operation::Rename(old, new) => {
            ensure!(safe_name(&new), "請輸入有效的檔名");
            let data = {
                let m = e.as_mut();
                let r = m.as_ref();
                ensure!(r.attachment_by_name(&new).is_none(), "已有同名附件");
                r.attachment_by_name(&old)
                    .context("找不到附件")?
                    .data
                    .clone()
            };
            e.as_mut().remove_attachment_by_name(&old);
            e.add_attachment(new, data);
        }
        Operation::Remove(name) => {
            ensure!(
                e.as_mut().as_ref().attachment_by_name(&name).is_some(),
                "找不到附件"
            );
            e.as_mut().remove_attachment_by_name(&name);
        }
        Operation::Export(..) => anyhow::bail!("匯出不應變更保險庫"),
    }
    e.times.last_modification = Some(Times::now());
    Ok(())
}

#[cfg(test)]
pub fn staged_roundtrip(
    v: &crate::Vault,
    apply: impl Fn(&crate::Vault, crate::Change) -> Result<(crate::Vault, Option<Uuid>)>,
    created: &mut Option<Uuid>,
) -> Result<()> {
    use crate::{Change, Item};
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("test.bin");
    std::fs::write(&path, [0, 7, 255])?;
    let mut i = Item::new();
    i.name = format!("Attachment test {}", Uuid::new_v4());
    let row = Row::choose(path.clone())?;
    i.staged_files = vec![row.clone(), row];
    ensure!(prepare(&i).is_err());
    i.staged_files[1].name = "second.bin".into();
    let (v, id) = apply(v, Change::Save(Box::new(i)))?;
    *created = id;
    let id = id.context("missing id")?;
    let mut i = v.get(id).context("missing created item")?.clone();
    ensure!(i.attachments.len() == 2);
    std::fs::write(&path, [9, 1])?;
    for (name, _) in &i.attachments {
        i.staged_files.push(if name == "test.bin" {
            Row::choose(path.clone())?
        } else {
            Row::existing("renamed.bin")
        });
    }
    let (v, _) = apply(&v, Change::Save(Box::new(i)))?;
    let mut i = v.get(id).context("missing edit")?.clone();
    ensure!(i.attachments.len() == 2 && i.attachments.iter().any(|a| a.0 == "renamed.bin"));
    let dest = tmp.path().join("out.bin");
    apply(
        &v,
        Change::Files(id, Operation::Export("test.bin".into(), dest.clone())),
    )?;
    ensure!(std::fs::read(dest)? == [9, 1]);
    i.staged_files = i
        .attachments
        .iter()
        .map(|a| Row {
            removed: true,
            ..Row::existing(&a.0)
        })
        .collect();
    let (v, _) = apply(&v, Change::Save(Box::new(i)))?;
    ensure!(v.get(id).unwrap().attachments.is_empty());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Change, local::Form};
    #[test]
    fn staged_keepass() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("staged.kdbx");
        std::fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
        let (s, v) = Form {
            path,
            write: true,
            ..Default::default()
        }
        .open(Zeroizing::new("test-interop".into()))?;
        staged_roundtrip(&v, |v, c| s.apply(v, c), &mut None)
    }
    #[test]
    fn external_attachments() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("vault.kdbx");
        std::fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
        let mut form = Form {
            path: path.clone(),
            write: true,
            ..Default::default()
        };
        let pass = || Zeroizing::new("test-interop".into());
        let (store, v) = form.clone().open(pass())?;
        let id = v.items.iter().find(|e| e.name == "Example").unwrap().id;
        assert_eq!(v.get(id).unwrap().attachments[0], ("sample.txt".into(), 7));
        let edit = |op| Change::Files(id, op);
        let before = std::fs::read(&path)?;
        let bin = temp.path().join("new.bin");
        std::fs::write(&bin, [0, 255, 13, 37])?;
        assert!(
            store
                .apply(&v, edit(Operation::Add(vec![bin.clone(), bin.clone()])))
                .is_err()
        );
        assert!(
            store
                .apply(
                    &v,
                    edit(Operation::Rename("sample.txt".into(), "../file".into()))
                )
                .is_err()
        );
        assert_eq!(before, std::fs::read(&path)?);
        let (v, _) = store.apply(&v, edit(Operation::Add(vec![bin])))?;
        assert_eq!(v.get(id).unwrap().attachments.len(), 2);
        let (v, _) = store.apply(
            &v,
            edit(Operation::Rename("new.bin".into(), "報表.bin".into())),
        )?;
        let (v, _) = store.apply(&v, edit(Operation::Remove("sample.txt".into())))?;
        assert_eq!(v.get(id).unwrap().attachments, vec![("報表.bin".into(), 4)]);
        form.write = false;
        let (ro, v) = form.open(pass())?;
        let out = temp.path().join("copy.bin");
        let export = || edit(Operation::Export("報表.bin".into(), out.clone()));
        ro.apply(&v, export())?;
        assert_eq!(std::fs::read(&out)?, [0, 255, 13, 37]);
        assert!(ro.apply(&v, export()).is_err());
        assert!(
            ro.apply(&v, edit(Operation::Remove("報表.bin".into())))
                .is_err()
        );
        if std::env::var_os("BLOODWARDEN_INTEROP_TEST").is_some() {
            std::fs::copy(path, ".build/attachments.kdbx")?;
        }
        Ok(())
    }
}
