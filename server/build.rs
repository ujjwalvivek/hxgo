// Windows: put the app icon and version info into hxgo.exe (Explorer, taskbar, Properties).
// Other targets build without it.
fn main() {
    println!("cargo:rerun-if-changed=hxgo.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("hxgo.ico")
            .set("FileDescription", "hxgo: phone-first code server")
            .set("ProductName", "hxgo")
            .set("OriginalFilename", "hxgo.exe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=hxgo: icon not embedded: {e}");
        }
    }
}
