//! Launching the game and tools.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::constants::MO2_SKSE_EXECUTABLE;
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
    spawn_detached(&exe, &[&format!("moshortcut://:{MO2_SKSE_EXECUTABLE}")], &layout.mo2())
}

/// Open the Mod Organizer 2 window.
pub fn open_mo2(layout: &Layout) -> Result<()> {
    let exe = layout.mo2_exe();
    if !exe.is_file() {
        return Err(Error::Precondition("Mod Organizer 2 is not installed yet.".into()));
    }
    spawn_detached(&exe, &[], &layout.mo2())
}

/// Start a program that runs on its own, as if started from Explorer.
///
/// Mod Organizer 2 starts every program (SKSE, the game, tools) with `CREATE_BREAKAWAY_FROM_JOB`.
/// Inside a Windows job object that does not allow breakaway, each of those launches fails with
/// error 5, `ERROR_ACCESS_DENIED` ("Cannot start skse64_loader.exe"), whatever the file. A child
/// joins its parent's job, and Sovngarde can run inside such a job: `cargo run`, and so
/// `pnpm tauri dev`, puts what it runs in one, and so can other launchers. So the program breaks
/// away from Sovngarde's job, or, where the job forbids that, is started by the Windows shell
/// (Explorer), outside it.
pub(crate) fn spawn_detached(exe: &Path, args: &[&str], dir: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        const ERROR_ACCESS_DENIED: i32 = 5;
        let spawned = std::process::Command::new(exe)
            .args(args)
            .current_dir(dir)
            .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
            .spawn();
        match spawned {
            Ok(_) => Ok(()),
            Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) => {
                shell::execute(exe, &command_line(args), dir, shell::SHOW_NORMAL).map_err(|shell_error| {
                    Error::Precondition(format!(
                        "Could not start {} outside the Windows job Sovngarde runs in ({shell_error}). \
                         Start Sovngarde from Explorer or the Start menu and try again.",
                        exe.display()
                    ))
                })
            }
            Err(source) => Err(Error::Io { path: exe.to_path_buf(), source }),
        }
    }
    #[cfg(not(windows))]
    {
        match std::process::Command::new(exe).args(args).current_dir(dir).spawn() {
            Ok(_) => Ok(()),
            Err(source) => Err(Error::Io { path: exe.to_path_buf(), source }),
        }
    }
}

/// Arguments as one Windows command line, quoting those with spaces.
#[cfg_attr(not(windows), allow(dead_code))]
fn command_line(args: &[&str]) -> String {
    let quoted: Vec<String> = args
        .iter()
        .map(|arg| if arg.is_empty() || arg.contains([' ', '\t']) { format!("\"{arg}\"") } else { (*arg).to_owned() })
        .collect();
    quoted.join(" ")
}

/// `ShellExecute` performed by Explorer through its automation interface (`IShellDispatch2`), so
/// the program starts as a child of the desktop shell rather than of this process and its job.
#[cfg(windows)]
mod shell {
    use std::path::Path;

    use windows::Win32::System::Com::{
        CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
        IServiceProvider,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        CSIDL_DESKTOP, IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellView, IShellWindows,
        SID_STopLevelBrowser, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    use windows::core::{BSTR, Interface};

    pub const SHOW_NORMAL: i32 = SW_SHOWNORMAL.0;
    #[cfg_attr(not(test), allow(dead_code))]
    pub const HIDE: i32 = SW_HIDE.0;

    pub fn execute(exe: &Path, args: &str, dir: &Path, show: i32) -> Result<(), String> {
        let (exe, args, dir) = (exe.display().to_string(), args.to_owned(), dir.display().to_string());
        // A thread of its own: the shell objects need a single-threaded COM apartment, and the
        // caller's thread may already be in another.
        std::thread::spawn(move || {
            // SAFETY: COM is initialised on this thread and uninitialised after the last use of the
            // interfaces, which shell_execute drops before returning.
            unsafe {
                let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let result = shell_execute(&exe, &args, &dir, show);
                if initialized {
                    CoUninitialize();
                }
                result.map_err(|e| e.to_string())
            }
        })
        .join()
        .unwrap_or_else(|_| Err("the shell call panicked".into()))
    }

    /// The desktop window's folder view leads to the shell's `Shell.Application` object.
    unsafe fn shell_execute(exe: &str, args: &str, dir: &str, show: i32) -> windows::core::Result<()> {
        // SAFETY: plain COM calls on interfaces obtained just above, on an initialised apartment.
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            let mut hwnd = 0;
            let desktop = windows.FindWindowSW(
                &VARIANT::from(CSIDL_DESKTOP as i32),
                &VARIANT::default(),
                SWC_DESKTOP,
                &mut hwnd,
                SWFO_NEEDDISPATCH,
            )?;
            let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            let view: IShellView = browser.QueryActiveShellView()?;
            let background: IDispatch = view.GetItemObject(SVGIO_BACKGROUND)?;
            let shell: IShellDispatch2 = background.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
            shell.ShellExecute(
                &BSTR::from(exe),
                &VARIANT::from(BSTR::from(args)),
                &VARIANT::from(BSTR::from(dir)),
                &VARIANT::from(BSTR::from("open")),
                &VARIANT::from(show),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_with_spaces_are_quoted() {
        assert_eq!(command_line(&["moshortcut://:SKSE"]), "moshortcut://:SKSE");
        assert_eq!(command_line(&["-a", "C:\\Games\\Stock Game", ""]), "-a \"C:\\Games\\Stock Game\" \"\"");
        assert_eq!(command_line(&[]), "");
    }

    /// Result of a breakaway launch from this process, made the way MO2 makes them: 0, or the OS error.
    #[cfg(windows)]
    fn breakaway_launch() -> i32 {
        use std::os::windows::process::CommandExt;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let spawned = std::process::Command::new("cmd.exe")
            .args(["/c", "exit"])
            .creation_flags(CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW)
            .spawn();
        match spawned {
            Ok(mut child) => {
                let _ = child.wait();
                0
            }
            Err(e) => e.raw_os_error().unwrap_or(-1),
        }
    }

    #[cfg(windows)]
    fn probe_marker() -> std::path::PathBuf {
        std::env::temp_dir().join("sovngarde-breakaway-probe.txt")
    }

    /// `cargo test` runs this inside cargo's job, which forbids breakaway, as `pnpm tauri dev`
    /// does for the app. A program started through the shell must be free of it: this starts a
    /// hidden copy of this test binary that makes a breakaway launch the way MO2 does.
    /// `cargo test -p sovngarde-core -- --ignored --exact launch::tests::shell_launch_leaves_the_job`
    #[cfg(windows)]
    #[test]
    #[ignore = "starts a hidden copy of this test binary through Explorer"]
    fn shell_launch_leaves_the_job() {
        assert_eq!(breakaway_launch(), 5, "expected to run inside cargo's job, which forbids breakaway");
        let marker = probe_marker();
        let _ = std::fs::remove_file(&marker);
        let exe = std::env::current_exe().unwrap();
        let args = command_line(&["--ignored", "--exact", "launch::tests::breakaway_probe"]);
        shell::execute(&exe, &args, exe.parent().unwrap(), shell::HIDE).unwrap();
        let started = Instant::now();
        while !marker.exists() && started.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(200));
        }
        std::thread::sleep(Duration::from_millis(200));
        let result = std::fs::read_to_string(&marker).expect("the probe started through the shell did not report");
        let _ = std::fs::remove_file(&marker);
        assert_eq!(result.trim(), "0", "a program started through the shell still cannot break away");
    }

    /// Helper for the test above, started only by it (it looks for its own name in the arguments).
    #[cfg(windows)]
    #[test]
    #[ignore = "helper started by shell_launch_leaves_the_job"]
    fn breakaway_probe() {
        if std::env::args().any(|arg| arg == "launch::tests::breakaway_probe") {
            std::fs::write(probe_marker(), breakaway_launch().to_string()).unwrap();
        }
    }
}
