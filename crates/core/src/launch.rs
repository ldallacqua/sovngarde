//! Launching the game and tools.

use std::time::{Duration, Instant};

use crate::constants::MO2_SKSE_EXECUTABLE;
use crate::error::IoContext;
use crate::steam;
use crate::workspace::Layout;
use crate::{Error, Result};

/// Make sure Steam is running (Skyrim refuses to start without it).
pub fn ensure_steam(timeout: Duration) -> bool {
    if steam::is_steam_running() {
        return true;
    }
    if !steam::start_steam() {
        return false;
    }
    let started = Instant::now();
    while started.elapsed() < timeout {
        if steam::is_steam_running() {
            // Give Steam a moment to finish signing in.
            std::thread::sleep(Duration::from_secs(3));
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

/// Start Skyrim through MO2's SKSE executable entry.
pub fn play(layout: &Layout) -> Result<()> {
    let exe = layout.mo2_exe();
    if !exe.is_file() {
        return Err(Error::Precondition("Mod Organizer 2 is not installed yet.".into()));
    }
    if !ensure_steam(Duration::from_secs(30)) {
        return Err(Error::Precondition("Steam is not running and could not be started.".into()));
    }
    std::process::Command::new(&exe)
        .arg(format!("moshortcut://:{MO2_SKSE_EXECUTABLE}"))
        .current_dir(layout.mo2())
        .spawn()
        .at(&exe)?;
    Ok(())
}

/// Open the Mod Organizer 2 window.
pub fn open_mo2(layout: &Layout) -> Result<()> {
    let exe = layout.mo2_exe();
    if !exe.is_file() {
        return Err(Error::Precondition("Mod Organizer 2 is not installed yet.".into()));
    }
    std::process::Command::new(&exe).current_dir(layout.mo2()).spawn().at(&exe)?;
    Ok(())
}
