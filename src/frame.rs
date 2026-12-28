//! Match the native window boundary to the painted surface. In particular, a
//! DWM backdrop fills even the transparent pixels outside a rounded CPUI box.
use cpui::{
    Ui,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::{
        Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
        Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
    },
    UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed},
};

fn rounded_region(w: i32, h: i32, r: i32) -> windows_sys::Win32::Graphics::Gdi::HRGN {
    // The returned region belongs to the caller until passed to SetWindowRgn.
    unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, 2 * r, 2 * r) }
}
pub const RADIUS: i32 = 12;
#[derive(Default)]
pub struct Corners {
    applied: Option<(isize, i32, i32, i32)>,
}
impl Corners {
    pub fn sync(&mut self, ui: &Ui<'_>, radius: i32) {
        let Ok(handle) = ui.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as _;
        let mut rect = RECT::default();
        // SAFETY: this handle is borrowed from the current UI frame. Use the
        // actual outer pixel bounds, including fractional Windows scaling.
        unsafe {
            if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 {
                return;
            }
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            if w <= 0 || h <= 0 {
                return;
            }
            let r = if IsZoomed(hwnd) != 0 || ui.window_maximized() {
                0
            } else {
                (radius as f32 * ui.scale_factor()).round() as i32
            };
            let key = (win.hwnd.get(), w, h, r);
            if self.applied == Some(key) {
                return;
            }
            if radius == 0 {
                // Settings retains its native Windows title bar and resize frame.
                let pref = DWMWCP_ROUND;
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&pref as *const i32).cast(),
                    size_of_val(&pref) as u32,
                );
            } else {
                let region = if r == 0 {
                    std::ptr::null_mut()
                } else {
                    // GDI excludes the last scanline and column of the round rect.
                    let region = rounded_region(w, h, r);
                    if region.is_null() {
                        return;
                    }
                    region
                };
                // On success the window manager owns the region.
                if SetWindowRgn(hwnd, region, 1) == 0 {
                    if !region.is_null() {
                        DeleteObject(region);
                    }
                    return;
                }
            }
            self.applied = Some(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{GetRgnBox, PtInRegion};
    #[test]
    fn native_edges_at_windows_scales() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            for (width, height, radius) in [
                (1190, 800, RADIUS),
                (400, 178, RADIUS),
                (614, 131, RADIUS),
                (480, 302, 16),
            ] {
                let px = |n: i32| (n as f32 * scale).round() as i32;
                let (w, h, r) = (px(width), px(height), px(radius));
                unsafe {
                    let region = rounded_region(w, h, r);
                    assert!(!region.is_null());
                    let mut bounds = RECT::default();
                    GetRgnBox(region, &mut bounds);
                    assert_eq!(
                        (bounds.left, bounds.top, bounds.right, bounds.bottom),
                        (0, 0, w, h)
                    );
                    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
                        assert_eq!(PtInRegion(region, x, y), 0);
                    }
                    for (x, y) in [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2)] {
                        assert_ne!(PtInRegion(region, x, y), 0);
                    }
                    DeleteObject(region);
                }
            }
        }
    }
}
