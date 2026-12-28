//! Gives the Windows program its icon and its name in the file properties.
const NAME: &str = "Afifi's Packaging Suite";

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../packaging/windows/app.ico").set("ProductName", NAME).set("FileDescription", NAME);
        if let Err(e) = r.compile() {
            println!("cargo:warning=The icon was left out: {e}");
        }
    }
}
