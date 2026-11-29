//! Workspace layout and persisted state.
//!
//! ```text
//! <root>/
//! ├── Stock Game/        pristine Skyrim SE 1.5.97 (MO2's game path) + SKSE loader
//! ├── MO2/               portable Mod Organizer 2 instance (mods/, profiles/, ...)
//! ├── Tools/             DepotDownloader and other helper tools
//! ├── Downloads/         cached archives (MO2, SKSE, ...)
//! ├── Quarantine/        files moved out of the stock copy (AE content, leftovers)
//! ├── Backups/           INI backups (and, later, full snapshots)
//! ├── .sovngarde/        internal data (stock manifest, scripts)
//! ├── sovngarde.json     machine-readable state — safe for AI agents to read
//! └── AI_CONTEXT.md      human/AI readable summary of the setup
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::constants::*;
use crate::error::IoContext;
use crate::events::{StepId, StepStatus};
use crate::game::GameInstall;

#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn stock_game(&self) -> PathBuf {
        self.root.join(STOCK_GAME_DIR)
    }
    pub fn mo2(&self) -> PathBuf {
        self.root.join(MO2_DIR)
    }
    pub fn mo2_exe(&self) -> PathBuf {
        self.mo2().join("ModOrganizer.exe")
    }
    pub fn mo2_ini(&self) -> PathBuf {
        self.mo2().join("ModOrganizer.ini")
    }
    pub fn mo2_mods(&self) -> PathBuf {
        self.mo2().join("mods")
    }
    pub fn profile(&self) -> PathBuf {
        self.mo2().join("profiles").join(MO2_PROFILE)
    }
    pub fn tools(&self) -> PathBuf {
        self.root.join(TOOLS_DIR)
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join(DOWNLOADS_DIR)
    }
    pub fn quarantine(&self) -> PathBuf {
        self.root.join(QUARANTINE_DIR)
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join(BACKUPS_DIR)
    }
    pub fn internal(&self) -> PathBuf {
        self.root.join(STATE_DIR)
    }
    pub fn stock_manifest(&self) -> PathBuf {
        self.internal().join("stock-manifest.json")
    }
    pub fn state_file(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }
    pub fn ai_context_file(&self) -> PathBuf {
        self.root.join(AI_CONTEXT_FILE)
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [self.root.clone(), self.tools(), self.downloads(), self.backups(), self.internal()] {
            std::fs::create_dir_all(&dir).at(&dir)?;
        }
        Ok(())
    }

    pub fn paths(&self) -> LayoutPaths {
        LayoutPaths {
            root: self.root.clone(),
            stock_game: self.stock_game(),
            mo2: self.mo2(),
            profile: self.profile(),
            state_file: self.state_file(),
            ai_context_file: self.ai_context_file(),
            quarantine: self.quarantine(),
            backups: self.backups(),
        }
    }
}

/// Serializable view of [`Layout`] for frontends.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutPaths {
    pub root: PathBuf,
    pub stock_game: PathBuf,
    pub mo2: PathBuf,
    pub profile: PathBuf,
    pub state_file: PathBuf,
    pub ai_context_file: PathBuf,
    pub quarantine: PathBuf,
    pub backups: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub status: StepStatus,
    pub finished_at: Option<DateTime<Utc>>,
    pub message: Option<String>,
}

/// Persisted at `<root>/sovngarde.json`. Bump [`WorkspaceState::SCHEMA_VERSION`] on
/// breaking changes.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceState {
    pub schema_version: u32,
    pub source_game: Option<GameInstall>,
    pub steps: BTreeMap<StepId, StepRecord>,
    pub mo2_version: Option<String>,
    pub skse_version: Option<String>,
    /// Paths (relative to the stock game) moved to `Quarantine/`.
    pub quarantined: Vec<String>,
    /// INI tweak ids currently applied.
    pub applied_tweaks: Vec<String>,
    /// Set once the default tweaks were applied, so re-running the INI step does not
    /// re-enable tweaks the user turned off.
    pub ini_initialized: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

impl WorkspaceState {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn load(layout: &Layout) -> WorkspaceState {
        std::fs::read_to_string(layout.state_file())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_else(|| WorkspaceState { schema_version: Self::SCHEMA_VERSION, ..Default::default() })
    }

    pub fn save(&mut self, layout: &Layout) -> Result<()> {
        std::fs::create_dir_all(&layout.root).at(&layout.root)?;
        self.schema_version = Self::SCHEMA_VERSION;
        self.updated_at = Some(Utc::now());
        let path = layout.state_file();
        std::fs::write(&path, serde_json::to_string_pretty(self)?).at(&path)
    }

    pub fn record(&mut self, step: StepId, status: StepStatus, message: Option<String>) {
        self.steps.insert(step, StepRecord { status, finished_at: Some(Utc::now()), message });
    }

    pub fn step_status(&self, step: StepId) -> StepStatus {
        self.steps.get(&step).map(|r| r.status).unwrap_or_default()
    }
}

/// Returns true when `child` is `parent` or inside it (case-insensitive, Windows style).
pub fn is_within(child: &Path, parent: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
        s.trim_end_matches('\\').to_string()
    };
    let (c, p) = (norm(child), norm(parent));
    c == p || c.starts_with(&format!("{p}\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_within_handles_case_and_separators() {
        assert!(is_within(Path::new("C:/Games/Sov/MO2"), Path::new("c:\\games\\sov")));
        assert!(is_within(Path::new("C:\\Games\\Sov"), Path::new("C:\\Games\\Sov\\")));
        assert!(!is_within(Path::new("C:\\Games\\Sovngarde2"), Path::new("C:\\Games\\Sovngarde")));
    }
}
