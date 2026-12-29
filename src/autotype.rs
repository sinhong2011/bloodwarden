//! Foreground capture is initiated only by a registered hotkey. Keep handles and
//! ranking hints in the palette, never credentials or a background typing job.
use crate::{Item, bridge};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
};
use zeroize::Zeroizing;

#[derive(Clone, PartialEq, Eq)]
pub struct Window {
    root: usize,
    pid: u32,
    thread: u32,
    path: PathBuf,
}

fn owner(hwnd: HWND) -> (u32, u32) {
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    (pid, thread)
}

fn class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase()
}

impl Window {
    #[cfg(test)]
    pub fn fixture(root: usize) -> Self {
        Self {
            root,
            pid: 1,
            thread: 1,
            path: "chrome.exe".into(),
        }
    }
    pub fn foreground() -> Option<Self> {
        let hwnd = unsafe { GetForegroundWindow() };
        let (pid, thread) = owner(hwnd);
        if thread == 0 || pid == std::process::id() {
            return None;
        }
        let path = bridge::process_path(pid).ok()?;
        Some(Self {
            root: hwnd as usize,
            pid,
            thread,
            path,
        })
    }
    fn name(&self) -> &str {
        self.path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    }
    pub fn browser(&self) -> bool {
        matches!(
            self.name().to_ascii_lowercase().as_str(),
            "chrome"
                | "msedge"
                | "firefox"
                | "iexplore"
                | "brave"
                | "opera"
                | "vivaldi"
                | "waterfox"
                | "librewolf"
                | "msedgewebview2"
        ) || class(self.root as HWND).starts_with("chrome_widgetwin")
    }
    pub fn shell(&self) -> bool {
        self.name().eq_ignore_ascii_case("explorer")
            && matches!(
                class(self.root as HWND).as_str(),
                "shell_traywnd"
                    | "shell_secondarytraywnd"
                    | "notifyiconoverflowwindow"
                    | "toplevelwindowforoverflowxamlisland"
            )
    }
    fn title(&self) -> String {
        let mut buf = [0u16; 512];
        let len = unsafe { GetWindowTextW(self.root as HWND, buf.as_mut_ptr(), 512) };
        String::from_utf16_lossy(&buf[..len as usize]).to_lowercase()
    }
    // Refuse to steal focus if the user has already switched away from Bloodwarden.
    pub fn restore(&self) -> bool {
        let root = self.root as HWND;
        unsafe {
            if owner(GetForegroundWindow()).0 != std::process::id()
                || owner(root) != (self.pid, self.thread)
                || IsWindowVisible(root) == 0
                || IsIconic(root) != 0
                || bridge::process_path(self.pid).ok().as_ref() != Some(&self.path)
                || SetForegroundWindow(root) == 0
            {
                return false;
            }
            GetForegroundWindow() == root
        }
    }
    fn focus(&self) -> Option<usize> {
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            (GetGUIThreadInfo(self.thread, &mut info) != 0
                && info.hwndActive as usize == self.root
                && !info.hwndFocus.is_null())
            .then_some(info.hwndFocus as usize)
        }
    }
    fn edit(&self, handle: usize) -> Option<bool> {
        let hwnd = handle as HWND;
        let name = class(hwnd);
        if !(name == "edit" || name.starts_with("windowsforms10.edit."))
            || owner(hwnd) != (self.pid, self.thread)
        {
            return None;
        }
        unsafe {
            if GetAncestor(hwnd, GA_ROOT) as usize != self.root
                || IsWindowVisible(hwnd) == 0
                || IsWindowEnabled(hwnd) == 0
            {
                return None;
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            if style & (ES_READONLY | ES_MULTILINE) != 0 {
                return None;
            }
            // EM_GETPASSWORDCHAR also detects a mask set at runtime.
            let mask = message(hwnd, 0x00d2, 0)?;
            Some(mask != 0 || style & ES_PASSWORD != 0)
        }
    }
    fn fields(&self) -> Option<Fields> {
        let focus = self.focus()?;
        if self.edit(focus)? {
            return Some(Fields {
                user: None,
                password: focus,
            });
        }
        let next = unsafe { GetNextDlgTabItem(self.root as HWND, focus as HWND, 0) } as usize;
        (next != focus && self.edit(next)?).then_some(Fields {
            user: Some(focus),
            password: next,
        })
    }
    pub fn native(self, titles: bool) -> Option<Native> {
        if self.browser() {
            return None;
        }
        let fields = self.fields()?;
        let title = titles.then(|| self.title());
        Some(Native {
            window: self,
            fields,
            title,
            at: Instant::now(),
        })
    }
}

// Only system-marshalled messages to a specific control. No global input stream,
// clipboard, key hooks, Enter, or fallback typing into an unverified destination.
fn message(hwnd: HWND, msg: u32, param: isize) -> Option<usize> {
    let mut result = 0;
    (unsafe {
        SendMessageTimeoutW(
            hwnd,
            msg,
            0,
            param,
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            250,
            &mut result,
        )
    } != 0)
        .then_some(result)
}

#[derive(PartialEq, Eq)]
struct Fields {
    user: Option<usize>,
    password: usize,
}

pub struct Native {
    window: Window,
    title: Option<String>,
    at: Instant,
    fields: Fields,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Login,
    Username,
    Password,
}

fn safe(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8192 && !value.chars().any(char::is_control)
}

fn contains(text: &str, word: &str) -> bool {
    let boundary = |c: char| !c.is_alphanumeric() && c != '-' && c != '_';
    !word.is_empty()
        && text.match_indices(word).any(|(at, _)| {
            text[..at].chars().next_back().is_none_or(boundary)
                && text[at + word.len()..].chars().next().is_none_or(boundary)
        })
}

// A title is only a ranking hint. Even a perfect match requires explicit selection.
fn rank(item: &Item, app: &str, title: Option<&str>) -> u32 {
    let name = item.name.trim().to_lowercase();
    let app = app.to_lowercase();
    let mut score = 0;
    if app.chars().count() >= 3 {
        if name == app {
            score = 4
        } else if contains(&name, &app)
            || item.sites.iter().any(|(uri, mode)| {
                *mode != Some(5)
                    && reqwest::Url::parse(uri)
                        .ok()
                        .and_then(|url| url.host_str().map(|host| contains(host, &app)))
                        .unwrap_or(false)
            })
        {
            score = 3
        }
    }
    if let Some(title) = title {
        let rule = item
            .custom
            .iter()
            .find(|(k, _, hidden)| !*hidden && k.eq_ignore_ascii_case("autotype"));
        if let Some((_, value, _)) = rule {
            if value.lines().any(|line| {
                let Some((pattern, _)) = line.split_once("=>") else {
                    return false;
                };
                let pattern = pattern.trim().to_lowercase();
                if (pattern.contains("{name}") && name.is_empty())
                    || (pattern.contains("{username}") && item.get("username").is_empty())
                {
                    return false;
                }
                let pattern = pattern
                    .replace("{name}", &name)
                    .replace("{username}", &item.get("username").to_lowercase());
                !pattern.contains(['{', '}', '*']) && contains(title, &pattern)
            }) {
                score = 5
            }
        } else if name.chars().count() >= 3 && contains(title, &name) {
            score = score.max(2)
        }
    }
    score
}

impl Native {
    pub fn label(&self) -> String {
        self.window.path.display().to_string()
    }
    pub fn password_only(&self) -> bool {
        self.fields.user.is_none()
    }
    pub fn rank(&self, item: &Item) -> u32 {
        rank(item, self.window.name(), self.title.as_deref())
    }
    pub fn expired(&self) -> bool {
        self.at.elapsed() >= Duration::from_secs(30)
    }
    fn valid(&self) -> bool {
        !self.expired()
            && unsafe { GetForegroundWindow() } as usize == self.window.root
            && self.window.fields().as_ref() == Some(&self.fields)
            && self
                .title
                .as_ref()
                .is_none_or(|title| *title == self.window.title())
    }
    fn write(&self, hwnd: usize, value: &str) -> bool {
        let buffer = Zeroizing::new(value.encode_utf16().chain([0]).collect::<Vec<_>>());
        self.valid()
            && message(hwnd as HWND, WM_SETTEXT, buffer.as_ptr() as isize).is_some_and(|r| r != 0)
    }
    pub fn fill(&self, item: &Item, part: Part) -> bool {
        let user = item.get("username");
        let password = item.get("password");
        let username = self.fields.user.filter(|_| part != Part::Password);
        if self.expired()
            || (part == Part::Username && username.is_none())
            || (username.is_some() && !safe(user))
            || (part != Part::Username && !safe(password))
            || !self.window.restore()
        {
            return false;
        }
        // Activation across UI threads completes asynchronously.
        for _ in 0..20 {
            if self.window.focus().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(hwnd) = username
            && !self.write(hwnd, user)
        {
            return false;
        }
        part == Part::Username || self.write(self.fields.password, password)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_names_but_do_not_trust_substrings_or_hidden_rules() {
        let mut item = Item::new();
        item.name = "Work VPN".into();
        assert_eq!(rank(&item, "vpn", None), 3);
        assert_eq!(rank(&item, "vp", None), 0);
        assert_eq!(rank(&item, "client", Some("work vpn-old")), 0);
        assert_eq!(rank(&item, "client", Some("sign in | work vpn")), 2);
        item.sites
            .push(("https://vpn.contoso.example".into(), None));
        assert_eq!(rank(&item, "Contoso", None), 3);
        assert_eq!(rank(&item, "toso", None), 0);
        item.custom
            .push(("AutoType".into(), "@{name} => password".into(), false));
        assert_eq!(rank(&item, "client", Some("sign in @work vpn")), 5);
        item.custom[0].1 = "off".into();
        assert_eq!(rank(&item, "client", Some("work vpn")), 0);
        item.custom[0] = ("autotype".into(), "secret => password".into(), true);
        assert_eq!(rank(&item, "client", Some("secret")), 0);
        for unsafe_value in ["", "first\nsecond", "truncated\0", "a\tb"] {
            assert!(!safe(unsafe_value))
        }
        assert!(safe("用戶😀"));
    }
}
