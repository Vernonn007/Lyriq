// The icon. If the tools for it aren't there, the app is built without one.
fn main() {
    println!("cargo:rerun-if-changed=assets/Lyriq.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/Lyriq.ico");
    if std::env::var("HOST").is_ok_and(|h| !h.contains("windows")) {
        r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
    }
    if let Err(e) = r.compile() {
        println!("cargo:warning=no icon: {e}");
    }
}
