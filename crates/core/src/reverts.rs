//! Changes that the load order undoes, found in the plugins' own bytes (docs/curation/CONFLICTS.md, "Undone fixes").
//!
//! A plugin carries whole records. One made from the plain game puts Skyrim.esm's old values back over the fixes
//! of the plugins before it, on purpose or not. That is how Riverwood's river got a straight seam on 2026-12-22: a
//! mod for floating plants had an old water type on two cells. [`crate::sseedit::records`] shows such losses only for
//! the records the checked mods take part in; this reads every plugin of a profile, in seconds, with no program.
//!
//! Two checks:
//! - **undone**: the game's version of a field is Skyrim.esm's, and an earlier plugin had changed it. Only records
//!   that Skyrim.esm made: there the bytes mean the same in every plugin whose first master is Skyrim.esm.
//! - **seams**: two neighboring cells with water at the same height and different water types, where Bethesda's
//!   plugins and the unofficial patch have one type, and the ground between them is under the water somewhere.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f32::consts::TAU;
use std::path::PathBuf;

use serde::Serialize;

use crate::curate::{Flag, info_flag, warn_flag};
use crate::plugin::{self, RecordData, RecordRef};
use crate::workspace::Layout;
use crate::{Error, Result, conflicts, modlist};

const GAME_MASTER: &str = "Skyrim.esm";
/// The Unofficial Skyrim Special Edition Patch: fixes, like Bethesda's own updates.
const UNOFFICIAL_PATCH: &str = "unofficial skyrim special edition patch.esp";
/// The header flags that matter in the world: deleted, and disabled at the start.
const STATE_FLAGS: u32 = 0x20 | 0x800;
/// The name [`Undone::fields`] gives those flags.
const STATE: &[u8; 4] = b"FLAG";
/// Fields the Creation Kit works out again on each save, or that only name the record.
const NOISE: [&[u8; 4]; 9] = [b"EDID", b"TVDT", b"MHDT", b"OFST", b"RNAM", b"XCLR", b"NVMI", b"OBND", b"MODT"];
/// The start of a location's lists of what stands in it: made by the Creation Kit too.
const LOCATION_LISTS: [&[u8; 2]; 3] = [b"AC", b"LC", b"RC"];
/// Cell flag: the cell has water.
const HAS_WATER: u8 = 0x02;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertReport {
    pub profile: String,
    /// Active plugins read.
    pub plugins: usize,
    /// Records with fields that are Skyrim.esm's again, counted by the plugin that put them back and the one whose
    /// change is gone. Undone fixes first (`fix`).
    pub pairs: Vec<Pair>,
    /// The records of `pairs`, one by one, in the same order.
    pub undone: Vec<Undone>,
    /// How many of `undone` were fixes of Bethesda or the unofficial patch.
    pub fixes: usize,
    pub seams: Vec<Seam>,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub plugin: String,
    pub loser: String,
    pub fix: bool,
    pub records: usize,
    /// Records by type and field, as `REFR DATA (position)`.
    pub fields: BTreeMap<String, usize>,
}

/// One record with fields that went back to Skyrim.esm's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undone {
    /// The plugin that put the old values back.
    pub plugin: String,
    /// The plugin whose change is gone.
    pub loser: String,
    /// The loser is Bethesda's or the unofficial patch.
    pub fix: bool,
    /// As `CELL Skyrim.esm:009732`.
    pub record: String,
    /// Its editor ID, and a cell's place in its worldspace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The fields, by their four letters, with a plain name for the common ones.
    pub fields: Vec<String>,
}

/// Two neighboring cells whose water doesn't match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seam {
    /// The worldspace's editor ID, or its form id.
    pub world: String,
    pub cells: [CellWater; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellWater {
    pub x: i32,
    pub y: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The water type's editor ID, or its form id.
    pub water: String,
    /// The plugin whose version of the cell the game uses.
    pub plugin: String,
}

/// A record's fields, joined by kind.
type Fields = BTreeMap<[u8; 4], Vec<u8>>;
/// A form anywhere in the load order: the plugin that made it, in lowercase, and its object id there.
type Form = (String, u32);

/// One plugin's water in a cell.
#[derive(Debug, Clone, PartialEq)]
struct Water {
    plugin: usize,
    name: Option<String>,
    on: bool,
    /// None: the worldspace's own height.
    height: Option<u32>,
    /// None: the worldspace's own water.
    kind: Option<Form>,
}

#[derive(Default)]
struct Cell {
    world: Option<Form>,
    grid: Option<(i32, i32)>,
    versions: Vec<Water>,
    /// The game's version of the ground.
    ground: Option<Ground>,
}

/// The lowest ground on each side of a cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ground {
    west: f32,
    east: f32,
    south: f32,
    north: f32,
}

/// A worldspace's own water, for the cells that name none.
#[derive(Default)]
struct WorldWater {
    kind: Option<Form>,
    height: Option<f32>,
}

/// Read every active plugin of `profile` (an MO2 profile's name).
pub fn check(layout: &Layout, profile: &str) -> Result<RevertReport> {
    let dir = layout.mo2().join("profiles").join(profile);
    if !crate::manifest::is_safe_name(profile) || !dir.join("modlist.txt").is_file() {
        return Err(Error::Precondition(format!("There's no {profile} profile in this workspace's MO2.")));
    }
    let sources = conflicts::sources(layout, &dir);
    let mut flags = Vec::new();
    let mut plugins: Vec<(String, PathBuf)> = Vec::new();
    for name in conflicts::load_order(layout, &dir) {
        match sources.iter().rev().map(|s| s.dir.join(&name)).find(|p| p.is_file()) {
            Some(path) => plugins.push((name, path)),
            None => flags.push(warn_flag(format!("{name} is active, but no enabled mod has it."))),
        }
    }
    let official: HashSet<String> = modlist::primary_plugins(layout)
        .into_iter()
        .chain(modlist::creation_club_extras(layout))
        .map(|p| p.to_ascii_lowercase())
        .chain([UNOFFICIAL_PATCH.to_owned()])
        .collect();
    let (undone, seams) = compare(&plugins, &official, &mut flags);
    let fixes = undone.iter().filter(|u| u.fix).count();
    if !seams.is_empty() {
        flags.push(warn_flag(
            "Water seams show as a straight line across a river or lake. Give the plugin with the right water a LOOT \
             rule to load later (modlist/loot/userlist.yaml), or look at the place in the game first.",
        ));
    }
    if fixes > 0 {
        flags.push(info_flag(
            "An undone fix is a lead: some mods set the old value on purpose. Fix the ones that matter with the load \
             order or a patch.",
        ));
    }
    let pairs = pairs(&undone);
    Ok(RevertReport { profile: profile.to_owned(), plugins: plugins.len(), pairs, undone, fixes, seams, flags })
}

fn pairs(undone: &[Undone]) -> Vec<Pair> {
    let mut out: Vec<Pair> = Vec::new();
    for u in undone {
        if out.last().is_none_or(|p| p.plugin != u.plugin || p.loser != u.loser) {
            let (plugin, loser) = (u.plugin.clone(), u.loser.clone());
            out.push(Pair { plugin, loser, fix: u.fix, records: 0, fields: BTreeMap::new() });
        }
        if let Some(pair) = out.last_mut() {
            pair.records += 1;
            for field in &u.fields {
                *pair.fields.entry(format!("{} {field}", &u.record[..4])).or_default() += 1;
            }
        }
    }
    out
}

/// Both checks on `plugins`, in load order. `official`: whose changes count as fixes, in lowercase.
fn compare(
    plugins: &[(String, PathBuf)],
    official: &HashSet<String>,
    flags: &mut Vec<Flag>,
) -> (Vec<Undone>, Vec<Seam>) {
    let Some(base) = plugins.iter().position(|(n, _)| n.eq_ignore_ascii_case(GAME_MASTER)) else {
        flags.push(warn_flag(format!("{GAME_MASTER} isn't in the load order: nothing to compare with.")));
        return (Vec::new(), Vec::new());
    };
    let is_official = |i: usize| official.contains(&plugins[i].0.to_ascii_lowercase());

    // Skyrim.esm's records that at least two later plugins change: with one, nothing is undone.
    let mut touched: HashMap<u32, usize> = HashMap::new();
    let mut readable = vec![true; plugins.len()];
    for (i, (name, path)) in plugins.iter().enumerate().filter(|(i, _)| *i != base) {
        let first = plugin::read_header(path).map(|h| h.masters);
        let from_game = first.as_ref().is_ok_and(|m| m.first().is_some_and(|m| m.eq_ignore_ascii_case(GAME_MASTER)));
        let read = plugin::each_record(path, |r| {
            if from_game && r.origin == 0 {
                *touched.entry(r.id).or_default() += 1;
            }
        });
        if let Err(e) = read {
            readable[i] = false;
            flags.push(warn_flag(format!("Couldn't read {name}: {e}")));
        }
    }
    touched.retain(|_, count| *count > 1);

    let mut original: HashMap<u32, (RecordRef, Fields, Option<String>)> = HashMap::new();
    let mut versions: HashMap<u32, Vec<(usize, Fields)>> = HashMap::new();
    let mut cells: HashMap<Form, Cell> = HashMap::new();
    let mut names: HashMap<Form, String> = HashMap::new();
    let mut worlds: HashMap<Form, WorldWater> = HashMap::new();
    for (i, (name, path)) in plugins.iter().enumerate().filter(|(i, _)| readable[*i]) {
        let masters = plugin::read_header(path).map(|h| h.masters).unwrap_or_default();
        let from_game = i == base || masters.first().is_some_and(|m| m.eq_ignore_ascii_case(GAME_MASTER));
        let form = |raw: u32| -> Form {
            let owner = masters.get((raw >> 24) as usize).unwrap_or(name);
            (owner.to_ascii_lowercase(), raw & 0x00FF_FFFF)
        };
        let compared = |r: &RecordRef| from_game && r.origin == 0 && touched.contains_key(&r.id);
        let read = plugin::walk_records(
            path,
            |r| matches!(&r.signature, b"CELL" | b"WRLD" | b"WATR" | b"LAND") || compared(&r),
            |r, data| {
                let id: Form = (masters.get(r.origin).unwrap_or(name).to_ascii_lowercase(), r.id);
                match &r.signature {
                    b"WATR" | b"WRLD" => {
                        if let Some(editor_id) = data.editor_id() {
                            names.insert(id.clone(), editor_id);
                        }
                        if &r.signature == b"WRLD" {
                            let own = worlds.entry(id).or_default();
                            own.kind = u32_field(&data, b"NAM2").map(form).or(own.kind.take());
                            // The default ground's height, then the water's.
                            let height = data.field(b"DNAM").and_then(|d| d.get(4..8));
                            own.height = height.map(|h| f32::from_le_bytes(h.try_into().unwrap())).or(own.height);
                        }
                    }
                    b"LAND" => {
                        if let (Some(cell), Some(ground)) = (data.cell, ground(&data)) {
                            cells.entry(form(cell)).or_default().ground = Some(ground);
                        }
                    }
                    b"CELL" => {
                        if let Some(world) = data.world {
                            let cell = cells.entry(id).or_default();
                            cell.world = Some(form(world));
                            cell.grid = grid(&data).or(cell.grid);
                            cell.versions.push(water(i, &data, &form));
                        }
                    }
                    _ => {}
                }
                if compared(&r) {
                    if i == base {
                        original.insert(r.id, (r, fields(&r.signature, &data), label(&data)));
                    } else {
                        versions.entry(r.id).or_default().push((i, fields(&r.signature, &data)));
                    }
                }
            },
        );
        if let Err(e) = read {
            flags.push(warn_flag(format!("Couldn't read all of {name}: {e}")));
        }
    }

    let mut undone = Vec::new();
    for (id, (record, first, label)) in &original {
        let Some(versions) = versions.get(id) else { continue };
        // By the plugin that put the old value back, and the one it came from.
        let mut found: BTreeMap<(usize, usize), Vec<String>> = BTreeMap::new();
        let kinds: HashSet<&[u8; 4]> = first.keys().chain(versions.iter().flat_map(|(_, f)| f.keys())).collect();
        for kind in kinds {
            let old = |f: &Fields| same(&record.signature, kind, f.get(kind), first.get(kind));
            if versions.last().is_none_or(|(_, last)| !old(last)) {
                continue;
            }
            // The last plugin with another value, and the next one, which put the old value back.
            let Some(at) = versions.iter().rposition(|(_, f)| !old(f)) else { continue };
            found.entry((versions[at + 1].0, versions[at].0)).or_default().push(field_name(&record.signature, kind));
        }
        for ((plugin, loser), mut fields) in found {
            // Bethesda's plugins undoing each other is the game as it is.
            if is_official(plugin) {
                continue;
            }
            fields.sort();
            undone.push(Undone {
                plugin: plugins[plugin].0.clone(),
                loser: plugins[loser].0.clone(),
                fix: is_official(loser),
                record: format!("{} {GAME_MASTER}:{id:06X}", String::from_utf8_lossy(&record.signature)),
                name: label.clone(),
                fields,
            });
        }
    }
    undone.sort_by(|a, b| (!a.fix, &a.plugin, &a.loser, &a.record).cmp(&(!b.fix, &b.plugin, &b.loser, &b.record)));
    (undone, seams(plugins, &is_official, &cells, &names, &worlds))
}

/// Neighbors with one water in Bethesda's version of the world and two in the game's, where it shows: the ground on
/// the line between them is under the water somewhere. Ground that isn't known counts as under it.
fn seams(
    plugins: &[(String, PathBuf)],
    is_official: &dyn Fn(usize) -> bool,
    cells: &HashMap<Form, Cell>,
    names: &HashMap<Form, String>,
    worlds: &HashMap<Form, WorldWater>,
) -> Vec<Seam> {
    let by_place: HashMap<(&Form, i32, i32), &Cell> =
        cells.values().filter_map(|c| Some(((c.world.as_ref()?, c.grid?.0, c.grid?.1), c))).collect();
    let text = |form: Option<&Form>| match form {
        Some(f) => names.get(f).cloned().unwrap_or_else(|| format!("{}:{:06X}", f.0, f.1)),
        None => "none".to_owned(),
    };
    let mut out = Vec::new();
    for (&(world, x, y), cell) in &by_place {
        let kind = |w: &Water| w.kind.clone().or_else(|| worlds.get(world)?.kind.clone());
        for (nx, ny) in [(x + 1, y), (x, y + 1)] {
            let Some(next) = by_place.get(&(world, nx, ny)) else { continue };
            let last = |c: &Cell| c.versions.last().cloned();
            let bethesda = |c: &Cell| c.versions.iter().rfind(|w| is_official(w.plugin)).cloned();
            let (Some(a), Some(b), Some(a0), Some(b0)) = (last(cell), last(next), bethesda(cell), bethesda(next))
            else {
                continue;
            };
            let line = if nx > x {
                [cell.ground.map(|g| g.east), next.ground.map(|g| g.west)]
            } else {
                [cell.ground.map(|g| g.north), next.ground.map(|g| g.south)]
            };
            let water = a.height.map(f32::from_bits).or_else(|| worlds.get(world)?.height);
            if water.is_some_and(|water| line.iter().all(|side| side.is_some_and(|ground| ground >= water))) {
                continue;
            }
            let level = |a: &Water, b: &Water| a.on && b.on && a.height == b.height;
            if level(&a, &b) && level(&a0, &b0) && kind(&a) != kind(&b) && kind(&a0) == kind(&b0) {
                let side = |w: &Water, x, y| CellWater {
                    x,
                    y,
                    name: w.name.clone(),
                    water: text(kind(w).as_ref()),
                    plugin: plugins[w.plugin].0.clone(),
                };
                out.push(Seam { world: text(Some(world)), cells: [side(&a, x, y), side(&b, nx, ny)] });
            }
        }
    }
    let place = |s: &Seam| (s.world.clone(), s.cells[0].x, s.cells[0].y, s.cells[1].x, s.cells[1].y);
    out.sort_by_key(place);
    out
}

fn u32_field(data: &RecordData, kind: &[u8; 4]) -> Option<u32> {
    Some(u32::from_le_bytes(data.field(kind)?.get(..4)?.try_into().ok()?))
}

/// An outdoor cell's place in its worldspace.
fn grid(data: &RecordData) -> Option<(i32, i32)> {
    let field = data.field(b"XCLC")?;
    let at = |i: usize| Some(i32::from_le_bytes(field.get(i..i + 4)?.try_into().ok()?));
    Some((at(0)?, at(4)?))
}

/// The ground's heights: a start, then 33 rows of 33 steps, from the south-west corner. A row's first step counts
/// from the row before it, the others from their neighbor.
fn ground(data: &RecordData) -> Option<Ground> {
    const SIDE: usize = 33;
    let field = data.field(b"VHGT")?;
    let mut start = f32::from_le_bytes(field.get(..4)?.try_into().ok()?);
    let steps = field.get(4..4 + SIDE * SIDE)?;
    let mut out = Ground { west: f32::MAX, east: f32::MAX, south: f32::MAX, north: f32::MAX };
    for (y, row) in steps.as_chunks::<SIDE>().0.iter().enumerate() {
        start += f32::from(row[0] as i8);
        let mut at = start;
        for (x, step) in row.iter().enumerate() {
            if x > 0 {
                at += f32::from(*step as i8);
            }
            let height = at * 8.0;
            for (on, side) in [
                (x == 0, &mut out.west),
                (x == SIDE - 1, &mut out.east),
                (y == 0, &mut out.south),
                (y == SIDE - 1, &mut out.north),
            ] {
                if on {
                    *side = side.min(height);
                }
            }
        }
    }
    Some(out)
}

fn water(plugin: usize, data: &RecordData, form: &dyn Fn(u32) -> Form) -> Water {
    Water {
        plugin,
        name: data.editor_id(),
        on: data.field(b"DATA").and_then(|d| d.first()).is_some_and(|flags| flags & HAS_WATER != 0),
        height: u32_field(data, b"XCLW").and_then(height),
        kind: u32_field(data, b"XCWT").filter(|raw| *raw != 0).map(form),
    }
}

/// A cell's water height, as bits. None for the values that mean "the worldspace's height".
fn height(bits: u32) -> Option<u32> {
    let value = f32::from_bits(bits);
    // -0 and 0 are one height.
    (value.is_finite() && value.abs() < 1.0e9).then_some(if value == 0.0 { 0 } else { bits })
}

/// The record's fields by kind. Repeated fields are joined, each with its length, so a moved border shows.
fn fields(record: &[u8; 4], data: &RecordData) -> Fields {
    let mut out = Fields::new();
    // The water height of a dry cell shows nowhere.
    let dry = data.field(b"DATA").and_then(|d| d.first()).is_some_and(|flags| flags & HAS_WATER == 0);
    let listed = |k: &[u8; 4]| record == b"LCTN" && LOCATION_LISTS.iter().any(|l| k.starts_with(*l));
    for (kind, value) in data.fields.iter().filter(|(k, _)| !NOISE.contains(&k) && !listed(k)) {
        // After a cell's place come flags for its ground, which the Creation Kit fills in by itself.
        let value = if kind == b"XCLC" { value.get(..8).unwrap_or(value) } else { &value[..] };
        if kind == b"XCLW" {
            if dry {
                continue;
            }
            // Two ways to write "the worldspace's height" are one value: no field.
            if let Some(bits) = value.get(..4).and_then(|v| height(u32::from_le_bytes(v.try_into().unwrap()))) {
                out.insert(*kind, bits.to_le_bytes().to_vec());
            }
            continue;
        }
        let joined = out.entry(*kind).or_default();
        joined.extend_from_slice(&(value.len() as u32).to_le_bytes());
        joined.extend_from_slice(value);
    }
    if data.flags & STATE_FLAGS != 0 {
        out.insert(*STATE, (data.flags & STATE_FLAGS).to_le_bytes().to_vec());
    }
    out
}

/// Is it the same value in the game? A placement has many spellings: the Creation Kit writes an angle as itself or a
/// whole turn away, and rounds.
fn same(record: &[u8; 4], kind: &[u8; 4], a: Option<&Vec<u8>>, b: Option<&Vec<u8>>) -> bool {
    if a == b {
        return true;
    }
    let placed = matches!(record, b"REFR" | b"ACHR") && kind == b"DATA";
    let (Some(a), Some(b)) = (a.and_then(|a| placement(a)), b.and_then(|b| placement(b))) else { return false };
    placed
        && (0..3).all(|i| (a[i] - b[i]).abs() < 1.0)
        && (3..6).all(|i| {
            let turned = (a[i] - b[i]).rem_euclid(TAU);
            turned.min(TAU - turned) < 0.01
        })
}

/// A placement's position and angles, after the length [`fields`] puts first.
fn placement(value: &[u8]) -> Option<[f32; 6]> {
    let numbers = value.get(4..28).filter(|_| value.len() == 28)?;
    let mut out = [0.0; 6];
    for (number, bytes) in out.iter_mut().zip(numbers.as_chunks::<4>().0) {
        *number = f32::from_le_bytes(*bytes);
    }
    Some(out)
}

fn label(data: &RecordData) -> Option<String> {
    match (data.editor_id(), grid(data)) {
        (Some(name), Some((x, y))) => Some(format!("{name} ({x},{y})")),
        (None, Some((x, y))) => Some(format!("({x},{y})")),
        (name, None) => name,
    }
}

fn field_name(record: &[u8; 4], kind: &[u8; 4]) -> String {
    let plain = match (record, kind) {
        (_, k) if k == STATE => "deleted or disabled",
        (b"CELL", b"XCWT") => "water type",
        (b"CELL", b"XCLW") => "water height",
        (b"CELL", b"XCLL") => "lighting",
        (b"CELL", b"LTMP") => "lighting template",
        (b"CELL", b"XCIM") => "image space",
        (b"CELL", b"XLCN") => "location",
        (b"CELL", b"XCMO") => "music",
        (b"CELL", b"XCAS") => "sound",
        (b"REFR" | b"ACHR", b"DATA") => "position",
        (b"REFR" | b"ACHR", b"NAME") => "object",
        (b"REFR", b"XSCL") => "size",
        (b"REFR", b"XESP") => "enable parent",
        (b"NAVM", b"NVNM") => "navmesh",
        (_, b"VMAD") => "scripts",
        (_, b"MODL") => "model",
        (_, b"KWDA") => "keywords",
        (_, b"CTDA") => "conditions",
        // Some kinds start with a control character.
        _ => return kind.escape_ascii().to_string(),
    };
    format!("{} ({plain})", kind.escape_ascii())
}

#[cfg(test)]
mod tests;
