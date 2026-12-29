//! Bitwarden Send, organization collections and personal JSON transfers.
mod csv_io;
mod delivery;
use super::*;
use crate::vault::{binary, fields, open, seal, section};
use base64::engine::general_purpose::STANDARD;
use bitwarden_crypto::{EncString, KeyDecryptable, KeyEncryptable, OctetStreamBytes, PinKey};
pub use csv_io::{export_csv, parse_csv};
pub use delivery::Source;
use std::collections::HashMap;

pub struct Link {
    pub id: Uuid,
    pub name: String,
    pub file: bool,
    pub access: String,
    pub key: Zeroizing<Vec<u8>>,
    pub count: u64,
    pub expires: String,
    pub disabled: bool,
}
impl Link {
    pub fn url(&self, server: &str) -> String {
        let root = if server == US {
            "https://send.bitwarden.com/#".to_string()
        } else {
            format!("{}/#/send/", server.trim_end_matches('/'))
        };
        format!(
            "{root}{}/{}",
            self.access,
            URL_SAFE_NO_PAD.encode(&*self.key)
        )
    }
}
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub collections: Vec<(Uuid, String, bool)>,
}
#[derive(Default)]
pub struct Directory {
    pub orgs: Vec<Organization>,
    pub links: Vec<Link>,
}
fn rows(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn id(v: &V) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}
fn send_key(bytes: [u8; 16]) -> Key {
    Key::Aes256CbcHmacKey(bitwarden_crypto::derive_shareable_key(
        Zeroizing::new(bytes),
        "send",
        Some("send"),
    ))
}
impl Directory {
    pub fn decode(raw: &V, key: &Key, orgs: &HashMap<&str, (&str, Key)>) -> Self {
        let mut out = Self::default();
        for (&oid, (name, k)) in orgs {
            let Ok(org) = oid.parse() else { continue };
            let collections = rows(&raw["collections"])
                .iter()
                .filter(|c| c["organizationId"] == oid)
                .filter_map(|c| {
                    Some((
                        id(&c["id"])?,
                        open(&c["name"], k).ok()?,
                        c["readOnly"] != true && c["hidePasswords"] != true,
                    ))
                })
                .collect();
            out.orgs.push(Organization {
                id: org,
                name: name.to_string(),
                collections,
            });
        }
        out.orgs.sort_by_key(|o| o.name.clone());
        out.links = rows(&raw["sends"])
            .iter()
            .filter_map(|r| {
                let bytes = Zeroizing::new(binary(&r["key"], key).ok()?);
                let k = send_key(bytes.as_slice().try_into().ok()?);
                let access = r["accessId"].as_str()?;
                if access.is_empty()
                    || !access
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                {
                    return None;
                }
                Some(Link {
                    id: id(&r["id"])?,
                    file: r["type"] == 1,
                    name: open(&r["name"], &k).ok()?,
                    access: access.into(),
                    key: bytes,
                    count: r["accessCount"].as_u64().unwrap_or(0),
                    expires: r["expirationDate"]
                        .as_str()
                        .or_else(|| r["deletionDate"].as_str())
                        .unwrap_or("")
                        .into(),
                    disabled: r["disabled"] == true,
                })
            })
            .collect();
        out
    }
}
pub enum Operation {
    Invite {
        org: Uuid,
        email: String,
        ids: Vec<Uuid>,
    },
    File {
        title: String,
        source: Source,
        password: Zeroizing<String>,
        hours: u32,
        limit: u32,
    },
    Send {
        title: String,
        text: Zeroizing<String>,
        password: Zeroizing<String>,
        hours: u32,
        limit: u32,
    },
    Revoke(Uuid),
    Leave(Uuid),
    Collections {
        item: Uuid,
        org: Uuid,
        ids: Vec<Uuid>,
    },
    Import(Import),
}
fn send_body(
    key: &Key,
    title: &str,
    text: &str,
    password: &str,
    hours: u32,
    limit: u32,
) -> Result<(V, Key)> {
    ensure!(
        !title.trim().is_empty()
            && !text.trim().is_empty()
            && text.len() <= 10000
            && (1..=720).contains(&hours)
            && (1..=1000).contains(&limit),
        "請檢查分享內容、時效與次數"
    );
    let secret = Zeroizing::new(rand::random::<[u8; 16]>());
    let k = send_key(*secret);
    let wrapped: EncString = OctetStreamBytes::from(secret.to_vec()).encrypt_with_key(key)?;
    let expiry = (chrono::Utc::now() + chrono::Duration::hours(hours.into()))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut body = json!({"type":0,"name":seal(title,&k)?,"notes":null,"key":wrapped.to_string(),"text":{"text":seal(text,&k)?,"hidden":true},"maxAccessCount":limit,"expirationDate":expiry,"deletionDate":expiry,"disabled":false,"hideEmail":true,"authType":2,"password":null});
    if !password.is_empty() {
        let mut hash = Zeroizing::new([0u8; 32]);
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(100000).unwrap(),
            &*secret,
            password.as_bytes(),
            &mut *hash,
        );
        body["password"] = json!(STANDARD.encode(*hash));
        body["authType"] = json!(1);
    }
    Ok((body, k))
}
impl Session {
    pub(crate) fn organization_report(&self, org: Uuid, events: bool) -> Result<Vec<String>> {
        ensure!(!self.offline, "需要連線");
        let base = format!("{}/organizations/{org}", self.api);
        let members = json_response(self.request(self.client.get(format!("{base}/users")))?)?;
        let mut labels = HashMap::new();
        let mut lines = vec![];
        for m in rows(&members["data"]) {
            let name = m["name"].as_str().unwrap_or("");
            let email = m["email"].as_str().unwrap_or("");
            let label = if name.is_empty() {
                email.into()
            } else {
                format!("{name}  ·  {email}")
            };
            for key in ["userId", "id"] {
                if let Some(uid) = id(&m[key]) {
                    labels.insert(uid, label.clone());
                }
            }
            lines.push(label);
        }
        if !events {
            lines.sort();
            return Ok(lines);
        }
        let end = chrono::Utc::now();
        let start = end - chrono::Duration::days(7);
        let res = json_response(
            self.request(self.client.get(format!("{base}/events")).query(&[
                (
                    "start",
                    start.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                ),
                (
                    "end",
                    end.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                ),
            ]))?,
        )?;
        Ok(rows(&res["data"])
            .iter()
            .map(|e| {
                let who = id(&e["actingUserId"])
                    .or_else(|| id(&e["userId"]))
                    .and_then(|uid| labels.get(&uid))
                    .map_or("—", String::as_str);
                format!(
                    "{}   ·   {}   ·   #{}",
                    e["date"].as_str().unwrap_or(""),
                    who,
                    e["type"]
                )
            })
            .collect())
    }
    pub(super) fn cloud(&self, v: &Vault, op: Operation) -> Result<(Vault, Option<Uuid>)> {
        ensure!(!self.offline && !v.local, "需要連線");
        let api = &self.api;
        let mut selected = None;
        match op {
            Operation::Send {
                title,
                text,
                password,
                hours,
                limit,
            } => {
                let (body, _) = send_body(&self.key, &title, &text, &password, hours, limit)?;
                self.request(self.client.post(format!("{api}/sends")).json(&body))?;
            }
            Operation::File {
                title,
                source,
                password,
                hours,
                limit,
            } => {
                let (body, k) = send_body(&self.key, &title, "file", &password, hours, limit)?;
                self.upload_send(v, source, body, &k)?;
            }
            Operation::Invite { org, email, ids } => self.invite(v, org, &email, &ids)?,
            Operation::Leave(org) => {
                ensure!(v.cloud.orgs.iter().any(|o| o.id == org), "找不到組織");
                self.request(
                    self.client
                        .post(format!("{api}/organizations/{org}/leave"))
                        .body(""),
                )?;
            }
            Operation::Revoke(sid) => {
                ensure!(v.cloud.links.iter().any(|s| s.id == sid), "找不到分享連結");
                self.request(self.client.delete(format!("{api}/sends/{sid}")))?;
            }
            Operation::Import(import) => {
                let body = import.payload(&self.key, v)?;
                self.request(
                    self.client
                        .post(format!("{api}/ciphers/import"))
                        .json(&body),
                )?;
            }
            Operation::Collections { item, org, ids } => {
                let (fresh, _) = self.snapshot()?;
                let entry = fresh.get(item).context("找不到項目")?;
                ensure!(
                    fresh.owner == v.owner && v.get(item).is_some_and(|i| i.raw == entry.raw),
                    "項目已變更，請重新同步"
                );
                let group = fresh
                    .cloud
                    .orgs
                    .iter()
                    .find(|o| o.id == org)
                    .context("找不到組織")?;
                ensure!(
                    !ids.is_empty()
                        && ids
                            .iter()
                            .all(|id| group.collections.iter().any(|c| c.0 == *id && c.2)),
                    "請選擇可寫入的集合"
                );
                if entry.personal() {
                    ensure!(
                        entry.editable() && (!entry.has_passkey || !entry.passkeys.is_empty()),
                        "無法轉移此通行金鑰"
                    );
                    let key = fresh
                        .org_keys
                        .get(&org.to_string())
                        .context("找不到組織金鑰")?;
                    let mut draft = entry.clone();
                    draft.id = Uuid::nil();
                    draft.additions = custom(entry).to_vec();
                    let mut body = draft.encode(None, key, &v.owner)?;
                    if !entry.attachments.is_empty() {
                        let individual = crate::vault::item_key(&entry.raw, &self.key)?;
                        let source = individual.as_ref().unwrap_or(&self.key);
                        let mut files = json!({});
                        for a in rows(&entry.raw["attachments"]) {
                            let fid = a["id"].as_str().context("缺少附件識別碼")?;
                            let bytes = binary(&a["key"], source)
                                .context("舊版附件沒有獨立金鑰，無法轉移")?;
                            let wrapped: EncString =
                                OctetStreamBytes::from(bytes).encrypt_with_key(key)?;
                            files[fid] = json!({"key":wrapped.to_string(),"fileName":seal(&open(&a["fileName"],source)?,key)?});
                        }
                        body["attachments2"] = files;
                    }
                    body["organizationId"] = json!(org);
                    body["lastKnownRevisionDate"] = entry.raw["revisionDate"].clone();
                    self.request(
                        self.client
                            .put(format!("{api}/ciphers/{item}/share"))
                            .json(&json!({"cipher":body,"collectionIds":ids})),
                    )?;
                } else {
                    ensure!(
                        id(&entry.raw["organizationId"]) == Some(org)
                            && entry.raw["edit"] != false
                            && rows(&entry.raw["collectionIds"]).iter().all(|cid| group
                                .collections
                                .iter()
                                .any(|c| Some(c.0) == id(cid) && c.2)),
                        "沒有集合管理權限"
                    );
                    self.request(
                        self.client
                            .put(format!("{api}/ciphers/{item}/collections_v2"))
                            .json(&json!({"collectionIds":ids})),
                    )?;
                }
                selected = Some(item);
            }
        }
        Ok((
            self.sync()
                .context("已送出變更，但同步失敗，請先重新同步確認結果")?,
            selected,
        ))
    }
}
fn custom(i: &Item) -> &[(String, String, bool)] {
    &i.custom
}

fn pin(password: &str, doc: &V) -> Result<PinKey> {
    let salt = doc["salt"].as_str().context("缺少鹽值")?;
    ensure!(salt.len() <= 256 && !password.is_empty(), "請輸入檔案密碼");
    let p = json!({"kdf":doc["kdfType"],"kdfIterations":doc["kdfIterations"],"kdfMemory":doc["kdfMemory"],"kdfParallelism":doc["kdfParallelism"]});
    Ok(PinKey::derive(
        password.as_bytes(),
        salt.as_bytes(),
        &kdf(&p)?,
    )?)
}
pub fn export(v: &Vault, only: Option<Uuid>, password: &str) -> Result<Vec<u8>> {
    ensure!(
        !v.local && password.chars().count() >= 12,
        "請使用至少 12 個字元的匯出密碼"
    );
    let mut items = vec![];
    for i in v
        .items
        .iter()
        .filter(|i| i.personal() && !i.deleted && only.is_none_or(|x| x == i.id))
    {
        let mut sub = json!({});
        for &(field, _, _) in fields(i.kind) {
            if field != "uri" {
                sub[field] = json!(i.get(field));
            }
        }
        if i.kind == 1 {
            sub["uris"] = json!(
                i.sites
                    .iter()
                    .map(|(u, m)| json!({"uri":u,"match":m}))
                    .collect::<Vec<_>>()
            );
            if i.sites.is_empty() && !i.get("uri").is_empty() {
                sub["uris"] = json!([{"uri":i.get("uri"),"match":null}]);
            }
            ensure!(
                !i.has_passkey || !i.passkeys.is_empty(),
                "有不支援的通行金鑰"
            );
            sub["fido2Credentials"] = V::Array(
                i.passkeys
                    .iter()
                    .map(|c| c.record(None))
                    .collect::<Result<_>>()?,
            );
        }
        if i.kind == 2 {
            sub["type"] = json!(0);
        }
        let mut row = json!({"id":i.id,"type":i.kind,"name":i.name,"notes":i.notes,"folderId":(!i.folder.is_empty()).then_some(&i.folder),"organizationId":null,"favorite":i.favorite,"reprompt":0,
            "fields":custom(i).iter().map(|(n,x,h)|json!({"name":n,"value":x,"type":u8::from(*h)})).collect::<Vec<_>>(),
            "passwordHistory":i.history.iter().map(|(d,p)|json!({"lastUsedDate":d,"password":p})).collect::<Vec<_>>()});
        row[section(i.kind)] = sub;
        items.push(row);
    }
    ensure!(!items.is_empty(), "沒有可匯出的個人項目");
    let folders = v
        .folders
        .iter()
        .filter(|(id, _)| only.is_none() || items.iter().any(|x| x["folderId"] == *id))
        .map(|(id, n)| json!({"id":id,"name":n}))
        .collect::<Vec<_>>();
    let plain = json!({"encrypted":false,"folders":folders,"items":items});
    let mut doc = json!({"encrypted":true,"passwordProtected":true,"salt":STANDARD.encode(rand::random::<[u8;16]>()),"kdfType":0,"kdfIterations":600000,"kdfMemory":null,"kdfParallelism":null});
    let key = pin(password, &doc)?;
    let check: EncString = Uuid::new_v4().to_string().encrypt_with_key(&key)?;
    let data: EncString = plain.to_string().encrypt_with_key(&key)?;
    doc["encKeyValidation_DO_NOT_EDIT"] = json!(check.to_string());
    doc["data"] = json!(data.to_string());
    Ok(serde_json::to_vec_pretty(&doc)?)
}
pub struct Import {
    pub items: Vec<Item>,
    pub folders: HashMap<String, String>,
    pub skipped: usize,
}
impl Import {
    pub fn parse(bytes: &[u8], pw: &str, v: &Vault) -> Result<Self> {
        ensure!(bytes.len() <= 32 * 1024 * 1024, "檔案超過 32 MB");
        let mut doc: V = serde_json::from_slice(bytes).context("無效的 Bitwarden JSON")?;
        if doc["encrypted"] == true {
            ensure!(doc["passwordProtected"] == true, "請選用密碼保護的 JSON");
            let key = pin(pw, &doc)?;
            let enc: EncString = doc["data"].as_str().context("缺少密文")?.parse()?;
            let plain: Zeroizing<String> =
                Zeroizing::new(enc.decrypt_with_key(&key).context("密碼錯誤或檔案損壞")?);
            doc = serde_json::from_str(&plain)?;
        }
        let mut out = Self {
            items: vec![],
            folders: HashMap::new(),
            skipped: 0,
        };
        for f in rows(&doc["folders"]) {
            if let (Some(id), Some(name)) = (f["id"].as_str(), f["name"].as_str()) {
                out.folders.insert(id.into(), name.into());
            }
        }
        let entries = doc["items"].as_array().context("找不到 items")?;
        ensure!(entries.len() <= 10000, "每次最多匯入 10000 筆");
        let mut seen = std::collections::HashSet::new();
        for r in entries {
            let Some(kind) = r["type"].as_u64().filter(|n| (1..=8).contains(n)) else {
                out.skipped += 1;
                continue;
            };
            let text = |x: &V| x.as_str().unwrap_or("").to_string();
            let mut i = Item {
                kind: kind as u8,
                name: text(&r["name"]),
                notes: text(&r["notes"]),
                folder: text(&r["folderId"]),
                favorite: r["favorite"] == true,
                ..Item::new()
            };
            if i.name.trim().is_empty()
                || !r["organizationId"].is_null()
                || r["deletedDate"].is_string()
                || r["reprompt"].as_u64().unwrap_or(0) != 0
            {
                out.skipped += 1;
                continue;
            }
            let sub = &r[section(i.kind)];
            ensure!(sub.is_object(), "缺少項目資料");
            for &(field, _, _) in fields(i.kind) {
                i.data.insert(field, text(&sub[field]));
            }
            for uri in rows(&sub["uris"]) {
                i.sites.push((text(&uri["uri"]), uri["match"].as_u64()));
            }
            if let Some((url, _)) = i.sites.first() {
                i.data.insert("uri", url.clone());
            }
            for f in rows(&r["fields"]) {
                i.additions
                    .push((text(&f["name"]), text(&f["value"]), f["type"] != 0));
            }
            for p in rows(&r["passwordHistory"]) {
                i.history
                    .push((text(&p["lastUsedDate"]), text(&p["password"])));
            }
            for (idx, c) in rows(&sub["fido2Credentials"]).iter().enumerate() {
                i.passkeys.push(crate::passkey::Credential::remote(
                    idx,
                    c,
                    |x| Ok(text(x)),
                    c["counter"].is_number(),
                )?);
            }
            if id(&r["id"]).is_some_and(|uid| v.get(uid).is_some()) || !seen.insert(r.to_string()) {
                out.skipped += 1;
                continue;
            }
            out.items.push(i);
        }
        Ok(out)
    }
    fn payload(self, key: &Key, v: &Vault) -> Result<V> {
        ensure!(!self.items.is_empty(), "沒有可匯入的項目");
        let mut folders = vec![];
        let mut relations = vec![];
        let mut names = vec![];
        let mut ciphers = vec![];
        for (idx, mut item) in self.items.into_iter().enumerate() {
            if let Some(name) = self.folders.get(&item.folder) {
                let j = if let Some(j) = names.iter().position(|n| n == name) {
                    j
                } else {
                    names.push(name.clone());
                    folders.push(json!({"name":seal(name,key)?}));
                    folders.len() - 1
                };
                relations.push(json!({"key":idx,"value":j}));
            }
            item.folder.clear();
            ciphers.push(item.encode(None, key, &v.owner)?);
        }
        Ok(json!({"ciphers":ciphers,"folders":folders,"folderRelationships":relations}))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    #[test]
    fn protected_json_roundtrip() -> Result<()> {
        let raw = json!({"encrypted":false,"items":[{"name":"demo","type":1,"login":{"username":"a","password":"test-only","uris":[{"uri":"https://example.org","match":2}]}}]});
        let mut v = Vault::default();
        v.items = Import::parse(&serde_json::to_vec(&raw)?, "", &v)?.items;
        let data = export(&v, None, "test password 123")?;
        // Optional cross-check with Triwarden's independent verifier, using synthetic data only.
        if let Some(verifier) = std::env::var_os("BLOODWARDEN_VERIFY_EXPORT") {
            let dir = tempfile::tempdir()?;
            let file = dir.path().join("fixture.json");
            std::fs::write(&file, &data)?;
            ensure!(
                std::process::Command::new("python")
                    .arg("-B")
                    .arg(verifier)
                    .arg(file)
                    .arg("test password 123")
                    .status()?
                    .success(),
                "independent export check failed"
            );
        }
        ensure!(!String::from_utf8_lossy(&data).contains("test-only"));
        ensure!(Import::parse(&data, "wrong", &Vault::default()).is_err());
        let imported = Import::parse(&data, "test password 123", &Vault::default())?;
        ensure!(imported.items[0].get("password") == "test-only");
        Ok(())
    }
    pub(crate) fn kiri_send(s: &Session, v: &Vault) -> Result<()> {
        let marker = Uuid::new_v4().to_string();
        let (v, _) = s.cloud(
            v,
            Operation::Send {
                title: marker.clone(),
                text: Zeroizing::new("fixture".into()),
                password: Zeroizing::new(String::new()),
                hours: 1,
                limit: 1,
            },
        )?;
        let link = v
            .cloud
            .links
            .iter()
            .find(|l| l.name == marker)
            .context("missing Send")?;
        let id = link.id;
        let check = (|| -> Result<()> {
            let response = send(
                s.client
                    .post(format!("{}/sends/access/{}", s.api, link.access))
                    .json(&json!({"password":null})),
            )?;
            let res = if response.status().as_u16() == 404 {
                let auth = json_response(send(
                    s.client
                        .post(format!("{KIRI}/identity/connect/token"))
                        .form(&[
                            ("grant_type", "send_access"),
                            ("client_id", "send"),
                            ("send_id", link.access.as_str()),
                        ]),
                )?)?;
                let token = auth["access_token"].as_str().context("Send grant")?;
                json_response(send(
                    s.client
                        .post(format!("{}/sends/access", s.api))
                        .bearer_auth(token)
                        .json(&json!({})),
                )?)?
            } else {
                json_response(response)?
            };
            ensure!(
                open(
                    &res["text"]["text"],
                    &send_key(link.key.as_slice().try_into()?)
                )? == "fixture"
            );
            Ok(())
        })();
        let (v, _) = s.cloud(&v, Operation::Revoke(id))?;
        ensure!(!v.cloud.links.iter().any(|l| l.id == id));
        check
    }
    pub(crate) fn kiri_import_org(s: &Session, v: &Vault) -> Result<()> {
        let name = Uuid::new_v4().to_string();
        let data = json!({"encrypted":false,"items":[{"type":1,"name":name,"login":{"username":"test","password":"fixture","uris":[{"uri":"https://example.org","match":2},{"uri":"https://example.net","match":1}]}}]});
        let import = Import::parse(&serde_json::to_vec(&data)?, "", v)?;
        let (v, _) = s.cloud(v, Operation::Import(import))?;
        let item = v
            .items
            .iter()
            .find(|x| x.name == name)
            .context("missing import")?;
        let id = item.id;
        let result = (|| -> Result<()> {
            ensure!(item.sites.len() == 2 && item.get("password") == "fixture");
            let o = v
                .cloud
                .orgs
                .iter()
                .find(|o| o.collections.iter().any(|c| c.2))
                .context("missing writable collection")?;
            let col = o.collections.iter().find(|c| c.2).unwrap().0;
            let members = s.organization_report(o.id, false)?;
            ensure!(!members.is_empty(), "empty members");
            let assign = || Operation::Collections {
                item: id,
                org: o.id,
                ids: vec![col],
            };
            let tmp = tempfile::tempdir()?;
            let file = tmp.path().join("transfer.bin");
            std::fs::write(&file, b"fixture")?;
            use crate::attachments::Operation as FileOp;
            let (v, _) = s.apply(&v, Change::Files(id, FileOp::Add(vec![file])))?;
            let (next, _) = s.cloud(&v, assign())?;
            let out = tmp.path().join("test.bin");
            s.apply(
                &next,
                Change::Files(id, FileOp::Export("transfer.bin".into(), out.clone())),
            )?;
            ensure!(std::fs::read(out)? == b"fixture");
            let moved = next.get(id).context("missing shared cipher")?;
            ensure!(
                !moved.personal() && moved.get("password") == "fixture" && moved.sites.len() == 2
            );
            let (after, _) = s.cloud(&next, assign())?;
            ensure!(after.get(id).is_some_and(|i| i.name == name));
            Ok(())
        })();
        s.request(s.client.delete(format!("{}/ciphers/{id}", s.api)))?;
        result
    }
}
