use super::*;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub(super) struct Binding {
    #[serde(default)]
    pub account: String,
    pub item: String,
    pub hidden: Option<String>,
    pub variable: String,
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub(super) struct Profile {
    pub scope: String,
    pub name: String,
    pub exe: String,
    pub directory: String,
    pub arguments: Vec<String>,
    pub bindings: Vec<Binding>,
    pub enabled: bool,
    #[serde(default)]
    pub console: bool,
    pub digest: [u8; 32],
}
impl Item {
    pub(crate) fn api_key_index(&self) -> Result<usize> {
        ensure!(
            self.editable()
                && self.kind == 2
                && self.custom.iter().filter(|x| x.0 == "api-key").count() == 1
        );
        self.custom
            .iter()
            .position(|x| x.0 == "api-key" && x.2)
            .context("missing api-key")
    }
}
pub(super) fn eligible(i: &Item) -> bool {
    !i.deleted
        && !i.archived
        && (i.raw["reprompt"].is_null() || i.raw["reprompt"] == 0)
        && (i.raw["viewPassword"].is_null() || i.raw["viewPassword"] == true)
}
pub(super) fn fields(i: &Item) -> Vec<Option<String>> {
    if !eligible(i) {
        return vec![];
    }
    let mut list = vec![];
    if i.kind == 1 && !i.get("password").is_empty() {
        list.push(None)
    }
    for (key, value, hidden) in &i.custom {
        if *hidden
            && !key.trim().is_empty()
            && !value.is_empty()
            && i.custom.iter().filter(|x| x.0 == *key).count() == 1
        {
            list.push(Some(key.clone()));
        }
    }
    list
}
pub(super) fn variable(s: &str) -> bool {
    let upper = s.to_ascii_uppercase();
    (1..=128).contains(&s.len())
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && [
            "KEY",
            "TOKEN",
            "SECRET",
            "PASSWORD",
            "CREDENTIAL",
            "CREDENTIALS",
        ]
        .contains(&upper.rsplit('_').next().unwrap())
        && ![
            "CW_", "GIT_", "SSH_", "LD_", "DYLD_", "DOTNET_", "COMPLUS_", "COR_", "CORECLR_",
            "NODE_", "PYTHON", "PSMODULE", "BASH_",
        ]
        .iter()
        .any(|p| upper.starts_with(p))
}
pub(crate) fn shortcut(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl Binding {
    pub fn value<'a>(&self, v: &'a Vault) -> Option<&'a str> {
        let i = v.get(self.item.parse().ok()?)?;
        if !fields(i).contains(&self.hidden) {
            return None;
        }
        match &self.hidden {
            None => Some(i.get("password")),
            Some(k) => Some(i.custom.iter().find(|x| x.0 == *k)?.1.as_str()),
        }
    }
}
pub(super) fn local_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && matches!(b[2], b'\\' | b'/')
        && !path[2..].contains(':')
        && !path.chars().any(char::is_control)
}
impl Profile {
    pub fn validate(&self, v: &Accounts) -> Result<()> {
        ensure!(
            shortcut(&self.name),
            "請輸入英數字、底線或連字號組成的捷徑名稱"
        );
        ensure!(
            local_path(&self.exe)
                && self.exe.to_ascii_lowercase().ends_with(".exe")
                && local_path(&self.directory)
                && Path::new(&self.directory).is_dir(),
            "請指定本機 EXE 和工作目錄的完整路徑"
        );
        ensure!(
            self.arguments.len() <= 128
                && self
                    .arguments
                    .iter()
                    .all(|a| !a.chars().any(char::is_control)),
            "參數無效"
        );
        ensure!((1..=16).contains(&self.bindings.len()), "請選擇金鑰");
        ensure!(self.sources(v), "金鑰欄位無法使用");
        let mut names = std::collections::HashSet::new();
        let mut size = 0;
        for b in &self.bindings {
            ensure!(
                variable(&b.variable) && names.insert(b.variable.to_ascii_uppercase()),
                "請使用不重複的金鑰變數，例如 API_KEY 或 SERVICE_TOKEN"
            );
            let value = b.resolve(self, v).context("金鑰欄位無法使用")?;
            size += value.len();
            ensure!(!value.contains('\0') && size <= 32768, "金鑰欄位無法使用");
        }
        Ok(())
    }
    // Deny concurrent writes and replacements until CreateProcess has opened the image.
    pub fn capture(&self) -> Result<(File, [u8; 32])> {
        let mut file = File::options().read(true).share_mode(1).open(&self.exe)?;
        ensure!(
            file.metadata()?.is_file() && file.metadata()?.len() <= 512 * 1024 * 1024,
            "程式檔案無效"
        );
        let mut hash = Sha256::new();
        io::copy(&mut file, &mut hash)?;
        Ok((file, hash.finalize().into()))
    }
    pub fn prepare(&self, v: &Accounts) -> Result<File> {
        self.validate(v)?;
        let (file, hash) = self.capture()?;
        ensure!(
            self.enabled && self.digest == hash,
            "程式已變更或停用，請重新檢查並儲存"
        );
        Ok(file)
    }
    pub fn command(&self, v: &Accounts) -> Result<Command> {
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(&self.directory)
            .args(&self.arguments)
            .env_clear();
        if self.console {
            cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE);
        } else {
            cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        }
        for key in [
            "SystemRoot",
            "WINDIR",
            "USERPROFILE",
            "TEMP",
            "TMP",
            "LOCALAPPDATA",
            "APPDATA",
        ] {
            if let Some(x) = std::env::var_os(key) {
                cmd.env(key, x);
            }
        }
        cmd.env(
            "PATH",
            Path::new(&std::env::var_os("SystemRoot").context("Windows")?).join("System32"),
        );
        for b in &self.bindings {
            cmd.env(&b.variable, b.resolve(self, v).context("金鑰欄位無法使用")?);
        }
        Ok(cmd)
    }
}
