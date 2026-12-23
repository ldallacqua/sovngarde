//! What Sovngarde generates on the player's PC, seen from the profile: which output mods and plugins are ours, the
//! fingerprint of everything a generator reads, and the profile files kept in order around a run. Shared by
//! [`crate::pgpatcher`] (decision 0003) and [`crate::lod`] (decision 0004).
//!
//! No generator counts another's output as one of the player's mods. PGPatcher would otherwise be out of date after
//! every DynDOLOD run, and the other way round, with no end.

use std::path::{Path, PathBuf};

use crate::error::IoContext;
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Result, lod, mo2, pgpatcher, plugin, update_records};

/// True for a mod that holds a generator's output, in either profile.
pub fn is_output_mod(name: &str) -> bool {
    pgpatcher::is_output_mod(name) || lod::is_output_mod(name) || update_records::is_output_mod(name)
}

/// True for a plugin a generator writes.
pub fn is_output_plugin(name: &str) -> bool {
    pgpatcher::is_output_plugin(name) || lod::is_output_plugin(name) || update_records::is_output_plugin(name)
}

/// What every generator reads, as text: the profile's enabled mods in priority order with the file each was
/// installed from, and its active plugins in load order. A Nexus file is known by its id: the lab, the list and MO2
/// each name its archive and version in their own way, and the same files must not look changed.
pub(crate) fn sources(layout: &Layout, profile_dir: &Path) -> String {
    sources_where(layout, profile_dir, |_| true, |_| true)
}

/// [`sources`], with only the mods whose folder `keep_mod` picks and the plugins `keep_plugin` does.
pub(crate) fn sources_where(
    layout: &Layout,
    profile_dir: &Path,
    keep_mod: impl Fn(&Path) -> bool,
    keep_plugin: impl Fn(&str) -> bool,
) -> String {
    let mut text = String::from("mods\n");
    for m in mo2::read_modlist_in(profile_dir) {
        if !m.enabled || !m.managed || m.separator || is_output_mod(&m.name) {
            continue;
        }
        let folder = layout.mo2_mods().join(&m.name);
        if !keep_mod(&folder) {
            continue;
        }
        let meta = IniDocument::load(&folder.join("meta.ini")).ok();
        let field = |section: &str, key: &str| {
            meta.as_ref().and_then(|ini| ini.get(section, key)).unwrap_or_default().to_string()
        };
        let id = field("installedFiles", "1\\fileid");
        let file = if id.parse::<u64>().is_ok_and(|id| id > 0) {
            format!("nexus {id}")
        } else {
            format!("{}\t{}", field("General", "installationFile"), field("General", "version"))
        };
        text.push_str(&format!("{}\t{file}\n", m.name));
    }
    text.push_str("plugins\n");
    for p in mo2::read_plugins_in(profile_dir) {
        if p.enabled && !is_output_plugin(&p.name) && keep_plugin(&p.name) {
            text.push_str(&p.name);
            text.push('\n');
        }
    }
    text
}

/// MO2's `meta.ini` for an output mod.
pub(crate) fn write_output_meta(output_dir: &Path, note: &str) -> Result<()> {
    std::fs::create_dir_all(output_dir).at(output_dir)?;
    let path = output_dir.join("meta.ini");
    let text = format!(
        "[General]\r\ngameName=SkyrimSE\r\nmodid=0\r\nversion=\r\nnewestVersion=\r\ncategory=\r\ninstallationFile=\r\n\
         notes={note}\r\n"
    );
    std::fs::write(&path, text).at(&path)
}

/// A generator's `plugins`, active where the game and MO2 want them: the ones flagged as masters right after the
/// other masters, the rest at the end. MO2 moves a flagged one there by itself, and changes other plugins' places on
/// the way: every output would then look out of date.
pub(crate) fn put_plugins(layout: &Layout, profile_dir: &Path, plugins: &[String]) -> Result<()> {
    let folders: Vec<PathBuf> = mo2::read_modlist_in(profile_dir)
        .into_iter()
        .filter(|m| m.enabled && m.managed && !m.separator)
        .map(|m| layout.mo2_mods().join(m.name))
        .chain([layout.stock_game().join("Data")])
        .collect();
    let is_master = |name: &str| {
        folders
            .iter()
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
            .and_then(|path| plugin::read_header(&path).ok())
            .map_or_else(|| name.to_ascii_lowercase().ends_with(".esm"), |header| header.master)
    };
    let (masters, last): (Vec<String>, Vec<String>) = plugins.iter().cloned().partition(|p| is_master(p));
    for master in &masters {
        put_last_master(profile_dir, master, is_master)?;
    }
    put_plugins_last(profile_dir, &last)
}

/// `plugins` active, at the end of `plugins.txt` and `loadorder.txt`, in this order.
pub(crate) fn put_plugins_last(profile_dir: &Path, plugins: &[String]) -> Result<()> {
    let is_ours = |name: &str| plugins.iter().any(|p| p.eq_ignore_ascii_case(name));
    remove_plugins(profile_dir, is_ours)?;
    for (file, prefix) in [("plugins.txt", "*"), ("loadorder.txt", "")] {
        let path = profile_dir.join(file);
        let mut lines = read_lines(&path);
        lines.extend(plugins.iter().map(|p| format!("{prefix}{p}")));
        write_lines(&path, &lines)?;
    }
    Ok(())
}

/// `plugin` active, right after the last plugin `is_master` picks (the first one when there is none): the game loads
/// every plugin flagged as a master before the others, whatever its extension.
pub(crate) fn put_last_master(profile_dir: &Path, plugin: &str, is_master: impl Fn(&str) -> bool) -> Result<()> {
    remove_plugins(profile_dir, |name| name.eq_ignore_ascii_case(plugin))?;
    for (file, prefix) in [("plugins.txt", "*"), ("loadorder.txt", "")] {
        let path = profile_dir.join(file);
        let mut lines = read_lines(&path);
        let at = match lines.iter().rposition(|l| !l.starts_with('#') && is_master(l.trim_start_matches('*'))) {
            Some(last) => last + 1,
            None => lines.iter().take_while(|l| l.starts_with('#')).count(),
        };
        lines.insert(at, format!("{prefix}{plugin}"));
        write_lines(&path, &lines)?;
    }
    Ok(())
}

/// Take the plugins `matches` picks out of `plugins.txt` and `loadorder.txt`.
pub(crate) fn remove_plugins(profile_dir: &Path, matches: impl Fn(&str) -> bool) -> Result<()> {
    for file in ["plugins.txt", "loadorder.txt"] {
        let path = profile_dir.join(file);
        if !path.is_file() {
            continue;
        }
        let lines: Vec<String> = read_lines(&path)
            .into_iter()
            .filter(|l| l.starts_with('#') || !matches(l.trim_start_matches('*')))
            .collect();
        write_lines(&path, &lines)?;
    }
    Ok(())
}

fn read_lines(path: &Path) -> Vec<String> {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|_| mo2::PROFILE_HEADER.to_string());
    raw.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    std::fs::write(path, lines.join("\r\n") + "\r\n").at(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::tests::plugin_bytes;

    #[test]
    fn the_same_nexus_file_is_the_same_source_whoever_installed_it() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let profile = layout.mo2().join("profiles").join("Default");
        let folder = layout.mo2_mods().join("Trees");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(profile.join("modlist.txt"), "# head\r\n+Trees\r\n").unwrap();
        let with = |archive: &str, version: &str, id: &str| {
            let meta = format!(
                "[General]\r\ninstallationFile={archive}\r\nversion={version}\r\n\r\n[installedFiles]\r\n1\\fileid={id}\r\n"
            );
            std::fs::write(folder.join("meta.ini"), meta).unwrap();
            sources(&layout, &profile)
        };
        let lab = with("Trees-1-2-0.7z", "1.2", "10");
        assert_eq!(lab, with("trees-10.archive", "1.2.0", "10"));
        assert_ne!(lab, with("Trees-1-2-0.7z", "1.2", "11"));
        // A file from elsewhere has no id.
        assert_ne!(with("Trees.zip", "1", "0"), with("Trees.zip", "2", "0"));
    }

    #[test]
    fn a_plugin_flagged_as_a_master_goes_with_the_masters() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let profile = layout.mo2().join("profiles").join("Default");
        let files = layout.mo2_mods().join("Mod");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::create_dir_all(&files).unwrap();
        // 1 is the flag of a master.
        for (name, flags) in [("Rocks.esp", 1), ("Trees.esp", 0), ("PGPatcher.esp", 1), ("PG_1.esp", 0)] {
            std::fs::write(files.join(name), plugin_bytes(flags, 1.7, &[])).unwrap();
        }
        std::fs::write(profile.join("modlist.txt"), "# head\r\n+Mod\r\n").unwrap();
        std::fs::write(profile.join("plugins.txt"), "# head\r\n*Rocks.esp\r\n*Trees.esp\r\n").unwrap();
        std::fs::write(profile.join("loadorder.txt"), "# head\r\nRocks.esp\r\nTrees.esp\r\n").unwrap();
        put_plugins(&layout, &profile, &["PGPatcher.esp".into(), "PG_1.esp".into()]).unwrap();
        let wanted = ["# head", "Rocks.esp", "PGPatcher.esp", "Trees.esp", "PG_1.esp"];
        assert_eq!(read_lines(&profile.join("loadorder.txt")), wanted);
    }

    #[test]
    fn generated_plugins_go_where_they_must_load() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path();
        std::fs::write(profile.join("plugins.txt"), "# head\r\n*A.esm\r\n*B.esp\r\n*C.esm\r\n*D.esp\r\n").unwrap();
        std::fs::write(profile.join("loadorder.txt"), "# head\r\nSkyrim.esm\r\nA.esm\r\nB.esp\r\nC.esm\r\nD.esp\r\n")
            .unwrap();
        for _ in 0..2 {
            put_last_master(profile, "DynDOLOD.esm", |name| name.ends_with(".esm")).unwrap();
            put_plugins_last(profile, &["DynDOLOD.esp".into(), "Occlusion.esp".into()]).unwrap();
        }
        assert_eq!(
            read_lines(&profile.join("plugins.txt")),
            ["# head", "*A.esm", "*B.esp", "*C.esm", "*DynDOLOD.esm", "*D.esp", "*DynDOLOD.esp", "*Occlusion.esp"]
        );
        assert_eq!(read_lines(&profile.join("loadorder.txt"))[5], "DynDOLOD.esm");
        remove_plugins(profile, is_output_plugin).unwrap();
        assert_eq!(read_lines(&profile.join("plugins.txt")), ["# head", "*A.esm", "*B.esp", "*C.esm", "*D.esp"]);
    }
}
