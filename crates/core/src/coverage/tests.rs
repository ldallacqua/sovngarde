//! Coverage against a Stock Game with two archives and a lab with three mods.

use serde_json::{Value, json};

use super::*;
use crate::bsa::tests::archive;

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The game: four architecture textures, two clutter meshes, an interface file. The lab: `Whiterun` (loose, two
/// textures), `Clutter` (a BSA its plugin loads), `Unloaded` (a BSA no plugin loads), and the trial `Trial`, off.
fn world() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let data = layout.stock_game().join("Data");
    write(
        &data.join("Skyrim - Textures0.bsa"),
        &archive(&[
            ("textures\\architecture\\whiterun", &["wall.dds", "roof.dds", "door.dds"]),
            ("textures\\architecture\\solitude", &["wall.dds"]),
            ("interface", &["map.swf"]),
        ]),
    );
    write(&data.join("Skyrim - Meshes0.bsa"), &archive(&[("meshes\\clutter", &["bucket.nif", "pot.nif"])]));
    write(&data.join("Skyrim.esm"), b"x");
    let mods = layout.mo2_mods();
    write(&mods.join("Whiterun/textures/architecture/whiterun/wall.dds"), b"x");
    write(&mods.join("Whiterun/textures/architecture/whiterun/roof.dds"), b"x");
    write(&mods.join("Whiterun/textures/architecture/whiterun/new.dds"), b"x");
    write(&mods.join("Clutter/Clutter.esp"), b"x");
    write(&mods.join("Clutter/Clutter.bsa"), &archive(&[("meshes\\clutter", &["bucket.nif"])]));
    write(&mods.join("Unloaded/Unloaded.bsa"), &archive(&[("meshes\\clutter", &["pot.nif"])]));
    write(&mods.join("Trial/textures/architecture/whiterun/wall.dds"), b"x");
    write(&mods.join("Trial/textures/architecture/whiterun/door.dds"), b"x");
    let lab = lab::profile(&layout);
    write(&lab.join("modlist.txt"), b"# h\r\n-Trial\r\n+Unloaded\r\n+Clutter\r\n+Whiterun\r\n");
    write(&lab.join("plugins.txt"), b"# h\r\n*Clutter.esp\r\n");
    write(&lab.join("loadorder.txt"), b"Skyrim.esm\r\nClutter.esp\r\n");
    (dir, layout)
}

/// Nexus's index of a file: a FOMOD with one texture in two options, a new mesh and a BSA.
struct Index;

impl Transport for Index {
    fn data(&self, query: &str, _vars: Value) -> crate::Result<Value> {
        Ok(if query.contains("modFileContents") {
            let entry = |p: &str| json!({ "filePath": p, "fileSize": "1" });
            json!({ "modFileContents": { "totalCount": 5, "nodes": [
                entry("fomod/ModuleConfig.xml"),
                entry("1K/Data/textures/architecture/solitude/wall.dds"),
                entry("2K/textures/architecture/solitude/wall.dds"),
                entry("2K/meshes/new/thing.nif"),
                entry("Extra.bsa"),
            ] } })
        } else {
            json!({ "modFiles": [{
                "fileId": 2, "name": "Solitude", "version": "1", "category": "MAIN", "sizeInBytes": "10", "size": 1,
                "date": 1_700_000_000, "primary": 1, "description": "", "uri": "s.7z"
            }] })
        })
    }
}

fn group<'a>(c: &'a Coverage, folder: &str) -> &'a Group {
    c.groups.iter().find(|g| g.folder == folder).unwrap_or_else(|| panic!("no {folder}: {:?}", c.groups))
}

#[test]
fn counts_what_the_profile_replaces_and_what_a_candidate_would() {
    let (_dir, layout) = world();
    let got = coverage(&layout, &Index, &Query { depth: 2, ..Query::default() }).unwrap();
    assert_eq!(got.profile, "Curation");
    assert_eq!((got.vanilla, got.replaced), (6, 3), "the interface isn't counted; the unloaded BSA replaces nothing");
    let folders: Vec<&str> = got.groups.iter().map(|g| g.folder.as_str()).collect();
    assert_eq!(folders, ["meshes/clutter", "textures/architecture"]);
    assert_eq!((group(&got, "textures/architecture").vanilla, group(&got, "textures/architecture").replaced), (4, 2));
    assert_eq!(group(&got, "meshes/clutter").replaced, 1);
    assert!(got.measured_replace.is_none() && group(&got, "meshes/clutter").measured.is_none());

    // The trial, off in the lab, against the rest: two Whiterun textures, one that Whiterun already replaces.
    let query = Query { mods: vec!["Trial".into()], under: Some("textures/architecture".into()), ..Query::default() };
    let got = coverage(&layout, &Index, &query).unwrap();
    let folders: Vec<&str> = got.groups.iter().map(|g| g.folder.as_str()).collect();
    assert_eq!(folders, ["textures/architecture/solitude", "textures/architecture/whiterun"], "one level below");
    let whiterun = group(&got, "textures/architecture/whiterun");
    assert_eq!(
        (whiterun.vanilla, whiterun.replaced, whiterun.measured, whiterun.measured_only),
        (3, 2, Some(2), Some(1))
    );
    assert_eq!((got.measured_replace, got.measured_only), (Some(2), Some(1)));

    // A Nexus file, from its index: the same texture in two options counts once; the BSA and the FOMOD are noted.
    let query = Query { file: Some((5, 2)), depth: 3, ..Query::default() };
    let got = coverage(&layout, &Index, &query).unwrap();
    assert_eq!(got.measured, ["5/2"]);
    assert!(got.groups.iter().any(|g| g.folder == "meshes/clutter"), "files group under their folder");
    assert_eq!(group(&got, "textures/architecture/solitude").measured_only, Some(1));
    assert_eq!(got.measured_replace, Some(1));
    let flags: Vec<&str> = got.flags.iter().map(|f| f.message.as_str()).collect();
    assert!(flags.iter().any(|f| f.contains("1 BSA(s)")), "{flags:?}");
    assert!(flags.iter().any(|f| f.contains("FOMOD installer")), "{flags:?}");
    assert!(flags.iter().any(|f| f.contains("add 1 new ones")), "{flags:?}");

    let err = coverage(&layout, &Index, &Query { mods: vec!["Nope".into()], ..Query::default() }).unwrap_err();
    assert!(err.to_string().contains("no mod folder 'Nope'"));
}
