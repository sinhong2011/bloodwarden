//! Bitwarden encrypted attachment protocol. Only API calls receive a bearer token.
use super::*;
use crate::{
    attachments::{Operation, safe_name, write_new},
    vault::{item_key, seal},
};
use bitwarden_crypto::{
    EncString, KeyDecryptable, KeyEncryptable, OctetStreamBytes, SymmetricKeyAlgorithm,
};
use reqwest::blocking::multipart::{Form, Part};
use std::{fs::File, io::Read};

const MAX: u64 = 64 * 1024 * 1024;
pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
pub(super) fn location(api: &str, link: &str) -> Result<Url> {
    let base = Url::parse(&format!("{api}/"))?;
    let url = base.join(link)?;
    ensure!(
        url.username().is_empty() && url.password().is_none() && url.fragment().is_none(),
        "附件網址無效"
    );
    let host = url.host_str().unwrap_or("");
    if url.origin() == base.origin()
        || url.scheme() == "https"
            && (host.ends_with(".blob.core.windows.net")
                || matches!(
                    api,
                    "https://api.bitwarden.com" | "https://api.bitwarden.eu"
                ) && (host.ends_with(".bitwarden.com") || host.ends_with(".bitwarden.eu")))
    {
        return Ok(url);
    }
    if url.path().starts_with("/attachments/")
        && !matches!(
            api,
            "https://api.bitwarden.com" | "https://api.bitwarden.eu"
        )
    {
        let mut local = base.join(&format!("..{}", url.path()))?;
        local.set_query(url.query());
        return Ok(local);
    }
    bail!("附件網址不屬於目前伺服器或受支援的儲存服務")
}
pub(super) fn multipart(name: String, data: Vec<u8>, key: Option<String>) -> Form {
    let form = Form::new();
    let form = match key {
        Some(k) => form.text("key", k),
        None => form,
    };
    form.part("data", Part::bytes(data).file_name(name))
}
fn encrypt(key: &Key, data: Vec<u8>) -> Result<(String, Vec<u8>)> {
    let file = Key::make(SymmetricKeyAlgorithm::Aes256CbcHmac);
    let wrapped: EncString = file.to_encoded().encrypt_with_key(key)?;
    let sealed: EncString = OctetStreamBytes::from(data).encrypt_with_key(&file)?;
    Ok((wrapped.to_string(), sealed.to_buffer()?))
}
impl Session {
    pub(super) fn save_files(
        &self,
        id: Uuid,
        original: &Item,
        changes: Vec<crate::attachments::Prepared<'_>>,
    ) -> Result<Vault> {
        use sha2::{Digest, Sha256};
        let mut v = self.sync()?;
        let item = v.get(id).context("找不到項目")?;
        ensure!(
            item.editable()
                && item.file_ids == original.file_ids
                && item.attachments == original.attachments,
            "附件已變更，請重新同步"
        );
        let base = format!("{}/ciphers/{id}/attachment", self.api);
        let mut remove = Vec::new();
        for change in changes {
            let old = original.attachments.get(change.index);
            if let Some(mut bytes) = change.data {
                let item = v.get(id).context("找不到項目")?;
                let individual = item_key(&item.raw, &self.key)?;
                let key = individual.as_ref().unwrap_or(&self.key);
                let digest = Sha256::digest(bytes.as_slice());
                self.upload(&base, key, change.name, std::mem::take(&mut *bytes))?;
                let next = self.sync()?;
                let updated = next.get(id).context("找不到項目")?;
                let fid = updated
                    .file_ids
                    .iter()
                    .find(|f| !item.file_ids.contains(f) && valid_id(f))
                    .context("找不到新附件")?;
                let meta = updated.raw["attachments"]
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["id"] == *fid))
                    .context("找不到附件資料")?;
                ensure!(
                    crate::vault::open(&meta["fileName"], key)? == change.name,
                    "附件名稱無效"
                );
                if old.is_some() {
                    // A reserved upload slot alone is not proof of a successful replacement.
                    let downloaded = self.download(&base, fid, meta, key)?;
                    ensure!(
                        Sha256::digest(downloaded.as_slice()) == digest,
                        "附件驗證失敗"
                    );
                }
                v = next;
            } else if !change.removed {
                let name = &old.context("找不到附件")?.0;
                (v, _) = self.files(
                    &v,
                    id,
                    Operation::Rename(name.clone(), change.name.to_owned()),
                )?;
                continue;
            }
            if old.is_some() {
                remove.push(
                    original
                        .file_ids
                        .get(change.index)
                        .filter(|fid| valid_id(fid))
                        .context("附件識別碼無效")?,
                );
            }
        }
        if !remove.is_empty() {
            for fid in &remove {
                self.request(self.client.delete(format!("{base}/{fid}")))?;
            }
            v = self.sync()?;
            ensure!(
                v.get(id)
                    .is_some_and(|i| remove.iter().all(|fid| !i.file_ids.contains(fid))),
                "移除附件失敗"
            );
        }
        Ok(v)
    }
    fn upload(&self, base: &str, key: &Key, name: &str, data: Vec<u8>) -> Result<()> {
        let (wrapped, bytes) = encrypt(key, data)?;
        let encrypted = seal(name, key)?
            .as_str()
            .context("無法加密檔名")?
            .to_owned();
        let body =
            json!({"key":wrapped,"fileName":encrypted,"fileSize":bytes.len(),"adminRequest":false});
        let res = send(
            self.client
                .post(format!("{base}/v2"))
                .bearer_auth(self.token.as_str())
                .json(&body),
        )?;
        if matches!(res.status().as_u16(), 404 | 405) {
            self.request(self.client.post(base).multipart(multipart(
                encrypted,
                bytes,
                Some(wrapped),
            )))?;
            return Ok(());
        }
        let slot = json_response(res)?;
        let id = slot["attachmentId"]
            .as_str()
            .filter(|id| valid_id(id))
            .context("缺少附件識別碼")?;
        let endpoint = format!("{base}/{id}");
        let put = || -> Result<()> {
            match slot["fileUploadType"].as_u64().unwrap_or_default() {
                0 => {
                    self.request(
                        self.client
                            .post(&endpoint)
                            .multipart(multipart(encrypted, bytes, None)),
                    )?;
                }
                1 => {
                    let url = location(&self.api, slot["url"].as_str().context("缺少上傳網址")?)?;
                    checked(send(
                        self.client
                            .put(url)
                            .header("x-ms-blob-type", "BlockBlob")
                            .header("x-ms-version", "2020-04-08")
                            .body(bytes),
                    )?)?;
                }
                _ => bail!("不支援此附件儲存服務"),
            }
            Ok(())
        };
        put().context("上傳未確認，請先重新同步檢查附件狀態")
    }
    pub(super) fn download(
        &self,
        base: &str,
        fid: &str,
        meta: &V,
        key: &Key,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let res = send(
            self.client
                .get(format!("{base}/{fid}"))
                .bearer_auth(self.token.as_str()),
        )?;
        let fresh = if matches!(res.status().as_u16(), 404 | 405) {
            V::Null
        } else {
            json_response(res)?
        };
        let link = fresh["url"]
            .as_str()
            .or(meta["url"].as_str())
            .context("缺少下載連結")?;
        let url = location(&self.api, link)?;
        let mut bytes = vec![];
        checked(send(self.client.get(url))?)?
            .take(MAX + 1025)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX + 1024, "附件超過 64 MiB");
        let file = item_key(meta, key)?;
        let plain: Vec<u8> = EncString::from_buffer(&bytes)?
            .decrypt_with_key(file.as_ref().unwrap_or(key))
            .context("附件驗證失敗")?;
        let plain = Zeroizing::new(plain);
        Ok(plain)
    }
    pub(super) fn transfer(
        &self,
        v: &Vault,
        target: Uuid,
        m: &crate::review::Import,
    ) -> Result<()> {
        let source = v.get(m.source).context("找不到來源")?;
        let dest = v.get(target).context("找不到項目")?;
        let source_key = item_key(&source.raw, &self.key)?;
        let dest_key = item_key(&dest.raw, &self.key)?;
        for (name, next) in &m.files {
            ensure!(
                safe_name(next) && !dest.attachments.iter().any(|f| f.0 == *next),
                "附件檔名衝突"
            );
            let idx = source
                .attachments
                .iter()
                .position(|f| f.0 == *name)
                .context("找不到附件")?;
            let fid = source
                .file_ids
                .get(idx)
                .filter(|id| valid_id(id))
                .context("附件識別碼無效")?;
            let meta = source.raw["attachments"]
                .as_array()
                .and_then(|a| a.iter().find(|f| f["id"] == *fid))
                .context("找不到附件資料")?;
            let mut bytes = self.download(
                &format!("{}/ciphers/{}/attachment", self.api, m.source),
                fid,
                meta,
                source_key.as_ref().unwrap_or(&self.key),
            )?;
            self.upload(
                &format!("{}/ciphers/{target}/attachment", self.api),
                dest_key.as_ref().unwrap_or(&self.key),
                next,
                std::mem::take(&mut *bytes),
            )?;
        }
        Ok(())
    }
    pub(super) fn files(
        &self,
        v: &Vault,
        id: Uuid,
        op: Operation,
    ) -> Result<(Vault, Option<Uuid>)> {
        let item = v.get(id).context("找不到項目")?;
        let base = format!("{}/ciphers/{id}/attachment", self.api);
        let owner = if let Some(org) = item.raw["organizationId"].as_str() {
            v.org_keys.get(org).context("無法取得共用金鑰")?
        } else {
            &self.key
        };
        let individual = item_key(&item.raw, owner)?;
        let key = individual.as_ref().unwrap_or(owner);
        let find = |name: &str| -> Result<(&String, &V)> {
            let idx = item
                .attachments
                .iter()
                .position(|(n, _)| n == name)
                .context("找不到附件")?;
            let fid = item
                .file_ids
                .get(idx)
                .filter(|s| valid_id(s))
                .context("附件識別碼無效")?;
            let file = item.raw["attachments"]
                .as_array()
                .and_then(|a| a.iter().find(|x| x["id"] == *fid))
                .context("找不到附件資料")?;
            Ok((fid, file))
        };
        let mut renamed = None;
        ensure!(
            item.editable() || matches!(op, Operation::Export(..)),
            "此項目僅供查閱"
        );
        match op {
            Operation::Export(name, path) => {
                let (fid, meta) = find(&name)?;
                let plain = self.download(&base, fid, meta, key)?;
                write_new(&path, &plain)?;
            }
            Operation::Remove(name) => {
                let (fid, _) = find(&name)?;
                self.request(self.client.delete(format!("{base}/{fid}")))?;
            }
            Operation::Add(paths) => {
                ensure!(paths.len() == 1, "請一次選擇一個附件");
                let path = &paths[0];
                let name = path
                    .file_name()
                    .and_then(|x| x.to_str())
                    .filter(|n| safe_name(n))
                    .context("附件名稱無效")?;
                ensure!(
                    !item.attachments.iter().any(|(n, _)| n == name),
                    "已有同名附件"
                );
                let mut bytes = Zeroizing::new(Vec::new());
                let f = File::open(path).context("無法開啟附件")?;
                ensure!(f.metadata()?.is_file(), "請選取一般檔案");
                f.take(MAX + 1).read_to_end(&mut bytes)?;
                ensure!(bytes.len() as u64 <= MAX, "附件超過 64 MiB");
                self.upload(&base, key, name, std::mem::take(&mut *bytes))?;
            }
            Operation::Rename(name, next) => {
                ensure!(
                    safe_name(&next) && !item.attachments.iter().any(|(n, _)| n == &next),
                    "檔名無效或已存在"
                );
                let (fid, meta) = find(&name)?;
                ensure!(meta["key"].is_string(), "舊版附件無法重新命名");
                let mut body = item.encode(Some(item), &self.key, &v.owner)?;
                body.as_object_mut().unwrap().remove("attachments");
                body["attachments2"] =
                    json!({(fid):{"fileName":seal(&next,key)?,"key":meta["key"]}});
                self.request(
                    self.client
                        .put(format!("{}/ciphers/{id}", self.api))
                        .json(&body),
                )?;
                renamed = Some((fid, next));
            }
        }
        let updated = self
            .sync()
            .context("附件操作已完成，但同步失敗，請重新同步")?;
        if let Some((fid, next)) = renamed {
            ensure!(
                updated.get(id).is_some_and(|i| i
                    .file_ids
                    .iter()
                    .zip(&i.attachments)
                    .any(|(f, (n, _))| f == fid && n == &next)),
                "伺服器未套用新檔名，請重新同步"
            );
        }
        Ok((updated, Some(id)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_file() {
        let key = Key::make(SymmetricKeyAlgorithm::Aes256CbcHmac);
        let (wrapped, mut bytes) = encrypt(&key, vec![0, 1, 255, 42]).unwrap();
        let file = item_key(&json!({"key":wrapped}), &key).unwrap().unwrap();
        let data: Vec<u8> = EncString::from_buffer(&bytes)
            .unwrap()
            .decrypt_with_key(&file)
            .unwrap();
        assert_eq!(data, [0, 1, 255, 42]);
        *bytes.last_mut().unwrap() ^= 1;
        let bad: Result<Vec<u8>, _> = EncString::from_buffer(&bytes)
            .unwrap()
            .decrypt_with_key(&file);
        assert!(bad.is_err());
        assert!(location("https://api.bitwarden.com", "https://bad.test/x").is_err());
    }
}
