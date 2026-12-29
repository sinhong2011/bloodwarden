use super::*;
use crate::api::files::{location, multipart, valid_id};
use std::{io::Read, path::PathBuf};

const MAX: u64 = 64 * 1024 * 1024;
#[derive(Clone)]
pub enum Source {
    Disk(PathBuf),
    Attachment(Uuid, String),
}
impl Session {
    pub(super) fn invite(&self, v: &Vault, org: Uuid, email: &str, ids: &[Uuid]) -> Result<()> {
        let email = email.trim();
        ensure!(
            email.len() <= 254
                && email
                    .split_once('@')
                    .is_some_and(|(user, host)| !user.is_empty()
                        && host.contains('.')
                        && !host.contains('@'))
                && !email
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || ",;<>".contains(c)),
            "請輸入單一電子郵件地址"
        );
        let group = v
            .cloud
            .orgs
            .iter()
            .find(|g| g.id == org)
            .context("找不到組織")?;
        ensure!(
            ids.iter()
                .all(|id| group.collections.iter().any(|c| c.0 == *id && c.2)),
            "集合不可用"
        );
        let collections = ids
            .iter()
            .map(|id| json!({"id":id,"readOnly":true,"hidePasswords":false,"manage":false}))
            .collect::<Vec<_>>();
        let body = json!({"emails":[email],"type":2,"accessAll":false,"collections":collections,"groups":[],"permissions":{}});
        let result = self.request(
            self.client
                .post(format!("{}/organizations/{org}/users/invite", self.api))
                .json(&body),
        )?;
        let bytes = result.bytes()?;
        if !bytes.is_empty() {
            let result: V = serde_json::from_slice(&bytes)?;
            ensure!(
                !rows(&result["data"])
                    .iter()
                    .any(|r| r["error"].as_str().is_some_and(|m| !m.is_empty())),
                "組織拒絕邀請，請檢查成員與權限"
            );
        }
        Ok(())
    }
    fn source_bytes(&self, v: &Vault, source: Source) -> Result<(String, Vec<u8>)> {
        match source {
            Source::Disk(path) => {
                let file = std::fs::File::open(&path)?;
                ensure!(file.metadata()?.is_file(), "請選擇一般檔案");
                let mut bytes = vec![];
                file.take(MAX + 1).read_to_end(&mut bytes)?;
                ensure!(bytes.len() as u64 <= MAX, "附件超過 64 MiB");
                Ok((
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .context("無效的檔名")?
                        .into(),
                    bytes,
                ))
            }
            Source::Attachment(id, fid) => {
                let i = v.get(id).context("找不到項目")?;
                ensure!(i.editable() && valid_id(&fid), "附件不可用");
                let meta = rows(&i.raw["attachments"])
                    .iter()
                    .find(|a| a["id"] == fid)
                    .context("找不到附件")?;
                let key = crate::vault::item_key(&i.raw, &self.key)?;
                let k = key.as_ref().unwrap_or(&self.key);
                let name = open(&meta["fileName"], k)?;
                let mut bytes = self.download(
                    &format!("{}/ciphers/{id}/attachment", self.api),
                    &fid,
                    meta,
                    k,
                )?;
                Ok((name, std::mem::take(&mut *bytes)))
            }
        }
    }
    pub(super) fn upload_send(
        &self,
        v: &Vault,
        source: Source,
        mut body: V,
        k: &Key,
    ) -> Result<()> {
        let (name, plain) = self.source_bytes(v, source)?;
        let sealed: EncString = OctetStreamBytes::from(plain).encrypt_with_key(k)?;
        let bytes = sealed.to_buffer()?;
        let encrypted = seal(&name, k)?;
        body.as_object_mut().context("Send")?.remove("text");
        body["type"] = json!(1);
        body["file"] = json!({"fileName":encrypted});
        body["fileLength"] = json!(bytes.len());
        let base = format!("{}/sends", self.api);
        let slot =
            json_response(self.request(self.client.post(format!("{base}/file/v2")).json(&body))?)?;
        let sid = id(&slot["sendResponse"]["id"]).context("缺少分享識別碼")?;
        let upload = (|| -> Result<()> {
            if slot["fileUploadType"] == 1 {
                let url = location(&self.api, slot["url"].as_str().context("缺少上傳網址")?)?;
                checked(send(
                    self.client
                        .put(url)
                        .header("x-ms-blob-type", "BlockBlob")
                        .header("x-ms-version", "2020-04-08")
                        .body(bytes),
                )?)?;
            } else {
                let fid = slot["sendResponse"]["file"]["id"]
                    .as_str()
                    .filter(|f| valid_id(f))
                    .context("缺少檔案識別碼")?;
                self.request(
                    self.client
                        .post(format!("{base}/{sid}/file/{fid}"))
                        .multipart(multipart(
                            encrypted.as_str().context("無效的檔名")?.into(),
                            bytes,
                            None,
                        )),
                )?;
            }
            Ok(())
        })();
        if upload.is_err() {
            let _ = self.request(self.client.delete(format!("{base}/{sid}")));
        }
        upload
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Kiri with local Mailpit only"]
    fn kiri_extended() -> Result<()> {
        let (s, v) = crate::api::kiri_tests::fixture()?;
        ensure!(s.api == format!("{KIRI}/api"));
        csv_check(&s, &v).context("CSV")?;
        file_check(&s, &v, None).context("file Send")?;
        if std::env::var_os("BLOODWARDEN_MAILPIT_TEST").is_some() {
            invite_check(&s, &v).context("Mailpit invite")?;
        }
        Ok(())
    }
    fn csv_check(s: &Session, v: &Vault) -> Result<()> {
        let name = Uuid::new_v4().to_string();
        let csv = format!(
            "type,name,login_uri,login_username,login_password,notes\r\nlogin,{name},https://example.test,dev,\"comma,pass\",\"a\nb\"\r\n"
        );
        let (next, _) = s.cloud(v, Operation::Import(parse_csv(csv.as_bytes(), v)?))?;
        let item = next
            .items
            .iter()
            .find(|i| i.name == name)
            .context("missing CSV import")?;
        let result = (|| -> Result<()> {
            let exported = export_csv(&next, Some(item.id))?;
            let decoded = parse_csv(&exported, &Vault::default())?;
            ensure!(
                parse_csv(&exported, &next)?.items.is_empty(),
                "duplicate CSV"
            );
            file_check(s, &next, Some(item.id)).context("attachment Send")?;
            ensure!(
                decoded.items.len() == 1
                    && decoded.items[0].get("password") == "comma,pass"
                    && decoded.items[0].notes == "a\nb"
            );
            Ok(())
        })();
        s.request(s.client.delete(format!("{}/ciphers/{}", s.api, item.id)))?;
        result
    }
    fn file_check(s: &Session, v: &Vault, attachment: Option<Uuid>) -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("測試.bin");
        let fixture = [0, 255, 1, 2, 13, 10];
        std::fs::write(&path, fixture)?;
        let attached;
        let (v, source) = if let Some(id) = attachment {
            (attached, _) = s.files(v, id, crate::attachments::Operation::Add(vec![path]))?;
            let fid = attached
                .get(id)
                .and_then(|i| i.file_ids.first())
                .context("attachment id")?;
            (&attached, Source::Attachment(id, fid.clone()))
        } else {
            (v, Source::Disk(path))
        };
        let name = Uuid::new_v4().to_string();
        let (v, _) = s.cloud(
            v,
            Operation::File {
                title: name.clone(),
                source,
                password: Zeroizing::new(String::new()),
                hours: 1,
                limit: 3,
            },
        )?;
        let l = v
            .cloud
            .links
            .iter()
            .find(|l| l.name == name)
            .context("file Send missing")?;
        let result = (|| -> Result<()> {
            ensure!(l.file);
            let token = json_response(send(
                s.client
                    .post(format!("{KIRI}/identity/connect/token"))
                    .form(&[
                        ("grant_type", "send_access"),
                        ("client_id", "send"),
                        ("send_id", l.access.as_str()),
                    ]),
            )?)?;
            let token = token["access_token"].as_str().context("grant")?;
            let access = |path: &str| {
                json_response(send(
                    s.client
                        .post(format!("{}/sends/access{path}", s.api))
                        .bearer_auth(token)
                        .json(&json!({})),
                )?)
            };
            let data = access("")?;
            let file = &data["file"];
            let k = send_key(l.key.as_slice().try_into()?);
            ensure!(open(&file["fileName"], &k)? == "測試.bin");
            let fid = file["id"]
                .as_str()
                .filter(|s| valid_id(s))
                .context("file id")?;
            let located = access(&format!("/file/{fid}"))?;
            let url = Url::parse(located["url"].as_str().context("download url")?)?;
            ensure!(
                url.path().starts_with("/api/sends/") || url.path().starts_with("/sends/"),
                "unexpected download path"
            );
            let bytes = checked(send(s.client.get(format!(
                "{KIRI}{}?{}",
                url.path(),
                url.query().unwrap_or("")
            )))?)?
            .bytes()?;
            let plain: Vec<u8> = EncString::from_buffer(&bytes)?.decrypt_with_key(&k)?;
            ensure!(plain == fixture);
            Ok(())
        })();
        let (after, _) = s.cloud(&v, Operation::Revoke(l.id))?;
        ensure!(!after.cloud.links.iter().any(|r| r.id == l.id));
        result
    }
    fn invite_check(s: &Session, v: &Vault) -> Result<()> {
        let group = v
            .cloud
            .orgs
            .iter()
            .find(|o| o.name == "Chiikawa Family")
            .context("seed org")?;
        let email = format!("cw-{}@chiikawarden.test", Uuid::new_v4());
        let users = format!("{}/organizations/{}/users", s.api, group.id);
        let mail = "http://127.0.0.1:18826/api/v1";
        let find = || {
            json_response(send(
                s.client
                    .get(format!("{mail}/search"))
                    .query(&[("query", format!("to:{email}"))]),
            )?)
        };
        ensure!(rows(&find()?["messages"]).is_empty());
        s.cloud(
            v,
            Operation::Invite {
                org: group.id,
                email: email.clone(),
                ids: vec![],
            },
        )?;
        let list = json_response(s.request(s.client.get(&users))?)?;
        let member = rows(&list["data"])
            .iter()
            .find(|r| r["email"] == email)
            .context("missing invited member")?;
        let mid = id(&member["id"]).context("member id")?;
        ensure!(
            member["status"] == 0 && member["type"] == 2,
            "unexpected member"
        );
        let receipt = (|| -> Result<()> {
            for _ in 0..25 {
                let response = find()?;
                if let Some(msg) = rows(&response["messages"]).first() {
                    ensure!(msg["To"][0]["Address"] == email);
                    let mail_id = msg["ID"].as_str().context("mail id")?;
                    checked(send(
                        s.client
                            .delete(format!("{mail}/messages"))
                            .json(&json!({"IDs":[mail_id]})),
                    )?)?;
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            bail!("No invitation email")
        })();
        s.request(s.client.delete(format!("{users}/{mid}")))?;
        let updated = json_response(s.request(s.client.get(&users))?)?;
        ensure!(!rows(&updated["data"]).iter().any(|r| r["email"] == email));
        receipt
    }
}
