fn main() {
    println!("cargo:rerun-if-changed=assets/rocapin.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/rocapin.ico");
    let _ = res.compile();
}
