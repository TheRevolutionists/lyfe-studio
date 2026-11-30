fn main() {
    println!("cargo:rerun-if-changed=../brand/icons/lyfe-studio/lyfe-studio.ico");
    println!("cargo:rerun-if-changed=../brand/brand.json");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../brand/icons/lyfe-studio/lyfe-studio.ico")
            .set("ProductName", "Lyfe Studio")
            .set("FileDescription", "Lyfe Studio")
            .set("CompanyName", "Lyfe Sync")
            .set("LegalCopyright", "Copyright (c) 2026 Lyfe Sync");
        res.compile().expect("Windows resources");
    }
}
