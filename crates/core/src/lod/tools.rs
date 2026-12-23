//! The distant world's programs, under `Tools`: downloaded as the list pins them (`[lod]`), checked, and unpacked each
//! into its own folder. Nothing here is shipped with Sovngarde.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::IoContext;
use crate::events::StepContext;
use crate::manifest::{LodSpec, LodTool, Source};
use crate::workspace::Layout;
use crate::{Error, Result, archive, curate, download, launch, modlist, nexus};

/// In a program's folder: the BLAKE3 of the archive it was unpacked from.
const PIN_FILE: &str = "sovngarde-pin.txt";

/// One download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Program {
    #[serde(rename = "faster-ngio")]
    FasterNgio,
    #[serde(rename = "xlodgen")]
    XlodGen,
    /// TexGen and DynDOLOD.
    #[serde(rename = "dyndolod")]
    DynDolod,
}

impl Program {
    pub const ALL: [Program; 3] = [Program::FasterNgio, Program::XlodGen, Program::DynDolod];

    /// As its author names it. Also its folder under `Tools`.
    pub fn name(self) -> &'static str {
        match self {
            Program::FasterNgio => "FasterNGIO",
            Program::XlodGen => "xLODGen",
            Program::DynDolod => "DynDOLOD",
        }
    }

    pub fn exe(self) -> &'static str {
        match self {
            Program::FasterNgio => "FasterNGIO.exe",
            Program::XlodGen => "xLODGenx64.exe",
            Program::DynDolod => "DynDOLODx64.exe",
        }
    }

    pub fn folder(self, layout: &Layout) -> PathBuf {
        layout.tools().join(self.name())
    }
}

/// The program is there, unpacked from the archive the list pins.
pub fn is_installed(layout: &Layout, tool: &LodTool) -> bool {
    let folder = tool.program.folder(layout);
    folder.join(tool.program.exe()).is_file()
        && std::fs::read_to_string(folder.join(PIN_FILE)).is_ok_and(|p| p.trim().eq_ignore_ascii_case(&tool.blake3))
}

/// Bytes [`install`] would download.
pub fn download_size(layout: &Layout, spec: &LodSpec) -> u64 {
    spec.tools.iter().filter(|t| !is_installed(layout, t)).map(|t| t.size).sum()
}

/// Every program the list pins, downloaded and unpacked. One that is already there is left alone. `key` is the Nexus
/// key: only a program from Nexus that isn't on this PC needs it.
pub fn install(ctx: &StepContext, layout: &Layout, spec: &LodSpec, key: Option<&str>) -> Result<()> {
    for tool in &spec.tools {
        if !is_installed(layout, tool) {
            install_one(ctx, layout, tool, key)?;
        }
    }
    Ok(())
}

fn install_one(ctx: &StepContext, layout: &Layout, tool: &LodTool, key: Option<&str>) -> Result<()> {
    let (program, name) = (tool.program, tool.program.name());
    let folder = program.folder(layout);
    if !launch::programs_in(&folder, &[program.exe(), "TexGenx64.exe"]).is_empty() {
        return Err(Error::Precondition(format!("{name} is open. Close it, then try again.")));
    }
    // The lab's copy (`curate get`) is as good as a download: the BLAKE3 below decides.
    let lab = match &tool.source {
        Source::Nexus(file) => curate::local_archive(layout, file.mod_id, file.file_id),
        Source::Url(url) => curate::local_url_archive(layout, url),
        Source::Bundled(_) => None,
    }
    .filter(|path| std::fs::metadata(path).is_ok_and(|m| m.len() == tool.size));
    let downloaded = layout.tools().join(format!("{name}.download"));
    let archive_path = match &lab {
        Some(path) => path.clone(),
        None => {
            let url = match &tool.source {
                Source::Nexus(file) => {
                    let key = key.ok_or_else(|| {
                        Error::Precondition(format!("{name} comes from Nexus Mods: connect your account first."))
                    })?;
                    nexus::download_link(key, file.mod_id, file.file_id)?
                }
                Source::Url(url) => url.link.clone(),
                Source::Bundled(_) => return Err(Error::Other(format!("The list has no download for {name}."))),
            };
            download::download_file(ctx, &url, &downloaded, Some(tool.size))?;
            downloaded.clone()
        }
    };
    let hash = modlist::hash_file(&archive_path)?;
    if !hash.eq_ignore_ascii_case(&tool.blake3) {
        if lab.is_none() {
            std::fs::remove_file(&downloaded).at(&downloaded)?;
        }
        return Err(Error::Other(format!(
            "The {name} download isn't the list's file (BLAKE3 {hash}). It wasn't used. The file may have changed, and \
             the list needs an update."
        )));
    }

    ctx.progress(None, format!("Unpacking {name}"));
    let staging = layout.tools().join(format!("{name}.new"));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    archive::extract(&archive_path, &staging)?;
    let found = archive::find_dir_containing(&staging, program.exe())
        .ok_or_else(|| Error::Other(format!("The {name} archive has no {}.", program.exe())))?;
    let pin = found.join(PIN_FILE);
    std::fs::write(&pin, &tool.blake3).at(&pin)?;
    // The old version goes whole: its settings and rules belong to it, and Sovngarde writes the ones it needs.
    if folder.exists() {
        std::fs::remove_dir_all(&folder).at(&folder)?;
    }
    std::fs::rename(&found, &folder).at(&folder)?;
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    if lab.is_none() {
        std::fs::remove_file(&downloaded).at(&downloaded)?;
    }
    ctx.success(format!("{name} {} installed in {}", tool.version, folder.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pin_asks_for_a_download_again() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let tool = |hash: &str| LodTool {
            program: Program::DynDolod,
            version: "1".into(),
            source: Source::Nexus(crate::manifest::NexusFile { mod_id: 1, file_id: 2 }),
            size: 7,
            blake3: hash.repeat(64),
        };
        let spec = |hash: &str| LodSpec { tools: vec![tool(hash)], ground_only: None };
        assert_eq!(download_size(&layout, &spec("a")), 7);
        let folder = Program::DynDolod.folder(&layout);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("DynDOLODx64.exe"), "x").unwrap();
        std::fs::write(folder.join(PIN_FILE), "a".repeat(64)).unwrap();
        assert_eq!(download_size(&layout, &spec("a")), 0);
        assert_eq!(download_size(&layout, &spec("b")), 7);
    }
}
