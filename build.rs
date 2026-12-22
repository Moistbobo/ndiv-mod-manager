//! Puts the app icon into the exe, drawn by the same code as the window's icon.

#[path = "src/ui/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/ui/icon.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    // Each size is drawn on its own, so the small ones stay sharp.
    for size in [16, 24, 32, 48, 64, 128, 256] {
        let image = ico::IconImage::from_rgba_data(size, size, icon::rgba(size));
        dir.add_entry(ico::IconDirEntry::encode(&image).expect("icon encodes"));
    }
    let path =
        std::path::Path::new(&std::env::var_os("OUT_DIR").expect("set by cargo")).join("app.ico");
    dir.write(std::fs::File::create(&path).expect("app.ico is writable"))
        .expect("app.ico is written");

    winresource::WindowsResource::new()
        .set_icon(path.to_str().expect("OUT_DIR is UTF-8"))
        .compile()
        .expect("the Windows SDK's rc.exe compiles the icon");
}
