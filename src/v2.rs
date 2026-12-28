//! V2 account proofs and versioned CBOR vault items. The SDK owns the cryptography.
use crate::vault::{Item, fields, section};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_crypto::{
    CoseSerializable, CoseSign1Bytes, KeyStore, SignedObject, SignedPublicKey, SigningNamespace,
    SymmetricCryptoKey as Key, SymmetricKeyAlgorithm, key_slot_ids,
    safe::{DataEnvelope, DataEnvelopeNamespace, SealableVersionedData},
};
use ciborium::Value as C;
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;

key_slot_ids! {
    #[symmetric] pub enum Sym { User, #[local] Local(LocalId), }
    #[private] pub enum Priv { Account, #[local] Local(LocalId), }
    #[signing] pub enum Sign { Account, #[local] Local(LocalId), }
    pub Slots => Sym, Priv, Sign;
}

pub fn active(k: &Key) -> bool {
    matches!(k, Key::XAes256GcmKey(_))
}
fn field<'a>(obj: &'a V, name: &str) -> Result<&'a str> {
    obj[name].as_str().context("缺少必要的金鑰資料")
}
// Login response fields may be PascalCase. Only normalize known proof keys.
fn prop<'a>(v: &'a V, name: &str) -> &'a V {
    let mut upper = name.to_owned();
    upper[..1].make_ascii_uppercase();
    v.get(name).unwrap_or(&v[upper])
}
pub fn validate(key: &Key, source: &V) -> Result<()> {
    if !active(key) {
        ensure!(matches!(key, Key::Aes256CbcHmacKey(_)), "不支援此帳戶金鑰");
        ensure!(
            prop(
                prop(prop(source, "accountKeys"), "securityState"),
                "securityVersion"
            ) != 2,
            "帳戶安全版本不符"
        );
        return Ok(());
    }
    let account = prop(source, "accountKeys");
    let sig = prop(account, "signatureKeyPair");
    let pair = prop(account, "publicKeyEncryptionKeyPair");
    let state = prop(account, "securityState");
    let required = |v: &V, n: &str| -> Result<String> {
        Ok(prop(v, n).as_str().context("V2 帳戶證明不完整")?.to_owned())
    };
    let wrapped = required(pair, "wrappedPrivateKey")?;
    let private = prop(source, "privateKey");
    ensure!(private.is_null() || private == &wrapped, "私密金鑰不一致");
    ensure!(prop(state, "securityVersion") == 2, "帳戶安全版本不符");
    let store = KeyStore::<Slots>::default();
    let mut ctx = store.context_mut();
    let user = ctx.add_local_symmetric_key(key.clone());
    let sign = ctx.unwrap_signing_key(user, &required(sig, "wrappedSigningKey")?.parse()?)?;
    let verifier = ctx.get_verifying_key(sign)?;
    ensure!(
        verifier.to_cose().to_vec() == STANDARD.decode(required(sig, "verifyingKey")?)?,
        "簽章金鑰不一致"
    );
    let proof = SignedObject::from_cose(&CoseSign1Bytes::from(
        STANDARD.decode(required(state, "securityState")?)?,
    ))?;
    let verified: V = proof.verify_and_unwrap(&verifier, &SigningNamespace::SecurityState)?;
    ensure!(verified == json!({"version":2}), "帳戶版本簽章無效");
    let signed: SignedPublicKey = required(pair, "signedPublicKey")?.parse()?;
    let public = signed.verify_and_unwrap(&verifier)?.to_der()?.to_vec();
    let private = ctx.unwrap_private_key(user, &wrapped.parse()?)?;
    ensure!(
        public == STANDARD.decode(required(pair, "publicKey")?)?
            && public == ctx.get_public_key(private)?.to_der()?.to_vec(),
        "帳戶公鑰驗證失敗"
    );
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Blob {
    version: String,
    content: Content,
    #[serde(flatten)]
    extra: BTreeMap<String, C>,
}
#[derive(Serialize, Deserialize, Default)]
struct Content {
    #[serde(rename = "typeData")]
    data: BTreeMap<String, C>,
    #[serde(flatten)]
    fields: BTreeMap<String, C>,
}
impl SealableVersionedData for Blob {
    const NAMESPACE: DataEnvelopeNamespace = DataEnvelopeNamespace::VaultItem;
}

fn unseal(raw: &V, key: &Key) -> Result<Blob> {
    let sealed: V = serde_json::from_str(field(raw, "data")?)?;
    ensure!(sealed["format_version"] == 1, "未知的項目容器版本");
    let envelope: DataEnvelope = field(&sealed, "envelope")?.parse()?;
    let store = KeyStore::<Slots>::default();
    let mut ctx = store.context_mut();
    let slot = ctx.add_local_symmetric_key(key.clone());
    let cek = field(&sealed, "wrapped_cek")?.parse()?;
    let value: Blob = envelope.unseal_with_wrapping_key(&slot, &cek, &mut ctx)?;
    ensure!(value.version == "1", "未知的項目版本");
    Ok(value)
}
fn alias(k: &str) -> &str {
    if k == "keyFingerprint" {
        "fingerprint"
    } else {
        k
    }
}
impl Blob {
    fn project(&self, kind: u8) -> Result<V> {
        let d = &self.content.data;
        ensure!(
            d.get("type").and_then(C::as_text) == Some(section(kind)),
            "項目類型不一致"
        );
        let mut obj = json!({});
        for k in ["name", "notes", "fields", "passwordHistory"] {
            if let Some(val) = self.content.fields.get(k) {
                obj[k] = serde_json::to_value(val)?;
            }
        }
        let mut sub = json!({});
        for &(name, _, _) in fields(kind) {
            if let Some(v) = d.get(alias(name)) {
                sub[name] = serde_json::to_value(v)?;
            }
        }
        if let Some(v) = d.get("passwordRevisionDate") {
            sub["passwordRevisionDate"] = serde_json::to_value(v)?;
        }
        if let Some(v) = d.get("uris") {
            sub["uris"] = serde_json::to_value(v)?;
        }
        if let Some(v) = d.get("fido2Credentials")
            && !v.is_null()
            && v.as_array().is_none_or(|a| !a.is_empty())
        {
            sub["fido2Credentials"] = serde_json::to_value(v)?;
        }
        obj[section(kind)] = sub;
        ensure!(obj["name"].is_string(), "缺少項目名稱");
        Ok(obj)
    }
}
pub fn read(raw: &V, key: &Key, kind: u8) -> Result<V> {
    unseal(raw, key)?.project(kind)
}

fn optional(text: &str) -> C {
    if text.is_empty() {
        C::Null
    } else {
        C::Text(text.into())
    }
}
fn list<'a>(m: &'a mut BTreeMap<String, C>, k: &str) -> Result<&'a mut Vec<C>> {
    let val = m.entry(k.into()).or_insert(C::Null);
    if val.is_null() {
        *val = C::Array(Vec::new());
    }
    val.as_array_mut().context("項目清單格式不支援")
}

pub fn write(body: &mut V, key: &Key, item: &Item, old: Option<&Item>) -> Result<()> {
    let store = KeyStore::<Slots>::default();
    let mut ctx = store.context_mut();
    let mut blob = if old.is_some() {
        unseal(body, key)?
    } else {
        Blob {
            version: "1".into(),
            content: Content::default(),
            extra: BTreeMap::new(),
        }
    };
    let item_key = if old.is_none() {
        let user = ctx.add_local_symmetric_key(key.clone());
        let id = ctx.make_symmetric_key(SymmetricKeyAlgorithm::Aes256CbcHmac);
        body["key"] = json!(ctx.wrap_symmetric_key(user, id)?.to_string());
        id
    } else {
        ctx.add_local_symmetric_key(key.clone())
    };
    let Content { data, fields: root } = &mut blob.content;
    if let Some(edit) = &item.key_edit {
        edit.sealed(list(data, "fido2Credentials")?)?;
    }
    root.insert("name".into(), C::Text(item.name.trim().into()));
    root.insert("notes".into(), optional(&item.notes));
    if old.is_none() {
        data.insert("type".into(), section(item.kind).into());
        if item.kind == 1 {
            data.insert("passwordRevisionDate".into(), C::Null);
            data.insert("autofillOnPageLoad".into(), C::Null);
            data.insert("httpAuthenticationEnabled".into(), C::Bool(false));
        }
        if item.kind == 2 {
            data.insert("secureNoteType".into(), 0.into());
        }
    }
    if let Some(sites) = item.changed_sites() {
        let mut entries = Vec::new();
        for (url, mode) in sites {
            entries.push(C::serialized(&json!({"uri":url,"match":mode}))?);
        }
        data.insert("uris".into(), C::Array(entries));
    }
    for &(name, _, _) in fields(item.kind) {
        if name == "uri" && item.editor_rows.is_some() {
            continue;
        }
        let val = item.get(name);
        if old.is_some_and(|o| o.get(name) == val) {
            continue;
        }
        if name == "uri" {
            if val.is_empty() && old.is_none() {
                continue;
            }
            let uris = list(data, "uris")?;
            if val.is_empty() {
                if !uris.is_empty() {
                    uris.remove(0);
                }
                if uris.is_empty() {
                    data.remove("uris");
                }
            } else if let Some(first) = uris.first_mut() {
                let map = first.as_map_mut().context("網站格式不支援")?;
                map.retain(|(k, _)| !matches!(k.as_text(), Some("uri" | "uriChecksum")));
                map.push(("uri".into(), val.into()));
            } else {
                uris.push(C::serialized(&json!({"uri":val,"match":null}))?);
            }
            continue;
        }
        if name == "password"
            && let Some(old) = old
        {
            let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            if !old.get(name).is_empty() {
                let rows = list(root, "passwordHistory")?;
                rows.insert(
                    0,
                    C::serialized(&json!({"lastUsedDate":now,"password":old.get(name)}))?,
                );
                rows.truncate(5);
            }
            data.insert("passwordRevisionDate".into(), now.into());
        }
        data.insert(
            alias(name).into(),
            if item.kind == 5 {
                val.into()
            } else {
                optional(val)
            },
        );
    }
    if old.is_none() {
        if item.editor_rows.is_none()
            && item.kind == 1
            && !item.get("uri").is_empty()
            && !item.sites.is_empty()
        {
            let uris = list(data, "uris")?;
            uris.clear();
            for (idx, (url, mode)) in item.sites.iter().enumerate() {
                let site = if idx == 0 { item.get("uri") } else { url };
                uris.push(C::serialized(&json!({"uri":site,"match":mode}))?);
            }
        }
        for c in &item.passkeys {
            list(data, "fido2Credentials")?.push(C::serialized(&c.record(None)?)?);
        }
        for (date, pw) in &item.history {
            list(root, "passwordHistory")?
                .push(C::serialized(&json!({"lastUsedDate":date,"password":pw}))?);
        }
    }
    if let Some(m) = &item.merge {
        for c in &m.keys {
            list(data, "fido2Credentials")?.push(C::serialized(&c.record(None)?)?);
        }
        for (date, pw) in &m.history {
            list(root, "passwordHistory")?
                .push(C::serialized(&json!({"lastUsedDate":date,"password":pw}))?);
        }
    }
    if let Some(value) = &item.api_key_update {
        let index = old.context("missing item")?.api_key_index()?;
        let field = list(root, "fields")?
            .get_mut(index)
            .context("missing field")?;
        let map = field.as_map_mut().context("field")?;
        ensure!(map.iter().any(|(k, v)| k.as_text() == Some("type")
            && v.as_integer().is_some_and(|x| i128::from(x) == 1)));
        let entry = map
            .iter_mut()
            .find(|(k, _)| k.as_text() == Some("value"))
            .context("value")?;
        entry.1 = C::Text(value.to_string());
    }
    if let Some(rows) = &item.editor_rows
        && rows.fields_changed(item)
    {
        let list = list(root, "fields")?;
        let original = std::mem::take(list);
        for row in &rows.fields {
            let mut record = row
                .source
                .and_then(|n| original.get(n))
                .cloned()
                .unwrap_or_else(|| C::Map(vec![("linkedId".into(), C::Null)]));
            if row.kind <= 2 {
                ensure!(!row.name.trim().is_empty(), "請填寫自訂欄位名稱");
                let map = record.as_map_mut().context("field")?;
                map.retain(|(k, _)| !matches!(k.as_text(), Some("name" | "value" | "type")));
                map.extend([
                    ("name".into(), row.name.trim().into()),
                    ("value".into(), row.value.clone().into()),
                    ("type".into(), row.kind.into()),
                ]);
            } else {
                ensure!(row.source.is_some(), "無效的連結欄位");
            }
            list.push(record);
        }
    }
    for (name, value, hidden) in &item.additions {
        ensure!(!name.trim().is_empty(), "請輸入欄位名稱");
        list(root, "fields")?.push(C::serialized(
            &json!({"name":name,"value":value,"linkedId":null,"type":u8::from(*hidden)}),
        )?);
    }
    let (envelope, wrapped) = DataEnvelope::seal_with_wrapping_key(blob, &item_key, &mut ctx)?;
    body["data"]=V::String(json!({"format_version":1,"wrapped_cek":wrapped.to_string(),"envelope":String::from(envelope)}).to_string());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::Vault;
    use uuid::Uuid;
    pub fn account() -> (Key, V) {
        let data: V = serde_json::from_str(include_str!("../tests/fixtures/VaultV2.json")).unwrap();
        (data["userKey"].as_str().unwrap().parse().unwrap(), data)
    }
    #[test]
    fn official_proof() -> Result<()> {
        let (key, data) = account();
        validate(&key, &data)?;
        for path in [
            "/accountKeys/securityState/securityState",
            "/accountKeys/publicKeyEncryptionKeyPair/signedPublicKey",
            "/accountKeys/signatureKeyPair/verifyingKey",
        ] {
            let mut bad = data.clone();
            let value = bad.pointer_mut(path).unwrap();
            let mut bytes = STANDARD.decode(value.as_str().unwrap())?;
            *bytes.last_mut().unwrap() ^= 1;
            *value = json!(STANDARD.encode(bytes));
            assert!(validate(&key, &bad).is_err());
        }
        assert!(validate(&key, &json!({})).is_err());
        Ok(())
    }
    #[test]
    fn sdk_item_vectors() -> Result<()> {
        let cases: Vec<V> = serde_json::from_str(include_str!("../tests/fixtures/blobs.json"))?;
        assert_eq!(cases.len(), 8);
        for (idx, case) in cases.iter().enumerate() {
            let key: Key = field(case, "cek")?.parse()?;
            let store = KeyStore::<Slots>::default();
            let mut ctx = store.context_mut();
            let id = ctx.add_local_symmetric_key(key);
            let blob: Blob = field(case, "envelope")?
                .parse::<DataEnvelope>()?
                .unseal(id, &mut ctx)?;
            let v = blob.project([1, 2, 3, 4, 5, 6, 8, 7][idx])?;
            assert!(!v["name"].as_str().unwrap().is_empty());
            if idx == 0 {
                assert_eq!(v["login"]["username"], "testuser@example.com");
            }
        }
        Ok(())
    }
    #[test]
    fn sdk_per_item_key() -> Result<()> {
        let case: V = serde_json::from_str(include_str!("../tests/fixtures/item.json"))?;
        let user: Key = field(&case, "userKey")?.parse()?;
        let item = crate::vault::item_key(&case, &user)?.unwrap();
        let login = read(&case, &item, 1)?;
        assert_eq!(login["name"], "Keyed Login");
        assert_eq!(login["login"]["username"], "keyed@example.com");
        Ok(())
    }
    #[test]
    fn v2_offline_snapshot() -> Result<()> {
        let (key, data) = account();
        let email = "test@example.test";
        let api = "https://example.test/api";
        let params = json!({"kdf":0,"kdfIterations":10000,"salt":"Test-Case-Sensitive"});
        let master = crate::api::derive("fixture", email, &params)?;
        let dir = tempfile::tempdir()?;
        let cache = crate::cache::Cache {
            file: dir.path().join("snapshot"),
            params,
            wrapped: master.encrypt_user_key(&key)?.to_string(),
        };
        let owner = Uuid::new_v4();
        let mut i = Item::new();
        i.name = "offline login".into();
        let mut body = i.encode(None, &key, &owner)?;
        body["id"] = json!(Uuid::new_v4());
        let raw = json!({"profile":{"email":email,"id":owner,"accountKeys":data["accountKeys"]},"ciphers":[body]});
        cache.write(&raw, &key, api)?;
        let (key, v) = crate::cache::unlock(&cache.file, email, "fixture", api)?;
        assert!(active(&key));
        assert_eq!(v.items[0].name, "offline login");
        Ok(())
    }
    #[test]
    fn v2_passkeys() -> Result<()> {
        let (key, data) = account();
        let owner = Uuid::new_v4();
        let email = "test@example.test";
        let id = Uuid::new_v4();
        let origin = "https://login.example.org";
        let mut op = crate::passkey::fixture();
        let (item, _) = op.register(origin, false)?;
        let decode = |mut body: V| -> Result<Item> {
            body["id"] = json!(id);
            let raw = json!({"profile":{"email":email,"id":owner,"accountKeys":data["accountKeys"]},"ciphers":[body]});
            Ok(Vault::decode(&raw, &key, email)?.get(id).unwrap().clone())
        };
        let old = decode(item.encode(None, &key, &owner)?)?;
        let mut edited = old.clone();
        edited.notes = "preserve".into();
        let next = decode(edited.encode(Some(&old), &key, &owner)?)?;
        op.create = false;
        op.assertion(origin, &next.passkeys[0])?;
        let mut source = next.clone();
        source
            .history
            .push(("2023-04-01T00:00:00Z".into(), "old fixture".into()));
        let mut target = Item::new();
        target.name = "second login".into();
        let target = decode(target.encode(None, &key, &owner)?)?;
        let mut choices = crate::review::differences(&target, &source, false);
        for (_, checked) in &mut choices {
            *checked = true;
        }
        let merged = crate::review::merged(&target, &source, &choices);
        let restored = decode(merged.encode(Some(&target), &key, &owner)?)?;
        assert_eq!(restored.history, source.history);
        op.assertion(origin, &restored.passkeys[0])?;
        let mut deleted = next.clone();
        deleted.key_edit = Some(crate::passkey::Edit::Remove(0));
        assert!(!decode(deleted.encode(Some(&next), &key, &owner)?)?.has_passkey);
        Ok(())
    }
    #[test]
    fn v2_editor() -> Result<()> {
        let (key, data) = account();
        let owner = Uuid::new_v4();
        let id = Uuid::new_v4();
        let mut old = None;
        crate::item_fields::roundtrip(|item| {
            let mut body = item.encode(old.as_ref(), &key, &owner)?;
            body["id"] = json!(id);
            let raw = json!({"profile":{"email":"test@example.test","id":owner,"accountKeys":data["accountKeys"]},"ciphers":[body]});
            let v = Vault::decode(&raw, &key, "test@example.test")?;
            old = v.get(id).cloned();
            old.clone().context("missing v2 item")
        })
    }
    #[test]
    fn v2_create_and_edit() -> Result<()> {
        let (key, data) = account();
        let owner = Uuid::new_v4();
        let email = "test@example.test";
        let mut raw = json!({"profile":{"email":email,"id":owner,"accountKeys":data["accountKeys"]},"ciphers":[]});
        for kind in 1..=8 {
            let mut item = Item::new();
            item.kind = kind;
            item.name = format!("範例 {kind}");
            if kind == 2 {
                item.additions
                    .push(("api-key".into(), "original".into(), true));
            }
            item.notes = "notes".into();
            for &(k, _, _) in fields(kind) {
                item.data.insert(k, "test value".into());
            }
            let mut body = item.encode(None, &key, &owner)?;
            assert!(body["name"].is_null() && body["data"].is_string());
            body["id"] = json!(Uuid::new_v4());
            raw["ciphers"].as_array_mut().unwrap().push(body);
        }
        let v = Vault::decode(&raw, &key, email)?;
        assert_eq!(v.items.len(), 8);
        for (n, old) in v.items.iter().enumerate() {
            let mut new = old.clone();
            new.favorite = true;
            new.name.push('!');
            if old.kind == 2 {
                new.api_key_update = Some(zeroize::Zeroizing::new("changed-key".into()));
            }
            new.data.insert("password", "changed".into());
            let mut body = new.encode(Some(old), &key, &owner)?;
            body["id"] = json!(old.id);
            raw["ciphers"][n] = body;
        }
        let v = Vault::decode(&raw, &key, email)?;
        assert_eq!(v.items.len(), 8);
        assert!(v.items.iter().all(|i| i.favorite && i.name.ends_with('!')));
        let note = v.items.iter().find(|i| i.kind == 2).unwrap();
        assert_eq!(note.custom[note.api_key_index()?].1, "changed-key");
        assert_eq!(v.items[0].history[0].1, "test value");
        assert!(v.items[0].password_since.is_some());
        // Existing login without a password gains one today. No password
        // history is available to mask a missing V2 revision date.
        let mut login = Item::new();
        login.name = "Empty login".into();
        let mut body = login.encode(None, &key, &owner)?;
        let id = Uuid::new_v4();
        body["id"] = json!(id);
        body["creationDate"] = json!("2000-01-01");
        raw["ciphers"] = json!([body]);
        let v = Vault::decode(&raw, &key, email)?;
        let old = v.get(id).unwrap();
        let mut next = old.clone();
        next.data.insert("password", "first password".into());
        let mut body = next.encode(Some(old), &key, &owner)?;
        body["id"] = json!(id);
        body["creationDate"] = json!("2000-01-01");
        raw["ciphers"] = json!([body]);
        let v = Vault::decode(&raw, &key, email)?;
        assert_eq!(v.items[0].password_since, Some(crate::health::today()));
        assert!(v.items[0].history.is_empty());
        Ok(())
    }
}
