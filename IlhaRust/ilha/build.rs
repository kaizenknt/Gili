//! Coloca o manifesto dentro do programa (diz ao Windows que ele conhece o Windows 11 e telas de DPI alto).
fn main() {
    println!("cargo:rerun-if-changed=res/ilha.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let pasta = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{pasta}\\res\\ilha.manifest");
    }
}
