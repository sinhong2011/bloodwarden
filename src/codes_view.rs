//! Dedicated full-page Verification Codes view (modeled on Triwarden's CodesPane).
use super::*;
use crate::{
    graphite::{edge, strong, tile},
    lang::tr,
};
use cpui::{CursorIcon, IconName as I, Key, Shortcut};
use std::collections::{BTreeMap, HashMap};

#[derive(Default, Clone, PartialEq, Eq)]
pub(crate) enum Filter {
    #[default]
    All,
    Recent,
    Personal,
    Org(String),
}

fn countdown_ring(ui: &mut Ui<'_>, size: i32, stroke: f32, left: u64, period: u64, warn: bool) {
    let t = ui.theme();
    let half = size as f32 / 2.0;
    let radius = half - stroke;
    let arc_color = if warn {
        t.warning
    } else {
        Color::hex(0x589cd6)
    };
    let track = t.muted_foreground.alpha(0.25);
    let frac = (left as f32 / period.max(1) as f32).clamp(0.0, 1.0);
    ui.canvas(size, size).paint(move |p| {
        p.circle((half, half), radius, stroke, track);
        let steps = 64usize;
        let point = |n: usize| {
            let a = std::f32::consts::TAU * frac * n as f32 / steps as f32;
            (half + radius * a.sin(), half - radius * a.cos())
        };
        for n in 0..steps {
            p.line(point(n), point(n + 1), stroke, arc_color);
        }
    });
}

fn dominant_period(items: &[&Item]) -> Option<(u64, u64)> {
    let mut counts: HashMap<u64, (usize, u64)> = HashMap::new();
    for item in items {
        if let Some((_, left, period)) = tools::otp(item.get("totp")) {
            let entry = counts.entry(period).or_insert((0, left));
            entry.0 += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(period, (count, _))| (*count, std::cmp::Reverse(*period)))
        .map(|(period, (_, left))| (left, period))
}

fn item_subtitle(item: &Item) -> &str {
    let user = item.get("username");
    if !user.is_empty() {
        return user;
    }
    let uri = item.get("uri");
    if !uri.is_empty() {
        return uri
            .strip_prefix("https://")
            .or_else(|| uri.strip_prefix("http://"))
            .unwrap_or(uri);
    }
    item.subtitle()
}

fn format_code(code: &str) -> String {
    if code.len() == 6 || code.len() == 8 {
        let mid = code.len() / 2;
        format!("{}  {}", &code[..mid], &code[mid..])
    } else {
        code.to_owned()
    }
}

impl Browser {
    pub(crate) fn codes_page(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        clip: &mut Clip,
        readonly: bool,
    ) -> Option<Change> {
        let t = ui.theme();
        let mut change = None;

        // Clear stale "copied" highlight after 1.4s.
        if let Some((_, at)) = self.codes_copied
            && at.elapsed() >= Duration::from_millis(1400)
        {
            self.codes_copied = None;
        }

        // All active items with TOTP secrets (used for shared countdown & org list).
        let all_live: Vec<&Item> = v
            .items
            .iter()
            .filter(|i| !i.deleted && !i.archived && !i.get("totp").is_empty())
            .collect();
        let shared = dominant_period(&all_live);

        // Collect unique organizations among code items.
        let mut org_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for item in &all_live {
            if !item.personal() && !item.org.is_empty() {
                *org_counts.entry(item.org.as_str()).or_default() += 1;
            }
        }
        let has_orgs = !v.local && !org_counts.is_empty();
        if let Filter::Org(ref name) = self.codes_filter
            && !org_counts.contains_key(name.as_str())
        {
            self.codes_filter = Filter::All;
        }

        // Filter by search query first (tags show counts matching current search, matching Triwarden).
        let base: Vec<&Item> = self.matches(v);
        let base_ids: std::collections::HashSet<Uuid> = base.iter().map(|i| i.id).collect();
        let recent_ids: Vec<Uuid> = self
            .codes_recent
            .iter()
            .copied()
            .filter(|id| base_ids.contains(id))
            .collect();

        // Filter by selected tag.
        let mut items: Vec<&Item> = match &self.codes_filter {
            Filter::All => base.clone(),
            Filter::Recent => recent_ids
                .iter()
                .filter_map(|id| base.iter().copied().find(|i| i.id == *id))
                .collect(),
            Filter::Personal => base.iter().copied().filter(|i| i.personal()).collect(),
            Filter::Org(org) => base
                .iter()
                .copied()
                .filter(|i| !i.personal() && i.org == *org)
                .collect(),
        };
        if self.codes_filter != Filter::Recent && self.search.trim().is_empty() {
            items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }

        let pinned: Vec<&Item> = items.iter().copied().filter(|i| i.favorite).collect();
        let rest: Vec<&Item> = items.iter().copied().filter(|i| !i.favorite).collect();

        ui.column().fill().gap(12).p(12).children(|ui| {
            // Top header bar: every control shares exact 32px height and 16px capsule radius.
            let mut pill_theme = t.with_radius(16);
            pill_theme.control_height = 32.0;
            pill_theme.border = edge(t);

            let mut search_theme = t.with_radius(16);
            search_theme.control_height = 30.0;
            search_theme.border = t.surface.alpha(0.0);
            search_theme.ring = t.ring.alpha(0.0);
            search_theme.accent = t.muted;

            ui.row()
                .w_fill()
                .h(32)
                .items_center()
                .gap(8)
                .children(|ui| {
                    if let Some((left, period)) = shared {
                        ui.row()
                            .h(32)
                            .px(10)
                            .gap(6)
                            .items_center()
                            .rounded(16)
                            .bg(strong(t))
                            .border(1, edge(t))
                            .children(|ui| {
                                countdown_ring(ui, 20, 2.5, left, period, left <= 5);
                                ui.text(format!("{left}s"))
                                    .text_sm()
                                    .font_medium()
                                    .tabular_nums(true)
                                    .tooltip(tr("倒數結束時會更新所有相同週期的驗證碼"))
                                    .text_color(if left <= 5 {
                                        t.warning
                                    } else {
                                        t.muted_foreground
                                    });
                            });
                    }

                    // Filter pills (32px height, 16px capsule radius)
                    ui.with_theme(pill_theme, |ui| {
                        let mut pill = |ui: &mut Ui<'_>,
                                        target: Filter,
                                        icon: I,
                                        label: &str,
                                        count: usize| {
                            let picked = self.codes_filter == target;
                            let text = format!("{label}  {count}");
                            let btn = ui.button(&text).icon(icon);
                            let clicked = if picked {
                                btn.primary().clicked()
                            } else {
                                btn.outline().clicked()
                            };
                            if clicked {
                                self.codes_filter = target;
                            }
                        };
                        pill(ui, Filter::All, I::Timer, tr("全部"), base.len());
                        pill(
                            ui,
                            Filter::Recent,
                            I::Refresh,
                            tr("最近使用"),
                            recent_ids.len(),
                        );
                        if has_orgs {
                            let personal_count = base.iter().filter(|i| i.personal()).count();
                            pill(
                                ui,
                                Filter::Personal,
                                I::User,
                                tr("個人保險庫"),
                                personal_count,
                            );
                            for org in org_counts.keys() {
                                let count = base
                                    .iter()
                                    .filter(|i| !i.personal() && i.org == *org)
                                    .count();
                                pill(ui, Filter::Org((*org).into()), I::Users, org, count);
                            }
                        }
                    });

                    ui.spacer();

                    // Search input (exact 32px height, 16px capsule radius, matching chrome)
                    let search = ui
                        .row()
                        .w(210)
                        .h(32)
                        .px(6)
                        .items_center()
                        .rounded(16)
                        .bg(strong(t))
                        .border(1, edge(t))
                        .children(|ui| {
                            ui.with_theme(search_theme, |ui| {
                                ui.text_input(&mut self.search)
                                    .unframed()
                                    .w_fill()
                                    .icon(I::Search)
                                    .clearable()
                                    .placeholder(tr("篩選驗證碼"))
                                    .aria_label(tr("篩選驗證碼"))
                                    .response()
                            })
                        });
                    if std::mem::take(&mut self.focus_search)
                        || ui.shortcut_pressed(Shortcut::command('f'))
                    {
                        ui.focus(&search);
                        ui.select_text(&search, 0..self.search.len());
                    }
                    if search.focused() && !self.search.is_empty() && ui.key_pressed(Key::Escape) {
                        self.search.clear();
                    }
                });

            // Scrollable grid of live code cards.
            let avail_w = ui.available_width().max(260.0);
            let cols = ((avail_w + 12.0) / 264.0).floor().clamp(1.0, 4.0) as usize;
            ui.scroll().fill().gap(14).pb(56).children(|ui| {
                if items.is_empty() {
                    ui.column().fill().center().gap(10).py(48).children(|ui| {
                        ui.icon(if !self.search.is_empty() {
                            I::Search
                        } else {
                            I::Timer
                        })
                        .size(32)
                        .text_color(t.muted_foreground);
                        ui.heading(if !self.search.is_empty() {
                            tr("沒有符合的項目")
                        } else if self.codes_filter == Filter::Recent {
                            tr("尚無最近使用的驗證碼")
                        } else {
                            tr("還沒有動態驗證碼")
                        });
                        if self.search.is_empty() {
                            ui.text(if self.codes_filter == Filter::Recent {
                                tr("點擊任一張驗證碼卡片複製後，會顯示在這裡。")
                            } else {
                                tr("在登入項目中加入一次性密碼金鑰後，驗證碼會顯示在這裡。")
                            })
                            .text_sm()
                            .muted();
                        } else if ui.button(tr("清除搜尋")).clicked() {
                            self.search.clear();
                        }
                    });
                } else {
                    if !pinned.is_empty() {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(I::Star).size(13).text_color(t.warning);
                            ui.text(tr("我的最愛")).font_semibold().text_sm();
                            ui.text(pinned.len().to_string())
                                .text_sm()
                                .muted()
                                .tabular_nums(true);
                        });
                        self.codes_grid(
                            ui,
                            v,
                            &pinned,
                            cols,
                            shared.map(|(_, p)| p),
                            clip,
                            readonly,
                            &mut change,
                        );
                        if !rest.is_empty() {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(6)
                                .pt(6)
                                .children(|ui| {
                                    ui.text(tr("所有驗證碼")).font_semibold().text_sm();
                                    ui.text(rest.len().to_string())
                                        .text_sm()
                                        .muted()
                                        .tabular_nums(true);
                                });
                        }
                    }
                    if !rest.is_empty() {
                        self.codes_grid(
                            ui,
                            v,
                            &rest,
                            cols,
                            shared.map(|(_, p)| p),
                            clip,
                            readonly,
                            &mut change,
                        );
                    }
                }
            });
        });

        change
    }

    #[allow(clippy::too_many_arguments)]
    fn codes_grid(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        items: &[&Item],
        cols: usize,
        shared_period: Option<u64>,
        clip: &mut Clip,
        readonly: bool,
        change: &mut Option<Change>,
    ) {
        let t = ui.theme();
        for row_items in items.chunks(cols) {
            ui.row().w_fill().gap(12).children(|ui| {
                for &item in row_items {
                    ui.key(item.id, |ui| {
                        let current = tools::otp(item.get("totp"));
                        let is_copied = self.codes_copied.is_some_and(|(id, _)| id == item.id);
                        let mut pin_clicked = false;
                        let mut open_clicked = false;
                        let border_color = if is_copied { t.ring } else { edge(t) };

                        let (_, card) = ui
                            .column()
                            .w_fill()
                            .p(15)
                            .gap(12)
                            .rounded(18)
                            .bg(strong(t))
                            .border(1, border_color)
                            .hover(|s| s.bg(t.foreground.alpha(0.14)))
                            .children_with_response(|ui| {
                                ui.row().w_fill().items_center().gap(10).children(|ui| {
                                    tile(ui, item, 32);
                                    ui.column().w_fill().gap(2).children(|ui| {
                                        ui.text(&item.name).font_semibold().w_fill().truncate();
                                        ui.text(item_subtitle(item))
                                            .text_sm()
                                            .muted()
                                            .w_fill()
                                            .truncate();
                                    });
                                    ui.icon(if is_copied { I::Check } else { I::Copy })
                                        .size(14)
                                        .text_color(if is_copied {
                                            t.success
                                        } else {
                                            t.muted_foreground
                                        });
                                    if !readonly && item.editable() {
                                        let label = if item.favorite {
                                            tr("移除最愛")
                                        } else {
                                            tr("加入最愛")
                                        };
                                        pin_clicked = ui
                                            .button(label)
                                            .icon(I::Star)
                                            .small()
                                            .ghost()
                                            .icon_only()
                                            .tooltip(label)
                                            .clicked();
                                    }
                                    open_clicked = ui
                                        .button(tr("開啟項目"))
                                        .icon(I::ChevronRight)
                                        .small()
                                        .ghost()
                                        .icon_only()
                                        .tooltip(tr("開啟項目"))
                                        .clicked();
                                });

                                ui.row()
                                    .w_fill()
                                    .h(40)
                                    .items_center()
                                    .gap(8)
                                    .children(|ui| {
                                        if let Some((code, left, period)) = &current {
                                            ui.spacer();
                                            ui.text(format_code(code))
                                                .text_size(26)
                                                .font_semibold()
                                                .tabular_nums(true)
                                                .text_color(if *left <= 5 {
                                                    t.warning
                                                } else {
                                                    t.foreground
                                                });
                                            ui.spacer();
                                            if shared_period != Some(*period) {
                                                countdown_ring(
                                                    ui,
                                                    32,
                                                    3.0,
                                                    *left,
                                                    *period,
                                                    *left <= 5,
                                                );
                                            }
                                        } else {
                                            ui.text(tr("無法產生驗證碼，請檢查金鑰格式"))
                                                .text_sm()
                                                .text_color(t.danger)
                                                .w_fill();
                                        }
                                    });
                            });

                        if card.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if !self.editing()
                            && let Some(cmd) = item_menu::menu(ui, &card, item, v.local, readonly)
                        {
                            *change = self.run_item_command(ui, clip, item, cmd);
                        }
                        if pin_clicked {
                            let mut updated = item.clone();
                            updated.favorite = !item.favorite;
                            *change = Some(Change::Save(Box::new(updated)));
                        } else if open_clicked {
                            self.page = Page::All;
                            self.search.clear();
                            self.select(Some(item.id));
                            self.reveal_selection = true;
                        } else if card.clicked()
                            && let Some((code, _, _)) = &current
                            && clip.try_copy(ui, code)
                        {
                            self.codes_copied = Some((item.id, Instant::now()));
                            self.codes_recent.retain(|id| *id != item.id);
                            self.codes_recent.insert(0, item.id);
                            self.codes_recent.truncate(50);
                        }
                    });
                }
                for _ in row_items.len()..cols {
                    ui.column().w_fill().children(|_| {});
                }
            });
        }
    }
}
