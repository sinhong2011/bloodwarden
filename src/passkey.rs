//! Discoverable ES256 credentials for Bitwarden login items and KeePassXC KPEX.
use crate::{Item, Vault, vault::seal};
use anyhow::{Context, Result, bail, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as URL},
};
use bitwarden_crypto::SymmetricCryptoKey as Key;
use ciborium::Value as C;
use reqwest::Url;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

#[derive(Clone, PartialEq)]
pub struct Credential {
    pub idx: usize,
    pub rp: String,
    pub name: String,
    id: String,
    handle: String,
    der: Zeroizing<Vec<u8>>,
    counter: u32,
    discoverable: bool,
    flags: u8,
    display: String,
    date: String,
}
#[derive(Clone, PartialEq)]
pub enum Edit {
    Add(Credential),
    Remove(usize),
    Counter(usize, u32),
}
fn parse_id(s: &str) -> Result<String> {
    if let Some(encoded) = s.strip_prefix("b64.") {
        ensure!(!URL.decode(encoded)?.is_empty(), "無效的通行金鑰");
        Ok(encoded.into())
    } else {
        Ok(URL.encode(Uuid::parse_str(s)?.as_bytes()))
    }
}
impl Credential {
    pub fn remote(
        idx: usize,
        raw: &V,
        open: impl Fn(&V) -> Result<String>,
        sealed: bool,
    ) -> Result<Self> {
        let get = |n: &str| open(&raw[n]);
        ensure!(
            get("keyType")? == "public-key"
                && get("keyAlgorithm")? == "ECDSA"
                && get("keyCurve")? == "P-256",
            "不支援此金鑰格式"
        );
        let counter = if sealed {
            u32::try_from(raw["counter"].as_u64().context("無效的簽署計數器")?)?
        } else {
            get("counter")?.parse()?
        };
        let discoverable = if sealed {
            raw["discoverable"] == true
        } else {
            get("discoverable")? == "true"
        };
        let encoded = Zeroizing::new(get("keyValue")?);
        let handle = get("userHandle")?;
        ensure!(URL.decode(&handle)?.len() <= 64, "帳戶識別碼過長");
        Ok(Self {
            idx,
            rp: get("rpId")?,
            id: parse_id(&get("credentialId")?)?,
            name: get("userName")?,
            handle,
            der: Zeroizing::new(URL.decode(encoded.as_bytes())?),
            discoverable,
            counter,
            flags: 0x18,
            display: get("userDisplayName")?,
            date: raw["creationDate"].as_str().unwrap_or_default().into(),
        })
    }
    pub fn same_id(&self, other: &Self) -> bool {
        self.id == other.id
    }
    pub fn append_legacy(&self, login: &mut V, key: &Key) -> Result<()> {
        let rows = &mut login["fido2Credentials"];
        if rows.is_null() {
            *rows = json!([])
        }
        rows.as_array_mut()
            .context("通行金鑰格式無效")?
            .push(self.record(Some(key))?);
        Ok(())
    }
    pub(crate) fn record(&self, key: Option<&Key>) -> Result<V> {
        let raw = URL.decode(&self.id)?;
        let guid = Uuid::from_slice(&raw)
            .map(|id| id.to_string())
            .unwrap_or_else(|_| format!("b64.{}", self.id));
        let mut v = json!({"creationDate":self.date});
        let encoded = Zeroizing::new(URL.encode(&*self.der));
        for (field, value) in [
            ("credentialId", guid.as_str()),
            ("keyType", "public-key"),
            ("keyAlgorithm", "ECDSA"),
            ("keyCurve", "P-256"),
            ("keyValue", encoded.as_str()),
            ("rpId", &self.rp),
            ("rpName", &self.rp),
            ("userHandle", &self.handle),
            ("userName", &self.name),
            ("userDisplayName", &self.display),
        ] {
            v[field] = if let Some(k) = key {
                seal(value, k)?
            } else {
                json!(value)
            };
        }
        if let Some(k) = key {
            v["counter"] = seal(&self.counter.to_string(), k)?;
            v["discoverable"] = seal(&self.discoverable.to_string(), k)?;
        } else {
            v["counter"] = json!(self.counter);
            v["discoverable"] = json!(self.discoverable);
        }
        Ok(v)
    }
    pub fn local(e: &keepass::db::Entry) -> Result<Self> {
        let get = |n: &str| e.get(n).context("缺少 KPEX 欄位");
        let pem = get("KPEX_PASSKEY_PRIVATE_KEY_PEM")?;
        let encoded = Zeroizing::new(
            pem.lines()
                .filter(|s| !s.starts_with("-----"))
                .map(str::trim)
                .collect::<String>(),
        );
        let id =
            get("KPEX_PASSKEY_CREDENTIAL_ID").or_else(|_| get("KPEX_PASSKEY_GENERATED_USER_ID"))?;
        let handle = get("KPEX_PASSKEY_USER_HANDLE")?;
        ensure!(
            !URL.decode(id)?.is_empty() && (1..=64).contains(&URL.decode(handle)?.len()),
            "KPEX 格式不正確"
        );
        let username = get("KPEX_PASSKEY_USERNAME").or_else(|_| get("KPXC_PASSKEY_USERNAME"))?;
        let yes = |f: &str| matches!(e.get(f), Some("1" | "true" | "True"));
        let flags = if yes("KPEX_PASSKEY_FLAG_BE") {
            if yes("KPEX_PASSKEY_FLAG_BS") { 24 } else { 8 }
        } else {
            0
        };
        Ok(Self {
            idx: 0,
            rp: get("KPEX_PASSKEY_RELYING_PARTY")?.into(),
            name: username.into(),
            display: username.into(),
            handle: handle.into(),
            der: Zeroizing::new(STANDARD.decode(encoded.as_bytes())?),
            id: id.into(),
            flags,
            counter: 0,
            discoverable: true,
            date: String::new(),
        })
    }
    fn signing_key(&self) -> Result<EcdsaKeyPair> {
        EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            &self.der,
            &SystemRandom::new(),
        )
        .map_err(|_| anyhow::anyhow!("無法載入 ES256 金鑰"))
    }
}
impl Edit {
    pub fn legacy(&self, login: &mut V, key: &Key) -> Result<()> {
        let rows = &mut login["fido2Credentials"];
        if rows.is_null() {
            *rows = json!([]);
        }
        let a = rows.as_array_mut().context("通行金鑰格式無效")?;
        match self {
            Self::Add(c) => {
                ensure!(a.is_empty(), "已有通行金鑰");
                a.push(c.record(Some(key))?);
            }
            Self::Remove(i) => {
                ensure!(*i < a.len(), "找不到通行金鑰");
                a.remove(*i);
            }
            Self::Counter(i, n) => {
                a.get_mut(*i).context("找不到通行金鑰")?["counter"] = seal(&n.to_string(), key)?
            }
        }
        Ok(())
    }
    pub fn sealed(&self, a: &mut Vec<C>) -> Result<()> {
        match self {
            Self::Add(c) => {
                ensure!(a.is_empty(), "已有通行金鑰");
                a.push(C::serialized(&c.record(None)?)?);
            }
            Self::Remove(i) => {
                ensure!(*i < a.len(), "找不到通行金鑰");
                a.remove(*i);
            }
            Self::Counter(i, n) => {
                let fields = a
                    .get_mut(*i)
                    .and_then(C::as_map_mut)
                    .context("找不到通行金鑰")?;
                fields.retain(|(k, _)| k.as_text() != Some("counter"));
                fields.push(("counter".into(), (*n).into()));
            }
        }
        Ok(())
    }
    pub fn local(&self, e: &mut keepass::db::EntryTrack<'_>) -> Result<()> {
        match self {
            Self::Add(c) => {
                ensure!(!e.fields.keys().any(|n| reserved(n)), "已有通行金鑰");
                let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
                let encoded = Zeroizing::new(STANDARD.encode(&*c.der));
                for part in encoded.as_bytes().chunks(64) {
                    pem.push_str(std::str::from_utf8(part)?);
                    pem.push('\n');
                }
                pem.push_str("-----END PRIVATE KEY-----\n");
                e.set_protected("KPEX_PASSKEY_PRIVATE_KEY_PEM", pem);
                e.set_protected("KPEX_PASSKEY_CREDENTIAL_ID", &c.id);
                e.set_protected("KPEX_PASSKEY_USER_HANDLE", &c.handle);
                for (k, v) in [
                    ("USERNAME", c.name.as_str()),
                    ("RELYING_PARTY", &c.rp),
                    ("FLAG_BE", "1"),
                    ("FLAG_BS", "0"),
                ] {
                    e.set_unprotected(format!("KPEX_PASSKEY_{k}"), v);
                }
                if !e.tags.iter().any(|t| t == "Passkey") {
                    e.tags.push("Passkey".into());
                }
            }
            Self::Remove(0) => {
                e.fields.retain(|k, _| !reserved(k));
                e.tags.retain(|t| t != "Passkey");
                e.times.last_modification = Some(keepass::db::Times::now());
            }
            _ => bail!("KPEX 不支援此操作"),
        }
        Ok(())
    }
}
pub fn reserved(s: &str) -> bool {
    s.starts_with("KPEX_PASSKEY_") || s.starts_with("KPXC_PASSKEY_")
}

#[derive(serde::Deserialize, Clone)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Ceremony {
    pub create: bool,
    pub rp: String,
    pub challenge: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    display: String,
    #[serde(default)]
    handle: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    algorithms: Vec<i32>,
}
fn cbor(value: C) -> Result<Vec<u8>> {
    let mut b = vec![];
    ciborium::into_writer(&value, &mut b)?;
    Ok(b)
}
impl Ceremony {
    pub fn validate(&self, origin: &str) -> Result<()> {
        let u = Url::parse(origin)?;
        let host = u.domain().context("通行金鑰需使用 HTTPS 網域")?;
        let rp = &self.rp;
        ensure!(
            u.scheme() == "https"
                && u.origin().ascii_serialization() == origin
                && psl::domain_str(rp).is_some()
                && (host == rp || host.ends_with(&format!(".{rp}")))
                && !rp.ends_with('.')
                && rp.is_ascii(),
            "網站與通行金鑰網域不符"
        );
        ensure!(
            (16..=1024).contains(&URL.decode(&self.challenge)?.len()) && self.ids.len() <= 128,
            "無效的驗證請求"
        );
        for id in &self.ids {
            ensure!(
                (1..=1023).contains(&URL.decode(id)?.len()),
                "無效的金鑰識別碼"
            );
        }
        if self.create {
            ensure!(
                self.algorithms.contains(&-7)
                    && !self.username.is_empty()
                    && (1..=64).contains(&URL.decode(&self.handle)?.len()),
                "僅支援 ES256 通行金鑰"
            );
            for text in [&self.username, &self.display] {
                ensure!(
                    text.len() <= 256
                        && !text.chars().any(|c| c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
                    "帳號格式無效"
                );
            }
        }
        Ok(())
    }
    pub fn matches(&self, c: &Credential) -> bool {
        !self.create
            && c.rp == self.rp
            && if self.ids.is_empty() {
                c.discoverable && !c.handle.is_empty()
            } else {
                self.ids.contains(&c.id)
            }
    }
    pub fn excluded(&self, v: &Vault) -> bool {
        v.items
            .iter()
            .filter(|i| !i.deleted)
            .flat_map(|i| &i.passkeys)
            .any(|c| c.rp == self.rp && (self.ids.contains(&c.id) || c.handle == self.handle))
    }
    fn client(&self, origin: &str) -> Result<Vec<u8>> {
        self.validate(origin)?;
        #[derive(serde::Serialize)]
        struct Client<'a> {
            r#type: &'a str,
            challenge: &'a str,
            origin: &'a str,
            #[serde(rename = "crossOrigin")]
            cross_origin: bool,
        }
        Ok(serde_json::to_vec(&Client {
            r#type: if self.create {
                "webauthn.create"
            } else {
                "webauthn.get"
            },
            challenge: &self.challenge,
            origin,
            cross_origin: false,
        })?)
    }
    fn auth(&self, flags: u8, counter: u32) -> Vec<u8> {
        let mut auth = Sha256::digest(self.rp.as_bytes()).to_vec();
        auth.push(flags | 0x05);
        auth.extend(counter.to_be_bytes());
        auth
    }
    pub fn register(&self, origin: &str, local: bool) -> Result<(Item, V)> {
        ensure!(self.create, "無效請求");
        let client = self.client(origin)?;
        let der =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new())
                .map_err(|_| anyhow::anyhow!("無法建立通行金鑰"))?;
        let uuid = Uuid::new_v4();
        let c = Credential {
            idx: 0,
            rp: self.rp.clone(),
            name: self.username.clone(),
            id: URL.encode(uuid.as_bytes()),
            handle: self.handle.clone(),
            der: Zeroizing::new(der.as_ref().to_vec()),
            counter: 0,
            discoverable: true,
            flags: if local { 8 } else { 24 },
            display: self.display.clone(),
            date: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        };
        let key = c.signing_key()?;
        let public = key.public_key().as_ref();
        let cose = cbor(C::Map(vec![
            (1.into(), 2.into()),
            (3.into(), (-7).into()),
            ((-1).into(), 1.into()),
            ((-2).into(), C::Bytes(public[1..33].to_vec())),
            ((-3).into(), C::Bytes(public[33..].to_vec())),
        ]))?;
        let mut auth = self.auth(c.flags | 0x40, 0);
        auth.extend([0; 16]);
        auth.extend([0, 16]);
        auth.extend(uuid.as_bytes());
        auth.extend(cose);
        let att = cbor(C::Map(vec![
            ("fmt".into(), "none".into()),
            ("attStmt".into(), C::Map(vec![])),
            ("authData".into(), C::Bytes(auth.clone())),
        ]))?;
        let reply = json!({"id":c.id,"clientDataJSON":URL.encode(client),"attestationObject":URL.encode(att),"authenticatorData":URL.encode(auth),"publicPoint":URL.encode(public)});
        let mut item = Item::new();
        item.name = self.rp.clone();
        item.data.insert("username", self.username.clone());
        item.data.insert("uri", origin.into());
        item.key_edit = Some(Edit::Add(c));
        Ok((item, reply))
    }
    pub fn assertion(&self, origin: &str, c: &Credential) -> Result<(Option<Edit>, V)> {
        ensure!(self.matches(c), "通行金鑰不符合請求");
        let client = self.client(origin)?;
        let next = if c.counter == 0 {
            0
        } else {
            c.counter.checked_add(1).context("金鑰計數器已達上限")?
        };
        let auth = self.auth(c.flags, next);
        let mut data = auth.clone();
        data.extend(Sha256::digest(&client));
        let signature = c
            .signing_key()?
            .sign(&SystemRandom::new(), &data)
            .map_err(|_| anyhow::anyhow!("通行金鑰簽署失敗"))?;
        let edit = (next != 0).then_some(Edit::Counter(c.idx, next));
        Ok((
            edit,
            json!({"id":c.id,"clientDataJSON":URL.encode(client),"authenticatorData":URL.encode(auth),"signature":URL.encode(signature.as_ref()),"userHandle":c.handle}),
        ))
    }
}

pub enum Choice {
    Create,
    Sign(Uuid, usize),
}
impl crate::Bloodwarden {
    pub fn use_passkey(&mut self, choice: Choice) {
        use crate::{Change, Connection, hello};
        use std::{
            sync::{Arc, mpsc},
            time::Instant,
        };
        let Some(req) = self.bridge.request.take() else {
            return;
        };
        let Some(op) = req.passkey.clone() else {
            return;
        };
        let Some(conn) = &self.connection else { return };
        let window = hello::owner();
        let session = conn.session.clone();
        let vault = conn.vault.clone();
        let origin = req.origin.clone();
        let until = req.until;
        let (tx, rx) = mpsc::channel();
        let guard = Arc::new(());
        let lease = Arc::downgrade(&guard);
        self.signing = Some((req, rx, guard));
        self.spawn(move || {
            op.validate(&origin)?;
            ensure!(Instant::now() < until, "請求已逾時");
            let prompt = if op.create {
                crate::lang::localized!(
                    "為 {origin} 建立通行金鑰（{}）",
                    "Create a passkey for {origin} ({})",
                    "为 {origin} 创建通行密钥（{}）",
                    op.rp
                )
            } else {
                crate::lang::localized!(
                    "為 {origin} 使用通行金鑰（{}）",
                    "Use a passkey for {origin} ({})",
                    "为 {origin} 使用通行密钥（{}）",
                    op.rp
                )
            };
            hello::verify(window, &prompt)?;
            ensure!(
                Instant::now() < until && lease.upgrade().is_some(),
                "驗證已取消"
            );
            let (save, response) = match choice {
                Choice::Create => {
                    ensure!(
                        !session.offline() && !op.excluded(&vault),
                        "無法建立重複或唯讀的金鑰"
                    );
                    let (item, res) = op.register(&origin, vault.local)?;
                    (Some(item), res)
                }
                Choice::Sign(id, idx) => {
                    let item = vault
                        .get(id)
                        .filter(|i| !i.deleted && !i.archived)
                        .context("找不到登入項目")?;
                    let c = item.passkeys.get(idx).context("找不到通行金鑰")?;
                    let (update, res) = op.assertion(&origin, c)?;
                    let save = update.map(|edit| {
                        let mut i = item.clone();
                        i.key_edit = Some(edit);
                        i
                    });
                    (save, res)
                }
            };
            let (vault, selection) = if let Some(item) = save {
                let (v, selected) = session.apply(&vault, Change::Save(Box::new(item)))?;
                ensure!(
                    selected
                        .and_then(|id| v.get(id))
                        .is_some_and(|i| i.passkeys.iter().any(|c| response["id"] == c.id)),
                    "重新同步後無法確認通行金鑰"
                );
                (Arc::new(v), selected)
            } else {
                (vault, None)
            };
            tx.send(response)
                .map_err(|_| anyhow::anyhow!("驗證已取消"))?;
            Ok((
                Connection {
                    session,
                    vault,
                    sync: Default::default(),
                },
                selection,
            ))
        });
    }
}
#[cfg(test)]
pub fn fixture() -> Ceremony {
    Ceremony {
        create: true,
        rp: "example.org".into(),
        challenge: URL.encode([35; 32]),
        username: "test@example.org".into(),
        display: "Test".into(),
        handle: URL.encode([17; 16]),
        ids: vec![],
        algorithms: vec![-7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ORIGIN: &str = "https://login.example.org";
    #[test]
    fn webauthn_roundtrip() -> Result<()> {
        let mut op = fixture();
        let (mut i, registration) = op.register(ORIGIN, false)?;
        let Some(Edit::Add(mut c)) = i.key_edit.take() else {
            panic!()
        };
        let attested = URL.decode(registration["authenticatorData"].as_str().unwrap())?;
        assert_eq!(&attested[..32], Sha256::digest(op.rp.as_bytes()).as_slice());
        assert_eq!(&attested[55..71], URL.decode(&c.id)?);
        assert_eq!(attested[32], 0x5d);
        let att: C = ciborium::from_reader(
            URL.decode(registration["attestationObject"].as_str().unwrap())?
                .as_slice(),
        )?;
        assert!(
            att.as_map()
                .unwrap()
                .contains(&("authData".into(), C::Bytes(attested)))
        );
        let mut vault = Vault::default();
        i.passkeys.push(c.clone());
        vault.items.push(i);
        op.handle = URL.encode([1; 16]);
        assert!(!op.excluded(&vault));
        op.ids.push(c.id.clone());
        assert!(op.excluded(&vault));
        op.create = false;
        let (edit, assertion) = op.assertion(ORIGIN, &c)?;
        assert!(edit.is_none());
        let get = |n: &str| URL.decode(assertion[n].as_str().unwrap()).unwrap();
        let client = get("clientDataJSON");
        let parsed: V = serde_json::from_slice(&client)?;
        assert_eq!(
            parsed,
            json!({"type":"webauthn.get","origin":ORIGIN,"challenge":op.challenge,"crossOrigin":false})
        );
        let mut signed = get("authenticatorData");
        signed.extend(Sha256::digest(&client));
        let pk = ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_ASN1,
            URL.decode(registration["publicPoint"].as_str().unwrap())?,
        );
        pk.verify(&signed, &get("signature")).unwrap();
        *signed.last_mut().unwrap() ^= 1;
        assert!(pk.verify(&signed, &get("signature")).is_err());
        if std::env::var_os("BLOODWARDEN_INTEROP_TEST").is_some() {
            std::fs::write(
                ".build/passkey-fixture.json",
                serde_json::to_vec(&[registration, assertion])?,
            )?;
        }
        c.counter = 5;
        assert!(matches!(
            op.assertion(ORIGIN, &c)?.0,
            Some(Edit::Counter(0, 6))
        ));
        op.ids = vec![URL.encode([0; 16])];
        assert!(op.assertion(ORIGIN, &c).is_err());
        Ok(())
    }
    #[test]
    fn scope_checks() {
        let mut op = fixture();
        for bad in [
            "http://login.example.org",
            "https://example.org.evil.net",
            "https://badexample.org",
            "https://example.org/test",
            "https://evil.net@example.org",
        ] {
            assert!(op.validate(bad).is_err());
        }
        for suffix in ["co.uk", "com", "github.io"] {
            op.rp = suffix.into();
            assert!(op.validate(&format!("https://alice.{suffix}")).is_err());
        }
        op = fixture();
        op.algorithms = vec![-257];
        assert!(op.validate(ORIGIN).is_err());
        op = fixture();
        op.challenge = "AA".into();
        assert!(op.validate(ORIGIN).is_err());
    }
}
