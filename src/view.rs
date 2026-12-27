use super::*;
use crate::health::Filter;
use cpui::{Align, CursorIcon, IconName as I, Key};

fn icon_button(ui: &mut Ui<'_>, icon: I, label: &str) -> bool {
    ui.button(label)
        .ghost()
        .icon(icon)
        .icon_only()
        .tooltip(label)
        .clicked()
}
fn small(ui: &mut Ui<'_>, text: &str) {
    ui.text(text).muted().text_sm().font_medium();
}
fn kind_icon(kind: u8) -> I {
    match kind {
        1 => I::Key,
        2 => I::FileText,
        3 => I::CreditCard,
        4 => I::User,
        5 => I::Terminal,
        6 => I::Wallet,
        7 => I::Card,
        8 => I::Globe,
        _ => I::File,
    }
}
fn tile(ui: &mut Ui<'_>, item: &Item, side: i32) {
    let t = ui.theme();
    ui.icon(kind_icon(item.kind))
        .size(if side > 32 { 22 } else { 17 })
        .text_color(t.muted_foreground);
}
impl Cwarden {
    pub fn signin(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let (w, h) = ui.window_size();
        let h = h - 86.;
        let busy = self.pending.is_some();

        ui.row().fill().gap(6).px(5).children(|ui| {
            let previous = self.server;
            if !self.collapsed {
                ui.column()
                    .w(if w < 1080. { 195 } else { 222 })
                    .h_fill()
                    .rounded(10)
                    .p(10)
                    .gap(5)
                    .bg(t.surface)
                    .children(|ui| {
                        ui.row().h(33).gap(8).items_center().children(|ui| {
                            ui.icon(I::Layers).size(17).text_color(t.ring);
                            ui.text(crate::lang::tr("保險庫來源")).font_semibold();
                        });
                        ui.separator();
                        ui.scroll()
                            .fill()
                            .gap(3)
                            .disabled(busy || self.locked)
                            .children(|ui| {
                                ui.sidebar_label(crate::lang::tr("本機檔案"));
                                ui.sidebar_item(&mut self.server, 4, "KeePass")
                                    .icon(I::Database);
                                ui.sidebar_label(crate::lang::tr("線上帳戶"));
                                ui.sidebar_item(&mut self.server, 2, "Bitwarden US")
                                    .icon(I::Cloud);
                                ui.sidebar_item(&mut self.server, 3, "Bitwarden EU")
                                    .icon(I::Cloud);
                                ui.sidebar_item(&mut self.server, 1, crate::lang::tr("自架伺服器"))
                                    .icon(I::Server);
                                ui.sidebar_label(crate::lang::tr("開發環境"));
                                ui.sidebar_item(&mut self.server, 0, "Kiri")
                                    .icon(I::Terminal);
                            });
                        if !self.tabs.is_empty()
                            && ui
                                .button(crate::lang::tr("所有保險庫"))
                                .icon(I::Layers)
                                .ghost()
                                .w_fill()
                                .disabled(busy)
                                .clicked()
                        {
                            self.tab_list = true;
                        }
                    });
            }
            ui.scroll().fill().rounded(10).bg(t.surface).children(|ui| {
                ui.column()
                    .w_fill()
                    .min_h(h)
                    .center()
                    .py(20)
                    .children(|ui| {
                        ui.column().w(392).gap(13).disabled(busy).children(|ui| {
                            if !self.locked && self.collapsed {
                                ui.segmented(&mut self.server)
                                    .w_fill()
                                    .aria_label(crate::lang::tr("伺服器"))
                                    .children(|g| {
                                        g.item(4, "KeePass");
                                        g.item(2, crate::lang::tr("美國"));
                                        g.item(3, crate::lang::tr("歐洲"));
                                        g.item(1, crate::lang::tr("自架"));
                                        g.item(0, "Kiri");
                                    });
                            }
                            if previous != self.server {
                                self.password.zeroize();
                                self.confirm.zeroize();
                                self.code.zeroize();
                                self.error.clear();
                                self.save_cache = false;
                                self.epoch += 1;
                            }
                            ui.row().w_fill().gap(13).items_center().children(|ui| {
                                if self.locked {
                                    ui.icon(I::Lock).size(22).text_color(t.muted_foreground);
                                }
                                ui.column().w_fill().gap(3).children(|ui| {
                                    ui.text(if self.locked {
                                        crate::lang::tr("保險庫已鎖定")
                                    } else {
                                        workspace::source(self.server)
                                    })
                                    .font_semibold()
                                    .text_size(21);
                                    ui.text(if self.locked {
                                        crate::lang::tr("解鎖後繼續使用")
                                    } else {
                                        match self.server {
                                            4 => crate::lang::tr("本機 KDBX 檔案"),
                                            0 => crate::lang::tr("Vaultwarden 本機測試環境"),
                                            1 => crate::lang::tr("Bitwarden 或 Vaultwarden"),
                                            _ => crate::lang::tr("登入 Bitwarden 保險庫"),
                                        }
                                    })
                                    .muted()
                                    .text_sm();
                                });
                            });
                            if !self.locked {
                                ui.column().w_fill().gap(9).children(|ui| {
                                    if self.server == 4 {
                                        file_picker(ui, &mut self.local);
                                    } else if self.server == 1 {
                                        text_field(ui, |ui| {
                                            ui.text_input(&mut self.custom)
                                                .w_fill()
                                                .placeholder("https://vault.example.com")
                                                .aria_label(crate::lang::tr("伺服器網址"));
                                        });
                                    } else {
                                        ui.row().gap(7).children(|ui| {
                                            ui.icon(if self.server == 0 {
                                                I::Server
                                            } else {
                                                I::Cloud
                                            })
                                            .size(15)
                                            .text_color(t.muted_foreground);
                                            small(
                                                ui,
                                                match self.server {
                                                    0 => crate::lang::tr(
                                                        "本機開發專用  ·  127.0.0.1:18880",
                                                    ),
                                                    2 => api::US,
                                                    _ => api::EU,
                                                },
                                            );
                                        });
                                    }
                                });
                                if self.server != 4 {
                                    ui.column().gap(7).w_fill().children(|ui| {
                                        small(ui, crate::lang::tr("電子郵件"));
                                        text_field(ui, |ui| {
                                            let input = ui
                                                .text_input(&mut self.email)
                                                .w_fill()
                                                .large()
                                                .icon(I::Mail)
                                                .aria_label(crate::lang::tr("電子郵件"));
                                            if self.server == 0 {
                                                input.placeholder(crate::lang::tr(
                                                    "輸入 Kiri 測試帳號",
                                                ));
                                            } else {
                                                input.placeholder("name@example.com");
                                            }
                                        });
                                    });
                                }
                            } else {
                                ui.text(&self.email).font_semibold().w_fill().truncate();
                                ui.text(if self.server == 4 {
                                    crate::lang::tr("KeePass · 本機檔案")
                                } else {
                                    self.address()
                                })
                                .muted()
                                .text_sm()
                                .w_fill()
                                .truncate();
                            }
                            if self.locked
                                && self.ticket.is_some()
                                && ui
                                    .button(crate::lang::tr("使用 Windows Hello 解鎖"))
                                    .icon(I::ShieldCheck)
                                    .primary()
                                    .large()
                                    .w_fill()
                                    .clicked()
                                && !busy
                            {
                                self.hello_login();
                            }
                            let mut submit = false;
                            ui.column().gap(7).w_fill().children(|ui| {
                                small(ui, crate::lang::tr("主密碼"));
                                submit |= text_field(ui, |ui| {
                                    ui.text_input(&mut self.password)
                                        .w_fill()
                                        .large()
                                        .password()
                                        .revealable()
                                        .icon(I::LockKeyhole)
                                        .aria_label(crate::lang::tr("主密碼"))
                                        .submitted()
                                });
                            });
                            let mut file = None;
                            if self.server == 4 {
                                if self.local.create {
                                    small(ui, crate::lang::tr("確認主密碼"));
                                    submit |= text_field(ui, |ui| {
                                        ui.text_input(&mut self.confirm)
                                            .w_fill()
                                            .password()
                                            .large()
                                            .aria_label(crate::lang::tr("確認主密碼"))
                                            .submitted()
                                    });
                                } else if !self.locked {
                                    ui.checkbox(
                                        &mut self.local.write,
                                        crate::lang::tr("允許編輯 KDBX 4（實驗性）"),
                                    );
                                    if self.local.write {
                                        small(
                                            ui,
                                            crate::lang::tr(
                                                "每次儲存會備份原檔，並將格式更新為 KDBX 4.1。",
                                            ),
                                        );
                                    }
                                }
                            } else {
                                ui.column().gap(7).w_fill().children(|ui| {
                                    small(ui, crate::lang::tr("驗證碼（選填）"));
                                    ui.row().w_fill().gap(8).children(|ui| {
                                        submit |= text_field(ui, |ui| {
                                            ui.text_input(&mut self.code)
                                                .aria_label(crate::lang::tr("驗證碼"))
                                                .w_fill()
                                                .placeholder(crate::lang::tr("6 位數驗證碼"))
                                                .submitted()
                                        });
                                        ui.select(
                                            &mut self.device_code,
                                            &[
                                                (false, crate::lang::tr("驗證器")),
                                                (true, crate::lang::tr("新裝置郵件")),
                                            ],
                                        )
                                        .w(142);
                                    });
                                });
                                file = cache::path(self.address(), &self.email)
                                    .filter(|p| p.is_file());
                                ui.checkbox(
                                    &mut self.save_cache,
                                    crate::lang::tr("儲存或更新個人保險庫的加密離線副本"),
                                );
                            }
                            if !self.error.is_empty() {
                                ui.text(crate::lang::tr(&self.error))
                                    .text_color(t.danger)
                                    .w_fill();
                            }
                            let title = if self.server == 4 {
                                if self.local.create {
                                    crate::lang::tr("建立 KeePass 保險庫")
                                } else {
                                    crate::lang::tr("開啟 KeePass")
                                }
                            } else if self.locked {
                                crate::lang::tr("重新登入")
                            } else {
                                crate::lang::tr("登入")
                            };
                            if (ui
                                .button(title)
                                .primary()
                                .large()
                                .w_fill()
                                .loading(busy)
                                .clicked()
                                || submit)
                                && !busy
                            {
                                self.login(false);
                            }
                            if let Some(path) = file {
                                ui.row().w_fill().gap(6).children(|ui| {
                                    if ui
                                        .button(crate::lang::tr("以主密碼離線開啟（唯讀）"))
                                        .w_fill()
                                        .outline()
                                        .icon(I::WifiOff)
                                        .clicked()
                                    {
                                        self.login(true);
                                    }
                                    if icon_button(
                                        ui,
                                        I::Trash,
                                        crate::lang::tr("刪除此裝置的離線副本"),
                                    ) {
                                        if std::fs::remove_file(path).is_ok() {
                                            self.save_cache = false;
                                            ui.toast(crate::lang::tr("已移除本機副本"));
                                        } else {
                                            self.error = crate::lang::tr("無法移除本機副本").into();
                                        }
                                    }
                                });
                            }
                            if self.locked
                                && ui
                                    .button(crate::lang::tr("關閉此保險庫並切換來源"))
                                    .ghost()
                                    .w_fill()
                                    .clicked()
                            {
                                self.ticket = None;
                                self.locked = false;
                                self.email.clear();
                                self.local = Default::default();
                                self.confirm = String::new();
                                self.password.clear();
                                self.code.clear();
                                self.error.clear();
                                self.save_cache = false;
                            }
                            ui.text(crate::lang::localized!(
                                "閒置 {} 分鐘後鎖定  ·  剪貼簿保留 {} 秒",
                                "Lock after {} min  ·  Clear clipboard after {}s",
                                self.desktop.time.minutes,
                                self.desktop.time.seconds
                            ))
                            .muted()
                            .text_sm()
                            .w_fill()
                            .text_align(Align::Center);
                        });
                    });
            });
        });
    }
    pub fn workspace(&mut self, ui: &mut Ui<'_>, v: &Vault) {
        let t = ui.theme();
        let narrow = ui.window_size().0 < 1080.;
        let busy = self.pending.is_some() || self.enrolling.is_some();
        let offline = self.connection.as_ref().unwrap().session.offline();
        let mut enroll = false;
        let mut reload = false;
        if self.can_switch() && ui.shortcut_pressed(Shortcut::command('f')) {
            self.browser.page = Page::All;
        }
        let section = self.section();
        let mut change = None;
        let b = &mut self.browser;
        if !busy && ui.key_pressed(Key::Escape) {
            if b.review.take().is_none()
                && b.forget.take().is_none()
                && b.file_prompt.take().is_none()
                && b.draft.take().is_none()
                && b.folder.take().is_none()
                && b.confirm.take().is_none()
            {
                b.search.clear();
                b.reveal = false;
            }
            self.error.clear();
        }
        let editing = b.editing();
        let blocked = self.watch.stale || self.watch.checking;
        if !offline && !blocked && !busy && !editing && ui.shortcut_pressed(Shortcut::command('n'))
        {
            b.new_item();
        }
        if (v.local || !offline) && !busy && !editing && ui.shortcut_pressed(Shortcut::command('r'))
        {
            change = Some(Change::Sync);
        }
        ui.row().fill().gap(6).px(5).children(|ui| {
            if !self.collapsed{
                ui.column().w(if narrow{195}else{222}).h_fill().bg(t.surface).rounded(10).gap(5).p(8).children(|ui|{
                    ui.row().w_fill().h(36).items_center().gap(6).children(|ui|{
                        ui.icon(if v.local{I::Database}else{I::Cloud}).size(16).text_color(t.ring);
                        ui.text(if v.local{"KeePass"}else{workspace::source(self.server)}).font_semibold().w_fill().truncate();

                        if (v.local||!offline)&&icon_button(ui,I::Refresh,crate::lang::tr("重新同步  Ctrl+R"))&&!busy&&!editing{change=Some(Change::Sync);}
                    });
                    ui.scroll().fill().gap(2).disabled(busy||editing).children(|ui|{b.sidebar(ui,v,offline||blocked);});
                    ui.separator();
                    ui.row().h(32).w_fill().gap(7).items_center().children(|ui|{
                        ui.icon(I::Layers).size(15).text_color(t.muted_foreground);
                        ui.text(&self.email).text_sm().w_fill().truncate();
                        if icon_button(ui,I::ChevronUpDown,crate::lang::tr("所有保險庫"))&&!busy&&!editing{self.tab_list=true;}
                    });
                });
            }
            ui.column()
                .fill()
                .bg(t.surface)
                .rounded(10)
                .gap(8)
                .p(if narrow{8}else{12})
                .disabled(busy)
                .children(|ui| {
                    if self.watch.stale{
                        ui.row().w_fill().px(10).py(7).gap(9).rounded(7).items_center().bg(t.surface.mix(t.warning,0.13)).children(|ui|{
                            ui.icon(I::Refresh).text_color(t.warning).size(16);
                            ui.text(if !self.watch.issue.is_empty(){self.watch.issue.as_str()}else if editing{crate::lang::tr("外部檔案已變更。草稿仍在，已暫停儲存。")}else{crate::lang::tr("外部檔案已變更，正在重新載入。")}).text_sm().w_fill();
                            if self.watch.issue.is_empty() && let Some(draft)=&b.draft&&ui.button(crate::lang::tr("保留草稿並同步")).small().primary().clicked(){
                                change=Some(Change::RefreshDraft(draft.id,draft.folder.clone()));
                            }
                            if editing && self.watch.issue.is_empty()&&ui.button(crate::lang::tr("放棄變更並重讀")).small().outline().clicked(){reload=true;}
                            if !editing&&ui.button(crate::lang::tr("重試")).small().outline().clicked(){change=Some(Change::Sync);}
                        });
                    }
                    if !self.error.is_empty() {
                        ui.row().w_fill().gap(5).children(|ui| {
                            ui.text(crate::lang::tr(&self.error)).text_color(t.danger).w_fill();
                            if icon_button(ui, I::Close, crate::lang::tr("關閉提示")) {
                                self.error.clear();
                            }
                        });
                    }
                    if offline && !v.local {
                        ui.text(crate::lang::tr("正在查閱個人保險庫的離線副本。鎖定後重新登入即可同步。"))
                            .muted()
                            .text_sm();
                    }
                    if v.cache_error {
                        ui.text(crate::lang::tr("無法更新離線副本，請檢查本機儲存空間。"))
                            .text_color(t.danger);
                    }
                    if v.skipped > 0 {
                        ui.text(crate::lang::localized!("有 {} 筆項目需要額外驗證或無法解密，已略過。","Skipped {} items that need verification or could not be decrypted.",
                            v.skipped
                        ))
                        .muted()
                        .text_sm();
                    }
                    if b.review.is_some(){
                        change=b.review_panel(ui,v,&mut self.clipboard,offline||blocked);
                    }else if let Some(name) = &mut b.folder {
                        ui.card().w_fill().p(22).gap(14).children(|ui| {
                            ui.heading(crate::lang::tr("新增資料夾"));
                            let enter = text_field(ui, |ui| ui
                                .text_input(name)
                                .w_fill()
                                .placeholder(crate::lang::tr("資料夾名稱"))
                                .autofocus()
                                .submitted());
                            if (enter || ui.button(crate::lang::tr("建立")).primary().disabled(blocked).clicked())&&!blocked
                                && !name.trim().is_empty()
                            {
                                change = Some(Change::Folder(name.clone()));
                            }
                        });
                        if ui.button(crate::lang::tr("取消")).clicked() {
                            b.folder = None;
                        }
                    } else if let Some(item) = &mut b.draft {
                        let (save, cancel) = editor(ui, v, item,blocked);
                        if save {
                            change = Some(Change::Save(item.clone()));
                        }
                        if cancel {
                            b.draft = None;
                            self.error.clear();
                        }
                    } else if b.page==Page::Integrations {
                        ui.scroll().fill().gap(18).p(12).children(|ui|{
                            ui.title(crate::lang::tr("解鎖與瀏覽器"));
                            ui.card().w_fill().p(20).gap(8).children(|ui|{self.desktop.preferences(ui,&mut self.clipboard);});
                            ui.card().w_fill().p(20).gap(12).children(|ui|{
                                ui.heading("Windows Hello");
                                ui.text(crate::lang::tr("啟用後，鎖定時可用 Windows 的臉部、指紋或 PIN 驗證，重新開啟保險庫。關閉程式或登入過期後，請重新輸入主密碼。")).w_fill().muted();
                                if self.ticket.is_some(){
                                    if ui.button(crate::lang::tr("停用 Windows Hello")).outline().clicked(){self.ticket=None;}
                                }else if ui.button(crate::lang::tr("啟用 Windows Hello")).icon(I::ShieldCheck).primary().disabled(offline&&!v.local).clicked(){enroll=true;}
                                if offline&&!v.local{small(ui,crate::lang::tr("請先連線登入以啟用此功能"));}
                            });
                            ui.card().w_fill().p(20).gap(10).children(|ui|{
                                ui.heading(crate::lang::tr("瀏覽器自動填入與通行金鑰"));
                                ui.text(crate::lang::tr("先載入擴充套件，再從 HTTPS 網站的右鍵選單啟用需要的功能。")).muted().w_fill();
                                ui.text(crate::lang::tr("欄位填入與儲存提示")).font_semibold();
                                ui.text(crate::lang::tr("允許此網站後，點欄位右側的鑰匙或按 Alt + ↓。送出表單後可在桌面確認儲存或更新密碼。")).w_fill().text_sm();
                                ui.text(crate::lang::tr("通行金鑰")).font_semibold();
                                ui.text(crate::lang::tr("選擇「本頁使用 Cwarden 通行金鑰」，再點網站的建立或登入按鈕。每次都需要 Windows Hello。")).text_sm().w_fill();
                                ui.text(crate::lang::tr("在 Chrome 或 Edge 擴充功能頁開啟開發人員模式，載入下方資料夾。只想填入一次時，可直接點工具列的 Cwarden。")).muted().w_fill();
                                if let Ok(exe)=std::env::current_exe()&&let Some(dir)=exe.parent(){
                                    let ext=dir.join("extension");
                                    let path=if ext.is_dir(){ext}else{std::env::current_dir().unwrap_or_default().join("extension")};
                                    ui.text(path.to_string_lossy()).text_sm().w_fill();
                                }
                                if ui.button(if self.bridge.enabled{crate::lang::tr("停用瀏覽器連線")}else{crate::lang::tr("啟用 Chrome 與 Edge 連線")}).outline().clicked(){
                                    if let Err(e)=bridge::configure(!self.bridge.enabled).and_then(|_|self.bridge.start(ui.waker())){
                                        self.error=e.to_string();
                                    }else{ui.toast(crate::lang::tr("已更新瀏覽器設定")).success();}
                                }
                            });
                            ui.card().w_fill().p(20).gap(10).children(|ui|{
                                ui.heading(crate::lang::tr("帳戶安全"));
                                ui.checkbox(&mut self.auto_sync,crate::lang::tr("自動同步已解鎖的線上保險庫（本次執行）"));
                                small(ui,crate::lang::tr("每 30 秒檢查一次。編輯期間與鎖定後暫停。"));
                                if let Some(e)=&self.connection.as_ref().unwrap().sync.error{ui.text(e).text_color(t.warning).w_fill();}
                                ui.text(self.connection.as_ref().unwrap().session.label());
                                small(ui,crate::lang::tr("鎖定全部  Ctrl+L"));
                            });
                        });
                    } else if b.page == Page::Generator {
                        generator(ui, &mut b.generator, &mut b.generated, &mut self.clipboard);
                    } else {
                        ui.row()
                            .fill()
                            .gap(if narrow { 12 } else { 18 })
                            .children(|ui| {
                                b.list(ui, v, narrow, offline||blocked, &section);
                                ui.vertical_separator();
                                if let Some(item) = b.selected.and_then(|id| v.get(id)) {
                                    ui.key(item.id, |ui| {
                                        change = b
                                            .detail(ui, v, item, &mut self.clipboard, offline||blocked)
                                            .or(change.take());
                                    });
                                } else {
                                    ui.column().fill().center().gap(12).children(|ui| {
                                        ui.icon(I::Search).size(32).text_color(t.muted_foreground);
                                        ui.heading(b.empty_message(v));
                                        if b.page!=Page::Audit&&!offline&&!blocked&&b.search.is_empty()&&ui.button(crate::lang::tr("新增項目")).primary().icon(I::Plus).clicked(){b.new_item();}
                                        if !b.search.is_empty() && ui.button(crate::lang::tr("清除搜尋")).clicked()
                                        {
                                            b.search.clear();
                                        }
                                    });
                                }
                            });
                    }
                });
        });
        if enroll {
            self.enroll();
        }
        if reload {
            self.change(Change::Sync);
        } else if let Some(change) = change
            && !busy
        {
            self.change(change);
        }
    }
}

impl Browser {
    fn sidebar(&mut self, ui: &mut Ui<'_>, v: &Vault, offline: bool) {
        let before = self.page.clone();
        let mut nav = |ui: &mut Ui<'_>, page: Page, icon: I, title: &str| {
            let n = if page == Page::Audit {
                v.items.iter().filter(|i| i.has_risk()).count()
            } else {
                v.items.iter().filter(|i| page.accepts(i)).count()
            };
            ui.sidebar_item(&mut self.page, page, title)
                .icon(icon)
                .badge(n);
        };
        ui.sidebar_label(crate::lang::tr("項目"));
        nav(ui, Page::All, I::Modules, crate::lang::tr("所有項目"));
        nav(ui, Page::Favorites, I::Star, crate::lang::tr("我的最愛"));
        for (k, title) in vault::TYPES {
            if k <= if v.local { 2 } else { 5 } || v.items.iter().any(|i| i.kind == k) {
                nav(ui, Page::Kind(k), kind_icon(k), crate::lang::tr(title));
            }
        }
        nav(ui, Page::Passkeys, I::Key, crate::lang::tr("通行金鑰"));
        nav(ui, Page::Files, I::Paperclip, crate::lang::tr("附件"));
        if !v.local {
            ui.sidebar_label(crate::lang::tr("保險庫"));
            nav(ui, Page::Personal, I::User, crate::lang::tr("個人保險庫"));
        }
        if !offline && !v.local {
            nav(ui, Page::Shared, I::Users, crate::lang::tr("共用保險庫"));
        }
        ui.sidebar_label(crate::lang::tr("工具"));
        nav(ui, Page::Codes, I::Timer, crate::lang::tr("動態驗證碼"));
        nav(ui, Page::Audit, I::ShieldCheck, crate::lang::tr("密碼健檢"));
        ui.sidebar_item(
            &mut self.page,
            Page::Generator,
            crate::lang::tr("密碼產生器"),
        )
        .icon(I::Shuffle);
        ui.row().w_fill().children(|ui| {
            ui.sidebar_label(crate::lang::tr("管理"));
            ui.spacer();
            if !offline && icon_button(ui, I::FolderPlus, crate::lang::tr("新增資料夾")) {
                self.folder = Some(String::new());
            }
        });
        for (id, title) in &v.folders {
            ui.sidebar_item(&mut self.page, Page::Folder(id.clone()), title)
                .icon(I::Folder);
        }
        if !v.local {
            ui.sidebar_item(&mut self.page, Page::Archive, crate::lang::tr("封存"))
                .icon(I::Archive);
        }
        ui.sidebar_item(&mut self.page, Page::Trash, crate::lang::tr("垃圾桶"))
            .icon(I::Trash);
        if self.page != before {
            self.audit = Filter::All;
            self.reveal_selection = true;
            self.search.clear();
            self.select(None);
            self.generator.value.zeroize();
        }
    }

    fn empty_message(&self, v: &Vault) -> &'static str {
        use crate::lang::tr;
        if !self.search.is_empty() {
            return tr("沒有符合的項目");
        }
        if self.page != Page::Audit {
            return tr("這裡還沒有項目");
        }
        if self.audit == Filter::Breached {
            let (done, total) = breach::coverage(v);
            if self.scan.progress().is_some() {
                return tr("正在比對密碼…");
            }
            if total == 0 {
                return tr("沒有可檢查的密碼");
            }
            if done < total {
                return tr("請先執行密碼洩漏檢查");
            }
            return tr("本次比對未找到洩漏紀錄");
        }
        tr("這個分類沒有健檢結果")
    }
    fn audit_picker(&mut self, ui: &mut Ui<'_>, v: &Vault) {
        let date = health::today();
        let mut options = Vec::new();
        for filter in Filter::CATEGORIES {
            let count = v.items.iter().filter(|i| filter.matches(i, date)).count();
            let label = if filter == Filter::Breached && breach::coverage(v).0 == 0 {
                format!("{}  ·  —", filter.title())
            } else {
                format!("{}  ·  {count}", filter.title())
            };
            options.push((filter, label));
        }
        if matches!(self.audit, Filter::SameLogin(_) | Filter::SamePassword(_)) {
            options.push((self.audit, self.audit.title().to_string()));
        }
        let prev = self.audit;
        ui.select(&mut self.audit, &options)
            .aria_label(crate::lang::tr("健檢篩選"))
            .w_fill();
        if prev != self.audit {
            self.select(None);
            self.reveal_selection = true;
        }
    }
    fn related(&mut self, ui: &mut Ui<'_>, i: &Item) {
        let date = health::today();
        let t = ui.theme();
        review::findings(ui, i);
        if i.expiring(date)
            && let Some(expiry) = i.card_expiry()
        {
            let text = if expiry < date {
                crate::lang::localized!("付款卡已於 {expiry} 到期", "Card expired on {expiry}")
            } else {
                crate::lang::localized!("付款卡將於 {expiry} 到期", "Card expires on {expiry}")
            };
            ui.text(text).text_sm().text_color(t.warning).w_fill();
        }
        if i.old_password(date)
            && let Some(since) = i.password_since
        {
            ui.text(crate::lang::localized!(
                "這組密碼至少從 {since} 開始使用。",
                "Password in use since at least {since}."
            ))
            .text_sm()
            .muted()
            .w_fill();
        }
        if i.groups.duplicate.is_some()
            && let Some(modified) = i.modified
        {
            let time = modified
                .and_utc()
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string();
            ui.text(format!("{}  ·  {time}", crate::lang::tr("最近修改")))
                .text_sm()
                .muted()
                .w_fill();
        }
        for (filter, others) in [
            i.groups
                .duplicate
                .map(|g| (Filter::SameLogin(g.id), g.size - 1)),
            i.groups
                .reuse
                .map(|g| (Filter::SamePassword(g.id), g.size - 1)),
        ]
        .into_iter()
        .flatten()
        {
            let same_login = matches!(filter, Filter::SameLogin(_));
            let message = if same_login {
                crate::lang::localized!(
                    "另有 {others} 筆相同網站與帳號的登入項目。",
                    "Other logins for this site and username · {others}"
                )
            } else {
                crate::lang::localized!(
                    "另有 {others} 筆項目使用相同密碼。",
                    "Other logins using this password · {others}"
                )
            };
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(message)
                    .w_fill()
                    .text_sm()
                    .text_color(if same_login {
                        t.muted_foreground
                    } else {
                        t.warning
                    });
                let active = self.page == Page::Audit && self.audit == filter;
                let label = if active {
                    "顯示全部結果"
                } else if same_login {
                    "查看重複項目"
                } else {
                    "查看重用項目"
                };
                if ui.button(crate::lang::tr(label)).ghost().small().clicked() {
                    self.show_audit(if active { Filter::All } else { filter }, Some(i.id));
                }
            });
        }
    }
    fn list(&mut self, ui: &mut Ui<'_>, v: &Vault, narrow: bool, offline: bool, section: &str) {
        let t = ui.theme();
        ui.column()
            .w(if narrow { 244 } else { 294 })
            .h_fill()
            .gap(12)
            .children(|ui| {
                let mut searched = false;
                ui.row().w_fill().h(39).gap(5).children(|ui| {
                    let mut search_theme = t;
                    search_theme.border = t.surface;
                    search_theme.ring = t.ring.alpha(0.);
                    search_theme.accent = t.muted;
                    let search = ui.with_theme(search_theme, |ui| {
                        ui.text_input(&mut self.search)
                            .w_fill()
                            .icon(I::Search)
                            .clearable()
                            .placeholder(crate::lang::tr("搜尋  Ctrl+F"))
                            .aria_label(crate::lang::tr("搜尋保險庫"))
                            .tooltip(crate::lang::tr(
                                "可使用 has:attachment、has:otp、is:favorite 或 #資料夾",
                            ))
                            .response()
                    });
                    if ui.shortcut_pressed(Shortcut::command('f')) {
                        ui.focus(&search);
                        ui.select_text(&search, 0..self.search.len());
                    }
                    searched = search.changed();
                    if searched {
                        self.select(None);
                    }
                    if icon_button(ui, I::Sort, crate::lang::tr("反轉排序")) {
                        self.reverse = !self.reverse;
                        self.reveal_selection = true;
                    }
                    if !offline
                        && ui
                            .button(crate::lang::tr("新增項目"))
                            .icon(I::Plus)
                            .icon_only()
                            .ghost()
                            .tooltip(crate::lang::tr("新增項目  Ctrl+N"))
                            .clicked()
                    {
                        self.new_item();
                    }
                });
                if self.page == Page::Audit {
                    self.audit_picker(ui, v);
                    self.scan_control(ui, v);
                }
                let items = self.matches(v);
                let mut idx = items
                    .iter()
                    .position(|i| Some(i.id) == self.selected)
                    .unwrap_or_default();
                let down = ui.key_pressed(Key::Down);
                let up = ui.key_pressed(Key::Up);
                if down {
                    idx = (idx + 1).min(items.len().saturating_sub(1));
                }
                if up {
                    idx = idx.saturating_sub(1);
                }
                let selected = items.get(idx).map(|i| i.id);
                if self.selected != selected {
                    self.select(selected);
                }
                ui.column().fill().bg(t.surface).p(0).gap(3).children(|ui| {
                    ui.row()
                        .px(8)
                        .h(28)
                        .gap(10)
                        .items_center()
                        .w_fill()
                        .children(|ui| {
                            ui.text(section)
                                .font_semibold()
                                .text_sm()
                                .w_fill()
                                .truncate();
                            ui.text(crate::lang::localized!("{} 筆", "{} results", items.len()))
                                .text_sm()
                                .muted();
                            small(
                                ui,
                                if !self.search.is_empty() {
                                    crate::lang::tr("符合度")
                                } else if self.page == Page::Audit && self.audit == Filter::Breached
                                {
                                    crate::lang::tr("次數")
                                } else if self.page == Page::Audit
                                    && matches!(
                                        self.audit,
                                        Filter::Old | Filter::Expiring | Filter::SameLogin(_)
                                    )
                                {
                                    crate::lang::tr("日期")
                                } else if self.page == Page::Audit
                                    && matches!(self.audit, Filter::Reused | Filter::Duplicate)
                                {
                                    crate::lang::tr("分組")
                                } else if self.reverse {
                                    "Z – A"
                                } else {
                                    "A – Z"
                                },
                            );
                        });
                    let response = ui
                        .list(items.len())
                        .row_height(50)
                        .fill()
                        .row_key(|j| items[j].id)
                        .show(|ui, j| {
                            let i = items[j];
                            let active = Some(i.id) == self.selected;
                            let bg = if active { t.selection } else { t.surface };
                            let (_, r) = ui
                                .row()
                                .w_fill()
                                .h(48)
                                .px(9)
                                .gap(10)
                                .items_center()
                                .rounded(5)
                                .bg(bg)
                                .hover(|s| s.bg(bg.mix(t.foreground, 0.05)))
                                .children_with_response(|ui| {
                                    tile(ui, i, 31);
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        ui.text(&i.name).w_fill().truncate();
                                        ui.text(i.subtitle()).text_sm().muted().w_fill().truncate();
                                    });
                                    if self.page == Page::Audit && self.audit == Filter::All {
                                        let (badge, color) = if i.groups.breaches.unwrap_or(0) > 0 {
                                            ("已洩漏", t.danger)
                                        } else if i.weak() {
                                            ("過短", t.warning)
                                        } else if i.groups.reuse.is_some() {
                                            ("重用", t.warning)
                                        } else if i.insecure_site() {
                                            ("HTTP", t.warning)
                                        } else if i.groups.duplicate.is_some() {
                                            ("副本", t.muted_foreground)
                                        } else if i.expiring(health::today()) {
                                            ("到期", t.muted_foreground)
                                        } else if i.old_password(health::today()) {
                                            ("舊密碼", t.muted_foreground)
                                        } else {
                                            ("2FA", t.muted_foreground)
                                        };
                                        ui.text(crate::lang::tr(badge)).text_sm().text_color(color);
                                    }
                                    if !i.attachments.is_empty() {
                                        ui.icon(I::Paperclip)
                                            .size(14)
                                            .text_color(t.muted_foreground);
                                    }
                                    if i.favorite {
                                        ui.icon(I::Star).size(15).text_color(t.warning);
                                    }
                                });
                            if r.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if r.clicked() {
                                self.select(Some(i.id));
                            }
                        });
                    let reveal = std::mem::take(&mut self.reveal_selection);
                    if (up || down || searched || reveal) && !items.is_empty() {
                        ui.scroll_to_row(&response, idx);
                    }
                });
            });
    }
}

impl Browser {
    fn detail(
        &mut self,
        ui: &mut Ui<'_>,
        v: &Vault,
        i: &Item,
        clip: &mut Clip,
        offline: bool,
    ) -> Option<Change> {
        let t = ui.theme();
        let mut change = None;
        ui.column().fill().gap(12).children(|ui| {
            ui.row()
                .w_fill()
                .h(39)
                .gap(4)
                .items_center()
                .children(|ui| {
                    ui.icon(kind_icon(i.kind))
                        .size(17)
                        .text_color(t.muted_foreground);
                    small(ui, vault::label(i.kind));
                    ui.spacer();
                    if icon_button(
                        ui,
                        if self.reveal { I::EyeOff } else { I::Eye },
                        if self.reveal {
                            crate::lang::tr("隱藏機密欄位")
                        } else {
                            crate::lang::tr("顯示機密欄位")
                        },
                    ) {
                        self.reveal = !self.reveal;
                    }
                    if !offline && i.editable() {
                        if icon_button(
                            ui,
                            I::Star,
                            if i.favorite {
                                crate::lang::tr("移除最愛")
                            } else {
                                crate::lang::tr("加入最愛")
                            },
                        ) {
                            let mut updated = i.clone();
                            updated.favorite = !i.favorite;
                            change = Some(Change::Save(Box::new(updated)));
                        }
                        if ui.button(crate::lang::tr("編輯")).icon(I::Edit).ghost().clicked() {
                            self.reveal = false;
                            self.draft = Some(Box::new(i.clone()));
                            self.confirm = None;
                        }
                    }
                    if !offline && i.can_move() {
                        let actions = if i.deleted {
                            &[(Action::Restore, I::Undo)][..]
                        } else if i.archived {
                            &[(Action::Unarchive, I::Archive)][..]
                        } else if v.local {
                            &[(Action::Trash, I::Trash)][..]
                        } else {
                            &[(Action::Archive, I::Archive), (Action::Trash, I::Trash)][..]
                        };
                        for &(action, icon) in actions {
                            if icon_button(ui, icon, action.label()) {
                                self.confirm = Some(action);
                            }
                        }
                    }
                });
            if let Some(action) = self.confirm {
                ui.card().w_fill().gap(8).children(|ui| {
                    ui.text(crate::lang::localized!("確定要將「{}」{}？","“{}” — {}?", i.name, action.label()))
                        .w_fill();
                    ui.row().gap(8).children(|ui| {
                        if ui.button(crate::lang::tr("取消")).clicked() {
                            self.confirm = None;
                        }
                        if ui.button(crate::lang::tr("確認")).primary().clicked() {
                            change = Some(Change::Move(i.id, action));
                            self.confirm = None;
                        }
                    });
                });
            }
            ui.scroll().fill().gap(14).children(|ui| {
                ui.column()
                    .w_fill()
                    .p(12)
                    .gap(10)
                    .children(|ui| {
                        ui.row().w_fill().gap(14).items_center().children(|ui| {

                            ui.column().gap(3).w_fill().children(|ui| {
                                ui.text(&i.name)
                                    .text_size(20)
                                    .font_semibold()
                                    .w_fill()
                                    .line_clamp(3);
                                ui.text(if v.local {
                                    v.folders
                                        .iter()
                                        .find(|f| f.0 == i.folder)
                                        .map_or("KeePass", |f| f.1.as_str())
                                } else if i.personal() {
                                    crate::lang::tr("個人保險庫")
                                } else {
                                    &i.org
                                })
                                .muted()
                                .text_sm()
                                .w_fill()
                                .truncate();
                            });
                            if i.favorite {
                                ui.icon(I::Star).size(20).text_color(t.warning);
                            }
                        });
                        if i.kind==1 {
                            if !i.get("username").is_empty(){login_row(ui,clip,"使用者名稱",i.get("username"),false);}
                            if !i.get("password").is_empty(){
                                login_row(ui,clip,"密碼",i.get("password"),!self.reveal);
                                if i.weak(){
                                    ui.text(crate::lang::tr("少於 12 個字元")).text_sm().text_color(t.warning);
                                }
                            }
                            if !i.get("uri").is_empty(){login_row(ui,clip,"網站",i.get("uri"),false);}
                        } else if !i.get("password").is_empty(){
                            data_row(ui,clip,crate::lang::tr("密碼"),i.get("password"),!self.reveal);
                        }
                        if !i.get("totp").is_empty() {
                            if let Some((code, left, period)) = tools::otp(i.get("totp")) {
                                let split = code.len() / 2;
                                ui.row().w_fill().items_center().gap(10).children(|ui| {
                                    ui.text(crate::lang::tr("動態驗證碼")).w(82).text_sm().muted();
                                    ui.text(format!("{} {}", &code[..split], &code[split..]))
                                        .text_size(19)
                                        .font_semibold()
                                        .tabular_nums(true);
                                    ui.spacer();
                                    ui.progress(left as f64 / period as f64).w(62);
                                    small(ui, &crate::lang::localized!("{left} 秒","{left}s"));
                                    if icon_button(ui, I::Copy, crate::lang::tr("複製驗證碼")) {
                                        clip.copy(ui, &code);
                                    }
                                });

                            } else {
                                ui.text(crate::lang::tr("無法產生驗證碼，請檢查金鑰格式"))
                                    .text_color(t.danger);
                            }
                        }

                        if !i.deleted && !i.archived {self.related(ui,i);
                            if !offline && i.editable() && i.kind==1 && !i.get("password").is_empty() {
                                if let Some(group)=i.groups.duplicate {
                                    for other in v.items.iter().filter(|x|x.id!=i.id && x.groups.duplicate==Some(group)){
                                        let fields=review::differences(i,other,v.local);
                                        if fields.is_empty(){continue}
                                        ui.row().w_fill().items_center().gap(10).children(|ui|{
                                            ui.text(&other.name).text_sm().muted().w_fill().truncate();
                                            if ui.button(crate::lang::tr("合併欄位")).small().ghost().clicked(){
                                                self.reveal=false;self.review=Some(review::Review::Merge(i.id,other.id,fields));
                                            }
                                        });
                                    }
                                }
                                if ui.button(crate::lang::tr("引導更換密碼")).small().ghost().icon(I::Key).clicked(){
                                    self.reveal=false;self.review=Some(review::Review::Rotate(review::Rotation::new(i.id)));
                                }
                            }
                            if !offline && i.editable() && let Some(group)=i.groups.duplicate && ui.button(crate::lang::tr("保留此筆並清理副本")).small().outline().clicked(){
                                let choices=v.items.iter().filter(|x|x.id!=i.id && x.groups.duplicate==Some(group)).map(|x|(x.id,false)).collect();
                                self.reveal=false;
                                self.review=Some(review::Review::Copies(i.id,choices));
                            }
                        }
                        if i.insecure_site(){
                            ui.text(crate::lang::tr("此項目包含未加密的 HTTP 網址。請核對網站是否支援 HTTPS。")).text_sm().text_color(t.warning).w_fill();
                        }
                    });
                if i.has_passkey{
                    ui.separator();
                    ui.column().w_fill().px(13).gap(8).children(|ui|{
                        ui.row().gap(8).items_center().children(|ui|{
                            ui.icon(I::Key).size(16).text_color(t.ring);ui.text(crate::lang::tr("通行金鑰")).font_semibold();
                        });
                        if i.passkeys.is_empty(){small(ui,crate::lang::tr("此金鑰已過期或格式不支援"));}
                        for c in &i.passkeys{
                            ui.row().w_fill().items_center().gap(10).children(|ui|{
                                ui.column().w_fill().gap(3).children(|ui|{
                                    ui.text(&c.rp).w_fill().truncate();
                                    ui.text(&c.name).muted().text_sm().w_fill().truncate();
                                });
                                ui.badge("ES256");
                                if !offline&&i.editable()&&icon_button(ui,I::Trash,crate::lang::tr("移除通行金鑰")){self.forget=Some(c.idx);}
                            });
                            if self.forget==Some(c.idx){
                                ui.text(crate::lang::tr("移除後可能無法登入。請先確認網站有其他登入方式。此操作不會撤銷網站上的登記。")).w_fill().text_sm().text_color(t.warning);
                                ui.row().gap(8).children(|ui|{
                                    if ui.button(crate::lang::tr("取消")).ghost().clicked(){self.forget=None;}
                                    if ui.button(crate::lang::tr("確認移除金鑰")).danger().disabled(offline||!i.editable()).clicked(){
                                        let mut edited=i.clone();edited.key_edit=Some(passkey::Edit::Remove(c.idx));change=Some(Change::Save(Box::new(edited)));self.forget=None;
                                    }
                                });
                            }
                        }
                    });
                }
                if (v.local||!i.attachments.is_empty()||(!offline&&i.editable())) && let Some(op) = files(ui, i, offline || !i.editable(),v.local,offline&&!v.local, &mut self.file_prompt)
                    {
                        change = Some(Change::Files(i.id, op));
                }
                ui.column()
                    .w_fill()
                    .px(12)
                    .gap(13)
                    .children(|ui| {
                        for &(field, name, secret) in vault::fields(i.kind) {
                            if i.kind==1 || field == "password" || field == "totp" || i.get(field).is_empty() {
                                continue;
                            }
                            data_row(ui, clip, crate::lang::tr(name), i.get(field), secret && !self.reveal);
                        }
                        for (name, val, secret) in &i.custom {
                            data_row(ui, clip, name, val, *secret && !self.reveal);
                        }
                        if !i.notes.is_empty() {
                            data_row(ui, clip, crate::lang::tr("筆記"), &i.notes, false);
                        }
                        if let Some((_, folder)) = v.folders.iter().find(|(id, _)| id == &i.folder)
                        {
                            small(ui, &crate::lang::localized!("資料夾  ·  {folder}","Folder  ·  {folder}"));
                        }
                        if !i.history.is_empty() {
                            ui.collapsible(crate::lang::tr("密碼歷程")).children(|ui| {
                                for (date, password) in &i.history {
                                    data_row(ui, clip, date.get(..10).unwrap_or(date), password, !self.reveal);
                                }
                            });
                        }
                        if i.notes.is_empty() && i.kind == 2 {
                            small(ui, crate::lang::tr("尚無筆記內容"));
                        }
                        if !i.editable() {
                            small(ui, crate::lang::tr("此項目僅供檢視"));
                        }
                    });
            });
        });
        change
    }
}
fn login_row(ui: &mut Ui<'_>, clip: &mut Clip, label: &str, value: &str, masked: bool) {
    let t = ui.theme();
    let name = crate::lang::tr(label);
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        ui.text(name).text_sm().muted().w(82);
        if masked {
            ui.text("••••••••••••")
                .letter_spacing(1)
                .text_size(16)
                .w_fill();
        } else if label == "密碼" {
            ui.text(value).mono().w_fill();
        } else {
            ui.text(value).w_fill().text_color(if label == "網站" {
                t.ring
            } else {
                t.foreground
            });
        }
        if icon_button(
            ui,
            I::Copy,
            &crate::lang::localized!("複製{name}", "Copy {name}"),
        ) {
            clip.copy(ui, value);
        }
    });
}

fn data_row(ui: &mut Ui<'_>, clip: &mut Clip, name: &str, value: &str, masked: bool) {
    ui.row().w_fill().gap(8).items_center().children(|ui| {
        ui.column().gap(5).w_fill().children(|ui| {
            ui.text(name).text_sm().muted().w_fill();
            ui.text(if masked {
                "••••••••"
            } else {
                value
            })
            .w_fill();
        });
        if icon_button(
            ui,
            I::Copy,
            &crate::lang::localized!("複製{name}", "Copy {name}"),
        ) {
            clip.copy(ui, value);
        }
    });
}

fn editor(ui: &mut Ui<'_>, v: &Vault, item: &mut Item, blocked: bool) -> (bool, bool) {
    let mut cancel = false;
    let mut save = false;
    let t = ui.theme();
    ui.row().w_fill().gap(10).items_center().children(|ui| {
        ui.title(if item.id.is_nil() {
            crate::lang::tr("新增項目")
        } else {
            crate::lang::tr("編輯項目")
        });
        ui.spacer();
        cancel = ui.button(crate::lang::tr("取消")).ghost().clicked();
        save = ui
            .button(crate::lang::tr("儲存"))
            .primary()
            .icon(I::Check)
            .disabled(blocked || item.name.trim().is_empty())
            .clicked()
            || (!blocked
                && !item.name.trim().is_empty()
                && ui.shortcut_pressed(Shortcut::command('s')));
    });
    ui.scroll()
        .fill()
        .p(20)
        .gap(12)
        .bg(t.surface)
        .rounded(9)
        .children(|ui| {
            let types = vault::TYPES.map(|(k, n)| (k, crate::lang::tr(n)));
            if item.id.is_nil()
                && ui
                    .select(&mut item.kind, if v.local { &types[..2] } else { &types })
                    .w_fill()
                    .aria_label(crate::lang::tr("項目類型"))
                    .changed()
            {
                item.data.clear();
            }
            small(ui, crate::lang::tr("名稱"));
            text_field(ui, |ui| {
                ui.text_input(&mut item.name)
                    .aria_label(crate::lang::tr("名稱"))
                    .placeholder(crate::lang::tr("項目名稱"))
                    .w_fill()
                    .autofocus();
            });
            ui.key(item.kind, |ui| {
                for &(field, name, secret) in vault::fields(item.kind) {
                    let name = crate::lang::tr(name);
                    let val = item.data.entry(field).or_default();
                    ui.row().w_fill().items_center().children(|ui| {
                        small(ui, name);
                        if field == "password" {
                            ui.spacer();
                            if ui
                                .button(crate::lang::tr("產生新密碼"))
                                .icon(I::Shuffle)
                                .ghost()
                                .small()
                                .clicked()
                            {
                                let mut g = Generator::default();
                                g.roll();
                                *val = g.value;
                            }
                        }
                    });
                    text_field(ui, |ui| {
                        let input = ui.text_input(val).w_fill().aria_label(name);
                        if field == "privateKey" {
                            input.multiline(4).password().revealable();
                        } else if secret {
                            input.password().revealable();
                        }
                    });
                }
            });
            small(ui, crate::lang::tr("筆記"));
            text_field(ui, |ui| {
                ui.textarea(&mut item.notes)
                    .w_fill()
                    .aria_label(crate::lang::tr("筆記"))
                    .multiline(4);
            });
            if !v.folders.is_empty() {
                let mut options = vec![(String::new(), crate::lang::tr("無資料夾").to_string())];
                options.extend(v.folders.clone());
                ui.select(&mut item.folder, &options)
                    .aria_label(crate::lang::tr("資料夾"))
                    .w_fill();
            }
            ui.checkbox(&mut item.favorite, crate::lang::tr("加入我的最愛"));
            let mut remove = None;
            for (idx, (name, value, hidden)) in item.additions.iter_mut().enumerate() {
                ui.row().w_fill().gap(8).children(|ui| {
                    text_field(ui, |ui| {
                        ui.text_input(name)
                            .placeholder(crate::lang::tr("欄位名稱"))
                            .w(170);
                        let input = ui
                            .text_input(value)
                            .w_fill()
                            .placeholder(crate::lang::tr("內容"));
                        if *hidden {
                            input.password().revealable();
                        } else {
                            drop(input);
                        }
                    });
                    ui.checkbox(hidden, crate::lang::tr("隱藏"));
                    if icon_button(ui, I::Trash, crate::lang::tr("移除新欄位")) {
                        remove = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove {
                item.additions.remove(idx);
            }
            if ui
                .button(crate::lang::tr("新增自訂欄位"))
                .icon(I::Plus)
                .outline()
                .clicked()
            {
                item.additions.push((String::new(), String::new(), true));
            }
        });
    (save, cancel)
}

fn generator(
    ui: &mut Ui<'_>,
    g: &mut Generator,
    history: &mut Vec<Zeroizing<String>>,
    clip: &mut Clip,
) {
    use crate::lang::tr;
    use generate::Mode;
    let t = ui.theme();
    if g.value.is_empty() && (g.mode != Mode::Password || g.groups.contains(&true)) {
        g.roll();
    }
    ui.scroll().fill().gap(18).p(12).children(|ui| {
        ui.title(tr("密碼產生器"));
        let before = g.mode;
        ui.segmented(&mut g.mode)
            .aria_label(tr("密碼產生器"))
            .children(|v| {
                v.item(Mode::Password, tr("密碼"));
                v.item(Mode::Passphrase, tr("密碼片語"));
                v.item(Mode::Pin, "PIN");
                v.item(Mode::Username, tr("使用者名稱"));
            });
        if before != g.mode {
            g.roll();
        }
        ui.column()
            .w_fill()
            .gap(18)
            .bg(t.surface)
            .rounded(8)
            .p(20)
            .children(|ui| {
                if g.value.is_empty() {
                    ui.text(tr(if g.mode == Mode::Username {
                        "請輸入電子郵件或網域"
                    } else {
                        "請至少選擇一種字元"
                    }))
                    .text_color(t.danger);
                } else {
                    ui.text(&g.value).text_size(20).mono().w_fill();
                }
                ui.row().gap(10).children(|ui| {
                    if ui
                        .button(if g.mode == Mode::Password {
                            tr("複製密碼")
                        } else {
                            tr("複製")
                        })
                        .primary()
                        .icon(I::Copy)
                        .disabled(g.value.is_empty())
                        .clicked()
                        && clip.try_copy(ui, &g.value)
                        && history.first().is_none_or(|v| **v != g.value)
                    {
                        history.insert(0, Zeroizing::new(g.value.clone()));
                        history.truncate(10);
                    }
                    if ui
                        .button(crate::lang::tr("重新產生"))
                        .icon(I::Refresh)
                        .clicked()
                    {
                        g.roll();
                    }
                });
                ui.separator();
                if g.mode == Mode::Password {
                    ui.text(crate::lang::localized!(
                        "長度　{} 個字元",
                        "Length  {} characters",
                        g.size
                    ))
                    .font_semibold();
                    let mut changed = ui.slider(&mut g.size, 8..=128).step(1).w_fill().changed();
                    for (name, flag) in [
                        crate::lang::tr("小寫字母  a–z"),
                        crate::lang::tr("大寫字母  A–Z"),
                        crate::lang::tr("數字  2–9"),
                        crate::lang::tr("特殊符號  !@#$"),
                    ]
                    .into_iter()
                    .zip(&mut g.groups)
                    {
                        changed |= ui.switch(flag, name).changed();
                    }
                    if changed {
                        g.roll();
                    }
                    small(
                        ui,
                        crate::lang::tr("略過容易混淆的字元，例如大寫 I、小寫 l 和數字 1。"),
                    );
                } else {
                    let mut changed = false;
                    match g.mode {
                        Mode::Pin => {
                            ui.text(format!("PIN · {}", g.digits));
                            changed |= ui.slider(&mut g.digits, 4..=16).step(1).w_fill().changed();
                        }
                        Mode::Passphrase => {
                            ui.text(crate::lang::localized!("{} 個單字", "{} words", g.words));
                            changed |= ui.slider(&mut g.words, 3..=20).step(1).w_fill().changed();
                            changed |= ui
                                .select(
                                    &mut g.separator,
                                    &[
                                        ("-", "–"),
                                        (" ", "Space"),
                                        (".", "."),
                                        ("_", "_"),
                                        ("/", "/"),
                                    ],
                                )
                                .aria_label(tr("分隔符號"))
                                .changed();
                        }
                        Mode::Username => {
                            changed |= ui
                                .select(
                                    &mut g.username,
                                    &[
                                        (0, tr("隨機單字")),
                                        (1, "name+tag@example.org"),
                                        (2, "name@example.org"),
                                    ],
                                )
                                .aria_label(tr("使用者名稱"))
                                .w_fill()
                                .changed();
                            if g.username != 0 {
                                changed |= text_field(ui, |ui| {
                                    ui.text_input(&mut g.address)
                                        .placeholder(if g.username == 1 {
                                            "name@example.org"
                                        } else {
                                            "example.org"
                                        })
                                        .aria_label(tr("電子郵件或網域"))
                                        .w_fill()
                                        .changed()
                                });
                            }
                        }
                        Mode::Password => unreachable!(),
                    }
                    if g.mode == Mode::Passphrase || (g.mode == Mode::Username && g.username == 0) {
                        changed |= ui.switch(&mut g.capital, tr("首字母大寫")).changed();
                        changed |= ui.switch(&mut g.number, tr("加入數字")).changed();
                    }
                    if changed {
                        g.roll();
                    }
                }
            });
        if !history.is_empty() {
            ui.row().items_center().w_fill().children(|ui| {
                ui.text(tr("最近複製 · 鎖定時清除")).font_medium();
                ui.spacer();
                if ui.button(tr("清除歷程")).ghost().small().clicked() {
                    history.clear();
                }
            });
            for (idx, value) in history.iter().enumerate() {
                ui.row().items_center().w_fill().gap(8).children(|ui| {
                    ui.text(format!("{}    ••••••••••••", idx + 1))
                        .mono()
                        .muted();
                    ui.spacer();
                    if ui.button(tr("載入")).small().ghost().clicked() {
                        g.value.zeroize();
                        g.value = (**value).clone();
                    }
                    if ui.button(tr("複製")).small().ghost().clicked() {
                        clip.copy(ui, value);
                    }
                });
            }
        }
    });
}
fn file_picker(ui: &mut Ui<'_>, form: &mut local::Form) {
    use cpui::FileDialog;
    if ui
        .segmented(&mut form.create)
        .w_fill()
        .aria_label(crate::lang::tr("KeePass 操作"))
        .children(|g| {
            g.item(false, crate::lang::tr("開啟現有檔案"));
            g.item(true, crate::lang::tr("建立 KDBX 4.1"));
        })
    {
        form.path.clear();
        form.write = false;
    }
    if let Some(p) = ui.file_dialog_result("db").and_then(|a| a.first()) {
        form.path = p.clone();
        if form.create && form.path.extension().is_none() {
            form.path.set_extension("kdbx");
        }
    }
    if let Some(p) = ui.file_dialog_result("keyfile").and_then(|a| a.first()) {
        form.keyfile = p.clone();
    }
    if ui
        .button(if form.create {
            crate::lang::tr("選擇儲存位置")
        } else {
            crate::lang::tr("選擇 KDBX 檔案")
        })
        .icon(I::Folder)
        .outline()
        .w_fill()
        .clicked()
    {
        let dlg = if form.create {
            FileDialog::save_file().file_name("Vault.kdbx")
        } else {
            FileDialog::open_file()
        };
        ui.show_file_dialog("db", dlg.filter("KeePass", &["kdbx"]));
    }
    if !form.path.as_os_str().is_empty() {
        ui.text(form.path.to_string_lossy())
            .text_sm()
            .w_fill()
            .truncate();
    }
    ui.row().items_center().w_fill().gap(8).children(|ui| {
        if ui
            .button(crate::lang::tr("金鑰檔（選填）"))
            .icon(I::Key)
            .ghost()
            .clicked()
        {
            ui.show_file_dialog("keyfile", FileDialog::open_file());
        }
        if let Some(name) = form.keyfile.file_name() {
            ui.text(name.to_string_lossy())
                .muted()
                .text_sm()
                .w_fill()
                .truncate();
            if icon_button(ui, I::Close, crate::lang::tr("移除金鑰檔")) {
                form.keyfile.clear();
            }
        }
    });
}
impl bridge::Bridge {
    pub fn confirm(
        &self,
        ui: &mut Ui<'_>,
        v: &Vault,
        destination: &str,
        writable: bool,
        choice: &mut Option<bridge::Decision>,
    ) -> bool {
        let req = self.request.as_ref().unwrap();
        if Instant::now() >= req.until || ui.key_pressed(Key::Escape) {
            return true;
        }
        ui.request_repaint_after(Duration::from_millis(250));
        if let Some(s) = &req.save {
            let remaining = req.until.saturating_duration_since(Instant::now());
            let delay = remaining > Duration::from_millis(89300);
            let count = req.targets(v).count();
            let update = count > 0;
            let mut cancel = false;
            ui.column().fill().center().children(|ui| {
                ui.card().w(548).p(24).gap(14).children(|ui| {
                    ui.row().items_center().gap(10).children(|ui| {
                        let accent = ui.theme().ring;
                        ui.icon(I::Key).size(22).text_color(accent);
                        ui.title(if update {
                            crate::lang::tr("更新已儲存的密碼？")
                        } else {
                            crate::lang::tr("儲存新的登入資料？")
                        });
                    });
                    ui.text(&req.origin).w_fill().font_semibold().text_size(19);
                    let theme = ui.theme();
                    ui.column()
                        .w_fill()
                        .bg(theme.muted)
                        .rounded(8)
                        .p(12)
                        .gap(7)
                        .children(|ui| {
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.icon(if v.local { I::Database } else { I::Cloud })
                                    .size(15)
                                    .text_color(theme.ring);
                                small(ui, crate::lang::tr("保險庫"));
                                ui.text(destination)
                                    .w_fill()
                                    .truncate()
                                    .tooltip(destination);
                            });
                            if !update {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    ui.icon(I::User).size(15).text_color(theme.ring);
                                    small(ui, crate::lang::tr("帳號"));
                                    ui.text(&s.username).w_fill();
                                });
                            }
                        });
                    ui.text(if update {
                        crate::lang::tr("請先確認網站已接受新密碼，再選擇要更新的項目。")
                    } else {
                        crate::lang::tr("請先確認網站已接受這組登入資料。")
                    })
                    .text_sm()
                    .muted()
                    .w_fill();
                    if update {
                        ui.scroll()
                            .w_fill()
                            .h((count.min(3) * 49) as i32)
                            .gap(8)
                            .children(|ui| {
                                for i in req.targets(v) {
                                    ui.row().items_center().w_fill().gap(10).children(|ui| {
                                        tile(ui, i, 34);
                                        ui.column().gap(4).w_fill().children(|ui| {
                                            ui.text(&i.name).font_semibold().w_fill().truncate();
                                            ui.text(i.get("username")).muted().w_fill().truncate();
                                        });
                                        if !i.editable() {
                                            small(ui, crate::lang::tr("唯讀"));
                                        } else if ui
                                            .button(crate::lang::tr("更新密碼"))
                                            .primary()
                                            .disabled(delay || !writable)
                                            .clicked()
                                        {
                                            *choice = Some(bridge::Decision::Save(Some(i.id)));
                                        }
                                    });
                                }
                            });
                    } else if ui
                        .button(crate::lang::tr("儲存登入資料"))
                        .primary()
                        .w_fill()
                        .disabled(delay || !writable)
                        .clicked()
                    {
                        *choice = Some(bridge::Decision::Save(None));
                    }
                    ui.row().items_center().w_fill().children(|ui| {
                        small(
                            ui,
                            &crate::lang::localized!(
                                "{} 秒後捨棄",
                                "Discard in {}s",
                                remaining.as_secs() + 1
                            ),
                        );
                        ui.spacer();
                        cancel = ui.button(crate::lang::tr("這次不要")).outline().clicked();
                    });
                });
            });
            return cancel || choice.is_some();
        }
        if let Some(op) = &req.passkey {
            return passkey_dialog(ui, req, op, v, writable, choice);
        }
        let mut close = false;
        ui.column().fill().center().children(|ui| {
            ui.card().w(580).p(24).gap(14).children(|ui| {
                ui.title(crate::lang::tr("確認填入登入資料"));
                ui.text(&req.origin).w_fill().font_semibold().text_size(20);
                ui.text(crate::lang::localized!(
                    "{} 秒後取消",
                    "Cancel in {}s",
                    req.until
                        .saturating_duration_since(Instant::now())
                        .as_secs()
                        + 1
                ))
                .muted()
                .text_sm();
                small(
                    ui,
                    crate::lang::tr("請確認網址。選取帳號後，網站就能讀取登入資料。"),
                );
                ui.scroll().h(260).w_fill().gap(8).children(|ui| {
                    let mut found = false;
                    for i in v.items.iter().filter(|i| req.matches(i)) {
                        found = true;
                        ui.row().w_fill().gap(12).items_center().children(|ui| {
                            tile(ui, i, 36);
                            ui.column().w_fill().gap(4).children(|ui| {
                                ui.text(&i.name).w_fill().truncate().font_medium();
                                ui.text(i.get("username")).w_fill().truncate().muted();
                            });
                            if ui
                                .button(crate::lang::tr("填入"))
                                .primary()
                                .disabled(
                                    req.until.saturating_duration_since(Instant::now())
                                        > Duration::from_millis(29500),
                                )
                                .clicked()
                            {
                                if let Err(e) = req.approve(i) {
                                    ui.toast(e.to_string());
                                }
                                close = true;
                            }
                        });
                    }
                    if !found {
                        ui.text(crate::lang::tr("找不到符合此 HTTPS 網址的登入資料。"))
                            .muted();
                    }
                });
                close |= ui
                    .button(crate::lang::tr("取消"))
                    .outline()
                    .w_fill()
                    .clicked();
            });
        });
        close
    }
}

fn files(
    ui: &mut Ui<'_>,
    item: &Item,
    readonly: bool,
    local: bool,
    offline: bool,
    prompt: &mut Option<attachments::Prompt>,
) -> Option<attachments::Operation> {
    use attachments::{Operation, Prompt};
    use cpui::FileDialog;
    let mut op = None;
    let t = ui.theme();
    ui.column().w_fill().px(13).gap(6).children(|ui| {
        ui.row().w_fill().items_center().gap(7).children(|ui| {
            ui.icon(I::Paperclip)
                .size(16)
                .text_color(t.muted_foreground);
            ui.text(crate::lang::localized!(
                "附件  {}",
                "Attachments  {}",
                item.attachments.len()
            ))
            .font_semibold();
            ui.spacer();
            if !readonly {
                if ui
                    .button(crate::lang::tr("新增附件"))
                    .small()
                    .icon(I::Plus)
                    .ghost()
                    .clicked()
                {
                    ui.show_file_dialog(
                        "add-files",
                        if local {
                            FileDialog::open_files()
                        } else {
                            FileDialog::open_file()
                        },
                    );
                }
                if let Some(paths) = ui.file_dialog_result("add-files").filter(|p| !p.is_empty()) {
                    op = Some(Operation::Add(paths.to_vec()));
                }
            }
        });
        if !item.attachments.is_empty() {
            small(
                ui,
                if offline {
                    crate::lang::tr("連線後可下載附件。")
                } else if local {
                    crate::lang::tr("匯出時會建立未加密的檔案。")
                } else {
                    crate::lang::tr("顯示加密後大小。匯出檔案不含加密保護。")
                },
            );
        }
        for (name, len) in &item.attachments {
            ui.key(name, |ui| {
                ui.row()
                    .w_fill()
                    .px(8)
                    .h(39)
                    .gap(6)
                    .items_center()
                    .rounded(6)
                    .bg(t.muted)
                    .children(|ui| {
                        ui.icon(I::File).size(16).text_color(t.ring);
                        ui.text(name).w_fill().truncate().tooltip(name);
                        small(ui, &attachments::size(*len));
                        if !offline && icon_button(ui, I::DownloadLine, crate::lang::tr("匯出附件"))
                        {
                            let file = if attachments::safe_name(name) {
                                name.as_str()
                            } else {
                                "attachment.bin"
                            };
                            ui.show_file_dialog("export", FileDialog::save_file().file_name(file));
                        }
                        if let Some(path) = ui.file_dialog_result("export").and_then(|v| v.first())
                        {
                            op = Some(Operation::Export(name.clone(), path.clone()));
                        }
                        if !readonly {
                            if icon_button(ui, I::Edit, crate::lang::tr("重新命名附件")) {
                                *prompt = Some(Prompt::Rename(name.clone(), name.clone()));
                            }
                            if icon_button(ui, I::Trash, crate::lang::tr("移除附件")) {
                                *prompt = Some(Prompt::Remove(name.clone()));
                            }
                        }
                    });
            });
        }
        let mut cancel = false;
        match prompt {
            Some(Prompt::Remove(name)) => {
                ui.text(if local {
                    crate::lang::localized!(
                        "從目前項目移除「{name}」？歷史版本與備份仍會保留附件。",
                        "Remove “{name}”? History and backups will retain the file."
                    )
                } else {
                    crate::lang::localized!(
                        "從伺服器永久刪除附件「{name}」？",
                        "Permanently delete “{name}” from the server?"
                    )
                })
                .text_sm()
                .w_fill();
                ui.row().w_fill().gap(8).children(|ui| {
                    cancel = ui.button(crate::lang::tr("取消")).ghost().clicked();
                    if ui
                        .button(crate::lang::tr("確認移除"))
                        .danger()
                        .disabled(readonly)
                        .clicked()
                    {
                        op = Some(Operation::Remove(name.clone()));
                    }
                });
            }
            Some(Prompt::Rename(old, new)) => {
                ui.row().w_fill().items_center().gap(7).children(|ui| {
                    let enter = text_field(ui, |ui| {
                        ui.text_input(new)
                            .aria_label(crate::lang::tr("附件名稱"))
                            .autofocus()
                            .w_fill()
                            .submitted()
                    });
                    let valid = !readonly && new != old && attachments::safe_name(new);
                    cancel = ui.button(crate::lang::tr("取消")).ghost().clicked();
                    if (ui
                        .button(crate::lang::tr("重新命名"))
                        .primary()
                        .disabled(!valid)
                        .clicked()
                        || enter)
                        && valid
                    {
                        op = Some(Operation::Rename(old.clone(), new.clone()));
                    }
                });
            }
            None => {}
        }
        if cancel {
            *prompt = None;
        }
    });
    op
}

fn passkey_dialog(
    ui: &mut Ui<'_>,
    req: &bridge::Request,
    op: &passkey::Ceremony,
    v: &Vault,
    writable: bool,
    choice: &mut Option<bridge::Decision>,
) -> bool {
    let mut cancel = false;
    let remaining = req.until.saturating_duration_since(Instant::now());
    let delay = remaining > Duration::from_millis(89400);
    ui.column().fill().center().children(|ui| {
        ui.card().w(580).p(24).gap(13).children(|ui| {
            ui.title(if op.create {
                crate::lang::tr("建立通行金鑰")
            } else {
                crate::lang::tr("使用通行金鑰登入")
            });
            ui.text(&req.origin).w_fill().font_semibold().text_size(19);
            ui.text(crate::lang::localized!(
                "憑證網域  ·  {}",
                "Relying party  ·  {}",
                op.rp
            ))
            .w_fill();
            if op.create {
                ui.text(crate::lang::localized!(
                    "帳號  ·  {}",
                    "Account  ·  {}",
                    op.username
                ))
                .w_fill();
                if !writable {
                    small(ui, crate::lang::tr("請開啟可編輯的保險庫"));
                } else if op.excluded(v) {
                    small(ui, crate::lang::tr("保險庫已有符合的通行金鑰"));
                } else if ui
                    .button(crate::lang::tr("以 Windows Hello 確認並新增登入項目"))
                    .w_fill()
                    .primary()
                    .disabled(delay)
                    .clicked()
                {
                    *choice = Some(bridge::Decision::Key(passkey::Choice::Create));
                }
            } else {
                ui.scroll().w_fill().h(165).gap(8).children(|ui| {
                    let mut count = 0;
                    for item in v.items.iter().filter(|i| !i.archived && !i.deleted) {
                        for (idx, c) in item
                            .passkeys
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| op.matches(c))
                        {
                            count += 1;
                            ui.row().w_fill().gap(10).items_center().children(|ui| {
                                ui.column().w_fill().gap(4).children(|ui| {
                                    ui.text(&c.name).w_fill().truncate().font_semibold();
                                    ui.text(&item.name).muted().text_sm().w_fill().truncate();
                                });
                                if ui
                                    .button(crate::lang::tr("Windows Hello 登入"))
                                    .primary()
                                    .disabled(delay)
                                    .clicked()
                                {
                                    *choice = Some(bridge::Decision::Key(passkey::Choice::Sign(
                                        item.id, idx,
                                    )));
                                }
                            });
                        }
                    }
                    if count == 0 {
                        small(ui, crate::lang::tr("目前分頁沒有符合網站要求的通行金鑰"));
                    }
                });
            }
            small(
                ui,
                &crate::lang::localized!(
                    "請核對網址及帳號。{} 秒後逾時",
                    "Verify the site and account. Expires in {}s",
                    remaining.as_secs() + 1
                ),
            );
            cancel = ui
                .button(crate::lang::tr("取消"))
                .outline()
                .w_fill()
                .clicked();
        });
    });
    cancel || choice.is_some()
}
// Keep CPUI's one-pixel focus border. The outer ring is still useful on buttons
// and other controls, so only override the theme while building a text field.
fn text_field<R>(ui: &mut Ui<'_>, draw: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    let mut t = ui.theme();
    t.ring = t.ring.alpha(0.);
    t.accent = t.border.mix(t.ring.alpha(1.), 0.72);
    ui.with_theme(t, draw)
}
