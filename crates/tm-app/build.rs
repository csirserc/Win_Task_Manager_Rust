//! Embeds the application icon, version information and the per-monitor-DPI
//! aware manifest into the Windows executable so the portable binary looks
//! and behaves like a first-class desktop app.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set_manifest_file("assets/app.manifest");
    res.set("ProductName", "Rust Task Manager");
    res.set("FileDescription", "Rust Task Manager");
    res.set("CompanyName", "CSIR-SERC");
    res.set("LegalCopyright", "© 2026 CSIR-SERC. All rights reserved. Proprietary software.");
    res.set("OriginalFilename", "RustTaskManager.exe");
    res.set("InternalName", "RustTaskManager");
    res.set_language(0x0409);

    if let Err(err) = res.compile() {
        // Never fail the build for cosmetic metadata; the app still runs.
        println!("cargo:warning=Could not embed Windows resources: {err}");
    }
}
