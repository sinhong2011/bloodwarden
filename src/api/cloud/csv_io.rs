//! Bitwarden personal CSV. This format is deliberately plaintext.
use super::*;
const HEADER: [&str; 11] = [
    "folder",
    "favorite",
    "type",
    "name",
    "notes",
    "fields",
    "reprompt",
    "login_uri",
    "login_username",
    "login_password",
    "login_totp",
];

pub fn export_csv(v: &Vault, only: Option<Uuid>) -> Result<Zeroizing<Vec<u8>>> {
    let mut out = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    out.write_record(HEADER)?;
    let mut count = 0;
    for i in v.items.iter().filter(|i| {
        i.personal() && !i.deleted && matches!(i.kind, 1 | 2) && only.is_none_or(|x| x == i.id)
    }) {
        let folder = v
            .folders
            .iter()
            .find(|(id, _)| id == &i.folder)
            .map_or("", |(_, n)| n.as_str());
        let custom = custom(i)
            .iter()
            .map(|(n, x, _)| format!("{n}: {x}"))
            .collect::<Vec<_>>()
            .join("\n");
        let urls = if i.sites.is_empty() {
            i.get("uri").to_string()
        } else {
            i.sites
                .iter()
                .map(|s| s.0.as_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        out.write_record([
            folder,
            if i.favorite { "1" } else { "" },
            if i.kind == 1 { "login" } else { "note" },
            &i.name,
            &i.notes,
            &custom,
            "0",
            &urls,
            i.get("username"),
            i.get("password"),
            i.get("totp"),
        ])?;
        count += 1;
    }
    ensure!(count > 0, "沒有可匯出的登入或安全筆記");
    Ok(Zeroizing::new(out.into_inner()?))
}
pub fn parse_csv(bytes: &[u8], v: &Vault) -> Result<Import> {
    ensure!(bytes.len() <= 32 * 1024 * 1024, "檔案超過 32 MB");
    let mut rdr = csv::ReaderBuilder::new().from_reader(bytes);
    let headers = rdr.headers()?.clone();
    let col = |key: &str| {
        headers
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(key))
    };
    ensure!(
        ["type", "name", "login_uri"]
            .iter()
            .all(|k| col(k).is_some())
            && col("collections").is_none(),
        "請選擇 Bitwarden 個人 CSV"
    );
    let mut out = Import {
        items: vec![],
        folders: HashMap::new(),
        skipped: 0,
    };
    let mut seen = std::collections::HashSet::new();
    for (idx, row) in rdr.records().enumerate() {
        ensure!(idx < 10000, "每次最多匯入 10000 筆");
        let row = row.with_context(|| {
            crate::lang::localized!(
                "CSV 第 {} 筆格式錯誤",
                "Invalid CSV record {}",
                "CSV 第 {} 条格式错误",
                idx + 1
            )
        })?;
        let get = |k: &str| col(k).and_then(|j| row.get(j)).unwrap_or("");
        let kind = match get("type").trim() {
            "login" => 1,
            "note" => 2,
            _ => {
                out.skipped += 1;
                continue;
            }
        };
        if get("name").trim().is_empty()
            || !matches!(get("reprompt"), "" | "0")
            || !seen.insert(row.iter().map(str::to_owned).collect::<Vec<_>>())
        {
            out.skipped += 1;
            continue;
        }
        let mut item = Item {
            kind,
            name: get("name").into(),
            notes: get("notes").into(),
            favorite: matches!(get("favorite"), "1" | "true"),
            ..Item::new()
        };
        if !get("folder").trim().is_empty() {
            item.folder = get("folder").into();
            out.folders.insert(item.folder.clone(), item.folder.clone());
        }
        if kind == 1 {
            for key in ["username", "password", "totp"] {
                item.data.insert(key, get(&format!("login_{key}")).into());
            }
            item.sites = get("login_uri")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|u| (u.into(), None))
                .collect();
            if let Some((url, _)) = item.sites.first() {
                item.data.insert("uri", url.clone());
            }
        }
        for line in get("fields").lines().filter(|s| !s.is_empty()) {
            if let Some((name, val)) = line.split_once(':')
                && !name.trim().is_empty()
            {
                item.additions.push((
                    name.into(),
                    val.strip_prefix(' ').unwrap_or(val).into(),
                    true,
                ));
            } else if let Some((_, val, _)) = item.additions.last_mut() {
                val.push('\n');
                val.push_str(line);
            } else {
                item.additions.push(("Field".into(), line.into(), true));
            }
        }
        if v.items.iter().any(|old| {
            old.personal()
                && !old.deleted
                && old.kind == kind
                && old.name == item.name
                && old.notes == item.notes
                && ["username", "password", "totp", "uri"]
                    .iter()
                    .all(|key| old.get(key) == item.get(key))
                && old
                    .sites
                    .iter()
                    .map(|s| &s.0)
                    .eq(item.sites.iter().map(|s| &s.0))
                && old.favorite == item.favorite
                && custom(old)
                    .iter()
                    .map(|(k, v, _)| (k, v))
                    .eq(item.additions.iter().map(|(k, v, _)| (k, v)))
                && v.folders
                    .iter()
                    .find(|(id, _)| id == &old.folder)
                    .map_or("", |(_, n)| n.as_str())
                    == item.folder
        }) {
            out.skipped += 1;
        } else {
            out.items.push(item);
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_roundtrip() -> Result<()> {
        let mut v = Vault::default();
        let mut i = Item {
            name: "Test, \"中文\"".into(),
            notes: "foo\nbar".into(),
            favorite: true,
            ..Item::new()
        };
        i.data.insert("password", " ,\n秘密\" ".into());
        i.sites.push(("https://a.example".into(), None));
        i.sites.push(("https://b.example".into(), None));
        v.items.push(i);
        v.items.push(Item {
            name: "Note".into(),
            kind: 2,
            notes: "line 1\r\nline 2".into(),
            ..Item::new()
        });
        let rows = parse_csv(&export_csv(&v, None)?, &Vault::default())?.items;
        ensure!(
            rows.len() == 2
                && rows[0].get("password") == v.items[0].get("password")
                && rows[0].sites == v.items[0].sites
                && rows[1].notes == v.items[1].notes
        );
        Ok(())
    }
}
