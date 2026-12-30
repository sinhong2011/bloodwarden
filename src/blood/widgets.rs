use super::*;

pub struct Response {
    pub(super) id: u64,
    pub(super) index: usize,
    pub(super) rect: Rect,
    pub(super) clicked: bool,
    changed: bool,
    focused: bool,
    blurred: bool,
    submitted: bool,
}
impl Response {
    pub fn clicked(&self) -> bool {
        self.clicked
    }
    pub fn changed(&self) -> bool {
        self.changed
    }
    pub fn focused(&self) -> bool {
        self.focused
    }
    pub fn submitted(&self) -> bool {
        self.submitted
    }
    pub fn lost_focus(&self) -> bool {
        self.blurred
    }
    pub fn rect(&self) -> Rect {
        self.rect
    }
}
pub struct Widget<'b, 'a> {
    pub(super) ui: &'b mut Ui<'a>,
    pub(super) i: usize,
}
fn dim(n: impl Into<f64>) -> u64 {
    n.into().round().clamp(0., 65534.) as u64
}
impl Input {
    pub fn edited(&self) -> bool {
        self.edit.is_some()
    }
}
impl<'a> Ui<'a> {
    // Scope and call site remain stable when a sibling appears or disappears.
    #[track_caller]
    pub(super) fn node(&mut self, kind: u64) -> Widget<'_, 'a> {
        let origin = hash((self.scope, kind, std::panic::Location::caller()));
        let count = self.counts.entry(origin).or_default();
        let id = hash((origin, *count));
        *count += 1;
        let i = self.nodes.len();
        let mut n = Node::default();
        n.id = id;
        n.kind = kind;
        n.end = i + 1;
        n.font = self.theme.font_size;
        n.fg = self.theme.foreground;
        if self.disabled {
            n.flags |= DISABLED
        }
        self.nodes.push(n);
        Widget { ui: self, i }
    }
    #[track_caller]
    pub fn row(&mut self) -> Widget<'_, 'a> {
        self.node(ROW)
    }
    #[track_caller]
    pub fn column(&mut self) -> Widget<'_, 'a> {
        self.node(COLUMN)
    }
    #[track_caller]
    pub fn card(&mut self) -> Widget<'_, 'a> {
        let t = self.theme;
        self.column()
            .w_fill()
            .rounded(14)
            .p(14)
            .gap(10)
            .bg(t.surface)
            .border(1, t.border)
    }
    #[track_caller]
    pub fn overlay(&mut self, place: Place) -> Widget<'_, 'a> {
        let mut w = self.node(OVERLAY);
        let n = w.n();
        if let Place::At(x, y) = place {
            n.x = x as i32;
            n.y = y as i32
        } else {
            n.x = -1;
            n.y = -1
        }
        w
    }
    #[track_caller]
    pub fn scroll(&mut self) -> Widget<'_, 'a> {
        self.node(SCROLL)
    }
    #[track_caller]
    pub fn text(&mut self, text: impl ToString) -> Widget<'_, 'a> {
        let mut w = self.node(TEXT);
        w.n().text = text.to_string();
        w
    }
    #[track_caller]
    pub fn heading(&mut self, text: impl ToString) -> Widget<'_, 'a> {
        self.text(text).text_size(20).font_bold()
    }
    #[track_caller]
    pub fn title(&mut self, text: impl ToString) -> Widget<'_, 'a> {
        self.text(text).text_size(23).font_bold()
    }
    #[track_caller]
    pub fn icon(&mut self, icon: IconName) -> Widget<'_, 'a> {
        let mut w = self.node(ICON);
        w.n().text = icon.glyph();
        w.square(16)
    }
    pub fn brand(&mut self, size: i32) {
        self.node(14).size(size, size).aria_label("Bloodwarden");
    }
    pub fn spacer(&mut self) {
        if self.parent == ROW {
            self.node(SPACE).w_fill().h(1);
        } else {
            self.node(SPACE).w(1).h_fill();
        }
    }
    pub fn separator(&mut self) {
        let color = self.theme.border;
        if self.parent == ROW {
            self.column().w(1).h(18).bg(color);
        } else {
            self.row().w_fill().h(1).bg(color);
        }
    }
    pub fn ring(&mut self, size: i32, portion: f32, color: Color, track: Color) {
        self.node(RING)
            .size(size, size)
            .bg(track)
            .text_color(color)
            .n()
            .value = (portion.clamp(0., 1.) * 1000.) as u64;
    }
    pub fn splitter(&mut self) -> f32 {
        let t = self.theme;
        let mut w = self
            .column()
            .w(7)
            .h_fill()
            .rounded(3)
            .hover(|s| s.bg(t.ring.alpha(0.35)));
        let n = w.n();
        n.flags |= DRAG;
        n.label = crate::lang::localized!("調整側欄寬度", "Resize sidebar", "调整侧栏宽度");
        let id = n.id;
        self.input
            .drag
            .filter(|(k, _)| *k == id)
            .map_or(0., |(_, d)| d)
    }
    pub fn spinner(&mut self) -> Widget<'_, 'a> {
        self.request_repaint_after(Duration::from_millis(120));
        let t = self.theme;
        let mut w = self.node(RING).size(18, 18).text_color(t.ring).bg(t.muted);
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        w.n().value = 160 + (ms % 900) as u64 * 7 / 8;
        w
    }
    pub fn badge(&mut self, text: impl ToString) -> Widget<'_, 'a> {
        let t = self.theme;
        self.text(text)
            .font_medium()
            .text_sm()
            .rounded(8)
            .bg(t.selection)
            .px(7)
            .py(3)
    }
    pub fn sidebar_label(&mut self, label: &str) {
        self.text(label)
            .muted()
            .text_sm()
            .font_medium()
            .px(9)
            .pt(10)
            .pb(4);
    }
    #[track_caller]
    pub fn button(&mut self, text: impl ToString) -> Widget<'_, 'a> {
        let t = self.theme;
        let mut w = self
            .node(BUTTON)
            .h(t.control_height)
            .px(12)
            .rounded(t.radius as i32)
            .bg(t.secondary)
            .text_color(t.secondary_foreground);
        let n = w.n();
        n.flags |= CLICK | CENTER | CROSS;
        n.text = text.to_string();
        n.label = n.text.clone();
        n.role = Some(Role::Button);
        w
    }
    #[track_caller]
    pub fn text_input(&mut self, value: &mut String) -> Widget<'_, 'a> {
        let t = self.theme;
        let mut w = self
            .node(FIELD)
            .h(t.control_height)
            .w(178)
            .px(9)
            .bg(t.surface)
            .border(1, t.border)
            .rounded(t.radius as i32);
        let id = w.n().id;
        let mut changed = false;
        if !w.ui.disabled {
            if let Some(edit) = w.ui.input.edit.as_ref().filter(|e| e.id == id) {
                if let Some((start, end)) = edit.range {
                    // Blood edits a display string of bullets. Only the inserted
                    // text crosses the boundary, with Unicode scalar indices.
                    let byte = |idx| {
                        value
                            .char_indices()
                            .nth(idx)
                            .map_or(value.len(), |(p, _)| p)
                    };
                    if start <= end && end <= value.chars().count() {
                        value.replace_range(byte(start)..byte(end), &edit.value);
                        changed = true;
                    }
                } else {
                    value.zeroize();
                    value.push_str(&edit.value);
                    changed = true;
                }
            }
            if w.ui.input.click == hash((id, "clear")) {
                value.zeroize();
                changed = true;
                w.ui.mem.focus = id;
                w.n().flags |= FOCUS;
            }
        }
        let n = w.n();
        n.text = value.clone();
        n.changed = changed;
        n.role = Some(Role::TextInput);
        w
    }
    #[track_caller]
    pub fn textarea(&mut self, value: &mut String) -> Widget<'_, 'a> {
        self.text_input(value).multiline(4)
    }
    pub fn focus(&mut self, r: &Response) {
        self.mem.focus = r.id;
        self.nodes[r.index].flags |= FOCUS;
    }
    pub fn select_text(&mut self, r: &Response, _range: std::ops::Range<usize>) {
        self.nodes[r.index].select_all = true
    }
    pub fn scroll_to_row(&mut self, r: &Response, row: usize) {
        let n = &mut self.nodes[r.index];
        let height = r.rect.h.max(180.) as usize;
        let target = (row * n.row_height).saturating_sub(height / 3);
        n.scroll = target as u64 + 1;
        self.mem.offsets.insert(n.id, target);
        self.request_repaint();
    }
    pub fn scroll_to_end(&mut self, r: &Response) {
        self.nodes[r.index].scroll = 1_000_000
    }
}
pub struct Hover(Color);
impl Hover {
    pub fn bg(self, c: Color) -> Self {
        Self(c)
    }
}
impl<'a> Widget<'_, 'a> {
    pub(super) fn n(&mut self) -> &mut Node {
        &mut self.ui.nodes[self.i]
    }
    pub fn w(mut self, w: impl Into<f64>) -> Self {
        self.n().w = dim(w);
        self
    }
    pub fn h(mut self, h: impl Into<f64>) -> Self {
        self.n().h = dim(h);
        self
    }
    pub fn w_fill(mut self) -> Self {
        self.n().w = FILL;
        self
    }
    pub fn h_fill(mut self) -> Self {
        self.n().h = FILL;
        self
    }
    pub fn fill(self) -> Self {
        self.h_fill().w_fill()
    }
    pub fn min_h(mut self, h: impl Into<f64>) -> Self {
        self.n().h = self.n().h.max(dim(h));
        self
    }
    pub fn max_w(mut self, w: i32) -> Self {
        if self.ui.available > w as f32 {
            self.n().w = dim(w)
        }
        self
    }
    pub fn size(self, w: i32, h: i32) -> Self {
        self.w(w).h(h)
    }
    pub fn square(mut self, side: i32) -> Self {
        self.n().font = dim(side);
        self.size(side, side)
    }
    pub fn rounded(mut self, r: i32) -> Self {
        self.n().radius = dim(r);
        self
    }
    pub fn gap(mut self, gap: i32) -> Self {
        self.n().gap = dim(gap);
        self
    }
    pub fn bg(mut self, c: Color) -> Self {
        self.n().bg = c;
        self
    }
    pub fn border(mut self, width: i32, c: Color) -> Self {
        self.n().border = c;
        self.n().stroke = dim(width);
        self
    }
    pub fn pt(mut self, v: i32) -> Self {
        self.n().pad[0] = dim(v);
        self
    }
    pub fn pb(mut self, v: i32) -> Self {
        self.n().pad[1] = dim(v);
        self
    }
    pub fn pl(mut self, v: i32) -> Self {
        self.n().pad[2] = dim(v);
        self
    }
    pub fn pr(mut self, v: i32) -> Self {
        self.n().pad[3] = dim(v);
        self
    }
    pub fn px(self, v: i32) -> Self {
        self.pl(v).pr(v)
    }
    pub fn py(self, v: i32) -> Self {
        self.pt(v).pb(v)
    }
    pub fn p(self, v: i32) -> Self {
        self.px(v).py(v)
    }
    pub fn my(self, v: i32) -> Self {
        self.py(v)
    }
    fn flag(mut self, f: u64) -> Self {
        self.n().flags |= f;
        self
    }
    // Only a navigation change remounts the pane. Repaints, typing, timers
    // and a new selection in the list keep their control identities.
    pub fn pane(mut self, route: impl Hash) -> Self {
        let n = self.n();
        n.id = hash((n.id, route));
        n.flags |= PANE_ENTER;
        self
    }
    pub fn items_center(self) -> Self {
        self.flag(CROSS)
    }
    pub fn center(self) -> Self {
        self.flag(CROSS | CENTER)
    }
    pub fn drag_window(mut self) -> Self {
        self.n().drag_window = true;
        self
    }
    pub fn hover(mut self, style: impl FnOnce(Hover) -> Hover) -> Self {
        if self.ui.mem.hover == self.ui.nodes[self.i].id {
            let bg = self.n().bg;
            self.n().bg = style(Hover(bg)).0
        }
        self
    }
    pub fn text_color(mut self, c: Color) -> Self {
        self.n().fg = c;
        self
    }
    pub fn text_size(mut self, v: impl Into<f64>) -> Self {
        self.n().font = dim(v);
        self
    }
    pub fn text_sm(mut self) -> Self {
        self.n().font = dim(self.ui.theme.font_size_sm);
        self
    }
    pub fn font_bold(self) -> Self {
        self.flag(BOLD)
    }
    pub fn font_medium(self) -> Self {
        self.flag(BOLD)
    }
    pub fn font_semibold(self) -> Self {
        self.flag(BOLD)
    }
    pub fn muted(mut self) -> Self {
        self.n().fg = self.ui.theme.muted_foreground;
        self
    }
    pub fn mono(self) -> Self {
        self.flag(MONO)
    }
    pub fn tabular_nums(self) -> Self {
        self.mono()
    }
    pub fn text_align(self, align: Align) -> Self {
        match align {
            Align::Center => self.flag(CENTER),
            Align::End => self.flag(4096),
            _ => self,
        }
    }
    pub fn truncate(self) -> Self {
        self.flag(TRUNCATE)
    }
    pub fn line_clamp(mut self, lines: i32) -> Self {
        self.n().h = (self.n().font + 5) * lines as u64;
        self.flag(WRAP)
    }
    pub fn aria_label(mut self, label: impl ToString) -> Self {
        self.n().label = label.to_string();
        self
    }
    pub fn tooltip(mut self, t: impl ToString) -> Self {
        self.n().tooltip = t.to_string();
        self
    }
    pub fn placeholder(mut self, t: impl ToString) -> Self {
        self.n().hint = t.to_string();
        self
    }
    pub fn icon(mut self, i: IconName) -> Self {
        self.n().icon = Some(i);
        self
    }
    pub fn icon_end(mut self, i: IconName) -> Self {
        self.n().tail = Some(i);
        self
    }
    pub fn icon_only(mut self) -> Self {
        let h = self.n().h;
        self.n().w = h;
        self.n().icon_only = true;
        self.px(0)
    }
    pub fn badge(mut self, count: usize) -> Self {
        self.n().badge = count.to_string();
        self
    }
    pub fn small(mut self) -> Self {
        if self.n().icon_only {
            self.n().w = 28
        }
        let px = if self.n().icon_only { 0 } else { 8 };
        self.h(28).px(px).text_size(13)
    }
    pub fn large(self) -> Self {
        self.h(40).text_size(15)
    }
    pub fn unframed(self) -> Self {
        self.bg(Color(0)).border(0, Color(0)).px(1)
    }
    pub fn ghost(self) -> Self {
        self.bg(Color(0))
    }
    pub fn outline(self) -> Self {
        let c = self.ui.theme.border;
        self.ghost().border(1, c)
    }
    pub fn primary(self) -> Self {
        let t = self.ui.theme;
        self.bg(t.accent)
            .text_color(t.accent_foreground)
            .font_semibold()
    }
    pub fn danger(self) -> Self {
        let t = self.ui.theme;
        self.text_color(t.danger)
    }
    pub fn disabled(self, disabled: bool) -> Self {
        if disabled { self.flag(DISABLED) } else { self }
    }
    pub fn loading(mut self, busy: bool) -> Self {
        if busy {
            self.n().icon = Some(IconName::Refresh)
        }
        self.disabled(busy)
    }
    pub fn multiline(mut self, lines: i32) -> Self {
        self.n().kind = MULTILINE;
        self.h(14 + lines * 21)
    }
    pub fn password(mut self) -> Self {
        let id = self.n().id;
        if self.ui.input.click == hash((id, "reveal")) && !self.ui.mem.reveal.remove(&id) {
            self.ui.mem.reveal.insert(id);
        }
        if !self.ui.mem.reveal.contains(&id) {
            let n = self.n();
            let count = n.text.chars().count();
            n.text.zeroize();
            n.text = "•".repeat(count);
            n.flags |= MASK;
        } else {
            self.n().flags |= 8192;
        }
        self
    }
    pub fn revealable(mut self) -> Self {
        let mask = self.n().flags & MASK != 0;
        self.n().tail = Some(if mask {
            IconName::Eye
        } else {
            IconName::EyeOff
        });
        self
    }
    pub fn clearable(mut self) -> Self {
        if !self.n().text.is_empty() {
            self.n().tail = Some(IconName::Close)
        }
        self
    }
    pub fn autofocus(mut self) -> Self {
        let id = self.n().id;
        if !self.ui.mem.seen.contains(&id) && self.n().flags & DISABLED == 0 {
            self.ui.mem.focus = id;
            self.n().flags |= FOCUS;
        }
        self
    }
    pub fn shortcut(mut self, s: Shortcut) -> Self {
        if let Key::Char(c) = s.key {
            self.n().badge = format!(
                "Ctrl+{}{}",
                if s.mods & 2 != 0 { "Shift+" } else { "" },
                c.to_ascii_uppercase()
            );
        }
        self
    }
    pub fn response(self) -> Response {
        let n = &self.ui.nodes[self.i];
        let id = n.id;
        let on = n.flags & DISABLED == 0;
        let clicked = on && self.ui.input.click == id;
        if clicked && n.role == Some(Role::MenuItem) {
            self.ui.mem.popup = 0
        }
        Response {
            id,
            index: self.i,
            rect: self.ui.mem.bounds.get(&id).copied().unwrap_or_default(),
            clicked,
            submitted: on && self.ui.mem.focus == id && self.ui.key_pressed(Key::Enter),
            changed: on && n.changed,
            focused: on && self.ui.mem.focus == id,
            blurred: self.ui.input.blurred == id,
        }
    }
    pub fn clicked(self) -> bool {
        self.response().clicked()
    }
    pub fn changed(self) -> bool {
        self.response().changed()
    }
    pub fn submitted(self) -> bool {
        self.response().submitted()
    }
    pub fn children<T>(self, f: impl FnOnce(&mut Ui<'a>) -> T) -> T {
        let ui = self.ui;
        let n = &ui.nodes[self.i];
        let old = (ui.scope, ui.disabled, ui.available, ui.parent);
        ui.scope = n.id;
        ui.disabled = n.flags & DISABLED != 0;
        ui.parent = n.kind;
        let width = if n.w != 0 && n.w != FILL {
            n.w as f32
        } else {
            ui.mem.bounds.get(&n.id).map_or(ui.available, |r| r.w)
        };
        ui.available = (width - (n.pad[2] + n.pad[3]) as f32).max(1.);
        let result = f(ui);
        (ui.scope, ui.disabled, ui.available, ui.parent) = old;
        ui.nodes[self.i].end = ui.nodes.len();
        result
    }
    pub fn children_with_response<T>(mut self, f: impl FnOnce(&mut Ui<'a>) -> T) -> (T, Response) {
        self.n().flags |= CLICK;
        let i = self.i;
        let result = Widget { ui: self.ui, i }.children(f);
        (result, self.response())
    }
}
