// Test-only UI with synthetic credentials, no persisted preferences or IPC listeners.
fn ui_fixture(mode: &str) -> Bloodwarden {
    let mut app = Bloodwarden::new();
    lang::select(if mode.starts_with("zh-Hans-") {
        lang::Language::Hans
    } else if mode.starts_with("zh") {
        lang::Language::Hant
    } else {
        lang::Language::English
    });
    if mode.ends_with("signin") {
        if mode.contains("keepass") {
            app.server = 4;
            app.local.create = mode.contains("create");
        } else if mode.contains("hosted") {
            app.server = 1;
        } else if mode.contains("cloud") {
            app.server = 2;
        }
        return app;
    }
    let dir = tempfile::tempdir().unwrap();
    app.server = 4;
    app.email = "Work Vault.kdbx".into();
    let path = dir.path().join(&app.email);
    std::fs::write(&path, include_bytes!("external.kdbx")).unwrap();
    let (store, vault) = local::Form {
        path,
        write: true,
        ..Default::default()
    }
    .open(Zeroizing::new("test-interop".into()))
    .unwrap();
    app.connection = Some(Connection {
        session: Arc::new(Backend::Local(store)),
        vault: Arc::new(vault),
        sync: Default::default(),
    });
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
    if mode.ends_with("tree") {
        v.folders = vec![
            ("a".into(), "Personal".into()),
            ("b".into(), "Personal / Starter Kit".into()),
            ("c".into(), "Work".into()),
            ("d".into(), "Work / Drafts".into()),
        ];
        app.browser.page = Page::Folder("a".into());
    }
    v.index();

    if mode.ends_with("generator") {
        app.browser.page = Page::Generator
    }
    if mode.ends_with("codes") {
        app.browser.page = Page::Codes
    }
    if mode.ends_with("health") {
        app.browser.page = Page::Audit
    }
    if mode.ends_with("edit") {
        app.browser.new_item()
    }
    if mode.ends_with("locked") {
        app.lock();
    }
    if mode.ends_with("long") {
        let v = Arc::get_mut(&mut app.connection.as_mut().unwrap().vault).unwrap();
        let selected = v
            .items
            .iter_mut()
            .find(|i| Some(i.id) == app.browser.selected)
            .unwrap();
        selected.name = "Long title ".repeat(18);
        selected.notes = "Long notes with a second line.\n".repeat(15);
        selected.data.insert("username", "Long name ".repeat(14));
        v.index();
    }
    app.fixture_dir = Some(dir);
    app
}
