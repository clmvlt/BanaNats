//! Donne son icône et sa fiche à l'exécutable Windows.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    windows();
}

#[cfg(windows)]
fn windows() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "BanaNats");
    resource.set("FileDescription", "BanaNats, client NATS");
    if let Err(error) = resource.compile() {
        println!("cargo:warning=icône non ajoutée : {error}");
    }
}
