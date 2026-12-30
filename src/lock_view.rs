use super::*;
use crate::blood::{IconName as I, Place};
use crate::lang::tr;
use windows_sys::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DwmSetWindowAttribute,
};

#[derive(Default)]
pub(crate) struct Backdrop {
    applied: Option<(isize, bool)>,
    acrylic: bool,
}
impl Backdrop {
    pub(crate) fn background(&mut self, ui: &Ui<'_>, glass: bool) -> Color {
        let t = ui.theme();
        // The software renderer keeps per-pixel alpha. Always paint an opaque
        // base outside the lock screen, including on the first unlocked frame.
        if let Some(handle) = ui.hwnd() {
            let state = (handle.get(), glass);
            if self.applied != Some(state) {
                let material = if glass {
                    DWMSBT_TRANSIENTWINDOW
                } else {
                    DWMSBT_NONE
                };
                // SAFETY: the handle belongs to this frame's main window. DWM
                // copies the i32 attribute synchronously.
                self.acrylic = unsafe {
                    DwmSetWindowAttribute(
                        state.0 as _,
                        DWMWA_SYSTEMBACKDROP_TYPE as u32,
                        (&material as *const i32).cast(),
                        size_of_val(&material) as u32,
                    )
                } >= 0;
                self.applied = Some(state);
            }
        }
        if !glass {
            return t.background;
        }
        // Use a denser tint on systems without the Windows 11 backdrop.
        if !self.acrylic {
            return t.background.alpha(0.86);
        }
        if t.is_dark() {
            Color::hex(0x08090d).alpha(0.66)
        } else {
            Color::hex(0xffffff).alpha(0.72)
        }
    }
}

impl Bloodwarden {
    pub(crate) fn unlock_view(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let busy = self.pending.is_some();
        let (name, host) = self.account_identity(self.index);
        let label = tr(if self.server == 4 {
            "開啟 KeePass"
        } else {
            "重新登入"
        });
        ui.column().fill().drag_window().children(|_| {});
        ui.overlay(Place::Center)
            .w(328)
            .gap(18)
            .items_center()
            .children(|ui| {
                chrome::account_avatar(ui, &name, 64);
                ui.column().w_fill().gap(4).items_center().children(|ui| {
                    ui.text(&name)
                        .font_semibold()
                        .text_size(20)
                        .text_align(crate::blood::Align::Center)
                        .w_fill()
                        .truncate()
                        .tooltip(&name);
                    let host = host.strip_prefix("https://").unwrap_or(&host);
                    ui.text(host)
                        .text_sm()
                        .muted()
                        .text_align(crate::blood::Align::Center)
                        .w_fill()
                        .truncate()
                        .tooltip(host);
                });
                let mut submit = false;
                ui.row()
                    .w_fill()
                    .h(46)
                    .pl(16)
                    .pr(7)
                    .gap(9)
                    .items_center()
                    .rounded(23)
                    .bg(graphite::strong(t))
                    .border(1, t.foreground.alpha(0.14))
                    .children(|ui| {
                        ui.icon(I::LockKeyhole)
                            .square(16)
                            .text_color(t.muted_foreground);
                        submit = ui
                            .text_input(&mut self.password)
                            .unframed()
                            .w_fill()
                            .password()
                            .revealable()
                            .autofocus()
                            .aria_label(tr("主密碼"))
                            .placeholder(tr("主密碼"))
                            .submitted();
                        submit |= ui.with_theme(t.with_radius(18), |ui| {
                            ui.button(label)
                                .icon(I::ChevronRight)
                                .icon_only()
                                .primary()
                                .disabled(self.password.is_empty())
                                .loading(busy)
                                .tooltip(label)
                                .clicked()
                        });
                    });
                if submit && !busy && !self.password.is_empty() {
                    self.login(false);
                }
                if !self.error.is_empty() {
                    ui.text(tr(&self.error))
                        .text_color(t.danger)
                        .text_sm()
                        .w_fill()
                        .text_align(crate::blood::Align::Center);
                }
                if self.ticket.is_some()
                    && ui
                        .button(tr("使用 Windows Hello 解鎖"))
                        .icon(I::ShieldCheck)
                        .ghost()
                        .disabled(busy)
                        .clicked()
                {
                    self.hello_login();
                }
                ui.row().items_center().gap(6).children(|ui| {
                    if self.server != 4
                        && cache::path(self.address(), &self.email).is_some_and(|p| p.is_file())
                    {
                        if ui
                            .button(crate::lang::localized!(
                                "離線開啟",
                                "Open offline",
                                "离线打开"
                            ))
                            .icon(I::WifiOff)
                            .small()
                            .ghost()
                            .disabled(busy)
                            .tooltip(tr("以主密碼離線開啟（唯讀）"))
                            .clicked()
                        {
                            if self.password.is_empty() {
                                self.browser.unlock_options = true;
                            } else {
                                self.login(true);
                            }
                        }
                        ui.row().w(1).h(14).bg(t.foreground.alpha(0.16));
                    }
                    if ui
                        .button(tr("更多解鎖選項"))
                        .icon_end(I::ChevronRight)
                        .small()
                        .ghost()
                        .disabled(busy)
                        .clicked()
                    {
                        self.browser.unlock_options = true;
                    }
                });
            });
    }
}

// Keep the expanded form scrollable at high DPI and when an authentication
// challenge or a key file adds extra rows.
impl Bloodwarden {
    pub(crate) fn unlock_options_view(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        let height = ui.window_size().1 - 118.;
        let busy = self.pending.is_some();
        let file = if self.server == 4 {
            None
        } else {
            cache::path(self.address(), &self.email).filter(|p| p.is_file())
        };
        let dialog = ("forget-offline", self.epoch);
        let mut back = false;
        let mut change_source = false;
        let mut submit = false;
        let mut offline = false;
        let mut hello = false;
        let (name, host) = self.account_identity(self.index);
        let mut theme = t.with_radius(12);
        theme.ring = t.foreground.alpha(0.22);
        ui.with_theme(theme, |ui| {
            ui.scroll().fill().children(|ui| {
                ui.column()
                    .w_fill()
                    .min_h(height)
                    .py(12)
                    .center()
                    .children(|ui| {
                        ui.column()
                            .w(402)
                            .rounded(24)
                            .px(22)
                            .py(18)
                            .gap(16)
                            .bg(t.surface.alpha(if t.is_dark() { 0.83 } else { 0.9 }))
                            .border(1, t.foreground.alpha(0.13))
                            .disabled(busy)
                            .children(|ui| {
                                ui.row().w_fill().items_center().gap(8).children(|ui| {
                                    back = ui
                                        .button(tr("返回"))
                                        .icon(I::ChevronLeft)
                                        .icon_only()
                                        .ghost()
                                        .tooltip(tr("返回"))
                                        .clicked();
                                    ui.spacer();
                                    ui.text(crate::lang::localized!(
                                        "解鎖選項",
                                        "Unlock options",
                                        "解锁选项"
                                    ))
                                    .font_semibold()
                                    .text_size(16);
                                    ui.spacer();
                                    let more = ui
                                        .button(crate::lang::localized!(
                                            "保險庫操作",
                                            "Vault actions",
                                            "密码库操作"
                                        ))
                                        .icon(I::Settings)
                                        .icon_only()
                                        .ghost()
                                        .tooltip(crate::lang::localized!(
                                            "保險庫操作",
                                            "Vault actions",
                                            "密码库操作"
                                        ))
                                        .response();
                                    ui.dropdown_menu(&more).children(|ui| {
                                        change_source = ui
                                            .menu_item(tr("關閉此保險庫並切換來源"))
                                            .icon(I::Layers)
                                            .clicked();
                                        if file.is_some() {
                                            ui.menu_separator();
                                            if ui
                                                .menu_item(tr("刪除此裝置的離線副本"))
                                                .icon(I::Trash)
                                                .danger()
                                                .clicked()
                                            {
                                                ui.open_dialog(dialog);
                                            }
                                        }
                                    });
                                });
                                ui.row()
                                    .items_center()
                                    .w_fill()
                                    .gap(12)
                                    .px(4)
                                    .children(|ui| {
                                        chrome::account_avatar(ui, &name, 42);
                                        ui.column().w_fill().gap(3).children(|ui| {
                                            ui.text(&name)
                                                .font_semibold()
                                                .text_size(15)
                                                .w_fill()
                                                .truncate()
                                                .tooltip(&name);
                                            let destination = if self.server == 4 {
                                                self.local.path.display().to_string()
                                            } else {
                                                self.address().to_owned()
                                            };
                                            ui.text(host.strip_prefix("https://").unwrap_or(&host))
                                                .text_sm()
                                                .muted()
                                                .w_fill()
                                                .truncate()
                                                .tooltip(destination);
                                        });
                                    });
                                settings::divider(ui);
                                ui.column().w_fill().gap(10).children(|ui| {
                                    credential_row(ui, I::LockKeyhole, |ui| {
                                        submit = ui
                                            .text_input(&mut self.password)
                                            .password()
                                            .revealable()
                                            .unframed()
                                            .autofocus()
                                            .w_fill()
                                            .placeholder(tr("主密碼"))
                                            .aria_label(tr("主密碼"))
                                            .submitted();
                                    });
                                    if self.server != 4 {
                                        credential_row(ui, I::Timer, |ui| {
                                            submit |= ui
                                                .text_input(&mut self.code)
                                                .unframed()
                                                .w_fill()
                                                .placeholder(crate::lang::localized!(
                                                    "驗證碼（選填）",
                                                    "Code (optional)",
                                                    "验证码（选填）"
                                                ))
                                                .aria_label(tr("驗證碼"))
                                                .submitted();
                                            ui.row().w(1).h(18).bg(t.foreground.alpha(0.13));
                                            ui.select(
                                                &mut self.device_code,
                                                &[(false, tr("驗證器")), (true, tr("新裝置郵件"))],
                                            )
                                            .small()
                                            .w(136)
                                            .aria_label(crate::lang::localized!(
                                                "驗證方式",
                                                "Verification method",
                                                "验证方式"
                                            ));
                                        });
                                    } else if self.ticket.is_none() {
                                        view::keyfile_picker(ui, &mut self.local);
                                    }
                                });
                                if self.server != 4 {
                                    settings::toggle(
                                        ui,
                                        &mut self.save_cache,
                                        &crate::lang::localized!(
                                            "保留加密離線副本",
                                            "Keep an encrypted offline copy",
                                            "保留加密离线副本"
                                        ),
                                        &crate::lang::localized!(
                                            "僅限個人保險庫",
                                            "Personal vault only",
                                            "仅限个人密码库"
                                        ),
                                        true,
                                    );
                                } else if self.ticket.is_none() {
                                    let editing = self.local.write;
                                    settings::toggle(
                                        ui,
                                        &mut self.local.write,
                                        tr("允許編輯 KDBX 4（實驗性）"),
                                        if editing {
                                            tr("每次儲存會備份原檔，並將格式更新為 KDBX 4.1。")
                                        } else {
                                            ""
                                        },
                                        true,
                                    );
                                }
                                if !self.error.is_empty() {
                                    ui.text(tr(&self.error))
                                        .text_color(t.danger)
                                        .text_sm()
                                        .w_fill();
                                }
                                ui.column().w_fill().gap(7).items_center().children(|ui| {
                                    let title = if self.server == 4 {
                                        tr("開啟 KeePass")
                                    } else {
                                        tr("重新登入")
                                    };
                                    submit |= ui
                                        .button(title)
                                        .primary()
                                        .large()
                                        .w_fill()
                                        .loading(busy)
                                        .clicked();
                                    if self.ticket.is_some() {
                                        hello = ui
                                            .button(tr("使用 Windows Hello 解鎖"))
                                            .icon(I::ShieldCheck)
                                            .ghost()
                                            .w_fill()
                                            .clicked();
                                    }
                                    if file.is_some() {
                                        offline = ui
                                            .button(crate::lang::localized!(
                                                "離線開啟（唯讀）",
                                                "Open offline (read-only)",
                                                "离线打开（唯读）"
                                            ))
                                            .small()
                                            .icon(I::WifiOff)
                                            .ghost()
                                            .tooltip(tr("以主密碼離線開啟（唯讀）"))
                                            .clicked();
                                    }
                                });
                            });
                    });
            });
        });
        if let Some(path) = file {
            ui.dialog(dialog)
                .title(tr("刪除此裝置的離線副本"))
                .children(|ui| {
                    ui.text(&name).font_semibold().w_fill().truncate();
                    ui.text(crate::lang::localized!(
                        "移除後需連線登入才能重新建立副本。",
                        "Sign in online to create a new copy after removal.",
                        "移除后需连接登录才能重新创建副本。"
                    ))
                    .w_fill()
                    .muted();
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.spacer();
                        if ui.button(tr("取消")).ghost().clicked() {
                            ui.close_dialog();
                        }
                        if ui.button(tr("移除")).danger().clicked() {
                            ui.close_dialog();
                            if std::fs::remove_file(&path).is_ok() {
                                self.save_cache = false;
                                ui.toast(tr("已移除本機副本"));
                            } else {
                                self.error = tr("無法移除本機副本").into();
                            }
                        }
                    });
                });
        }
        if busy {
            return;
        }
        if back {
            self.browser.unlock_options = false;
        } else if change_source {
            self.ticket = None;
            self.locked = false;
            self.email.clear();
            self.local = Default::default();
            self.confirm.zeroize();
            self.password.zeroize();
            self.code.zeroize();
            self.device_code = false;
            self.browser.unlock_options = false;
            self.epoch += 1;
            self.error.clear();
            self.save_cache = false;
        } else if hello {
            self.hello_login();
        } else if submit || offline {
            self.login(offline);
        }
    }
}

fn credential_row(ui: &mut Ui<'_>, icon: I, draw: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    ui.row()
        .w_fill()
        .h(44)
        .pl(14)
        .pr(9)
        .gap(10)
        .items_center()
        .rounded(13)
        .bg(t.foreground.alpha(0.055))
        .border(1, t.foreground.alpha(0.10))
        .children(|ui| {
            ui.icon(icon).square(16).text_color(t.muted_foreground);
            draw(ui);
        });
}
