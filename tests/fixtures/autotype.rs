fn main() {
    let Some(dir) = std::env::var_os("CWARDEN_AUTOTYPE_FIXTURE") else {
        return;
    };
    let mut app = Cwarden::new();
    let form = local::Form {
        path: std::path::PathBuf::from(dir).join("AutoType.kdbx"),
        create: true,
        ..Default::default()
    };
    let (store, mut vault) = form
        .open(Zeroizing::new("temporary test only".into()))
        .unwrap();
    for name in ["Alternate", "Example"] {
        let mut item = Item::new();
        item.id = uuid::Uuid::new_v4();
        item.name = name.into();
        item.data.insert("username", format!("{name}@example.org"));
        item.data.insert("password", "fixture-測試😀".into());
        vault.items.push(item);
    }
    app.email = "AutoType.kdbx".into();
    app.local = store.form.clone();
    app.server = 4;
    app.connection = Some(Connection {
        session: Arc::new(Backend::Local(store)),
        vault: Arc::new(vault),
        sync: Default::default(),
    });
    app.desktop.start = true;
    app.desktop.hide_next = true;
    app.desktop.keys.titles = true;
    cpui::run(
        cpui::Options::new("Cwarden test fixture").themes(theme(false), theme(true)),
        app,
    )
    .unwrap();
}
