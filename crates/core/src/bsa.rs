//! Lists the files inside a Skyrim SE archive (`.bsa`, versions 104 and 105). It reads only the
//! tables at the start of the archive, never the file data. [`crate::conflicts`] uses it to see
//! which files a BSA would replace.

use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::IoContext;
use crate::{Error, Result};

const INCLUDE_DIRECTORY_NAMES: u32 = 0x1;
const INCLUDE_FILE_NAMES: u32 = 0x2;
/// Skyrim's biggest archives hold about 100,000 files. This stops a broken one from making us
/// allocate a lot.
const MAX_ENTRIES: u32 = 4_000_000;
const MAX_NAMES_LEN: u32 = 256 << 20;

/// The archive's files, as `folder\file` in lowercase with backslashes.
pub fn list(path: &Path) -> Result<Vec<String>> {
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
        r.seek_relative(count as i64 * 16).at(path)?;
        dirs.push((name, count));
    }
    let mut raw = vec![0u8; names_len as usize];
    r.read_exact(&mut raw).map_err(|_| bad("file names cut short"))?;
    let mut names = raw.split(|b| *b == 0).map(latin1);
    let mut out = Vec::with_capacity(files as usize);
    for (dir, count) in dirs {
        for _ in 0..count {
            let name = names.next().ok_or_else(|| bad("fewer file names than files"))?;
            let full = if dir.is_empty() { name } else { format!("{dir}\\{name}") };
            out.push(full.to_ascii_lowercase().replace('/', "\\"));
        }
    }
    Ok(out)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
