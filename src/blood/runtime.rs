//! Blood calls into this module on the UI thread. Only the wake flag is shared
//! with workers. A view lives for one frame and is discarded on lock or switch.
use super::*;
use crate::Bloodwarden;
use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

thread_local! { static HOST:RefCell<Option<Host>>=const {RefCell::new(None)}; }
fn host<T: Default>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with_borrow_mut(|slot| slot.as_mut().map(f).unwrap_or_default())
}

// Blood HostEvent key codes. On Windows MOD_CMD is Ctrl, MOD_OPT is Alt.
fn host_shortcut(code: u64, flags: u64) -> Option<Shortcut> {
    let key = match code {
        9 => Key::Tab,
        13 => Key::Enter,
        27 => Key::Escape,
        0xf700 => Key::Up,
        0xf701 => Key::Down,
        0xf702 => Key::Left,
        0xf703 => Key::Right,
        44 | 48..=57 | 65..=90 | 97..=122 if flags & 1 != 0 => Key::from(code as u8 as char),
        _ => return None,
    };
    if flags & 16 != 0 && !matches!(key, Key::Up | Key::Down) {
        return None;
    }
    Some(Shortcut {
        key,
        mods: flags as u32 & 15,
    })
}

struct Surface {
    window: Window,
    opts: Options,
    pos: Option<(f32, f32)>,
    max: bool,
    mem: Memory,
}
impl Surface {
    fn new(window: Window, opts: Options) -> Self {
        Self {
            window,
            opts,
            pos: None,
            max: false,
            mem: Memory::default(),
        }
    }
}
struct Host {
    app: Bloodwarden,
    shell: Shell,
    active: Surface,
    stack: Vec<Surface>,
    visible: bool,
    nodes: Vec<Node>,
    input: Input,
    redraw: Arc<AtomicBool>,
    wake: Waker,
    next: Instant,
    last_size: (f32, f32),
    focused: bool,
    dark: bool,
    quit: bool,
    geometry: bool,
}
impl Host {
    fn new(app: Bloodwarden) -> Self {
        let redraw = Arc::new(AtomicBool::new(true));
        let flag = redraw.clone();
        let wake = Waker::new(move || flag.store(true, Ordering::Release));
        Self {
            app,
            shell: Shell::default(),
            active: Surface::new(Window::MAIN, Options::new("Bloodwarden").min_size(960, 640)),
            stack: Vec::new(),
            visible: true,
            nodes: vec![],
            input: Input::default(),
            redraw,
            wake,
            next: Instant::now(),
            last_size: (0., 0.),
            focused: false,
            dark: false,
            quit: false,
            geometry: false,
        }
    }
    fn save_position(&mut self) {
        self.shell.restore_for_switch();
        self.active.max = self.shell.maximized();
        if self.active.max {
            self.shell.maximize(false)
        }
        self.active.pos = self.shell.position();
        if let Some((w, h)) = self.shell.size() {
            self.active.opts.size = (w as i32, h as i32)
        }
    }
    fn activate(&mut self) {
        let s = &self.shell;
        let o = &self.active.opts;
        let main = self.active.window == Window::MAIN;
        s.set_panel(o.top || self.active.window == crate::developer::approval::window());
        s.set_min_size(o.min.0, o.min.1);
        s.set_title(&o.title);
        s.set_size(o.size.0, o.size.1);
        if let Some((x, y)) = self.active.pos {
            s.set_position(x, y)
        } else if let Some(m) = s.monitor() {
            let a = m.work_area;
            s.set_position(
                a.x + (a.w - o.size.0 as f32).max(0.) / 2.,
                a.y + (a.h - o.size.1 as f32).max(0.) / 2.,
            );
        }
        if self.active.max {
            s.maximize(true)
        }
        if main && !self.visible {
            s.hide()
        } else if !main {
            s.focus()
        }
        self.nodes.clear();
        self.input = Input::default();
        self.active.mem.reveal.clear();
        self.app.browser.reveal = false;
        self.active.mem.popup = 0;
        self.active.mem.seen.clear();
        self.redraw.store(true, Ordering::Release);
    }
    fn close(&mut self, window: Window) {
        if window == Window::MAIN {
            self.quit = true;
            return;
        }
        if self.active.window == window {
            if let Some(parent) = self.stack.pop() {
                if self.shell.maximized() {
                    self.shell.maximize(false)
                }
                self.active = parent;
                self.activate();
            }
        } else {
            self.stack.retain(|s| s.window != window)
        }
    }
    fn open(&mut self, window: Window, opts: Options) {
        if self.active.window != window {
            if let Some(index) = self.stack.iter().position(|s| s.window == window) {
                while self.stack.len() > index {
                    let current = self.active.window;
                    self.app.close_requested(current);
                    self.close(current);
                }
            } else {
                self.save_position();
                let old = std::mem::replace(&mut self.active, Surface::new(window, opts));
                self.stack.push(old);
                self.activate();
            }
        }
        if window == Window::MAIN {
            self.visible = true
        }
        self.shell.focus();
    }
    fn apply(&mut self, out: Commands) {
        self.quit |= out.quit;
        if let Some(t) = out.title {
            self.shell.set_title(&t)
        }
        if let Some((w, h)) = out.resize {
            self.shell.set_size(w, h)
        }
        if let Some((x, y)) = out.position {
            self.shell.set_position(x, y)
        }
        if let Some((id, dlg)) = out.file_dialog {
            self.shell.open_dialog(id, dlg)
        }
        if out.request_close && self.app.close_requested(self.active.window) {
            self.close(self.active.window)
        }
        for w in out.close {
            self.close(w)
        }
        for (w, o) in out.open_windows {
            self.open(w, o)
        }
        if let Some(show) = out.visible {
            self.visible = show;
            if self.active.window == Window::MAIN {
                if show {
                    self.shell.show()
                } else {
                    self.active.mem.reveal.clear();
                    self.app.browser.reveal = false;
                    self.shell.hide()
                }
            }
        }
        if let Some(w) = out.focus {
            if w == Window::MAIN && w != self.active.window {
                self.open(w, Options::new("Bloodwarden"))
            } else if w == self.active.window {
                self.shell.focus()
            }
        }
    }
    fn update(&mut self) {
        let mut output = Commands::default();
        let windows: Vec<_> = self
            .stack
            .iter()
            .map(|s| s.window)
            .chain([self.active.window])
            .collect();
        self.app.update(&mut AppControl {
            windows: &windows,
            output: &mut output,
            visible: self.visible,
            wake: self.wake.clone(),
        });
        self.apply(output)
    }
    fn sync_regions(&mut self) {
        let mut drags = vec![];
        let mut controls = vec![];
        for n in &self.nodes {
            if let Some(&r) = self.active.mem.bounds.get(&n.id) {
                if n.drag_window {
                    drags.push(r)
                }
                if n.flags & (CLICK | DRAG) != 0
                    || matches!(n.kind, FIELD | MULTILINE | SLIDER | OVERLAY)
                {
                    controls.push(r)
                }
            }
        }
        self.shell.set_drag_regions(&drags, &controls)
    }
    fn tick(&mut self, width: u64, height: u64, dark: bool) -> u64 {
        let first = self.shell.hwnd().is_none();
        self.shell.attach();
        if first {
            let (w, h) = self.active.opts.min;
            self.shell.set_min_size(w, h);
        }
        if std::mem::take(&mut self.geometry) {
            self.sync_regions()
        }
        let focused = self.shell.focused();
        let size = self.shell.size().unwrap_or((width as f32, height as f32));
        let now = Instant::now();
        let resized = size != self.last_size;
        let mut dirty = self.redraw.swap(false, Ordering::AcqRel)
            || self.next <= now
            || resized
            || focused != self.focused
            || dark != self.dark;
        // Secret visibility belongs to the active, focused surface only.
        if !focused && self.focused {
            self.active.mem.reveal.clear();
            self.app.browser.reveal = false;
        }
        if self.shell.take_close() {
            let w = self.active.window;
            if self.app.close_requested(w) {
                self.close(w)
            }
            dirty = true;
        }
        if let Some((xy, paths)) = self.shell.take_drop() {
            self.input.pointer = Some(xy);
            self.input.dropped = paths;
            dirty = true;
        }
        if let Some(result) = self.shell.take_dialog() {
            self.input.file_dialog = Some(result);
            dirty = true
        }
        if self.quit {
            return 2;
        }
        if !dirty {
            return 0;
        }
        self.dark = dark;
        self.focused = focused;
        self.last_size = size;
        #[cfg(feature = "ui-fixture")]
        let fixture = std::env::var_os("BLOODWARDEN_UI_FIXTURE").is_some();
        #[cfg(not(feature = "ui-fixture"))]
        let fixture = false;
        if !fixture {
            self.update()
        }
        if self.quit {
            return 2;
        }
        let window = self.active.window;
        let size = self.shell.size().unwrap_or(size);
        let input = std::mem::take(&mut self.input);
        let changed = input.pressed
            || input.edited()
            || !input.keys.is_empty()
            || input.file_dialog.is_some()
            || !input.dropped.is_empty();
        let mut ui = Ui::new(
            &mut self.active.mem,
            input,
            size,
            window,
            crate::theme(dark),
            self.wake.clone(),
        );
        ui.shell = self.shell.hwnd().map(|_| &self.shell);
        ui.scale = self.shell.scale();
        if window == crate::settings::window() {
            let t = ui.theme();
            ui.column().fill().bg(t.background).children(|ui| {
                ui.row()
                    .w_fill()
                    .h(40)
                    .px(10)
                    .gap(8)
                    .items_center()
                    .drag_window()
                    .children(|ui| {
                        ui.brand(20);
                        ui.text(crate::lang::tr("設定")).font_semibold();
                        ui.spacer();
                        if ui
                            .button(crate::lang::tr("關閉設定"))
                            .tooltip(crate::lang::tr("關閉設定"))
                            .icon(IconName::Close)
                            .icon_only()
                            .ghost()
                            .clicked()
                        {
                            ui.request_close();
                        }
                    });
                self.app.ui(ui);
            });
        } else {
            self.app.ui(&mut ui)
        }
        let (nodes, out, after) = ui.finish();
        self.nodes = nodes;
        // Keep idle lock, clipboard and pending work deadlines live on every surface.
        let tick = Duration::from_secs(1);
        self.next = now + after.unwrap_or(tick).min(tick);
        self.apply(out);
        // The first measured pass supplies the real space available to
        // responsive grids, sliders and anchored layers.
        if changed || resized {
            self.redraw.store(true, Ordering::Release)
        }
        if self.quit { 2 } else { 1 }
    }
    fn event(&mut self, kind: u64, id: u64, v: u64, text: &str) {
        let mem = &mut self.active.mem;
        let n = self.nodes.iter().find(|n| n.id == id);
        if !matches!(kind, 4 | 8 | 9 | 10 | 12 | 13) && n.is_none_or(|n| n.flags & DISABLED != 0) {
            return;
        }
        match kind {
            1 => {
                self.input.click = id;
                self.input.pressed = true
            }
            2 => {
                self.input.secondary = id;
                self.input.pressed = true
            }
            3 | 11 => {
                let Some(node) = n else { return };
                if !matches!(node.kind, FIELD | MULTILINE)
                    || (node.flags & MASK != 0) != (kind == 11)
                {
                    return;
                }
                self.input.edit = Some(Edit {
                    id,
                    range: (kind == 11).then_some(((v >> 32) as usize, v as u32 as usize)),
                    value: Zeroizing::new(text.to_owned()),
                });
            }
            4 => {
                mem.hover = if v == 0 { 0 } else { id };
                return;
            }
            5 => {
                self.input.slide = Some((id, v));
                self.input.pressed = true;
            }
            6 => {
                self.input.drag = Some((id, v as f32 - 10000.));
                self.input.pressed = true;
            }
            8 => self.input.scroll = v as f32 - 10000.,
            9 => {
                self.input.blurred = id;
                if mem.focus == id {
                    mem.focus = 0;
                }
            }
            10 => mem.focus = id,
            13 => {
                let Some(shortcut) = host_shortcut(id, v) else {
                    return;
                };
                self.input.command = shortcut.mods & 1 != 0;
                self.input.shift = shortcut.mods & 2 != 0;
                self.input.keys.push(shortcut.key);
                self.input.shortcuts.push(shortcut);
            }
            12 => {
                mem.offsets.insert(id, v as usize);
                if n.is_none_or(|n| n.row_height == 0) {
                    return;
                }
            }
            _ => return,
        }
        self.redraw.store(true, Ordering::Release)
    }
}

/// Called before opening a window, so CLI and browser-host invocations remain headless.
#[unsafe(no_mangle)]
pub extern "C" fn bw_init() -> u64 {
    let Some(app) = crate::startup() else {
        return 0;
    };
    let state = Host::new(app);
    #[cfg(feature = "ui-fixture")]
    if let Ok(mode) = std::env::var("BLOODWARDEN_UI_FIXTURE") {
        let mut state = state;
        if mode.contains("compact") {
            state.active.opts.size = (960, 640);
        }
        let settings = match mode.rsplit('-').next().unwrap_or("") {
            "general" => Some(crate::settings::Pane::General),
            "accounts" => Some(crate::settings::Pane::Accounts),
            "security" => Some(crate::settings::Pane::Security),
            "shortcuts" => Some(crate::settings::Pane::Shortcuts),
            "server" => Some(crate::settings::Pane::Server),
            "browser" => Some(crate::settings::Pane::Browser),
            "developer" => Some(crate::settings::Pane::Developer),
            "license" => Some(crate::settings::Pane::License),
            "about" => Some(crate::settings::Pane::About),
            _ => None,
        };
        if let Some(pane) = settings {
            state.app.settings_tab = pane;
            let (w, h) = if mode.contains("compact") {
                (680, 460)
            } else {
                (880, 830)
            };
            state.active = Surface::new(
                crate::settings::window(),
                crate::settings::options().size(w, h),
            );
        } else if mode.ends_with("palette") {
            state.app.open_palette();
            state.app.palette.as_mut().unwrap().query = "#Engineering type:login git".into();
            state.active = Surface::new(
                crate::palette::window(),
                state.app.palette_fixture_options(),
            );
        }
        HOST.set(Some(state));
        return 3;
    }
    HOST.set(Some(state));
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_shutdown() {
    if let Some(mut state) = HOST.take() {
        state.app.lock()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_tick(w: u64, h: u64, dark: u64) -> u64 {
    host(|s| s.tick(w, h, dark != 0))
}
#[unsafe(no_mangle)]
pub extern "C" fn bw_bounds(id: u64, x: u64, y: u64, w: u64, h: u64) {
    host(|s| {
        s.active.mem.bounds.insert(
            id,
            Rect {
                x: x as f32 - 10000.,
                y: y as f32 - 10000.,
                w: w as f32,
                h: h as f32,
            },
        );
        s.geometry = true;
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_event(kind: u64, id: u64, value: u64, ptr: *const u8, len: usize) {
    // SAFETY: Blood provides a borrowed byte slice valid for this call alone.
    let text = if len == 0 {
        ""
    } else {
        if ptr.is_null() || len > isize::MAX as usize {
            return;
        }
        let Ok(value) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }) else {
            return;
        };
        value
    };
    host(|s| s.event(kind, id, value, text))
}
impl Node {
    fn string(&self, field: u64) -> &str {
        match field {
            16 => &self.text,
            17 => &self.hint,
            21 => &self.tooltip,
            26 => &self.label,
            _ => "",
        }
    }
    fn number(&self, field: u64) -> u64 {
        match field {
            1 => self.end as u64,
            2 => self.id,
            3 => self.kind,
            4 => self.w,
            5 => self.h,
            6 => (self.pad[2] + self.pad[3]) / 2,
            7 => (self.pad[0] + self.pad[1]) / 2,
            8 => self.gap,
            9 => self.radius,
            10 => self.bg.0.into(),
            11 => self.fg.0.into(),
            12 => self.border.0.into(),
            13 => self.stroke,
            14 => self.font,
            15 => self.flags,
            18 => (self.x + 10000).max(0) as u64,
            19 => (self.y + 10000).max(0) as u64,
            20 => self.value,
            23 => self.scroll,
            24 => self.select_all.into(),
            25 => self.backdrop,
            27 => self.toggle,
            32 => self.scrollable.into(),
            36 => self.slider_steps,
            28..=31 => self.pad[field as usize - 28],
            _ => self.string(field).len() as u64,
        }
    }
}
const BRAND_PNG: &[u8] = include_bytes!("../../assets/bloodwarden.png");

#[unsafe(no_mangle)]
pub extern "C" fn bw_get(index: u64, field: u64) -> u64 {
    host(|s| match field {
        0 => s.nodes.len() as u64,
        #[cfg(feature = "ui-fixture")]
        22 if std::env::var_os("BLOODWARDEN_UI_FIXTURE").is_some() => {
            (!std::env::var("BLOODWARDEN_UI_FIXTURE")
                .unwrap_or_default()
                .contains("light"))
            .into()
        }
        22 => s.shell.dark().into(),
        33 => s.active.opts.size.0 as u64,
        34 => s.active.opts.size.1 as u64,
        35 => BRAND_PNG.len() as u64,
        #[cfg(feature = "ui-fixture")]
        37 => std::env::var("BLOODWARDEN_UI_FIXTURE")
            .is_ok_and(|s| s.ends_with("exercise"))
            .into(),
        _ => s.nodes.get(index as usize).map_or(0, |n| n.number(field)),
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bw_text(index: u64, field: u64, out: *mut u8, len: usize) -> u64 {
    host(|s| {
        let text = match field {
            35 => BRAND_PNG,
            _ => match s.nodes.get(index as usize) {
                Some(node) => node.string(field).as_bytes(),
                None => return 0,
            },
        };
        if text.is_empty() || out.is_null() || text.len() > len {
            return 0;
        }
        // SAFETY: Blood lends an exclusive buffer of len bytes; no Rust pointer
        // is returned to the caller or retained between frames.
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len()) };
        text.len() as u64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blood_key_chords_exclude_typing_and_repeated_submission() {
        assert_eq!(host_shortcut('k' as u64, 0), None);
        assert_eq!(host_shortcut(13, 16), None);
        assert_eq!(host_shortcut(0xf701, 16), Some(Shortcut::new(Key::Down)));
        assert_eq!(host_shortcut('K' as u64, 1), Some(Shortcut::command('k')));
        assert_eq!(
            host_shortcut(13, 3),
            Some(Shortcut::command(Key::Enter).shift())
        );
        assert_eq!(host_shortcut(13, 4), Some(Shortcut::new(Key::Enter).alt()));
    }
}
