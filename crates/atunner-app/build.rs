fn main() {
    println!("cargo:rerun-if-changed=../../assets/windows/app.ico");
    println!("cargo:rerun-if-changed=../../assets/windows/app.manifest");
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=ATUNNER_EMBED_ADMIN_MANIFEST");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/windows/app.ico");

        let is_release = std::env::var("PROFILE").as_deref() == Ok("release");
        let force_admin = std::env::var("ATUNNER_EMBED_ADMIN_MANIFEST").as_deref() == Ok("1");
        if is_release || force_admin {
            res.set_manifest_file("../../assets/windows/app.manifest");
        } else {
            // Keep PerMonitorV2 DPI awareness for debug/test binaries while allowing
            // `cargo test --workspace` to execute without UAC elevation (os error 740).
            res.set_manifest(
                r#"<?xml version="1.0" encoding="utf-8"?>
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1">
  <assemblyIdentity version="2.2.0.0" name="ATunnerCode.dev"/>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com:SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com:SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
            );
        }

        res.set("ProductName", "ATunnerCode");
        res.set("FileDescription", "ATunnerCode — Hardware & RAM Optimizer");
        res.set("LegalCopyright", "MIT License — ATunnerCode Contributors");
        res.set("OriginalFilename", "ATunnerCode.exe");
        res.set("InternalName", "ATunnerCode");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(err) = res.compile() {
            panic!("winresource failed to embed Windows resources: {err}");
        }
    }
}
