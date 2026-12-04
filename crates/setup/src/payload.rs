//! The app's files ride inside the setup program: a zip appended after the program, then the zip's length
//! (8 bytes, little endian) and a magic tag. `sovngarde-pack` writes it; the setup reads its own file.
//!
//! The program without the appended part is the uninstaller: same window, nothing inside.
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MAGIC: &[u8; 8] = b"SVNGPAY1";
const FOOTER: usize = 16;
/// The zip's own description of what it carries.
pub const MANIFEST: &str = "payload.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// The app version inside.
    pub version: String,
    /// Bytes on disk once extracted.
    pub size: u64,
    /// Paths inside the install folder, with `/`.
    pub files: Vec<String>,
}

/// Splits a setup program into the program itself and its payload (`None` when it has none).
pub fn split(bytes: &[u8]) -> (&[u8], Option<&[u8]>) {
    if bytes.len() < FOOTER || &bytes[bytes.len() - 8..] != MAGIC {
        return (bytes, None);
    }
    let end = bytes.len() - FOOTER;
    let len = u64::from_le_bytes(bytes[end..end + 8].try_into().unwrap_or_default());
    match usize::try_from(len) {
        Ok(len) if len <= end => (&bytes[..end - len], Some(&bytes[end - len..end])),
        _ => (bytes, None),
    }
}

/// A setup program: `stub` with `files` (path inside the install folder, bytes) appended.
pub fn pack(stub: &[u8], version: &str, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let (stub, _) = split(stub);
    for (name, _) in files {
        if !is_safe(name) || name == MANIFEST {
            return Err(format!("not a valid payload path: {name}"));
        }
    }
    let manifest = Manifest {
        version: version.to_string(),
        size: files.iter().map(|(_, data)| data.len() as u64).sum(),
        files: files.iter().map(|(name, _)| name.clone()).collect(),
    };
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd).compression_level(Some(19));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    for (name, data) in
        std::iter::once((MANIFEST, json.as_slice())).chain(files.iter().map(|(n, d)| (n.as_str(), d.as_slice())))
    {
        zip.start_file(name, options).map_err(|e| format!("{name}: {e}"))?;
        zip.write_all(data).map_err(|e| format!("{name}: {e}"))?;
    }
    let zip = zip.finish().map_err(|e| e.to_string())?.into_inner();
    let mut out = Vec::with_capacity(stub.len() + zip.len() + FOOTER);
    out.extend_from_slice(stub);
    out.extend_from_slice(&zip);
    out.extend_from_slice(&(zip.len() as u64).to_le_bytes());
    out.extend_from_slice(MAGIC);
    Ok(out)
}

/// What a payload carries.
pub fn manifest(zip: &[u8]) -> Result<Manifest, String> {
    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|e| format!("payload: {e}"))?;
    let mut entry = archive.by_name(MANIFEST).map_err(|e| format!("payload: {MANIFEST}: {e}"))?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| format!("payload: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("payload: {MANIFEST}: {e}"))
}

/// Extracts every file the manifest lists into `dest`, reporting the fraction of bytes written.
pub fn extract(zip: &[u8], dest: &Path, progress: &dyn Fn(f64)) -> Result<Manifest, String> {
    let manifest = manifest(zip)?;
    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|e| format!("payload: {e}"))?;
    let total = manifest.size.max(1) as f64;
    let mut written = 0u64;
    let mut reported = 0.0;
    let mut buf = vec![0u8; 1 << 18];
    for name in &manifest.files {
        if !is_safe(name) {
            return Err(format!("payload: unsafe path {name}"));
        }
        let mut entry = archive.by_name(name).map_err(|e| format!("payload: {name}: {e}"))?;
        let target = dest.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut out = fs::File::create(&target).map_err(|e| format!("{}: {e}", target.display()))?;
        loop {
            let n = entry.read(&mut buf).map_err(|e| format!("payload: {name}: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", target.display()))?;
            written += n as u64;
            let fraction = (written as f64 / total).min(1.0);
            if fraction - reported >= 0.01 {
                reported = fraction;
                progress(fraction);
            }
        }
    }
    progress(1.0);
    Ok(manifest)
}

/// A relative path with plain parts only: no `..`, no drive, no root.
fn is_safe(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\\')
        && !name.contains(':')
        && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("Sovngarde.exe".to_string(), b"MZ app bytes".repeat(1000)),
            ("LICENSE.txt".to_string(), b"MIT".to_vec()),
            ("docs/notes.txt".to_string(), b"nested".to_vec()),
        ]
    }

    #[test]
    fn packs_and_reads_back() {
        let stub = b"MZ stub program".to_vec();
        let setup = pack(&stub, "1.2.3", &files()).unwrap();
        let (program, payload) = split(&setup);
        assert_eq!(program, stub.as_slice());
        let payload = payload.unwrap();
        let m = manifest(payload).unwrap();
        assert_eq!(m.version, "1.2.3");
        assert_eq!(m.files, vec!["Sovngarde.exe", "LICENSE.txt", "docs/notes.txt"]);
        assert_eq!(m.size, 12_000 + 3 + 6);

        let dir = tempfile::tempdir().unwrap();
        let seen = std::cell::Cell::new(0.0);
        extract(payload, dir.path(), &|f| seen.set(f)).unwrap();
        assert_eq!(seen.get(), 1.0);
        assert_eq!(fs::read(dir.path().join("Sovngarde.exe")).unwrap(), b"MZ app bytes".repeat(1000));
        assert_eq!(fs::read(dir.path().join("docs").join("notes.txt")).unwrap(), b"nested");
        assert!(!dir.path().join(MANIFEST).exists());
    }

    #[test]
    fn repacking_replaces_the_old_payload_and_the_bare_program_has_none() {
        let first = pack(b"MZ stub", "1.0.0", &files()).unwrap();
        let second = pack(&first, "2.0.0", &files()[..1]).unwrap();
        let (program, payload) = split(&second);
        assert_eq!(program, b"MZ stub");
        assert_eq!(manifest(payload.unwrap()).unwrap().version, "2.0.0");
        assert_eq!(split(b"MZ stub"), (&b"MZ stub"[..], None));
        // A broken footer is no payload, not a crash.
        let mut broken = b"MZ stub".to_vec();
        broken.extend_from_slice(&u64::MAX.to_le_bytes());
        broken.extend_from_slice(MAGIC);
        assert!(split(&broken).1.is_none());
    }

    #[test]
    fn refuses_unsafe_paths() {
        for bad in ["../evil.exe", "C:/evil.exe", "/evil.exe", "a\\..\\b", "", MANIFEST] {
            assert!(pack(b"MZ", "1.0.0", &[(bad.to_string(), vec![1])]).is_err(), "{bad}");
        }
    }
}
