//! The same actions are available from a vault row and its detail header.
use super::*;
use crate::blood::IconName as I;
use crate::lang::tr;

#[derive(Clone)]
pub enum Command {
    Edit,
    Clone,
    Favorite,
    Move(Action),
    Rotate,
    Reveal,
    Copy(&'static str),
    Visit,
    Share,
    Csv,
    File,
    Invite(Uuid),
    Export,
    Assign,
}

pub(crate) fn website(i: &Item) -> Option<reqwest::Url> {
    reqwest::Url::parse(i.get("uri")).ok().filter(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}

pub fn menu(
    ui: &mut Ui<'_>,
    target: &crate::blood::Response,
    i: &Item,
    local: bool,
    readonly: bool,
) -> Option<Command> {
    ui.context_menu(target)
        .children(|ui| {
            let mut action = None;
            for (field, label, icon) in [
                ("username", "複製帳號", I::User),
                ("password", "複製密碼", I::Key),
                ("totp", "複製驗證碼", I::Copy),
                ("notes", "複製筆記", I::Copy),
            ] {
                if !(if field == "notes" {
                    &i.notes
                } else {
                    i.get(field)
                })
                .is_empty()
                    && ui.menu_item(tr(label)).icon(icon).clicked()
                {
                    action = Some(Command::Copy(field));
                }
            }
            if !i.get("password").is_empty()
                && ui.menu_item(tr("顯示機密欄位")).icon(I::Eye).clicked()
            {
                action = Some(Command::Reveal);
            }
            if !i.get("uri").is_empty() {
                if website(i).is_some() && ui.menu_item(tr("開啟網站")).icon(I::Link).clicked()
                {
                    action = Some(Command::Visit);
                }
                if ui.menu_item(tr("複製網站")).icon(I::Copy).clicked() {
                    action = Some(Command::Copy("uri"));
                }
            }
            if ui.menu_item(tr("複製名稱")).icon(I::Copy).clicked() {
                action = Some(Command::Copy("name"));
            }
            if !local && !readonly && !i.deleted {
                ui.menu_separator();
                if i.personal()
                    && ui
                        .menu_item(tr("匯出 Bitwarden JSON"))
                        .icon(I::DownloadLine)
                        .clicked()
                {
                    action = Some(Command::Export);
                }
                if i.personal()
                    && matches!(i.kind, 1 | 2)
                    && ui.menu_item(tr("匯出 CSV")).icon(I::DownloadLine).clicked()
                {
                    action = Some(Command::Csv);
                }
                if i.editable() && ui.menu_item(tr("分享檔案")).icon(I::Paperclip).clicked() {
                    action = Some(Command::File);
                }
                if let Some(org) = i.raw["organizationId"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    && ui.menu_item(tr("邀請成員")).icon(I::User).clicked()
                {
                    action = Some(Command::Invite(org));
                }
                if i.editable() && ui.menu_item(tr("建立分享連結")).icon(I::Link).clicked() {
                    action = Some(Command::Share);
                }
                if (i.editable() && (!i.has_passkey || !i.passkeys.is_empty())
                    || !i.personal() && i.raw["edit"] != false)
                    && ui
                        .menu_item(tr(if i.personal() {
                            "移至組織…"
                        } else {
                            "管理共享集合"
                        }))
                        .icon(I::Layers)
                        .clicked()
                {
                    action = Some(Command::Assign);
                }
            }
            if !readonly && i.editable() {
                ui.menu_separator();
                if ui.menu_item(tr("編輯")).icon(I::Edit).clicked() {
                    action = Some(Command::Edit);
                }
                if ui.menu_item(tr("建立副本")).icon(I::Plus).clicked() {
                    action = Some(Command::Clone);
                }
                if ui
                    .menu_item(tr(if i.favorite {
                        "移除最愛"
                    } else {
                        "加入最愛"
                    }))
                    .icon(I::Star)
                    .clicked()
                {
                    action = Some(Command::Favorite);
                }
                if i.kind == 1
                    && !i.get("password").is_empty()
                    && ui.menu_item(tr("引導更換密碼")).icon(I::Key).clicked()
                {
                    action = Some(Command::Rotate);
                }
            }
            if !readonly && i.can_move() {
                ui.menu_separator();
                if i.deleted {
                    if ui
                        .menu_item(Action::Restore.label())
                        .icon(I::Undo)
                        .clicked()
                    {
                        action = Some(Command::Move(Action::Restore));
                    }
                } else if i.archived {
                    if ui
                        .menu_item(Action::Unarchive.label())
                        .icon(I::Archive)
                        .clicked()
                    {
                        action = Some(Command::Move(Action::Unarchive));
                    }
                } else {
                    if !local
                        && ui
                            .menu_item(Action::Archive.label())
                            .icon(I::Archive)
                            .clicked()
                    {
                        action = Some(Command::Move(Action::Archive));
                    }
                    if ui
                        .menu_item(Action::Trash.label())
                        .icon(I::Trash)
                        .danger()
                        .clicked()
                    {
                        action = Some(Command::Move(Action::Trash));
                    }
                }
            }
            action
        })
        .flatten()
}

impl Browser {
    pub fn run_item_command(
        &mut self,
        ui: &mut Ui<'_>,
        clip: &mut Clip,
        i: &Item,
        command: Command,
    ) -> Option<Change> {
        self.select(Some(i.id));
        match command {
            Command::Csv => self.cloud = Some(cloud_ui::Panel::csv(i.id)),
            Command::File => {
                self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::File(Some(i.id))))
            }
            Command::Invite(org) => {
                self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Invite(org)))
            }
            Command::Share => self.cloud = Some(cloud_ui::Panel::share(i)),
            Command::Export => {
                self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Export(Some(i.id))))
            }
            Command::Assign => {
                self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Assign(i.id)))
            }
            Command::Copy("totp") => {
                if let Some((code, _, _)) = tools::otp(i.get("totp")) {
                    clip.copy(ui, &code);
                } else {
                    ui.toast(tr("無法產生驗證碼，請檢查金鑰格式")).danger();
                }
            }
            Command::Copy(field) => clip.copy(
                ui,
                match field {
                    "notes" => &i.notes,
                    "name" => &i.name,
                    _ => i.get(field),
                },
            ),
            Command::Visit => {
                if let Some(url) = website(i) {
                    review::open_guide(&url);
                }
            }
            Command::Edit => self.draft = Some(Box::new(i.clone())),
            Command::Clone => {
                // A new item must never inherit the remote id, key, history or WebAuthn credentials.
                self.draft = Some(Box::new(Item {
                    kind: i.kind,
                    name: crate::lang::localized!("{} 副本", "{} copy", "{} 副本", i.name),
                    notes: i.notes.clone(),
                    folder: i.folder.clone(),
                    data: i.data.clone(),
                    custom: i.custom.clone(),
                    custom_types: i.custom_types.clone(),
                    sites: i.sites.clone(),
                    ..Item::new()
                }));
            }
            Command::Rotate => {
                self.review = Some(review::Review::Rotate(review::Rotation::new(i.id)))
            }
            Command::Reveal => self.reveal = true,
            Command::Move(a) => self.confirm = Some(a),
            Command::Favorite => {
                let mut next = i.clone();
                next.favorite = !i.favorite;
                return Some(Change::Save(Box::new(next)));
            }
        }
        None
    }
}
