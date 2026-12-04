//! Makes `Sovngarde-Setup-<version>.exe`: the setup program with the app appended.
//!
//! ```text
//! sovngarde-pack --setup target\release\sovngarde-setup.exe --app target\release\sovngarde-desktop.exe \
//!                --license LICENSE --out release\Sovngarde-Setup-0.2.0.exe
//! ```
//!
//! The version is this program's (the workspace's), so build both from the same commit.
use std::fs;
use std::path::PathBuf;

use sovngarde_setup::{VERSION, arg, payload, ui};

fn main() {
    if let Err(e) = run() {
        eprintln!("sovngarde-pack: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let need = |name: &str| arg(&args, name).map(PathBuf::from).ok_or(format!("missing {name}"));
    let (setup, app, license, out) = (need("--setup")?, need("--app")?, need("--license")?, need("--out")?);
    if ui::page().is_none() {
        return Err(
            "this build has no UI: run `pnpm build` (it makes dist-setup/), then build sovngarde-setup again".into()
        );
    }
    let read = |p: &PathBuf| fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let stub = read(&setup)?;
    let files = vec![("Sovngarde.exe".to_string(), read(&app)?), ("LICENSE.txt".to_string(), read(&license)?)];
    let bytes = payload::pack(&stub, VERSION, &files)?;
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    let mb = |n: usize| n as f64 / 1_048_576.0;
    println!(
        "{}: Sovngarde {VERSION}, {:.1} MB (setup {:.1} MB + app {:.1} MB compressed)",
        out.display(),
        mb(bytes.len()),
        mb(payload::split(&stub).0.len()),
        mb(bytes.len() - payload::split(&stub).0.len())
    );
    Ok(())
}
