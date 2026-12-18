fn main() {
    println!("cargo:rerun-if-changed=assets/goo-lab.rc");
    println!("cargo:rerun-if-changed=assets/goo-lab.ico");
    // The app icon in the exe (resource 1), as Oryx does: Explorer, the Start menu and the window use it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/goo-lab.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
