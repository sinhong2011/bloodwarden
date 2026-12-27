//! Local checks for one vault. Group identities never contain a password.
use crate::{Item, lang::tr};
use chrono::{DateTime, Days, Local, Months, NaiveDate};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub struct Groups {
    pub duplicate: Option<Group>,
    pub reuse: Option<Group>,
    pub guide: Option<&'static str>,
    pub breaches: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: Uuid,
    pub size: usize,
    // Index in the name-sorted vault, used only for report ordering.
    pub first: usize,
}
impl Group {
    fn new(items: &[Item], members: &[usize], first: usize) -> Self {
        Self {
            id: members.iter().map(|&n| items[n].id).min().unwrap(),
            size: members.len(),
            first,
        }
    }
}

fn primary_host(item: &Item) -> Option<String> {
    let mut uri = item.get("uri").trim();
    if uri.is_empty() {
        uri = item.sites.first()?.0.trim()
    }
    let url = if uri.contains("://") {
        reqwest::Url::parse(uri)
    } else {
        reqwest::Url::parse(&format!("https://{uri}"))
    }
    .ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.');
    let site = host.strip_prefix("www.").unwrap_or(host);
    if site.is_empty() {
        return None;
    }
    Some(site.into())
}

fn guide(host: &str) -> Option<&'static str> {
    use std::sync::LazyLock;
    static SITES: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        include_str!("../assets/totp-sites.tsv")
            .lines()
            .filter_map(|row| row.split_once('\t'))
            .collect()
    });
    let base = psl::domain_str(host)?;
    let mut domain = host;
    loop {
        if let Some(url) = SITES.get(domain) {
            return Some(url);
        }
        if domain == base {
            return None;
        }
        domain = domain.split_once('.')?.1;
    }
}

pub fn index(items: &mut [Item]) {
    let mut sites = HashMap::new();
    let mut passwords = HashMap::new();
    let mut groups = vec![Groups::default(); items.len()];
    for (idx, i) in items.iter().enumerate() {
        if i.kind != 1 || i.deleted || i.archived || i.get("password").is_empty() {
            continue;
        }
        if let Some(host) = primary_host(i) {
            if !i.has_passkey && i.get("totp").trim().is_empty() {
                groups[idx].guide = guide(&host);
            }
            let username = i.get("username").trim();
            if !username.is_empty() {
                let scope = i.raw["organizationId"].as_str().unwrap_or_default();
                sites
                    .entry((scope, host, username.to_lowercase()))
                    .or_insert_with(Vec::new)
                    .push(idx);
            }
        }
        // Borrow the existing strings only while building this index.
        passwords
            .entry(i.get("password"))
            .or_insert_with(Vec::new)
            .push(idx);
    }
    for members in sites.into_values().filter(|g| g.len() > 1) {
        let first = *members
            .iter()
            .min_by_key(|&&n| std::cmp::Reverse(items[n].modified))
            .unwrap();
        let id = Some(Group::new(items, &members, first));
        for n in members {
            groups[n].duplicate = id
        }
    }
    for members in passwords.into_values().filter(|g| g.len() > 1) {
        let key = groups[members[0]].duplicate;
        if key.is_some() && members.iter().all(|&n| groups[n].duplicate == key) {
            continue;
        }
        let id = Some(Group::new(items, &members, members[0]));
        for n in members {
            groups[n].reuse = id
        }
    }
    for (i, group) in items.iter_mut().zip(groups) {
        i.groups = group
    }
}

pub fn remote_date(value: &serde_json::Value) -> Option<NaiveDate> {
    let text = value.as_str()?;
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|dt| dt.with_timezone(&Local).date_naive())
        .or_else(|| text.parse().ok())
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

impl Item {
    pub fn has_risk(&self) -> bool {
        !self.deleted
            && !self.archived
            && (self.groups.breaches.unwrap_or(0) > 0
                || self.weak()
                || self.groups.reuse.is_some()
                || self.insecure_site())
    }
    // Cards are valid through the last day of the stated month.
    pub fn card_expiry(&self) -> Option<NaiveDate> {
        if self.kind != 3 {
            return None;
        }
        let month = self.get("expMonth").trim().parse().ok()?;
        let text = self.get("expYear").trim();
        if !matches!(text.len(), 2 | 4) || !text.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mut year = text.parse::<i32>().ok()?;
        if text.len() == 2 {
            year += 2000
        }
        if year < 1000 {
            return None;
        }
        NaiveDate::from_ymd_opt(year, month, 1)?
            .checked_add_months(Months::new(1))?
            .pred_opt()
    }
    pub fn old_password(&self, date: NaiveDate) -> bool {
        self.kind == 1
            && !self.get("password").is_empty()
            && self
                .password_since
                .zip(date.checked_sub_months(Months::new(36)))
                .is_some_and(|(since, cutoff)| since < cutoff)
    }
    pub fn expiring(&self, date: NaiveDate) -> bool {
        self.card_expiry()
            .zip(date.checked_add_days(Days::new(60)))
            .is_some_and(|(expiry, limit)| expiry < limit)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Breached,
    TwoFactor,
    Weak,
    Reused,
    Http,
    Duplicate,
    Old,
    Expiring,
    SameLogin(Uuid),
    SamePassword(Uuid),
}
impl Filter {
    pub const CATEGORIES: [Self; 9] = [
        Self::All,
        Self::Breached,
        Self::TwoFactor,
        Self::Weak,
        Self::Reused,
        Self::Http,
        Self::Duplicate,
        Self::Old,
        Self::Expiring,
    ];
    pub fn title(self) -> &'static str {
        tr(match self {
            Self::All => "全部健檢結果",
            Self::Breached => "已洩漏的密碼",
            Self::TwoFactor => "兩步驟驗證提醒",
            Self::Weak => "過短的密碼",
            Self::Reused => "重複使用的密碼",
            Self::Http => "HTTP 網站",
            Self::Duplicate => "重複登入項目",
            Self::Old => "超過三年的密碼",
            Self::Expiring => "已到期或即將到期的卡片",
            Self::SameLogin(_) => "相同網站與帳號",
            Self::SamePassword(_) => "使用相同密碼的項目",
        })
    }
    pub fn matches(self, i: &Item, date: NaiveDate) -> bool {
        if i.deleted || i.archived {
            return false;
        }
        match self {
            Self::All => {
                i.has_risk()
                    || i.groups.guide.is_some()
                    || i.groups.duplicate.is_some()
                    || i.old_password(date)
                    || i.expiring(date)
            }
            Self::Breached => i.groups.breaches.unwrap_or(0) > 0,
            Self::TwoFactor => i.groups.guide.is_some(),
            Self::Weak => i.weak(),
            Self::Reused => i.groups.reuse.is_some(),
            Self::Http => i.insecure_site(),
            Self::Duplicate => i.groups.duplicate.is_some(),
            Self::Old => i.old_password(date),
            Self::Expiring => i.expiring(date),
            Self::SameLogin(id) => i.groups.duplicate.is_some_and(|g| g.id == id),
            Self::SamePassword(id) => i.groups.reuse.is_some_and(|g| g.id == id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn login(site: &str, user: &str) -> Item {
        let mut i = Item::new();
        i.id = Uuid::new_v4();
        i.data.insert("username", user.into());
        i.data.insert("uri", site.into());
        i.data.insert("password", "same fixture password".into());
        i
    }

    #[test]
    fn copies_are_not_reuse_unless_another_login_shares_the_password() {
        let mut items = [
            login("https://www.EXAMPLE.org/account", " Alice "),
            login("example.org", "alice"),
            login("https://example.org/login", "alice"),
            login("https://work.example.org", "alice"),
        ];
        items[2].data.insert("password", "different fixture".into());
        items[3].deleted = true;
        index(&mut items);
        let group = Filter::SameLogin(items[0].groups.duplicate.unwrap().id);
        assert_eq!(
            items.iter().filter(|i| group.matches(i, today())).count(),
            3
        );
        assert!(items.iter().all(|i| i.groups.reuse.is_none()));
        items[3].deleted = false;
        index(&mut items);
        let reuse = Filter::SamePassword(items[0].groups.reuse.unwrap().id);
        assert_eq!(
            items.iter().filter(|i| reuse.matches(i, today())).count(),
            3
        );
        assert!(!reuse.matches(&items[2], today()));
        assert!(!group.matches(&items[3], today()));
        items[3].archived = true;
        items[2].kind = 2;
        items[1].data.clear();
        index(&mut items);
        assert!(items.iter().all(|i| i.groups == Groups::default()));
    }

    #[test]
    fn duplicate_requires_identifiable_login_in_same_organization() {
        let mut items = [
            login("example.org", "alice"),
            login("example.org", "alice"),
            login("example.org", "bob"),
            login("example.org", ""),
            login("example.org", ""),
            login("", "alice"),
            login("", "alice"),
        ];
        items[1].raw = json!({"organizationId":"corp"});
        index(&mut items);
        assert!(
            items
                .iter()
                .all(|i| i.groups.duplicate.is_none() && i.groups.reuse.is_some())
        );
        for i in &mut items {
            index(std::slice::from_mut(i));
            assert!(i.groups.reuse.is_none());
        }
    }

    #[test]
    fn directory_is_local_and_matches_by_host_boundary() {
        let mut items = [
            login("https://login.github.com/path", "alice"),
            login("github.com.evil.example", "alice"),
            login("github.com", "bob"),
            login("github.com", "charlie"),
            login("github.com", "dave"),
        ];
        items[2].has_passkey = true;
        items[3].data.insert("totp", "configured".into());
        items[4].archived = true;
        index(&mut items);
        assert!(
            items[0]
                .groups
                .guide
                .unwrap()
                .starts_with("https://docs.github.com/")
        );
        assert!(
            items[1..]
                .iter()
                .all(|i| !Filter::TwoFactor.matches(i, today()))
        );
        for line in include_str!("../assets/totp-sites.tsv").lines() {
            let (_, url) = line.split_once('\t').unwrap();
            let parsed = reqwest::Url::parse(url).unwrap();
            assert!(
                parsed.scheme() == "https"
                    && parsed.host_str().is_some()
                    && parsed.username().is_empty()
                    && parsed.password().is_none()
            );
        }
    }
    #[test]
    fn card_expiry_uses_end_of_month_and_sixty_day_window() {
        let mut i = Item::new();
        i.kind = 3;
        i.data.insert("expMonth", "02".into());
        i.data.insert("expYear", "24".into());
        let last = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(i.card_expiry(), Some(last));
        assert!(!i.expiring(last - Days::new(60)));
        assert!(i.expiring(last - Days::new(59)));
        assert!(i.expiring(last + Days::new(1)));
        for (year, month) in [("2024", "13"), ("2024", "00"), ("2", "1"), ("abcd", "1")] {
            i.data.insert("expMonth", month.into());
            i.data.insert("expYear", year.into());
            assert!(i.card_expiry().is_none());
        }
    }

    #[test]
    fn old_requires_more_than_three_years_of_evidence() {
        let mut i = login("example.org", "alice");
        let date = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        for d in ["unknown", "2023-12-27", "2023-02-29"] {
            i.password_since = remote_date(&json!(d));
            assert!(!i.old_password(date));
        }
        i.password_since = remote_date(&json!("2023-12-26"));
        assert!(Filter::Old.matches(&i, date));
        i.archived = true;
        assert!(!Filter::All.matches(&i, date));
    }
}
