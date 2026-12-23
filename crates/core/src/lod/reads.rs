//! Which mods and plugins the distant world is made from. A new sword, sound or menu doesn't change what stands far
//! away, and making it again takes half an hour and touches the player's saves: only what the four programs read
//! counts as a change. In doubt, it counts.

use std::path::{Path, PathBuf};

use crate::workspace::Layout;
use crate::{bsa, conflicts, generated, graphics, listoptions, modlist, plugin};

/// Record types that never show in the distance: people, items, magic, quests, sound, menus, weather, and `CELL`,
/// which at the top of a plugin holds interiors only. Any other type counts, `WRLD` first.
const NEVER_FAR: [&[u8; 4]; 97] = [
    b"AACT", b"ADDN", b"ALCH", b"AMMO", b"ANIO", b"APPA", b"ARMA", b"ARMO", b"ARTO", b"ASPC", b"ASTP", b"AVIF",
    b"BOOK", b"BPTD", b"CAMS", b"CELL", b"CLAS", b"CLFM", b"CLMT", b"COBJ", b"COLL", b"CPTH", b"CSTY", b"DEBR",
    b"DIAL", b"DLBR", b"DLVW", b"DOBJ", b"DUAL", b"ECZN", b"EFSH", b"ENCH", b"EQUP", b"EXPL", b"EYES", b"FACT",
    b"FLST", b"FSTP", b"FSTS", b"GLOB", b"GMST", b"HAZD", b"HDPT", b"IDLE", b"IDLM", b"IMAD", b"IMGS", b"INGR",
    b"IPCT", b"IPDS", b"KEYM", b"KYWD", b"LCRT", b"LCTN", b"LENS", b"LGTM", b"LSCR", b"LVLI", b"LVLN", b"LVSP",
    b"MATT", b"MESG", b"MGEF", b"MISC", b"MOVT", b"MUSC", b"MUST", b"NAVI", b"NPC_", b"OTFT", b"PACK", b"PERK",
    b"PROJ", b"QUST", b"RACE", b"REGN", b"RELA", b"REVB", b"RFCT", b"SCEN", b"SCRL", b"SHOU", b"SLGM", b"SMBN",
    b"SMEN", b"SMQN", b"SNCT", b"SNDR", b"SOPM", b"SOUN", b"SPEL", b"SPGD", b"VOLI", b"VTYP", b"WEAP", b"WOOP",
    b"WTHR",
];
/// Files the four programs, or PGPatcher before them, open: models, pictures and settings.
const READ: [&str; 12] = ["nif", "btr", "bto", "btt", "dds", "png", "tga", "json", "ini", "toml", "txt", "lod"];
/// Folders of Data none of them opens.
const NEVER_READ: [&str; 17] = [
    "calientetools",
    "docs",
    "fomod",
    "interface",
    "lightplacer",
    "mcm",
    "music",
    "nemesis_engine",
    "root",
    "scripts",
    "seq",
    "shaders",
    "skse",
    "sound",
    "source",
    "strings",
    "video",
];
/// Folders of `meshes` and `textures` with nothing that stands in the landscape.
const NEVER_FAR_FOLDERS: [&str; 9] =
    ["actors", "animobjects", "armor", "clothes", "interface", "loadscreenart", "magic", "sky", "weapons"];
/// The same, wherever they are: `meshes\dlc01\armor`.
const NEVER_FAR_ANYWHERE: [&str; 4] = ["actors", "armor", "clothes", "weapons"];

/// The profile's mods and active plugins the distant world is made from, as text, in order
/// ([`generated::sources`] has all of them).
pub(super) fn sources(layout: &Layout, profile: &str) -> String {
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let folders: Vec<PathBuf> = conflicts::sources(layout, &profile_dir).into_iter().rev().map(|s| s.dir).collect();
    generated::sources_where(layout, &profile_dir, mod_counts, |name| {
        // One that can't be found counts: its records are unknown.
        folders.iter().map(|dir| dir.join(name)).find(|p| p.is_file()).is_none_or(|path| plugin_counts(&path))
    })
}

/// The masters of `plugins` in `output_dir` that are no longer active. The game can't load DynDOLOD's plugins without
/// them, whatever the mod they came from holds.
pub(super) fn masters_gone(layout: &Layout, profile: &str, output_dir: &Path, plugins: &[String]) -> bool {
    let mut active: Option<Vec<String>> = None;
    let masters = plugins.iter().filter_map(|p| plugin::read_header(&output_dir.join(p)).ok()).flat_map(|h| h.masters);
    masters.filter(|m| !generated::is_output_plugin(m)).any(|master| {
        let active =
            active.get_or_insert_with(|| conflicts::load_order(layout, &layout.mo2().join("profiles").join(profile)));
        !active.iter().any(|a| a.eq_ignore_ascii_case(&master))
    })
}

fn mod_counts(folder: &Path) -> bool {
    // Written again at each Play. The grass settings that matter are in the fingerprint by themselves.
    if folder.file_name().is_some_and(|name| name == listoptions::LIST_MOD || name == graphics::PLAYER_MOD) {
        return false;
    }
    // Hidden files aren't in the game.
    walkdir::WalkDir::new(folder).into_iter().any(|entry| {
        let Ok(entry) = entry else { return true };
        if !entry.file_type().is_file() {
            return false;
        }
        let Ok(relative) = entry.path().strip_prefix(folder) else { return true };
        let relative = relative.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
        if relative == "meta.ini" || relative.ends_with(modlist::MOHIDDEN) {
            return false;
        }
        if !relative.contains('\\') {
            if plugin::is_plugin(entry.path()) {
                return plugin_counts(entry.path());
            }
            if relative.ends_with(".bsa") {
                return bsa::list(entry.path()).map_or(true, |files| files.iter().any(|f| file_counts(f)));
            }
        }
        file_counts(&relative)
    })
}

fn plugin_counts(path: &Path) -> bool {
    plugin::top_groups(path).map_or(true, |groups| groups.iter().any(|g| !NEVER_FAR.contains(&g)))
}

/// `path` is under Data, in lowercase with backslashes.
fn file_counts(path: &str) -> bool {
    if ["dyndolod", "lodgen", "texgen"].iter().any(|word| path.contains(word)) {
        return true;
    }
    let (folders, name) = path.rsplit_once('\\').unwrap_or(("", path));
    // Grass settings, and Base Object Swapper's: DynDOLOD places what it swaps.
    if name == "grasscontrol.ini" || name.ends_with("_swap.ini") {
        return true;
    }
    let mut folders = folders.split('\\').filter(|f| !f.is_empty());
    let Some(top) = folders.next() else { return false };
    if NEVER_READ.contains(&top) || !name.rsplit_once('.').is_some_and(|(_, ext)| READ.contains(&ext)) {
        return false;
    }
    let inside: Vec<&str> = folders.skip_while(|f| *f == "pbr").collect();
    !(inside.first().is_some_and(|f| NEVER_FAR_FOLDERS.contains(f))
        || inside.iter().any(|f| NEVER_FAR_ANYWHERE.contains(f)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::LAB_PROFILE;
    use crate::plugin::tests::plugin_bytes;

    #[test]
    fn only_files_that_can_show_in_the_distance_count() {
        for path in [
            r"meshes\landscape\trees\pine01.nif",
            r"textures\pbr\landscape\snow01.dds",
            r"pbrnifpatcher\architecture\whiterun\wall.json",
            r"dyndolod\render\pine.png",
            r"skse\plugins\dyndolod.dll",
            r"skse\plugins\grasscontrol.ini",
            r"trees_swap.ini",
            r"grass\tamrielx0001y0000.dds",
        ] {
            assert!(file_counts(path), "{path}");
        }
        for path in [
            r"meshes\weapons\iron\sword.nif",
            r"meshes\dlc01\armor\vampire.nif",
            r"textures\pbr\armor\iron.dds",
            r"textures\sky\stars.dds",
            r"interface\map.dds",
            r"skse\plugins\skyui.json",
            r"scripts\source\tree.psc",
            r"meshes\actors\character\walk.hkx",
            r"meshes\landscape\readme.md",
            r"mod.ini",
        ] {
            assert!(!file_counts(path), "{path}");
        }
    }

    #[test]
    fn a_mod_that_changes_nothing_far_away_isnt_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let profile = layout.mo2().join("profiles").join(LAB_PROFILE);
        let write = |path: PathBuf, bytes: &[u8]| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let with = |group: &[u8; 4]| {
            let mut bytes = plugin_bytes(0, 1.7, &[]);
            plugin::push_group(&mut bytes, group, &[]);
            bytes
        };
        let mods = layout.mo2_mods();
        write(mods.join("Trees/Trees.esp"), &with(b"TREE"));
        write(mods.join("Sword/Sword.esp"), &with(b"WEAP"));
        write(mods.join("Sword/meshes/weapons/sword.nif"), b"x");
        write(mods.join("Rocks/meshes/landscape/rock.nif"), b"x");
        write(mods.join("Archive/Archive.bsa"), &bsa::tests::archive(&[("meshes\\landscape", &["cliff.nif"])]));
        let set = |on: &str, plugins: &str| {
            write(profile.join("modlist.txt"), on.as_bytes());
            write(profile.join("plugins.txt"), plugins.as_bytes());
            sources(&layout, LAB_PROFILE)
        };
        let before = set("+Trees\r\n", "*Trees.esp\r\n");
        assert_eq!(before, set("+Sword\r\n+Trees\r\n", "*Sword.esp\r\n*Trees.esp\r\n"));
        assert_ne!(before, set("+Rocks\r\n+Trees\r\n", "*Trees.esp\r\n"));
        assert_ne!(before, set("+Archive\r\n+Trees\r\n", "*Trees.esp\r\n"));
        assert_ne!(before, set("-Trees\r\n", ""));
        // A plugin that isn't there, or can't be read, counts.
        assert_ne!(before, set("+Trees\r\n", "*Trees.esp\r\n*Lost.esp\r\n"));
        write(mods.join("Sword/Sword.esp"), b"broken");
        assert_ne!(before, set("+Sword\r\n+Trees\r\n", "*Sword.esp\r\n*Trees.esp\r\n"));
    }

    #[test]
    fn a_master_the_output_needs_that_is_gone_is_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let profile = layout.mo2().join("profiles").join(LAB_PROFILE);
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(dir.path().join("DynDOLOD.esp"), plugin_bytes(0, 1.7, &["DynDOLOD.esm", "Sword.esp"])).unwrap();
        let gone = || masters_gone(&layout, LAB_PROFILE, dir.path(), &["DynDOLOD.esp".into()]);
        std::fs::write(profile.join("plugins.txt"), "*Sword.esp\r\n").unwrap();
        assert!(!gone());
        std::fs::write(profile.join("plugins.txt"), "Sword.esp\r\n").unwrap();
        assert!(gone());
    }

    /// What counts on this PC: `SOVNGARDE_LOD_WORKSPACE=<workspace> cargo test -p sovngarde-core what_counts_here --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "reads a real workspace"]
    fn what_counts_here() {
        let layout = Layout::new(Path::new(&std::env::var("SOVNGARDE_LOD_WORKSPACE").unwrap()));
        let started = std::time::Instant::now();
        let counted = sources(&layout, "Default");
        println!("read in {} ms\n{counted}", started.elapsed().as_millis());
        let all = generated::sources(&layout, &layout.mo2().join("profiles").join("Default"));
        println!("left out:");
        all.lines().filter(|line| !counted.lines().any(|l| l == *line)).for_each(|line| println!("  {line}"));
    }
}
