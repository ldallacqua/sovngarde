//! Archive extraction (`.7z` and `.zip`).

use std::path::{Path, PathBuf};

use crate::error::IoContext;
use crate::{Error, Result};

pub fn extract(archive: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).at(dest)?;
    let ext = archive.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    match ext.as_str() {
        "7z" => sevenz_rust2::decompress_file(archive, dest)
            .map_err(|e| Error::Archive(format!("{}: {e}", archive.display()))),
        "zip" => {
            let file = std::fs::File::open(archive).at(archive)?;
            let mut zip =
                zip::ZipArchive::new(file).map_err(|e| Error::Archive(format!("{}: {e}", archive.display())))?;
            zip.extract(dest).map_err(|e| Error::Archive(format!("{}: {e}", archive.display())))
        }
        other => Err(Error::Archive(format!("Unsupported archive type '.{other}'"))),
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
    let mut count = 0;
    for entry in walkdir::WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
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
