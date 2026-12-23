//! The records Bethesda's Creation Club plugins expect from a newer `Update.esm` (docs/MODLIST.md, "Master files").
//!
//! The list keeps the Anniversary Edition's Creation Club content on the game's version 1.5.97. The plugins of six
//! creations use records that only the `Update.esm` of 1.6 and later has: a campfire recipe's keyword, and the doors,
//! buttons, chests, traps and sounds of The Cause's Ayleid ruins. In the game those are missing. DynDOLOD refuses to
//! start.
//!
//! [`apply`] copies those records, with their models and textures, from the player's own Steam copy into the mod
//! [`MOD_NAME`]. The Steam copy is only read. The records keep the ids they have in the newer `Update.esm`, so the
//! creations find them.
//!
//! Three creations also trip over references only the newer masters have, and DynDOLOD stops at them: a door of the
//! Farming creation leads to such a navmesh, and Fishing and Goldbrand delete a few such objects. A copied navmesh
//! would lie over the old one, so the mod has copies of the three plugins without those mentions ([`FIXES`]). In the
//! game nothing changes: what they name was never there.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::error::IoContext;
use crate::events::StepContext;
use crate::plugin::{self, RecordData};
use crate::workspace::Layout;
use crate::{Error, Result, bsa, clean, generated, mo2, steam};

pub const MOD_NAME: &str = "Sovngarde Update Records";
pub const PLUGIN: &str = "Sovngarde - Update Records.esp";
const UPDATE: &str = "Update.esm";
/// Every record a creation uses and version 1.5.97 lacks, by its id in `Update.esm`. The game keeps their names in
/// separate files the plugin can't use, so the ones with a name have it here.
const RECORDS: [(u32, Option<&str>); 28] = [
    (0x3156, Some("Button")),
    (0x315A, Some("Chest")),
    (0x315D, Some("Door")),
    (0x315F, Some("Door")),
    (0x3160, Some("Gate")),
    (0x3165, Some("Barrel")),
    (0x3204, None),
    (0x3206, None),
    (0x3207, None),
    (0x3208, None),
    (0x3222, None),
    (0x314A, None),
    (0x314B, None),
    (0x3277, None),
    (0x3278, None),
    // Two texture sets, then the sounds. Their files come with The Cause.
    (0x3202, None),
    (0x3203, None),
    (0x3209, None),
    (0x320A, None),
    (0x320B, None),
    (0x320C, None),
    (0x320D, None),
    (0x3210, None),
    (0x3211, None),
    (0x3212, None),
    (0x3213, None),
    (0x3217, None),
    (0x3218, None),
];
/// What a creation's plugin says of a record its master lacks on 1.5.97. The ids are the master's.
enum Fix {
    /// The door names this navmesh.
    Door { door: u32, navmesh: u32 },
    /// It deletes these objects.
    Deletes(&'static [u32]),
}
/// Each creation's plugin, the master, and what to take out.
const FIXES: [(&str, &str, Fix); 3] = [
    ("ccvsvsse004-beafarmer.esl", "Dawnguard.esm", Fix::Door { door: 0x1547A, navmesh: 0x15485 }),
    ("ccbgssse001-fish.esm", UPDATE, Fix::Deletes(&[0x3119, 0x311A, 0x311B, 0x311C])),
    ("ccbgssse005-goldbrand.esl", "Dawnguard.esm", Fix::Deletes(&[0x153A7, 0x153B6])),
];
/// The textures of the ruins' models.
const TEXTURES: &str = r"textures\creationclub\_shared\dungeons\ayleidruins\";
/// Flagged as a master and as light: it takes no slot, and masters may use it.
const FLAGS: u32 = 0x1 | 0x200;

/// True for the mod [`apply`] makes.
pub fn is_output_mod(name: &str) -> bool {
    name.eq_ignore_ascii_case(MOD_NAME)
}

pub fn is_output_plugin(name: &str) -> bool {
    name.eq_ignore_ascii_case(PLUGIN)
}

/// The mod made when it's missing, on, and its plugin active in `profile`. A Steam copy without the records is only a
/// warning: the game runs as it did, and DynDOLOD says it itself when it needs them.
pub fn apply(ctx: &StepContext, layout: &Layout, profile: &str) -> Result<()> {
    let data = layout.stock_game().join("Data");
    let folder = layout.mo2_mods().join(MOD_NAME);
    let profile_dir = layout.mo2().join("profiles").join(profile);
    if missing(&data.join(UPDATE))?.is_empty() {
        return Ok(());
    }
    let made = folder.join(PLUGIN);
    if !made.is_file() || !missing(&made)?.is_empty() {
        let Some(newer) = steam::find_skyrim_se().map(|app| app.install_path.join("Data")) else {
            ctx.warn("Skyrim isn't in the Steam library: a few Creation Club objects stay missing.");
            return Ok(());
        };
        let work = layout.internal().join("update-records");
        if work.exists() {
            std::fs::remove_dir_all(&work).at(&work)?;
        }
        if let Err(e) = make(&newer, &data, &work) {
            ctx.warn(format!("A few Creation Club objects stay missing: {e}"));
            let _ = std::fs::remove_dir_all(&work);
            return Ok(());
        }
        generated::write_output_meta(&work, "Records and models of a newer Update.esm, from this PC's Steam copy")?;
        if folder.exists() {
            std::fs::remove_dir_all(&folder).at(&folder)?;
        }
        std::fs::rename(&work, &folder).at(&work)?;
        ctx.success(format!("Added the {} records Creation Club content needs ({MOD_NAME})", RECORDS.len()));
    }
    fix_creations(layout, &folder)?;
    // Over the cleaned plugins: the fixed copies are made from them.
    mo2::enable_just_above(&profile_dir, MOD_NAME, clean::MOD_NAME)?;
    if !mo2::read_plugins_in(&profile_dir).iter().any(|p| p.enabled && is_output_plugin(&p.name)) {
        generated::put_plugins(layout, &profile_dir, &[PLUGIN.to_string()])?;
    }
    Ok(())
}

/// The plugins of [`FIXES`] in `folder`, each from its cleaned copy when there is one, else from the game's. Checked
/// each time, so they follow a new cleaned copy.
fn fix_creations(layout: &Layout, folder: &Path) -> Result<()> {
    for (name, master, fix) in &FIXES {
        let cleaned = layout.mo2_mods().join(clean::MOD_NAME).join(name);
        let from = if cleaned.is_file() { cleaned } else { layout.stock_game().join("Data").join(name) };
        if !from.is_file() {
            continue;
        }
        let masters = plugin::read_header(&from)?.masters;
        let Some(index) = masters.iter().position(|m| m.eq_ignore_ascii_case(master)) else { continue };
        let id = |object: u32| (index as u32) << 24 | object;
        let before = std::fs::read(&from).at(&from)?;
        let mut bytes = before.clone();
        match fix {
            Fix::Door { door, navmesh } => {
                let navmesh = id(*navmesh).to_le_bytes();
                if let Some(fixed) = plugin::without_field(&bytes, id(*door), b"XNDP", |v| v.starts_with(&navmesh)) {
                    bytes = fixed;
                }
            }
            Fix::Deletes(objects) => {
                for object in *objects {
                    if let Some(fixed) = plugin::without_deleted(&bytes, id(*object)) {
                        bytes = fixed;
                    }
                }
            }
        }
        let to = folder.join(name);
        if bytes != before && !std::fs::read(&to).is_ok_and(|now| now == bytes) {
            std::fs::write(&to, bytes).at(&to)?;
        }
    }
    Ok(())
}

/// Which of [`RECORDS`] an `Update.esm`, or the plugin made here, lacks.
fn missing(update: &Path) -> Result<Vec<u32>> {
    let mut found = HashSet::new();
    plugin::each_record(update, |r| {
        // Its own records come after its masters'. In the plugin made here `Update.esm` is the second master.
        if r.origin > 0 {
            found.insert(r.id);
        }
    })?;
    Ok(RECORDS.iter().map(|(id, _)| *id).filter(|id| !found.contains(id)).collect())
}

/// The mod in `out`, from the newer game's `Data` folder. `old` is the game the list runs on: files it has aren't
/// copied.
fn make(newer: &Path, old: &Path, out: &Path) -> Result<()> {
    let mut groups: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
    let mut models = HashSet::new();
    let mut found = HashSet::new();
    let named = |id: u32| RECORDS.iter().find(|(wanted, _)| *wanted == id);
    plugin::walk_records(
        &newer.join(UPDATE),
        |r| r.origin > 0 && named(r.id).is_some(),
        |r, data| {
            found.insert(r.id);
            if let Some(model) = data.field(b"MODL") {
                let model = String::from_utf8_lossy(model).trim_end_matches('\0').to_ascii_lowercase();
                models.insert(format!("meshes\\{model}"));
            }
            let fields = fields(&data, named(r.id).and_then(|(_, name)| *name));
            // `Update.esm` is the plugin's second master, as it is in `Update.esm` itself.
            plugin::push_record(
                groups.entry(r.signature).or_default(),
                &r.signature,
                data.flags & !0x0004_0000,
                0x0100_0000 | r.id,
                &fields,
            );
        },
    )?;
    if found.len() < RECORDS.len() {
        return Err(Error::Other(
            "the Steam copy of Skyrim is older than version 1.6. Let Steam update it, then run setup again.".into(),
        ));
    }
    let mut bytes = Vec::new();
    plugin::push_header(&mut bytes, FLAGS, (RECORDS.len() + groups.len()) as u32, &["Skyrim.esm", UPDATE]);
    for (kind, records) in &groups {
        plugin::push_group(&mut bytes, kind, records);
    }

    let mut have = HashSet::new();
    for archive in archives(old)? {
        have.extend(bsa::list(&archive)?);
    }
    models.retain(|m| !have.contains(m));
    let mut copied = HashSet::new();
    for archive in archives(newer)? {
        bsa::extract(
            &archive,
            |name| models.contains(name) || name.starts_with(TEXTURES) && !have.contains(name),
            |name, data| {
                let to = out.join(name);
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).at(parent)?;
                }
                copied.insert(name.to_string());
                std::fs::write(&to, data).at(&to)
            },
        )?;
    }
    // A record without its model would show as a red mark in the game.
    if let Some(model) = models.iter().find(|m| !copied.contains(*m)) {
        return Err(Error::Other(format!("the Steam copy of Skyrim has no {model}.")));
    }
    std::fs::create_dir_all(out).at(out)?;
    std::fs::write(out.join(PLUGIN), bytes).at(out)
}

/// A record's fields, its name written out: in `Update.esm` it's only a number.
fn fields(data: &RecordData, name: Option<&str>) -> Vec<u8> {
    let mut out = Vec::new();
    for (kind, field) in &data.fields {
        if kind != b"FULL" {
            plugin::push_field(&mut out, kind, field);
        } else if let Some(name) = name {
            plugin::push_field(&mut out, b"FULL", format!("{name}\0").as_bytes());
        }
    }
    out
}

/// The game's own archives.
fn archives(data: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut found: Vec<_> = std::fs::read_dir(data)
        .at(data)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            name.starts_with("skyrim - ") && name.ends_with(".bsa")
        })
        .collect();
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::tests::plugin_bytes;

    /// An `Update.esm` with these records of its own.
    fn update(records: &[u32], model: &str) -> Vec<u8> {
        let mut group = Vec::new();
        for id in records {
            let mut fields = Vec::new();
            plugin::push_field(&mut fields, b"EDID", b"Thing\0");
            plugin::push_field(&mut fields, b"FULL", &[1, 2, 0, 0]);
            plugin::push_field(&mut fields, b"MODL", format!("{model}\0").as_bytes());
            plugin::push_record(&mut group, b"DOOR", 0, 0x0100_0000 | id, &fields);
        }
        let mut out = plugin_bytes(0x1, 1.7, &["Skyrim.esm"]);
        plugin::push_group(&mut out, b"DOOR", &group);
        out
    }

    #[test]
    fn copies_the_records_and_their_models() {
        let dir = tempfile::tempdir().unwrap();
        let [newer, old, out] = ["newer", "old", "out"].map(|d| dir.path().join(d));
        std::fs::create_dir_all(&newer).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        let all: Vec<u32> = RECORDS.iter().map(|(id, _)| *id).collect();
        std::fs::write(newer.join(UPDATE), update(&all, r"CreationClub\Door.nif")).unwrap();
        std::fs::write(old.join(UPDATE), update(&[0x3156], "Door.nif")).unwrap();
        assert!(missing(&newer.join(UPDATE)).unwrap().is_empty());
        assert_eq!(missing(&old.join(UPDATE)).unwrap().len(), RECORDS.len() - 1);

        let error = make(&newer, &old, &out).unwrap_err().to_string();
        assert!(error.contains(r"meshes\creationclub\door.nif"), "{error}");
        let files = [
            (r"meshes\creationclub\door.nif", b"model".as_slice()),
            (r"textures\creationclub\_shared\dungeons\ayleidruins\a.dds", b"picture"),
            (r"textures\other.dds", b"other"),
        ];
        std::fs::write(newer.join("Skyrim - Meshes0.bsa"), bsa::tests::archive_with(&files)).unwrap();
        make(&newer, &old, &out).unwrap();
        assert_eq!(std::fs::read(out.join(files[0].0)).unwrap(), b"model");
        assert!(out.join(files[1].0).is_file() && !out.join(files[2].0).exists());

        let made = plugin::read_header(&out.join(PLUGIN)).unwrap();
        assert!(made.master && made.light);
        assert_eq!(made.masters, ["Skyrim.esm", UPDATE]);
        let mut names = Vec::new();
        plugin::walk_records(
            &out.join(PLUGIN),
            |r| r.origin == 1,
            |r, d| {
                names.push((r.id, d.field(b"FULL").map(<[u8]>::to_vec)));
            },
        )
        .unwrap();
        assert_eq!(names.len(), RECORDS.len());
        assert!(names.contains(&(0x3160, Some(b"Gate\0".to_vec()))));
        assert!(names.contains(&(0x3204, None)));
    }

    #[test]
    fn a_creations_door_loses_only_the_missing_navmesh() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let data = layout.stock_game().join("Data");
        let folder = layout.mo2_mods().join(MOD_NAME);
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let (farm, door) = (FIXES[0].0, 0x1547A);
        // The two doors sit in a group inside a group.
        let bytes = |navmesh: u32| {
            let mut doors = Vec::new();
            for (door, navmesh) in [(door, navmesh), (0x100, 0x200)] {
                let mut fields = Vec::new();
                plugin::push_field(&mut fields, b"NAME", &[1, 0, 0, 0]);
                plugin::push_field(
                    &mut fields,
                    b"XNDP",
                    &[&(0x0200_0000 | navmesh).to_le_bytes()[..], &[0; 4]].concat(),
                );
                plugin::push_field(&mut fields, b"DATA", &[7; 24]);
                plugin::push_record(&mut doors, b"REFR", 0, 0x0200_0000 | door, &fields);
            }
            in_two_groups(&doors)
        };
        // Another version of the plugin, whose door is fine: no copy.
        std::fs::write(data.join(farm), bytes(0x300)).unwrap();
        fix_creations(&layout, &folder).unwrap();
        assert!(!folder.join(farm).exists());

        std::fs::write(data.join(farm), bytes(0x15485)).unwrap();
        fix_creations(&layout, &folder).unwrap();
        let mut doors = Vec::new();
        plugin::walk_records(
            &folder.join(farm),
            |_| true,
            |r, d| doors.push((r.id, d.field(b"XNDP").is_some(), d.field(b"DATA").map(<[u8]>::len))),
        )
        .unwrap();
        assert_eq!(doors, [(door, false, Some(24)), (0x100, true, Some(24))]);
        let fixed = std::fs::read(folder.join(farm)).unwrap();
        assert_eq!(fixed.len(), bytes(0x15485).len() - 14);
        // The groups' sizes still add up.
        let first = 24 + u32::from_le_bytes(fixed[4..8].try_into().unwrap()) as usize;
        let size = |at: usize| u32::from_le_bytes(fixed[at + 4..at + 8].try_into().unwrap()) as usize;
        assert_eq!(first + size(first) + 24, fixed.len());
        assert_eq!(size(first + 24), size(first) - 24);
    }

    #[test]
    fn a_creation_no_longer_deletes_what_was_never_there() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let cleaned = layout.mo2_mods().join(clean::MOD_NAME);
        let folder = layout.mo2_mods().join(MOD_NAME);
        std::fs::create_dir_all(&cleaned).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let name = FIXES[2].0;
        let bytes = |ids: &[(u32, u32)]| {
            let mut records = Vec::new();
            for (id, flags) in ids {
                plugin::push_record(&mut records, b"REFR", *flags, 0x0200_0000 | id, &[]);
            }
            in_two_groups(&records)
        };
        // Alone in their group: the group goes with them, and so does the one around it.
        std::fs::write(cleaned.join(name), bytes(&[(0x153A7, 0x20), (0x153B6, 0x20)])).unwrap();
        fix_creations(&layout, &folder).unwrap();
        let empty = plugin_bytes(0x201, 1.7, &["Skyrim.esm", UPDATE, "Dawnguard.esm"]).len() + 24;
        assert_eq!(std::fs::read(folder.join(name)).unwrap().len(), empty);
        // A new cleaned copy, with a third record, and one that isn't deleted.
        std::fs::write(cleaned.join(name), bytes(&[(0x153A7, 0x20), (0x100, 0x20), (0x153B6, 0)])).unwrap();
        fix_creations(&layout, &folder).unwrap();
        let mut left = Vec::new();
        plugin::each_record(&folder.join(name), |r| left.push(r.id)).unwrap();
        assert_eq!(left, [0x100, 0x153B6]);
    }

    /// A plugin with these records in a group inside a group, then an empty group.
    fn in_two_groups(records: &[u8]) -> Vec<u8> {
        let mut inner = Vec::new();
        plugin::push_group(&mut inner, b"CELL", records);
        let mut out = plugin_bytes(0x201, 1.7, &["Skyrim.esm", UPDATE, "Dawnguard.esm"]);
        plugin::push_group(&mut out, b"CELL", &inner);
        plugin::push_group(&mut out, b"DOOR", &[]);
        out
    }

    #[test]
    fn an_old_steam_copy_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(UPDATE), update(&[0x3156], "a.nif")).unwrap();
        let error = make(dir.path(), dir.path(), &dir.path().join("out")).unwrap_err();
        assert!(error.to_string().contains("older than version 1.6"));
        assert!(!dir.path().join("out").exists());
    }

    /// The real thing, on a PC that has both copies: `SOVNGARDE_NEWER` and `SOVNGARDE_OLD` are their `Data` folders,
    /// `SOVNGARDE_OUT` an empty one.
    #[test]
    #[ignore]
    fn makes_the_mod_from_this_pcs_copies() {
        let dir = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        make(&dir("SOVNGARDE_NEWER"), &dir("SOVNGARDE_OLD"), &dir("SOVNGARDE_OUT")).unwrap();
    }
}
