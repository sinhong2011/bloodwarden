//! The Rust model describes the active view in preorder. Blood owns the scene,
//! measurements, native input and rendering. An event names a stable widget,
//! never a row number or a pointer to a secret in the vault.
mod controls;
mod runtime;
mod shell;
mod style;
#[cfg(test)]
pub mod test;
mod widgets;
pub use controls::TreeUi;
pub use shell::FileDialog;
use shell::Shell;
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
pub use style::*;
pub use widgets::Response;
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Window(&'static str);
impl Window {
    pub const MAIN: Self = Self("vault");
    pub fn named(name: &'static str) -> Self {
        Self(name)
    }
}
pub struct Options {
    title: String,
    size: (i32, i32),
    min: (i32, i32),
    top: bool,
}
impl Options {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: (1190, 800),
            min: (320, 120),
            top: false,
        }
    }
    pub fn size(mut self, w: i32, h: i32) -> Self {
        self.size = (w, h);
        self
    }
    pub fn min_size(mut self, w: i32, h: i32) -> Self {
        self.min = (w, h);
        self
    }
    pub fn always_on_top(mut self, yes: bool) -> Self {
        self.top = yes;
        self
    }
}
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);
impl Waker {
    pub fn new(f: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }
    pub fn wake(&self) {
        (self.0)()
    }
}
pub trait App {
    fn update(&mut self, app: &mut AppControl<'_>);
    fn close_requested(&mut self, window: Window) -> bool;
    fn ui(&mut self, ui: &mut Ui<'_>);
}
#[derive(Default)]
struct Commands {
    open_windows: Vec<(Window, Options)>,
    close: Vec<Window>,
    visible: Option<bool>,
    focus: Option<Window>,
    quit: bool,
    file_dialog: Option<(u64, FileDialog)>,
    request_close: bool,
    title: Option<String>,
    resize: Option<(i32, i32)>,
    position: Option<(f32, f32)>,
}
pub struct AppControl<'a> {
    output: &'a mut Commands,
    windows: &'a [Window],
    visible: bool,
    wake: Waker,
}
impl AppControl<'_> {
    pub fn waker(&self) -> Waker {
        self.wake.clone()
    }
    pub fn windows(&self) -> &[Window] {
        self.windows
    }
    pub fn is_window_visible(&self, w: Window) -> bool {
        if w == Window::MAIN {
            self.visible
        } else {
            self.windows.contains(&w)
        }
    }
    pub fn open_window(&mut self, w: Window, opt: Options) {
        self.output.open_windows.push((w, opt))
    }
    pub fn close_window(&mut self, w: Window) {
        self.output.close.push(w)
    }
    pub fn quit(&mut self) {
        self.output.quit = true
    }
    pub fn show_window(&mut self, _w: Window) {
        self.output.visible = Some(true)
    }
    pub fn hide_window(&mut self, _w: Window) {
        self.output.visible = Some(false)
    }
    pub fn focus_window(&mut self, w: Window) {
        self.output.focus = Some(w)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Escape,
    Enter,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Char(char),
}
impl From<char> for Key {
    fn from(c: char) -> Self {
        Self::Char(c.to_ascii_lowercase())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut {
    key: Key,
    mods: u32,
}
impl Shortcut {
    pub fn new(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            mods: 0,
        }
    }
    pub fn command(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            mods: 1,
        }
    }
    pub fn shift(mut self) -> Self {
        self.mods |= 2;
        self
    }
    pub fn alt(mut self) -> Self {
        self.mods |= 4;
        self
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}
#[derive(Default)]
pub struct Input {
    pub keys: Vec<Key>,
    pub shortcuts: Vec<Shortcut>,
    pub command: bool,
    pub shift: bool,
    pub pressed: bool,
    pub scroll: f32,
    pub dropped: Vec<PathBuf>,
    pub file_dialog: Option<(u64, Vec<PathBuf>)>,
    pointer: Option<(f32, f32)>,
    edit: Option<Edit>,
    click: u64,
    secondary: u64,
    drag: Option<(u64, f32)>,
    slide: Option<(u64, u64)>,
    blurred: u64,
}
struct Edit {
    id: u64,
    range: Option<(usize, usize)>,
    value: Zeroizing<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Link,
    TextInput,
    Switch,
    CheckBox,
    MenuItem,
    TreeItem,
}
const ROW: u64 = 1;
const COLUMN: u64 = 2;
const TEXT: u64 = 3;
const BUTTON: u64 = 4;
const FIELD: u64 = 5;
const SCROLL: u64 = 6;
const SLIDER: u64 = 7;
const SPACE: u64 = 8;
const OVERLAY: u64 = 9;
const ICON: u64 = 10;
const MULTILINE: u64 = 12;
const RING: u64 = 13;
const FILL: u64 = 65535;
const BOLD: u64 = 1;
const CROSS: u64 = 2;
const CENTER: u64 = 4;
const CLICK: u64 = 8;
const DISABLED: u64 = 16;
const MASK: u64 = 32;
const FOCUS: u64 = 64;
const WRAP: u64 = 128;
const DRAG: u64 = 256;
const MONO: u64 = 512;
const CONTEXT: u64 = 1024;
const TRUNCATE: u64 = 2048;
const TREE_MOTION: u64 = 16384;
const PANE_ENTER: u64 = 32768;

#[derive(Default)]
struct Node {
    id: u64,
    kind: u64,
    end: usize,
    w: u64,
    h: u64,
    pad: [u64; 4],
    gap: u64,
    radius: u64,
    bg: Color,
    fg: Color,
    border: Color,
    stroke: u64,
    font: u64,
    flags: u64,
    text: String,
    hint: String,
    tooltip: String,
    label: String,
    role: Option<Role>,
    icon: Option<IconName>,
    tail: Option<IconName>,
    badge: String,
    icon_only: bool,
    changed: bool,
    drag_window: bool,
    menu_trigger: bool,
    x: i32,
    y: i32,
    value: u64,
    scroll: u64,
    select_all: bool,
    backdrop: u64,
    toggle: u64,
    row_height: usize,
    slider_steps: u64,
    scrollable: bool,
}
impl Drop for Node {
    fn drop(&mut self) {
        self.text.zeroize();
        self.hint.zeroize();
        self.tooltip.zeroize();
        self.label.zeroize()
    }
}
fn hash(k: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish().max(1)
}
#[derive(Default)]
struct Memory {
    bounds: HashMap<u64, Rect>,
    offsets: HashMap<u64, usize>,
    expanded: HashSet<u64>,
    reveal: HashSet<u64>,
    focus: u64,
    hover: u64,
    popup: u64,
    popup_press: Option<controls::PopupPress>,
    dialog: u64,
    toast: Option<(Instant, String, Color)>,
    seen: HashSet<u64>,
}
pub struct Ui<'a> {
    nodes: Vec<Node>,
    input: Input,
    shell: Option<&'a Shell>,
    mem: &'a mut Memory,
    wake: Waker,
    size: (f32, f32),
    scale: f32,
    window: Window,
    theme: Theme,
    output: Commands,
    scope: u64,
    group: u64,
    counts: HashMap<u64, usize>,
    disabled: bool,
    available: f32,
    refresh: Option<Duration>,
    parent: u64,
}
impl<'a> Ui<'a> {
    fn new(
        mem: &'a mut Memory,
        mut input: Input,
        size: (f32, f32),
        window: Window,
        theme: Theme,
        wake: Waker,
    ) -> Self {
        // Dismiss the top layer before the underlying editor can see Escape.
        if mem.popup != 0 || mem.dialog != 0 {
            if input.keys.contains(&Key::Escape) {
                if mem.popup != 0 {
                    mem.popup = 0;
                } else {
                    mem.dialog = 0;
                }
            }
            // Native controls already received their keys. Suppress the
            // duplicate app-level commands behind an open menu or dialog.
            input.keys.clear();
            input.shortcuts.retain(|s| *s == Shortcut::command('l'));
        }
        Self {
            mem,
            input,
            size,
            window,
            theme,
            wake,
            nodes: vec![],
            shell: None,
            output: Commands::default(),
            scope: hash(window),
            group: hash(window),
            counts: HashMap::new(),
            disabled: false,
            available: size.0,
            scale: 1.,
            refresh: None,
            parent: COLUMN,
        }
    }
    pub fn input(&self) -> &Input {
        &self.input
    }
    pub fn take_key(&mut self, key: Key) -> bool {
        if let Some(i) = self.input.keys.iter().position(|&k| k == key) {
            self.input.keys.remove(i);
            true
        } else {
            false
        }
    }
    pub fn key_pressed(&self, key: Key) -> bool {
        self.input.keys.contains(&key)
    }
    pub fn shortcut_pressed(&self, shortcut: Shortcut) -> bool {
        self.input.shortcuts.contains(&shortcut)
    }
    pub fn theme(&self) -> Theme {
        self.theme
    }
    pub fn with_theme<T>(&mut self, theme: Theme, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.theme, theme);
        let result = f(self);
        self.theme = before;
        result
    }
    pub fn key<T>(&mut self, k: impl Hash, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = (self.scope, self.group);
        let id = hash(k);
        self.scope = hash((self.scope, id));
        self.group = hash((self.group, id));
        let result = f(self);
        (self.scope, self.group) = before;
        result
    }
    pub fn waker(&self) -> Waker {
        self.wake.clone()
    }
    pub fn request_repaint(&mut self) {
        self.request_repaint_after(Duration::ZERO)
    }
    pub fn request_repaint_after(&mut self, t: Duration) {
        self.refresh = Some(self.refresh.unwrap_or(t).min(t))
    }
    pub fn window_size(&self) -> (f32, f32) {
        self.size
    }
    pub fn window(&self) -> Window {
        self.window
    }
    pub fn scale_factor(&self) -> f32 {
        self.scale
    }
    pub fn hwnd(&self) -> Option<std::num::NonZeroIsize> {
        self.shell.and_then(Shell::hwnd)
    }
    pub fn available_width(&self) -> f32 {
        self.available
    }
    pub fn set_title(&mut self, t: String) {
        self.output.title = Some(t)
    }
    pub fn set_window_size(&mut self, w: i32, h: i32) {
        self.output.resize = Some((w, h))
    }
    pub fn set_window_position(&mut self, x: f32, y: f32) {
        self.output.position = Some((x, y))
    }
    pub fn window_position(&self) -> Option<(f32, f32)> {
        self.shell.and_then(Shell::position)
    }
    pub fn monitors(&self) -> Vec<shell::Monitor> {
        Shell::monitors()
    }
    pub fn window_monitor(&self) -> Option<shell::Monitor> {
        self.shell.and_then(Shell::monitor)
    }
    pub fn window_focused(&self) -> bool {
        self.shell.is_none_or(Shell::focused)
    }
    pub fn window_maximized(&self) -> bool {
        self.shell.is_some_and(Shell::maximized)
    }
    pub fn set_window_maximized(&self, on: bool) {
        if let Some(s) = self.shell {
            s.maximize(on)
        }
    }
    pub fn minimize_window(&self) {
        if let Some(s) = self.shell {
            s.minimize()
        }
    }
    pub fn hide_window(&mut self) {
        self.output.visible = Some(false)
    }
    pub fn focus_window(&mut self) {
        self.output.focus = Some(self.window)
    }
    pub fn open_window(&mut self, w: Window, o: Options) {
        self.output.open_windows.push((w, o))
    }
    pub fn close_window(&mut self) {
        self.output.close.push(self.window)
    }
    pub fn request_close(&mut self) {
        self.output.request_close = true
    }
    pub fn quit(&mut self) {
        self.output.quit = true
    }
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.input.pointer
    }
    pub fn dropped_files(&self) -> &[PathBuf] {
        &self.input.dropped
    }
    pub fn files_hovering(&self) -> bool {
        !self.input.dropped.is_empty()
    }
    pub fn show_file_dialog(&mut self, id: impl Hash, dlg: FileDialog) {
        self.output.file_dialog = Some((hash((self.group, id)), dlg))
    }
    pub fn file_dialog_result(&self, id: impl Hash) -> Option<&[PathBuf]> {
        let (key, paths) = self.input.file_dialog.as_ref()?;
        (*key == hash((self.group, id))).then_some(paths)
    }
}

mod scene;
