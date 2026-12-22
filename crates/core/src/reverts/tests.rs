use super::*;
use std::path::Path;

fn sub(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_vec();
    out.extend_from_slice(&(data.len() as u16).to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn record(kind: &[u8; 4], id: u32, flags: u32, fields: &[Vec<u8>]) -> Vec<u8> {
    let data = fields.concat();
    let mut out = kind.to_vec();
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(&data);
    out
}

fn group(label: [u8; 4], kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = b"GRUP".to_vec();
    out.extend_from_slice(&(24 + body.len() as u32).to_le_bytes());
    out.extend_from_slice(&label);
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(body);
    out
}

fn write(dir: &Path, name: &str, masters: &[&str], groups: &[Vec<u8>]) -> (String, PathBuf) {
    let mut out = plugin::tests::plugin_bytes(0, 1.7, masters);
    out.extend_from_slice(&groups.concat());
    let path = dir.join(name);
    std::fs::write(&path, out).unwrap();
    (name.to_owned(), path)
}

/// An outdoor cell with water at height 100.
fn cell(id: u32, x: i32, y: i32, water: Option<u32>) -> Vec<u8> {
    let mut place = x.to_le_bytes().to_vec();
    place.extend_from_slice(&y.to_le_bytes());
    let mut fields = vec![sub(b"DATA", &[2, 0]), sub(b"XCLC", &place), sub(b"XCLW", &100f32.to_le_bytes())];
    fields.extend(water.map(|w| sub(b"XCWT", &w.to_le_bytes())));
    record(b"CELL", id, 0, &fields)
}

/// A cell's ground, flat at `height` and a step of 8 lower on its east side.
fn land(id: u32, cell: u32, height: f32) -> Vec<u8> {
    let mut heights = (height / 8.0).to_le_bytes().to_vec();
    for _ in 0..33 {
        heights.extend_from_slice(&[0; 32]);
        heights.push(-1i8 as u8);
    }
    heights.extend_from_slice(&[0; 3]);
    group(cell.to_le_bytes(), 9, &record(b"LAND", id, 0, &[sub(b"VHGT", &heights)]))
}

/// A worldspace (0x3C) with these cells.
fn world(cells: &[Vec<u8>]) -> Vec<u8> {
    let wrld = record(b"WRLD", 0x3C, 0, &[sub(b"EDID", b"Tamriel\0")]);
    group(*b"WRLD", 0, &[wrld, group(0x3Cu32.to_le_bytes(), 1, &cells.concat())].concat())
}

fn waters(ids: &[(u32, &str)]) -> Vec<u8> {
    let records: Vec<Vec<u8>> =
        ids.iter().map(|(id, name)| record(b"WATR", *id, 0, &[sub(b"EDID", format!("{name}\0").as_bytes())])).collect();
    group(*b"WATR", 0, &records.concat())
}

fn official() -> HashSet<String> {
    ["skyrim.esm", "update.esm"].map(String::from).into()
}

/// Riverwood's river on 2026-12-22: Update.esm gave two cells a new water, and a mod made from Skyrim.esm put the old
/// one back on one of them.
#[test]
fn an_old_water_type_over_an_update_is_an_undone_fix_and_a_seam() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let skyrim = write(
        dir,
        "Skyrim.esm",
        &[],
        &[waters(&[(0x10, "OldRiver")]), world(&[cell(0x20, 4, -12, Some(0x10)), cell(0x21, 5, -12, Some(0x10))])],
    );
    let update = write(
        dir,
        "Update.esm",
        &["Skyrim.esm"],
        &[
            waters(&[(0x0100_0011, "NewRiver")]),
            world(&[cell(0x20, 4, -12, Some(0x0100_0011)), cell(0x21, 5, -12, Some(0x0100_0011))]),
        ],
    );
    let plants = write(dir, "Plants.esp", &["Skyrim.esm"], &[world(&[cell(0x20, 4, -12, Some(0x10))])]);
    let patch =
        write(dir, "Patch.esp", &["Skyrim.esm", "Update.esm"], &[world(&[cell(0x20, 4, -12, Some(0x0100_0011))])]);

    let mut flags = Vec::new();
    let order = [skyrim.clone(), update.clone(), patch.clone(), plants.clone()];
    let (undone, seams) = compare(&order, &official(), &mut flags);
    assert!(flags.is_empty(), "{flags:?}");
    assert_eq!(undone.len(), 1);
    assert_eq!((undone[0].plugin.as_str(), undone[0].loser.as_str()), ("Plants.esp", "Patch.esp"));
    assert_eq!(undone[0].record, "CELL Skyrim.esm:000020");
    assert_eq!(undone[0].name.as_deref(), Some("(4,-12)"));
    assert_eq!(undone[0].fields, ["XCWT (water type)"]);
    assert_eq!(seams.len(), 1);
    assert_eq!(seams[0].world, "Tamriel");
    let sides: Vec<(i32, &str, &str)> =
        seams[0].cells.iter().map(|c| (c.x, c.water.as_str(), c.plugin.as_str())).collect();
    assert_eq!(sides, [(4, "OldRiver", "Plants.esp"), (5, "NewRiver", "Update.esm")]);

    // Straight over Bethesda's update, it is an undone fix.
    let (undone, _) = compare(&[skyrim.clone(), update.clone(), plants.clone()], &official(), &mut flags);
    assert!(undone[0].fix && undone[0].loser == "Update.esm");
    let counted = pairs(&undone);
    assert_eq!((counted.len(), counted[0].records, counted[0].fix), (1, 1, true));
    assert_eq!(counted[0].fields, BTreeMap::from([("CELL XCWT (water type)".to_owned(), 1)]));

    // With the patch last, both are gone.
    let (undone, seams) = compare(&[skyrim, update, plants, patch], &official(), &mut flags);
    assert_eq!((undone, seams), (vec![], vec![]));
}

#[test]
fn a_seam_above_the_water_does_not_show() {
    let tmp = tempfile::tempdir().unwrap();
    let seams = |west: f32, east: f32| {
        let old = [
            cell(0x20, 4, -12, Some(0x10)),
            land(0x40, 0x20, west),
            cell(0x21, 5, -12, Some(0x10)),
            land(0x41, 0x21, east),
        ];
        let skyrim = write(tmp.path(), "Skyrim.esm", &[], &[world(&old)]);
        let later = write(tmp.path(), "Mod.esp", &["Skyrim.esm"], &[world(&[cell(0x20, 4, -12, Some(0x11))])]);
        compare(&[skyrim, later], &official(), &mut Vec::new()).1.len()
    };
    // The water is at 100. The west cell's ground is 8 lower on the line between them.
    assert_eq!(seams(400.0, 392.0), 0);
    assert_eq!(seams(108.0, 100.0), 0);
    assert_eq!(seams(104.0, 96.0), 1);
}

#[test]
fn a_reference_that_comes_back_and_a_removed_field_count_a_new_value_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let at = |x: f32| sub(b"DATA", &x.to_le_bytes());
    let refs = |list: &[Vec<u8>]| group(*b"CELL", 0, &list.concat());
    let skyrim = write(
        dir,
        "Skyrim.esm",
        &[],
        &[refs(&[
            record(b"REFR", 0x30, 0, &[at(1.0)]),
            record(b"REFR", 0x31, 0, &[at(1.0)]),
            record(b"REFR", 0x32, 0, &[at(1.0)]),
        ])],
    );
    let update = write(
        dir,
        "Update.esm",
        &["Skyrim.esm"],
        &[refs(&[
            record(b"REFR", 0x30, 0x800, &[at(1.0)]),
            record(b"REFR", 0x31, 0, &[at(1.0), sub(b"XSCL", &2f32.to_le_bytes())]),
            record(b"REFR", 0x32, 0, &[at(2.0)]),
        ])],
    );
    let later = write(
        dir,
        "Mod.esp",
        &["Skyrim.esm"],
        &[refs(&[
            record(b"REFR", 0x30, 0, &[at(1.0)]),
            record(b"REFR", 0x31, 0, &[at(5.0)]),
            record(b"REFR", 0x32, 0, &[at(3.0)]),
        ])],
    );
    // Its ids are its own: its first master isn't Skyrim.esm.
    let other = write(dir, "Other.esp", &["Update.esm"], &[refs(&[record(b"REFR", 0x30, 0, &[at(9.0)])])]);
    let mut flags = Vec::new();
    let (undone, seams) = compare(&[skyrim, update, later, other], &official(), &mut flags);
    let got: Vec<(&str, &[String])> = undone.iter().map(|u| (u.record.as_str(), u.fields.as_slice())).collect();
    assert_eq!(
        got,
        [
            ("REFR Skyrim.esm:000030", &["FLAG (deleted or disabled)".to_owned()][..]),
            ("REFR Skyrim.esm:000031", &["XSCL (size)".to_owned()][..]),
        ]
    );
    assert!(seams.is_empty() && flags.is_empty());
}

#[test]
fn what_the_creation_kit_makes_by_itself_is_no_change() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let plugin = |name: &str, masters: &[&str], made: u8, sound: u8| {
        let place = |flags: u8| [0, 0, 0, 0, 0, 0, 0, 0, flags, 0, 0, 0];
        let cell = record(b"CELL", 0x40, 0, &[sub(b"XCLC", &place(made)), sub(b"XCAS", &[sound, 0, 0, 0])]);
        let location =
            record(b"LCTN", 0x41, 0, &[sub(b"ACPR", &[made]), sub(b"LCEP", &[made]), sub(b"FNAM", &[sound])]);
        let tree = record(b"TREE", 0x42, 0, &[sub(b"OBND", &[made]), sub(b"MODT", &[made]), sub(b"SNAM", &[sound])]);
        write(dir, name, masters, &[group(*b"CELL", 0, &[cell, location, tree].concat())])
    };
    let all = [
        plugin("Skyrim.esm", &[], 0, 1),
        plugin("Update.esm", &["Skyrim.esm"], 1, 2),
        plugin("Mod.esp", &["Skyrim.esm"], 0, 1),
    ];
    let (undone, _) = compare(&all, &official(), &mut Vec::new());
    let got: Vec<&str> = undone.iter().flat_map(|u| u.fields.iter().map(String::as_str)).collect();
    assert_eq!(got, ["XCAS (sound)", "FNAM", "SNAM"]);
}

#[test]
fn a_broken_plugin_is_named_and_the_rest_is_read() {
    let tmp = tempfile::tempdir().unwrap();
    let skyrim = write(tmp.path(), "Skyrim.esm", &[], &[]);
    let broken = tmp.path().join("Broken.esp");
    std::fs::write(&broken, "x").unwrap();
    let mut flags = Vec::new();
    let got = compare(&[skyrim, ("Broken.esp".into(), broken)], &official(), &mut flags);
    assert_eq!(got, (vec![], vec![]));
    assert!(flags[0].message.contains("Couldn't read Broken.esp"), "{flags:?}");
}

#[test]
fn an_angle_a_whole_turn_away_is_the_same_placement() {
    let place = |x: f32, angle: f32| {
        let bytes: Vec<u8> = [x, 0.0, 0.0, 0.0, angle, 0.0].iter().flat_map(|f: &f32| f.to_le_bytes()).collect();
        [24u32.to_le_bytes().to_vec(), bytes].concat()
    };
    let same = |a: Vec<u8>, b: Vec<u8>| same(b"REFR", b"DATA", Some(&a), Some(&b));
    assert!(same(place(10.0, -0.03), place(10.2, TAU - 0.03)));
    assert!(same(place(10.0, 0.001), place(10.0, TAU - 0.001)));
    assert!(!same(place(10.0, 0.0), place(10.0, 0.1)));
    assert!(!same(place(10.0, 0.0), place(14.0, 0.0)));
    // Only a reference's placement is read that way.
    assert!(!super::same(b"CELL", b"DATA", Some(&place(10.0, 0.0)), Some(&place(10.2, 0.0))));
    assert!(!super::same(b"REFR", b"DATA", None, Some(&place(10.0, 0.0))));
}

#[test]
fn the_worldspaces_height_has_many_spellings() {
    assert_eq!(height(f32::MAX.to_bits()), None);
    assert_eq!(height((-2_147_483_648f32).to_bits()), None);
    assert_eq!(height((-0f32).to_bits()), height(0));
    assert_eq!(height(100f32.to_bits()), Some(100f32.to_bits()));
}
