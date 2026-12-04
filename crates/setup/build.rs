// Embeds the installer's web UI and the Windows resources.
//
// - The UI is `dist-setup/` at the repository root, built by `pnpm build` (vite.setup.config.ts). Without it
//   (a plain `cargo build`, or CI's Rust job) the program still builds; its window then says the UI is missing,
//   and `sovngarde-pack` refuses to make an installer.
// - Resources: the Sovngarde icon, version info, and a manifest that runs it as the user. Without
//   `asInvoker`, Windows sees "Setup" in the file name and asks for admin rights.
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = crate_dir.join("..").join("..");
    let ui = root.join("dist-setup");
    println!("cargo:rerun-if-changed={}", ui.display());

    let mut files = Vec::new();
    if ui.is_dir() {
        collect(&ui, &ui, &mut files);
    }
    files.sort();
    let mut code = String::from(
        "/// The installer's web UI, by path (`setup.html` is the page).\npub static ASSETS: &[(&str, &[u8])] = &[\n",
    );
    for (rel, abs) in &files {
        code.push_str(&format!("    ({rel:?}, include_bytes!({:?})),\n", abs.display().to_string()));
    }
    code.push_str("];\n");
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("ui_assets.rs"), code).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        resources(&root);
    }
}

fn collect(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(base, &path, out);
        } else {
            let rel = path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            out.push((rel, fs::canonicalize(&path).unwrap()));
        }
    }
}

fn resources(root: &Path) {
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts = [0u64; 4];
    for (i, p) in version.split(['.', '-', '+']).take(4).enumerate() {
        parts[i] = p.parse().unwrap_or(0);
    }
    let packed = parts[0] << 48 | parts[1] << 32 | parts[2] << 16 | parts[3];
    let icon = root.join("src-tauri").join("icons").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    let mut res = tauri_winres::WindowsResource::new();
    res.set_icon(icon.to_str().unwrap());
    res.set("ProductName", "Sovngarde");
    res.set("FileDescription", "Sovngarde Setup");
    res.set("CompanyName", "Sovngarde contributors");
    res.set("LegalCopyright", "MIT License");
    res.set("ProductVersion", &version);
    res.set("FileVersion", &version);
    res.set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, packed);
    res.set_version_info(tauri_winres::VersionInfo::FILEVERSION, packed);
    res.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>"#,
    );
    res.compile().expect("Windows resources (icon, version, manifest)");
}
