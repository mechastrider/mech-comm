fn main() {
    println!("cargo:rerun-if-changed=windows-app-manifest.xml");
    println!("cargo:rerun-if-changed=../presentation_tauri/icons/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = tauri_winres::WindowsResource::new();
    resource
        .set_manifest(include_str!("windows-app-manifest.xml"))
        .set_icon("../presentation_tauri/icons/icon.ico");
    resource
        .compile()
        .expect("failed to compile bootstrap Windows resources");
}
