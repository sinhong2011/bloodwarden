use super::{
    widgets::{Response, Widget},
    *,
};

pub struct Segments<'b, 'a, T> {
    ui: &'b mut Ui<'a>,
    value: &'b mut T,
    fill: bool,
    small: bool,
    label: String,
}
impl<T: PartialEq> Segments<'_, '_, T> {
    pub fn w_fill(mut self) -> Self {
        self.fill = true;
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn aria_label(mut self, s: &str) -> Self {
        self.label = s.into();
        self
    }
    pub fn children(self, f: impl FnOnce(&mut Self)) -> bool
    where
        T: Clone,
    {
        let previous = self.value.clone();
        let start = self.ui.nodes.len();
        let t = self.ui.theme;
        let mut row = self
            .ui
            .row()
            .p(3)
            .gap(3)
            .bg(t.muted)
            .rounded(10)
            .aria_label(self.label);
        if self.fill {
            row = row.w_fill()
        }
        let scope = row.n().id;
        let prev = std::mem::replace(&mut self.ui.scope, scope);
        let mut group = Self {
            label: String::new(),
            ..self
        };
        f(&mut group);
        group.ui.scope = prev;
        group.ui.nodes[start].end = group.ui.nodes.len();
        *group.value != previous
    }
    pub fn item(&mut self, value: T, label: &str) {
        let t = self.ui.theme;
        let selected = *self.value == value;
        let mut button = self.ui.button(label).small().rounded(7);
        if self.small {
            button = button.h(22).text_size(12)
        }
        if self.fill {
            button = button.w_fill()
        }
        if selected {
            button = button
                .bg(t.surface)
                .text_color(t.ring)
                .font_semibold()
                .border(1, t.border)
        } else {
            button = button.ghost().muted()
        }
        if button.clicked() {
            *self.value = value
        }
    }
}
pub struct TreeUi<'b, 'a, T> {
    ui: &'b mut Ui<'a>,
    selected: &'b mut Option<T>,
    depth: i32,
}
pub struct Branch<'c, 'b, 'a, T> {
    tree: &'c mut TreeUi<'b, 'a, T>,
    key: T,
    label: String,
    icon: IconName,
    open: bool,
}
impl<'b, 'a, T: PartialEq + Hash> TreeUi<'b, 'a, T> {
    pub fn ui(&mut self) -> &mut Ui<'a> {
        self.ui
    }
    pub fn children(&mut self, f: impl FnOnce(&mut Self)) {
        f(self)
    }
    pub fn item(&mut self, key: T, label: &str) -> Branch<'_, 'b, 'a, T> {
        Branch {
            tree: self,
            key,
            label: label.into(),
            icon: IconName::Folder,
            open: false,
        }
    }
}
impl<'b, 'a, T: PartialEq + Hash> Branch<'_, 'b, 'a, T> {
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = value;
        self
    }
    pub fn show(self) -> Response {
        self.draw(false, |_| {})
    }
    pub fn children(self, children: impl FnOnce(&mut TreeUi<'b, 'a, T>)) -> Response {
        self.draw(true, children)
    }
    fn draw(self, branch: bool, children: impl FnOnce(&mut TreeUi<'b, 'a, T>)) -> Response {
        let TreeUi {
            ui,
            selected,
            depth,
        } = self.tree;
        let token = hash((ui.group, &self.key, "folder"));
        let mut open = self.open ^ ui.mem.expanded.contains(&token);
        let r = ui.key(token, |ui| {
            // Indent the contents, keeping the same full-width hit area as other
            // navigation rows. Reserve space for a title even in a narrow pane.
            let indent = (*depth * 16).min((ui.available as i32 - 112).clamp(32, 96));
            let mut row = ui
                .nav(&self.label, selected.as_ref() == Some(&self.key))
                .icon(self.icon)
                .pl(10 + indent);
            row.n().role = Some(Role::TreeItem);
            if branch {
                let disclosure = row.n().child_id("tail");
                if !row.ui.disabled && row.ui.input.click == disclosure {
                    open = !open;
                    if !row.ui.mem.expanded.remove(&token) {
                        row.ui.mem.expanded.insert(token);
                    }
                }
                row = row.pr(4).icon_end(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                });
            }
            row.response()
        });
        if r.clicked {
            **selected = Some(self.key)
        }
        if branch && open {
            *depth += 1;
            children(self.tree);
            self.tree.depth -= 1;
        }
        r
    }
}
pub struct List<'b, 'a> {
    ui: &'b mut Ui<'a>,
    count: usize,
    height: usize,
}
impl<'a> List<'_, 'a> {
    pub fn show(
        self,
        key: impl Fn(usize) -> uuid::Uuid,
        mut draw: impl FnMut(&mut Ui<'a>, usize),
    ) -> Response {
        let mut scroll = self.ui.scroll().fill().gap(2);
        let id = scroll.n().id;
        scroll.n().row_height = self.height;
        let mut r = scroll.response();
        let offset = self.ui.mem.offsets.get(&id).copied().unwrap_or_default();
        let first = (offset / self.height)
            .saturating_sub(4)
            .min(self.count.saturating_sub(1));
        let end = (first + (self.ui.size.1 as usize / self.height) + 10).min(self.count);
        let remaining = self.count - end;
        let mut container = Widget {
            ui: self.ui,
            i: r.index,
        };
        container.n().flags &= !CLICK;
        container.children(|ui| {
            if first > 0 {
                ui.column().w_fill().n().h = (self.height * first - 2) as u64;
            }
            for i in first..end {
                ui.key(key(i), |ui| draw(ui, i));
            }
            if remaining > 0 {
                ui.column().w_fill().n().h = (self.height * remaining - 2) as u64;
            }
        });
        if r.rect.h == 0. {
            r.rect.h = self.ui.size.1 - 160.
        }
        r
    }
}
pub struct Toast<'b> {
    t: Theme,
    ink: &'b mut Color,
}
impl Toast<'_> {
    pub fn success(self) {
        *self.ink = self.t.success
    }
    pub fn danger(self) {
        *self.ink = self.t.danger
    }
}
pub(super) struct PopupPress {
    popup: u64,
    trigger: u64,
    x: f32,
    y: f32,
}

impl Memory {
    // The backdrop owns the click. Only an explicitly registered, visible
    // primary trigger may replace a menu. Never synthesize an action click.
    fn popup_target(&self, nodes: &[Node], x: f32, y: f32) -> Option<u64> {
        let hit = |n: &Node| self.bounds.get(&n.id).is_some_and(|r| r.contains(x, y));
        let panel = hash((self.popup, "popup"));
        if self.popup == 0 || self.dialog != 0 {
            return None;
        }
        // The status bar is a passive overlay with its own menu buttons.
        // Do not reach through it to a visually covered row in the vault.
        let mut scope = 0..nodes.len();
        let mut mounted = false;
        for (i, n) in nodes.iter().enumerate().filter(|(_, n)| n.kind == OVERLAY) {
            if n.backdrop != 0 {
                if n.id != panel || n.backdrop != 1 || hit(n) {
                    return None;
                }
                mounted = true;
            } else if hit(n) {
                scope = i + 1..n.end;
            }
        }
        if !mounted {
            return None;
        }
        let i = scope.rfind(|&i| {
            let n = &nodes[i];
            (n.flags & (CLICK | DRAG | CONTEXT) != 0
                || matches!(n.kind, FIELD | MULTILINE | SLIDER))
                && hit(n)
        })?;
        let n = &nodes[i];
        if !n.menu_trigger || n.flags & DISABLED != 0 || n.id == self.popup {
            return None;
        }
        // Scrolled-out controls still have layout rectangles. A control
        // must be visible through each of its containing scroll viewports.
        if nodes[..i]
            .iter()
            .any(|p| p.end > i && matches!(p.kind, OVERLAY | SCROLL) && !hit(p))
        {
            return None;
        }
        Some(n.id)
    }

    pub(super) fn popup_pointer(
        &mut self,
        nodes: &[Node],
        input: &mut Input,
        down: bool,
        x: f32,
        y: f32,
    ) {
        if down {
            self.popup_press = self.popup_target(nodes, x, y).map(|trigger| PopupPress {
                popup: self.popup,
                trigger,
                x,
                y,
            });
        } else if let Some(start) = self.popup_press.take()
            && start.popup == self.popup
            && input.click == hash((self.popup, "popup"))
            && (start.x - x).abs() <= 4.
            && (start.y - y).abs() <= 4.
            && self.popup_target(nodes, x, y) == Some(start.trigger)
        {
            input.click = 0;
            self.popup = start.trigger;
        }
    }
}

pub struct Popup<'b, 'a> {
    ui: &'b mut Ui<'a>,
    id: u64,
    anchor: Rect,
    width: i32,
    top: bool,
    align: Align,
    modal: bool,
    title: String,
}
impl<'a> Popup<'_, 'a> {
    pub fn w(mut self, w: i32) -> Self {
        self.width = w;
        self
    }
    pub fn side(mut self, side: Side) -> Self {
        self.top = matches!(side, Side::Top);
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn title(mut self, t: &str) -> Self {
        self.title = t.into();
        self
    }
    pub fn children<T>(self, f: impl FnOnce(&mut Ui<'a>) -> T) -> Option<T> {
        let ui = self.ui;
        let active = if self.modal {
            &mut ui.mem.dialog
        } else {
            &mut ui.mem.popup
        };
        if *active != self.id {
            return None;
        }
        let id = hash((self.id, "popup"));
        if !self.modal && ui.input.click == id {
            *active = 0;
            return None;
        }
        let t = ui.theme;
        let width = (self.width as f32).min(ui.size.0 - 16.);
        let height = ui.mem.bounds.get(&id).map_or(220., |b| b.h);
        let x = match self.align {
            Align::Start => self.anchor.x,
            Align::End => self.anchor.right() - width,
            Align::Center => self.anchor.x + (self.anchor.w - width) * 0.5,
        };
        let y = if self.top || self.anchor.bottom() + height > ui.size.1 {
            self.anchor.y - height - 5.
        } else {
            self.anchor.bottom() + 5.
        };
        let place = if self.modal {
            Place::Center
        } else {
            Place::At(
                x.max(8.).min(ui.size.0 - width - 8.),
                y.min(ui.size.1 - height - 8.).max(8.),
            )
        };
        let mut overlay = ui
            .overlay(place)
            .w(width)
            .p(if self.modal { 20 } else { 7 })
            .gap(if self.modal { 12 } else { t.spacing as i32 })
            .bg(t.surface)
            .border(1, t.border)
            .rounded(13);
        overlay.n().id = id;
        overlay.n().backdrop = if self.modal { 2 } else { 1 };
        let index = overlay.i;
        let result = overlay.children(|ui| {
            if !self.title.is_empty() {
                ui.heading(self.title);
            }
            f(ui)
        });
        // A menu action can mount an editor in the same frame. Keep the
        // dismissed layer out of that frame so the new field can take focus.
        let active = if self.modal {
            ui.mem.dialog
        } else {
            ui.mem.popup
        };
        if active != self.id {
            ui.nodes.truncate(index);
            return Some(result);
        }
        // Never let long menus run off screen. Blood gives the child scroll
        // viewport the usable height when the menu exceeds the window.
        if !self.modal && height >= ui.size.1 - 16. {
            let limit = (ui.size.1 - 16.).max(80.) as u64;
            ui.nodes[index].h = limit;
            ui.nodes[index].scrollable = true;
        }
        Some(result)
    }
}
pub struct Section<'b, 'a> {
    ui: &'b mut Ui<'a>,
    label: String,
    menu: bool,
    icon: Option<IconName>,
}
impl<'a> Section<'_, 'a> {
    pub fn icon(mut self, i: IconName) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn children<T>(self, f: impl FnOnce(&mut Ui<'a>) -> T) -> Option<T> {
        let id = hash((self.ui.scope, &self.label));
        let open = self.ui.mem.expanded.contains(&id);
        let mut b = self
            .ui
            .button(self.label)
            .ghost()
            .w_fill()
            .icon_end(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            });
        b.n().flags &= !CENTER;
        if let Some(i) = self.icon {
            b = b.icon(i)
        }
        if self.menu {
            b.n().role = Some(Role::MenuItem);
        }
        let clicked = b.ui.input.click == b.ui.nodes[b.i].id;
        if clicked && !self.ui.mem.expanded.remove(&id) {
            self.ui.mem.expanded.insert(id);
        }
        (open ^ clicked).then(|| f(self.ui))
    }
}
impl<'a> Ui<'a> {
    pub fn toast(&mut self, text: impl ToString) -> Toast<'_> {
        let t = self.theme;
        let toast = self.mem.toast.insert((
            Instant::now() + Duration::from_millis(2800),
            text.to_string(),
            t.foreground,
        ));
        Toast {
            t,
            ink: &mut toast.2,
        }
    }
    pub fn list(&mut self, count: usize) -> List<'_, 'a> {
        List {
            ui: self,
            count,
            height: 58,
        }
    }
    pub fn segmented<'b, T>(&'b mut self, value: &'b mut T) -> Segments<'b, 'a, T> {
        Segments {
            ui: self,
            value,
            fill: false,
            small: false,
            label: String::new(),
        }
    }
    pub fn tree<'b, T>(&'b mut self, selected: &'b mut Option<T>) -> TreeUi<'b, 'a, T> {
        TreeUi {
            ui: self,
            selected,
            depth: 0,
        }
    }
    #[track_caller]
    fn nav(&mut self, label: &str, active: bool) -> Widget<'_, 'a> {
        let t = self.theme;
        let mut b = self.button(label).ghost().w_fill().px(10).h(34);
        b.n().flags &= !CENTER;
        b.n().flags |= TREE_MOTION;
        b.n().role = Some(Role::Link);
        if active {
            b = b.bg(t.selection).text_color(t.ring).font_semibold()
        }
        b
    }
    #[track_caller]
    pub fn sidebar_item<T: PartialEq>(
        &mut self,
        selected: &mut T,
        value: T,
        label: &str,
    ) -> Widget<'_, 'a> {
        let mut b = self.nav(label, *selected == value);
        let id = b.n().id;
        if b.ui.input.click == id && !b.ui.disabled {
            *selected = value;
            b.n().changed = true;
        }
        b
    }
    #[track_caller]
    pub fn checkbox(&mut self, value: &mut bool, label: &str) -> Widget<'_, 'a> {
        self.toggle(value, label, false)
    }
    #[track_caller]
    pub fn switch(&mut self, value: &mut bool, label: &str) -> Widget<'_, 'a> {
        self.toggle(value, label, true)
    }
    #[track_caller]
    fn toggle(&mut self, value: &mut bool, label: &str, switch: bool) -> Widget<'_, 'a> {
        let mut b = self.button(label).ghost().px(0).h(26);
        let id = b.n().id;
        if b.ui.input.click == id && !b.ui.disabled {
            *value = !*value;
            b.n().changed = true
        }
        b.n().toggle = if switch { 1 } else { 3 } + u64::from(*value);
        b.n().role = Some(if switch { Role::Switch } else { Role::CheckBox });
        b
    }
    pub fn slider(
        &mut self,
        value: &mut usize,
        r: std::ops::RangeInclusive<usize>,
    ) -> Widget<'_, 'a> {
        let (min, max) = r.into_inner();
        let width = self.available.max(120.).min(self.size.0) as i32;
        let mut b = self.node(SLIDER).w(width).h(26);
        b.n().slider_steps = (max - min) as u64;
        let id = b.n().id;
        if let Some((_, v)) = b.ui.input.slide.filter(|(i, _)| *i == id) {
            let next = min + ((max - min) * v.min(1000) as usize + 500) / 1000;
            b.n().changed = *value != next;
            *value = next;
        }
        b.n().value = (value.saturating_sub(min) * 1000 / (max - min).max(1)) as u64;
        b
    }
    #[track_caller]
    pub fn select<T: Clone + PartialEq, L: AsRef<str>>(
        &mut self,
        value: &mut T,
        options: &[(T, L)],
    ) -> Widget<'_, 'a> {
        let name = options
            .iter()
            .find(|(v, _)| v == value)
            .map_or("", |(_, s)| s.as_ref());
        let mut b = self.button(name).icon_end(IconName::ChevronDown).px(10);
        b.n().flags &= !CENTER;
        let r = b.response();
        let w = (r.rect.w as i32).max(210);
        let mut changed = false;
        self.dropdown_menu(&r).w(w).children(|ui| {
            let max = (ui.size.1 * 0.6).min(360.) as i32;
            let h = (options.len() as i32 * 34).min(max);
            ui.scroll().w_fill().h(h).gap(2).children(|ui| {
                for (k, label) in options {
                    let mut item = ui.menu_item(label.as_ref());
                    if k == value {
                        item = item.icon(IconName::Check)
                    }
                    if item.clicked() && k != value {
                        *value = k.clone();
                        changed = true
                    }
                }
            });
        });
        self.nodes[r.index].changed = changed;
        Widget {
            ui: self,
            i: r.index,
        }
    }
    pub fn collapsible(&mut self, label: &str) -> Section<'_, 'a> {
        Section {
            ui: self,
            label: label.into(),
            menu: false,
            icon: None,
        }
    }
    pub fn submenu(&mut self, label: &str) -> Section<'_, 'a> {
        Section {
            ui: self,
            label: label.into(),
            menu: true,
            icon: None,
        }
    }
    pub fn menu_item(&mut self, label: impl ToString) -> Widget<'_, 'a> {
        let mut b = self.button(label).ghost().px(8).w_fill().h(32);
        b.n().flags &= !CENTER;
        b.n().role = Some(Role::MenuItem);
        b
    }
    pub fn menu_separator(&mut self) {
        self.separator()
    }
    pub fn open_dialog(&mut self, key: impl Hash) {
        self.mem.dialog = hash(key)
    }
    pub fn close_dialog(&mut self) {
        self.mem.dialog = 0
    }
    pub fn dialog(&mut self, key: impl Hash) -> Popup<'_, 'a> {
        Popup {
            ui: self,
            id: hash(key),
            anchor: Rect::default(),
            width: 430,
            top: false,
            align: Align::Center,
            modal: true,
            title: String::new(),
        }
    }
    pub fn close_popover(&mut self) {
        self.mem.popup = 0
    }
    pub fn context_menu(&mut self, r: &Response) -> Popup<'_, 'a> {
        self.nodes[r.index].flags |= CONTEXT;
        self.menu(r, self.input.secondary == r.id)
    }
    pub fn dropdown_menu(&mut self, r: &Response) -> Popup<'_, 'a> {
        self.nodes[r.index].menu_trigger = true;
        self.menu(r, r.clicked)
    }
    pub fn popover(&mut self, r: &Response) -> Popup<'_, 'a> {
        self.dropdown_menu(r)
    }
    fn menu(&mut self, r: &Response, active: bool) -> Popup<'_, 'a> {
        if self.nodes[r.index].flags & DISABLED != 0 {
            if self.mem.popup == r.id {
                self.close_popover();
            }
        } else if active {
            self.mem.popup = if self.mem.popup == r.id { 0 } else { r.id };
        }
        Popup {
            ui: self,
            id: r.id,
            anchor: r.rect,
            width: 258,
            top: false,
            align: Align::Start,
            modal: false,
            title: String::new(),
        }
    }
}
