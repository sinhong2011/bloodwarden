//! Exercise the real Bloodwarden views without a desktop session, clipboard or server.
use super::*;
use crate::blood::{
    Key, Window,
    test::{Harness, Role, Setup},
};
use crate::generate::Mode;

fn vault() -> Harness<Bloodwarden> {
    let mut h = Harness::with(Setup::new().size(960, 640), ui_fixture("zh-vault"));
    assert!(!h.app.desktop.initialized());
    h.frame();
    h
}

fn selected(h: &Harness<Bloodwarden>) -> &Item {
    h.app
        .connection
        .as_ref()
        .unwrap()
        .vault
        .get(h.app.browser.selected.unwrap())
        .unwrap()
}

#[test]
fn favorite_sorting_preserves_selection_and_navigation_hides_secrets() {
    let mut h = vault();
    h.click(Role::Link, "我的最愛");
    h.frame();
    assert_eq!(selected(&h).name, "Figma");
    h.key(Key::Down);
    assert_eq!(selected(&h).name, "GitHub");
    h.click(Role::Button, "顯示機密欄位");
    assert!(h.app.browser.reveal);
    h.click(Role::Button, "反轉排序");
    h.frame();
    assert_eq!(selected(&h).name, "GitHub");
    h.key(Key::Down);
    assert_eq!(selected(&h).name, "Figma");
    assert!(!h.app.browser.reveal);
    h.key(Key::Down);
    assert_eq!(selected(&h).name, "Figma");
    h.key(Key::Up);
    h.key(Key::Up);
    assert_eq!(selected(&h).name, "Linear");
    h.assert_scene("favorites-descending");
    h.shortcut(Shortcut::command('b'));
    assert!(h.app.collapsed);
    h.click(Role::Button, "切換側欄  Ctrl+B");
    assert!(!h.app.collapsed);
    assert_eq!(selected(&h).name, "Linear");
}

#[test]
fn scoped_creation_and_search_do_not_escape_the_chosen_folder() {
    let mut h = vault();
    h.secondary_click(Role::TreeItem, "Design");
    h.frame();
    h.click(Role::MenuItem, "在此新增項目");
    h.frame();
    h.click(Role::MenuItem, "新增安全筆記");
    h.frame();
    let draft = h.app.browser.draft.as_ref().unwrap();
    assert_eq!(draft.kind, 2);
    assert_eq!(draft.folder, "b");
    h.type_text("設計筆記");
    h.click(Role::Switch, "加入我的最愛");
    let draft = h.app.browser.draft.as_ref().unwrap();
    assert_eq!(draft.name, "設計筆記");
    assert!(draft.favorite);
    h.key(Key::Escape);
    h.frame();
    assert!(h.app.browser.draft.is_none());
    assert_eq!(selected(&h).name, "Figma");
    h.secondary_click(Role::TreeItem, "Design");
    h.frame();
    h.click(Role::MenuItem, "在此搜尋");
    h.frame();
    h.type_text("GitHub");
    h.frame();
    assert!(h.app.browser.selected.is_none());
    h.click(Role::Button, "清除搜尋");
    h.frame();
    assert_eq!(selected(&h).name, "Figma");
    h.click(Role::Link, "我的最愛");
    h.shortcut(Shortcut::command('n').shift());
    h.frame();
    let draft = h.app.browser.draft.as_ref().unwrap();
    assert!(draft.favorite && draft.kind == 2 && draft.folder.is_empty());
}

#[test]
fn context_menu_targets_the_clicked_item_and_destructive_actions_require_confirmation() {
    let mut h = vault();
    assert_eq!(selected(&h).name, "GitHub");
    h.click_row("Cloudflare", true);
    h.frame();
    h.assert_scene("row-context");
    h.click(Role::MenuItem, "建立副本");
    h.frame();
    let draft = h.app.browser.draft.as_ref().unwrap();
    assert!(draft.id.is_nil() && draft.name.contains("Cloudflare"));
    assert_eq!(draft.folder, "a");
    h.click(Role::Button, "取消");
    h.frame();
    h.click_row("Figma", true);
    h.frame();
    h.click(Role::MenuItem, "移至垃圾桶");
    h.frame();
    assert_eq!(selected(&h).name, "Figma");
    assert!(matches!(h.app.browser.confirm, Some(Action::Trash)));
    h.get(Role::Button, "確認");
    h.key(Key::Escape);
    h.frame();
    assert!(h.app.browser.confirm.is_none() && h.app.pending.is_none());
    assert!(!selected(&h).deleted);
}

#[test]
fn reselecting_login_keeps_generated_password_and_custom_fields() {
    let mut h = vault();
    h.shortcut(Shortcut::command('n'));
    h.frame();
    h.type_text("Test login");
    h.click(Role::Button, "產生新密碼");
    h.frame();
    let password = Zeroizing::new(
        h.app
            .browser
            .draft
            .as_ref()
            .unwrap()
            .get("password")
            .to_owned(),
    );
    assert!(!password.is_empty());
    h.click(Role::Button, "新增自訂欄位");
    h.frame();
    h.shortcut(Shortcut::command('s'));
    assert!(
        h.app.pending.is_none(),
        "an unnamed field must prevent saving"
    );
    h.type_text("Enabled");
    h.click(Role::Button, "欄位類型");
    h.frame();
    h.click(Role::MenuItem, "布林值");
    h.frame();
    h.click(Role::Switch, "內容");
    h.click(Role::Button, "項目類型");
    h.frame();
    h.click(Role::MenuItem, "登入資料");
    h.frame();
    h.assert_scene("login-draft");
    let draft = h.app.browser.draft.as_ref().unwrap();
    let field = &draft.editor_rows.as_ref().unwrap().fields[0];
    assert_eq!(field.name, "Enabled");
    assert_eq!(field.value, "true");
    assert!(draft.get("password") == password.as_str());
    h.click(Role::Button, "項目類型");
    h.frame();
    h.key(Key::Escape);
    assert!(h.app.browser.draft.is_some());
    h.key(Key::Escape);
    assert!(h.app.browser.draft.is_none());
}

#[test]
fn notifications_can_be_dismissed_individually_or_together() {
    let mut h = vault();
    let v = Arc::get_mut(&mut h.app.connection.as_mut().unwrap().vault).unwrap();
    v.skipped = 2;
    v.cache_error = true;
    h.frame();
    h.click(Role::Button, "通知");
    h.frame();
    h.assert_scene("notifications");
    h.click(Role::Button, "關閉通知");
    h.frame();
    assert!(h.app.browser.dismissed_notices.contains("skipped"));
    assert!(!h.app.browser.dismissed_notices.contains("cache_error"));
    h.click(Role::Button, "清除");
    h.frame();
    assert!(h.app.browser.dismissed_notices.contains("cache_error"));
    let v = &h.app.connection.as_ref().unwrap().vault;
    assert!(v.cache_error && v.skipped == 2);
}

#[test]
fn generator_modes_and_keyboard_search_clear_the_generated_value() {
    let mut h = vault();
    h.click(Role::Link, "密碼產生器");
    h.frame();
    assert_eq!(h.app.browser.generator.value.len(), 20);
    for name in [
        "小寫字母  a–z",
        "大寫字母  A–Z",
        "數字  2–9",
        "特殊符號  !@#$",
    ] {
        h.click(Role::Switch, name);
    }
    h.frame();
    assert!(h.app.browser.generator.value.is_empty());
    h.click(Role::Switch, "數字  2–9");
    h.frame();
    assert_eq!(h.app.browser.generator.value.len(), 20);
    assert!(
        h.app
            .browser
            .generator
            .value
            .bytes()
            .all(|b| (b'2'..=b'9').contains(&b))
    );
    h.click(Role::Button, "密碼片語");
    h.frame();
    h.click(Role::Button, "分隔符號");
    h.frame();
    h.click(Role::MenuItem, "Space");
    h.frame();
    let g = &h.app.browser.generator;
    assert!(g.mode == Mode::Passphrase);
    assert_eq!(g.value.split_whitespace().count(), g.words);
    h.click(Role::Button, "使用者名稱");
    h.frame();
    assert!(h.app.browser.generator.mode == Mode::Username);
    h.click(Role::Switch, "加入數字");
    h.frame();
    assert!(
        h.app
            .browser
            .generator
            .value
            .ends_with(|c: char| c.is_ascii_digit())
    );
    h.app.browser.generator.address = "alex+old@example.org".into();
    h.click(Role::Button, "使用者名稱格式");
    h.frame();
    h.click(Role::MenuItem, "name+tag@example.org");
    h.frame();
    let alias = &h.app.browser.generator.value;
    assert!(alias.starts_with("alex+") && alias.ends_with("@example.org"));
    h.click(Role::Button, "PIN");
    h.frame();
    let g = &h.app.browser.generator;
    assert!(g.mode == Mode::Pin && g.value.len() == g.digits);
    assert!(g.value.bytes().all(|b| b.is_ascii_digit()));
    h.shortcut(Shortcut::command('f'));
    h.type_text("GitHub");
    h.frame();
    assert_eq!(selected(&h).name, "GitHub");
    assert!(h.app.browser.generator.value.is_empty());
}

#[test]
fn command_palette_clears_the_generator_when_opening_a_page_or_item() {
    let mut h = vault();
    for (query, page) in [
        ("> 密碼產生器", Page::Generator),
        ("> 我的最愛", Page::Favorites),
        ("> 密碼健檢", Page::Audit),
        ("GitHub", Page::All),
    ] {
        h.click(Role::Link, "密碼產生器");
        h.frame();
        let generated = Zeroizing::new(h.app.browser.generator.value.clone());
        assert!(!generated.is_empty());
        h.shortcut(Shortcut::command('k'));
        h.show(palette::window());
        h.resize(614, 382);
        h.frame();
        h.type_text(query);
        h.frame();
        h.key(Key::Enter);
        h.frame();
        assert!(h.app.palette.is_none());
        assert!(h.app.browser.page == page);
        if page == Page::Generator {
            assert!(h.app.browser.generator.value == *generated);
        } else {
            assert!(h.app.browser.generator.value.is_empty());
        }
        h.show(Window::MAIN);
        h.resize(960, 640);
        h.frame();
    }
    assert_eq!(selected(&h).name, "GitHub");
}

#[test]
fn settings_shortcut_preserves_the_workspace_across_panes() {
    use settings::Pane;
    let mut h = vault();
    let original = selected(&h).id;
    let result = h.shortcut(Shortcut::command(','));
    assert!(
        result
            .open_windows
            .iter()
            .any(|(id, _)| *id == settings::window())
    );
    h.show(settings::window());
    h.resize(680, 460);
    for (label, pane) in [
        ("帳戶", Pane::Accounts),
        ("安全性", Pane::Security),
        ("快捷鍵", Pane::Shortcuts),
        ("伺服器", Pane::Server),
        ("瀏覽器", Pane::Browser),
        ("開發者", Pane::Developer),
        ("授權條款", Pane::License),
        ("關於", Pane::About),
        ("一般", Pane::General),
    ] {
        h.click(Role::Link, label);
        h.frame();
        assert_eq!(h.app.settings_tab, pane);
        h.assert_scene(label);
    }
    h.shortcut(Shortcut::command('w'));
    h.show(Window::MAIN);
    h.resize(1190, 800);
    assert_eq!(selected(&h).id, original);
    assert!(!h.app.desktop.initialized());
}

#[test]
fn import_export_and_send_panels_return_to_the_same_item_without_a_request() {
    use crate::cloud_ui::{Panel, Screen};
    let mut h = vault();
    let id = selected(&h).id;
    for panel in [
        Screen::Import,
        Screen::Export(None),
        Screen::Export(Some(id)),
        Screen::Links,
        Screen::File(Some(id)),
        Screen::Organizations,
        Screen::Assign(id),
        Screen::Invite(Uuid::new_v4()),
    ] {
        let file_mode = matches!(panel, Screen::Import | Screen::Export(_));
        let links = matches!(panel, Screen::Links);
        h.app.browser.cloud = Some(Panel::new(panel));
        h.frame();
        h.assert_scene("cloud-panel");
        if file_mode {
            h.click(Role::Button, "Bitwarden CSV");
            h.frame();
            h.click(Role::Button, "Bitwarden JSON");
            h.frame();
        }
        if links {
            h.click(Role::Button, "建立分享連結");
            h.frame();
            assert!(matches!(
                h.app.browser.cloud.as_deref().unwrap().0,
                Screen::Compose
            ));
        }
        h.click(Role::Button, "返回");
        h.frame();
        assert!(h.app.browser.cloud.is_none() && h.app.pending.is_none());
        assert_eq!(selected(&h).id, id);
    }
}

#[test]
fn a_menu_blocks_global_edit_commands_but_allows_lock() {
    let mut h = vault();
    h.click(Role::Button, "新增項目");
    h.frame();
    h.shortcut(Shortcut::command('n'));
    h.frame();
    assert!(h.app.browser.draft.is_none());
    h.get(Role::MenuItem, "新增安全筆記");
    h.shortcut(Shortcut::command('l'));
    h.frame();
    assert!(h.app.locked && h.app.connection.is_none());
    h.get(Role::TextInput, "主密碼");
}

#[test]
fn each_online_item_editor_handles_a_cancel_without_submitting() {
    let mut h = vault();
    // Only the presentation flag changes. Every edit is cancelled locally.
    Arc::get_mut(&mut h.app.connection.as_mut().unwrap().vault)
        .unwrap()
        .local = false;
    for kind in 1..=8 {
        h.app.browser.create_kind(kind);
        h.frame();
        h.get(Role::Button, "儲存");
        h.assert_scene("online-item-editor");
        h.click(Role::Button, "取消");
        h.frame();
        assert!(h.app.browser.draft.is_none() && h.app.pending.is_none());
    }
}

#[test]
fn search_filters_keep_scoped_terms_and_clear_revealed_values() {
    let mut h = vault();
    h.app.browser.search = r#"folder:"Engineering/Cloud" git"#.into();
    h.frame();
    h.app.browser.reveal = true;
    h.click(Role::Button, "搜尋篩選條件");
    h.click(Role::MenuItem, "有動態驗證碼");
    h.frame();
    assert_eq!(
        h.app.browser.search,
        r#"has:otp folder:"Engineering/Cloud" git"#
    );
    assert_eq!(selected(&h).name, "GitHub");
    assert!(!h.app.browser.reveal);
    h.click(Role::Button, "搜尋篩選條件");
    h.click(Role::MenuItem, "我的最愛");
    h.frame();
    assert!(h.app.browser.search.starts_with("is:favorite has:otp "));
    h.click(Role::Button, "搜尋篩選條件");
    h.click(Role::MenuItem, "移除篩選條件");
    h.frame();
    assert_eq!(h.app.browser.search, r#"folder:"Engineering/Cloud" git"#);
    h.app.browser.search = r#"HAS:2FA "my has:otp vault""#.into();
    h.frame();
    h.click(Role::Button, "搜尋篩選條件");
    h.click(Role::MenuItem, "有動態驗證碼");
    h.frame();
    assert_eq!(h.app.browser.search, r#""my has:otp vault""#);
}
