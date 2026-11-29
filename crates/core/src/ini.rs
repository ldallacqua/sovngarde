//! Format-preserving INI editor.
//!
//! Skyrim and MO2 INIs are edited in place: comments, ordering, blank lines and key
//! casing are kept. Section and key lookups are case-insensitive, like the game's.

use std::path::Path;

use crate::Result;
use crate::error::IoContext;

#[derive(Debug, Clone, PartialEq)]
enum Line {
    Section { name: String, raw: String },
    Pair { key: String, value: String },
    Other(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IniDocument {
    lines: Vec<Line>,
}

impl IniDocument {
    pub fn parse(text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let lines = text
            .lines()
            .map(|raw| {
                let trimmed = raw.trim();
                if trimmed.starts_with('[') && trimmed.contains(']') {
                    let end = trimmed.find(']').unwrap_or(trimmed.len());
                    Line::Section { name: trimmed[1..end].trim().to_string(), raw: raw.to_string() }
                } else if !trimmed.starts_with(';') && !trimmed.starts_with('#') && trimmed.contains('=') {
                    let (key, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
                    Line::Pair { key: key.trim().to_string(), value: value.trim().to_string() }
                } else {
                    Line::Other(raw.to_string())
                }
            })
            .collect();
        Self { lines }
    }

    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(path).at(path)?;
        Ok(Self::parse(&String::from_utf8_lossy(&bytes)))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::write(path, self.to_string()).at(path)
    }

    /// Index range `(header, end)` of a section: `header` is the section line,
    /// `end` is one past its last line.
    fn section_range(&self, section: &str) -> Option<(usize, usize)> {
        let start = self
            .lines
            .iter()
            .position(|l| matches!(l, Line::Section { name, .. } if name.eq_ignore_ascii_case(section)))?;
        let end = self.lines[start + 1..]
            .iter()
            .position(|l| matches!(l, Line::Section { .. }))
            .map(|p| start + 1 + p)
            .unwrap_or(self.lines.len());
        Some((start, end))
    }

    fn key_index(&self, section: &str, key: &str) -> Option<usize> {
        let (start, end) = self.section_range(section)?;
        (start + 1..end).find(|&i| matches!(&self.lines[i], Line::Pair { key: k, .. } if k.eq_ignore_ascii_case(key)))
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let i = self.key_index(section, key)?;
        match &self.lines[i] {
            Line::Pair { value, .. } => Some(value),
            _ => None,
        }
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        if let Some(i) = self.key_index(section, key) {
            if let Line::Pair { value: v, .. } = &mut self.lines[i] {
                *v = value.to_string();
            }
            return;
        }
        let pair = Line::Pair { key: key.to_string(), value: value.to_string() };
        match self.section_range(section) {
            Some((start, end)) => {
                // Insert after the last key of the section (before trailing blank lines).
                let insert_at = (start + 1..end)
                    .rev()
                    .find(|&i| !matches!(&self.lines[i], Line::Other(s) if s.trim().is_empty()))
                    .map(|i| i + 1)
                    .unwrap_or(start + 1);
                self.lines.insert(insert_at, pair);
            }
            None => {
                if self.lines.last().is_some_and(|l| !matches!(l, Line::Other(s) if s.trim().is_empty())) {
                    self.lines.push(Line::Other(String::new()));
                }
                self.lines.push(Line::Section { name: section.to_string(), raw: format!("[{section}]") });
                self.lines.push(pair);
            }
        }
    }

    pub fn remove(&mut self, section: &str, key: &str) -> bool {
        match self.key_index(section, key) {
            Some(i) => {
                self.lines.remove(i);
                true
            }
            None => false,
        }
    }

    /// Remove a whole section (header and contents).
    pub fn remove_section(&mut self, section: &str) {
        if let Some((start, end)) = self.section_range(section) {
            self.lines.drain(start..end);
        }
    }

    pub fn sections(&self) -> Vec<String> {
        self.lines
            .iter()
            .filter_map(|l| match l {
                Line::Section { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    /// All `(key, value)` pairs in a section, in file order.
    pub fn pairs(&self, section: &str) -> Vec<(String, String)> {
        let Some((start, end)) = self.section_range(section) else { return vec![] };
        self.lines[start + 1..end]
            .iter()
            .filter_map(|l| match l {
                Line::Pair { key, value } => Some((key.clone(), value.clone())),
                _ => None,
            })
            .collect()
    }
}

impl std::fmt::Display for IniDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for line in &self.lines {
            match line {
                Line::Section { raw, .. } => write!(f, "{raw}\r\n")?,
                Line::Pair { key, value } => write!(f, "{key}={value}\r\n")?,
                Line::Other(raw) => write!(f, "{raw}\r\n")?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str =
        "; comment\r\n[Display]\r\niSize W=1920\r\niSize H=1080\r\n\r\n[Controls]\r\nbMouseAcceleration=1\r\n";

    #[test]
    fn round_trips_untouched_documents() {
        assert_eq!(IniDocument::parse(SAMPLE).to_string(), SAMPLE);
    }

    #[test]
    fn get_is_case_insensitive() {
        let doc = IniDocument::parse(SAMPLE);
        assert_eq!(doc.get("display", "isize w"), Some("1920"));
        assert_eq!(doc.get("Display", "missing"), None);
    }

    #[test]
    fn set_updates_inserts_and_creates_sections() {
        let mut doc = IniDocument::parse(SAMPLE);
        doc.set("Display", "iSize W", "2560");
        doc.set("Display", "bBorderless", "1");
        doc.set("Launcher", "bEnableFileSelection", "1");
        let text = doc.to_string();
        assert!(text.contains("iSize W=2560"));
        // Inserted inside [Display], before the blank line and [Controls].
        assert!(text.contains("iSize H=1080\r\nbBorderless=1\r\n\r\n[Controls]"));
        assert!(text.ends_with("[Launcher]\r\nbEnableFileSelection=1\r\n"));
    }

    #[test]
    fn remove_and_remove_section() {
        let mut doc = IniDocument::parse(SAMPLE);
        assert!(doc.remove("Controls", "bMouseAcceleration"));
        assert!(!doc.remove("Controls", "bMouseAcceleration"));
        doc.remove_section("Display");
        assert_eq!(doc.sections(), vec!["Controls".to_string()]);
    }
}
