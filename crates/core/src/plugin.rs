//! Reads a Skyrim SE plugin's header: the `TES4` record at the start of every `.esp`,
//! `.esm` and `.esl`. It holds the flags, the form version and the masters.
//!
//! It also finds a global variable (`GLOB` record) in a plugin, and writes a small plugin that changes
//! globals: the in-world test uses it to answer first-run prompts.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;

use crate::error::IoContext;
use crate::{Error, Result};

const MASTER_FLAG: u32 = 0x1;
const LIGHT_FLAG: u32 = 0x200;
const COMPRESSED_FLAG: u32 = 0x0004_0000;
const DELETED_FLAG: u32 = 0x20;
/// A real header is a few KB. This only stops a broken file from making us read a lot.
const MAX_HEADER: u32 = 1 << 20;
/// Records and groups start with 24 bytes in Skyrim SE.
const HEADER_LEN: usize = 24;
/// Skyrim SE's form version.
const FORM_VERSION: u16 = 44;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    /// ESM flag, or the `.esm` extension.
    pub master: bool,
    /// ESL flag, or the `.esl` extension: it takes no full load order slot.
    pub light: bool,
    /// 44 is Skyrim SE's. 43 is the old Skyrim format.
    pub form_version: u16,
    /// 1.70, or 1.71 for plugins made with the Anniversary Edition's Creation Kit (they need BEES).
    pub version: f32,
    pub masters: Vec<String>,
}

pub fn is_plugin(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["esp", "esm", "esl"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn read_header(path: &Path) -> Result<Header> {
    let bad = |why: &str| Error::Other(format!("{} isn't a valid plugin: {why}", path.display()));
    let mut file = std::fs::File::open(path).at(path)?;
    let mut record = [0u8; 24];
    file.read_exact(&mut record).map_err(|_| bad("too short"))?;
    if &record[0..4] != b"TES4" {
        return Err(bad("no TES4 header"));
    }
    let size = u32::from_le_bytes(record[4..8].try_into().unwrap());
    if size > MAX_HEADER {
        return Err(bad("header too large"));
    }
    let flags = u32::from_le_bytes(record[8..12].try_into().unwrap());
    let form_version = u16::from_le_bytes(record[20..22].try_into().unwrap());
    let mut data = vec![0u8; size as usize];
    file.read_exact(&mut data).map_err(|_| bad("header cut short"))?;

    let ext = |x: &str| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(x));
    let mut header = Header {
        master: flags & MASTER_FLAG != 0 || ext("esm"),
        light: flags & LIGHT_FLAG != 0 || ext("esl"),
        form_version,
        version: 0.0,
        masters: Vec::new(),
    };
    let whole = each_field(&data, |kind, field| match kind {
        b"HEDR" if field.len() >= 4 => header.version = f32::from_le_bytes(field[0..4].try_into().unwrap()),
        b"MAST" => header.masters.push(zstring(field)),
        _ => {}
    });
    if !whole {
        return Err(bad("field cut short"));
    }
    Ok(header)
}

/// Call `f` with each field of a record's data. False when the last field is cut short.
fn each_field(data: &[u8], mut f: impl FnMut(&[u8], &[u8])) -> bool {
    let mut at = 0;
    // An `XXXX` field holds the size of the next one, when that is over 64 KB (USSEP's ONAM).
    let mut big: Option<usize> = None;
    while at + 6 <= data.len() {
        let kind = &data[at..at + 4];
        let len = big.take().unwrap_or(u16::from_le_bytes([data[at + 4], data[at + 5]]) as usize);
        let Some(field) = data.get(at + 6..at + 6 + len) else { return false };
        match kind {
            b"XXXX" if len == 4 => big = Some(u32::from_le_bytes(field.try_into().unwrap()) as usize),
            _ => f(kind, field),
        }
        at += 6 + len;
    }
    true
}

fn zstring(field: &[u8]) -> String {
    field.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

/// The types of the plugin's top-level groups, in file order. Skips from one to the next: quick on any size.
pub(crate) fn top_groups(path: &Path) -> Result<Vec<[u8; 4]>> {
    let bad = |why: &str| Error::Other(format!("{} isn't a valid plugin: {why}", path.display()));
    let mut file = std::fs::File::open(path).at(path)?;
    let len = file.metadata().at(path)?.len();
    let mut head = [0u8; HEADER_LEN];
    file.read_exact(&mut head).map_err(|_| bad("too short"))?;
    if &head[0..4] != b"TES4" {
        return Err(bad("no TES4 header"));
    }
    let size = |head: &[u8]| u32::from_le_bytes(head[4..8].try_into().unwrap()) as u64;
    let mut at = HEADER_LEN as u64 + size(&head);
    let mut groups = Vec::new();
    while at < len {
        file.seek(SeekFrom::Start(at)).at(path)?;
        file.read_exact(&mut head).map_err(|_| bad("a group cut short"))?;
        // A group's size counts its own header.
        if &head[0..4] != b"GRUP" || size(&head) < HEADER_LEN as u64 {
            return Err(bad("no group where one must start"));
        }
        groups.push(head[8..12].try_into().unwrap());
        at += size(&head);
    }
    Ok(groups)
}

/// One record of a plugin, from its 24-byte header: enough to tell which plugins change the same
/// record. The record's data is never read (it may be compressed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordRef {
    /// The plugin that made the record: an index into the masters, or the number of masters for
    /// the plugin itself.
    pub origin: usize,
    /// The record's object id in that plugin (the form id without its top byte).
    pub id: u32,
    pub signature: [u8; 4],
}

/// Call `f` with every record of the plugin at `path` (its header aside), in file order, and
/// return its masters. Groups are walked, not skipped, so cells' references and navmeshes count.
pub fn each_record(path: &Path, mut f: impl FnMut(RecordRef)) -> Result<Vec<String>> {
    walk_records(
        path,
        |r| {
            f(r);
            false
        },
        |_, _| {},
    )
}

/// A record's data, for [`walk_records`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordData {
    /// The header's flags: deleted, disabled at the start…
    pub flags: u32,
    /// The worldspace the record is in, as the plugin has its form id. None outside worldspaces.
    pub world: Option<u32>,
    /// The cell the record is placed in, the same way. None for a cell itself.
    pub cell: Option<u32>,
    /// The fields in file order, unpacked.
    pub fields: Vec<([u8; 4], Vec<u8>)>,
}

impl RecordData {
    /// The first field of this kind.
    pub fn field(&self, kind: &[u8; 4]) -> Option<&[u8]> {
        self.fields.iter().find(|(k, _)| k == kind).map(|(_, v)| v.as_slice())
    }

    /// The editor ID, when the record has one.
    pub fn editor_id(&self) -> Option<String> {
        self.field(b"EDID").map(zstring).filter(|s| !s.is_empty())
    }
}

/// [`each_record`], and the data of each record for which `want` says true goes to `f`. A record whose data can't
/// be unpacked is left out.
pub fn walk_records(
    path: &Path,
    mut want: impl FnMut(RecordRef) -> bool,
    mut f: impl FnMut(RecordRef, RecordData),
) -> Result<Vec<String>> {
    let bad = |why: &str| Error::Other(format!("{} isn't a valid plugin: {why}", path.display()));
    let masters = read_header(path)?.masters;
    let file = std::fs::File::open(path).at(path)?;
    let len = file.metadata().at(path)?.len();
    let mut r = std::io::BufReader::with_capacity(1 << 16, file);
    let mut head = [0u8; HEADER_LEN];
    r.read_exact(&mut head).map_err(|_| bad("too short"))?;
    let size = u32::from_le_bytes(head[4..8].try_into().unwrap()) as u64;
    r.seek_relative(size as i64).at(path)?;
    let mut at = HEADER_LEN as u64 + size;
    let mut world = None;
    let mut cell = None;
    while at + HEADER_LEN as u64 <= len {
        r.read_exact(&mut head).map_err(|_| bad("a record cut short"))?;
        at += HEADER_LEN as u64;
        if &head[0..4] == b"GRUP" {
            // A group's records follow its header; reading on walks into it. Kind 0 is a top-level group, kind 1
            // a worldspace's children, kinds 6, 8 and 9 a cell's, with the worldspace or the cell as the label.
            let label = u32::from_le_bytes(head[8..12].try_into().unwrap());
            match u32::from_le_bytes(head[12..16].try_into().unwrap()) {
                0 => (world, cell) = (None, None),
                1 => (world, cell) = (Some(label), None),
                6 | 8 | 9 => cell = Some(label),
                _ => {}
            }
            continue;
        }
        let size = u32::from_le_bytes(head[4..8].try_into().unwrap()) as u64;
        let form_id = u32::from_le_bytes(head[12..16].try_into().unwrap());
        if at + size > len {
            return Err(bad("the last record is cut short"));
        }
        at += size;
        let record = RecordRef {
            origin: ((form_id >> 24) as usize).min(masters.len()),
            id: form_id & 0x00FF_FFFF,
            signature: head[0..4].try_into().unwrap(),
        };
        if form_id == 0 || !want(record) {
            r.seek_relative(size as i64).at(path)?;
            continue;
        }
        let mut data = vec![0u8; size as usize];
        r.read_exact(&mut data).map_err(|_| bad("a record cut short"))?;
        let flags = u32::from_le_bytes(head[8..12].try_into().unwrap());
        if flags & COMPRESSED_FLAG != 0 {
            // The unpacked size comes first.
            let mut unpacked = Vec::new();
            let packed = data.get(4..).unwrap_or_default();
            if flate2::read::ZlibDecoder::new(packed).read_to_end(&mut unpacked).is_err() {
                continue;
            }
            data = unpacked;
        }
        let mut fields = Vec::new();
        each_field(&data, |kind, field| fields.push((kind.try_into().unwrap(), field.to_vec())));
        let cell = cell.filter(|_| &record.signature != b"CELL");
        f(record, RecordData { flags, world, cell, fields });
    }
    if at != len {
        return Err(bad("the last record is cut short"));
    }
    Ok(masters)
}

/// A global variable: a `GLOB` record.
#[derive(Debug, Clone, PartialEq)]
pub struct Global {
    /// As the plugin has it: the top byte is an index into its masters, or past them for the plugin itself.
    pub form_id: u32,
    /// `s` (short), `l` (long) or `f` (float).
    pub kind: u8,
}

/// The global `editor_id` (case ignored) that the plugin at `path` defines or changes. Only the top-level
/// `GLOB` group is read; the other groups are skipped.
pub fn find_global(path: &Path, editor_id: &str) -> Result<Option<Global>> {
    let bad = |why: &str| Error::Other(format!("{} isn't a valid plugin: {why}", path.display()));
    let mut file = std::fs::File::open(path).at(path)?;
    let mut head = [0u8; HEADER_LEN];
    file.read_exact(&mut head).map_err(|_| bad("too short"))?;
    if &head[0..4] != b"TES4" {
        return Err(bad("no TES4 header"));
    }
    let size = u32::from_le_bytes(head[4..8].try_into().unwrap());
    file.seek(SeekFrom::Current(i64::from(size))).at(path)?;
    loop {
        let mut group = [0u8; HEADER_LEN];
        if file.read_exact(&mut group).is_err() {
            return Ok(None);
        }
        if &group[0..4] != b"GRUP" {
            return Err(bad("a record outside a group"));
        }
        let size = u32::from_le_bytes(group[4..8].try_into().unwrap()) as usize;
        let body = size.checked_sub(HEADER_LEN).ok_or_else(|| bad("a group too small"))?;
        if &group[8..12] != b"GLOB" {
            file.seek(SeekFrom::Current(body as i64)).at(path)?;
            continue;
        }
        let mut data = vec![0u8; body];
        file.read_exact(&mut data).map_err(|_| bad("a group cut short"))?;
        return Ok(global_in(&data, editor_id));
    }
}

fn global_in(group: &[u8], editor_id: &str) -> Option<Global> {
    let mut at = 0;
    while at + HEADER_LEN <= group.len() {
        let head = &group[at..at + HEADER_LEN];
        let size = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
        let flags = u32::from_le_bytes(head[8..12].try_into().unwrap());
        let form_id = u32::from_le_bytes(head[12..16].try_into().unwrap());
        let fields = group.get(at + HEADER_LEN..at + HEADER_LEN + size)?;
        at += HEADER_LEN + size;
        if &head[0..4] != b"GLOB" || flags & COMPRESSED_FLAG != 0 {
            continue;
        }
        let (mut name, mut kind) = (String::new(), b'f');
        each_field(fields, |k, v| match k {
            b"EDID" => name = zstring(v),
            b"FNAM" if !v.is_empty() => kind = v[0],
            _ => {}
        });
        if name.eq_ignore_ascii_case(editor_id) {
            return Some(Global { form_id, kind });
        }
    }
    None
}

/// One global for [`write_globals`]: `editor_id`, defined in `master` with `form_id` as that file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalValue {
    pub master: String,
    pub form_id: u32,
    pub kind: u8,
    pub editor_id: String,
    pub value: f32,
}

/// Write a light plugin with nothing but these globals, each set to its value. Its masters are the plugins
/// that define them, so it loads after them.
pub fn write_globals(path: &Path, globals: &[GlobalValue]) -> Result<()> {
    let mut masters: Vec<&str> = Vec::new();
    for g in globals {
        if !masters.iter().any(|m| m.eq_ignore_ascii_case(&g.master)) {
            masters.push(&g.master);
        }
    }
    let mut records = Vec::new();
    for g in globals {
        let index = masters.iter().position(|m| m.eq_ignore_ascii_case(&g.master)).unwrap_or(0) as u32;
        let mut fields = Vec::new();
        push_field(&mut fields, b"EDID", format!("{}\0", g.editor_id).as_bytes());
        push_field(&mut fields, b"FNAM", &[g.kind]);
        push_field(&mut fields, b"FLTV", &g.value.to_le_bytes());
        push_record(&mut records, b"GLOB", 0, (index << 24) | (g.form_id & 0x00FF_FFFF), &fields);
    }
    let mut out = Vec::new();
    push_header(&mut out, LIGHT_FLAG, globals.len() as u32 + 1, &masters);
    push_group(&mut out, b"GLOB", &records);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    std::fs::write(path, out).at(path)
}

/// Where a record sits in a plugin's bytes.
struct Place {
    at: usize,
    end: usize,
    /// The groups around it, the outermost first: where each starts and ends.
    groups: Vec<(usize, usize)>,
    flags: u32,
}

fn find_record(bytes: &[u8], form_id: u32) -> Option<Place> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().unwrap()));
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut at = HEADER_LEN + number(4)? as usize;
    loop {
        groups.retain(|(_, end)| at < *end);
        let size = number(at + 4)? as usize;
        if bytes.get(at..at + 4)? == b"GRUP" {
            groups.push((at, at + size));
            at += HEADER_LEN;
            continue;
        }
        let end = at + HEADER_LEN + size;
        if number(at + 12)? == form_id {
            return (end <= bytes.len()).then(|| Place { at, end, groups, flags: number(at + 8).unwrap_or(0) });
        }
        at = end;
    }
}

/// The plugin with `new` in the place of the record, and its groups' sizes right again.
fn put_record(bytes: &[u8], place: &Place, new: &[u8]) -> Vec<u8> {
    let (mut at, mut end) = (place.at, place.end);
    let mut groups = place.groups.clone();
    if new.is_empty() {
        // A group left with nothing in it goes too.
        while let Some(&(start, stop)) = groups.last().filter(|(start, stop)| start + HEADER_LEN == at && *stop == end)
        {
            (at, end) = (start, stop);
            groups.pop();
        }
    }
    let mut out = [&bytes[..at], new, &bytes[end..]].concat();
    for (start, stop) in groups {
        let size = (stop - start + new.len() - (end - at)) as u32;
        out[start + 4..start + 8].copy_from_slice(&size.to_le_bytes());
    }
    out
}

/// The plugin in `bytes` without the `kind` field of one record, when `wrong` says so of its data. None when there's
/// nothing to change. Everything else stays as it is, byte for byte.
pub(crate) fn without_field(
    bytes: &[u8],
    form_id: u32,
    kind: &[u8; 4],
    wrong: impl Fn(&[u8]) -> bool,
) -> Option<Vec<u8>> {
    let place = find_record(bytes, form_id)?;
    let mut data = bytes[place.at + HEADER_LEN..place.end].to_vec();
    if place.flags & COMPRESSED_FLAG != 0 {
        let mut unpacked = Vec::new();
        flate2::read::ZlibDecoder::new(data.get(4..)?).read_to_end(&mut unpacked).ok()?;
        data = unpacked;
    }
    let mut record = bytes[place.at..place.at + HEADER_LEN].to_vec();
    let mut dropped = false;
    each_field(&data, |k, field| {
        if k == kind && wrong(field) {
            dropped = true;
        } else {
            push_field(&mut record, k.try_into().unwrap(), field);
        }
    });
    let size = (record.len() - HEADER_LEN) as u32;
    record[4..8].copy_from_slice(&size.to_le_bytes());
    record[8..12].copy_from_slice(&(place.flags & !COMPRESSED_FLAG).to_le_bytes());
    dropped.then(|| put_record(bytes, &place, &record))
}

/// The plugin in `bytes` without a record it has flagged as deleted. None when it has no such record.
pub(crate) fn without_deleted(bytes: &[u8], form_id: u32) -> Option<Vec<u8>> {
    let place = find_record(bytes, form_id).filter(|p| p.flags & DELETED_FLAG != 0)?;
    Some(put_record(bytes, &place, &[]))
}

/// A plugin's first record. `count`: its records and groups.
pub(crate) fn push_header(out: &mut Vec<u8>, flags: u32, count: u32, masters: &[&str]) {
    let mut header = Vec::new();
    let mut hedr = 1.7f32.to_le_bytes().to_vec();
    hedr.extend_from_slice(&count.to_le_bytes());
    // The next free object ID.
    hedr.extend_from_slice(&0x800u32.to_le_bytes());
    push_field(&mut header, b"HEDR", &hedr);
    push_field(&mut header, b"CNAM", b"Sovngarde\0");
    for m in masters {
        push_field(&mut header, b"MAST", format!("{m}\0").as_bytes());
        push_field(&mut header, b"DATA", &[0; 8]);
    }
    push_record(out, b"TES4", flags, 0, &header);
}

pub(crate) fn push_field(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(kind);
    out.extend_from_slice(&(data.len() as u16).to_le_bytes());
    out.extend_from_slice(data);
}

pub(crate) fn push_record(out: &mut Vec<u8>, kind: &[u8; 4], flags: u32, form_id: u32, fields: &[u8]) {
    out.extend_from_slice(kind);
    out.extend_from_slice(&(fields.len() as u32).to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&form_id.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&FORM_VERSION.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    out.extend_from_slice(fields);
}

/// A top-level group of `kind` records.
pub(crate) fn push_group(out: &mut Vec<u8>, kind: &[u8; 4], records: &[u8]) {
    out.extend_from_slice(b"GRUP");
    out.extend_from_slice(&((HEADER_LEN + records.len()) as u32).to_le_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(&[0; 12]);
    out.extend_from_slice(records);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A plugin with just a header: the flags, HEDR version and masters given.
    pub(crate) fn plugin_bytes(flags: u32, version: f32, masters: &[&str]) -> Vec<u8> {
        let mut fields = Vec::new();
        let mut field = |kind: &[u8], data: &[u8]| {
            fields.extend_from_slice(kind);
            fields.extend_from_slice(&(data.len() as u16).to_le_bytes());
            fields.extend_from_slice(data);
        };
        let mut hedr = version.to_le_bytes().to_vec();
        hedr.extend_from_slice(&[0; 8]);
        field(b"HEDR", &hedr);
        field(b"CNAM", b"Someone\0");
        for m in masters {
            field(b"MAST", format!("{m}\0").as_bytes());
            field(b"DATA", &[0; 8]);
        }
        let mut out = b"TES4".to_vec();
        out.extend_from_slice(&(fields.len() as u32).to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&[0; 8]);
        out.extend_from_slice(&44u16.to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(&fields);
        out
    }

    /// A light plugin with `masters`, a keyword group and a group of float globals: (FormID, editor ID).
    pub(crate) fn plugin_with_globals(masters: &[&str], globals: &[(u32, &str)]) -> Vec<u8> {
        let mut out = plugin_bytes(LIGHT_FLAG, 1.7, masters);
        let mut keyword = Vec::new();
        push_field(&mut keyword, b"EDID", b"SomeKeyword\0");
        let mut records = Vec::new();
        push_record(&mut records, b"KYWD", 0, 0x0100_0900, &keyword);
        push_group(&mut out, b"KYWD", &records);
        let mut records = Vec::new();
        for (id, name) in globals {
            let mut fields = Vec::new();
            push_field(&mut fields, b"EDID", format!("{name}\0").as_bytes());
            push_field(&mut fields, b"FNAM", b"f");
            push_field(&mut fields, b"FLTV", &0f32.to_le_bytes());
            push_record(&mut records, b"GLOB", 0, *id, &fields);
        }
        push_group(&mut out, b"GLOB", &records);
        out
    }

    /// The value of the first global in a plugin's bytes.
    pub(crate) fn first_global_value(bytes: &[u8]) -> f32 {
        let at = bytes.windows(4).position(|w| w == b"FLTV").unwrap();
        f32::from_le_bytes(bytes[at + 6..at + 10].try_into().unwrap())
    }

    #[test]
    fn finds_a_global_and_writes_a_plugin_that_changes_it() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Survival.esl");
        let globals = [(0x0100_0801, "Other"), (0x0100_0802, "Survival_PlayerHasBeenPrompted")];
        std::fs::write(&source, plugin_with_globals(&["Skyrim.esm"], &globals)).unwrap();
        let found = find_global(&source, "survival_playerhasbeenprompted").unwrap().unwrap();
        assert_eq!(found, Global { form_id: 0x0100_0802, kind: b'f' });
        assert_eq!(find_global(&source, "Missing").unwrap(), None);

        let out = dir.path().join("Test.esp");
        let value = GlobalValue {
            master: "Survival.esl".into(),
            form_id: found.form_id,
            kind: found.kind,
            editor_id: "Survival_PlayerHasBeenPrompted".into(),
            value: 1.0,
        };
        write_globals(&out, &[value]).unwrap();
        let header = read_header(&out).unwrap();
        assert!(header.light && !header.master);
        assert_eq!(header.form_version, 44);
        assert_eq!(header.masters, ["Survival.esl"]);
        // Its first master is index 0; the record keeps its own ID.
        let changed = find_global(&out, "Survival_PlayerHasBeenPrompted").unwrap().unwrap();
        assert_eq!(changed, Global { form_id: 0x0000_0802, kind: b'f' });
        assert_eq!(first_global_value(&std::fs::read(&out).unwrap()), 1.0);

        std::fs::write(&source, plugin_bytes(0, 1.7, &[])).unwrap();
        assert_eq!(find_global(&source, "Survival_PlayerHasBeenPrompted").unwrap(), None);
    }

    #[test]
    fn walks_every_record_with_its_origin() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Mod.esp");
        // 0x00…: Skyrim.esm's record; 0x01…: the plugin's own; 0x07…: a broken index counts as its own.
        let globals = [(0x0000_0801, "A"), (0x0100_0802, "B"), (0x0700_0803, "C")];
        std::fs::write(&path, plugin_with_globals(&["Skyrim.esm"], &globals)).unwrap();
        let mut seen = Vec::new();
        let masters = each_record(&path, |r| seen.push(r)).unwrap();
        assert_eq!(masters, ["Skyrim.esm"]);
        let short: Vec<(usize, u32, &[u8])> = seen.iter().map(|r| (r.origin, r.id, &r.signature[..])).collect();
        assert_eq!(
            short,
            [(1, 0x900, &b"KYWD"[..]), (0, 0x801, &b"GLOB"[..]), (1, 0x802, &b"GLOB"[..]), (1, 0x803, &b"GLOB"[..])]
        );

        let mut bytes = std::fs::read(&path).unwrap();
        bytes.truncate(bytes.len() - 3);
        std::fs::write(&path, bytes).unwrap();
        assert!(each_record(&path, |_| {}).is_err());
    }

    #[test]
    fn reads_flags_version_and_masters() {
        let dir = tempfile::tempdir().unwrap();
        let esp = dir.path().join("Mod.esp");
        std::fs::write(&esp, plugin_bytes(LIGHT_FLAG, 1.71, &["Skyrim.esm", "Update.esm"])).unwrap();
        let h = read_header(&esp).unwrap();
        assert!(h.light && !h.master);
        assert_eq!(h.form_version, 44);
        assert!((h.version - 1.71).abs() < 0.001);
        assert_eq!(h.masters, ["Skyrim.esm", "Update.esm"]);

        let esm = dir.path().join("Base.esm");
        std::fs::write(&esm, plugin_bytes(0, 1.7, &[])).unwrap();
        let h = read_header(&esm).unwrap();
        assert!(h.master && !h.light && h.masters.is_empty());

        // A field over 64 KB comes after an XXXX field with its real size, and its own size is 0.
        let mut big = plugin_bytes(0, 1.7, &["Skyrim.esm"]);
        let onam = vec![7u8; 70_000];
        let mut extra = b"XXXX".to_vec();
        extra.extend_from_slice(&4u16.to_le_bytes());
        extra.extend_from_slice(&(onam.len() as u32).to_le_bytes());
        extra.extend_from_slice(b"ONAM");
        extra.extend_from_slice(&0u16.to_le_bytes());
        extra.extend_from_slice(&onam);
        extra.extend_from_slice(b"MAST");
        extra.extend_from_slice(&11u16.to_le_bytes());
        extra.extend_from_slice(b"Update.esm\0");
        let size = u32::from_le_bytes(big[4..8].try_into().unwrap()) + extra.len() as u32;
        big[4..8].copy_from_slice(&size.to_le_bytes());
        big.extend_from_slice(&extra);
        std::fs::write(&esp, big).unwrap();
        assert_eq!(read_header(&esp).unwrap().masters, ["Skyrim.esm", "Update.esm"]);

        std::fs::write(&esp, b"TES3 not skyrim at all, sorry").unwrap();
        assert!(read_header(&esp).unwrap_err().to_string().contains("no TES4 header"));
        std::fs::write(&esp, b"TES4").unwrap();
        assert!(read_header(&esp).unwrap_err().to_string().contains("too short"));
    }
}
