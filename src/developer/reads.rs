use super::*;
use bridge::terminal::Request;
use std::fmt::Write;

pub(super) struct Read {
    pub request: Request,
    pub summary: String,
    pub detail: String,
    pub field: Option<String>,
    pub targets: Vec<(String, Uuid, String)>,
}
fn parse(args: &[String]) -> Result<(String, Option<String>)> {
    let (cmd, rest) = args.split_first().context("command")?;
    ensure!(args.iter().all(|s| !s.chars().any(char::is_control)));
    let mut field = match cmd.as_str() {
        "list" => None,
        "get" => Some("password".to_owned()),
        "code" => Some("code".to_owned()),
        _ => anyhow::bail!("command"),
    };
    let mut words = vec![];
    let mut seen = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if a == "--field" && cmd == "get" && !seen {
            seen = true;
            let f = it.next().context("field")?.trim();
            ensure!(!f.is_empty() && f.len() <= 100 && !f.starts_with('-'));
            field = Some(f.to_lowercase());
        } else {
            ensure!(!a.starts_with('-'));
            words.push(a.as_str());
        }
    }
    let q = words.join(" ").trim().to_lowercase();
    ensure!(field.is_none() || !q.is_empty());
    Ok((q, field))
}
fn rank(i: &Item, q: &str) -> Option<u8> {
    if !profile::eligible(i) {
        return None;
    }
    if i.id.to_string() == q {
        return Some(0);
    }
    let name = i.name.to_lowercase();
    if name == q {
        return Some(1);
    }
    (name.contains(q)
        || [i.get("username"), i.get("uri")]
            .into_iter()
            .chain(i.sites.iter().map(|x| x.0.as_str()))
            .any(|s| s.to_lowercase().contains(q)))
    .then_some(2)
}
fn value(i: &Item, f: &str) -> Result<Zeroizing<String>> {
    let s = match f {
        "password" | "username" => i.get(f),
        "uri" | "url" => i.get("uri"),
        "notes" => &i.notes,
        "totp" | "code" => return Ok(Zeroizing::new(tools::otp(i.get("totp")).context("code")?.0)),
        "privatekey" => anyhow::bail!("use SSH agent"),
        _ => {
            let mut fields = i
                .custom
                .iter()
                .filter(|(k, _, _)| k.to_lowercase() == f)
                .map(|x| x.1.as_str())
                .chain(
                    i.data
                        .iter()
                        .filter(|(k, _)| k.to_lowercase() == f)
                        .map(|(_, v)| v.as_str()),
                );
            let s = fields.next().context("field")?;
            ensure!(fields.next().is_none());
            s
        }
    };
    ensure!(!s.is_empty());
    Ok(Zeroizing::new(s.to_owned()))
}
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
impl Read {
    pub fn plan(request: Request, accounts: &Accounts) -> Result<Self> {
        let (q, field) = parse(&request.args)?;
        let mut rows = Vec::new();
        for (scope, a) in accounts {
            for i in &a.vault.items {
                if let Some(r) = rank(i, &q) {
                    rows.push((r, scope, i));
                }
            }
        }
        rows.sort_by_key(|(r, _, i)| (if field.is_some() { *r } else { 0 }, i.name.to_lowercase()));
        let (summary, detail) = if let Some(f) = &field {
            let (rank, scope, item) = *rows.first().context("missing")?;
            ensure!(rows.get(1).is_none_or(|row| row.0 != rank));
            rows.truncate(1);
            (
                format!("cw get · {f}"),
                format!(
                    "{} · {} · {}",
                    clean(&accounts[scope].label),
                    clean(&item.name),
                    item.id
                ),
            )
        } else {
            (format!("cw list · {}", rows.len()), clean(&q))
        };
        let targets = rows
            .into_iter()
            .map(|(_, s, i)| (s.clone(), i.id, i.name.clone()))
            .collect();
        Ok(Self {
            request,
            summary,
            detail,
            field,
            targets,
        })
    }
    pub fn uses(&self, scope: &str) -> bool {
        self.targets.iter().any(|t| t.0 == scope)
    }
    pub fn deliver(self, accounts: &Accounts) -> Result<()> {
        let mut out = Zeroizing::new(String::new());
        for (scope, id, name) in &self.targets {
            let a = accounts.get(scope).context("locked")?;
            let i = a.vault.get(*id).context("missing")?;
            ensure!(profile::eligible(i) && i.name == *name);
            if let Some(f) = &self.field {
                return self.request.finish(&value(i, f)?);
            }
            let detail = if i.get("username").is_empty() {
                reqwest::Url::parse(i.get("uri"))
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or_default()
            } else {
                clean(i.get("username"))
            };
            write!(out, "{:<40.40}  {}  ", clean(name), detail)?;
            if accounts.len() > 1 {
                write!(out, "{}  ", clean(&a.label))?;
            }
            writeln!(out, "{id}")?;
            ensure!(out.len() < 8 * 1024 * 1024);
        }
        self.request.finish(&out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads() -> Result<()> {
        let args = |s: &str| parse(&s.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
        assert_eq!(
            args("get My Site --field Username")?,
            ("my site".into(), Some("username".into()))
        );
        assert!(
            args("code").is_err()
                && args("get x --field").is_err()
                && args("list --field x").is_err()
        );
        let mut i = Item::new();
        i.name = "My Site".into();
        i.data
            .insert("totp", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
        i.data.insert("password", "test".into());
        i.sites.push(("https://demo.test".into(), None));
        assert_eq!(rank(&i, "demo"), Some(2));
        assert_eq!(rank(&i, "my site"), Some(1));
        assert_eq!(rank(&i, &i.id.to_string()), Some(0));
        assert_eq!(value(&i, "password")?.as_str(), "test");
        assert_eq!(value(&i, "code")?.len(), 6);
        assert!(value(&i, "privatekey").is_err());
        i.archived = true;
        assert!(rank(&i, "").is_none());
        Ok(())
    }
}
