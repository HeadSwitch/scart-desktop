//! Gibt der Datei fuer Windows ihr Symbol und ihre Angaben mit. Fuer Linux ist nichts zu tun.

fn main() {
    println!("cargo:rerun-if-changed=assets/scart.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new().set_icon("assets/scart.ico").set("ProductName", "Scart").set("FileDescription", "Scart").set("LegalCopyright", "GPL-3.0").compile().expect("Symbol fuer Windows");
    }
}
