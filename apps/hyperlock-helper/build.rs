use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = env!("CARGO_PKG_VERSION");
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Hyperlock");
        res.set("FileDescription", "Hyperlock Local Hosts Helper");
        res.set("CompanyName", "Hyperlock Open Source");
        res.set("OriginalFilename", "hyperlock-helper.exe");
        res.set("InternalName", "hyperlock-helper");
        res.set("LegalCopyright", "Copyright (c) Hyperlock Contributors");
        res.set("ProductVersion", version);
        res.set("FileVersion", version);
        res.compile()?;
    }

    Ok(())
}
