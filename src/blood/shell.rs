//! Windows integration for the Blood host. The subclass observes only this UI
//! thread's Blood window. It never calls into the app during Win32 dispatch.
use super::Rect;
use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    num::NonZeroIsize,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows::{
    Win32::{
        Foundation::HWND as Owner,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT,
            FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
            FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
            FileSaveDialog, IFileDialog, IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, Interface, PCWSTR, Result},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::DwmExtendFrameIntoClientArea,
        Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
            MONITORINFO, MonitorFromWindow, ScreenToClient,
        },
    },
    System::Threading::GetCurrentThreadId,
    UI::{
        Controls::MARGINS,
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Shell::{
            DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP,
            RemoveWindowSubclass, SetWindowSubclass,
        },
        WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy)]
pub struct Monitor {
    pub bounds: Rect,
    pub work_area: Rect,
}

fn scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

fn monitor_info(monitor: HMONITOR, scale: f32) -> Option<Monitor> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let logical = |r: RECT| Rect {
        x: r.left as f32 / scale,
        y: r.top as f32 / scale,
        w: (r.right - r.left) as f32 / scale,
        h: (r.bottom - r.top) as f32 / scale,
    };
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then(|| Monitor {
        bounds: logical(info.rcMonitor),
        work_area: logical(info.rcWork),
    })
}

// The minimum requested by the view can exceed the work area on a laptop
// at high DPI. Keep both the resize grip and the bottom actions accessible.
fn fit_size(size: (i32, i32), scale: f32, work: Option<Rect>) -> (i32, i32) {
    let pixels = |n: i32| (n as f32 * scale).round() as i32;
    let (w, h) = (pixels(size.0), pixels(size.1));
    match work {
        Some(r) if r.w > 0. && r.h > 0. => (w.min(r.w as i32), h.min(r.h as i32)),
        _ => (w, h),
    }
}

fn window_size_px(hwnd: HWND, size: (i32, i32)) -> (i32, i32) {
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    fit_size(
        size,
        scale(hwnd),
        monitor_info(monitor, 1.).map(|m| m.work_area),
    )
}

type FileDrop = ((f32, f32), Vec<PathBuf>);

fn dropped_files(hwnd: HWND, handle: HDROP) -> Option<FileDrop> {
    let mut at = POINT::default();
    let mut files = Vec::new();
    // SAFETY: WM_DROPFILES gives us ownership. Use the API's lengths so a
    // non-ASCII or long file name survives the round trip unchanged.
    unsafe {
        if DragQueryPoint(handle, &mut at) != 0 {
            let count = DragQueryFileW(handle, u32::MAX, null_mut(), 0);
            for i in 0..count {
                let len = DragQueryFileW(handle, i, null_mut(), 0);
                if len == 0 || len > 32767 {
                    continue;
                }
                let mut path = vec![0u16; len as usize + 1];
                if DragQueryFileW(handle, i, path.as_mut_ptr(), len + 1) == len {
                    files.push(OsString::from_wide(&path[..len as usize]).into());
                }
            }
        }
        DragFinish(handle);
    }
    let scale = scale(hwnd);
    (!files.is_empty()).then_some(((at.x as f32 / scale, at.y as f32 / scale), files))
}

#[derive(Default)]
struct Messages {
    close: bool,
    dropped: Option<FileDrop>,
    min_size: (i32, i32),
    drags: Vec<Rect>,
    controls: Vec<Rect>,
    dark: Option<bool>,
    reduced_motion: Option<bool>,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static MESSAGES: RefCell<Messages> = RefCell::default();
}

fn edge(x: i32, y: i32, width: i32, height: i32, border: i32) -> u32 {
    match (
        x < border,
        x >= width - border,
        y < border,
        y >= height - border,
    ) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => HTCLIENT,
    }
}

fn hit_test(hwnd: HWND, lp: LPARAM) -> LRESULT {
    // WM_NCHITTEST uses signed screen coordinates, including monitors to
    // the left of the primary display. Convert to Blood client points.
    let mut p = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    let mut rect = RECT::default();
    let scale = scale(hwnd);
    unsafe {
        if ScreenToClient(hwnd, &mut p) == 0
            || GetClientRect(hwnd, &mut rect) == 0
            || p.x < 0
            || p.y < 0
            || p.x >= rect.right
            || p.y >= rect.bottom
        {
            return HTNOWHERE as _;
        }
        if IsZoomed(hwnd) == 0 && (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0) {
            let part = edge(
                p.x,
                p.y,
                rect.right,
                rect.bottom,
                (5. * scale).round() as i32,
            );
            if part != HTCLIENT {
                return part as _;
            }
        }
    }
    let over = |r: &Rect| r.contains(p.x as f32 / scale, p.y as f32 / scale);
    let caption =
        MESSAGES.with_borrow(|m| m.drags.iter().any(over) && !m.controls.iter().any(over));
    if caption {
        HTCAPTION as _
    } else {
        HTCLIENT as _
    }
}

const SUBCLASS: usize = 1;
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // The state here is independent of the Rust frame. Do not hold a borrow
    // across calls to Win32, which can reenter this subclass synchronously.
    unsafe {
        match msg {
            WM_CLOSE => {
                MESSAGES.with_borrow_mut(|m| m.close = true);
                return 0;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(window_proc), SUBCLASS);
                WINDOW.set(null_mut());
                MESSAGES.replace(Messages::default());
            }
            WM_DROPFILES => {
                let dropped = dropped_files(hwnd, wp as HDROP);
                MESSAGES.with_borrow_mut(|m| m.dropped = dropped);
                return 0;
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => MESSAGES.with_borrow_mut(|m| {
                m.dark = None;
                m.reduced_motion = None;
            }),
            WM_NCHITTEST => return hit_test(hwnd, lp),
            WM_GETMINMAXINFO if lp != 0 => {
                let result = DefSubclassProc(hwnd, msg, wp, lp);
                let size = MESSAGES.with_borrow(|m| m.min_size);
                let (w, h) = window_size_px(hwnd, size);
                let info = &mut *(lp as *mut MINMAXINFO);
                if w > 0 {
                    info.ptMinTrackSize.x = w;
                }
                if h > 0 {
                    info.ptMinTrackSize.y = h;
                }
                return result;
            }
            WM_NCCALCSIZE if lp != 0 => {
                // Keep WS_CAPTION and WS_THICKFRAME for Windows snap and
                // maximize. Blood draws the entire client including chrome.
                if IsZoomed(hwnd) != 0
                    && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0
                {
                    // Both NCCALCSIZE_PARAMS and RECT start with the new bounds.
                    let r = &mut *(lp as *mut RECT);
                    let dpi = GetDpiForWindow(hwnd);
                    let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let x = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad;
                    let y = GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad;
                    r.left += x;
                    r.right -= x;
                    r.top += y;
                    r.bottom -= y;
                }
                return 0;
            }
            WM_NCPAINT => return 0,
            WM_NCACTIVATE => return DefSubclassProc(hwnd, msg, wp, -1),
            WM_SETTEXT | WM_SETICON => {
                // Match Blood's custom frame: DefWindowProc can repaint the
                // system caption over our title bar even without WM_NCPAINT.
                let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                if style & WS_VISIBLE != 0 {
                    SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_VISIBLE) as i32);
                    let result = DefSubclassProc(hwnd, msg, wp, lp);
                    if WINDOW.get() == hwnd {
                        let current = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                        SetWindowLongW(hwnd, GWL_STYLE, (current | WS_VISIBLE) as i32);
                    }
                    return result;
                }
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

#[derive(Default)]
pub struct Shell {
    dialog: Option<(u64, Receiver<Vec<PathBuf>>)>,
    title: RefCell<String>,
}

impl Shell {
    pub fn attach(&mut self) {
        if !WINDOW.get().is_null() {
            return;
        }
        unsafe extern "system" fn find(hwnd: HWND, _: LPARAM) -> i32 {
            let mut class = [0u16; 64];
            let count = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
            if class[..count as usize]
                .iter()
                .copied()
                .eq("BloodUiWindowClass".encode_utf16())
                && unsafe { SetWindowSubclass(hwnd, Some(window_proc), SUBCLASS, 0) } != 0
            {
                WINDOW.set(hwnd);
                return 0;
            }
            1
        }
        // Restrict discovery to the Blood UI thread. The tray has its own
        // thread and must continue receiving its own close and hotkey events.
        unsafe {
            EnumThreadWindows(GetCurrentThreadId(), Some(find), 0);
            let hwnd = WINDOW.get();
            if hwnd.is_null() {
                return;
            }
            self.dialog = None;
            self.title.get_mut().clear();
            DragAcceptFiles(hwnd, 1);
            let margins = MARGINS {
                cyBottomHeight: 1,
                ..Default::default()
            };
            DwmExtendFrameIntoClientArea(hwnd, &margins);
            // Preserve the requested client size while removing the caption.
            let mut client = RECT::default();
            if GetClientRect(hwnd, &mut client) != 0 && IsIconic(hwnd) == 0 {
                let keep_size = if IsZoomed(hwnd) != 0 { SWP_NOSIZE } else { 0 };
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    0,
                    0,
                    client.right,
                    client.bottom,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | keep_size,
                );
            }
        }
    }
    pub fn hwnd(&self) -> Option<NonZeroIsize> {
        NonZeroIsize::new(WINDOW.get() as isize)
    }
    pub fn take_close(&self) -> bool {
        MESSAGES.with_borrow_mut(|m| std::mem::take(&mut m.close))
    }
    pub fn take_drop(&self) -> Option<FileDrop> {
        MESSAGES.with_borrow_mut(|m| m.dropped.take())
    }
    pub fn reduced_motion(&self) -> bool {
        if let Some(value) = MESSAGES.with_borrow(|m| m.reduced_motion) {
            return value;
        }
        let mut enabled = 1i32;
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one Win32 BOOL.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
        };
        let reduced = ok != 0 && enabled == 0;
        MESSAGES.with_borrow_mut(|m| m.reduced_motion = Some(reduced));
        reduced
    }
    pub fn dark(&self) -> bool {
        if let Some(value) = MESSAGES.with_borrow(|m| m.dark) {
            return value;
        }
        let dark = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
            .is_ok_and(|v| v == 0);
        MESSAGES.with_borrow_mut(|m| m.dark = Some(dark));
        dark
    }
    pub fn scale(&self) -> f32 {
        scale(WINDOW.get())
    }
    pub fn monitors() -> Vec<Monitor> {
        unsafe extern "system" fn add(mon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
            // EnumDisplayMonitors calls this synchronously for each monitor.
            if let Some(monitor) = monitor_info(mon, scale(WINDOW.get())) {
                unsafe { &mut *(data as *mut Vec<Monitor>) }.push(monitor);
            }
            1
        }
        let mut monitors = Vec::new();
        let data = &mut monitors as *mut Vec<Monitor> as LPARAM;
        unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), data) };
        monitors
    }
    pub fn monitor(&self) -> Option<Monitor> {
        let hwnd = self.hwnd()?.get() as HWND;
        monitor_info(
            unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) },
            self.scale(),
        )
    }
    pub fn show(&self) {
        let Some(window) = self.hwnd() else { return };
        let hwnd = window.get() as HWND;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else if !self.visible() {
                ShowWindow(hwnd, SW_SHOW);
            }
        }
    }
    pub fn hide(&self) {
        unsafe { ShowWindow(WINDOW.get(), SW_HIDE) };
    }
    pub fn focus(&self) {
        self.show();
        if let Some(hwnd) = self.hwnd() {
            unsafe { SetForegroundWindow(hwnd.get() as HWND) };
        }
    }
    pub fn focused(&self) -> bool {
        let hwnd = WINDOW.get();
        self.visible() && unsafe { IsIconic(hwnd) == 0 && GetForegroundWindow() == hwnd }
    }
    pub fn visible(&self) -> bool {
        !WINDOW.get().is_null() && unsafe { IsWindowVisible(WINDOW.get()) != 0 }
    }
    pub fn minimize(&self) {
        unsafe { ShowWindow(WINDOW.get(), SW_MINIMIZE) };
    }
    pub fn restore_for_switch(&self) {
        // SetWindowPos on a minimized window changes its icon geometry.
        // Restore before measuring the main view and resizing it for a panel.
        // The new view will request activation once its frame is configured.
        let Some(window) = self.hwnd() else { return };
        let hwnd = window.get() as HWND;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
    pub fn maximized(&self) -> bool {
        unsafe { IsZoomed(WINDOW.get()) != 0 }
    }
    pub fn maximize(&self, max: bool) {
        unsafe { ShowWindow(WINDOW.get(), if max { SW_MAXIMIZE } else { SW_RESTORE }) };
    }
    pub fn set_title(&self, title: &str) {
        if self.title.borrow().as_str() == title || self.hwnd().is_none() {
            return;
        }
        let wide = HSTRING::from(title);
        if unsafe { SetWindowTextW(WINDOW.get(), wide.as_ptr()) } != 0 {
            self.title.replace(title.to_owned());
        }
    }
    pub fn set_drag_regions(&self, drags: &[Rect], controls: &[Rect]) {
        MESSAGES.with_borrow_mut(|m| {
            m.drags.clear();
            m.drags.extend_from_slice(drags);
            m.controls.clear();
            m.controls.extend_from_slice(controls);
        });
    }
    pub fn set_min_size(&self, w: i32, h: i32) {
        MESSAGES.with_borrow_mut(|m| m.min_size = (w, h));
    }
    pub fn set_panel(&self, panel: bool) {
        let Some(window) = self.hwnd() else { return };
        let hwnd = window.get() as HWND;
        // Restore the standard Blood window's resize and snap features when
        // the detached command palette or approval is dismissed.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let frame = WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;
            let (new_style, new_ex, order) = if panel {
                (style & !frame, ex | WS_EX_TOOLWINDOW, HWND_TOPMOST)
            } else {
                (style | frame, ex & !WS_EX_TOOLWINDOW, HWND_NOTOPMOST)
            };
            if style != new_style || ex != new_ex {
                SetWindowLongW(hwnd, GWL_STYLE, new_style as i32);
                SetWindowLongW(hwnd, GWL_EXSTYLE, new_ex as i32);
                SetWindowPos(
                    hwnd,
                    order,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
    pub fn size(&self) -> Option<(f32, f32)> {
        let mut r = RECT::default();
        let hwnd = self.hwnd()?.get() as HWND;
        if unsafe { IsIconic(hwnd) != 0 || GetClientRect(hwnd, &mut r) == 0 } {
            return None;
        }
        let scale = self.scale();
        Some((r.right as f32 / scale, r.bottom as f32 / scale))
    }
    pub fn set_size(&self, w: i32, h: i32) {
        let Some(window) = self.hwnd() else { return };
        let hwnd = window.get() as HWND;
        let (w, h) = window_size_px(hwnd, (w, h));
        unsafe {
            let mut rect = RECT::default();
            if w <= 0
                || h <= 0
                || (GetClientRect(hwnd, &mut rect) != 0 && (w, h) == (rect.right, rect.bottom))
            {
                return;
            }
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    pub fn position(&self) -> Option<(f32, f32)> {
        let mut r = RECT::default();
        let hwnd = self.hwnd()?.get() as HWND;
        if unsafe { IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut r) == 0 } {
            return None;
        }
        let scale = self.scale();
        Some((r.left as f32 / scale, r.top as f32 / scale))
    }
    pub fn set_position(&self, x: f32, y: f32) {
        let Some(window) = self.hwnd() else { return };
        let scale = self.scale();
        let pixels = |v: f32| (v * scale).round() as i32;
        unsafe {
            SetWindowPos(
                window.get() as HWND,
                null_mut(),
                pixels(x),
                pixels(y),
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    pub fn open_dialog(&mut self, id: u64, dialog: FileDialog) {
        let Some(hwnd) = self.hwnd() else { return };
        if self.dialog.is_some() {
            return;
        }
        // Shell dialogs are modal, but the UI thread must keep polling for
        // idle lock, expired approvals and tray commands while one is open.
        let (tx, rx) = mpsc::channel();
        self.dialog = Some((id, rx));
        std::thread::spawn(move || {
            let owner = Owner(hwnd.get() as HWND);
            if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok() {
                let paths = dialog.pick(owner);
                unsafe { CoUninitialize() };
                if let Ok(paths) = paths {
                    let _ = tx.send(paths);
                }
            }
        });
    }
    pub fn take_dialog(&mut self) -> Option<(u64, Vec<PathBuf>)> {
        let (id, rx) = self.dialog.as_ref()?;
        let result = match rx.try_recv() {
            Ok(paths) if !paths.is_empty() => Some((*id, paths)),
            Err(TryRecvError::Empty) => return None,
            _ => None,
        };
        self.dialog = None;
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Picker {
    File,
    Files,
    Folder,
    Save,
}

#[derive(Debug, Clone)]
pub struct FileDialog {
    kind: Picker,
    name: String,
    filters: Vec<(String, String)>,
    default_ext: Option<String>,
}

impl FileDialog {
    fn new(kind: Picker) -> Self {
        Self {
            kind,
            name: String::new(),
            filters: Vec::new(),
            default_ext: None,
        }
    }
    pub fn open_file() -> Self {
        Self::new(Picker::File)
    }
    pub fn open_files() -> Self {
        Self::new(Picker::Files)
    }
    pub fn open_folder() -> Self {
        Self::new(Picker::Folder)
    }
    pub fn save_file() -> Self {
        Self::new(Picker::Save)
    }
    pub fn file_name(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self
    }
    pub fn filter(mut self, name: &str, extensions: &[&str]) -> Self {
        if let Some(first) = extensions.first() {
            self.default_ext.get_or_insert_with(|| (*first).to_owned());
            let pattern = extensions
                .iter()
                .map(|ext| format!("*.{ext}"))
                .collect::<Vec<_>>()
                .join(";");
            self.filters.push((name.to_owned(), pattern));
        }
        self
    }
    fn options(&self) -> FILEOPENDIALOGOPTIONS {
        let kind = match self.kind {
            Picker::File => FOS_FILEMUSTEXIST,
            Picker::Files => FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT,
            Picker::Folder => FOS_PICKFOLDERS,
            Picker::Save => FOS_OVERWRITEPROMPT,
        };
        kind | FOS_DONTADDTORECENT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR
    }
    fn pick(&self, owner: Owner) -> Result<Vec<PathBuf>> {
        fn path(item: IShellItem) -> Result<PathBuf> {
            // GetDisplayName allocates the UTF-16 string with CoTaskMemAlloc.
            unsafe {
                let text = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = OsString::from_wide(text.as_wide());
                CoTaskMemFree(Some(text.0.cast()));
                Ok(path.into())
            }
        }
        // SAFETY: the worker owns its COM apartment and all these objects.
        // Keep every PCWSTR's backing HSTRING alive until Show returns.
        unsafe {
            let class = if self.kind == Picker::Save {
                FileSaveDialog
            } else {
                FileOpenDialog
            };
            let dialog: IFileDialog = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | self.options())?;
            let filename = HSTRING::from(&self.name);
            if !filename.is_empty() {
                dialog.SetFileName(&filename)?;
            }
            let filters: Vec<_> = self
                .filters
                .iter()
                .map(|(name, ext)| (HSTRING::from(name), HSTRING::from(ext)))
                .collect();
            let specs: Vec<_> = filters
                .iter()
                .map(|(name, ext)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(ext.as_ptr()),
                })
                .collect();
            if !specs.is_empty() {
                dialog.SetFileTypes(&specs)?;
            }
            if let Some(ext) = &self.default_ext {
                dialog.SetDefaultExtension(&HSTRING::from(ext))?;
            }
            dialog.Show(Some(owner))?;
            if self.kind == Picker::Files {
                let items = dialog.cast::<IFileOpenDialog>()?.GetResults()?;
                (0..items.GetCount()?)
                    .map(|i| path(items.GetItemAt(i)?))
                    .collect()
            } else {
                Ok(vec![path(dialog.GetResult()?)?])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_shell_waits_for_the_blood_window() {
        let mut shell = Shell::default();
        shell.attach();
        assert!(shell.hwnd().is_none());
        shell.restore_for_switch();
        shell.set_size(820, 640);
        shell.set_position(0., 0.);
        shell.set_title("Waiting");
        assert!(shell.title.borrow().is_empty());
        assert!(shell.size().is_none());
        assert!(shell.position().is_none());
        assert!(!shell.visible());
        assert!(!shell.focused());
        assert!(!shell.take_close());
    }

    #[test]
    fn only_the_local_blood_window_receives_shell_events() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        // A private, never shown window exercises the same subclass as Blood.
        // No foreground window or external process participates in the test.
        unsafe {
            let instance = GetModuleHandleW(null());
            let name = windows_sys::w!("BloodUiWindowClass");
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: name,
                lpfnWndProc: Some(DefWindowProcW),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&class), 0);
            let hwnd = CreateWindowExW(
                0,
                name,
                null(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                480,
                360,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!hwnd.is_null());
            let mut client = RECT::default();
            assert_ne!(GetClientRect(hwnd, &mut client), 0);
            let mut shell = Shell::default();
            shell.attach();
            assert_eq!(shell.hwnd().unwrap().get(), hwnd as isize);
            let mut borderless = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut borderless), 0);
            assert_eq!(borderless.right - borderless.left, client.right);
            assert_eq!(borderless.bottom - borderless.top, client.bottom);
            shell.set_title("Bloodwarden 測試");
            shell.attach();
            let mut title = [0u16; 64];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            assert_eq!(
                String::from_utf16_lossy(&title[..n as usize]),
                "Bloodwarden 測試"
            );
            shell.restore_for_switch();
            assert!(!shell.visible());
            assert!(!shell.focused());

            shell.set_min_size(320, 120);
            let mut info = MINMAXINFO::default();
            SendMessageW(hwnd, WM_GETMINMAXINFO, 0, &mut info as *mut _ as LPARAM);
            assert_eq!(
                (info.ptMinTrackSize.x, info.ptMinTrackSize.y),
                window_size_px(hwnd, (320, 120))
            );
            shell.set_size(400, 240);
            let size = shell.size().unwrap();
            assert!((size.0 - 400.).abs() < 1. && (size.1 - 240.).abs() < 1.);
            shell.set_size(0, 0);
            assert_eq!(shell.size(), Some(size));
            shell.set_position(-20., -10.);
            let mut frame = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut frame), 0);
            let hit = |x: i32, y: i32| {
                let px = |v: i32| (v as f32 * shell.scale()).round() as i32;
                let x = (frame.left + px(x)) as u16 as LPARAM;
                let y = (frame.top + px(y)) as u16 as LPARAM;
                SendMessageW(hwnd, WM_NCHITTEST, 0, x | (y << 16)) as u32
            };
            shell.set_drag_regions(
                &[Rect {
                    x: 0.,
                    y: 0.,
                    w: 400.,
                    h: 40.,
                }],
                &[Rect {
                    x: 300.,
                    y: 0.,
                    w: 100.,
                    h: 40.,
                }],
            );
            assert_eq!(hit(-1, 12), HTNOWHERE);
            assert_eq!(hit(1, 1), HTTOPLEFT);
            assert_eq!(hit(10, 20), HTCAPTION);
            assert_eq!(hit(330, 20), HTCLIENT);
            assert_eq!(hit(30, 60), HTCLIENT);
            shell.set_panel(true);
            assert_eq!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME, 0);
            assert_ne!(
                GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW,
                0
            );
            assert_eq!(hit(1, 1), HTCAPTION);
            shell.set_panel(false);
            assert_ne!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME, 0);
            assert_eq!(
                GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW,
                0
            );
            assert_eq!(hit(1, 1), HTTOPLEFT);
            assert!(!shell.visible());
            assert!(!shell.focused());
            SendMessageW(hwnd, WM_CLOSE, 0, 0);
            assert!(shell.take_close());
            assert!(!shell.take_close());
            SendMessageW(hwnd, WM_CLOSE, 0, 0);
            assert_ne!(DestroyWindow(hwnd), 0);
            assert!(shell.hwnd().is_none());
            assert!(!shell.take_close());
            assert!(MESSAGES.with_borrow(|m| m.drags.is_empty() && m.controls.is_empty()));
            assert_ne!(UnregisterClassW(name, instance), 0);
        }
    }

    #[test]
    fn sizes_fit_high_dpi_laptop_work_area_and_round_fractional_pixels() {
        let work = Some(Rect {
            x: -1920.,
            y: 0.,
            w: 1920.,
            h: 1000.,
        });
        assert_eq!(fit_size((960, 640), 2., work), (1920, 1000));
        assert_eq!(fit_size((1190, 800), 2., work), (1920, 1000));
        assert_eq!(fit_size((614, 131), 1.25, work), (768, 164));
        assert_eq!(fit_size((480, 302), 1.5, None), (720, 453));
    }

    #[test]
    fn frame_edges_and_interactive_interior() {
        assert_eq!(edge(3, 2, 800, 600, 5), HTTOPLEFT);
        assert_eq!(edge(799, 598, 800, 600, 5), HTBOTTOMRIGHT);
        assert_eq!(edge(798, 400, 800, 600, 5), HTRIGHT);
        assert_eq!(edge(26, 26, 800, 600, 5), HTCLIENT);
    }

    #[test]
    fn save_filter_preserves_name_and_extension() {
        let dialog = FileDialog::save_file()
            .file_name("測試.kdbx")
            .filter("KeePass", &["kdbx"]);
        assert_eq!(dialog.name, "測試.kdbx");
        assert_eq!(dialog.filters[0].1, "*.kdbx");
        assert_eq!(dialog.default_ext.as_deref(), Some("kdbx"));
    }

    #[test]
    fn picker_modes_preserve_privacy_and_only_attachments_allow_multiple_paths() {
        let common =
            FOS_NOCHANGEDIR | FOS_DONTADDTORECENT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        for (dialog, mode) in [
            (FileDialog::open_file(), FOS_FILEMUSTEXIST),
            (
                FileDialog::open_files(),
                FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT,
            ),
            (FileDialog::open_folder(), FOS_PICKFOLDERS),
            (FileDialog::save_file(), FOS_OVERWRITEPROMPT),
        ] {
            assert_eq!(dialog.options(), common | mode);
        }
        let grouped = FileDialog::open_file()
            .filter("Empty", &[])
            .filter("Documents", &["json", "csv"])
            .filter("Vaults", &["kdbx"]);
        assert_eq!(grouped.filters.len(), 2);
        assert_eq!(grouped.filters[0].1, "*.json;*.csv");
        assert_eq!(grouped.default_ext.as_deref(), Some("json"));
    }

    #[test]
    fn picker_results_are_nonblocking_scoped_and_consumed_once() {
        let mut shell = Shell::default();
        let (tx, rx) = mpsc::channel();
        shell.dialog = Some((17, rx));
        assert_eq!(shell.take_dialog(), None);
        let paths = vec![PathBuf::from("測試.json"), PathBuf::from("sample.csv")];
        tx.send(paths.clone()).unwrap();
        assert_eq!(shell.take_dialog(), Some((17, paths)));
        assert_eq!(shell.take_dialog(), None);
        for canceled in [true, false] {
            let (tx, rx) = mpsc::channel();
            shell.dialog = Some((23, rx));
            if canceled {
                tx.send(vec![]).unwrap();
            }
            drop(tx);
            assert_eq!(shell.take_dialog(), None);
            assert!(shell.dialog.is_none());
        }
    }
}
