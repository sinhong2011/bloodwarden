use super::*;
use std::collections::{BTreeSet, HashSet};

const TYPES: [&str; 8] = [
    "login", "note", "card", "identity", "ssh", "bank", "license", "passport",
];
fn kind(s: &str) -> Option<u8> {
    if s == "identities" {
        return Some(4);
    }
    let s = s.strip_suffix('s').unwrap_or(s);
    match s {
        "password" => Some(1),
        "id" => Some(4),
        "key" => Some(5),
        _ => TYPES.iter().position(|k| *k == s).map(|i| i as u8 + 1),
    }
}
fn fold(s: &str) -> String {
    icu_normalizer::DecomposingNormalizer::new_nfd()
        .normalize(s)
        .chars()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}'))
        .flat_map(char::to_lowercase)
        .collect()
}
fn token(s: &str) -> String {
    if s.contains([' ', '"', '\t']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.into()
    }
}
#[derive(Default)]
pub(super) struct Query {
    pub text: String,
    pub account: Option<usize>,
    pub folder: Option<String>,
    pub kind: Option<u8>,
    pub suggestions: Vec<Row>,
    pub scoped: bool,
}

impl Query {
    pub fn parse(raw: &str, accounts: &[(usize, String, &Vault)]) -> Self {
        let mut result = Self::default();
        if accounts.is_empty() {
            result.text = raw.trim().into();
            return result;
        }
        let mut incomplete = false;
        let mut terms = vec![];
        let mut quoted = false;
        let mut tokens = raw
            .split(|c: char| {
                if c == '"' {
                    quoted = !quoted;
                }
                !quoted && c.is_whitespace()
            })
            .filter(|w| !w.is_empty())
            .peekable();
        while let Some(word) = tokens.next() {
            let last = tokens.peek().is_none() && !raw.ends_with(char::is_whitespace);
            let lower = word.to_ascii_lowercase();
            let mut choices = vec![];
            let (prefix, body, icon) = if let Some(part) = word.strip_prefix('@') {
                for (idx, name, _) in accounts {
                    choices.push((name.clone(), *idx));
                }
                ("@", part, I::User)
            } else if let Some(part) = word.strip_prefix('#') {
                let mut paths = BTreeSet::new();
                for (idx, _, vault) in accounts {
                    if result.account.is_some_and(|a| a != *idx) {
                        continue;
                    }
                    for (_, path) in &vault.folders {
                        paths.insert(path.as_str());
                        for (at, _) in path.match_indices('/') {
                            paths.insert(&path[..at]);
                        }
                    }
                }
                choices.extend(
                    paths
                        .into_iter()
                        .filter(|p| !p.is_empty())
                        .map(|p| (p.to_owned(), 0)),
                );
                ("#", part, I::Folder)
            } else if let Some(part) = lower.strip_prefix("type:") {
                for (idx, name) in TYPES.iter().enumerate() {
                    choices.push((name.to_string(), idx + 1));
                }
                ("type:", part, I::Layers)
            } else if let Some(k) = lower.strip_suffix(':').and_then(kind) {
                result.kind = Some(k);
                result.scoped = true;
                continue;
            } else {
                terms.push(word);
                continue;
            };
            let value = body.trim_matches('"').replace("\"\"", "\"");
            let needle = fold(&value);
            let mut matches = choices
                .into_iter()
                .filter_map(|(label, id)| {
                    let key = fold(&label);
                    let priority = if label == value {
                        0
                    } else if key == needle {
                        1
                    } else if key.starts_with(&needle) {
                        2
                    } else if key.contains(&needle)
                        || (prefix == "type:"
                            && vault::label(id as u8).to_lowercase().contains(&needle))
                    {
                        3
                    } else {
                        return None;
                    };
                    Some((priority, label, id))
                })
                .collect::<Vec<_>>();
            matches.sort_by_key(|m| m.0);
            let alias = if prefix == "type:" {
                kind(&needle)
            } else {
                None
            };
            let exact = alias.is_some() || matches.first().is_some_and(|m| m.0 <= 1);
            if last && !exact {
                let before = &raw[..raw.len() - word.len()];
                for (_, name, id) in matches.iter().take(10) {
                    let typed = format!("{prefix}{}", token(name));
                    let (symbol, detail) = if prefix == "type:" {
                        (
                            view::kind_icon(*id as u8),
                            vault::label(*id as u8).to_owned(),
                        )
                    } else {
                        (icon, String::new())
                    };
                    result.suggestions.push(Row {
                        title: typed.clone(),
                        detail,
                        icon: symbol,
                        score: u32::MAX,
                        target: Target::Complete(format!("{before}{typed} ")),
                    });
                }
            }
            if let Some(k) = alias {
                result.kind = Some(k);
            } else if let Some((_, label, id)) = matches.first().filter(|_| !needle.is_empty()) {
                match prefix {
                    "@" => result.account = Some(*id),
                    "#" => result.folder = Some(label.clone()),
                    _ => result.kind = Some(*id as u8),
                }
            } else if prefix == "type:" || needle.is_empty() {
                incomplete = true;
            } else {
                terms.push(word);
            }
            result.scoped = true;
        }
        if incomplete {
            // A later valid filter must not broaden an unfinished scope.
            result.kind = Some(0);
        }
        result.text = terms.join(" ");
        result
    }
    pub fn folder_ids<'a>(&self, v: &'a Vault) -> Option<HashSet<&'a str>> {
        let path = self.folder.as_ref()?;
        Some(
            v.folders
                .iter()
                .filter(|(_, p)| {
                    p == path || p.strip_prefix(path).is_some_and(|s| s.starts_with('/'))
                })
                .map(|(id, _)| id.as_str())
                .collect(),
        )
    }
}

impl Bloodwarden {
    pub(super) fn search_accounts(&self, panel: &Palette) -> Vec<(usize, String, &Vault)> {
        let mut accounts = vec![];
        if self.locked || self.connection.is_none() || self.browser.editing() {
            return accounts;
        }
        for idx in
            std::iter::once(self.index).chain((0..=self.tabs.len()).filter(|i| *i != self.index))
        {
            if panel.context.is_some()
                && (!self.can_fill_from(idx)
                    || idx != self.index && !matches!(panel.context, Some(Context::App(_))))
            {
                continue;
            }
            let (name, c) = if idx == self.index {
                (&self.email, self.connection.as_ref())
            } else {
                let tab = &self.tabs[idx - usize::from(idx > self.index)];
                if tab.locked
                    || tab
                        .last
                        .is_some_and(|t| t.elapsed() >= self.desktop.time.idle())
                {
                    continue;
                }
                (&tab.email, tab.connection.as_ref())
            };
            if let Some(c) = c {
                accounts.push((idx, name.clone(), c.vault.as_ref()));
            }
        }
        let mut names = HashSet::new();
        for (idx, name, _) in &mut accounts {
            if !names.insert(fold(name)) {
                *name = format!("{name} · {}", *idx + 1);
            }
        }
        accounts
    }
}
