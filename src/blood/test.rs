//! Drive the same view model and widget IDs as the native host. No test
//! input is routed to a real window or file picker by this driver.
pub use super::Role;
use super::*;

pub struct Setup {
    size: (f32, f32),
    scale: f32,
    theme: Theme,
}

impl Setup {
    pub fn new() -> Self {
        Self {
            size: (1190., 800.),
            scale: 1.,
            theme: crate::theme(true),
        }
    }
    pub fn size(mut self, width: i32, height: i32) -> Self {
        self.size = (width as f32, height as f32);
        self
    }
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
}

pub struct Output {
    pub open_windows: Vec<(Window, Options)>,
    pub file_dialog: Option<(u64, FileDialog)>,
}

pub struct Harness<A> {
    pub app: A,
    setup: Setup,
    window: Window,
    mem: Memory,
    nodes: Vec<Node>,
}

impl<A: App> Harness<A> {
    pub fn with(setup: Setup, app: A) -> Self {
        Self {
            app,
            setup,
            window: Window::MAIN,
            mem: Memory::default(),
            nodes: Vec::new(),
        }
    }

    pub fn show(&mut self, window: Window) {
        self.window = window;
        self.mem = Memory::default();
        self.nodes.clear();
    }
    pub fn resize(&mut self, width: i32, height: i32) {
        self.setup.size = (width as f32, height as f32);
        self.frame();
    }
    pub fn frame(&mut self) -> Output {
        self.dispatch(Input::default())
    }
    fn dispatch(&mut self, input: Input) -> Output {
        let mut ui = Ui::new(
            &mut self.mem,
            input,
            self.setup.size,
            self.window,
            self.setup.theme,
            Waker::new(|| {}),
        );
        ui.scale = self.setup.scale;
        self.app.ui(&mut ui);
        let (nodes, commands, _) = ui.finish();
        self.nodes = nodes;
        Output {
            open_windows: commands.open_windows,
            file_dialog: commands.file_dialog,
        }
    }
    pub fn shortcut(&mut self, shortcut: Shortcut) -> Output {
        self.dispatch(Input {
            keys: vec![shortcut.key],
            shortcuts: vec![shortcut],
            command: shortcut.mods & 1 != 0,
            shift: shortcut.mods & 2 != 0,
            ..Default::default()
        })
    }
    pub fn key(&mut self, key: Key) -> Output {
        self.shortcut(Shortcut::new(key))
    }
    pub fn type_text(&mut self, text: &str) {
        let field = self
            .nodes
            .iter()
            .find(|n| {
                n.id == self.mem.focus
                    && matches!(n.kind, FIELD | MULTILINE)
                    && n.flags & DISABLED == 0
            })
            .expect("expected a focused, editable field");
        let mut value = Zeroizing::new(String::new());
        let range = if field.flags & MASK != 0 {
            let end = field.text.chars().count();
            Some((if field.select_all { 0 } else { end }, end))
        } else {
            if !field.select_all {
                value.push_str(&field.text);
            }
            None
        };
        value.push_str(text);
        self.dispatch(Input {
            edit: Some(Edit {
                id: field.id,
                range,
                value,
            }),
            ..Default::default()
        });
    }
    fn index(&self, role: Role, name: &str) -> usize {
        self.nodes
            .iter()
            .position(|n| {
                let label = if n.label.is_empty() {
                    &n.text
                } else {
                    &n.label
                };
                n.role == Some(role) && label == name
            })
            .unwrap_or_else(|| panic!("missing {role:?} {name:?} in {:?}", self.window))
    }
    pub fn get(&self, role: Role, name: &str) {
        self.index(role, name);
    }
    fn send_click(&mut self, index: usize, secondary: bool) -> Output {
        let node = &self.nodes[index];
        assert_eq!(
            node.flags & DISABLED,
            0,
            "cannot activate a disabled control"
        );
        let mut input = Input {
            pressed: true,
            ..Default::default()
        };
        if secondary {
            input.secondary = node.id;
        } else {
            input.click = node.id;
        }
        self.dispatch(input)
    }
    pub fn click(&mut self, role: Role, name: &str) -> Output {
        self.send_click(self.index(role, name), false)
    }
    pub fn secondary_click(&mut self, role: Role, name: &str) -> Output {
        self.send_click(self.index(role, name), true)
    }
    // A composite row often contains a title and a subtitle. Find the
    // innermost interactive ancestor of the visible title, in preorder.
    pub fn click_row(&mut self, title: &str, secondary: bool) -> Output {
        let flag = if secondary { CONTEXT } else { CLICK };
        let row = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == TEXT && n.text == title)
            .find_map(|(index, _)| {
                self.nodes[..index]
                    .iter()
                    .rposition(|parent| parent.end > index && parent.flags & flag != 0)
            })
            .unwrap_or_else(|| panic!("missing interactive row {title:?}"));
        self.send_click(row, secondary)
    }
    pub fn choose(&mut self, id: u64, path: PathBuf) {
        self.dispatch(Input {
            file_dialog: Some((id, vec![path])),
            ..Default::default()
        });
    }
    pub fn drop_on(&mut self, button: &str, path: PathBuf) {
        let index = self.index(Role::Button, button);
        // Supply the native hit-test result for the button's ancestor chain.
        // Dropping elsewhere must not count as a hit on the attachment zone.
        let rect = Rect {
            x: 0.,
            y: 0.,
            w: 80.,
            h: 30.,
        };
        for n in &self.nodes[..=index] {
            if n.end > index {
                self.mem.bounds.insert(n.id, rect);
            }
        }
        self.dispatch(Input {
            pointer: Some((40., 15.)),
            dropped: vec![path],
            ..Default::default()
        });
    }
    pub fn drag_split(&mut self, delta: f32) {
        let handle = self
            .nodes
            .iter()
            .find(|n| n.flags & DRAG != 0)
            .expect("expected a resizable split");
        self.dispatch(Input {
            drag: Some((handle.id, delta)),
            ..Default::default()
        });
    }
    pub fn expire_toast(&mut self) {
        if let Some((time, _, _)) = &mut self.mem.toast {
            *time -= Duration::from_secs(6);
        }
        self.frame();
    }

    /// Check the exact flattened tree consumed by Blood. Keep vault text and
    /// generated credentials out of assertion output and snapshots on disk.
    pub fn assert_scene(&self, name: &str) {
        assert!(!self.nodes.is_empty(), "empty scene {name}");
        let mut ends = Vec::new();
        let mut ids = HashSet::new();
        for (index, node) in self.nodes.iter().enumerate() {
            while ends.last() == Some(&index) {
                ends.pop();
            }
            let parent_end = ends.last().copied().unwrap_or(self.nodes.len());
            assert!(
                index < node.end && node.end <= parent_end,
                "{name}: invalid subtree at {index}"
            );
            if node.end > index + 1 {
                ends.push(node.end);
            }
            if node.role.is_some() {
                assert!(
                    ids.insert(node.id),
                    "{name}: duplicate control ID at {index}"
                );
            }
        }
    }
    pub fn assert_window_frame(&self, radius: i32) {
        self.assert_scene("vault");
        let frame = &self.nodes[0];
        assert_eq!((frame.kind, frame.w, frame.h), (COLUMN, FILL, FILL));
        assert_eq!(frame.radius, radius as u64);
        assert_eq!(frame.stroke, 1);
        assert_ne!(frame.border.0 & 255, 0);
        self.get(Role::Button, "鎖定全部  Ctrl+L");
    }
    pub fn assert_edit_footer(&self) {
        let save = self.index(Role::Button, "儲存");
        let lock = self.index(Role::Button, "鎖定全部  Ctrl+L");
        let row = self.nodes[..save]
            .iter()
            .rev()
            .find(|n| n.end > save && n.kind == ROW)
            .expect("editor footer");
        let overlay = self.nodes[..lock]
            .iter()
            .rev()
            .find(|n| n.end > lock && n.kind == OVERLAY)
            .expect("lock overlay");
        let (w, h) = self.setup.size;
        assert!(overlay.y as f32 > h - 50.);
        assert!(
            row.pad[3] as f32 > w - overlay.x as f32,
            "editor must reserve space for lock"
        );
    }
}

#[test]
fn masked_input_edits_unicode_without_exporting_the_plaintext() {
    let mut app = crate::Bloodwarden::new();
    app.server = 4;
    app.locked = true;
    let mut h = Harness::with(Setup::new(), app);
    h.frame();
    h.type_text("猫☀");
    h.type_text("🌱");
    let field = h.index(Role::TextInput, crate::lang::tr("主密碼"));
    let id = h.nodes[field].id;
    assert!(h.app.password == "猫☀🌱");
    assert_eq!(h.nodes[field].text, "•••");
    assert_ne!(h.nodes[field].flags & MASK, 0);
    h.dispatch(Input {
        edit: Some(Edit {
            id,
            range: Some((1, 2)),
            value: Zeroizing::new("月".into()),
        }),
        ..Default::default()
    });
    assert!(h.app.password == "猫月🌱");
    h.app.lock();
    h.dispatch(Input {
        edit: Some(Edit {
            id,
            range: None,
            value: Zeroizing::new("stale".into()),
        }),
        ..Default::default()
    });
    assert!(h.app.password.is_empty());
}

#[test]
fn tree_rows_align_and_disclosure_does_not_select_the_folder() {
    for dark in [false, true] {
        let theme = crate::theme(dark);
        let mut mem = Memory::default();
        let mut frame = |selected: &mut Option<u8>, click, disabled| {
            let mut ui = Ui::new(
                &mut mem,
                Input {
                    click,
                    ..Default::default()
                },
                (155., 300.),
                Window::MAIN,
                theme,
                Waker::new(|| {}),
            );
            ui.disabled = disabled;
            let mut tree = ui.tree(selected);
            tree.item(1, "Personal")
                .default_open(true)
                .children(|tree| {
                    tree.item(2, "Travel").show();
                });
            tree.item(3, "Work").show();
            ui.finish().0
        };
        let mut selected = Some(1);
        let nodes = frame(&mut selected, 0, false);
        let rows: Vec<_> = nodes
            .iter()
            .filter(|n| n.role == Some(Role::TreeItem))
            .collect();
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .all(|n| n.w == FILL && n.h == 34 && n.flags & CLICK != 0)
        );
        assert_eq!(rows[0].bg, theme.selection);
        assert_eq!(rows[0].pad[2], rows[2].pad[2]);
        assert_eq!(rows[1].pad[2], rows[0].pad[2] + 16);
        let toggle = &nodes[rows[0].end - 1];
        assert_eq!(toggle.role, Some(Role::Button));
        assert_ne!(toggle.flags & CLICK, 0);
        assert!(toggle.label.contains("Personal"));
        assert_eq!(toggle.text, IconName::ChevronDown.glyph());
        frame(&mut selected, rows[2].id, false);
        assert_eq!(selected, Some(3));
        let disabled = frame(&mut selected, toggle.id, true);
        assert!(disabled.iter().any(|n| n.label == "Travel"));
        let closed = frame(&mut selected, toggle.id, false);
        assert_eq!(selected, Some(3));
        assert!(!closed.iter().any(|n| n.label == "Travel"));
        assert!(
            closed
                .iter()
                .any(|n| n.id == toggle.id && n.text == IconName::ChevronRight.glyph())
        );
        let opened = frame(&mut selected, toggle.id, false);
        assert!(opened.iter().any(|n| n.id == rows[1].id));
    }
}

#[test]
fn escape_dismisses_one_popup_before_reaching_an_editor() {
    let mut mem = Memory {
        popup: 1,
        dialog: 2,
        ..Default::default()
    };
    for (popup, dialog, pressed) in [(0, 2, false), (0, 0, false), (0, 0, true)] {
        let input = Input {
            keys: vec![Key::Escape],
            shortcuts: vec![Shortcut::new(Key::Escape)],
            ..Default::default()
        };
        let ui = Ui::new(
            &mut mem,
            input,
            (960., 640.),
            Window::MAIN,
            crate::theme(true),
            Waker::new(|| {}),
        );
        assert_eq!(ui.key_pressed(Key::Escape), pressed);
        assert_eq!(ui.shortcut_pressed(Shortcut::new(Key::Escape)), pressed);
        assert_eq!((mem.popup, mem.dialog), (popup, dialog));
    }
}
