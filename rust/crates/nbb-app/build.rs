fn main() {
    println!("cargo:rerun-if-changed=assets/icon/oxeye.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/oxeye.ico");
        res.set("ProductName", "oxeye");
        res.set("FileDescription", "oxeye");
        res.compile().expect("failed to embed the Windows icon");
    }
}
