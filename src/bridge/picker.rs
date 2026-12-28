//! Short-lived, one-use choices. No item UUID or secret leaves the vault during list.
use super::*;
use crate::autotype::Window;

pub struct Site {
    pub origin: String,
    window: Window,
    expires: Instant,
    nonce: Uuid,
    pub items: std::collections::HashSet<Uuid>,
}
impl Site {
    pub fn expired(&self) -> bool {
        Instant::now() >= self.expires
    }
}

impl Bridge {
    #[cfg(test)]
    pub(crate) fn fixture_site(&mut self, v: &Arc<Vault>) -> Option<Site> {
        let (mut req, _rx) = Request::example_fill();
        req.origin = "https://account.example.org".into();
        req.inline = Some(Inline::List {
            document: Uuid::new_v4(),
        });
        self.picker
            .answer_at(&req, Some(v), true, Some(Window::fixture(1)))
            .unwrap();
        self.site(Window::fixture(1), v)
    }
    pub fn site(&self, window: Window, vault: &Arc<Vault>) -> Option<Site> {
        if !self.enabled {
            return None;
        }
        let offer = self
            .picker
            .0
            .iter()
            .rev()
            .find(|o| o.window.as_ref() == Some(&window))?;
        if offer.expires <= Instant::now() || !offer.vault.ptr_eq(&Arc::downgrade(vault)) {
            return None;
        }
        Some(Site {
            window,
            origin: offer.origin.clone(),
            expires: offer.expires,
            nonce: offer.tokens.first()?.0,
            items: offer.tokens.iter().map(|(_, id)| *id).collect(),
        })
    }
    pub fn choose(&mut self, site: &Site, id: Uuid, vault: &Arc<Vault>) -> bool {
        self.choose_with(site, id, vault, Window::restore)
    }
    fn choose_with(
        &mut self,
        site: &Site,
        id: Uuid,
        vault: &Arc<Vault>,
        restore: impl FnOnce(&Window) -> bool,
    ) -> bool {
        let Some(offer) = self
            .picker
            .0
            .iter_mut()
            .find(|o| o.tokens.first().is_some_and(|t| t.0 == site.nonce))
        else {
            return false;
        };
        if !self.enabled
            || site.expired()
            || !offer.vault.ptr_eq(&Arc::downgrade(vault))
            || !site.items.contains(&id)
            || offer.selection.is_some()
            || !restore(&site.window)
        {
            return false;
        }
        offer.selection = Some((id, Instant::now() + Duration::from_secs(3)));
        true
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Inline {
    List { document: Uuid },
    Pick { document: Uuid, token: Uuid },
    Resume { document: Uuid, token: Uuid },
}
struct Offer {
    page: Option<Url>,
    window: Option<Window>,
    selection: Option<(Uuid, Instant)>,
    document: Uuid,
    origin: String,
    vault: Weak<Vault>,
    expires: Instant,
    tokens: Vec<(Uuid, Uuid)>,
}
#[derive(Default)]
pub(super) struct Picker(Vec<Offer>);
impl Picker {
    pub(super) fn answer(
        &mut self,
        req: &Request,
        vault: Option<&Arc<Vault>>,
        ready: bool,
    ) -> Result<()> {
        self.answer_at(req, vault, ready, Window::foreground())
    }
    fn answer_at(
        &mut self,
        req: &Request,
        vault: Option<&Arc<Vault>>,
        ready: bool,
        foreground: Option<Window>,
    ) -> Result<()> {
        let now = Instant::now();
        self.0
            .retain(|o| o.expires > now && o.vault.strong_count() != 0);
        let send = |body: Value| -> Result<()> {
            let raw = Zeroizing::new(serde_json::to_vec(&body)?);
            ensure!(raw.len() <= LIMIT, "資料過長");
            let _ = req.reply.try_send(raw);
            Ok(())
        };
        let status = |status: &str| send(json!({"origin":req.origin,"status":status}));
        let Some(vault) = vault else {
            self.0.clear();
            return status("locked");
        };
        if !ready || req.until <= now {
            return status("busy");
        }
        match req.inline.as_ref().context("無效的選擇")? {
            Inline::List { document } => {
                let window = foreground.filter(Window::browser);
                self.0.retain(|o| {
                    o.document != *document && (window.is_none() || o.window != window)
                });
                if self.0.len() >= 8 {
                    self.0.remove(0);
                }
                let mut items: Vec<_> = vault.items.iter().filter(|i| req.matches(i)).collect();
                items.sort_by_key(|i| !i.favorite);
                let mut rows = vec![];
                let mut size = 0;
                let mut tokens = vec![];
                for i in &items {
                    let token = Uuid::new_v4();
                    let label = |s: &str| {
                        s.chars()
                            .filter(|c| {
                                !c.is_control()
                                    && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                            })
                            .take(180)
                            .collect::<String>()
                    };
                    let row = json!({"token":token,"title":label(&i.name),"username":label(i.get("username")),"favorite":i.favorite});
                    size += serde_json::to_vec(&row)?.len() + 1;
                    if size > LIMIT - 512 {
                        break;
                    }
                    tokens.push((token, i.id));
                    rows.push(row);
                }
                if !tokens.is_empty() {
                    self.0.push(Offer {
                        page: req.page.clone(),
                        window,
                        selection: None,
                        document: *document,
                        origin: req.origin.clone(),
                        vault: Arc::downgrade(vault),
                        expires: now + Duration::from_secs(30),
                        tokens,
                    });
                }
                send(
                    json!({"origin":req.origin,"status":"ok","more":items.len()>rows.len(),"rows":rows}),
                )
            }
            Inline::Resume { document, token } => {
                let Some(index) = self.0.iter().position(|o| {
                    o.document == *document
                        && o.origin == req.origin
                        && o.page == req.page
                        && o.tokens.first().is_some_and(|t| t.0 == *token)
                        && o.selection.is_some()
                }) else {
                    return status("expired");
                };
                let offer = self.0.remove(index);
                let (id, until) = offer.selection.context("missing selection")?;
                if now < until
                    && offer.window.is_some()
                    && offer.window == foreground
                    && offer.vault.ptr_eq(&Arc::downgrade(vault))
                    && let Some(item) = vault.get(id).filter(|i| req.matches(i))
                {
                    return req.approve(item);
                }
                status("expired")
            }
            Inline::Pick { document, token } => {
                let Some(index) = self.0.iter().position(|o| {
                    o.document == *document && o.origin == req.origin && o.page == req.page
                }) else {
                    return status("expired");
                };
                let offer = self.0.remove(index);
                if !offer.vault.ptr_eq(&Arc::downgrade(vault)) {
                    return status("expired");
                }
                let selected = offer
                    .tokens
                    .iter()
                    .find(|(key, _)| key == token)
                    .and_then(|(_, id)| vault.get(*id))
                    .filter(|i| req.matches(i));
                if let Some(i) = selected {
                    req.approve(i)
                } else {
                    status("expired")
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request(
        p: &mut Picker,
        v: Option<&Arc<Vault>>,
        origin: &str,
        op: Inline,
        ready: bool,
    ) -> Value {
        request_at(p, v, origin, None, op, ready)
    }
    fn request_at(
        p: &mut Picker,
        v: Option<&Arc<Vault>>,
        origin: &str,
        page: Option<Url>,
        op: Inline,
        ready: bool,
    ) -> Value {
        let (tx, rx) = mpsc::sync_channel(1);
        let req = Request {
            page,
            origin: origin.into(),
            inline: Some(op),
            passkey: None,
            save: None,
            until: Instant::now() + Duration::from_secs(2),
            reply: tx,
        };
        p.answer_at(&req, v, ready, Some(Window::fixture(1)))
            .unwrap();
        serde_json::from_slice(&rx.try_recv().unwrap()).unwrap()
    }
    #[test]
    fn inline_multi_uri_list_and_pick() {
        let mut vault = Vault::default();
        for (name, uri, mode) in [
            ("Exact", "https://the-internet.herokuapp.com/login", Some(3)),
            ("Prefix", "https://the-internet.herokuapp.com/log", Some(2)),
            ("Domain", "https://saucedemo.com", Some(0)),
            ("Host", "https://www.saucedemo.com/other", Some(1)),
            ("Never", "https://www.saucedemo.com/", Some(5)),
            ("Default", "https://www.saucedemo.com/ignored", None),
        ] {
            let mut item = Item::new();
            item.id = Uuid::new_v4();
            item.name = name.into();
            item.data.insert("username", format!("demo-{name}"));
            item.data.insert("password", format!("fixture-{name}"));
            item.sites.push((uri.into(), mode));
            if name == "Exact" {
                item.sites
                    .push((r"^https://www\.saucedemo\.com/\?qa=ok$".into(), Some(4)));
            }
            vault.items.push(item);
        }
        let v = Arc::new(vault);
        let mut picker = Picker::default();
        for (url, expected) in [
            (
                "https://the-internet.herokuapp.com/login",
                vec!["Exact", "Prefix"],
            ),
            (
                "https://the-internet.herokuapp.com/login?qa=skip",
                vec!["Prefix"],
            ),
            (
                "https://www.saucedemo.com/?qa=ok",
                vec!["Exact", "Domain", "Host", "Default"],
            ),
            (
                "https://www.saucedemo.com/",
                vec!["Domain", "Host", "Default"],
            ),
        ] {
            let page = Url::parse(url).unwrap();
            let origin = page.origin().ascii_serialization();
            let document = Uuid::new_v4();
            let mut send =
                |op| request_at(&mut picker, Some(&v), &origin, Some(page.clone()), op, true);
            for (index, name) in expected.iter().enumerate() {
                let list = send(Inline::List { document });
                let rows = list["rows"].as_array().unwrap();
                assert_eq!(
                    rows.iter()
                        .map(|r| r["title"].as_str().unwrap())
                        .collect::<Vec<_>>(),
                    expected
                );
                assert!(!list.to_string().contains("fixture-"));
                let token = serde_json::from_value(rows[index]["token"].clone()).unwrap();
                let filled = send(Inline::Pick { document, token });
                assert_eq!(filled["username"], format!("demo-{name}"));
                assert_eq!(filled["password"], format!("fixture-{name}"));
            }
        }
    }
    #[test]
    fn tray_selection_is_bound_to_offer_vault_and_document() {
        let mut b = Bridge {
            enabled: true,
            ..Default::default()
        };
        let mut v = Vault::default();
        let origin = "https://account.example.org";
        for (name, mode) in [("selected", Some(1)), ("ignored", Some(5))] {
            let mut i = Item::new();
            i.id = Uuid::new_v4();
            i.sites.push((origin.into(), mode));
            i.data.insert("password", name.into());
            v.items.push(i);
        }
        let v = Arc::new(v);
        let doc = Uuid::new_v4();
        let list = request(
            &mut b.picker,
            Some(&v),
            origin,
            Inline::List { document: doc },
            true,
        );
        let token = serde_json::from_value(list["rows"][0]["token"].clone()).unwrap();
        let site = b.site(Window::fixture(1), &v).unwrap();
        let id = v.items[0].id;
        assert!(!b.choose_with(&site, v.items[1].id, &v, |_| panic!("wrong match")));
        assert!(
            !b.choose_with(&site, id, &Arc::new(Vault::default()), |_| panic!(
                "wrong vault"
            ))
        );
        assert!(b.choose_with(&site, id, &v, |w| w == &Window::fixture(1)));
        assert!(!b.choose_with(&site, id, &v, |_| panic!("duplicate choice")));
        let mut resume = |document| {
            request(
                &mut b.picker,
                Some(&v),
                origin,
                Inline::Resume { document, token },
                true,
            )
        };
        assert_eq!(resume(Uuid::new_v4())["status"], "expired");
        assert_eq!(resume(doc)["password"], "selected");
        assert_eq!(resume(doc)["status"], "expired");
    }
    #[test]
    fn palette_selection_requires_same_offer_document_and_foreground_once() {
        let mut p = Picker::default();
        let mut v = Vault::default();
        let origin = "https://login.example.org";
        for name in ["first", "selected"] {
            let mut item = Item::new();
            item.id = Uuid::new_v4();
            item.sites.push((origin.into(), None));
            item.data.insert("password", name.into());
            v.items.push(item);
        }
        let v = Arc::new(v);
        let document = Uuid::new_v4();
        let list = |p: &mut Picker| {
            let rows = request(p, Some(&v), origin, Inline::List { document }, true);
            serde_json::from_value::<Uuid>(rows["rows"][0]["token"].clone()).unwrap()
        };
        let resume = |p: &mut Picker, document, token| {
            request(
                p,
                Some(&v),
                origin,
                Inline::Resume { document, token },
                true,
            )
        };
        let token = list(&mut p);
        assert_eq!(resume(&mut p, document, token)["status"], "expired");
        let selection = Some((v.items[1].id, Instant::now() + Duration::from_secs(3)));
        p.0[0].selection = selection;
        assert_eq!(resume(&mut p, Uuid::new_v4(), token)["status"], "expired");
        assert_eq!(
            resume(&mut p, document, Uuid::new_v4())["status"],
            "expired"
        );
        assert_eq!(resume(&mut p, document, token)["password"], "selected");
        assert_eq!(resume(&mut p, document, token)["status"], "expired");
        let token = list(&mut p);
        p.0[0].selection = selection;
        p.0[0].window = Some(Window::fixture(2));
        assert_eq!(resume(&mut p, document, token)["status"], "expired");
        let token = list(&mut p);
        p.0[0].selection = Some((v.items[1].id, Instant::now()));
        assert_eq!(resume(&mut p, document, token)["status"], "expired");
    }
    #[test]
    fn choices_are_bound_to_document_vault_and_origin() {
        let mut p = Picker::default();
        let origin = "https://example.org";
        let document = Uuid::new_v4();
        let mut v = Vault::default();
        for n in 0..6 {
            let mut i = Item::new();
            i.id = Uuid::new_v4();
            i.name = format!("Login {n}");
            i.data.insert("password", format!("secret-{n}"));
            i.sites.push((
                if n == 2 {
                    "https://other.example.org"
                } else {
                    origin
                }
                .into(),
                None,
            ));
            i.archived = n == 3;
            i.deleted = n == 4;
            i.favorite = n == 1;
            if n == 5 {
                i.sites[0].1 = Some(5);
            }
            v.items.push(i);
        }
        let v = Arc::new(v);
        let list = |p: &mut Picker| request(p, Some(&v), origin, Inline::List { document }, true);
        let rows = list(&mut p);
        assert!(!rows.to_string().contains("secret"));
        assert!(!rows.to_string().contains(&v.items[1].id.to_string()));
        assert_eq!(rows["rows"].as_array().unwrap().len(), 2);
        assert_eq!(rows["rows"][0]["title"], "Login 1");
        let pick = |rows: &Value, document| Inline::Pick {
            document,
            token: serde_json::from_value(rows["rows"][0]["token"].clone()).unwrap(),
        };
        assert_eq!(
            request(&mut p, Some(&v), origin, pick(&rows, Uuid::new_v4()), true)["status"],
            "expired"
        );
        assert_eq!(
            request(
                &mut p,
                Some(&v),
                "https://example.org:8443",
                pick(&rows, document),
                true
            )["status"],
            "expired"
        );
        assert_eq!(
            request(&mut p, Some(&v), origin, pick(&rows, document), true)["password"],
            "secret-1"
        );
        assert_eq!(
            request(&mut p, Some(&v), origin, pick(&rows, document), true)["status"],
            "expired"
        );
        let rows = list(&mut p);
        assert_eq!(
            request(
                &mut p,
                Some(&Arc::new(Vault::default())),
                origin,
                pick(&rows, document),
                true
            )["status"],
            "expired"
        );
        let rows = list(&mut p);
        p.0[0].expires = Instant::now();
        assert_eq!(
            request(&mut p, Some(&v), origin, pick(&rows, document), true)["status"],
            "expired"
        );
        assert_eq!(
            request(&mut p, None, origin, Inline::List { document }, false)["status"],
            "locked"
        );
        assert_eq!(
            request(&mut p, Some(&v), origin, Inline::List { document }, false)["status"],
            "busy"
        );
    }
}
