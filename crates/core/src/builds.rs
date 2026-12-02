//! What each build loads: the installed list (MO2's `Default` profile) and, for curators, the
//! release candidate (the curation lab's `Curation` profile). The app's Mods view shows both
//! side by side, so the owner sees what a test adds without opening MO2.

use std::path::Path;

use serde::Serialize;

use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{lab, mo2, modlist};

/// Both builds, merged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Builds {
    /// There's a release candidate (a `Curation` profile).
    pub candidate: bool,
    /// MO2 mods, highest priority first: in the release candidate's order when there is one.
    pub mods: Vec<BuildMod>,
    /// Game content MO2 lists without managing it (DLCs, Creation Club).
    pub game_content: usize,
    /// Plugins in load order after the ones the game loads by itself (base game, `Skyrim.ccc`),
    /// except the other Anniversary plugins, which are counted in `anniversary_plugins`.
    pub plugins: Vec<BuildPlugin>,
    /// Anniversary plugins every profile enables (`modlist::creation_club_extras`).
    pub anniversary_plugins: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildMod {
    /// The MO2 folder name.
    pub name: String,
    /// The version in the mod's `meta.ini`.
    pub version: Option<String>,
    /// The Nexus mod id in the mod's `meta.ini`.
    pub mod_id: Option<u64>,
    /// Enabled in the installed list.
    pub in_list: bool,
    /// Enabled in the release candidate.
    pub in_candidate: bool,
    /// A trial mod `curate install` made.
    pub trial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPlugin {
    pub name: String,
    /// Active in the installed list.
    pub in_list: bool,
    /// Active in the release candidate.
    pub in_candidate: bool,
    /// Comes from a trial mod.
    pub trial: bool,
}

/// Read both builds from the profiles. Without a release candidate, only the list.
pub fn overview(layout: &Layout) -> Builds {
    let list = layout.profile();
    let lab_profile = lab::profile(layout);
    let candidate = lab::candidate(layout).is_some();
    let shown = if candidate { lab_profile.as_path() } else { list.as_path() };

    let list_mods = mo2::read_modlist_in(&list);
    let lab_mods = if candidate { mo2::read_modlist_in(&lab_profile) } else { vec![] };
    let enabled = |mods: &[mo2::ModEntry], name: &str| mods.iter().any(|m| m.enabled && m.name == name);
    let mut order: Vec<mo2::ModEntry> = mo2::read_modlist_in(shown);
    // A mod only the other build has (one the candidate turns off is still in its modlist.txt).
    for m in &list_mods {
        if !order.iter().any(|o| o.name == m.name) {
            order.push(m.clone());
        }
    }
    let game_content = order.iter().filter(|m| !m.managed).count();
    let mods = order
        .iter()
        .filter(|m| m.managed)
        .map(|m| {
            let dir = layout.mo2_mods().join(&m.name);
            let (version, mod_id) = meta(&dir);
            BuildMod {
                name: m.name.clone(),
                version,
                mod_id,
                in_list: enabled(&list_mods, &m.name),
                in_candidate: candidate && enabled(&lab_mods, &m.name),
                trial: lab::is_lab_mod(&dir),
            }
        })
        .collect();

    let extras = modlist::creation_club_extras(layout);
    let is_extra = |name: &str| extras.iter().any(|e| e.eq_ignore_ascii_case(name));
    let list_plugins = mo2::read_plugins_in(&list);
    let lab_plugins = if candidate { mo2::read_plugins_in(&lab_profile) } else { vec![] };
    let active = |plugins: &[mo2::PluginEntry], name: &str| {
        plugins.iter().any(|p| p.enabled && p.name.eq_ignore_ascii_case(name))
    };
    let mut plugin_order: Vec<String> = mo2::read_plugins_in(shown).into_iter().map(|p| p.name).collect();
    for p in &list_plugins {
        if !plugin_order.iter().any(|o| o.eq_ignore_ascii_case(&p.name)) {
            plugin_order.push(p.name.clone());
        }
    }
    let trial_dirs: Vec<_> = order
        .iter()
        .filter(|m| m.managed)
        .map(|m| layout.mo2_mods().join(&m.name))
        .filter(|dir| lab::is_lab_mod(dir))
        .collect();
    let anniversary_plugins = plugin_order.iter().filter(|p| is_extra(p)).count();
    let plugins = plugin_order
        .into_iter()
        .filter(|p| !is_extra(p))
        .map(|name| BuildPlugin {
            in_list: active(&list_plugins, &name),
            in_candidate: candidate && active(&lab_plugins, &name),
            trial: trial_dirs.iter().any(|dir| dir.join(&name).is_file()),
            name,
        })
        .collect();

    Builds { candidate, mods, game_content, plugins, anniversary_plugins }
}

/// The version and Nexus mod id in a mod folder's `meta.ini`.
fn meta(dir: &Path) -> (Option<String>, Option<u64>) {
    let Ok(ini) = IniDocument::load(&dir.join("meta.ini")) else { return (None, None) };
    let version = ini.get("General", "version").map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let mod_id = ini.get("General", "modid").and_then(|v| v.trim().parse().ok()).filter(|&id| id > 0);
    (version, mod_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn merges_the_list_and_the_release_candidate() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let mods = layout.mo2_mods();
        write(&mods.join("SkyUI/meta.ini"), "[General]\r\nmodid=12604\r\nversion=5.2SE\r\n");
        write(&mods.join("SkyUI/SkyUI_SE.esp"), "x");
        write(&mods.join("Old Mod/meta.ini"), "[General]\r\nmodid=0\r\n");
        write(&mods.join("Trial/meta.ini"), "[General]\r\nmodid=9\r\nversion=1.0\r\nnotes=Curation trial: file 90\r\n");
        write(&mods.join("Trial/Trial.esp"), "x");
        write(&layout.stock_game().join("Data/ccbgssse001-fish.esm"), "x");

        write(&layout.profile().join("modlist.txt"), "# h\r\n+SkyUI\r\n+Old Mod\r\n-Trial\r\n*DLC: Dawnguard\r\n");
        write(&layout.profile().join("plugins.txt"), "# h\r\n*ccbgssse001-fish.esm\r\n*SkyUI_SE.esp\r\n");
        // No release candidate yet: the list alone.
        let only = overview(&layout);
        assert!(!only.candidate);
        assert_eq!(only.mods.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["SkyUI", "Old Mod", "Trial"]);
        assert!(only.mods.iter().all(|m| !m.in_candidate));

        let lab = lab::profile(&layout);
        write(&lab.join("modlist.txt"), "# h\r\n+Trial\r\n+SkyUI\r\n-Old Mod\r\n*DLC: Dawnguard\r\n");
        write(&lab.join("plugins.txt"), "# h\r\n*ccbgssse001-fish.esm\r\n*SkyUI_SE.esp\r\n*Trial.esp\r\n");
        let both = overview(&layout);
        assert!(both.candidate);
        assert_eq!(both.game_content, 1);
        assert_eq!(both.anniversary_plugins, 1);
        let trial = &both.mods[0];
        assert_eq!((trial.name.as_str(), trial.trial, trial.in_list, trial.in_candidate), ("Trial", true, false, true));
        assert_eq!(trial.version.as_deref(), Some("1.0"));
        let skyui = &both.mods[1];
        assert_eq!((skyui.mod_id, skyui.in_list, skyui.in_candidate, skyui.trial), (Some(12604), true, true, false));
        let old = &both.mods[2];
        assert_eq!((old.mod_id, old.in_list, old.in_candidate), (None, true, false));
        let plugins: Vec<_> =
            both.plugins.iter().map(|p| (p.name.as_str(), p.in_list, p.in_candidate, p.trial)).collect();
        assert_eq!(plugins, [("SkyUI_SE.esp", true, true, false), ("Trial.esp", false, true, true)]);
    }
}
