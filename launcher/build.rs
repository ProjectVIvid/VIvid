#[path = "src/vivid_icon.rs"]
mod vivid_icon;

fn main() {
    // VERIFY's reference list is made on the maintainer's PC (`launcher --make-reference`) and never
    // published; without it the build gets an empty one (every check then says "not supported").
    let reference = std::path::Path::new("reference.txt");
    if !reference.exists() {
        let _ = std::fs::write(reference, "");
    }
    println!("cargo:rerun-if-changed=reference.txt");
    println!("cargo:rerun-if-changed=src/vivid_icon.rs");
    // The .exe's icon is VIvid's own mark, drawn in code: no game art is shipped or embedded.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("vivid.ico");
        std::fs::write(&out, vivid_icon::ico()).expect("the icon is written into OUT_DIR");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(&out.to_string_lossy());
        res.set("ProductName", "VIvid");
        res.set("FileDescription", "VIvid launcher");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
