//! Events emitted while the pipeline runs. Frontends implement [`Reporter`].
//!
//! The desktop app forwards every event to the webview on the
//! `sovngarde://event` channel; the CLI prints them; the MCP server buffers them.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Identifier of a setup step. Order here is execution order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepId {
    Detect,
    StockCopy,
    Downgrade,
    Seal,
    ModOrganizer,
    // Game options come before the mod list: what the list installs depends on them.
    Ini,
    Skse,
    Modlist,
    Finalize,
    // Last: the game is ready without it, and it takes about an hour.
    DistantWorld,
}

impl StepId {
    pub const ALL: [StepId; 10] = [
        StepId::Detect,
        StepId::StockCopy,
        StepId::Downgrade,
        StepId::Seal,
        StepId::ModOrganizer,
        StepId::Ini,
        StepId::Skse,
        StepId::Modlist,
        StepId::Finalize,
        StepId::DistantWorld,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            StepId::Detect => "detect",
            StepId::StockCopy => "stock-copy",
            StepId::Downgrade => "downgrade",
            StepId::Seal => "seal",
            StepId::ModOrganizer => "mod-organizer",
            StepId::Skse => "skse",
            StepId::Modlist => "modlist",
            StepId::Ini => "ini",
            StepId::Finalize => "finalize",
            StepId::DistantWorld => "distant-world",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            StepId::Detect => "Detect Skyrim",
            StepId::StockCopy => "Create Stock Game copy",
            StepId::Downgrade => "Download the 1.5.97 depots",
            StepId::Seal => "Verify & seal the 1.5.97 game",
            StepId::ModOrganizer => "Install Mod Organizer 2",
            StepId::Skse => "Install SKSE64",
            StepId::Modlist => "Install the mod list",
            StepId::Ini => "Configure INIs",
            StepId::Finalize => "Final checks",
            StepId::DistantWorld => "Make the distant world",
        }
    }

    pub fn parse(value: &str) -> Option<StepId> {
        StepId::ALL.into_iter().find(|s| s.as_str().eq_ignore_ascii_case(value))
    }
}

impl std::fmt::Display for StepId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StepStatus {
    #[default]
    Pending,
    Running,
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgressPhase {
    ConsoleWaiting,
    ConsoleDownloading,
    ConsoleApplying,
    ConsoleComplete,
    SteamQrSignIn,
    DepotDownloaderConsole,
    /// The `modlist` step cleans Bethesda's plugins (`crate::clean`); the fraction is the plugins done.
    CleanPlugins,
    /// The `modlist` step runs PGPatcher (`crate::pgpatcher`). No fraction: its phases have their own counts.
    Pgpatcher,
    /// A step of the distant world (`crate::lod`); the fraction is the worlds done, when the program says it.
    Lod,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PipelineEvent {
    #[serde(rename_all = "camelCase")]
    Log { step: Option<StepId>, level: LogLevel, message: String, timestamp: String },
    #[serde(rename_all = "camelCase")]
    Progress {
        step: StepId,
        /// `None` means indeterminate.
        fraction: Option<f64>,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        progress_phase: Option<ProgressPhase>,
    },
    #[serde(rename_all = "camelCase")]
    StepStatus { step: StepId, status: StepStatus, message: Option<String> },
    /// DepotDownloader printed a Steam sign-in QR code. `rows` are the raw console
    /// rows (block characters); an empty list means the code is gone (signed in).
    #[serde(rename_all = "camelCase")]
    SteamQr { step: StepId, rows: Vec<String> },
}

pub trait Reporter: Send + Sync {
    fn emit(&self, event: PipelineEvent);
}

/// Reporter that discards everything (tests, quick queries).
pub struct NullReporter;
impl Reporter for NullReporter {
    fn emit(&self, _event: PipelineEvent) {}
}

/// Reporter that keeps events in memory (used by the MCP server).
#[derive(Default)]
pub struct BufferReporter {
    pub events: Mutex<Vec<PipelineEvent>>,
}
impl Reporter for BufferReporter {
    fn emit(&self, event: PipelineEvent) {
        if let Ok(mut events) = self.events.lock() {
            events.push(event);
        }
    }
}

/// Handle passed to every step: logging, progress and cooperative cancellation.
#[derive(Clone)]
pub struct StepContext {
    pub step: StepId,
    reporter: Arc<dyn Reporter>,
    cancel: Arc<AtomicBool>,
    last_progress: Arc<Mutex<Option<Instant>>>,
}

impl StepContext {
    pub fn new(step: StepId, reporter: Arc<dyn Reporter>, cancel: Arc<AtomicBool>) -> Self {
        Self { step, reporter, cancel, last_progress: Arc::new(Mutex::new(None)) }
    }

    /// Detached context for one-off operations outside the pipeline.
    pub fn detached(step: StepId) -> Self {
        Self::new(step, Arc::new(NullReporter), Arc::new(AtomicBool::new(false)))
    }

    pub fn for_step(&self, step: StepId) -> Self {
        Self::new(step, self.reporter.clone(), self.cancel.clone())
    }

    pub fn log(&self, level: LogLevel, message: impl Into<String>) {
        self.reporter.emit(PipelineEvent::Log {
            step: Some(self.step),
            level,
            message: message.into(),
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
        });
    }

    pub fn info(&self, message: impl Into<String>) {
        self.log(LogLevel::Info, message);
    }
    pub fn success(&self, message: impl Into<String>) {
        self.log(LogLevel::Success, message);
    }
    pub fn warn(&self, message: impl Into<String>) {
        self.log(LogLevel::Warn, message);
    }
    pub fn error(&self, message: impl Into<String>) {
        self.log(LogLevel::Error, message);
    }

    /// Report progress. Calls are throttled to ~12/s except for completion.
    pub fn progress(&self, fraction: Option<f64>, message: impl Into<String>) {
        self.report_progress(fraction, message.into(), None);
    }

    pub fn phase_progress(&self, phase: ProgressPhase, fraction: Option<f64>, message: impl Into<String>) {
        self.report_progress(fraction, message.into(), Some(phase));
    }

    fn report_progress(&self, fraction: Option<f64>, message: String, progress_phase: Option<ProgressPhase>) {
        let done = fraction.is_some_and(|f| f >= 1.0);
        if !done {
            let mut last = self.last_progress.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_some_and(|t| t.elapsed() < Duration::from_millis(80)) {
                return;
            }
            *last = Some(Instant::now());
        }
        self.reporter.emit(PipelineEvent::Progress {
            step: self.step,
            fraction: fraction.map(|f| f.clamp(0.0, 1.0)),
            message,
            progress_phase,
        });
    }

    pub fn steam_qr(&self, rows: Vec<String>) {
        self.reporter.emit(PipelineEvent::SteamQr { step: self.step, rows });
    }

    pub fn status(&self, status: StepStatus, message: Option<String>) {
        self.reporter.emit(PipelineEvent::StepStatus { step: self.step, status, message });
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn check_cancelled(&self) -> Result<()> {
        if self.is_cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }
}
