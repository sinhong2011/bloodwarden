//! On-demand Chromium native messaging, restricted to this executable and this extension.
use crate::Item;
use crate::Vault;
use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;
use serde_json::{Value, json};
use std::sync::{Arc, Weak};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Diagnostics::ToolHelp::*, Pipes::*, Threading::*},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
use zeroize::{Zeroize, Zeroizing};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    pub username: String,
    password: String,
    #[serde(default)]
    change: bool,
}
impl Drop for Save {
    fn drop(&mut self) {
        self.password.zeroize();
        self.username.zeroize();
    }
}
impl Save {
    fn validate(&self) -> Result<()> {
        ensure!(
            (self.change || !self.username.trim().is_empty())
                && self.username.len() <= 320
                && !self.username.chars().any(|c| c.is_control()
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
                && (1..=8192).contains(&self.password.len())
                && !self.password.contains('\0'),
            "無效的登入資料"
        );
        Ok(())
    }
}

pub enum Decision {
    Key(crate::passkey::Choice),
    Save(Option<Uuid>),
}

const HOST: &str = "com.cwarden.bridge";
const EXT: &str = "chrome-extension://cfpfkfdmecmlkcefnlmkfcpjdafnlcki/";
const PIPE: &str = r"\\.\pipe\Bloodwarden.Browser.2";
const BROWSERS: [&str; 2] = [r"Software\Google\Chrome", r"Software\Microsoft\Edge"];
const LIMIT: usize = 65536;
type Reply = Zeroizing<Vec<u8>>;
pub(crate) mod control;
mod picker;
pub use picker::Site;
use picker::{Inline, Picker};
pub struct Request {
    inline: Option<Inline>,
    page: Option<Url>,
    pub origin: String,
    pub save: Option<Save>,
    pub passkey: Option<crate::passkey::Ceremony>,
    pub until: Instant,
    reply: SyncSender<Reply>,
}
impl Request {
    #[cfg(test)]
    pub(crate) fn example_save(password: &str) -> Self {
        Self {
            origin: "https://account.example.org".into(),
            page: None,
            inline: None,
            save: Some(Save {
                username: "sample@example.org".into(),
                password: password.into(),
                change: false,
            }),
            passkey: None,
            until: Instant::now() + Duration::from_secs(88),
            reply: mpsc::sync_channel(1).0,
        }
    }
    #[cfg(test)]
    pub(crate) fn example_fill() -> (Self, Receiver<Reply>) {
        let (reply, rx) = mpsc::sync_channel(1);
        let mut req = Self::example_save("");
        req.save = None;
        req.reply = reply;
        (req, rx)
    }
    #[cfg(test)]
    pub(crate) fn example_passkey() -> Self {
        Self {
            origin: "https://login.example.org".into(),
            page: None,
            inline: None,
            save: None,
            passkey: Some(crate::passkey::fixture()),
            until: Instant::now() + Duration::from_secs(89),
            reply: mpsc::sync_channel(1).0,
        }
    }
    pub fn finish(&self, credential: Value) -> Result<()> {
        ensure!(
            self.passkey.is_some() && Instant::now() < self.until,
            "通行金鑰請求已逾時"
        );
        let msg = Zeroizing::new(serde_json::to_vec(
            &json!({"origin":self.origin,"credential":credential}),
        )?);
        ensure!(msg.len() <= LIMIT, "回應過大");
        self.reply
            .try_send(msg)
            .map_err(|_| anyhow::anyhow!("瀏覽器請求已取消"))
    }
    pub fn matches(&self, i: &Item) -> bool {
        self.save.is_none()
            && self.passkey.is_none()
            && !i.get("password").is_empty()
            && self.at_origin(i)
    }
    fn at_origin(&self, i: &Item) -> bool {
        let Ok(origin) = Url::parse(&self.origin) else {
            return false;
        };
        i.kind == 1
            && !i.expired
            && !i.deleted
            && !i.archived
            && i.sites
                .iter()
                .any(|(s, mode)| crate::item_fields::matches(s, *mode, &origin, self.page.as_ref()))
    }
    pub fn targets<'a>(&'a self, vault: &'a Vault) -> impl Iterator<Item = &'a Item> {
        vault.items.iter().filter(|i| {
            self.at_origin(i)
                && self.save.as_ref().is_some_and(|s| {
                    if s.username.is_empty() {
                        s.change && !i.get("password").is_empty()
                    } else {
                        i.get("username") == s.username
                    }
                })
        })
    }
    pub fn needs_prompt(&self, v: &Vault) -> bool {
        let Some(s) = &self.save else { return true };
        if s.username.is_empty() {
            return self
                .targets(v)
                .any(|i| i.editable() && i.get("password") != s.password);
        }
        !self.targets(v).any(|i| i.get("password") == s.password)
    }
    pub fn prepare_save(&self, v: &Vault, target: Option<Uuid>) -> Result<Item> {
        let s = self.save.as_ref().context("沒有待儲存的密碼")?;
        s.validate()?;
        ensure!(
            self.passkey.is_none() && Instant::now() < self.until && self.needs_prompt(v),
            "請求已失效"
        );
        let mut i = if let Some(id) = target {
            self.targets(v)
                .find(|i| i.id == id && i.editable())
                .context("不能更新這個項目")?
                .clone()
        } else {
            ensure!(
                !s.username.is_empty() && self.targets(v).next().is_none(),
                "請選擇要更新的帳號"
            );
            let mut i = Item::new();
            i.name = Url::parse(&self.origin)?
                .host_str()
                .context("網站無效")?
                .to_owned();
            i.data.insert("uri", self.origin.clone());
            i.data.insert("username", s.username.clone());
            i
        };
        i.data.insert("password", s.password.clone());
        Ok(i)
    }
    pub fn approve(&self, i: &Item) -> Result<()> {
        ensure!(self.until > Instant::now() && self.matches(i), "請求已失效");
        #[derive(serde::Serialize)]
        struct Fill<'a> {
            origin: &'a str,
            username: &'a str,
            password: &'a str,
        }
        let msg = Zeroizing::new(serde_json::to_vec(&Fill {
            origin: &self.origin,
            username: i.get("username"),
            password: i.get("password"),
        })?);
        ensure!(msg.len() <= LIMIT, "登入資料過長");
        self.reply
            .try_send(msg)
            .map_err(|_| anyhow::anyhow!("瀏覽器已取消請求"))
    }
}
fn manifest() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("找不到本機資料夾")?)
            .join("Cwarden")
            .join(format!("{HOST}.json")),
    )
}
fn config() -> Result<Value> {
    Ok(
        json!({"name":HOST,"description":"Bloodwarden for Windows","type":"stdio","path":std::env::current_exe()?,"allowed_origins":[EXT]}),
    )
}
fn reg(browser: &str) -> String {
    format!(r"{browser}\NativeMessagingHosts\{HOST}")
}
fn registered(browser: &str, path: &std::path::Path) -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(reg(browser))
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|v| PathBuf::from(v) == path)
}
fn matches_config(mut actual: Value) -> Result<bool> {
    let expected = config()?;
    if actual == expected {
        return Ok(true);
    }
    // Windows preserves the caller's spelling in current_exe(). Only accept
    // case variants resolving to the same file, with all other fields intact.
    let Some((path, exe)) = actual["path"].as_str().zip(expected["path"].as_str()) else {
        return Ok(false);
    };
    if !path.eq_ignore_ascii_case(exe)
        || PathBuf::from(path).canonicalize()? != PathBuf::from(exe).canonicalize()?
    {
        return Ok(false);
    }
    actual["path"] = expected["path"].clone();
    Ok(actual == expected)
}
#[test]
fn native_manifest_case() -> Result<()> {
    let mut value = config()?;
    value["path"] = json!(
        std::env::current_exe()?
            .to_string_lossy()
            .to_ascii_uppercase()
    );
    assert!(matches_config(value.clone())?);
    value["allowed_origins"] = json!([]);
    assert!(!matches_config(value)?);
    let mut other = config()?;
    other["path"] = json!("other.exe");
    assert!(!matches_config(other)?);
    Ok(())
}
fn installed() -> Result<bool> {
    let path = manifest()?;
    Ok(BROWSERS.iter().any(|b| registered(b, &path))
        && matches_config(serde_json::from_slice(&fs::read(path)?)?)?)
}
pub fn configure(enable: bool) -> Result<()> {
    let path = manifest()?;
    let root = RegKey::predef(HKEY_CURRENT_USER);
    if enable {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, serde_json::to_vec(&config()?)?)?;
        for b in BROWSERS {
            let (k, _) = root.create_subkey(reg(b))?;
            k.set_value("", &path.to_string_lossy().as_ref())?;
        }
    } else if installed()? {
        for b in BROWSERS {
            if registered(b, &path) {
                root.delete_subkey(reg(b))?;
            }
        }
        fs::remove_file(path)?;
    }
    Ok(())
}
fn frame(input: &mut impl Read, max: usize) -> Result<Reply> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    ensure!(n > 0 && n <= max, "invalid message length");
    let mut data = Zeroizing::new(vec![0; n]);
    input.read_exact(&mut data)?;
    Ok(data)
}
fn send(output: &mut impl Write, data: &[u8]) -> Result<()> {
    output.write_all(&u32::try_from(data.len())?.to_le_bytes())?;
    output.write_all(data)?;
    output.flush()?;
    Ok(())
}
pub(crate) fn process_path(pid: u32) -> Result<PathBuf> {
    let p = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    ensure!(!p.is_null(), "unknown peer");
    let p = unsafe { OwnedHandle::from_raw_handle(p) };
    let mut buf = [0u16; 32768];
    let mut n = buf.len() as u32;
    ensure!(
        unsafe { QueryFullProcessImageNameW(p.as_raw_handle(), 0, buf.as_mut_ptr(), &mut n) } != 0,
        "unknown executable"
    );
    Ok(PathBuf::from(String::from_utf16(&buf[..n as usize])?))
}
fn process_tree() -> Result<std::collections::HashMap<u32, u32>> {
    let h = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    ensure!(h != INVALID_HANDLE_VALUE, "snapshot");
    let h = unsafe { OwnedHandle::from_raw_handle(h) };
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of_val(&entry) as u32;
    let mut ok = unsafe { Process32FirstW(h.as_raw_handle(), &mut entry) };
    let mut tree = std::collections::HashMap::new();
    while ok != 0 {
        tree.insert(entry.th32ProcessID, entry.th32ParentProcessID);
        ok = unsafe { Process32NextW(h.as_raw_handle(), &mut entry) };
    }
    Ok(tree)
}
pub mod terminal;
fn browser_parent() -> Result<()> {
    let tree = process_tree()?;
    let mut pid = std::process::id();
    for _ in 0..2 {
        pid = *tree.get(&pid).context("no parent")?;
        let name = process_path(pid)?.to_string_lossy().to_ascii_lowercase();
        if name == r"c:\windows\system32\cmd.exe" {
            continue;
        }
        for base in [r"c:\program files", r"c:\program files (x86)"] {
            if name == format!(r"{base}\google\chrome\application\chrome.exe")
                || name == format!(r"{base}\microsoft\edge\application\msedge.exe")
            {
                return Ok(());
            }
        }
        break;
    }
    bail!("unrecognized browser")
}
fn check_peer(file: &File, server: bool) -> Result<()> {
    let mut pid = 0;
    let ok = unsafe {
        if server {
            GetNamedPipeClientProcessId(file.as_raw_handle(), &mut pid)
        } else {
            GetNamedPipeServerProcessId(file.as_raw_handle(), &mut pid)
        }
    };
    ensure!(
        ok != 0 && process_path(pid)?.canonicalize()? == std::env::current_exe()?.canonicalize()?,
        "invalid peer"
    );
    Ok(())
}
fn forward() -> Result<Reply> {
    browser_parent()?;
    ensure!(installed()?, "disabled");
    let request = frame(&mut io::stdin().lock(), LIMIT)?;
    let mut pipe = File::options()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT)
        .open(PIPE)?;
    check_peer(&pipe, false)?;
    send(&mut pipe, &request)?;
    frame(&mut pipe, LIMIT)
}
pub fn native(arg: &str) {
    let reply = if arg == EXT { forward().ok() } else { None };
    let _ = send(
        &mut io::stdout().lock(),
        reply.as_ref().map_or(&b"{}"[..], |v| v.as_slice()),
    );
}
pub(crate) fn pipe(name: &str) -> Result<File> {
    let wide = name.encode_utf16().chain([0]).collect::<Vec<_>>();
    let h = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            LIMIT as u32,
            4096,
            0,
            std::ptr::null(),
        )
    };
    ensure!(
        h != INVALID_HANDLE_VALUE,
        "瀏覽器連線無法啟動，請檢查是否已開啟其他 Bloodwarden 視窗"
    );
    Ok(unsafe { File::from_raw_handle(h) })
}
fn handle(
    file: &mut File,
    tx: &mpsc::Sender<Request>,
    wake: &crate::blood::Waker,
) -> Result<Reply> {
    check_peer(file, true)?;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        origin: String,
        page: Option<String>,
        inline: Option<Inline>,
        save: Option<Save>,
        passkey: Option<crate::passkey::Ceremony>,
    }
    let Input {
        inline,
        page,
        origin,
        passkey,
        save,
    } = serde_json::from_slice(&frame(file, LIMIT)?)?;
    let url = Url::parse(&origin)?;
    ensure!(
        url.scheme() == "https"
            && url.origin().ascii_serialization() == origin
            && origin.len() <= 128,
        "invalid origin"
    );
    let page = page
        .map(|s| -> Result<Url> {
            ensure!(s.len() <= 8192, "invalid page");
            let u = Url::parse(&s)?;
            ensure!(
                u.scheme() == "https"
                    && u.origin() == url.origin()
                    && u.username().is_empty()
                    && u.password().is_none(),
                "invalid page"
            );
            Ok(u)
        })
        .transpose()?;
    let (reply, rx) = mpsc::sync_channel(1);
    if let Some(s) = &save {
        ensure!(passkey.is_none(), "conflicting requests");
        s.validate()?;
    }
    if let Some(p) = &passkey {
        p.validate(&origin)?;
    }
    if inline.is_some() {
        ensure!(passkey.is_none() && save.is_none(), "conflicting requests");
    }
    let duration = Duration::from_secs(if inline.is_some() {
        6
    } else if passkey.is_some() || save.is_some() {
        90
    } else {
        30
    });
    tx.send(Request {
        inline,
        page,
        origin,
        passkey,
        save,
        reply,
        until: Instant::now() + duration,
    })
    .map_err(|_| anyhow::anyhow!("closed"))?;
    wake.wake();
    Ok(rx.recv_timeout(duration)?)
}

#[derive(Default)]
pub struct Bridge {
    picker: Picker,
    pub enabled: bool,
    started: bool,
    rx: Option<Receiver<Request>>,
    pub request: Option<Request>,
}
impl Bridge {
    pub fn saving(&self) -> bool {
        self.request.as_ref().is_some_and(|r| r.save.is_some())
    }
    pub fn clear_picker(&mut self) {
        self.picker = Picker::default();
    }
    pub fn start(&mut self, wake: crate::blood::Waker) -> Result<()> {
        self.started = true;
        self.enabled = installed().unwrap_or(false);
        if !self.enabled || self.rx.is_some() {
            return Ok(());
        }
        let mut file = pipe(PIPE)?;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            loop {
                let h = file.as_raw_handle();
                if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0
                    && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
                {
                    break;
                }
                if let Ok(data) = handle(&mut file, &tx, &wake)
                    && send(&mut file, &data).is_ok()
                {
                    // DisconnectNamedPipe discards any unread response bytes.
                    unsafe { FlushFileBuffers(h) };
                }
                unsafe { DisconnectNamedPipe(h) };
            }
        });
        Ok(())
    }
    pub fn update(
        &mut self,
        app: &mut crate::blood::AppControl<'_>,
        accept: bool,
        vault: Option<&Arc<Vault>>,
        writable: bool,
        tray_open: bool,
    ) -> Result<Option<Request>> {
        if !self.started {
            self.start(app.waker())?;
        }
        if let Some(rx) = &self.rx
            && let Ok(r) = rx.try_recv()
            && self.enabled
            && r.until > Instant::now()
            && installed().unwrap_or(false)
        {
            let ready = accept && self.request.is_none() && (!tray_open || r.save.is_some());
            if r.inline.is_some() {
                // Listing and redeeming a choice must never raise the desktop window.
                self.picker.answer(&r, vault, ready)?;
                return Ok(None);
            }
            if !ready
                || (r.save.is_some() && !writable)
                || !vault.is_some_and(|v| r.needs_prompt(v))
            {
                return Ok(None);
            }
            if r.save.is_none() && r.passkey.is_none() {
                return Ok(Some(r));
            }
            // A save is now held only by the desktop and survives a page navigation.
            // Acknowledge receipt, never send a password in response to a save.
            if r.save.is_some() {
                let _ = r
                    .reply
                    .try_send(Zeroizing::new(br#"{"pending":true}"#.to_vec()));
            }
            let show = r.save.is_none();
            self.request = Some(r);
            if show {
                app.show_window(crate::blood::Window::MAIN);
                app.focus_window(crate::blood::Window::MAIN);
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_key_request() {
        let (tx, rx) = mpsc::sync_channel(1);
        let req = Request {
            origin: "https://example.org".into(),
            page: None,
            inline: None,
            save: None,
            passkey: Some(crate::passkey::fixture()),
            until: Instant::now(),
            reply: tx,
        };
        assert!(req.finish(json!({"id":"expired"})).is_err());
        drop(req);
        assert!(rx.recv().is_err());
    }
    #[test]
    fn origins() {
        let req = Request {
            origin: "https://example.org".into(),
            page: None,
            inline: None,
            save: None,
            passkey: None,
            until: Instant::now() + Duration::from_secs(5),
            reply: mpsc::sync_channel(1).0,
        };
        let mut i = Item::new();
        i.data.insert("password", "fixture".into());
        for s in [
            "http://example.org",
            "https://other.example.org",
            "https://example.org.evil.test",
            "https://example.org:8443",
            "https://user@example.org",
        ] {
            i.sites = vec![(s.into(), None)];
            assert!(!req.matches(&i));
        }
        i.sites = vec![("https://example.org/login".into(), Some(5))];
        assert!(!req.matches(&i));
        i.sites[0].1 = None;
        assert!(req.matches(&i));
        i.deleted = true;
        assert!(!req.matches(&i));
        assert!(frame(&mut &[255u8; 4][..], 4096).is_err());
        assert!(browser_parent().is_err());
    }
    #[test]
    fn save_update_and_reject_wrong_targets() -> Result<()> {
        let mut req = Request {
            origin: "https://login.example.org".into(),
            page: None,
            inline: None,
            save: Some(Save {
                username: "alice".into(),
                password: "new-password".into(),
                change: false,
            }),
            passkey: None,
            reply: mpsc::sync_channel(1).0,
            until: Instant::now() + Duration::from_secs(90),
        };
        let mut v = Vault::default();
        let mut item = req.prepare_save(&v, None)?;
        assert_eq!(item.get("uri"), req.origin);
        assert_eq!(item.get("username"), "alice");
        let id = Uuid::new_v4();
        item.id = id;
        item.sites.push((req.origin.clone(), None));
        assert!(!req.matches(&item));
        assert!(req.approve(&item).is_err());
        v.items.push(item);
        assert!(!req.needs_prompt(&v));
        req.save.as_mut().unwrap().password = "changed".into();
        assert!(req.needs_prompt(&v));
        assert!(req.prepare_save(&v, None).is_err());
        assert!(req.prepare_save(&v, Some(Uuid::new_v4())).is_err());
        let changed = req.prepare_save(&v, Some(id))?;
        assert_eq!(changed.get("password"), "changed");
        assert_eq!(v.items[0].get("password"), "new-password");
        req.save.as_mut().unwrap().username.clear();
        assert!(req.prepare_save(&v, Some(id)).is_err());
        req.save.as_mut().unwrap().change = true;
        assert_eq!(req.prepare_save(&v, Some(id))?.get("username"), "alice");
        v.items[0].archived = true;
        assert!(!req.needs_prompt(&v));
        assert!(req.prepare_save(&v, Some(id)).is_err());
        v.items[0].archived = false;
        req.origin = "https://login.example.org:8181".into();
        assert!(req.prepare_save(&v, Some(id)).is_err());
        Ok(())
    }
    #[test]
    fn pipe_confirmation() -> Result<()> {
        let name = format!(r"\\.\pipe\Bloodwarden.Test.{}", uuid::Uuid::new_v4());
        let mut server = pipe(&name)?;
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || -> Result<()> {
            let h = server.as_raw_handle();
            ensure!(
                unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } != 0
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED,
                "connect"
            );
            let msg = handle(&mut server, &tx, &crate::blood::Waker::new(|| {}))?;
            send(&mut server, &msg)?;
            unsafe { FlushFileBuffers(h) };
            unsafe { DisconnectNamedPipe(h) };
            Ok(())
        });
        let mut client = File::options()
            .read(true)
            .write(true)
            .custom_flags(SECURITY_SQOS_PRESENT)
            .open(name)?;
        check_peer(&client, false)?;
        send(&mut client, br#"{"origin":"https://test.example"}"#)?;
        let req = rx.recv_timeout(Duration::from_secs(2))?;
        let mut i = Item::new();
        i.data.insert("password", "fixture".into());
        assert!(req.approve(&i).is_err());
        i.sites.push(("https://test.example".into(), None));
        req.approve(&i)?;
        std::thread::sleep(Duration::from_millis(30));
        let data = frame(&mut client, LIMIT)?;
        assert_eq!(
            serde_json::from_slice::<Value>(&data)?["password"],
            "fixture"
        );
        worker.join().unwrap()
    }
}
