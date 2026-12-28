use super::*;
use std::fs;
#[test]
fn variable_policy() {
    for v in [
        "PATH",
        "Path",
        "SSH_AUTH_SOCK",
        "NODE_OPTIONS",
        "DOTNET_STARTUP_HOOKS",
        "LD_PRELOAD",
        "1_TOKEN",
        "BAD=VAR",
        "A\0KEY",
        "GIT_API_KEY",
    ] {
        assert!(!profile::variable(v));
    }
    for v in [
        "API_KEY",
        "OPENAI_API_KEY",
        "TEST_TOKEN",
        "DATABASE_PASSWORD",
    ] {
        assert!(profile::variable(v));
    }
}
#[test]
fn test_child() {
    if std::env::var_os("CW_TEST_CHILD").is_some() {
        assert!(std::env::var("TEST_TOKEN").as_deref() == Ok("synthetic-rotated"));
        assert!(std::env::var("TEST_PASSWORD").as_deref() == Ok("test-only"));
        assert!(std::env::var_os("USER_AGENT_OTHER").is_none());
        fs::write("received", "ok").unwrap();
    }
}
#[test]
fn keepass_profile_launch() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let form = local::Form {
        path: dir.path().join("tools.kdbx"),
        write: true,
        create: true,
        ..Default::default()
    };
    let (store, v) = form
        .clone()
        .open(Zeroizing::new("local-dev-fixture".into()))?;
    let item = ui::key_item("Test", "TEST_TOKEN", "synthetic-key".into());
    let (v, id) = store.apply(&v, Change::Save(Box::new(item)))?;
    let id = id.unwrap();
    let mut item = v.get(id).unwrap().clone();
    ensure!(item.custom[item.api_key_index()?].1 == "synthetic-key");
    item.api_key_update = Some(Zeroizing::new("synthetic-rotated".into()));
    let (v, _) = store.apply(&v, Change::Save(Box::new(item)))?;
    let other = local::Form {
        path: dir.path().join("second.kdbx"),
        create: true,
        write: true,
        ..Default::default()
    };
    let (second, other_v) = other.clone().open(Zeroizing::new("fixture-only".into()))?;
    let envfile = dir.path().join(".env");
    fs::write(
        &envfile,
        "SERVICE_TOKEN=fixture-only\nexport SECOND_API_KEY='one two'\nPATH=no\n",
    )?;
    let (other_v, _) = second.apply(&other_v, env::import(env::read(&envfile)?)?)?;
    ensure!(other_v.items.len() == 2 && other_v.items.iter().all(|i| i.api_key_index().is_ok()));
    ensure!(other_v.items.iter().any(|i| {
        i.custom
            .iter()
            .any(|(k, v, h)| k == "api-key" && v == "one two" && *h)
    }));
    let mut login = Item::new();
    login.name = "account".into();
    login
        .data
        .insert("totp", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
    login.data.insert("password", "test-only".into());
    let (other_v, id2) = second.apply(&other_v, Change::Save(Box::new(login)))?;
    let other_scope = format!("{}|{}", other_v.owner, other.path.display());
    let v = store.developer_snapshot(&v)?;
    let mut app = Cwarden::new();
    app.local = form;
    app.server = 4;
    app.tabs.push(workspace::Tab {
        server: 4,
        local: other,
        connection: Some(Connection {
            session: Arc::new(Backend::Local(second)),
            vault: Arc::new(other_v),
            sync: Default::default(),
        }),
        ..Default::default()
    });
    app.connection = Some(Connection {
        session: Arc::new(Backend::Local(store)),
        vault: Arc::new(v),
        sync: Default::default(),
    });
    let sources = app.accounts();
    for cmd in ["get", "list", "code"] {
        let (request, rx) = bridge::terminal::Request::fixture(&[cmd, "account"]);
        let read = reads::Read::plan(request, &sources)?;
        ensure!(read.uses(&other_scope));
        read.deliver(&sources)?;
        let response = rx.try_recv()?;
        ensure!(response[0] == 0);
        let text = std::str::from_utf8(&response[1..])?;
        match cmd {
            "list" => {
                ensure!(text.contains(&id2.unwrap().to_string()) && !text.contains("test-only"))
            }
            "get" => ensure!(text == "test-only"),
            _ => ensure!(text.len() == 6 && text.bytes().all(|b| b.is_ascii_digit())),
        }
    }
    let (request, _) = bridge::terminal::Request::fixture(&["get", "account"]);
    let read = reads::Read::plan(request, &sources)?;
    ensure!(read.deliver(&Accounts::new()).is_err());
    let mut p = Profile {
        scope: app.scope(),
        name: "fixture".into(),
        enabled: true,
        exe: std::env::current_exe()?.to_string_lossy().into_owned(),
        directory: dir.path().to_string_lossy().into_owned(),
        arguments: vec!["--exact".into(), "developer::tests::test_child".into()],
        bindings: vec![
            Binding {
                account: String::new(),
                item: id.to_string(),
                hidden: Some("api-key".into()),
                variable: "TEST_TOKEN".into(),
            },
            Binding {
                account: other_scope,
                item: id2.unwrap().to_string(),
                hidden: None,
                variable: "TEST_PASSWORD".into(),
            },
        ],
        ..Default::default()
    };
    p.digest = p.capture()?.1;
    let mut accounts = app.accounts();
    ensure!(accounts.len() == 2);
    accounts::refresh(&mut accounts)?;
    let v = &accounts;
    let file = p.prepare(v)?;
    let mut cmd = p.command(v)?;
    ensure!(cmd.get_envs().all(|(k, _)| k != "USER_AGENT_OTHER"));
    ensure!(cmd.env("CW_TEST_CHILD", "1").status()?.success());
    ensure!(fs::read_to_string(dir.path().join("received"))? == "ok");
    drop(file);
    let mut broken = p.clone();
    broken.digest = [0; 32];
    ensure!(broken.prepare(v).is_err());
    broken = p.clone();
    broken.bindings[1].variable = "test_token".into();
    ensure!(broken.validate(v).is_err());
    let mut i = app
        .connection
        .as_ref()
        .unwrap()
        .vault
        .get(id)
        .unwrap()
        .clone();
    i.custom.push(("api-key".into(), "duplicate".into(), false));
    ensure!(profile::fields(&i).is_empty());
    i.custom.pop();
    i.archived = true;
    ensure!(profile::fields(&i).is_empty());
    let config = Preferences {
        profiles: vec![p.clone()],
        ..Default::default()
    };
    let serialized = serde_json::to_string(&config)?;
    ensure!(!serialized.contains("synthetic") && !serialized.contains("test-only"));
    app.dev.init(dir.path().into());
    app.dev.save(config.clone())?;
    let mut reload = Developer::default();
    reload.init(dir.path().into());
    ensure!(reload.prefs == config);
    ensure!(!app.request_tool("fixture", true));
    app.dev.prefs.cli = true;
    let temp = app.tabs[0].connection.take();
    ensure!(!app.request_tool("fixture", true));
    app.tabs[0].connection = temp;
    ensure!(app.request_tool("fixture", true));
    ensure!(!app.request_tool("fixture", true));
    app.dev
        .grants
        .push((p, Instant::now() + Duration::from_secs(60)));
    app.lock();
    ensure!(!app.dev.busy() && app.dev.grants.is_empty() && !app.request_tool("fixture", true));
    Ok(())
}

#[test]
fn tray_ssh_review() -> Result<()> {
    use cpui_test::{Harness, Role, Setup};
    let dir = tempfile::tempdir()?;
    let (store, mut vault) = local::Form {
        path: dir.path().join("SSH QA.kdbx"),
        create: true,
        write: true,
        ..Default::default()
    }
    .open(Zeroizing::new("fixture".into()))?;
    let mut i = Item::new();
    i.kind = 5;
    i.name = "Build key".into();
    i.id = Uuid::new_v4();
    let item = i.id;
    i.data
        .insert("keyFingerprint", "SHA256:demo-fingerprint".into());
    vault.items.push(i);
    vault.index();
    let mut app = Cwarden::new();
    app.connection = Some(Connection {
        session: Arc::new(Backend::Local(store)),
        vault: Arc::new(vault),
        sync: Default::default(),
    });
    app.open_palette();
    app.palette.as_mut().unwrap().anchor = Some((0, 0));
    let (reply, rx) = mpsc::sync_channel(1);
    app.dev.queue(Action::Sign(agent::Request {
        message: agent::Message {
            peer: r"C:\Windows\System32\OpenSSH\ssh.exe · PID 4567".into(),
            bytes: vec![],
            reply,
            started: Instant::now() - Duration::from_secs(2),
        },
        operation: "SSH · demo · SHA256:demo-host".into(),
        item,
        public: vec![],
        data: vec![],
    }));
    assert!(app.dev_available(true) && !app.dev_ready());
    let mut h = Harness::with(Setup::new().size(480, 302).theme(theme(true)), app);
    h.ctx
        .set_windows(palette::window(), &[cpui::Window::MAIN, palette::window()]);
    h.frame();
    h.frame();
    h.get(Role::Button, "使用 Windows Hello 核准");
    h.click(Role::Button, "詳細資料");
    h.resize(480, 506);
    h.frame();
    assert!(h.app.dev.pending.as_ref().unwrap().expanded);
    if std::env::var_os("CPUI_UPDATE_SNAPSHOTS").is_some() {
        h.assert_snapshot("tray-ssh");
    }
    h.click(Role::Button, tr("取消"));
    h.frame();
    assert!(!h.app.dev.busy() && matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
    Ok(())
}
