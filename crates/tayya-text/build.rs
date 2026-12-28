//! Chooses the Arabic font. Somar Sans is not open source, so it is only used when its files are in
//! `private-fonts`. Everyone else gets Noto Sans Arabic.

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let private = root.join("../../private-fonts");
    let pair = [private.join("SomarSans-Regular.otf"), private.join("SomarSans-SemiBold.otf")];
    let own = pair.iter().all(|f| f.is_file());
    let used = if own { pair } else { ["Regular", "SemiBold"].map(|w| root.join(format!("assets/NotoSansArabic-{w}.ttf"))) };
    for (name, file) in ["ARABIC_FONT", "ARABIC_STRONG_FONT"].iter().zip(&used) {
        println!("cargo:rustc-env={name}={}", file.display());
    }
    println!("cargo:rustc-env=ARABIC_FONT_NAME={}", if own { "Somar Sans" } else { "Noto Sans Arabic" });
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", private.display());
}
