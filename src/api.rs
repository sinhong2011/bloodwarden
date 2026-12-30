//! Bitwarden password grant and encrypted vault operations. No token on disk.
pub mod cloud;
mod files;
mod login;
use crate::vault::{Item, Vault};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bitwarden_crypto::{HashPurpose, Kdf, MasterKey, SymmetricCryptoKey as Key};
pub(crate) use login::Challenge;
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder, Response},
    redirect::Policy,
};
use serde_json::{Value as V, json};
use std::{num::NonZeroU32, time::Duration};
use uuid::Uuid;
use zeroize::Zeroizing;

pub const KIRI: &str = "http://127.0.0.1:18880";
pub const US: &str = "https://vault.bitwarden.com";
pub const EU: &str = "https://vault.bitwarden.eu";
pub struct Login {
    pub server: String,
    pub email: String,
    pub password: Zeroizing<String>,
    pub code: String,
    pub device_code: bool,
    pub device: Uuid,
    pub offline: bool,
    pub save_cache: bool,
}
#[cfg_attr(test, derive(Clone))]
pub struct Session {
    client: Client,
    api: String,
    token: Zeroizing<String>,
    pub key: Key,
    pub email: String,
    pub offline: bool,
    cache: Option<crate::cache::Cache>,
}

pub struct Ticket {
    client: Client,
    api: String,
    email: String,
    cache: Option<crate::cache::Cache>,
    secret: crate::hello::Protected,
}
impl Ticket {
    pub fn enroll(session: &Session, window: usize) -> Result<Self> {
        ensure!(!session.offline, "請先連線登入");
        let encoded = Zeroizing::new(serde_json::to_vec(&(
            session.key.to_base64().to_string(),
            session.token.as_str(),
        ))?);
        let secret = crate::hello::Protected::enroll(window, &session.email, encoded)?;
        Ok(Self {
            client: session.client.clone(),
            api: session.api.clone(),
            email: session.email.clone(),
            cache: session.cache.clone(),
            secret,
        })
    }
    pub fn resume(&self, window: usize) -> Result<(Session, Vault)> {
        let bytes = self.secret.unlock(window, &self.email)?;
        let (key, token): (&str, &str) = serde_json::from_slice(&bytes)?;
        let session = Session {
            client: self.client.clone(),
            api: self.api.clone(),
            email: self.email.clone(),
            cache: self.cache.clone(),
            offline: false,
            key: key.parse()?,
            token: Zeroizing::new(token.to_owned()),
        };
        let data = session.sync()?;
        Ok((session, data))
    }
}
pub enum Change {
    Cloud(Box<cloud::Operation>),
    RefreshDraft(Uuid, String),
    Files(Uuid, crate::attachments::Operation),
    Sync,
    Save(Box<Item>),
    Move(Uuid, Action),
    Clean(Uuid, Vec<Uuid>),
    Folder(String),
    Subfolder(String, String),
    RenameFolder(String, String),
    DeleteFolder(String),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Trash,
    Restore,
    Archive,
    Unarchive,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trash => crate::lang::tr("移至垃圾桶"),
            Self::Restore => crate::lang::tr("還原"),
            Self::Archive => crate::lang::tr("封存"),
            Self::Unarchive => crate::lang::tr("取消封存"),
        }
    }
    fn path(self) -> &'static str {
        match self {
            Self::Trash => "delete",
            Self::Restore => "restore",
            Self::Archive => "archive",
            Self::Unarchive => "unarchive",
        }
    }
}

fn endpoints(server: &str) -> Result<(String, String)> {
    let u = Url::parse(server.trim()).context("請輸入完整的伺服器網址")?;
    ensure!(
        u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none(),
        "伺服器網址格式不正確"
    );
    let local = matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    ensure!(
        u.scheme() == "https" || (local && u.scheme() == "http"),
        "遠端伺服器必須使用 HTTPS"
    );
    let base = u.as_str().trim_end_matches('/');
    Ok(match base {
        US => (
            "https://api.bitwarden.com".into(),
            "https://identity.bitwarden.com".into(),
        ),
        EU => (
            "https://api.bitwarden.eu".into(),
            "https://identity.bitwarden.eu".into(),
        ),
        _ => (format!("{base}/api"), format!("{base}/identity")),
    })
}
pub(crate) fn kdf(p: &V) -> Result<Kdf> {
    let number = |field: &str, max: u64| -> Result<NonZeroU32> {
        p[field]
            .as_u64()
            .filter(|n| *n <= max)
            .and_then(|n| NonZeroU32::new(n as u32))
            .context("伺服器的金鑰參數超出支援範圍")
    };
    Ok(match p["kdf"].as_u64() {
        Some(0) => Kdf::PBKDF2 {
            iterations: number("kdfIterations", 2_000_000)?,
        },
        Some(1) => Kdf::Argon2id {
            iterations: number("kdfIterations", 10)?,
            memory: number("kdfMemory", 512)?,
            parallelism: number("kdfParallelism", 16)?,
        },
        _ => bail!("不支援這個金鑰衍生方式"),
    })
}
pub fn derive(password: &str, email: &str, p: &V) -> Result<MasterKey> {
    let params = kdf(p)?;
    if let Some(salt) = p["salt"].as_str().filter(|s| !s.is_empty() && *s != email) {
        // SDK's email helper lowercases input. Server-supplied salts must remain byte exact.
        #[allow(deprecated)]
        let bytes = bitwarden_crypto::dangerous_derive_kdf_material(
            password.as_bytes(),
            salt.as_bytes(),
            &params,
        )?;
        return Ok(MasterKey::try_from(bytes)?);
    }
    Ok(MasterKey::derive(password, email, &params)?)
}
fn send(req: RequestBuilder) -> Result<Response> {
    req.send().context("連線失敗，請檢查伺服器網址、憑證與網路")
}
fn checked(res: Response) -> Result<Response> {
    match res.status().as_u16() {
        200..=299 => Ok(res),
        401 => bail!("登入已過期，請鎖定後重新登入"),
        403 => bail!("沒有執行這項操作的權限"),
        409 => bail!("項目已在其他裝置變更，請重新同步"),
        429 => bail!("請求過於頻繁，請稍後再試"),
        status => bail!(crate::lang::localized!(
            "伺服器未完成要求（HTTP {status}）",
            "Request failed (HTTP {status})",
            "服务器未完成请求（HTTP {status}）"
        )),
    }
}
fn json_response(res: Response) -> Result<V> {
    checked(res)?.json().context("伺服器沒有傳回有效的資料")
}
pub fn connect(login: Login) -> Result<(Session, Vault)> {
    let (api, identity) = endpoints(&login.server)?;
    let email = login.email.trim().to_lowercase();
    ensure!(
        email.contains('@') && !login.password.is_empty(),
        "請輸入電子郵件和主密碼"
    );
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("bitwarden-client-name", "desktop".parse()?);
    headers.insert("bitwarden-client-version", "2026.10.2".parse()?);
    let client = Client::builder()
        .default_headers(headers)
        .redirect(Policy::none())
        .user_agent(concat!(
            "Bloodwarden/",
            env!("CARGO_PKG_VERSION"),
            " (Windows)"
        ))
        .timeout(Duration::from_secs(30))
        .build()?;
    if login.offline {
        let file = crate::cache::path(&login.server, &email).context("找不到離線副本位置")?;
        let (key, v) = crate::cache::unlock(&file, &email, &login.password, &api)?;
        return Ok((
            Session {
                client,
                api,
                key,
                email,
                token: Zeroizing::default(),
                offline: true,
                cache: None,
            },
            v,
        ));
    }
    let cloud = matches!(
        api.as_str(),
        "https://api.bitwarden.com" | "https://api.bitwarden.eu"
    );
    let pre = |base: &str, suffix: &str| {
        send(
            client
                .post(format!("{base}/accounts/prelogin{suffix}"))
                .header(
                    "bitwarden-client-name",
                    if cloud { "bloodwarden" } else { "desktop" },
                )
                .json(&json!({"email":email})),
        )
    };
    let mut res = pre(&identity, "/password")?;
    if matches!(res.status().as_u16(), 404 | 405) {
        res = pre(&identity, "")?;
    }
    if matches!(res.status().as_u16(), 404 | 405) {
        res = pre(&api, "")?;
    }
    let mut params = login::parameters(&json_response(res)?);
    if cloud && let Some(salt) = params["salt"].as_str() {
        let normalized = salt.trim().to_lowercase();
        let sdk = normalized != email
            && !normalized.is_empty()
            && send(client.get(format!("{api}/config")))
                .and_then(json_response)
                .is_ok_and(|v| v["featureStates"]["pm-27060-password-prelogin-from-sdk"] == true);
        params["salt"] = if sdk { V::String(normalized) } else { V::Null };
    }
    let master = derive(&login.password, &email, &params).context("無法衍生金鑰")?;
    let hash = Zeroizing::new(
        master
            .derive_master_key_hash(login.password.as_bytes(), HashPurpose::ServerAuthorization)
            .to_string(),
    );
    let device = login.device.to_string();
    let mut form = vec![
        ("grant_type", "password"),
        ("username", &email),
        ("password", hash.as_str()),
        ("scope", "api offline_access"),
        ("client_id", "desktop"),
        ("deviceType", "6"),
        ("deviceIdentifier", &device),
        ("deviceName", "Bloodwarden Windows"),
    ];
    if !login.code.trim().is_empty() {
        if login.device_code {
            form.push(("newDeviceOtp", login.code.trim()));
        } else {
            form.extend([
                ("twoFactorProvider", "0"),
                ("twoFactorToken", login.code.trim()),
                ("twoFactorRemember", "0"),
            ]);
        }
    }
    let mut req = client.post(format!("{identity}/connect/token")).form(&form);
    if !cloud {
        req = req.header("auth-email", URL_SAFE_NO_PAD.encode(&email));
    }
    let res = send(req)?;
    if res.status() == 400 {
        let v = res.json::<V>().unwrap_or_default();
        return Err(login::challenge(&v).into());
    }
    let mut tok = json_response(res)?;
    let wrapped = tok["Key"]
        .as_str()
        .or(tok["key"].as_str())
        .context("伺服器未傳回加密金鑰")?;
    let key = master
        .decrypt_user_key(wrapped.parse()?)
        .context("無法解鎖保險庫")?;
    crate::v2::validate(&key, &tok).context("登入時帳戶金鑰驗證失敗")?;
    let cache = if login.save_cache {
        Some(crate::cache::Cache {
            file: crate::cache::path(&login.server, &email).context("找不到離線副本位置")?,
            params,
            wrapped: wrapped.to_owned(),
        })
    } else {
        None
    };
    let V::String(access) = tok["access_token"].take() else {
        bail!("缺少登入權杖")
    };
    let session = Session {
        client,
        api,
        key,
        token: Zeroizing::new(access),
        email,
        cache,
        offline: false,
    };
    let data = session.sync()?;
    Ok((session, data))
}
impl Session {
    fn request(&self, req: RequestBuilder) -> Result<Response> {
        ensure!(!self.offline, "離線副本僅供查閱");
        checked(send(req.bearer_auth(self.token.as_str()))?)
    }
    pub fn revision(&self) -> Result<Option<String>> {
        ensure!(!self.offline, "離線模式");
        let res = send(
            self.client
                .get(format!("{}/accounts/revision-date", self.api))
                .bearer_auth(self.token.as_str()),
        )?;
        if matches!(res.status().as_u16(), 404 | 405) {
            return Ok(None);
        }
        let text = checked(res)?.text()?;
        let stamp = text.trim();
        Ok((!stamp.is_empty() && stamp.len() < 256 && stamp != "null").then(|| stamp.to_owned()))
    }
    pub fn snapshot(&self) -> Result<(Vault, V)> {
        let raw = json_response(
            self.request(
                self.client
                    .get(format!("{}/sync?excludeDomains=true", self.api)),
            )?,
        )?;
        Ok((Vault::decode(&raw, &self.key, &self.email)?, raw))
    }
    pub fn accept(&self, (mut vault, raw): (Vault, V)) -> Vault {
        if let Some(cache) = &self.cache {
            vault.cache_error = cache.write(&raw, &self.key, &self.api).is_err();
        }
        vault
    }
    pub fn sync(&self) -> Result<Vault> {
        Ok(self.accept(self.snapshot()?))
    }
    pub fn apply(&self, vault: &Vault, change: Change) -> Result<(Vault, Option<Uuid>)> {
        ensure!(!self.offline, "離線副本僅供查閱");
        let base = format!("{}/ciphers", self.api);
        let mut selected = None;
        let mut imported = None;
        let renaming = matches!(change, Change::RenameFolder(..));
        match change {
            Change::Cloud(op) => return self.cloud(vault, *op),
            Change::Sync => return self.sync().map(|v| (v, None)),
            Change::Subfolder(id, name) | Change::RenameFolder(id, name) => {
                let rename = renaming;
                let (_, old) = vault
                    .folders
                    .iter()
                    .find(|f| f.0 == id)
                    .context("找不到資料夾")?;
                let id = Uuid::parse_str(&id)?;
                ensure!(!name.is_empty() && !name.contains('/'), "請輸入資料夾名稱");
                let path = if rename {
                    ensure!(
                        !vault
                            .folders
                            .iter()
                            .any(|f| f.1.starts_with(&format!("{old}/"))),
                        "資料夾包含子資料夾"
                    );
                    old.rsplit_once('/')
                        .map_or_else(|| name.clone(), |(base, _)| format!("{base}/{name}"))
                } else {
                    format!("{old}/{name}")
                };
                ensure!(!vault.folders.iter().any(|f| f.1 == path), "資料夾已存在");
                let request = if rename {
                    self.client.put(format!("{}/folders/{id}", self.api))
                } else {
                    self.client.post(format!("{}/folders", self.api))
                };
                self.request(request.json(&json!({"name":crate::vault::seal(&path,&self.key)?})))?;
            }
            Change::DeleteFolder(id) => {
                let current = self.sync()?;
                let (_, path) = current
                    .folders
                    .iter()
                    .find(|f| f.0 == id)
                    .context("找不到資料夾")?;
                ensure!(
                    vault.folders.iter().any(|f| f.0 == id && f.1 == *path)
                        && !current.items.iter().any(|i| i.folder == id)
                        && !current
                            .folders
                            .iter()
                            .any(|f| f.1.starts_with(&format!("{path}/"))),
                    "資料夾已變更或非空"
                );
                let id = Uuid::parse_str(&id)?;
                self.request(self.client.delete(format!("{}/folders/{id}", self.api)))?;
            }
            Change::Folder(name) => {
                ensure!(!name.trim().is_empty(), "請輸入資料夾名稱");
                let body = json!({"name":crate::vault::seal(name.trim(),&self.key)?});
                self.request(
                    self.client
                        .post(format!("{}/folders", self.api))
                        .json(&body),
                )?;
            }
            Change::RefreshDraft(..) => bail!("保留草稿僅支援 KeePass"),
            Change::Files(id, op) => return self.files(vault, id, op),
            Change::Clean(keep, remove) => {
                let (current, _) = self.snapshot()?;
                crate::review::validate(vault, &current, keep, &remove)?;
                for id in remove {
                    self.request(self.client.put(format!("{base}/{id}/delete")).body(""))
                        .context(crate::lang::tr(
                            "清理中斷，部分項目可能已移至垃圾桶。請立即重新同步。",
                        ))?;
                }
                selected = Some(keep);
            }
            Change::Move(id, action) => {
                let item = vault.get(id).context("找不到項目")?;
                ensure!(item.can_move(), "此項目僅供檢視");
                self.request(
                    self.client
                        .put(format!("{base}/{id}/{}", action.path()))
                        .body(""),
                )?;
            }
            Change::Save(item) => {
                let files = crate::attachments::prepare(&item)?;
                if let Some(m) = &item.merge {
                    let (fresh, _) = self.snapshot()?;
                    crate::review::validate(vault, &fresh, item.id, &[m.source])?;
                }
                let old = vault.get(item.id);
                let body = item.encode(old, &self.key, &vault.owner)?;
                let req = if old.is_some() {
                    self.client.put(format!("{base}/{}", item.id))
                } else {
                    self.client.post(base)
                };
                let response = json_response(self.request(req.json(&body))?)?;
                if !files.is_empty() {
                    let id = response["id"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| (!item.id.is_nil()).then_some(item.id));
                    return id
                        .context("缺少項目識別碼")
                        .and_then(|id| {
                            ensure!(item.id.is_nil() || item.id == id, "項目識別碼不符");
                            Ok((self.save_files(id, &item, files)?, Some(id)))
                        })
                        .context(crate::attachments::PartialSave);
                }
                if let Some(m) = &item.merge
                    && !m.files.is_empty()
                {
                    let current = self.sync()?;
                    ensure!(
                        current
                            .get(m.source)
                            .is_some_and(|s| s.editable()
                                && s.file_ids == vault.get(m.source).unwrap().file_ids)
                            && current.get(item.id).is_some_and(|i| i.editable()),
                        "附件已變更，請重新同步"
                    );
                    self.transfer(&current, item.id, m)
                        .context("部分變更可能已儲存，請同步並檢查附件")?;
                }
                selected = response["id"].as_str().and_then(|s| s.parse().ok());
                if let Some(m) = item.merge {
                    imported = Some((item.id, m))
                }
            }
        }
        let updated = self
            .sync()
            .context("已送出變更，但同步失敗，請先重新同步確認結果")?;
        if let Some((id, m)) = imported {
            let dest = updated.get(id).context("找不到合併項目，請重新同步")?;
            m.verify(dest)?;
            selected = Some(id);
        }
        Ok((updated, selected))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_and_kdf_limits() {
        assert!(endpoints("http://example.org").is_err());
        assert!(endpoints("http://127.0.0.1.evil.test").is_err());
        assert!(endpoints("https://user@example.org").is_err());
        assert!(endpoints(KIRI).is_ok());
        assert!(
            kdf(&json!({"kdf":1,"kdfMemory":9999999,"kdfIterations":3,"kdfParallelism":4}))
                .is_err()
        );
    }
}

#[cfg(test)]
pub(crate) mod kiri_tests {
    use super::*;
    pub(crate) fn clean_palette_fixture(s: &Session, marker: &str) -> Result<()> {
        ensure!(marker.starts_with("Palette-") && marker[8..].parse::<Uuid>().is_ok());
        let v = s.sync()?;
        for i in v
            .items
            .iter()
            .filter(|i| i.name == marker && i.get("username") == "palette-qa")
        {
            s.request(s.client.delete(format!("{}/ciphers/{}", s.api, i.id)))?;
        }
        let v = s.sync()?;
        if let Some((id, _)) = v.folders.iter().find(|(_, name)| name == marker) {
            s.apply(&v, Change::DeleteFolder(id.clone()))?;
        }
        let v = s.sync()?;
        ensure!(
            !v.items.iter().any(|i| i.name == marker)
                && !v.folders.iter().any(|(_, name)| name == marker)
        );
        Ok(())
    }
    #[test]
    #[ignore = "creates and removes unique examples of non-login types in Kiri"]
    fn kiri_folders() -> Result<()> {
        let (s, v) = fixture()?;
        let name = Uuid::new_v4().to_string();
        let (v, _) = s.apply(&v, Change::Folder(name.clone()))?;
        let id = v
            .folders
            .iter()
            .find(|f| f.1 == name)
            .context("created folder")?
            .0
            .clone();
        let (v, _) = s.apply(&v, Change::Subfolder(id.clone(), "Git".into()))?;
        let child = v
            .folders
            .iter()
            .find(|f| f.1 == format!("{name}/Git"))
            .context("child folder")?
            .0
            .clone();
        let (v, _) = s.apply(&v, Change::RenameFolder(child.clone(), "Tools".into()))?;
        ensure!(
            v.folders
                .iter()
                .any(|f| f.0 == child && f.1 == format!("{name}/Tools"))
        );
        let (v, _) = s.apply(&v, Change::DeleteFolder(child))?;
        let (v, _) = s.apply(&v, Change::DeleteFolder(id.clone()))?;
        ensure!(!v.folders.iter().any(|f| f.0 == id));
        Ok(())
    }
    #[test]
    #[ignore = "requires Kiri test vault"]
    fn kiri_types() -> Result<()> {
        let (session, v) = fixture()?;
        for kind in 2..=8 {
            let mut i = Item::new();
            i.kind = kind;
            let marker = format!("Bloodwarden test {kind} {}", Uuid::new_v4());
            i.name = marker.clone();
            i.notes = "測試".into();
            for &(field, _, _) in crate::vault::fields(kind) {
                i.data.insert(field, "test".into());
            }
            let (updated, id) = session
                .apply(&v, Change::Save(Box::new(i)))
                .with_context(|| format!("creating type {kind}"))?;
            let id = id.context("missing created id")?;
            let item = updated.get(id).context("missing new item")?;
            ensure!(item.name == marker, "test id mismatch");
            let intact = item.kind == kind
                && item.notes == "測試"
                && crate::vault::fields(kind)
                    .iter()
                    .all(|(field, _, _)| item.get(field) == "test");
            session.request(
                session
                    .client
                    .delete(format!("{}/ciphers/{id}", session.api)),
            )?;
            ensure!(intact, "type {kind} did not round-trip");
        }
        Ok(())
    }
    // Keep Kiri prelogin requests within the server's budget during the serial test suite.
    // Only synthetic API fixtures reuse a session. UI sign-in tests always authenticate.
    pub(crate) fn fixture() -> Result<(Session, Vault)> {
        static SESSION: std::sync::Mutex<Option<Session>> = std::sync::Mutex::new(None);
        let mut guard = SESSION.lock().unwrap();
        if let Some(s) = guard.as_ref() {
            return Ok((s.clone(), s.sync()?));
        }
        let (s, v) = connect(account("usagi"))?;
        *guard = Some(s.clone());
        Ok((s, v))
    }
    pub(crate) fn account(name: &str) -> Login {
        Login {
            server: KIRI.into(),
            email: format!("{name}@chiikawarden.test"),
            password: Zeroizing::new(
                std::env::var("TRIWARDEN_DEV_PASSWORD")
                    .unwrap_or_else(|_| "chiikawa-dev-password".into()),
            ),
            code: String::new(),
            device_code: false,
            device: Uuid::new_v4(),
            offline: false,
            save_cache: false,
        }
    }
    #[test]
    #[ignore = "requires Triwarden DevServer in Kiri"]
    fn kiri_read() -> Result<()> {
        for name in ["usagi", "hachiware"] {
            let (session, v) = if name == "usagi" {
                fixture()?
            } else {
                connect(account(name))?
            };
            if name == "usagi" {
                cloud::tests::kiri_send(&session, &v)?;
                cloud::tests::kiri_import_org(&session, &v)?;
            }
            println!(
                "{name}: {} items, {} skipped, {} editable, {} shared",
                v.items.len(),
                v.skipped,
                v.items.iter().filter(|i| i.editable()).count(),
                v.items.iter().filter(|i| !i.personal()).count()
            );
            ensure!(
                v.items
                    .iter()
                    .any(|i| i.name == "GitHub" && !i.get("totp").is_empty()),
                "missing seed data"
            );
            ensure!(
                v.items.iter().any(|i| i.kind == 1 && i.editable()),
                "no editable login"
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "uses only synthetic records on the local Kiri server"]
    fn kiri_merge_roundtrip() -> Result<()> {
        let (session, v) = fixture()?;
        let mut ids = vec![];
        let result = crate::review::exercise(v, &mut ids, |v, ch| session.apply(v, ch));
        for id in ids {
            session.request(
                session
                    .client
                    .delete(format!("{}/ciphers/{id}", session.api)),
            )?;
        }
        result.map(|_| ())
    }
    #[test]
    #[ignore = "uses only synthetic records on the local Kiri server"]
    fn kiri_duplicate_cleanup() -> Result<()> {
        let (session, mut v) = fixture()?;
        let marker = Uuid::new_v4().to_string();
        let mut ids = vec![];
        let mut run = || -> Result<()> {
            for n in 0..2 {
                let mut i = Item::new();
                i.name = format!("{marker}-{n}");
                i.data.insert("uri", "https://duplicate.example".into());
                i.data.insert("username", marker.clone());
                i.data.insert("password", format!("test item {n}"));
                let (next, id) = session.apply(&v, Change::Save(Box::new(i)))?;
                let id = id.context("missing id")?;
                ensure!(
                    next.get(id).is_some_and(|i| i.get("username") == marker),
                    "unexpected test id"
                );
                ids.push(id);
                v = next;
            }
            let mut changed = v.get(ids[1]).unwrap().clone();
            changed.notes = "concurrent change".into();
            let (current, _) = session.apply(&v, Change::Save(Box::new(changed)))?;
            ensure!(
                session
                    .apply(&v, Change::Clean(ids[0], vec![ids[1]]))
                    .is_err(),
                "stale cleanup"
            );
            let (next, selected) = session.apply(&current, Change::Clean(ids[0], vec![ids[1]]))?;
            ensure!(
                selected == Some(ids[0])
                    && !next.get(ids[0]).unwrap().deleted
                    && next.get(ids[1]).unwrap().deleted,
                "wrong target"
            );
            let (restored, _) = session.apply(&next, Change::Move(ids[1], Action::Restore))?;
            ensure!(!restored.get(ids[1]).unwrap().deleted, "restore failed");
            Ok(())
        };
        let result = run();
        for id in ids {
            session.request(
                session
                    .client
                    .delete(format!("{}/ciphers/{id}", session.api)),
            )?;
        }
        result
    }
    // Opt-in companion for manual Windows Hello + OpenSSH/Git integration tests.
    #[test]
    #[ignore = "requires a dedicated Kiri SSH test directory"]
    fn kiri_agent_fixture() -> Result<()> {
        let Some(dir) = std::env::var_os("BLOODWARDEN_AGENT_TEST_DIR") else {
            return Ok(());
        };
        let dir = std::path::PathBuf::from(dir);
        ensure!(dir.is_dir() && !dir.join("agent.pub").exists() && !dir.join("done").exists());
        let (s, v) = fixture()?;
        let key = ssh_key::PrivateKey::random(
            &mut ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng),
            if std::env::var_os("BLOODWARDEN_AGENT_RSA").is_some() {
                ssh_key::Algorithm::Rsa { hash: None }
            } else {
                ssh_key::Algorithm::Ed25519
            },
        )?;
        let name = format!("Bloodwarden SSH test {}", Uuid::new_v4());
        let mut item = Item {
            kind: 5,
            name: name.clone(),
            ..Default::default()
        };
        let public = key.public_key().to_openssh()?;
        item.data.insert("publicKey", public.clone());
        item.data.insert(
            "keyFingerprint",
            key.fingerprint(ssh_key::HashAlg::Sha256).to_string(),
        );
        item.data.insert(
            "privateKey",
            key.to_openssh(ssh_key::LineEnding::LF)?.to_string(),
        );
        let (v, id) = s.apply(&v, Change::Save(Box::new(item)))?;
        let id = id.context("fixture")?;
        ensure!(v.get(id).is_some_and(|i| i.name == name));
        let written = std::fs::write(dir.join("agent.pub"), format!("{public}\n"));
        for _ in 0..1200 {
            if written.is_err() || dir.join("done").exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        s.request(s.client.delete(format!("{}/ciphers/{id}", s.api)))?;
        ensure!(s.sync()?.get(id).is_none());
        written?;
        Ok(())
    }
    #[test]
    #[ignore = "creates and removes an API key note in Kiri"]
    fn kiri_api_key() -> Result<()> {
        let (session, v) = fixture()?;
        let name = format!("TEST_{}_TOKEN", Uuid::new_v4().simple());
        let entries = crate::developer::env::parse(&format!("{name}=synthetic\nPATH=invalid"))?;
        let (v, _) = session.apply(&v, crate::developer::env::import(entries)?)?;
        let id = v
            .items
            .iter()
            .find(|i| i.name == name)
            .context("imported item")?
            .id;
        ensure!(v.get(id).is_some_and(|i| i.name == name));
        let run = || -> Result<()> {
            let mut i = v.get(id).unwrap().clone();
            ensure!(i.custom[i.api_key_index()?].1 == "synthetic");
            i.api_key_update = Some(zeroize::Zeroizing::new("rotated".into()));
            let (v, _) = session.apply(&v, Change::Save(Box::new(i)))?;
            let new = v.get(id).unwrap();
            ensure!(new.custom[new.api_key_index()?].1 == "rotated" && new.custom.len() == 3);
            Ok(())
        };
        let result = run();
        session.request(
            session
                .client
                .delete(format!("{}/ciphers/{id}", session.api)),
        )?;
        ensure!(session.sync()?.get(id).is_none());
        result
    }
    #[test]
    #[ignore = "requires Kiri DevServer"]
    fn kiri_editor() -> Result<()> {
        let (session, mut v) = fixture()?;
        let mut created = None;
        let result = crate::item_fields::roundtrip(|item| {
            let (next, id) = session.apply(&v, Change::Save(Box::new(item)))?;
            v = next;
            created = created.or(id);
            Ok(v.get(id.or(created).context("missing id")?)
                .context("missing item")?
                .clone())
        });
        if let Some(id) = created {
            session.request(
                session
                    .client
                    .delete(format!("{}/ciphers/{id}", session.api)),
            )?;
        }
        result
    }
    #[test]
    #[ignore = "requires Kiri DevServer"]
    fn kiri_staged_files() -> Result<()> {
        let (s, v) = fixture()?;
        let mut created = None;
        let result = crate::attachments::staged_roundtrip(&v, |v, c| s.apply(v, c), &mut created);
        if let Some(id) = created {
            s.request(s.client.delete(format!("{}/ciphers/{id}", s.api)))?;
        }
        result
    }
    #[test]
    #[ignore = "creates and removes a unique test item in Kiri"]
    fn kiri_roundtrip() -> Result<()> {
        let (session, v) = fixture()?;
        let mut i = Item::new();
        let marker = format!("Bloodwarden 測試 {}", Uuid::new_v4());
        i.name = marker.clone();
        i.additions
            .push(("test key".into(), "private-test-value".into(), true));
        i.data.insert("username", "測試帳號".into());
        i.data.insert("password", "dev-test-only".into());
        i.data.insert("uri", "https://example.test".into());
        let (v, id) = session.apply(&v, Change::Save(Box::new(i)))?;
        let id = id.context("missing created id")?;
        ensure!(
            v.get(id).is_some_and(|x| x.name == marker),
            "test id mismatch"
        );
        let run = || -> Result<()> {
            let mut item = v.get(id).unwrap().clone();
            let mut op = crate::passkey::fixture();
            let origin = "https://login.example.org";
            item.key_edit = op.register(origin, false)?.0.key_edit;
            item.favorite = true;
            item.data.insert("password", "dev-test-changed".into());
            item.notes = "繁中\n筆記 🍓".into();
            let (v, _) = session.apply(&v, Change::Save(Box::new(item)))?;
            let item = v.get(id).context("missing update")?;
            ensure!(
                item.favorite
                    && item.notes == "繁中\n筆記 🍓"
                    && item.get("password") == "dev-test-changed"
                    && item.history.first().is_some_and(|h| h.1 == "dev-test-only")
                    && item
                        .custom
                        .first()
                        .is_some_and(|f| f.1 == "private-test-value"),
                "update failed"
            );
            use crate::attachments::Operation as Op;
            let tmp = tempfile::tempdir()?;
            let file = tmp.path().join("測試.bin");
            std::fs::write(&file, [0, 255, 2, 3])?;
            let files = |op| Change::Files(id, op);
            let (v, _) = session
                .apply(&v, files(Op::Add(vec![file])))
                .context("upload")?;
            ensure!(
                v.get(id)
                    .unwrap()
                    .attachments
                    .iter()
                    .any(|a| a.0 == "測試.bin"),
                "missing uploaded name"
            );
            let out = tmp.path().join("download.bin");
            session
                .apply(&v, files(Op::Export("測試.bin".into(), out.clone())))
                .context("download")?;
            ensure!(std::fs::read(out)? == [0, 255, 2, 3], "file mismatch");
            let (v, _) = session
                .apply(
                    &v,
                    files(Op::Rename("測試.bin".into(), "updated.bin".into())),
                )
                .context("rename")?;
            let (v, _) = session
                .apply(&v, files(Op::Remove("updated.bin".into())))
                .context("remove")?;
            ensure!(v.get(id).unwrap().attachments.is_empty(), "not removed");
            let mut item = v.get(id).unwrap().clone();
            op.create = false;
            op.assertion(origin, item.passkeys.first().context("passkey")?)?;
            item.key_edit = Some(crate::passkey::Edit::Remove(0));
            let (v, _) = session.apply(&v, Change::Save(Box::new(item)))?;
            ensure!(!v.get(id).unwrap().has_passkey, "passkey not removed");
            let (v, _) = session.apply(&v, Change::Move(id, Action::Trash))?;
            ensure!(v.get(id).unwrap().deleted, "trash failed");
            let (v, _) = session.apply(&v, Change::Move(id, Action::Restore))?;
            ensure!(!v.get(id).unwrap().deleted, "restore failed");
            let (v, _) = session.apply(&v, Change::Move(id, Action::Archive))?;
            ensure!(v.get(id).unwrap().archived, "archive failed");
            let (v, _) = session.apply(&v, Change::Move(id, Action::Unarchive))?;
            ensure!(!v.get(id).unwrap().archived, "unarchive failed");
            Ok(())
        };
        let result = run();
        session.request(
            session
                .client
                .delete(format!("{}/ciphers/{id}", session.api)),
        )?;
        ensure!(session.sync()?.get(id).is_none(), "cleanup failed");
        result
    }
}
