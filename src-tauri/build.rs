fn main() {
    // iPhones and cameras over USB go through Apple's ImageCaptureCore, an
    // Objective-C framework: a small bridge (src/camera_macos.m) gives Rust
    // a few plain C functions.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/camera_macos.m");
        cc::Build::new()
            .file("src/camera_macos.m")
            .flag("-fobjc-arc")
            .flag("-fmodules")
            .flag("-mmacosx-version-min=11.0")
            .warnings(true)
            .compile("camera_macos");
        // The share menu (src/share_macos.m).
        println!("cargo:rerun-if-changed=src/share_macos.m");
        cc::Build::new()
            .file("src/share_macos.m")
            .flag("-fobjc-arc")
            .flag("-fmodules")
            .flag("-mmacosx-version-min=11.0")
            .warnings(true)
            .compile("share_macos");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=ImageCaptureCore");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
    // Google Play wants native libraries aligned to 16 KB memory pages
    // (Android 15 devices can use them); the NDK's default is 4 KB. Here and
    // not in .cargo/config.toml: Tauri's Android build sets RUSTFLAGS, which
    // overrides that file's rustflags.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
    }
    tauri_build::build()
}
