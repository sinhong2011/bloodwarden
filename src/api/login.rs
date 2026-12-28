use super::*;

pub(super) fn parameters(raw: &V) -> V {
    let settings = field(raw, "kdfSettings");
    let mut result = if settings.is_object() {
        json!({"kdf":field(settings,"kdfType"),"kdfIterations":field(settings,"iterations"),"kdfMemory":field(settings,"memory"),"kdfParallelism":field(settings,"parallelism")})
    } else {
        json!({"kdf":field(raw,"kdf"),"kdfIterations":field(raw,"kdfIterations"),"kdfMemory":field(raw,"kdfMemory"),"kdfParallelism":field(raw,"kdfParallelism")})
    };
    result["salt"] = field(raw, "salt").clone();
    result
}
fn field<'a>(obj: &'a V, name: &str) -> &'a V {
    obj.as_object()
        .and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)))
        .map_or(&V::Null, |(_, v)| v)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Challenge {
    Authenticator,
    Device,
    OtherFactor,
    Captcha,
    Client,
    Denied,
    Code,
    Rejected,
    Unexpected,
}
impl std::error::Error for Challenge {}
impl std::fmt::Display for Challenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Authenticator => "需要兩步驟驗證，請輸入驗證器的動態碼",
            Self::Device => "請選擇新裝置驗證並輸入郵件中的驗證碼",
            Self::OtherFactor => "伺服器要求其他兩步驗證方式，請使用網頁版登入",
            Self::Captcha => "伺服器要求 CAPTCHA，請透過網頁版完成驗證",
            Self::Client => "伺服器拒絕此用戶端版本，請檢查伺服器的版本要求",
            Self::Denied => "伺服器未接受登入資料，請核對伺服器、電子郵件及主密碼",
            Self::Code => "伺服器未接受驗證碼，請確認驗證方式並使用新碼",
            Self::Rejected => "伺服器拒絕登入（HTTP 400），請查看伺服器的登入紀錄",
            Self::Unexpected => "登入端點未傳回 JSON（HTTP 400），請檢查伺服器網址及反向代理",
        })
    }
}
pub(super) fn challenge(v: &V) -> Challenge {
    use Challenge::*;
    if !v.is_object() {
        return Unexpected;
    }
    // Classify locally. Never put untrusted server text or tokens in the UI/log.
    let text = v.to_string().to_ascii_lowercase();
    if text.contains("hcaptcha_sitekey") || text.contains("captcha required") {
        return Captcha;
    }
    if text.contains("invalid_client_version") {
        return Client;
    }
    if text.contains("newdevice")
        || text.contains("new device verification")
        || text.contains("device_error")
    {
        return Device;
    }
    let providers = field(v, "twoFactorProviders").as_array();
    let details = field(v, "twoFactorProviders2").as_object();
    if providers.is_some_and(|ps| ps.iter().any(|p| p == 0 || p == "0"))
        || details.is_some_and(|d| d.contains_key("0"))
    {
        return Authenticator;
    }
    if providers.is_some_and(|p| !p.is_empty()) || details.is_some_and(|d| !d.is_empty()) {
        return OtherFactor;
    }
    if [
        "invalid totp",
        "invalid token",
        "invalid two",
        "invalid verification code",
        "invalid_two_factor",
    ]
    .iter()
    .any(|s| text.contains(s))
    {
        return Code;
    }
    if text.contains("invalid_username_or_password")
        || text.contains("username or password")
        || text.contains("incorrect password")
    {
        return Denied;
    }
    Rejected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_compatibility() -> Result<()> {
        // Triwarden CloudLoginTests, hosted case with a case-sensitive salt.
        let password = " Páss +密碼! ";
        for raw in [
            json!({"Kdf":0,"KdfIterations":600000,"Salt":"CaseSensitiveABcd1234"}),
            json!({"KdfSettings":{"KdfType":0,"Iterations":600000},"Salt":"CaseSensitiveABcd1234"}),
        ] {
            let master = derive(password, "user+test@example.com", &parameters(&raw))?;
            assert_eq!(
                master
                    .derive_master_key_hash(password.as_bytes(), HashPurpose::ServerAuthorization)
                    .to_string(),
                "PsYl0rHQFCMfhw1NfyxjgCpVD/l9jCfQCATqaQhE/BA="
            );
        }
        Ok(())
    }
    #[test]
    fn classify_errors() {
        use Challenge::*;
        for (raw, expected) in [
            (json!({"error":"device_error"}), Device),
            (
                json!({"ErrorModel":{"Message":"New device verification required"}}),
                Device,
            ),
            (json!({"TwoFactorProviders2":{"0":null}}), Authenticator),
            (json!({"twoFactorProviders":["0"]}), Authenticator),
            (json!({"TwoFactorProviders":[1]}), OtherFactor),
            (json!({"error":"invalid_client_version"}), Client),
            (json!({"HCaptcha_SiteKey":"fixture"}), Captcha),
            (
                json!({"error_description":"invalid_username_or_password"}),
                Denied,
            ),
            (
                json!({"error":"invalid_grant","message":"private data"}),
                Rejected,
            ),
            (V::Null, Unexpected),
        ] {
            assert_eq!(challenge(&raw), expected);
        }
    }
}
