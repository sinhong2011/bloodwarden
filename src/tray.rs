//! Native notification icon and a dedicated Win32 message loop.
use crate::desktop::{Command, Event};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
thread_local! {
    static STATE:RefCell<Option<(mpsc::Sender<Event>,cpui::Waker,u32)>>=const{RefCell::new(None)};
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
    let tip = wide("Cwarden");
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
fn menu(hwnd: HWND) {
    use crate::lang::tr;
    let labels = [
        ("顯示 Cwarden", Command::Show),
        ("命令面板", Command::Palette),
        ("立即同步", Command::Sync),
        ("鎖定所有保險庫", Command::Lock),
        ("隱藏到系統匣", Command::Hide),
        ("結束 Cwarden", Command::Quit),
    ];
    // Popup and owner are both created on this thread and live through TrackPopupMenu.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (i, (label, _)) in labels.iter().enumerate() {
            if i == 5 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, i + 1, wide(tr(label)).as_ptr());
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
        CALLBACK => {
            match l as u32 {
                WM_LBUTTONUP => dispatch(Command::Show),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            }
            0
        }
        WM_DESTROY => {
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
pub struct Tray(usize);
impl Tray {
    pub fn start(tx: mpsc::Sender<Event>, wake: cpui::Waker) -> Option<Self> {
        let (ready, rx) = mpsc::sync_channel(1);
        // The hidden owner receives Explorer's TaskbarCreated broadcast on restart.
        std::thread::spawn(move || unsafe {
            let class = wide("Cwarden.Tray");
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
            .map(Self)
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
