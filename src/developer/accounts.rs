use super::*;
use std::collections::BTreeMap;

pub(super) struct Source {
    pub label: String,
    pub session: Arc<Backend>,
    pub vault: Arc<Vault>,
}
pub(super) type Accounts = BTreeMap<String, Source>;

impl Bloodwarden {
    pub(super) fn accounts(&self) -> Accounts {
        let mut out = Accounts::new();
        if let Some(c) = &self.connection
            && self.dev_ready()
        {
            let (title, summary) = self.account_identity(self.index);
            out.insert(
                self.scope(),
                Source {
                    label: format!("{title} · {summary}"),
                    session: c.session.clone(),
                    vault: c.vault.clone(),
                },
            );
        }
        for (i, tab) in self.tabs.iter().enumerate() {
            let Some(c) = &tab.connection else { continue };
            if tab.locked
                || tab.watch.stale
                || tab.browser.editing()
                || tab
                    .last
                    .is_some_and(|t| t.elapsed() >= self.desktop.time.idle())
                || (!c.vault.local && c.session.offline())
            {
                continue;
            }
            let source = if c.vault.local {
                tab.local.path.to_string_lossy().into_owned()
            } else {
                match tab.server {
                    0 => api::KIRI,
                    1 => &tab.custom,
                    2 => api::US,
                    _ => api::EU,
                }
                .to_owned()
            };
            let scope = format!("{}|{}", c.vault.owner, source);
            let (title, summary) = self.account_identity(if i < self.index { i } else { i + 1 });
            out.entry(scope).or_insert_with(|| Source {
                label: format!("{title} · {summary}"),
                session: c.session.clone(),
                vault: c.vault.clone(),
            });
        }
        out
    }
}
impl Profile {
    pub(super) fn sources(&self, accounts: &Accounts) -> bool {
        accounts.contains_key(&self.scope)
            && self
                .bindings
                .iter()
                .all(|b| accounts.contains_key(b.source(self)))
    }
}
impl Binding {
    pub(super) fn source<'a>(&'a self, p: &'a Profile) -> &'a str {
        if self.account.is_empty() {
            &p.scope
        } else {
            &self.account
        }
    }
    pub(super) fn resolve<'a>(&self, p: &Profile, accounts: &'a Accounts) -> Option<&'a str> {
        self.value(&accounts.get(self.source(p))?.vault)
    }
}
pub(super) fn refresh(accounts: &mut Accounts) -> Result<()> {
    for source in accounts.values_mut() {
        let fresh = match source.session.as_ref() {
            Backend::Remote(s) => s.snapshot()?.0,
            Backend::Local(s) => s.developer_snapshot(&source.vault)?,
        };
        ensure!(fresh.owner == source.vault.owner);
        source.vault = Arc::new(fresh);
    }
    Ok(())
}
