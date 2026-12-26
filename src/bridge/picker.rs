//! Short-lived, one-use choices. No item UUID or secret leaves the vault during list.
use super::*;

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Inline {
    List { document: Uuid },
    Pick { document: Uuid, token: Uuid },
}
struct Offer {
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
                self.0.retain(|o| o.document != *document);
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
            Inline::Pick { document, token } => {
                let Some(index) = self
                    .0
                    .iter()
                    .position(|o| o.document == *document && o.origin == req.origin)
                else {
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
        let (tx, rx) = mpsc::sync_channel(1);
        let req = Request {
            origin: origin.into(),
            inline: Some(op),
            passkey: None,
            save: None,
            until: Instant::now() + Duration::from_secs(2),
            reply: tx,
        };
        p.answer(&req, v, ready).unwrap();
        serde_json::from_slice(&rx.try_recv().unwrap()).unwrap()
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
