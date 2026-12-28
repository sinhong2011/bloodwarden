//! Dedicated full-page Password Health dashboard (modeled on Triwarden's WatchtowerView).
use super::*;
use crate::{
    graphite::{edge, strong, tile},
    health::Filter,
    lang::{localized, tr},
};
use cpui::IconName as I;
use std::collections::BTreeMap;

const FIRST_REUSE_GROUPS: usize = 8;

fn score_ring(ui: &mut Ui<'_>, score: f32) {
    let t = ui.theme();
    let pct = (score.clamp(0.0, 1.0) * 100.0).round() as u32;
    let color = if score > 0.9 {
        t.success
    } else if score > 0.7 {
        t.warning
    } else {
        t.danger
    };
    let track = t.muted_foreground.alpha(0.22);
    let frac = score.clamp(0.0, 1.0);
    ui.column().size(92, 92).center().children(|ui| {
        ui.canvas(92, 92).paint(move |p| {
            let center = (46.0, 46.0);
            let radius = 38.0;
            let stroke = 7.5;
            p.circle(center, radius, stroke, track);
            if frac > 0.001 {
                let steps = 80usize;
                let point = |n: usize| {
                    let a = std::f32::consts::TAU * frac * n as f32 / steps as f32;
                    (center.0 + radius * a.sin(), center.1 - radius * a.cos())
                };
                for n in 0..steps {
                    p.line(point(n), point(n + 1), stroke, color);
                }
            }
        });
    });
    // Overlay score text neatly beside/inside via a dedicated column in the header.
    let _ = pct;
}

fn issue_icon(filter: Filter) -> I {
    match filter {
        Filter::Breached => I::ShieldCheck,
        Filter::Reused | Filter::SamePassword(_) => I::Refresh,
        Filter::Weak => I::LockKeyhole,
        Filter::Http => I::Globe,
        Filter::TwoFactor => I::Timer,
        Filter::Expiring => I::CreditCard,
        Filter::Duplicate | Filter::SameLogin(_) => I::Copy,
        Filter::Old => I::Info,
        Filter::All => I::ShieldCheck,
    }
}

fn issue_color(filter: Filter, t: Theme) -> Color {
    match filter {
        Filter::Breached => t.danger,
        Filter::Reused | Filter::SamePassword(_) | Filter::Weak | Filter::Http | Filter::Expiring => {
            t.warning
        }
        Filter::TwoFactor => t.ring,
        Filter::Duplicate | Filter::SameLogin(_) | Filter::Old | Filter::All => t.muted_foreground,
    }
}

fn issue_advice(filter: Filter) -> &'static str {
    tr(match filter {
        Filter::Breached => "這些密碼曾出現在已知外洩紀錄中，請儘速至各網站更換。",
        Filter::Reused | Filter::SamePassword(_) => {
            "只要其中一個網站外洩，所有共用相同密碼的帳號都會暴露。請為每個網站設定獨立密碼。"
        }
        Filter::Weak => "過短或過於簡單的密碼容易被猜測，建議更換為更長的隨機密碼。",
        Filter::Http => "這些網站使用未加密的 http:// 連線，密碼可能以明文傳輸。",
        Filter::TwoFactor => "這些網站支援兩步驟驗證，建議開啟後將驗證碼金鑰存到這裡。",
        Filter::Expiring => "已到期或將在 60 天內到期，收到新卡後請更新到期日。",
        Filter::Duplicate | Filter::SameLogin(_) => {
            "相同網站與帳號被重複儲存了多筆，建議保留正確的一筆並合併或清理副本。"
        }
        Filter::Old => "已超過三年未更換。若為重要帳號，建議更新為新的獨立密碼。",
        Filter::All => "",
    })
}

fn host_of(item: &Item) -> &str {
    let uri = item.get("uri");
    uri.strip_prefix("https://")
        .or_else(|| uri.strip_prefix("http://"))
        .unwrap_or(uri)
        .split('/')
        .next()
        .unwrap_or("")
}

fn item_context(item: &Item, filter: Filter, date: chrono::NaiveDate) -> String {
    match filter {
        Filter::Breached => {
            let n = item.groups.breaches.unwrap_or(0);
            localized!("在洩漏紀錄中出現 {n} 次", "Seen {n} times in breaches")
        }
        Filter::Http => {
            let uri = item.get("uri");
            if !uri.is_empty() {
                uri.to_owned()
            } else {
                item.sites
                    .iter()
                    .find(|(u, _)| u.trim_start().to_ascii_lowercase().starts_with("http://"))
                    .map(|(u, _)| u.clone())
                    .unwrap_or_default()
            }
        }
        Filter::Expiring => {
            if let Some(expiry) = item.card_expiry() {
                if expiry < date {
                    localized!("付款卡已於 {expiry} 到期", "Card expired on {expiry}")
                } else {
                    localized!("付款卡將於 {expiry} 到期", "Card expires on {expiry}")
                }
            } else {
                item.subtitle().to_owned()
            }
        }
        Filter::Old => {
            let host = host_of(item);
            let since = item
                .password_since
                .map(|d| localized!("自 {d} 起未更換", "since {d}"))
                .unwrap_or_default();
            join_parts(&[host, &since])
        }
        Filter::Duplicate | Filter::SameLogin(_) => {
            let user = item.get("username");
            let host = host_of(item);
            let modified = item
                .modified
                .map(|m| {
                    let s = m
                        .and_utc()
                        .with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string();
                    localized!("修改於 {s}", "edited {s}")
                })
                .unwrap_or_default();
            join_parts(&[user, host, &modified])
        }
        _ => {
            let user = item.get("username");
            let host = host_of(item);
            let s = join_parts(&[user, host]);
            if s.is_empty() {
                item.subtitle().to_owned()
            } else {
                s
            }
        }
    }
}

fn join_parts(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ")
}

impl Browser {
    pub(crate) fn health_page(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        _clip: &mut Clip,
        readonly: bool,
    ) -> Option<Change> {
        let t = ui.theme();
        let btn_theme = t.with_radius(10);
        let date = health::today();
        let mut change = None;

        let logins: Vec<&Item> = v
            .items
            .iter()
            .filter(|i| !i.deleted && !i.archived && i.kind == 1 && !i.get("password").is_empty())
            .collect();
        let problem_count = v.items.iter().filter(|i| i.has_risk()).count();
        let score = if logins.is_empty() {
            1.0
        } else {
            (1.0 - problem_count as f32 / logins.len() as f32).clamp(0.0, 1.0)
        };
        let score_pct = (score * 100.0).round() as u32;
        let (done, total) = breach::coverage(v);

        ui.with_theme(btn_theme, |ui| {
            ui.scroll().fill().pb(60).children(|ui| {
            ui.column()
                .w_fill()
                .items_center()
                .px(20)
                .py(12)
                .children(|ui| {
                    ui.column().w_fill().max_w(760).gap(16).children(|ui| {
                        // Watchtower Header Card
                        ui.row()
                            .w_fill()
                            .items_center()
                            .p(20)
                            .gap(20)
                            .rounded(18)
                            .bg(strong(t))
                            .border(1, edge(t))
                            .children(|ui| {
                                score_ring(ui, score);
                                ui.column().w_fill().gap(6).children(|ui| {
                                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                                        ui.heading(tr("密碼健檢"));
                                        ui.badge(format!("{score_pct} / 100"));
                                    });
                                    ui.text(localized!(
                                        "{problem_count} / {} 筆登入資料需要注意。",
                                        "{problem_count} of {} logins need attention.",
                                        logins.len()
                                    ))
                                    .muted();

                                    ui.row()
                                        .w_fill()
                                        .items_center()
                                        .gap(10)
                                        .pt(4)
                                        .children(|ui| {
                                            if let Some((n, total)) = self.scan.progress() {
                                                ui.text(localized!(
                                                    "檢查中  {n} / {total}",
                                                    "Checking  {n} / {total}"
                                                ))
                                                .text_sm()
                                                .muted();
                                                if ui
                                                    .button(tr("停止"))
                                                    .small()
                                                    .outline()
                                                    .clicked()
                                                {
                                                    self.scan.cancel();
                                                }
                                            } else {
                                                let label = if done == 0 {
                                                    tr("檢查密碼洩漏")
                                                } else {
                                                    tr("再次檢查密碼洩漏")
                                                };
                                                if ui
                                                    .button(label)
                                                    .primary()
                                                    .small()
                                                    .icon(I::ShieldCheck)
                                                    .disabled(total == 0)
                                                    .clicked()
                                                {
                                                    self.reveal = false;
                                                    self.review = Some(review::Review::Breaches);
                                                }
                                                ui.text(if done == 0 {
                                                    tr("未檢查").to_string()
                                                } else {
                                                    localized!(
                                                        "已檢查 {done} / {total}",
                                                        "Checked {done} / {total}"
                                                    )
                                                })
                                                .text_sm()
                                                .muted();
                                            }
                                        });
                                    if self.scan.failed {
                                        ui.text(tr("本次查詢失敗，結果未更新。"))
                                            .text_color(t.warning)
                                            .text_sm()
                                            .w_fill();
                                    }
                                    ui.text(tr(
                                        "僅傳送密碼 SHA-1 雜湊的前 5 碼至 Have I Been Pwned，密碼絕不離開此裝置。",
                                    ))
                                    .text_sm()
                                    .muted()
                                    .w_fill();
                                });
                            });

                        // Active filter banner (when jumped from palette or item detail)
                        if self.audit != Filter::All {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .px(4)
                                .gap(10)
                                .children(|ui| {
                                    ui.text(self.audit.title()).font_semibold();
                                    ui.spacer();
                                    if ui
                                        .button(tr("顯示全部結果"))
                                        .small()
                                        .outline()
                                        .clicked()
                                    {
                                        self.audit = Filter::All;
                                    }
                                });
                        }

                        // Categorized Issue Cards
                        let categories: Vec<Filter> = if self.audit == Filter::All {
                            vec![
                                Filter::Breached,
                                Filter::Reused,
                                Filter::Weak,
                                Filter::Http,
                                Filter::TwoFactor,
                                Filter::Expiring,
                                Filter::Duplicate,
                                Filter::Old,
                            ]
                        } else {
                            vec![self.audit]
                        };

                        let mut any_card = false;
                        for cat in categories {
                            let mut items: Vec<&Item> = v
                                .items
                                .iter()
                                .filter(|i| cat.matches(i, date))
                                .collect();
                            if items.is_empty() {
                                continue;
                            }
                            any_card = true;

                            // Sort items sensibly per category (same ordering as main.rs)
                            match cat {
                                Filter::Breached => items
                                    .sort_by_key(|i| std::cmp::Reverse(i.groups.breaches)),
                                Filter::Expiring => items.sort_by_key(|i| i.card_expiry()),
                                Filter::Old => items.sort_by_key(|i| i.password_since),
                                Filter::Duplicate | Filter::SameLogin(_) => {
                                    items.sort_by_key(|i| {
                                        (
                                            i.groups.duplicate.map(|g| g.first),
                                            std::cmp::Reverse(i.modified),
                                        )
                                    });
                                }
                                Filter::Reused => items.sort_by_key(|i| {
                                    i.groups
                                        .reuse
                                        .map(|g| (std::cmp::Reverse(g.size), g.first))
                                }),
                                _ => {}
                            }

                            if cat == Filter::Reused {
                                self.reused_card(ui, v, &items, date, readonly, &mut change);
                            } else if cat == Filter::Duplicate {
                                self.duplicate_card(ui, v, &items, date, readonly, &mut change);
                            } else {
                                self.issue_card(ui, v, cat, &items, date, readonly, &mut change);
                            }
                        }

                        // Empty / All Clear states
                        if self.audit != Filter::All && !any_card {
                            ui.column()
                                .w_fill()
                                .p(24)
                                .center()
                                .gap(8)
                                .rounded(18)
                                .bg(strong(t))
                                .border(1, edge(t))
                                .children(|ui| {
                                    ui.icon(I::ShieldCheck)
                                        .size(28)
                                        .text_color(t.muted_foreground);
                                    ui.text(self.empty_message(v)).muted();
                                });
                        } else if problem_count == 0 && self.audit == Filter::All {
                            ui.column()
                                .w_fill()
                                .p(24)
                                .center()
                                .gap(8)
                                .rounded(18)
                                .bg(strong(t))
                                .border(1, edge(t))
                                .children(|ui| {
                                    ui.icon(I::ShieldCheck).size(28).text_color(t.success);
                                    ui.heading(tr("狀態良好"));
                                    ui.text(if done == 0 {
                                        tr("沒有發現過短、重複使用或未加密的密碼。可執行密碼洩漏檢查進一步確認。")
                                    } else {
                                        tr("沒有發現需要注意的密碼風險。")
                                    })
                                    .text_sm()
                                    .muted();
                                });
                        }
                    });
                });
            });
        });

        change
    }

    fn issue_card(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        cat: Filter,
        items: &[&Item],
        date: chrono::NaiveDate,
        readonly: bool,
        change: &mut Option<Change>,
    ) {
        let t = ui.theme();
        let tint = issue_color(cat, t);
        ui.column()
            .w_fill()
            .rounded(18)
            .bg(strong(t))
            .border(1, edge(t))
            .gap(0)
            .children(|ui| {
                // Card header
                ui.column().w_fill().px(16).pt(14).pb(10).gap(4).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.icon(issue_icon(cat)).size(16).text_color(tint);
                        ui.text(cat.title()).font_semibold();
                        ui.badge(items.len().to_string());
                    });
                    let advice = issue_advice(cat);
                    if !advice.is_empty() {
                        ui.text(advice).text_sm().muted().w_fill();
                    }
                });

                for &item in items {
                    ui.separator();
                    self.issue_row(ui, v, cat, item, date, readonly, change);
                }
            });
    }

    fn reused_card(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        items: &[&Item],
        date: chrono::NaiveDate,
        readonly: bool,
        change: &mut Option<Change>,
    ) {
        let t = ui.theme();
        let tint = issue_color(Filter::Reused, t);

        // Group items by reuse group, preserving order (largest group first).
        let mut groups: Vec<(Uuid, Vec<&Item>)> = Vec::new();
        let mut index_map: BTreeMap<Uuid, usize> = BTreeMap::new();
        for &item in items {
            let Some(g) = item.groups.reuse else {
                continue;
            };
            if let Some(&pos) = index_map.get(&g.id) {
                groups[pos].1.push(item);
            } else {
                index_map.insert(g.id, groups.len());
                groups.push((g.id, vec![item]));
            }
        }

        let shown = if self.audit_show_all_reuse {
            groups.len()
        } else {
            groups.len().min(FIRST_REUSE_GROUPS)
        };

        ui.column()
            .w_fill()
            .rounded(18)
            .bg(strong(t))
            .border(1, edge(t))
            .gap(0)
            .children(|ui| {
                ui.column().w_fill().px(16).pt(14).pb(10).gap(4).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.icon(issue_icon(Filter::Reused)).size(16).text_color(tint);
                        ui.text(Filter::Reused.title()).font_semibold();
                        ui.badge(items.len().to_string());
                    });
                    ui.text(issue_advice(Filter::Reused))
                        .text_sm()
                        .muted()
                        .w_fill();
                });

                for (gid, members) in &groups[..shown] {
                    ui.separator();
                    ui.row()
                        .w_fill()
                        .items_center()
                        .px(16)
                        .pt(10)
                        .pb(4)
                        .gap(8)
                        .children(|ui| {
                            ui.text(localized!(
                                "{} 筆登入資料共用相同密碼",
                                "{} logins share a password",
                                members.len()
                            ))
                            .text_sm()
                            .font_semibold();
                            ui.spacer();
                            if ui
                                .button(tr("查看重用項目"))
                                .small()
                                .ghost()
                                .clicked()
                            {
                                self.audit = Filter::SamePassword(*gid);
                            }
                        });
                    for &item in members {
                        self.issue_row(ui, v, Filter::Reused, item, date, readonly, change);
                    }
                }

                if groups.len() > shown {
                    ui.separator();
                    ui.row().w_fill().px(16).py(10).children(|ui| {
                        if ui
                            .button(localized!(
                                "顯示全部 {} 組",
                                "Show all {} groups",
                                groups.len()
                            ))
                            .small()
                            .ghost()
                            .clicked()
                        {
                            self.audit_show_all_reuse = true;
                        }
                    });
                }
            });
    }

    fn duplicate_card(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        items: &[&Item],
        date: chrono::NaiveDate,
        readonly: bool,
        change: &mut Option<Change>,
    ) {
        let t = ui.theme();
        let tint = issue_color(Filter::Duplicate, t);

        let mut groups: Vec<(Uuid, Vec<&Item>)> = Vec::new();
        let mut index_map: BTreeMap<Uuid, usize> = BTreeMap::new();
        for &item in items {
            let Some(g) = item.groups.duplicate else {
                continue;
            };
            if let Some(&pos) = index_map.get(&g.id) {
                groups[pos].1.push(item);
            } else {
                index_map.insert(g.id, groups.len());
                groups.push((g.id, vec![item]));
            }
        }

        ui.column()
            .w_fill()
            .rounded(18)
            .bg(strong(t))
            .border(1, edge(t))
            .gap(0)
            .children(|ui| {
                ui.column().w_fill().px(16).pt(14).pb(10).gap(4).children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.icon(issue_icon(Filter::Duplicate))
                            .size(16)
                            .text_color(tint);
                        ui.text(Filter::Duplicate.title()).font_semibold();
                        ui.badge(items.len().to_string());
                    });
                    ui.text(issue_advice(Filter::Duplicate))
                        .text_sm()
                        .muted()
                        .w_fill();
                });

                for (gid, members) in &groups {
                    ui.separator();
                    ui.row()
                        .w_fill()
                        .items_center()
                        .px(16)
                        .pt(10)
                        .pb(4)
                        .gap(8)
                        .children(|ui| {
                            ui.text(localized!(
                                "{} 筆相同網站與帳號的登入項目",
                                "{} duplicate logins for this site",
                                members.len()
                            ))
                            .text_sm()
                            .font_semibold();
                            ui.spacer();
                            if ui
                                .button(tr("查看重複項目"))
                                .small()
                                .ghost()
                                .clicked()
                            {
                                self.audit = Filter::SameLogin(*gid);
                            }
                        });
                    for &item in members {
                        self.issue_row(ui, v, Filter::Duplicate, item, date, readonly, change);
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn issue_row(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        cat: Filter,
        item: &Item,
        date: chrono::NaiveDate,
        readonly: bool,
        change: &mut Option<Change>,
    ) {
        ui.key((cat_key(cat), item.id), |ui| {
            ui.row()
                .w_fill()
                .items_center()
                .px(16)
                .py(10)
                .gap(12)
                .children(|ui| {
                    tile(ui, item, 28);
                    ui.column().w_fill().gap(2).children(|ui| {
                        ui.text(&item.name).font_semibold().w_fill().truncate();
                        ui.text(item_context(item, cat, date))
                            .text_sm()
                            .muted()
                            .w_fill()
                            .truncate();
                    });

                    let can_edit = !readonly && item.editable();
                    match cat {
                        Filter::TwoFactor => {
                            if let Some(guide) = item.groups.guide
                                && ui
                                    .button(tr("設定指南"))
                                    .small()
                                    .outline()
                                    .clicked()
                                && let Ok(url) = reqwest::Url::parse(guide)
                            {
                                review::open_guide(&url);
                            }
                            if can_edit
                                && ui
                                    .button(tr("新增驗證碼"))
                                    .small()
                                    .outline()
                                    .clicked()
                            {
                                self.reveal = false;
                                self.draft = Some(Box::new(item.clone()));
                                self.confirm = None;
                            }
                        }
                        Filter::Expiring => {
                            if can_edit
                                && ui
                                    .button(tr("更新卡片"))
                                    .small()
                                    .outline()
                                    .clicked()
                            {
                                self.reveal = false;
                                self.draft = Some(Box::new(item.clone()));
                                self.confirm = None;
                            }
                        }
                        Filter::Duplicate | Filter::SameLogin(_) => {
                            if can_edit && let Some(group) = item.groups.duplicate {
                                if let Some((other_id, fields)) = v
                                    .items
                                    .iter()
                                    .filter(|x| {
                                        x.id != item.id && x.groups.duplicate == Some(group)
                                    })
                                    .find_map(|other| {
                                        let fields = review::differences(item, other, v.local);
                                        (!fields.is_empty()).then_some((other.id, fields))
                                    })
                                    && ui
                                        .button(tr("合併欄位"))
                                        .small()
                                        .ghost()
                                        .clicked()
                                {
                                    self.reveal = false;
                                    self.review =
                                        Some(review::Review::Merge(item.id, other_id, fields));
                                }
                                if item.kind == 1
                                    && !item.get("password").is_empty()
                                    && ui
                                        .button(tr("引導更換密碼"))
                                        .small()
                                        .ghost()
                                        .icon(I::Key)
                                        .clicked()
                                {
                                    self.reveal = false;
                                    self.review = Some(review::Review::Rotate(
                                        review::Rotation::new(item.id),
                                    ));
                                }
                                if ui
                                    .button(tr("保留此筆並清理副本"))
                                    .small()
                                    .outline()
                                    .clicked()
                                {
                                    let choices = v
                                        .items
                                        .iter()
                                        .filter(|x| {
                                            x.id != item.id && x.groups.duplicate == Some(group)
                                        })
                                        .map(|x| (x.id, false))
                                        .collect();
                                    self.reveal = false;
                                    self.review = Some(review::Review::Copies(item.id, choices));
                                }
                            }
                        }
                        Filter::Http => {
                            if can_edit
                                && ui
                                    .button(tr("編輯"))
                                    .small()
                                    .outline()
                                    .icon(I::Edit)
                                    .clicked()
                            {
                                self.reveal = false;
                                self.draft = Some(Box::new(item.clone()));
                                self.confirm = None;
                            }
                        }
                        _ => {
                            if can_edit && item.kind == 1 && !item.get("password").is_empty() {
                                if ui
                                    .button(tr("引導更換密碼"))
                                    .small()
                                    .outline()
                                    .icon(I::Key)
                                    .clicked()
                                {
                                    self.reveal = false;
                                    self.review = Some(review::Review::Rotate(
                                        review::Rotation::new(item.id),
                                    ));
                                }
                                if ui
                                    .button(tr("編輯"))
                                    .icon(I::Edit)
                                    .small()
                                    .ghost()
                                    .icon_only()
                                    .tooltip(tr("編輯"))
                                    .clicked()
                                {
                                    self.reveal = false;
                                    self.draft = Some(Box::new(item.clone()));
                                    self.confirm = None;
                                }
                            }
                        }
                    }

                    if ui
                        .button(tr("開啟項目"))
                        .icon(I::ChevronRight)
                        .small()
                        .ghost()
                        .icon_only()
                        .tooltip(tr("開啟項目"))
                        .clicked()
                    {
                        self.page = Page::All;
                        self.search.clear();
                        self.select(Some(item.id));
                        self.reveal_selection = true;
                    }
                    let _ = change;
                });
        });
    }
}

fn cat_key(cat: Filter) -> u8 {
    match cat {
        Filter::All => 0,
        Filter::Breached => 1,
        Filter::TwoFactor => 2,
        Filter::Weak => 3,
        Filter::Reused => 4,
        Filter::Http => 5,
        Filter::Duplicate => 6,
        Filter::Old => 7,
        Filter::Expiring => 8,
        Filter::SameLogin(_) => 9,
        Filter::SamePassword(_) => 10,
    }
}
