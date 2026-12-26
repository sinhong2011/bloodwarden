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
                    "附件「{name}」已存在，請先重新命名"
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
mod tests {
    use super::*;
    use crate::{Change, local::Form};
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
        if std::env::var_os("CWARDEN_INTEROP_TEST").is_some() {
            std::fs::copy(path, ".build/attachments.kdbx")?;
        }
        Ok(())
    }
}
