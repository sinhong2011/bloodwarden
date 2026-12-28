//! Ordered editor rows. Stable IDs keep focus and password visibility with a row.
use crate::Item;
use regex_automata::meta::Regex;
use reqwest::Url;
use uuid::Uuid;

#[derive(Clone, PartialEq)]
pub struct Field {
    pub id: Uuid,
    pub source: Option<usize>,
    pub name: String,
    pub value: String,
    pub kind: u64,
}
impl Field {
    pub fn new(name: &str, value: &str, kind: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            source: None,
            name: name.into(),
            value: value.into(),
            kind,
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct Website {
    pub id: Uuid,
    pub text: String,
    pub mode: Option<u64>,
}
impl Website {
    pub fn new(text: &str, mode: Option<u64>) -> Self {
        Self {
            id: Uuid::new_v4(),
            text: text.to_owned(),
            mode,
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct Rows {
    pub fields: Vec<Field>,
    pub websites: Vec<Website>,
}
impl Rows {
    pub fn from_item(i: &Item) -> Self {
        let mut websites: Vec<_> = i.sites.iter().map(|(s, m)| Website::new(s, *m)).collect();
        if websites.is_empty() {
            websites.push(Website::new(i.get("uri"), None));
        }
        let fields = i
            .custom
            .iter()
            .enumerate()
            .filter_map(|(n, (k, v, h))| {
                let kind = i.custom_kind(n, *h);
                if i.id.is_nil() && kind > 2 {
                    return None;
                }
                let mut row = Field::new(k, v, kind);
                row.source = (!i.id.is_nil()).then_some(n);
                Some(row)
            })
            .collect();
        Self { fields, websites }
    }
    pub fn sites(&self) -> Vec<(String, Option<u64>)> {
        self.websites
            .iter()
            .filter(|s| !s.text.trim().is_empty())
            .map(|s| (s.text.trim().to_owned(), s.mode))
            .collect()
    }
    pub fn fields_changed(&self, i: &Item) -> bool {
        self.fields.len() != i.custom.len()
            || self
                .fields
                .iter()
                .zip(&i.custom)
                .enumerate()
                .any(|(n, (f, (k, v, h)))| {
                    f.source != Some(n)
                        || f.name != *k
                        || f.value != *v
                        || f.kind != i.custom_kind(n, *h)
                })
    }
    pub fn error(&self, local: bool, login: bool) -> Option<&'static str> {
        let mut names = std::collections::HashSet::new();
        for f in &self.fields {
            if f.kind > 2 {
                continue;
            }
            let name = f.name.trim();
            if name.is_empty() {
                return Some("請填寫自訂欄位名稱");
            }
            if local && (reserved(name) || !names.insert(name)) {
                return Some("欄位名稱重複或無效");
            }
        }
        if login {
            for row in &self.websites {
                let s = row.text.trim();
                if s.is_empty() {
                    continue;
                }
                if row.mode == Some(4) && pattern(s).is_none() {
                    return Some("正規表示式無效或過於複雜");
                }
                if row.mode.is_some_and(|m| m > 5) {
                    return Some("不支援的匹配規則");
                }
            }
        }
        None
    }
}
impl Item {
    pub fn custom_kind(&self, n: usize, hidden: bool) -> u64 {
        self.custom_types
            .get(n)
            .copied()
            .unwrap_or(u64::from(hidden))
    }
    pub fn changed_sites(&self) -> Option<Vec<(String, Option<u64>)>> {
        let rows = self.editor_rows.as_ref()?;
        if self.kind != 1 {
            return None;
        }
        let sites = rows.sites();
        (self.sites != sites
            || (self.id.is_nil() && !sites.is_empty())
            || self.get("uri") != sites.first().map_or("", |x| x.0.as_str()))
        .then_some(sites)
    }
}
pub fn reserved(name: &str) -> bool {
    matches!(
        name,
        "Title" | "Notes" | "UserName" | "Password" | "URL" | "otp" | "Cwarden.Type"
    ) || crate::passkey::reserved(name)
        || name.starts_with("TimeOtp-")
        || name.starts_with("HmacOtp-")
        || extra_index(name).is_some()
}
pub fn extra_index(key: &str) -> Option<usize> {
    key.strip_prefix("KP2A_URL_")?.parse().ok()
}
fn pattern(s: &str) -> Option<Regex> {
    if s.len() > 2048 || s.is_empty() {
        return None;
    }
    Regex::builder()
        .syntax(regex_automata::util::syntax::Config::new().case_insensitive(true))
        .configure(Regex::config().nfa_size_limit(Some(256 * 1024)))
        .build(s)
        .ok()
}
// The worker provides the actual top-frame URL. A legacy origin alone
// must never satisfy a rule that needs the path.
pub fn matches(site: &str, mode: Option<u64>, origin: &Url, page: Option<&Url>) -> bool {
    if mode == Some(4) {
        return page
            .is_some_and(|u| pattern(site).is_some_and(|r| r.is_match(u.as_str().as_bytes())));
    }
    if !matches!(mode, None | Some(0..=3)) {
        return false;
    }
    let normalized;
    let site = if !site.contains("://") && !site.starts_with(['/', '\\']) && !site.is_empty() {
        normalized = format!("https://{site}");
        normalized.as_str()
    } else {
        site
    };
    let Ok(url) = Url::parse(site) else {
        return false;
    };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if mode == Some(0)
        && url.port() == origin.port()
        && let (Some(a), Some(b)) = (
            url.host_str().and_then(psl::domain_str),
            origin.host_str().and_then(psl::domain_str),
        )
    {
        return a == b;
    }
    if url.origin() != origin.origin() {
        return false;
    }
    match mode {
        Some(2) => page.is_some_and(|u| u.as_str().starts_with(url.as_str())),
        Some(3) => page == Some(&url),
        _ => true,
    }
}

#[cfg(test)]
pub fn roundtrip(mut persist: impl FnMut(Item) -> anyhow::Result<Item>) -> anyhow::Result<()> {
    let mut i = Item::new();
    i.name = format!("Editor {}", Uuid::new_v4());
    let mut rows = Rows::from_item(&i);
    rows.fields = vec![
        Field::new("Team", "Test", 0),
        Field::new("PIN", "0123", 1),
        Field::new("Flag", "true", 2),
    ];
    rows.websites = vec![
        Website::new("https://example.org/login", Some(3)),
        Website::new("https://other.example.org", Some(5)),
    ];
    i.editor_rows = Some(Box::new(rows));
    let mut i = persist(i)?;
    assert_eq!(i.get("uri"), "https://example.org/login");
    assert_eq!(i.sites.len(), 2);
    assert_eq!(i.sites[1].1, Some(5));
    assert_eq!(i.custom.len(), 3);
    assert_eq!(i.custom_types, [0, 1, 2]);
    let mut rows = Rows::from_item(&i);
    rows.fields.swap(0, 1);
    rows.fields.remove(1);
    rows.fields[0].name = "Code".into();
    rows.fields[0].value = "6789".into();
    rows.websites.swap(0, 1);
    rows.websites[0].mode = Some(0);
    i.editor_rows = Some(Box::new(rows));
    let mut i = persist(i)?;
    assert_eq!(
        i.custom,
        [
            ("Code".into(), "6789".into(), true),
            ("Flag".into(), "true".into(), false)
        ]
    );
    assert_eq!(i.custom_types, [1, 2]);
    assert_eq!(i.get("uri"), "https://other.example.org");
    assert_eq!(i.sites[0].1, Some(0));
    assert_eq!(i.sites[1].1, Some(3));
    i.editor_rows = Some(Box::new(Rows {
        fields: vec![],
        websites: vec![],
    }));
    let i = persist(i)?;
    assert!(i.get("uri").is_empty() && i.sites.is_empty() && i.custom.is_empty());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kdbx_editor() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("editor.kdbx");
        std::fs::write(&path, include_bytes!("../tests/fixtures/external.kdbx"))?;
        let form = crate::local::Form {
            path,
            write: true,
            ..Default::default()
        };
        roundtrip(|i| {
            let (s, v) = form
                .clone()
                .open(zeroize::Zeroizing::new("test-interop".into()))?;
            let (v, id) = s.apply(&v, crate::Change::Save(Box::new(i)))?;
            Ok(v.get(id.unwrap()).unwrap().clone())
        })
    }
    #[test]
    fn matching() {
        let u = Url::parse("https://login.example.co.uk/sign/in?x=1").unwrap();
        let test = |s, m| matches(s, Some(m), &u, Some(&u));
        assert!(test("https://example.co.uk", 0));
        assert!(!test("https://other.co.uk", 0));
        assert!(!test("https://example.co.uk", 1));
        assert!(test("https://login.example.co.uk/other", 1));
        assert!(test("https://login.example.co.uk/sign/", 2));
        assert!(!test("https://login.example.co.uk/sign/", 3));
        assert!(test(u.as_str(), 3));
        assert!(!test(u.as_str(), 5));
        assert!(test(r"^https://login\.example\.co\.uk/sign/", 4));
        assert!(!test("[", 4));
        assert!(!matches(u.as_str(), Some(3), &u, None));
        assert!(!test("https://login.example.co.uk.evil.invalid", 2));
        assert!(!test("https://login.example.co.uk:9001", 0));
    }
}
