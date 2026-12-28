use super::*;
use cpui_test::{Harness, Setup};

fn connection(path: std::path::PathBuf, write: bool) -> Connection {
    std::fs::write(&path, include_bytes!("../../tests/fixtures/external.kdbx")).unwrap();
    let (store, mut v) = local::Form {
        path,
        write,
        ..Default::default()
    }
    .open(Zeroizing::new("test-interop".into()))
    .unwrap();
    v.items.clear();
    v.folders = vec![
        ("a".into(), "Café Team/Web".into()),
        ("b".into(), "Café Teams".into()),
    ];
    for (folder, kind) in [("a", 1), ("a", 2), ("b", 1)] {
        let mut item = Item::new();
        item.id = Uuid::new_v4();
        item.kind = kind;
        item.folder = folder.into();
        item.name = format!("Example {folder}{kind}");
        v.items.push(item);
    }
    v.index();
    Connection {
        session: Arc::new(Backend::Local(store)),
        vault: Arc::new(v),
        sync: Default::default(),
    }
}
fn app(dir: &std::path::Path) -> Cwarden {
    let mut app = Cwarden::new();
    app.server = 4;
    app.email = "Work Vault.kdbx".into();
    app.connection = Some(connection(dir.join(&app.email), true));
    app
}

#[test]
#[ignore = "renders English documentation with synthetic data, run alone"]
fn readme_screens() {
    crate::lang::set(true);
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.local.path = dir.path().join(&app.email);
    app.local.write = true;
    let v = Arc::get_mut(&mut app.connection.as_mut().unwrap().vault).unwrap();
    v.items.clear();
    v.folders = vec![
        ("a".into(), "Engineering/Cloud".into()),
        ("b".into(), "Design".into()),
    ];
    for (name, domain, kind) in [
        ("Cloudflare", "dash.cloudflare.com", 1),
        ("Design handoff", "", 2),
        ("Figma", "www.figma.com", 1),
        ("GitHub", "github.com", 1),
        ("GitLab", "gitlab.com", 1),
        ("Linear", "linear.app", 1),
        ("Mail", "mail.example.org", 1),
        ("Notion", "www.notion.so", 1),
        ("Office Wi-Fi", "", 2),
        ("Project archive", "", 2),
        ("Slack", "slack.com", 1),
        ("Travel card", "", 3),
        ("Vercel", "vercel.com", 1),
        ("Work identity", "", 4),
    ] {
        let mut item = Item::new();
        item.id = Uuid::new_v4();
        item.kind = kind;
        item.name = name.into();
        item.favorite = matches!(name, "GitHub" | "Figma" | "Linear");
        item.folder = if name == "Figma" { "b" } else { "a" }.into();
        if kind == 1 {
            let url = format!("https://{domain}");
            item.data.insert("uri", url.clone());
            item.sites.push((url, None));
            item.data.insert(
                "username",
                if name.starts_with("Git") {
                    "alex-morgan"
                } else {
                    "alex@example.org"
                }
                .into(),
            );
            item.data
                .insert("password", format!("Example!83-{name}-Test"));
            if matches!(name, "GitHub" | "Cloudflare" | "Figma") {
                item.data
                    .insert("totp", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
            }
        }
        if name == "GitHub" {
            app.browser.selected = Some(item.id);
        }
        v.items.push(item);
    }
    v.index();
    let mut h = Harness::with(
        Setup::new()
            .size(1190, 800)
            .fonts(cpui::FontSet::default())
            .theme(theme(true)),
        app,
    );
    h.frame();
    h.frame();
    snapshot(&h, "readme-vault");
    h.app.open_palette();
    h.ctx.set_windows(window(), &[cpui::Window::MAIN, window()]);
    h.resize(614, 382);
    h.frame();
    h.type_text("#Engineering type:login git");
    h.frame();
    snapshot(&h, "readme-palette");
    h.app.palette = None;
    h.app.settings_tab = crate::settings::Pane::Developer;
    h.ctx.set_windows(
        crate::settings::window(),
        &[cpui::Window::MAIN, crate::settings::window()],
    );
    h.resize(880, 830);
    h.frame();
    h.frame();
    snapshot(&h, "readme-developer");
    crate::lang::set(false);
}
#[test]
fn scopes_and_expiration() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.tabs.push(workspace::Tab {
        email: "other@example.test".into(),
        connection: Some(connection(dir.path().join("other.kdbx"), false)),
        ..Default::default()
    });
    let rows = |a: &Cwarden, s| a.options(s, &Palette::default());
    assert_eq!(rows(&app, "#cafe type:login").len(), 2);
    let both = rows(&app, "@other #\"Café Team\" login: example");
    assert_eq!(both.len(), 1);
    assert!(matches!(both[0].target, Target::Item(1, _)));
    assert_eq!(both[0].title, "Example a1");
    assert_eq!(rows(&app, "type:note").len(), 2);
    assert_eq!(rows(&app, "type:").len(), 8);
    assert!(rows(&app, "@ type:login").is_empty());
    assert_eq!(rows(&app, "@").len(), 2);
    assert_eq!(rows(&app, "@\"Work Vault.kdbx\" #cafe note:").len(), 1);
    assert!(rows(&app, "@other type:passport").is_empty());
    assert_eq!(
        query::Query::parse("@gmail #missing", &app.search_accounts(&Palette::default())).text,
        "@gmail #missing"
    );
    app.tabs[0].last = Some(Instant::now() - app.desktop.time.idle());
    assert_eq!(rows(&app, "@").len(), 1);
    app.tabs[0].last = None;
    app.tabs[0].lock();
    assert_eq!(rows(&app, "@").len(), 1);
    app.lock();
    assert!(rows(&app, "#").is_empty());
}
fn panel(dir: &std::path::Path) -> Harness<Cwarden> {
    let mut app = app(dir);
    app.open_palette();
    let mut h = Harness::with(
        Setup::new()
            .size(614, 382)
            .fonts(cpui::FontSet::default())
            .theme(theme(true)),
        app,
    );
    h.ctx.set_windows(window(), &[cpui::Window::MAIN, window()]);
    h.frame();
    h.frame();
    h
}
#[test]
fn tab_completes_and_keeps_typing() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = panel(dir.path());
    for (input, expected) in [
        ("@wor", "@\"Work Vault.kdbx\" "),
        ("#caf", "@\"Work Vault.kdbx\" #\"Café Team\" "),
        ("type:lo", "@\"Work Vault.kdbx\" #\"Café Team\" type:login "),
    ] {
        h.type_text(input);
        h.frame();
        if input == "type:lo" && std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
            h.assert_snapshot("palette-scopes");
        }
        h.key(Key::Tab);
        h.frame();
        assert_eq!(h.app.palette.as_ref().unwrap().query, expected);
    }
    h.type_text("example");
    h.frame();
    let p = h.app.palette.as_ref().unwrap();
    assert!(p.query.ends_with(" example"));
    assert_eq!(h.app.options(&p.query, p).len(), 1);
    h.key(Key::Enter);
    h.frame();
    assert!(h.app.palette.is_none());
    assert!(h.app.browser.selected.is_some());
}
#[test]
fn generate_and_create_without_clipboard() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = panel(dir.path());
    let value = |h: &Harness<Cwarden>| {
        h.app
            .palette
            .as_ref()
            .unwrap()
            .generated
            .as_ref()
            .unwrap()
            .value
            .clone()
    };
    h.type_text("gen 24");
    h.frame();
    if std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
        h.assert_snapshot("palette-generator");
    }
    let first = value(&h);
    assert_eq!(first.len(), 24);
    h.frame();
    assert!(value(&h) == first);
    h.shortcut(Shortcut::command('r'));
    h.frame();
    let next = value(&h);
    assert!(next != first);
    assert!(!h.app.connection.as_ref().unwrap().session.offline());
    let p = h.app.palette.as_ref().unwrap();
    assert!(matches!(
        h.app.options(&p.query, p)[p.selected].target,
        Target::CopyGenerated
    ));
    h.shortcut(Shortcut::command(Key::Enter));
    h.frame();
    assert!(h.app.palette.is_none());
    let item = h.app.browser.draft.as_ref().unwrap();
    assert!(item.kind == 1 && item.get("password") == next.as_str());
    assert!(item.name.is_empty() && item.id.is_nil());
}
#[test]
fn phrase_limits_and_restrictions() {
    let mut p = Palette::default();
    let g = Generator::default();
    for (q, n) in [("words 5", 5), ("phrase 1", 3), ("passphrase 80", 20)] {
        p.query = q.into();
        p.refresh_secret(&g, true, false);
        assert_eq!(p.generated.as_ref().unwrap().value.split('-').count(), n);
    }
    p.query = "pwgen 2".into();
    p.refresh_secret(&g, true, false);
    assert_eq!(p.generated.as_ref().unwrap().value.len(), 8);
    p.refresh_secret(&g, false, false);
    assert!(p.generated.is_none());
    p.fill_only = true;
    p.refresh_secret(&g, true, false);
    assert!(p.generated.is_none());
}

fn wait_for_job(h: &mut Harness<Cwarden>) {
    for _ in 0..400 {
        h.frame();
        if h.app.pending.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(h.app.pending.is_none());
    assert!(h.app.error.is_empty(), "{}", h.app.error);
    h.frame();
    h.frame();
}
fn snapshot(h: &Harness<Cwarden>, name: &str) {
    if std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
        h.assert_snapshot(name);
    }
}
fn unlock(h: &mut Harness<Cwarden>, password: &str) {
    h.app.lock();
    h.app.open_palette();
    h.ctx.set_windows(window(), &[cpui::Window::MAIN, window()]);
    h.resize(480, 178);
    h.frame();
    h.frame();
    snapshot(h, "palette-unlock");
    h.type_text(password);
    h.frame();
    assert!(h.app.palette.as_ref().unwrap().unlock.password.as_str() == password);
    let reply = h.key(Key::Enter);
    assert!(
        !reply
            .open_windows
            .iter()
            .any(|(w, _)| *w == cpui::Window::MAIN)
    );
    wait_for_job(h);
    assert!(h.app.connection.is_some() && !h.app.locked && h.app.floating());
    h.resize(614, 382);
    h.frame();
}
fn workflow(kiri: bool) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = Cwarden::new();
    let mut account = api::kiri_tests::account("usagi");
    if kiri {
        app.email = account.email.clone();
    } else {
        app.server = 4;
        app.email = "Palette QA.kdbx".into();
        app.local.path = dir.path().join(&app.email);
        app.local.write = true;
        std::fs::write(
            &app.local.path,
            include_bytes!("../../tests/fixtures/external.kdbx"),
        )
        .unwrap();
        account.password = Zeroizing::new("test-interop".into());
    }
    let mut h = Harness::with(
        Setup::new()
            .size(614, 382)
            .fonts(cpui::FontSet::default())
            .theme(theme(true)),
        app,
    );
    h.app.locked = true;
    unlock(&mut h, &account.password);
    let marker = format!("Palette-{}", Uuid::new_v4());
    let backend = h.app.connection.as_ref().unwrap().session.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let conn = h.app.connection.as_mut().unwrap();
        let (v, _) = conn
            .session
            .apply(&conn.vault, Change::Folder(marker.clone()))
            .unwrap();
        conn.vault = Arc::new(v);
        let folder = h
            .app
            .connection
            .as_ref()
            .unwrap()
            .vault
            .folders
            .iter()
            .find(|(_, n)| n == &marker)
            .unwrap()
            .0
            .clone();
        h.type_text("gen 24");
        h.frame();
        let secret = h
            .app
            .palette
            .as_ref()
            .unwrap()
            .generated
            .as_ref()
            .expect("generator focused")
            .value
            .clone();
        assert_eq!(secret.len(), 24);
        h.shortcut(Shortcut::command(Key::Enter));
        let draft = h.app.browser.draft.as_mut().expect("writable draft");
        assert!(draft.get("password") == secret.as_str());
        draft.name = marker.clone();
        draft.folder = folder;
        draft.data.insert("username", "palette-qa".into());
        draft.data.insert("uri", "https://example.test".into());
        draft.favorite = true;
        h.ctx.set_windows(cpui::Window::MAIN, &[cpui::Window::MAIN]);
        h.resize(1190, 800);
        h.frame();
        h.frame();
        h.shortcut(Shortcut::command('s'));
        wait_for_job(&mut h);
        assert!(h.app.browser.draft.is_none(), "saved draft");
        // A single harness shares the toast queue across simulated windows.
        h.advance(Duration::from_secs(6));
        unlock(&mut h, &account.password);
        let q = format!(
            "@{} #{} type:login palette-qa",
            if kiri { "usagi" } else { "\"Palette QA.kdbx\"" },
            marker
        );
        h.type_text(&q);
        h.frame();
        let p = h.app.palette.as_ref().unwrap();
        assert_eq!(p.query, q);
        let matches = h.app.options(&q, p);
        assert_eq!(matches.len(), 1);
        let Target::Item(idx, id) = matches[0].target else {
            panic!("expected saved login")
        };
        let item = h.app.palette_item(idx, id).unwrap();
        assert!(
            item.name == marker
                && item.get("password") == secret.as_str()
                && item.get("username") == "palette-qa"
        );
        h.key(Key::Tab);
        h.frame();
        assert!(h.app.palette.as_ref().unwrap().actions.is_some());
        snapshot(&h, "palette-actions");
        h.key(Key::Escape);
        h.frame();
        assert_eq!(h.app.palette.as_ref().unwrap().query, q);
        h.key(Key::Right);
        h.frame();
        h.key(Key::Enter);
        h.frame();
        assert_eq!(h.app.browser.selected, Some(id));
        h.app.open_palette();
        h.app.palette.as_mut().unwrap().anchor = Some((0, 0));
        h.resize(400, 294);
        h.frame();
        h.frame();
        snapshot(&h, "tray-panel");
        h.click(cpui_test::Role::Button, tr("密碼產生器"));
        h.frame();
        assert!(h.app.palette.as_ref().unwrap().generated.is_some());
        h.key(Key::Escape);
        h.frame();
        h.frame();
        assert!(h.app.palette.as_ref().unwrap().generated.is_none());
        h.type_text(&marker);
        h.frame();
        h.key(Key::Enter);
        h.frame();
        assert_eq!(h.app.palette.as_ref().unwrap().actions, Some((idx, id, 0)));
        let actions = h.app.quick_actions(
            h.app.palette.as_ref().unwrap(),
            idx,
            h.app.palette_item(idx, id).unwrap(),
        );
        let edit = actions
            .iter()
            .position(|r| matches!(r.target, Target::Run(_, _, item_menu::Command::Edit)))
            .unwrap();
        for _ in 0..edit {
            h.key(Key::Down);
        }
        h.key(Key::Enter);
        assert!(
            h.app
                .browser
                .draft
                .as_ref()
                .is_some_and(|d| d.id == id && d.get("password") == secret.as_str())
        );
    }));
    if let Backend::Remote(s) = backend.as_ref() {
        api::kiri_tests::clean_palette_fixture(s, &marker).unwrap();
    }
    if let Err(err) = result {
        std::panic::resume_unwind(err);
    }
}
#[test]
fn writable_keepass_workflow() {
    workflow(false);
}
#[test]
#[ignore = "creates then deletes a unique folder and item in the local Kiri test vault"]
fn kiri_palette_workflow() {
    workflow(true);
}
#[test]
fn readonly_quick_actions_and_cancel_unlock() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.connection = Some(connection(dir.path().join("readonly.kdbx"), false));
    let i = &app.connection.as_ref().unwrap().vault.items[0];
    let rows = app.quick_actions(&Palette::default(), 0, i);
    assert!(rows.iter().any(|r| matches!(r.target, Target::Item(..))));
    assert!(!rows.iter().any(|r| matches!(r.target, Target::Run(..))));
    app.lock();
    app.open_palette();
    app.palette.as_mut().unwrap().unlock.waiting = true;
    let (tx, rx) = mpsc::channel();
    app.pending = Some(rx);
    app.dismiss_palette();
    assert!(
        app.locked && app.pending.is_none() && tx.send(Err(anyhow::anyhow!("cancelled"))).is_err()
    );
}

#[test]
fn tray_save_update_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = panel(dir.path());
    let prompt = |h: &mut Harness<Cwarden>, secret: &str, height| {
        let mut r = bridge::Request::example_save(secret);
        r.until = Instant::now() + Duration::from_secs(60);
        h.app.bridge.request = Some(r);
        h.app.palette = Some(Palette {
            anchor: Some((0, 0)),
            ..Default::default()
        });
        h.resize(440, height);
        h.frame();
        h.frame();
    };
    prompt(&mut h, "first-test", 218);
    snapshot(&h, "tray-save");
    h.click(cpui_test::Role::Button, tr("儲存登入資料"));
    wait_for_job(&mut h);
    let v = &h.app.connection.as_ref().unwrap().vault;
    let i = v
        .items
        .iter()
        .find(|i| i.get("username") == "sample@example.org")
        .unwrap();
    assert!(i.get("password") == "first-test");
    let id = i.id;
    assert!(!bridge::Request::example_save("first-test").needs_prompt(v));
    h.advance(Duration::from_secs(6));
    prompt(&mut h, "second-test", 268);
    snapshot(&h, "tray-update");
    h.click(cpui_test::Role::Button, tr("更新密碼"));
    wait_for_job(&mut h);
    assert!(
        h.app
            .connection
            .as_ref()
            .unwrap()
            .vault
            .get(id)
            .unwrap()
            .get("password")
            == "second-test"
    );
    prompt(&mut h, "ignored-test", 268);
    h.key(Key::Escape);
    h.frame();
    assert!(h.app.bridge.request.is_none() && h.app.pending.is_none());
    assert!(
        h.app
            .connection
            .as_ref()
            .unwrap()
            .vault
            .get(id)
            .unwrap()
            .get("password")
            == "second-test"
    );
}
#[test]
fn tray_foreground_site() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = panel(dir.path());
    h.app.local.path = dir.path().join("Work Vault.kdbx");
    let v = &mut h.app.connection.as_mut().unwrap().vault;
    let vault = Arc::get_mut(v).unwrap();
    let login = &mut vault.items[0];
    login.name = "Example".into();
    login
        .sites
        .push(("https://account.example.org".into(), None));
    login.data.insert("username", "work@example.org".into());
    login.data.insert("password", "fixture".into());
    let id = login.id;
    vault.items[1].favorite = true;
    vault.items[1].name = "Travel notes".into();
    vault.items[2].kind = 5;
    vault.index();
    h.app.bridge.enabled = true;
    let site = h.app.bridge.fixture_site(v).unwrap();
    assert!(site.items.len() == 1 && site.items.contains(&id));
    assert!(h.app.bridge.site(autotype::Window::fixture(9), v).is_none());
    h.app.palette = Some(Palette {
        anchor: Some((0, 0)),
        site: Some(site),
        ..Default::default()
    });
    h.resize(400, 389);
    h.frame();
    h.frame();
    snapshot(&h, "tray-website");
    // An artificial browser HWND must fail the actual foreground restoration check.
    h.click_at((150., 174.));
    h.frame();
    assert!(h.app.palette.as_ref().unwrap().failed);
}
