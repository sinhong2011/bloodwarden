//! Native notification icon and a dedicated Win32 message loop.
use crate::desktop::{Command, Event};
use crate::hotkeys::{self, Combo};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
thread_local! {
    static HOVER:RefCell<Option<(std::time::Instant,crate::autotype::Window)>>=const{RefCell::new(None)};
    static STATE:RefCell<Option<(mpsc::Sender<Event>,crate::blood::Waker,u32)>>=const{RefCell::new(None)};
}
const REBIND: u32 = WM_APP + 2;
type BindingRequest = (usize, Combo);
thread_local! {
    static BINDINGS:RefCell<[Option<(i32,Combo)>;hotkeys::ACTIONS.len()]>=const{RefCell::new([None;hotkeys::ACTIONS.len()])};
    static REQUEST:RefCell<Option<mpsc::Receiver<BindingRequest>>>=const{RefCell::new(None)};
}
// Register on the owner thread. Alternate IDs so a conflict cannot lose the old combination.
fn rebind(hwnd: HWND, index: usize, combo: Combo) -> bool {
    BINDINGS.with_borrow_mut(|bindings| {
        let slot = &mut bindings[index];
        if slot.is_some_and(|(_, old)| old == combo) {
            return true;
        }
        let base = 100 + index as i32 * 2;
        let id = base + i32::from(slot.is_some_and(|(prev, _)| prev == base));
        unsafe {
            if combo.mods != 0
                && RegisterHotKey(hwnd, id, combo.mods | MOD_NOREPEAT, u32::from(combo.key)) == 0
            {
                return false;
            }
            if let Some((prev, _)) = *slot {
                UnregisterHotKey(hwnd, prev);
            }
        }
        *slot = (combo.mods != 0).then_some((id, combo));
        true
    })
}
const CALLBACK: u32 = WM_APP + 1;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn notify(hwnd: HWND, action: u32) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: CALLBACK,
        ..Default::default()
    };
    let tip = wide("Bloodwarden");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    // Request the system tray size directly to avoid a second resample by Explorer.
    unsafe {
        data.hIcon = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        if data.hIcon.is_null() {
            data.hIcon = LoadIconW(null_mut(), IDI_SHIELD);
        }
        Shell_NotifyIconW(action, &data) != 0
    }
}
fn dispatch(cmd: Command) {
    STATE.with_borrow(|s| {
        if let Some((tx, wake, _)) = s {
            let _ = tx.send(Event(cmd, None));
            wake.wake();
        }
    });
}
fn menu_commands() -> [(&'static str, Command); 7] {
    [
        ("顯示 Bloodwarden", Command::Show),
        ("命令面板", Command::Palette),
        ("立即同步", Command::Sync),
        ("鎖定所有保險庫", Command::Lock),
        ("複製新密碼", Command::Generate),
        ("隱藏到系統匣", Command::Hide),
        ("結束 Bloodwarden", Command::Quit),
    ]
}

fn menu(hwnd: HWND) {
    let labels = menu_commands();
    // Sample once. A concurrent preference change must not mix two locales.
    let language = crate::lang::current();
    // Popup and owner are both created on this thread and live through TrackPopupMenu.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (i, (label, _)) in labels.iter().enumerate() {
            if i == 6 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let mut title = language.translate(label).to_owned();
            if let Some(index) = hotkeys::ACTIONS.iter().position(|t| t == label)
                && let Some((_, combo)) = BINDINGS.with_borrow(|b| b[index])
            {
                title.push('\t');
                title.push_str(&combo.label());
            }
            AppendMenuW(menu, MF_STRING, i + 1, wide(&title).as_ptr());
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if id > 0
            && let Some((_, cmd)) = labels.get(id as usize - 1)
        {
            dispatch(cmd.clone());
        }
    }
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        REBIND => REQUEST.with_borrow(|rx| {
            let Some((index, combo)) = rx.as_ref().and_then(|r| r.try_recv().ok()) else {
                return 0;
            };
            isize::from(rebind(hwnd, index, combo))
        }),
        WM_HOTKEY => {
            if let Some(idx) = BINDINGS.with_borrow(|b| {
                b.iter()
                    .position(|x| x.is_some_and(|(id, _)| id as usize == w))
            }) {
                dispatch(hotkeys::action(idx));
            }
            0
        }
        CALLBACK => {
            match l as u32 {
                WM_MOUSEMOVE | WM_LBUTTONDOWN => HOVER.with_borrow_mut(|last| {
                    if last
                        .as_ref()
                        .is_none_or(|(at, _)| at.elapsed().as_millis() > 200)
                        && let Some(w) =
                            crate::autotype::Window::foreground().filter(|w| w.browser())
                    {
                        *last = Some((std::time::Instant::now(), w));
                    }
                }),
                WM_LBUTTONUP => {
                    let previous = HOVER.take();
                    let window = match crate::autotype::Window::foreground() {
                        Some(w) if w.browser() => Some(w),
                        Some(w) if !w.shell() => None,
                        _ => previous
                            .filter(|(at, _)| at.elapsed().as_secs() < 2)
                            .map(|(_, w)| w),
                    };
                    let mut pt = POINT::default();
                    unsafe {
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                    }
                    dispatch(Command::TrayPanel(pt.x, pt.y, window));
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST if w == PBT_APMSUSPEND as usize => {
            dispatch(Command::Sleep);
            1
        }
        WM_DESTROY => {
            BINDINGS.with_borrow(|b| {
                for (id, _) in b.iter().flatten() {
                    unsafe {
                        UnregisterHotKey(hwnd, *id);
                    }
                }
            });
            notify(hwnd, NIM_DELETE);
            unsafe { PostQuitMessage(0) };
            0
        }
        _ if STATE.with_borrow(|s| s.as_ref().is_some_and(|(_, _, m)| msg != 0 && msg == *m)) => {
            notify(hwnd, NIM_ADD);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}
pub struct Tray(usize, mpsc::Sender<BindingRequest>);
impl Tray {
    pub fn anchor(&self) -> (i32, i32) {
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.0 as HWND,
            uID: 1,
            ..Default::default()
        };
        let mut r = RECT::default();
        // Explorer may hide the icon in overflow. Fall back to the primary work area.
        unsafe {
            if Shell_NotifyIconGetRect(&icon, &mut r) >= 0 && r.right > r.left {
                ((r.left + r.right) / 2, r.top)
            } else {
                (
                    GetSystemMetrics(SM_CXSCREEN) - 1,
                    GetSystemMetrics(SM_CYSCREEN) - 1,
                )
            }
        }
    }
    pub fn bind(&self, index: usize, combo: Combo) -> bool {
        if index >= hotkeys::ACTIONS.len() || self.1.send((index, combo)).is_err() {
            return false;
        }
        unsafe { SendMessageW(self.0 as HWND, REBIND, 0, 0) != 0 }
    }
    pub fn start(tx: mpsc::Sender<Event>, wake: crate::blood::Waker) -> Option<Self> {
        let (send, requests) = mpsc::channel();
        let (ready, rx) = mpsc::sync_channel(1);
        // The hidden owner receives Explorer's TaskbarCreated broadcast on restart.
        std::thread::spawn(move || unsafe {
            let class = wide("Bloodwarden.Tray");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return;
            }
            let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            REQUEST.set(Some(requests));
            STATE.set(Some((tx, wake, taskbar)));
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }
            if !notify(hwnd, NIM_ADD) || ready.send(hwnd as usize).is_err() {
                DestroyWindow(hwnd);
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .ok()
            .map(|h| Self(h, send))
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        let hwnd = self.0 as HWND;
        notify(hwnd, NIM_DELETE);
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

#[cfg(test)]
#[test]
fn i18n_tray_commands_keep_their_ids_and_shortcut_keys() {
    use crate::lang::Language;
    let commands = menu_commands();
    let titles = |lang: Language| commands.each_ref().map(|(key, _)| lang.translate(key));
    assert_eq!(
        titles(Language::Hant),
        [
            "顯示 Bloodwarden",
            "命令面板",
            "立即同步",
            "鎖定所有保險庫",
            "複製新密碼",
            "隱藏到系統匣",
            "結束 Bloodwarden"
        ]
    );
    assert_eq!(
        titles(Language::Hans),
        [
            "显示 Bloodwarden",
            "命令面板",
            "立即同步",
            "锁定所有密码库",
            "复制新密码",
            "隐藏到系统托盘",
            "退出 Bloodwarden"
        ]
    );
    assert_eq!(
        titles(Language::English),
        [
            "Show Bloodwarden",
            "Command palette",
            "Sync now",
            "Lock all vaults",
            "Copy a new password",
            "Hide to tray",
            "Quit Bloodwarden"
        ]
    );
    assert!(matches!(commands[3].1, Command::Lock));
    assert!(matches!(commands[6].1, Command::Quit));
    assert!(hotkeys::ACTIONS.contains(&commands[1].0));
}
