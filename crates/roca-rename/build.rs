fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon-rename.ico");
    println!("cargo:rerun-if-changed=../../assets/rocatoy.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("../../assets/rocatoy.manifest");
        res.set_icon("../../assets/icon-rename.ico");
        res.set("ProductName", "RocaToys — Renombrador en lote");
        res.set("FileDescription", "Renombra y numera varios archivos a la vez");
        res.compile().expect("compile Windows resources");
    }
}
