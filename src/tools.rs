use crate::blood::Ui;
use crate::generate::Generator;
use clipboard_win::{Clipboard, options::NoClear, raw};
use std::{
    num::NonZeroU32,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use totp_rs::{Algorithm, Secret, TOTP};

pub struct Clip {
    owned: Option<(NonZeroU32, Instant)>,
    pub seconds: u32,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            owned: None,
            seconds: 30,
        }
    }
}
impl Clip {
    pub fn generate(&mut self) -> bool {
        self.write(&Generator::fresh()).is_some()
    }
    pub fn remaining(&self) -> u64 {
        self.owned
            .filter(|(seq, _)| raw::seq_num() == Some(*seq))
            .map(|(_, until)| until.saturating_duration_since(Instant::now()).as_secs() + 1)
            .unwrap_or(0)
    }
    fn write(&mut self, text: &str) -> Option<()> {
        let _guard = Clipboard::new_attempts(10).ok()?;
        let marker = raw::register_format("ExcludeClipboardContentFromMonitorProcessing")?;
        raw::set(marker.get(), &[1, 0, 0, 0]).ok()?;
        raw::set_string_with(text, NoClear).ok()?;
        let seq = raw::seq_num()?;
        let ttl = Duration::from_secs(u64::from(self.seconds));
        self.owned = Some((seq, Instant::now() + ttl));
        // The window may stop receiving frames while minimized.
        std::thread::spawn(move || {
            std::thread::sleep(ttl);
            for _ in 0..10 {
                if clear_if_owned(seq) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Some(())
    }
    pub fn copy(&mut self, ui: &mut Ui<'_>, text: &str) {
        self.try_copy(ui, text);
    }
    pub fn try_copy(&mut self, ui: &mut Ui<'_>, text: &str) -> bool {
        if self.write(text).is_some() {
            ui.toast(crate::lang::localized!(
                "已複製，{} 秒後清除",
                "Copied. Clears in {} seconds.",
                "已复制，{} 秒后清除",
                self.seconds
            ))
            .success();
            true
        } else {
            ui.toast(crate::lang::tr("無法使用剪貼簿，請再試一次"))
                .danger();
            false
        }
    }
    pub fn clear(&mut self, force: bool) {
        if let Some((seq, expires)) = self.owned
            && (force || Instant::now() >= expires)
            && clear_if_owned(seq)
        {
            self.owned = None;
        }
    }
    pub fn pending(&self) -> bool {
        self.owned.is_some()
    }
}
fn clear_if_owned(seq: NonZeroU32) -> bool {
    let Ok(_guard) = Clipboard::new_attempts(10) else {
        return false;
    };
    raw::seq_num() != Some(seq) || raw::empty().is_ok()
}
impl Drop for Clip {
    fn drop(&mut self) {
        self.clear(true);
    }
}

pub fn otp(secret: &str) -> Option<(String, u64, u64)> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    otp_at(secret, now)
}
fn otp_at(secret: &str, now: u64) -> Option<(String, u64, u64)> {
    let t = if secret.starts_with("otpauth://totp/") {
        TOTP::from_url(secret).ok()?
    } else {
        let bytes = Secret::Encoded(secret.replace([' ', '-'], "").to_uppercase())
            .to_bytes()
            .ok()?;
        TOTP::new(Algorithm::SHA1, 6, 1, 30, bytes, None, String::new()).ok()?
    };
    if !(1..=3600).contains(&t.step) {
        return None;
    }
    Some((t.generate(now), t.step - now % t.step, t.step))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc6238() {
        let input = "otpauth://totp/test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8";
        assert_eq!(otp_at(input, 59), Some(("94287082".into(), 1, 30)));
        assert!(otp_at("invalid!", 0).is_none());
    }
    #[test]
    fn password_groups() {
        let mut g = Generator::default();
        g.roll();
        assert_eq!(g.value.len(), 20);
        assert!(g.value.contains(char::is_uppercase) && g.value.contains(char::is_lowercase));
        assert!(
            g.value.contains(char::is_numeric) && g.value.contains(|c: char| !c.is_alphanumeric())
        );
        g.groups = [false; 4];
        g.roll();
        assert!(g.value.is_empty());
    }
}
