//! Unter Windows gibt es keine System-libmpv. Die Importbibliothek `mpv.lib`
//! wird aus einem mpv-Windows-Build erzeugt (siehe `scripts/fetch-libmpv.ps1`)
//! und über `MPV_LIB_DIR` gefunden. Unter Linux kommt libmpv vom System
//! (pkg-config `mpv`).
fn main() {
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");
    if let Ok(dir) = std::env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
    } else if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let default =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/mpv");
        println!("cargo:rustc-link-search=native={}", default.display());
    }
}
