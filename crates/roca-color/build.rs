fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon-color.ico");
    println!("cargo:rerun-if-changed=../../assets/rocatoy.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("../../assets/rocatoy.manifest");
        res.set_icon("../../assets/icon-color.ico");
        res.set("ProductName", "RocaToys — Color Picker");
        res.set("FileDescription", "Lupa y selector de color directo");
        res.compile().expect("compile Windows resources");
    }
}
