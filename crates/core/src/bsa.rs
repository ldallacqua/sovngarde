//! Reads Skyrim SE archives (`.bsa`, versions 104 and 105). [`list`] reads only the tables at the start, never the
//! file data: [`crate::conflicts`] uses it to see which files a BSA would replace. [`extract`] takes a few files out.

use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::IoContext;
use crate::{Error, Result};

const INCLUDE_DIRECTORY_NAMES: u32 = 0x1;
const INCLUDE_FILE_NAMES: u32 = 0x2;
/// Files are compressed, but the ones whose size carries [`OTHER_WAY`].
const COMPRESSED: u32 = 0x4;
/// Each file's data starts with its own path.
const EMBEDDED_NAMES: u32 = 0x100;
const OTHER_WAY: u32 = 0x4000_0000;
/// No file of the game comes near this. It stops a broken archive from making us allocate a lot.
const MAX_FILE: u32 = 1 << 30;
/// Skyrim's biggest archives hold about 100,000 files. This stops a broken one from making us
/// allocate a lot.
const MAX_ENTRIES: u32 = 4_000_000;
const MAX_NAMES_LEN: u32 = 256 << 20;

/// The archive's files, as `folder\file` in lowercase with backslashes.
pub fn list(path: &Path) -> Result<Vec<String>> {
    Ok(entries(path)?.files.into_iter().map(|f| f.name).collect())
}

struct Entries {
    version: u32,
    flags: u32,
    files: Vec<Entry>,
}

struct Entry {
    name: String,
    /// As stored: [`OTHER_WAY`] is still in it.
    size: u32,
    offset: u32,
}

fn entries(path: &Path) -> Result<Entries> {
    let bad = |why: &str| Error::Other(format!("{} isn't a Skyrim SE archive: {why}", path.display()));
    let file = std::fs::File::open(path).at(path)?;
    let mut r = BufReader::with_capacity(1 << 16, file);
    let mut header = [0u8; 36];
    r.read_exact(&mut header).map_err(|_| bad("too short"))?;
    if &header[0..4] != b"BSA\0" {
        return Err(bad("no BSA header"));
    }
    let at = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let (version, folder_offset, flags, folders, files, names_len) = (at(4), at(8), at(12), at(16), at(20), at(28));
    if !matches!(version, 104 | 105) {
        return Err(bad(&format!("version {version}, not 104 or 105")));
    }
    if folders > MAX_ENTRIES || files > MAX_ENTRIES || names_len > MAX_NAMES_LEN {
        return Err(bad("tables too large"));
    }
    if flags & INCLUDE_FILE_NAMES == 0 {
        return Err(bad("it doesn't store file names"));
    }
    // Folder records: hash (8), file count (4), then the offset: 4 bytes in 104, 4 of padding and 8 in 105.
    let record = if version == 105 { 24 } else { 16 };
    r.seek(SeekFrom::Start(folder_offset as u64)).at(path)?;
    let mut counts = Vec::with_capacity(folders as usize);
    let mut buf = vec![0u8; record];
    for _ in 0..folders {
        r.read_exact(&mut buf).map_err(|_| bad("folder table cut short"))?;
        counts.push(u32::from_le_bytes(buf[8..12].try_into().unwrap()));
    }
    if counts.iter().map(|c| *c as u64).sum::<u64>() != files as u64 {
        return Err(bad("the folders' file counts don't add up"));
    }
    // File record blocks: each folder's name (a length byte, then the name with its null), then
    // its file records (16 bytes each).
    let mut dirs = Vec::with_capacity(folders as usize);
    for count in counts {
        let mut name = String::new();
        if flags & INCLUDE_DIRECTORY_NAMES != 0 {
            let mut len = [0u8; 1];
            r.read_exact(&mut len).map_err(|_| bad("folder name cut short"))?;
            let mut raw = vec![0u8; len[0] as usize];
            r.read_exact(&mut raw).map_err(|_| bad("folder name cut short"))?;
            name = latin1(raw.split(|b| *b == 0).next().unwrap_or_default());
        }
        // A hash (8), then the size and the place.
        let mut raw = vec![0u8; count as usize * 16];
        r.read_exact(&mut raw).map_err(|_| bad("file table cut short"))?;
        let at = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
        let places: Vec<(u32, u32)> = (0..count as usize).map(|i| (at(i * 16 + 8), at(i * 16 + 12))).collect();
        dirs.push((name, places));
    }
    let mut raw = vec![0u8; names_len as usize];
    r.read_exact(&mut raw).map_err(|_| bad("file names cut short"))?;
    let mut names = raw.split(|b| *b == 0).map(latin1);
    let mut out = Vec::with_capacity(files as usize);
    for (dir, places) in dirs {
        for (size, offset) in places {
            let name = names.next().ok_or_else(|| bad("fewer file names than files"))?;
            let full = if dir.is_empty() { name } else { format!("{dir}\\{name}") };
            out.push(Entry { name: full.to_ascii_lowercase().replace('/', "\\"), size, offset });
        }
    }
    Ok(Entries { version, flags, files: out })
}

/// Give `f` the name and data of each file `want` says true for. Skyrim SE's own archives are version 105.
pub fn extract(
    path: &Path,
    mut want: impl FnMut(&str) -> bool,
    mut f: impl FnMut(&str, Vec<u8>) -> Result<()>,
) -> Result<()> {
    let bad = |why: String| Error::Other(format!("{}: {why}", path.display()));
    let archive = entries(path)?;
    let mut file = std::fs::File::open(path).at(path)?;
    for entry in archive.files.iter().filter(|e| want(&e.name)) {
        if archive.version != 105 {
            return Err(bad("only archives of version 105 can be unpacked".into()));
        }
        let cut = || bad(format!("{} is cut short", entry.name));
        let compressed = (archive.flags & COMPRESSED != 0) != (entry.size & OTHER_WAY != 0);
        let size = entry.size & (OTHER_WAY - 1);
        if size > MAX_FILE {
            return Err(bad(format!("{} is too large", entry.name)));
        }
        let mut raw = vec![0u8; size as usize];
        file.seek(SeekFrom::Start(entry.offset as u64)).at(path)?;
        file.read_exact(&mut raw).map_err(|_| cut())?;
        let mut data = raw.as_slice();
        if archive.flags & EMBEDDED_NAMES != 0 {
            let name = *data.first().ok_or_else(cut)? as usize;
            data = data.get(1 + name..).ok_or_else(cut)?;
        }
        let data = if compressed {
            let (unpacked, packed) = data.split_first_chunk::<4>().ok_or_else(cut)?;
            let unpacked = u32::from_le_bytes(*unpacked).min(MAX_FILE) as u64;
            let mut out = Vec::new();
            lz4_flex::frame::FrameDecoder::new(packed)
                .take(unpacked + 1)
                .read_to_end(&mut out)
                .map_err(|e| bad(format!("{} can't be unpacked: {e}", entry.name)))?;
            if out.len() as u64 != unpacked {
                return Err(cut());
            }
            out
        } else {
            data.to_vec()
        };
        f(&entry.name, data)?;
    }
    Ok(())
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A version 105 archive with these files, each in its own folder entry. One holds LZ4 data, as the game's do.
    pub(crate) fn archive_with(files: &[(&str, &[u8])]) -> Vec<u8> {
        let split: Vec<(&str, &str)> = files.iter().map(|(n, _)| n.rsplit_once('\\').unwrap()).collect();
        let names: Vec<[&str; 1]> = split.iter().map(|(_, name)| [*name]).collect();
        let folders: Vec<(&str, &[&str])> = split.iter().zip(&names).map(|((dir, _), n)| (*dir, &n[..])).collect();
        let mut out = archive(&folders);
        let mut record = 36 + files.len() * 24;
        for (i, ((dir, _), (_, data))) in split.iter().zip(files).enumerate() {
            let offset = out.len() as u32;
            let mut size = data.len() as u32;
            if i == 0 {
                use std::io::Write;
                let mut packed = lz4_flex::frame::FrameEncoder::new(Vec::new());
                packed.write_all(data).unwrap();
                let packed = packed.finish().unwrap();
                out.extend_from_slice(&size.to_le_bytes());
                out.extend_from_slice(&packed);
                size = (packed.len() as u32 + 4) | OTHER_WAY;
            } else {
                out.extend_from_slice(data);
            }
            record += dir.len() + 2;
            out[record + 8..record + 12].copy_from_slice(&size.to_le_bytes());
            out[record + 12..record + 16].copy_from_slice(&offset.to_le_bytes());
            record += 16;
        }
        out
    }

    #[test]
    fn takes_a_few_files_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.bsa");
        std::fs::write(&path, archive_with(&[(r"meshes\a.nif", b"packed packed packed"), (r"meshes\b.nif", b"plain")]))
            .unwrap();
        let mut got = Vec::new();
        extract(
            &path,
            |_| true,
            |name, data| {
                got.push((name.to_string(), data));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(got[0], (r"meshes\a.nif".to_string(), b"packed packed packed".to_vec()));
        assert_eq!(got[1], (r"meshes\b.nif".to_string(), b"plain".to_vec()));
        got.clear();
        extract(
            &path,
            |n| n.ends_with("b.nif"),
            |n, d| {
                got.push((n.to_string(), d));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(got.len(), 1);
    }

    /// A version 105 archive with the given folders and file names. Hashes and data are zeros:
    /// `list` doesn't read them.
    pub(crate) fn archive(folders: &[(&str, &[&str])]) -> Vec<u8> {
        let files: usize = folders.iter().map(|(_, f)| f.len()).sum();
        let names: Vec<u8> =
            folders.iter().flat_map(|(_, f)| f.iter()).flat_map(|n| [n.as_bytes(), &[0]].concat()).collect();
        let mut out = Vec::new();
        out.extend_from_slice(b"BSA\0");
        for v in [105u32, 36, INCLUDE_DIRECTORY_NAMES | INCLUDE_FILE_NAMES, folders.len() as u32, files as u32, 0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(names.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0u8; 4]); // file flags, padding
        for (_, f) in folders {
            out.extend_from_slice(&[0u8; 8]);
            out.extend_from_slice(&(f.len() as u32).to_le_bytes());
            out.extend_from_slice(&[0u8; 12]);
        }
        for (dir, f) in folders {
            out.push(dir.len() as u8 + 1);
            out.extend_from_slice(dir.as_bytes());
            out.push(0);
            out.extend(std::iter::repeat_n(0u8, f.len() * 16));
        }
        out.extend_from_slice(&names);
        out
    }

    #[test]
    fn lists_folders_and_files_in_lowercase() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Mod.bsa");
        let bytes = archive(&[("meshes\\clutter", &["Bucket.nif", "pot.nif"]), ("textures", &["sky.dds"])]);
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(
            list(&path).unwrap(),
            ["meshes\\clutter\\bucket.nif", "meshes\\clutter\\pot.nif", "textures\\sky.dds"]
        );
    }

    #[test]
    fn refuses_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Mod.bsa");
        std::fs::write(&path, b"BTDX not a skyrim archive at all, too long anyway").unwrap();
        assert!(list(&path).is_err());
        let mut bytes = archive(&[("a", &["b.nif"])]);
        bytes[16] = 9; // nine folders, one file
        std::fs::write(&path, bytes).unwrap();
        assert!(list(&path).is_err());
    }
}
