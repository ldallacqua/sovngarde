//! Archive extraction (`.7z` and `.zip`), detected by content rather than file name.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::error::IoContext;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    SevenZip,
    Zip,
    Rar,
}

/// Identify an archive from its first bytes (mod archives keep their real format
/// whatever they are called in the download cache).
pub fn detect(archive: &Path) -> Result<Option<ArchiveKind>> {
    let mut head = [0u8; 8];
    let mut file = std::fs::File::open(archive).at(archive)?;
    let n = file.read(&mut head).at(archive)?;
    let head = &head[..n];
    Ok(if head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(ArchiveKind::SevenZip)
    } else if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        Some(ArchiveKind::Zip)
    } else if head.starts_with(b"Rar!\x1A\x07") {
        Some(ArchiveKind::Rar)
    } else {
        None
    })
}

pub fn extract(archive: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).at(dest)?;
    let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let fail = |e: &dyn std::fmt::Display| Error::Archive(format!("{name}: {e}"));
    match detect(archive)? {
        Some(ArchiveKind::SevenZip) => {
            let root = dest.to_path_buf();
            sevenz_rust2::decompress_file_with_extract_fn(archive, dest, |entry, reader, path| {
                // The library rejects `..`; also refuse entries that would land outside `dest`.
                if !path.starts_with(&root) {
                    return Err(sevenz_rust2::Error::Other(format!("unsafe entry path: {}", path.display()).into()));
                }
                sevenz_rust2::default_entry_extract_fn(entry, reader, path)
            })
            .map_err(|e| fail(&e))
        }
        Some(ArchiveKind::Zip) => {
            let file = std::fs::File::open(archive).at(archive)?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| fail(&e))?;
            // `extract` skips entries whose names would escape `dest`.
            zip.extract(dest).map_err(|e| fail(&e))
        }
        Some(ArchiveKind::Rar) => {
            Err(Error::Archive(format!("{name} is a RAR archive, which Sovngarde cannot extract yet")))
        }
        None => Err(Error::Archive(format!("{name} is not a .7z or .zip archive"))),
    }
}

/// Find the first directory (breadth-first, including `root`) that contains `file_name`.
/// Archives often wrap their content in a versioned top-level folder.
pub fn find_dir_containing(root: &Path, file_name: &str) -> Option<PathBuf> {
    walkdir::WalkDir::new(root)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.file_name().to_string_lossy().eq_ignore_ascii_case(file_name))
        .min_by_key(|e| e.depth())
        .and_then(|e| e.path().parent().map(Path::to_path_buf))
}

/// Recursively copy a directory (used to move extracted files into place).
pub fn copy_dir(src: &Path, dst: &Path) -> Result<u64> {
    copy_dir_filtered(src, dst, |_| true)
}

/// Like [`copy_dir`], skipping entries (and everything below them) for which `keep`
/// returns false. `keep` receives the path relative to `src`.
pub fn copy_dir_filtered(src: &Path, dst: &Path, keep: impl Fn(&Path) -> bool) -> Result<u64> {
    let mut count = 0;
    let walker = walkdir::WalkDir::new(src)
        .into_iter()
        .filter_entry(|e| keep(e.path().strip_prefix(src).unwrap_or(e.path())))
        .filter_map(|e| e.ok());
    for entry in walker {
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target).at(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).at(parent)?;
            }
            std::fs::copy(entry.path(), &target).at(&target)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn detects_by_content_and_extracts_zip_with_any_name() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("mod-123.archive");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        zip.start_file("Wrapper/SKSE/Plugins/test.dll", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"dll").unwrap();
        zip.finish().unwrap();

        assert_eq!(detect(&archive).unwrap(), Some(ArchiveKind::Zip));
        let out = dir.path().join("out");
        extract(&archive, &out).unwrap();
        assert_eq!(std::fs::read(out.join("Wrapper/SKSE/Plugins/test.dll")).unwrap(), b"dll");

        let rar = dir.path().join("x.bin");
        std::fs::write(&rar, b"Rar!\x1A\x07\x01\x00").unwrap();
        assert!(extract(&rar, &out).unwrap_err().to_string().contains("RAR"));
    }

    #[test]
    fn filtered_copy_skips_subtrees() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir_all(src.join("fomod")).unwrap();
        std::fs::create_dir_all(src.join("SKSE")).unwrap();
        std::fs::write(src.join("fomod/info.xml"), "x").unwrap();
        std::fs::write(src.join("SKSE/a.dll"), "x").unwrap();
        let n = copy_dir_filtered(&src, &dir.path().join("dst"), |rel| !rel.starts_with("fomod")).unwrap();
        assert_eq!(n, 1);
        assert!(dir.path().join("dst/SKSE/a.dll").is_file());
        assert!(!dir.path().join("dst/fomod").exists());
    }
}
