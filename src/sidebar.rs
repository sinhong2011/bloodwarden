use super::*;
use crate::blood::IconName as I;
use crate::{lang::tr, view::kind_icon};
use std::collections::BTreeMap;

pub(crate) enum Nav {
    Search(Page),
    New(Page, u8),
    Folder(FolderForm),
    Copy(String),
    Sync,
    Settings,
    Cloud(cloud_ui::Screen),
}
impl Bloodwarden {
    pub fn sidebar_limit(w: f32) -> f32 {
        (w - 732.).clamp(200., 420.)
    }
    pub fn sidebar_width(&self, w: f32) -> f32 {
        self.desktop
            .sidebar_width
            .map_or(if w < 1080. { 195. } else { 222. }, |n| n as f32)
            .clamp(180., Self::sidebar_limit(w))
    }
    pub(crate) fn sidebar_action(&mut self, ui: &mut Ui<'_>, action: Nav) {
        let b = &mut self.browser;
        match action {
            Nav::Search(p) => {
                b.navigate(p);
                b.focus_search = true;
            }
            Nav::New(p, k) => {
                b.navigate(p);
                b.create_kind(k);
            }
            Nav::Folder(f) => b.folder = Some(f),
            Nav::Copy(path) => self.clipboard.copy(ui, &path),
            Nav::Sync => self.change(Change::Sync),
            Nav::Settings => {
                self.settings_tab = settings::Pane::Browser;
                self.open_settings(ui);
            }
            Nav::Cloud(screen) => b.cloud = Some(cloud_ui::Panel::new(screen)),
        }
    }
}
pub(crate) fn new_label(k: u8) -> &'static str {
    tr(match k {
        1 => "新增登入資料",
        2 => "新增安全筆記",
        3 => "新增付款卡",
        4 => "新增身分資料",
        5 => "新增 SSH 金鑰",
        6 => "新增銀行帳戶",
        7 => "新增駕照",
        _ => "新增護照",
    })
}
pub(crate) fn available_kinds(local: bool) -> std::ops::RangeInclusive<u8> {
    1..=if local { 2 } else { 8 }
}
fn kinds(ui: &mut Ui<'_>, local: bool) -> Option<u8> {
    for k in available_kinds(local) {
        let entry = ui.menu_item(new_label(k)).icon(kind_icon(k));
        let entry = match k {
            1 => entry.shortcut(Shortcut::command('n')),
            2 => entry.shortcut(Shortcut::command('n').shift()),
            _ => entry,
        };
        if entry.clicked() {
            return Some(k);
        }
    }
    None
}
impl Browser {
    pub(crate) fn navigate(&mut self, page: Page) {
        self.navigate_to(page, None);
    }
    pub(crate) fn navigate_to(&mut self, page: Page, selected: Option<Uuid>) {
        self.page = page;
        self.audit = health::Filter::All;
        self.audit_show_all_reuse = false;
        self.codes_filter = codes_view::Filter::All;
        self.reveal_selection = true;
        self.search.clear();
        self.select(selected);
        if self.page != Page::Generator {
            self.generator.value.zeroize();
        }
    }
    pub(crate) fn create_kind(&mut self, kind: u8) {
        if matches!(self.page,Page::Kind(k) if k!=kind) {
            self.navigate(Page::Kind(kind));
        }
        self.new_item();
        if let Some(item) = &mut self.draft {
            item.kind = kind;
        }
    }
    pub(crate) fn new_menu(&mut self, ui: &mut Ui<'_>, local: bool) {
        let t = ui.theme();
        let trigger = ui.with_theme(t.with_radius(18), |ui| {
            ui.button(tr("新增項目"))
                .icon(I::Plus)
                .primary()
                .icon_only()
                .tooltip(tr("新增項目  Ctrl+N"))
                .response()
        });
        ui.with_theme(t.with_radius(11), |ui| {
            ui.dropdown_menu(&trigger).children(|ui| {
                if let Some(k) = kinds(ui, local) {
                    self.create_kind(k);
                }
                ui.menu_separator();
                if !local && ui.menu_item(tr("新增分享連結")).icon(I::Link).clicked() {
                    self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Compose));
                }
                if ui.menu_item(tr("新增資料夾")).icon(I::FolderPlus).clicked() {
                    self.folder = Some(FolderForm::new());
                }
                if !local && ui.menu_item(tr("匯入保險庫")).icon(I::File).clicked() {
                    self.cloud = Some(cloud_ui::Panel::new(cloud_ui::Screen::Import));
                }
            })
        });
    }
    pub(crate) fn sidebar(&mut self, ui: &mut Ui<'_>, v: &Vault, offline: bool) -> Option<Nav> {
        let before = self.page.clone();
        let mut action = None;
        let mut nav = |ui: &mut Ui<'_>, page: Page, icon: I, title: &str| {
            let n = if page == Page::Audit {
                v.items.iter().filter(|i| i.has_risk()).count()
            } else {
                v.items.iter().filter(|i| page.accepts(i)).count()
            };
            let link = ui
                .sidebar_item(&mut self.page, page.clone(), title)
                .icon(icon);
            let link = if n == 0 { link } else { link.badge(n) }.response();
            if let Some(cmd) = context(ui, &link, page, v, offline, false) {
                action = Some(cmd);
            }
        };
        ui.sidebar_label(tr("項目"));
        nav(ui, Page::All, I::Modules, tr("所有項目"));
        nav(ui, Page::Favorites, I::Star, tr("我的最愛"));
        for (k, title) in vault::TYPES {
            if k <= if v.local { 2 } else { 5 } || v.items.iter().any(|i| i.kind == k) {
                nav(ui, Page::Kind(k), kind_icon(k), tr(title));
            }
        }
        nav(ui, Page::Passkeys, I::Key, tr("通行金鑰"));
        nav(ui, Page::Files, I::Paperclip, tr("附件"));
        if !v.local {
            ui.sidebar_label(tr("保險庫"));
            nav(ui, Page::Personal, I::User, tr("個人保險庫"));
        }
        if !offline && !v.local {
            nav(ui, Page::Shared, I::Users, tr("共用保險庫"));
        }
        ui.sidebar_label(tr("工具"));
        nav(ui, Page::Codes, I::Timer, tr("動態驗證碼"));
        nav(ui, Page::Audit, I::ShieldCheck, tr("密碼健檢"));
        ui.sidebar_item(&mut self.page, Page::Generator, tr("密碼產生器"))
            .icon(I::Shuffle);
        ui.row().w_fill().children(|ui| {
            ui.sidebar_label(tr("管理"));
            ui.spacer();
            if !offline
                && ui
                    .button(tr("新增資料夾"))
                    .icon(I::FolderPlus)
                    .icon_only()
                    .ghost()
                    .tooltip(tr("新增資料夾"))
                    .clicked()
            {
                self.folder = Some(FolderForm::new());
            }
        });
        if !v.folders.is_empty() {
            let tree = Folders::build(v);
            let mut selected = Some(self.page.clone());
            ui.tree(&mut selected)
                .children(|ui| tree.render(ui, v, offline, &mut action));
            if let Some(p) = selected {
                self.page = p;
            }
        }
        for (page, label, icon) in [
            (Page::Archive, "封存", I::Archive),
            (Page::Trash, "垃圾桶", I::Trash),
        ] {
            if v.local && page == Page::Archive {
                continue;
            }
            let r = ui
                .sidebar_item(&mut self.page, page.clone(), tr(label))
                .icon(icon)
                .response();
            if let Some(cmd) = context(ui, &r, page, v, offline, false) {
                action = Some(cmd);
            }
        }
        if self.page != before {
            self.navigate(self.page.clone());
        }
        action
    }
}

#[derive(Default)]
struct Folders<'a> {
    entries: Vec<&'a str>,
    children: BTreeMap<&'a str, Folders<'a>>,
    path: &'a str,
}
impl<'a> Folders<'a> {
    fn build(v: &'a Vault) -> Self {
        let mut root = Self::default();
        for (id, path) in &v.folders {
            let mut node = &mut root;
            // Limit indentation and recursion for imported paths. Keep the remaining suffix intact.
            let separator = if v.local { " / " } else { "/" };
            let mut end = 0;
            for part in path.splitn(24, separator) {
                node = node.children.entry(part).or_default();
                end += part.len();
                node.path = &path[..end];
                end += separator.len();
            }
            node.entries.push(id);
        }
        root
    }
    fn render(
        &self,
        tree: &mut crate::blood::TreeUi<'_, '_, Page>,
        v: &Vault,
        offline: bool,
        action: &mut Option<Nav>,
    ) {
        for (label, node) in &self.children {
            let branch = !node.children.is_empty();
            for index in 0..node.entries.len().max(1) {
                let page = node.entries.get(index).map_or_else(
                    || Page::Branch(node.path.into()),
                    |id| Page::Folder((*id).into()),
                );
                let item = tree
                    .item(page.clone(), if label.is_empty() { "/" } else { label })
                    .icon(I::Folder);
                let r = if branch && index == 0 {
                    item.default_open(true)
                        .children(|t| node.render(t, v, offline, action))
                } else {
                    item.show()
                };
                if let Some(cmd) = context(tree.ui(), &r, page, v, offline, branch) {
                    *action = Some(cmd);
                }
            }
        }
    }
}

fn context(
    ui: &mut Ui<'_>,
    r: &crate::blood::Response,
    page: Page,
    v: &Vault,
    offline: bool,
    branch: bool,
) -> Option<Nav> {
    ui.context_menu(r)
        .children(|ui| {
            if !offline {
                match &page {
                    Page::Kind(_) | Page::Codes => {
                        let k = if let Page::Kind(k) = &page { *k } else { 1 };
                        if (!v.local || k <= 2)
                            && ui.menu_item(new_label(k)).icon(kind_icon(k)).clicked()
                        {
                            return Some(Nav::New(page, k));
                        }
                    }
                    Page::All | Page::Personal | Page::Favorites | Page::Folder(_) => {
                        let label = if page == Page::Favorites {
                            "新增最愛項目"
                        } else {
                            "在此新增項目"
                        };
                        if let Some(k) = ui
                            .submenu(tr(label))
                            .icon(I::Plus)
                            .children(|ui| kinds(ui, v.local))
                            .flatten()
                        {
                            return Some(Nav::New(page, k));
                        }
                    }
                    Page::Shared => {
                        if ui.menu_item(tr("組織與集合")).icon(I::Users).clicked() {
                            return Some(Nav::Cloud(cloud_ui::Screen::Organizations));
                        }
                    }
                    _ => {}
                }
                if page == Page::Personal && ui.menu_item(tr("匯入保險庫")).icon(I::File).clicked()
                {
                    return Some(Nav::Cloud(cloud_ui::Screen::Import));
                }
            }
            if ui.menu_item(tr("在此搜尋")).icon(I::Search).clicked() {
                return Some(Nav::Search(page));
            }
            if page == Page::Passkeys
                && ui.menu_item(tr("解鎖與瀏覽器")).icon(I::Settings).clicked()
            {
                return Some(Nav::Settings);
            }
            if !offline
                && matches!(
                    page,
                    Page::All
                        | Page::Personal
                        | Page::Shared
                        | Page::Trash
                        | Page::Archive
                        | Page::Audit
                        | Page::Files
                )
                && ui.menu_item(tr("立即同步")).icon(I::Refresh).clicked()
            {
                return Some(Nav::Sync);
            }
            if let Page::Folder(id) = &page
                && let Some((_, path)) = v.folders.iter().find(|f| f.0 == *id)
            {
                if ui.menu_item(tr("複製資料夾路徑")).icon(I::Copy).clicked() {
                    return Some(Nav::Copy(path.clone()));
                }
                if !offline {
                    ui.menu_separator();
                    for op in [Mode::Child, Mode::Rename, Mode::Delete] {
                        if (branch && !v.local && op == Mode::Rename)
                            || (op == Mode::Delete
                                && (branch || v.items.iter().any(|i| i.folder == *id)))
                        {
                            continue;
                        }
                        let mut form = FolderForm {
                            op,
                            id: id.clone(),
                            path: path.clone(),
                            name: String::new(),
                        };
                        if op == Mode::Rename {
                            form.name = path
                                .rsplit(if v.local { " / " } else { "/" })
                                .next()
                                .unwrap_or_default()
                                .into();
                        }
                        let row = ui.menu_item(form.title()).icon(match op {
                            Mode::Child => I::FolderPlus,
                            Mode::Rename => I::Edit,
                            _ => I::Trash,
                        });
                        if (if op == Mode::Delete {
                            row.danger()
                        } else {
                            row
                        })
                        .clicked()
                        {
                            return Some(Nav::Folder(form));
                        }
                    }
                }
            }
            None
        })
        .flatten()
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Mode {
    #[default]
    New,
    Child,
    Rename,
    Delete,
}
#[derive(Default)]
pub(crate) struct FolderForm {
    op: Mode,
    id: String,
    path: String,
    name: String,
}
impl FolderForm {
    fn new() -> Self {
        Self::default()
    }
    pub fn title(&self) -> &'static str {
        tr(match self.op {
            Mode::New => "新增資料夾",
            Mode::Child => "新增子資料夾",
            Mode::Rename => "重新命名資料夾",
            Mode::Delete => "刪除空資料夾",
        })
    }
    pub fn draw(&mut self, ui: &mut Ui<'_>, blocked: bool) -> (Option<Change>, bool) {
        let mut result = None;
        let mut cancel = false;
        ui.card().w_fill().p(22).gap(14).children(|ui| {
            ui.heading(self.title());
            if !self.path.is_empty() {
                ui.text(&self.path).muted().w_fill();
            }
            let delete = self.op == Mode::Delete;
            let enter = !delete
                && ui
                    .text_input(&mut self.name)
                    .w_fill()
                    .placeholder(tr("資料夾名稱"))
                    .autofocus()
                    .submitted();
            let valid = !blocked
                && (delete
                    || !self.name.trim().is_empty()
                        && (self.op == Mode::New || !self.name.contains('/')));
            ui.row().gap(8).children(|ui| {
                let confirm = if delete {
                    ui.button(tr("確認刪除")).danger()
                } else {
                    ui.button(tr(if self.op == Mode::Rename {
                        "儲存"
                    } else {
                        "建立"
                    }))
                    .primary()
                };
                if (confirm.disabled(!valid).clicked() || enter) && valid {
                    let name = self.name.trim().to_owned();
                    result = Some(match self.op {
                        Mode::New => Change::Folder(name),
                        Mode::Child => Change::Subfolder(self.id.clone(), name),
                        Mode::Rename => Change::RenameFolder(self.id.clone(), name),
                        Mode::Delete => Change::DeleteFolder(self.id.clone()),
                    });
                }
                cancel = ui.button(tr("取消")).ghost().clicked();
            });
        });
        (result, cancel)
    }
}
