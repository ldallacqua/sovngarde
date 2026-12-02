//! Reads a Skyrim SE plugin's header: the `TES4` record at the start of every `.esp`,
//! `.esm` and `.esl`. It holds the flags, the form version and the masters.

use std::io::Read;
use std::path::Path;

use serde::Serialize;

use crate::error::IoContext;
use crate::{Error, Result};

const MASTER_FLAG: u32 = 0x1;
const LIGHT_FLAG: u32 = 0x200;
/// A real header is a few KB. This only stops a broken file from making us read a lot.
const MAX_HEADER: u32 = 1 << 20;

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
    let mut at = 0;
    // An `XXXX` field holds the size of the next one, when that is over 64 KB (USSEP's ONAM).
    let mut big: Option<usize> = None;
    while at + 6 <= data.len() {
        let kind = &data[at..at + 4];
        let len = big.take().unwrap_or(u16::from_le_bytes([data[at + 4], data[at + 5]]) as usize);
        let field = data.get(at + 6..at + 6 + len).ok_or_else(|| bad("field cut short"))?;
        match kind {
            b"XXXX" if len == 4 => big = Some(u32::from_le_bytes(field.try_into().unwrap()) as usize),
            b"HEDR" if len >= 4 => header.version = f32::from_le_bytes(field[0..4].try_into().unwrap()),
            b"MAST" => {
                let name: String = field.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
                header.masters.push(name);
            }
            _ => {}
        }
        at += 6 + len;
    }
    Ok(header)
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
