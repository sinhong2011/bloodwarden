fn main() {
    println!("cargo:rerun-if-changed=assets/cwarden.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/cwarden.ico")
        .set("FileDescription", "Cwarden")
        .set("ProductName", "Cwarden")
        .compile()
        .unwrap();
}
