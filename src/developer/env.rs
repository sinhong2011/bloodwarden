//! Literal .env migration only. No expansion, shell execution, value previews or source writes.
use super::*;
use std::{collections::HashSet, io::Read, os::windows::fs::OpenOptionsExt, path::Path};
const MAX: u64 = 256 * 1024;
pub(crate) struct Entry {
    pub name: String,
    pub selected: bool,
    value: Option<Zeroizing<String>>,
}
impl Entry {
    pub fn available(&self) -> bool {
        self.value.is_some()
    }
}
pub(super) fn read(path: &Path) -> Result<Vec<Entry>> {
    let file = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    ensure!(meta.is_file() && (1..=MAX).contains(&meta.len()));
    let mut data = Zeroizing::new(String::new());
    file.take(MAX + 1).read_to_string(&mut data)?;
    ensure!(data.len() as u64 == meta.len());
    parse(&data)
}
pub(crate) fn parse(text: &str) -> Result<Vec<Entry>> {
    ensure!(text.len() <= MAX as usize && !text.contains(['\0', '\u{2028}', '\u{2029}']));
    let mut names = HashSet::new();
    let mut out = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        ensure!(!line.contains('\r'));
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export ")
            .or_else(|| line.strip_prefix("export\t"))
            .unwrap_or(line);
        let (name, raw) = line.split_once('=').context("assignment")?;
        let name = name.trim();
        let upper = name.to_ascii_uppercase();
        ensure!(
            out.len() < 256
                && (1..=128).contains(&name.len())
                && !name.as_bytes()[0].is_ascii_digit()
                && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                && names.insert(upper.clone())
        );
        let value = literal(raw.trim())?.filter(|s| {
            profile::variable(name)
                && !s.is_empty()
                && s.len() <= 32768
                && !s.starts_with("triwarden://vault/")
                && !s.starts_with("cwarden://vault/")
                && !s.starts_with("bloodwarden://vault/")
        });
        let selected = value.is_some()
            && ![
                "PUBLIC_",
                "NEXT_PUBLIC_",
                "VITE_",
                "EXPO_PUBLIC_",
                "REACT_APP_",
                "NUXT_PUBLIC_",
            ]
            .iter()
            .any(|k| upper.starts_with(k))
            && !["PUBLISHABLE", "ANON_KEY", "PUBLIC_KEY"]
                .iter()
                .any(|k| upper.contains(k));
        out.push(Entry {
            name: name.into(),
            selected,
            value,
        });
    }
    ensure!(!out.is_empty());
    Ok(out)
}
fn literal(raw: &str) -> Result<Option<Zeroizing<String>>> {
    let mut chars = raw.chars();
    if let Some(q @ ('\'' | '"')) = chars.next() {
        let mut value = Zeroizing::new(String::new());
        let mut ok = true;
        while let Some(ch) = chars.next() {
            if ch == q {
                let tail = chars.as_str();
                ensure!(
                    tail.is_empty()
                        || tail.starts_with(char::is_whitespace)
                            && tail.trim_start().starts_with('#')
                );
                return Ok(ok.then_some(value));
            }
            if q == '"' && ch == '\\' {
                let esc = chars.next().context("escape")?;
                value.push(match esc {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '\\' | '"' => esc,
                    _ => {
                        ok = false;
                        continue;
                    }
                });
            } else {
                if q == '"' && matches!(ch, '$' | '`') {
                    ok = false
                }
                value.push(ch);
            }
        }
        anyhow::bail!("quote")
    }
    let s = raw
        .match_indices('#')
        .find(|(i, _)| raw[..*i].ends_with(char::is_whitespace))
        .map_or(raw, |(i, _)| raw[..i].trim_end());
    Ok(
        (!s.contains(|c: char| c.is_whitespace() || "$`\\;|&<>()\"'".contains(c)))
            .then(|| Zeroizing::new(s.into())),
    )
}
pub(super) fn selection(entries: &[Entry]) -> Option<usize> {
    let mut n = 0;
    let mut bytes = 0;
    for row in entries.iter().filter(|r| r.selected) {
        n += 1;
        bytes += row.value.as_ref()?.len();
    }
    ((1..=16).contains(&n) && bytes <= 32768).then_some(n)
}
pub(crate) fn import(entries: Vec<Entry>) -> Result<Change> {
    ensure!(selection(&entries).is_some());
    let items = entries
        .into_iter()
        .filter(|r| r.selected)
        .map(|mut r| {
            ui::key_item(
                &r.name,
                &r.name,
                std::mem::take(&mut **r.value.as_mut().unwrap()),
            )
        })
        .collect();
    Ok(Change::Cloud(Box::new(api::cloud::Operation::Import(
        api::cloud::Import {
            items,
            folders: Default::default(),
            skipped: 0,
        },
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masked_literal_reader() -> Result<()> {
        let rows = parse(
            "\u{feff}# header\r\nexport API_KEY=\"a\\tb\" # label\r\nTEST_TOKEN='a $b'\nPUBLIC_KEY=web\nPATH=no\nVALUE_SECRET=$(whoami)\nEMPTY_TOKEN=\nREF_TOKEN=triwarden://vault/key\n",
        )?;
        ensure!(selection(&rows) == Some(2));
        ensure!(rows[0].value.as_ref().unwrap().as_str() == "a\tb");
        ensure!(rows[1].value.as_ref().unwrap().as_str() == "a $b");
        ensure!(rows[2].available() && !rows[2].selected);
        ensure!(rows[3..].iter().all(|row| !row.available()));
        for input in [
            "",
            "x",
            "A_TOKEN='bad",
            "A_KEY=1\na_key=2",
            "A_TOKEN=ab\0",
            "1KEY=bad",
        ] {
            ensure!(parse(input).is_err());
        }
        let many = (0..17)
            .map(|i| format!("SERVICE{i}_TOKEN=test\n"))
            .collect::<String>();
        ensure!(selection(&parse(&many)?).is_none());
        ensure!(
            selection(&parse(&format!(
                "A_TOKEN={}\nB_TOKEN=b",
                "z".repeat(32768)
            ))?)
            .is_none()
        );
        Ok(())
    }
}
