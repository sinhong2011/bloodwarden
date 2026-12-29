//! Lower compound controls into Blood rows and leaves, preserving interactive
//! IDs and recomputing the exclusive subtree limits for the wire format.
use super::*;
impl Node {
    fn child(&self, key: &str, kind: u64) -> Node {
        let mut n = Node::default();
        n.id = hash((self.id, key));
        n.kind = kind;
        n.font = self.font;
        n.fg = self.fg;
        n.flags = self.flags & (BOLD | DISABLED | MONO);
        n
    }
    fn glyph(&self, key: &str, i: IconName) -> Node {
        let mut n = self.child(key, ICON);
        n.text = i.glyph();
        n.font = if self.h <= 28 { 14 } else { 16 };
        n.w = n.font + 2;
        n.h = n.font + 4;
        n
    }
    fn expand(mut self, out: &mut Vec<Node>) {
        let field = matches!(self.kind, FIELD | MULTILINE);
        let button = self.kind == BUTTON && self.toggle == 0;
        if self.kind == TEXT && self.w == FILL && self.flags & TRUNCATE == 0 {
            self.flags |= WRAP
        }
        if !field
            && (!button || (self.icon.is_none() && self.tail.is_none() && self.badge.is_empty()))
        {
            self.end = out.len() + 1;
            out.push(self);
            return;
        }
        let root = out.len();
        let mut parts = Vec::with_capacity(4);
        let mut row = if field {
            let mut group = self.child("input", ROW);
            group.w = self.w;
            group.h = self.h;
            group.bg = self.bg;
            group.pad = self.pad;
            group.border = self.border;
            group.stroke = self.stroke;
            group.radius = self.radius;
            group.flags = CROSS | (self.flags & DISABLED);
            group
        } else {
            std::mem::take(&mut self)
        };
        row.kind = ROW;
        row.gap = 6;
        if let Some(icon) = if field { self.icon } else { row.icon } {
            let mut glyph = row.glyph("icon", icon);
            if field {
                glyph.fg = Color::hex(0x858896)
            }
            parts.push(glyph);
        }
        let mut tail = if field { self.tail } else { row.tail }.map(|i| row.glyph("tail", i));
        if field {
            if let Some(ref mut action) = tail {
                let reveal = !matches!(self.tail, Some(IconName::Close));
                let label = if reveal {
                    if self.flags & MASK != 0 {
                        crate::lang::localized!("顯示密碼", "Show password")
                    } else {
                        crate::lang::localized!("隱藏密碼", "Hide password")
                    }
                } else {
                    crate::lang::localized!("清除", "Clear")
                };
                action.id = hash((self.id, if reveal { "reveal" } else { "clear" }));
                action.flags |= CLICK;
                action.label = label.clone();
                action.tooltip = label;
                action.role = Some(Role::Button);
                action.w = 22;
                action.h = 24;
            }
            self.w = FILL;
            self.pad = [0; 4];
            self.bg = Color(0);
            self.stroke = 0;
            self.border = Color(0);
            parts.push(self);
        } else {
            if !row.icon_only && !row.text.is_empty() {
                let mut label = row.child("label", TEXT);
                label.text = std::mem::take(&mut row.text);
                if row.w != 0 && row.flags & CENTER == 0 {
                    label.w = FILL;
                    label.flags |= TRUNCATE
                }
                parts.push(label);
            }
            if !row.badge.is_empty() {
                let mut count = row.child("badge", TEXT);
                count.font = 12;
                count.text = std::mem::take(&mut row.badge);
                count.fg = count.fg.alpha(0.74);
                parts.push(count);
            }
        }
        if let Some(n) = tail {
            parts.push(n)
        }
        row.end = root + 1 + parts.len();
        out.push(row);
        for mut part in parts {
            part.end = out.len() + 1;
            out.push(part)
        }
    }
}
impl Ui<'_> {
    pub(super) fn finish(mut self) -> (Vec<Node>, Commands, Option<Duration>) {
        if let Some((until, msg, ink)) = self.mem.toast.clone() {
            if let Some(left) = until.checked_duration_since(Instant::now()) {
                self.request_repaint_after(left);
                let w = (self.size.0 - 30.).min(360.);
                let t = self.theme;
                self.overlay(Place::At((self.size.0 - w) / 2., self.size.1 - 76.))
                    .w(w)
                    .bg(t.surface)
                    .rounded(11)
                    .p(12)
                    .border(1, t.border)
                    .children(|ui| {
                        ui.text(msg)
                            .text_color(ink)
                            .text_align(Align::Center)
                            .w_fill();
                    });
            } else {
                self.mem.toast = None
            }
        }
        let mut out: Vec<Node> = Vec::with_capacity(self.nodes.len() * 2);
        let mut parents: Vec<(usize, usize)> = vec![];
        let count = self.nodes.len();
        for (index, mut node) in self.nodes.drain(..).enumerate() {
            while parents.last().is_some_and(|&(end, _)| end <= index) {
                let (_, k) = parents.pop().unwrap();
                out[k].end = out.len();
            }
            if node.end > index + 1 {
                parents.push((node.end, out.len()));
                node.end = count;
                out.push(node);
            } else {
                node.expand(&mut out)
            }
        }
        for (_, k) in parents {
            out[k].end = out.len()
        }
        self.mem.seen.clear();
        self.mem.seen.extend(out.iter().map(|n| n.id));
        let seen = &self.mem.seen;
        self.mem.bounds.retain(|k, _| seen.contains(k));
        self.mem.offsets.retain(|k, _| seen.contains(k));
        self.mem.reveal.retain(|k| seen.contains(k));
        if !seen.contains(&self.mem.focus) {
            self.mem.focus = 0;
        }
        if !seen.contains(&self.mem.popup) {
            self.mem.popup = 0;
        }
        if self.mem.dialog != 0 && !seen.contains(&hash((self.mem.dialog, "popup"))) {
            self.mem.dialog = 0;
        }
        (out, self.output, self.refresh)
    }
}
