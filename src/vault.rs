use anyhow::{Context, Result, ensure};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, EncString, KeyDecryptable, KeyEncryptable, Pkcs8PrivateKeyBytes,
    PrivateKey, SymmetricCryptoKey as Key, UnsignedSharedKey,
};
use serde_json::{Value as V, json};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

pub const TYPES: [(u8, &str); 8] = [
    (1, "登入資料"),
    (2, "安全筆記"),
    (3, "付款卡"),
    (4, "身分資料"),
    (5, "SSH 金鑰"),
    (6, "銀行帳戶"),
    (7, "駕照"),
    (8, "護照"),
];
pub fn label(kind: u8) -> &'static str {
    crate::lang::tr(TYPES.iter().find(|x| x.0 == kind).map_or("其他", |x| x.1))
}
pub(crate) fn section(kind: u8) -> &'static str {
    match kind {
        1 => "login",
        2 => "secureNote",
        3 => "card",
        4 => "identity",
        5 => "sshKey",
        6 => "bankAccount",
        7 => "driversLicense",
        8 => "passport",
        _ => "unknown",
    }
}
pub fn fields(kind: u8) -> &'static [(&'static str, &'static str, bool)] {
    match kind {
        1 => &[
            ("username", "使用者名稱", false),
            ("password", "密碼", true),
            ("uri", "網站", false),
            ("totp", "一次性密碼金鑰", true),
        ],
        3 => &[
            ("cardholderName", "持卡人", false),
            ("brand", "品牌", false),
            ("number", "卡號", true),
            ("expMonth", "到期月份", false),
            ("expYear", "到期年份", false),
            ("code", "安全碼", true),
        ],
        4 => &[
            ("title", "稱謂", false),
            ("firstName", "名字", false),
            ("middleName", "中間名", false),
            ("lastName", "姓氏", false),
            ("username", "使用者名稱", false),
            ("email", "電子郵件", false),
            ("phone", "電話", false),
            ("company", "公司", false),
            ("address1", "地址", false),
            ("address2", "地址 2", false),
            ("address3", "地址 3", false),
            ("city", "城市", false),
            ("state", "州／省", false),
            ("postalCode", "郵遞區號", false),
            ("country", "國家", false),
            ("ssn", "身分證號", true),
            ("passportNumber", "護照號碼", true),
            ("licenseNumber", "駕照號碼", true),
        ],
        5 => &[
            ("privateKey", "私密金鑰", true),
            ("publicKey", "公開金鑰", false),
            ("keyFingerprint", "指紋", false),
        ],
        6 => &[
            ("bankName", "銀行名稱", false),
            ("nameOnAccount", "戶名", false),
            ("accountType", "帳戶類型", false),
            ("accountNumber", "帳號", true),
            ("routingNumber", "銀行代碼", false),
            ("branchNumber", "分行代碼", false),
            ("pin", "PIN", true),
            ("swiftCode", "SWIFT / BIC", false),
            ("iban", "IBAN", true),
            ("bankContactPhone", "銀行電話", false),
        ],
        7 => &[
            ("firstName", "名字", false),
            ("middleName", "中間名", false),
            ("lastName", "姓氏", false),
            ("dateOfBirth", "出生日期", false),
            ("licenseNumber", "駕照號碼", true),
            ("issuingCountry", "核發國家", false),
            ("issuingState", "核發地區", false),
            ("issueDate", "發照日期", false),
            ("issuingAuthority", "發照單位", false),
            ("expirationDate", "有效期限", false),
            ("licenseClass", "駕照類別", false),
        ],
        8 => &[
            ("surname", "姓氏", false),
            ("givenName", "名字", false),
            ("dateOfBirth", "出生日期", false),
            ("sex", "性別", false),
            ("birthPlace", "出生地", false),
            ("nationality", "國籍", false),
            ("passportNumber", "護照號碼", true),
            ("passportType", "護照類型", false),
            ("issuingCountry", "核發國家", false),
            ("issuingAuthority", "核發單位", false),
            ("issueDate", "核發日期", false),
            ("expirationDate", "有效期限", false),
            ("nationalIdentificationNumber", "身分證號", true),
        ],
        _ => &[],
    }
}
pub fn seal(s: &str, key: &Key) -> Result<V> {
    let enc: EncString = s.encrypt_with_key(key)?;
    Ok(V::String(enc.to_string()))
}
pub(crate) fn open(v: &V, key: &Key) -> Result<String> {
    if v.is_null() {
        return Ok(String::new());
    }
    let enc: EncString = v.as_str().context("格式錯誤")?.parse()?;
    Ok(enc.decrypt_with_key(key)?)
}
pub(crate) fn binary(v: &V, key: &Key) -> Result<Vec<u8>> {
    let enc: EncString = v.as_str().context("缺少金鑰")?.parse()?;
    Ok(enc.decrypt_with_key(key)?)
}
pub(crate) fn item_key(raw: &V, key: &Key) -> Result<Option<Key>> {
    if raw["key"].is_null() {
        return Ok(None);
    }
    Ok(Some(Key::try_from(&BitwardenLegacyKeyBytes::from(
        binary(&raw["key"], key)?,
    ))?))
}
fn uuid(v: &V) -> Result<Uuid> {
    Ok(v.as_str().context("缺少識別碼")?.parse()?)
}
fn array(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

#[derive(Clone, Default, PartialEq)]
pub struct Item {
    pub id: Uuid,
    pub name: String,
    pub kind: u8,
    pub notes: String,
    pub favorite: bool,
    pub folder: String,
    pub org: String,
    pub deleted: bool,
    pub archived: bool,
    pub data: BTreeMap<&'static str, String>,
    pub custom: Vec<(String, String, bool)>,
    pub custom_types: Vec<u64>,
    pub editor_rows: Option<Box<crate::item_fields::Rows>>,
    pub expired: bool,
    pub groups: crate::health::Groups,
    pub modified: Option<chrono::NaiveDateTime>,
    pub password_since: Option<chrono::NaiveDate>,
    pub merge: Option<crate::review::Import>,
    pub history: Vec<(String, String)>,
    pub additions: Vec<(String, String, bool)>,
    pub api_key_update: Option<zeroize::Zeroizing<String>>,
    pub(crate) raw: V,
    pub file_ids: Vec<String>,
    pub has_passkey: bool,
    pub passkeys: Vec<crate::passkey::Credential>,
    pub key_edit: Option<crate::passkey::Edit>,
    pub attachments: Vec<(String, usize)>,
    pub staged_files: Vec<crate::attachments::Row>,
    pub sites: Vec<(String, Option<u64>)>,
}
impl Item {
    pub fn new() -> Self {
        Self {
            kind: 1,
            ..Self::default()
        }
    }
    pub fn get(&self, k: &str) -> &str {
        self.data.get(k).map_or("", String::as_str)
    }
    pub fn personal(&self) -> bool {
        self.raw["organizationId"].is_null()
    }
    pub fn can_move(&self) -> bool {
        self.personal() && (1..=8).contains(&self.kind) && self.raw["edit"] != false
    }
    pub fn editable(&self) -> bool {
        self.can_move() && !self.deleted && !self.archived
    }
    pub fn subtitle(&self) -> &str {
        let s = self.get(match self.kind {
            1 => "username",
            3 => "cardholderName",
            4 => "email",
            5 => "keyFingerprint",
            6 => "bankName",
            7 => "firstName",
            8 => "givenName",
            _ => "",
        });
        if s.is_empty() { label(self.kind) } else { s }
    }
    pub fn insecure_site(&self) -> bool {
        let http = |site: &str| {
            site.trim_start()
                .get(..7)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
        };
        self.kind == 1 && (http(self.get("uri")) || self.sites.iter().any(|(url, _)| http(url)))
    }
    pub fn weak(&self) -> bool {
        let p = self.get("password");
        self.kind == 1 && !p.is_empty() && p.chars().take(12).count() < 12
    }
    fn decode(raw: &V, key: &Key, org: String) -> Result<Self> {
        ensure!(
            (raw["reprompt"].is_null() || raw["reprompt"] == 0)
                && (raw["viewPassword"].is_null() || raw["viewPassword"] == true),
            "需額外驗證"
        );

        let individual = item_key(raw, key)?;
        let key = individual.as_ref().unwrap_or(key);
        let mut file_ids = Vec::new();
        let mut attachments = Vec::new();
        for file in array(&raw["attachments"]) {
            let Some(id) = file["id"].as_str() else {
                continue;
            };
            let Ok(mut name) = open(&file["fileName"], key) else {
                continue;
            };
            if name.is_empty() || attachments.iter().any(|(n, _)| n == &name) {
                name = format!("{name} ({id})");
            }
            let size = file["size"]
                .as_u64()
                .or_else(|| file["size"].as_str()?.parse().ok())
                .unwrap_or(0);
            attachments.push((name, size as usize));
            file_ids.push(id.to_owned());
        }
        let kind = u8::try_from(raw["type"].as_u64().context("缺少類型")?)?;
        let projected;
        let sealed = raw["data"].is_string() && raw["name"].as_str().is_none_or(str::is_empty);
        let src = if sealed {
            ensure!(individual.is_some(), "缺少項目金鑰");
            projected = crate::v2::read(raw, key, kind)?;
            &projected
        } else {
            ensure!(raw["name"].is_string(), "不支援此項目的內容格式");
            raw
        };
        let open = |v: &V, key: &Key| -> Result<String> {
            if sealed {
                if v.is_null() {
                    return Ok(String::new());
                }
                Ok(v.as_str().context("欄位格式不支援")?.into())
            } else {
                open(v, key)
            }
        };
        let sub = &src[section(kind)];
        let mut sites = Vec::new();
        for row in array(&sub["uris"]) {
            let mode = if row["match"].is_null() {
                None
            } else {
                Some(row["match"].as_u64().unwrap_or(5))
            };
            sites.push((open(&row["uri"], key)?, mode));
        }
        let mut data = BTreeMap::new();
        for &(field, _, _) in fields(kind) {
            let v = if field == "uri" {
                sub["uris"][0].get("uri").unwrap_or(&sub["uri"])
            } else {
                &sub[field]
            };
            data.insert(field, open(v, key)?);
        }
        if sites.is_empty()
            && let Some(uri) = data.get("uri").filter(|s| !s.is_empty())
        {
            sites.push((uri.clone(), None));
        }
        let mut custom = vec![];
        let mut custom_types = vec![];
        for v in array(&src["fields"]) {
            custom_types.push(v["type"].as_u64().unwrap_or(1));
            custom.push((
                open(&v["name"], key)?,
                open(&v["value"], key)?,
                !matches!(v["type"].as_u64(), Some(0 | 2)),
            ));
        }
        let mut history = Vec::new();
        for entry in array(&src["passwordHistory"]) {
            history.push((
                entry["lastUsedDate"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                open(&entry["password"], key)?,
            ));
        }
        Ok(Self {
            id: uuid(&raw["id"])?,
            kind,
            org,
            raw: raw.clone(),
            name: open(&src["name"], key)?,
            sites,
            attachments,
            file_ids,
            staged_files: Vec::new(),
            has_passkey: !array(&sub["fido2Credentials"]).is_empty(),
            passkeys: array(&sub["fido2Credentials"])
                .iter()
                .enumerate()
                .filter_map(|(idx, r)| {
                    crate::passkey::Credential::remote(idx, r, |f| open(f, key), sealed).ok()
                })
                .collect(),
            key_edit: None,
            notes: open(&src["notes"], key)?,
            favorite: raw["favorite"] == true,
            deleted: !raw["deletedDate"].is_null(),
            archived: !raw["archivedDate"].is_null(),
            folder: raw["folderId"].as_str().unwrap_or_default().to_owned(),
            data,
            custom,
            custom_types,
            editor_rows: None,
            expired: false,
            history,
            merge: None,
            additions: vec![],
            api_key_update: None,
            groups: Default::default(),
            modified: raw["revisionDate"]
                .as_str()
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|t| t.naive_utc()),
            password_since: if kind == 1 {
                use crate::health::remote_date;
                remote_date(&sub["passwordRevisionDate"])
                    .or_else(|| {
                        array(&src["passwordHistory"])
                            .iter()
                            .filter_map(|entry| remote_date(&entry["lastUsedDate"]))
                            .max()
                    })
                    .or_else(|| remote_date(&raw["creationDate"]))
            } else {
                None
            },
        })
    }
    pub fn encode(&self, old: Option<&Item>, key: &Key, owner: &Uuid) -> Result<V> {
        ensure!(
            self.editable() && !self.name.trim().is_empty(),
            "請輸入名稱，或確認此項目是否能編輯"
        );
        ensure!(
            old.map_or(self.id.is_nil(), |o| o.editable()
                && o.kind == self.kind
                && o.id == self.id),
            "項目已變更，請重新同步"
        );
        let mut body = old.map_or_else(
            || json!({"type":self.kind,"organizationId":null,"reprompt":0}),
            |o| o.raw.clone(),
        );
        if let Some(o) = old {
            body["lastKnownRevisionDate"] = o.raw["revisionDate"].clone();
            for key in [
                "id",
                "object",
                "creationDate",
                "revisionDate",
                "edit",
                "viewPassword",
                "organizationUseTotp",
                "collectionIds",
                "permissions",
            ] {
                body.as_object_mut().unwrap().remove(key);
            }
        }
        let individual = item_key(&body, key)?;
        let key = individual.as_ref().unwrap_or(key);
        body["encryptedFor"] = json!(owner);

        body["favorite"] = json!(self.favorite);
        body["folderId"] = if self.folder.is_empty() {
            V::Null
        } else {
            json!(self.folder)
        };
        if (old.is_none() && crate::v2::active(key))
            || (body["data"].is_string() && body["name"].as_str().is_none_or(str::is_empty))
        {
            crate::v2::write(&mut body, key, self, old)?;
            return Ok(body);
        }
        body.as_object_mut().unwrap().remove("data");
        body["name"] = seal(self.name.trim(), key)?;
        body["notes"] = if self.notes.is_empty() {
            V::Null
        } else {
            seal(&self.notes, key)?
        };
        if let Some(old) = old
            && self.kind == 1
            && old.get("password") != self.get("password")
        {
            let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            if !old.get("password").is_empty() {
                let mut history = array(&body["passwordHistory"]).to_vec();
                history.insert(
                    0,
                    json!({"lastUsedDate":now,"password":body["login"]["password"]}),
                );
                history.truncate(5);
                body["passwordHistory"] = V::Array(history);
            }
            body["login"]["passwordRevisionDate"] = json!(now);
        }
        if let Some(m) = &self.merge {
            for c in &m.keys {
                c.append_legacy(&mut body["login"], key)?;
            }
            if !m.history.is_empty() {
                let mut rows = array(&body["passwordHistory"]).to_vec();
                for (date, pw) in &m.history {
                    rows.push(json!({"lastUsedDate":date,"password":seal(pw,key)?}));
                }
                body["passwordHistory"] = V::Array(rows);
            }
        }
        if let Some(value) = &self.api_key_update {
            let index = old.context("missing item")?.api_key_index()?;
            ensure!(body["fields"][index]["type"] == 1);
            body["fields"][index]["value"] = seal(value, key)?;
        }
        if let Some(rows) = &self.editor_rows
            && rows.fields_changed(self)
        {
            let original = array(&body["fields"]);
            let mut list = Vec::new();
            for row in &rows.fields {
                let mut record = row
                    .source
                    .and_then(|n| original.get(n))
                    .cloned()
                    .unwrap_or_else(|| json!({"linkedId":null}));
                if row.kind <= 2 {
                    ensure!(!row.name.trim().is_empty(), "請填寫自訂欄位名稱");
                    record["name"] = seal(row.name.trim(), key)?;
                    record["value"] = seal(&row.value, key)?;
                    record["type"] = json!(row.kind);
                } else {
                    ensure!(row.source.is_some(), "無效的連結欄位");
                }
                list.push(record);
            }
            body["fields"] = V::Array(list);
        }
        if !self.additions.is_empty() {
            let mut list = array(&body["fields"]).to_vec();
            for (name, value, hidden) in &self.additions {
                ensure!(!name.trim().is_empty(), "請填寫自訂欄位名稱");
                list.push(json!({"name":seal(name.trim(),key)?,"value":seal(value,key)?,"type":u8::from(*hidden),"linkedId":null}));
            }
            body["fields"] = V::Array(list);
        }
        if old.is_none() && !self.history.is_empty() {
            let mut entries = vec![];
            for (date, pw) in &self.history {
                entries.push(json!({"lastUsedDate":date,"password":seal(pw,key)?}));
            }
            body["passwordHistory"] = V::Array(entries);
        }
        let sub = &mut body[section(self.kind)];
        if old.is_none() && self.kind == 1 {
            for c in &self.passkeys {
                c.append_legacy(sub, key)?;
            }
        }
        if sub.is_null() {
            *sub = json!({});
        }
        if let Some(edit) = &self.key_edit {
            edit.legacy(sub, key)?;
        }
        if self.kind == 2 {
            sub["type"] = json!(0);
        }
        if let Some(sites) = self.changed_sites() {
            let mut next = Vec::new();
            for (url, mode) in sites {
                next.push(json!({"uri":seal(&url,key)?,"match":mode}));
            }
            sub["uris"] = V::Array(next);
            sub.as_object_mut()
                .context("網站資料格式錯誤")?
                .remove("uri");
        }
        for &(field, _, _) in fields(self.kind) {
            if field == "uri" && self.editor_rows.is_some() {
                continue;
            }
            let value = self.get(field);
            if old.is_some_and(|o| o.get(field) == value) {
                continue;
            }
            let enc = if value.is_empty() {
                V::Null
            } else {
                seal(value, key)?
            };
            if field == "uri" {
                let mut uris = array(&sub["uris"]).to_vec();
                if value.is_empty() {
                    if !uris.is_empty() {
                        uris.remove(0);
                    }
                } else if uris.is_empty() {
                    uris.push(json!({"uri":enc,"match":null}));
                } else {
                    uris[0]["uri"] = enc;
                    uris[0]["uriChecksum"] = V::Null;
                }
                if old.is_none() && !uris.is_empty() {
                    for (idx, (url, mode)) in self.sites.iter().enumerate() {
                        if idx == 0 {
                            uris[0]["match"] = json!(mode);
                        } else {
                            uris.push(json!({"uri":seal(url,key)?,"match":mode}));
                        }
                    }
                }
                sub["uris"] = V::Array(uris);
                sub.as_object_mut()
                    .context("網站資料格式錯誤")?
                    .remove("uri");
            } else {
                sub[field] = enc;
            }
        }
        Ok(body)
    }
}
#[derive(Default)]
pub struct Vault {
    pub local: bool,
    pub cloud: crate::api::cloud::Directory,
    pub org_keys: HashMap<String, Key>,
    pub owner: Uuid,
    pub items: Vec<Item>,
    pub folders: Vec<(String, String)>,
    pub skipped: usize,
    pub cache_error: bool,
}
impl Vault {
    pub fn get(&self, id: Uuid) -> Option<&Item> {
        self.items.iter().find(|x| x.id == id)
    }
    pub fn decode(raw: &V, key: &Key, email: &str) -> Result<Self> {
        let profile = &raw["profile"];
        crate::v2::validate(key, profile).context("同步時帳戶金鑰驗證失敗")?;
        ensure!(
            profile["email"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(email)),
            "保險庫與登入帳號不符"
        );
        let mut vault = Self {
            owner: uuid(&profile["id"])?,
            ..Self::default()
        };
        let mut orgs = HashMap::new();
        if let Ok(bytes) = binary(
            profile["privateKey"]
                .as_str()
                .map(|_| &profile["privateKey"])
                .unwrap_or(
                    &profile["accountKeys"]["publicKeyEncryptionKeyPair"]["wrappedPrivateKey"],
                ),
            key,
        ) && let Ok(private) = PrivateKey::from_der(&Pkcs8PrivateKeyBytes::from(bytes))
        {
            for org in array(&profile["organizations"]) {
                if let (Some(id), Some(secret), Some(name)) = (
                    org["id"].as_str(),
                    org["key"].as_str(),
                    org["name"].as_str(),
                ) && let Ok(envelope) = secret.parse::<UnsignedSharedKey>()
                    && let Ok(k) = unwrap_org(&envelope, &private)
                {
                    orgs.insert(id, (name, k));
                }
            }
        }
        for folder in array(&raw["folders"]) {
            if let (Some(id), Ok(name)) = (folder["id"].as_str(), open(&folder["name"], key)) {
                vault.folders.push((id.to_owned(), name));
            }
        }

        let ciphers = raw["ciphers"].as_array().context("缺少保險庫項目")?;
        for raw in ciphers {
            let result = if let Some(org) = raw["organizationId"].as_str() {
                orgs.get(org)
                    .and_then(|(name, k)| Item::decode(raw, k, name.to_string()).ok())
            } else {
                Item::decode(raw, key, String::new()).ok()
            };
            if let Some(item) = result {
                vault.items.push(item);
            } else {
                vault.skipped += 1;
            }
        }
        vault.cloud = crate::api::cloud::Directory::decode(raw, key, &orgs);
        vault.org_keys = orgs
            .into_iter()
            .map(|(id, (_, k))| (id.to_owned(), k))
            .collect();
        vault.index();
        Ok(vault)
    }
    pub fn index(&mut self) {
        self.folders.sort_by(|a, b| a.1.cmp(&b.1));
        self.items.sort_by_cached_key(|x| x.name.to_lowercase());
        crate::health::index(&mut self.items);
    }
}
// The API uses unsigned RSA envelopes for legacy organization keys.
#[allow(deprecated)]
fn unwrap_org(
    envelope: &UnsignedSharedKey,
    private: &PrivateKey,
) -> Result<Key, bitwarden_crypto::CryptoError> {
    envelope.decapsulate_key_unsigned(private)
}
