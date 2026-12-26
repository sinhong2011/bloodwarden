//! Opt-in personal vault snapshot. Only the KDF settings, the server-wrapped
//! user key and an authenticated ciphertext are stored, never a bearer token.
use crate::vault::{Vault, seal};
use anyhow::{Context, Result, ensure};
use bitwarden_crypto::{EncString, KeyDecryptable, SymmetricCryptoKey as Key};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Cache {
    pub file: PathBuf,
    pub params: V,
    pub wrapped: String,
}

pub fn path(server: &str, email: &str) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let digest = Sha256::digest(format!(
        "{}\0{}",
        server.trim().trim_end_matches('/'),
        email.trim().to_lowercase()
    ));
    Some(
        PathBuf::from(base)
            .join("Cwarden")
            .join(format!("{digest:x}.vault")),
    )
}
impl Cache {
    pub fn write(&self, raw: &V, key: &Key, api: &str) -> Result<()> {
        let personal = raw["ciphers"]
            .as_array()
            .context("缺少項目")?
            .iter()
            .filter(|c| c["organizationId"].is_null())
            .collect::<Vec<_>>();
        let body = json!({"api":api,"profile":{"id":raw["profile"]["id"],"email":raw["profile"]["email"],"accountKeys":raw["profile"]["accountKeys"]},
            "folders":raw["folders"],"ciphers":personal});
        let p = &self.params;
        let file = json!({"v":1,"params":{"kdf":p["kdf"],"kdfIterations":p["kdfIterations"],
            "kdfMemory":p["kdfMemory"],"kdfParallelism":p["kdfParallelism"],"salt":p["salt"]},
            "key":self.wrapped,"body":seal(&body.to_string(),key)?});
        let temp = self.file.with_extension(Uuid::new_v4().to_string());
        fs::create_dir_all(self.file.parent().context("找不到儲存位置")?)?;
        let result = fs::write(&temp, serde_json::to_vec(&file)?)
            .and_then(|_| fs::rename(&temp, &self.file));
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        Ok(result?)
    }
}

pub fn unlock(file: &Path, email: &str, password: &str, api: &str) -> Result<(Key, Vault)> {
    let data: V = serde_json::from_slice(&fs::read(file).context("找不到離線副本，請先連線登入")?)
        .context("無法讀取離線副本")?;
    ensure!(data["v"] == 1, "無法辨識的離線副本");
    let p = &data["params"];
    let master = crate::api::derive(password, email, p)?;
    let key = master
        .decrypt_user_key(data["key"].as_str().context("缺少加密金鑰")?.parse()?)
        .context("主密碼錯誤或離線副本已損壞")?;
    let v = decode(&data, &key, email, api)?;
    Ok((key, v))
}
pub fn decode(data: &V, key: &Key, email: &str, api: &str) -> Result<Vault> {
    let body: EncString = data["body"].as_str().context("缺少離線內容")?.parse()?;
    let plain: String = body.decrypt_with_key(key).context("離線副本驗證失敗")?;
    let raw: V = serde_json::from_str(&plain)?;
    ensure!(raw["api"] == api, "離線副本與伺服器不符");
    Vault::decode(&raw, key, email)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_personal_snapshot() -> Result<()> {
        let email = "offline@example.test";
        let params = json!({"kdf":0,"kdfIterations":10000});
        let master = bitwarden_crypto::MasterKey::derive(
            "test-password",
            email,
            &crate::api::kdf(&params)?,
        )?;
        let (key, wrapped) = master.make_user_key()?;
        let c = Cache {
            file: std::env::temp_dir().join(format!("{}.vault", Uuid::new_v4())),
            params,
            wrapped: wrapped.to_string(),
        };
        let api = "https://local.test/api";
        let raw = json!({"profile":{"email":email,"id":Uuid::new_v4()},
            "ciphers":[{"id":Uuid::new_v4(),"type":2,"name":seal("sample item",&key.0)?},
            {"organizationId":Uuid::new_v4()}]});
        c.write(&raw, &key.0, api)?;
        c.write(&raw, &key.0, api)?;
        let bytes = fs::read_to_string(&c.file)?;
        assert!(
            !bytes.contains(email)
                && !bytes.contains("test-password")
                && !bytes.contains("sample item")
        );
        assert!(unlock(&c.file, email, "incorrect", api).is_err());
        assert!(unlock(&c.file, email, "test-password", "https://other.test/api").is_err());
        let (_, v) = unlock(&c.file, email, "test-password", api)?;
        assert_eq!((v.items.len(), v.skipped), (1, 0));
        assert_eq!(v.items[0].name, "sample item");
        fs::remove_file(c.file)?;
        Ok(())
    }
}
