//! What each build loads: the installed list (MO2's `Default` profile) and, for curators, the
//! release candidate (the curation lab's `Curation` profile). The app's Mods view shows both
//! side by side, so the owner sees what a test adds without opening MO2.
//!
//! Mods are grouped by MO2 separator, the list's sections (`[[section]]` in `modlist.toml`). A
//! separator heads the mods above it in `modlist.txt` (highest priority first), up to the next one.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::ini::IniDocument;
use crate::mo2::ModEntry;
use crate::workspace::Layout;
use crate::{clean, gametest, generated, graphics, lab, listoptions, manifest, mo2, modlist};

/// Both builds, merged.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Builds {
    /// There's a release candidate (a `Curation` profile).
    pub candidate: bool,
    /// The sections (MO2 separators), highest priority first. Empty when no profile has one.
    pub sections: Vec<BuildSection>,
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
pub struct BuildSection {
    /// The name MO2 shows (the separator's folder name without `_separator`).
    pub name: String,
    /// The section's one-line description in the bundled manifest.
    pub blurb: Option<String>,
    /// The installed list has this separator.
    pub in_list: bool,
    /// The release candidate has this separator.
    pub in_candidate: bool,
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
    /// The section it sits in (in the release candidate when there is one). `None`: above every separator.
    pub section: Option<String>,
    /// Enabled in the installed list.
    pub in_list: bool,
    /// Enabled in the release candidate.
    pub in_candidate: bool,
    /// A trial mod `curate install` made.
    pub trial: bool,
    /// Sovngarde makes it on this PC (see [`is_own`]): no list section is expected for it.
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPlugin {
    pub name: String,
    /// The mod folder the plugin comes from (the winning one when several have it). `None`: the game's own.
    pub provider: Option<String>,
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
    let shown_mods = mo2::read_modlist_in(shown);
    let enabled = |mods: &[ModEntry], name: &str| mods.iter().any(|m| m.enabled && m.name == name);

    // A mod only the other build has (one the candidate turns off is still in its modlist.txt).
    let mut order: Vec<&ModEntry> = shown_mods.iter().filter(|m| !m.separator).collect();
    for m in list_mods.iter().filter(|m| !m.separator) {
        if !order.iter().any(|o| o.name == m.name) {
            order.push(m);
        }
    }
    let game_content = order.iter().filter(|m| !m.managed).count();
    // The player's settings mod is Sovngarde's, not the list's. The in-world test's mods are no build's.
    let managed: Vec<&ModEntry> = order
        .into_iter()
        .filter(|m| m.managed && m.name != graphics::PLAYER_MOD && !gametest::world::is_test_mod(&m.name))
        .collect();

    let (shown_sections, shown_section_of) = sections(&shown_mods);
    let (list_sections, list_section_of) = sections(&list_mods);
    let lab_sections = if candidate { sections(&lab_mods).0 } else { vec![] };
    let blurbs: Vec<manifest::Section> = crate::listfeed::current().map(|m| m.sections).unwrap_or_default();
    let has = |names: &[String], name: &str| names.iter().any(|n| n.eq_ignore_ascii_case(name));
    let mut section_names = shown_sections.clone();
    for name in &list_sections {
        if !has(&section_names, name) {
            section_names.push(name.clone());
        }
    }
    let sections = section_names
        .into_iter()
        .map(|name| BuildSection {
            blurb: blurbs.iter().find(|s| s.name.eq_ignore_ascii_case(&name)).and_then(|s| s.blurb.clone()),
            in_list: has(&list_sections, &name),
            in_candidate: candidate && has(&lab_sections, &name),
            name,
        })
        .collect();

    let trial_mods: HashSet<&str> =
        managed.iter().filter(|m| lab::is_lab_mod(&layout.mo2_mods().join(&m.name))).map(|m| m.name.as_str()).collect();
    let mods = managed
        .iter()
        .map(|m| {
            let (version, mod_id) = meta(&layout.mo2_mods().join(&m.name));
            let key = m.name.to_lowercase();
            BuildMod {
                name: m.name.clone(),
                version,
                mod_id,
                section: shown_section_of.get(&key).or_else(|| list_section_of.get(&key)).cloned(),
                in_list: enabled(&list_mods, &m.name),
                in_candidate: candidate && enabled(&lab_mods, &m.name),
                trial: trial_mods.contains(m.name.as_str()),
                own: is_own(&m.name),
            }
        })
        .collect();

    // Which mod each plugin comes from: the highest-priority mod that has it wins, as in MO2.
    let mut providers: HashMap<String, String> = HashMap::new();
    for m in &managed {
        let Ok(entries) = std::fs::read_dir(layout.mo2_mods().join(&m.name)) else { continue };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let lower = file.to_lowercase();
            if [".esp", ".esm", ".esl"].iter().any(|ext| lower.ends_with(ext)) {
                providers.entry(lower).or_insert_with(|| m.name.clone());
            }
        }
    }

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
    let anniversary_plugins = plugin_order.iter().filter(|p| is_extra(p)).count();
    let plugins = plugin_order
        .into_iter()
        .filter(|p| !is_extra(p))
        .map(|name| {
            let provider = providers.get(&name.to_lowercase()).cloned();
            BuildPlugin {
                in_list: active(&list_plugins, &name),
                in_candidate: candidate && active(&lab_plugins, &name),
                trial: provider.as_deref().is_some_and(|p| trial_mods.contains(p)),
                provider,
                name,
            }
        })
        .collect();

    Builds { candidate, sections, mods, game_content, plugins, anniversary_plugins }
}

/// The mods Sovngarde makes on the player's PC, from the game and the list: the list's settings, the cleaned
/// masters (decision 0002), and what PGPatcher (decision 0003) and the distant world's programs (decision 0004) make. They sit where they must load, outside the list's
/// sections. The player's own settings mod and the in-world test's mods aren't shown at all.
pub fn is_own(name: &str) -> bool {
    [listoptions::LIST_MOD, clean::MOD_NAME].contains(&name) || generated::is_output_mod(name)
}

/// A profile's separators, highest priority first, and the section of each mod (by lowercase name).
fn sections(mods: &[ModEntry]) -> (Vec<String>, HashMap<String, String>) {
    let names = mods.iter().filter_map(|m| m.separator_label().map(String::from)).collect();
    let section_of = mods
        .iter()
        .zip(mo2::section_of_each(mods))
        .filter_map(|(m, section)| Some((m.name.to_lowercase(), section?)))
        .collect();
    (names, section_of)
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
        assert!(!only.candidate && only.sections.is_empty());
        assert_eq!(only.mods.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["SkyUI", "Old Mod", "Trial"]);
        assert!(only.mods.iter().all(|m| !m.in_candidate && m.section.is_none()));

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
        let plugins: Vec<_> = both
            .plugins
            .iter()
            .map(|p| (p.name.as_str(), p.provider.as_deref(), p.in_list, p.in_candidate, p.trial))
            .collect();
        assert_eq!(
            plugins,
            [("SkyUI_SE.esp", Some("SkyUI"), true, true, false), ("Trial.esp", Some("Trial"), false, true, true)]
        );
    }

    #[test]
    fn groups_mods_by_separator() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        for name in ["A", "B", "C", "Trial"] {
            write(&layout.mo2_mods().join(format!("{name}/meta.ini")), "[General]\r\n");
        }
        write(&layout.mo2_mods().join("Trial/meta.ini"), "[General]\r\nnotes=Curation trial: file 1\r\n");
        // Highest priority first: C sits under "Top", A and B under "Base"; Loose is above every separator.
        write(
            &layout.profile().join("modlist.txt"),
            "# h\r\n+C\r\n-Top_separator\r\n+B\r\n+A\r\n-Base_separator\r\n+Loose\r\n+Sovngarde Clean Masters\r\n",
        );
        let list = overview(&layout);
        let sections: Vec<_> = list.sections.iter().map(|s| (s.name.as_str(), s.in_list, s.in_candidate)).collect();
        assert_eq!(sections, [("Top", true, false), ("Base", true, false)]);
        let mods: Vec<_> = list.mods.iter().map(|m| (m.name.as_str(), m.section.as_deref(), m.own)).collect();
        assert_eq!(
            mods,
            [
                ("C", Some("Top"), false),
                ("B", Some("Base"), false),
                ("A", Some("Base"), false),
                ("Loose", None, false),
                // Sovngarde made the cleaned masters: unlike Loose, no section is missing for them.
                ("Sovngarde Clean Masters", None, true),
            ]
        );

        // The release candidate drops a trial mod under a new separator.
        write(
            &lab::profile(&layout).join("modlist.txt"),
            "# h\r\n+Trial\r\n-Lab_separator\r\n+C\r\n-Top_separator\r\n+B\r\n+A\r\n-Base_separator\r\n+Loose\r\n",
        );
        let both = overview(&layout);
        let names: Vec<_> = both.sections.iter().map(|s| (s.name.as_str(), s.in_list, s.in_candidate)).collect();
        assert_eq!(names, [("Lab", false, true), ("Top", true, true), ("Base", true, true)]);
        assert_eq!(both.mods[0].section.as_deref(), Some("Lab"));
        assert!(both.mods[0].trial);
    }
}
