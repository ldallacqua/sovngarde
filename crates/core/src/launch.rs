//! Launching the game and tools, seeing what runs, and closing Mod Organizer 2.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::compat;
use crate::constants::{LAB_PROFILE, MO2_PROFILE, MO2_SKSE_EXECUTABLE, MO2_TOOL_EXECUTABLE};
use crate::game::GAME_EXE;
use crate::workspace::Layout;
use crate::{Error, Result};
use crate::{graphics, hardware, lab, listoptions, lod, mo2, settings, skse, steam};

/// What runs from this workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySession {
    /// Mod Organizer 2 from this workspace.
    pub mo2_running: bool,
    /// The game from the Stock Game, or SKSE's loader starting it.
    pub game_running: bool,
    /// The MO2 profile the game runs with, or starts with next: `Default` for the list,
    /// `Curation` for the release candidate.
    pub profile: Option<String>,
}

/// Look for this workspace's MO2 and game among the running processes (by full path, so
/// another Skyrim or MO2 on the machine does not count).
pub fn session(layout: &Layout) -> PlaySession {
    let mo2 = layout.mo2_exe();
    let game = game_exes(layout);
    let mut session = PlaySession { profile: mo2::selected_profile(layout), ..PlaySession::default() };
    for (_, path) in win::processes(&[&file_name(&mo2), GAME_EXE, skse::ROOT_FILES[0]]) {
        session.mo2_running |= same_path(&path, &mo2);
        session.game_running |= game.iter().any(|exe| same_path(&path, exe));
    }
    session
}

/// The game from the Stock Game, and SKSE's loader that starts it.
fn game_exes(layout: &Layout) -> [std::path::PathBuf; 2] {
    let stock = layout.stock_game();
    [stock.join(GAME_EXE), stock.join(skse::ROOT_FILES[0])]
}

/// Close this workspace's game the way its window's close button does, then end it if it still
/// runs after `timeout`. Returns true when it had to be ended.
pub fn close_game(layout: &Layout, timeout: Duration) -> bool {
    let game = game_exes(layout);
    let pids: Vec<u32> = win::processes(&[GAME_EXE, skse::ROOT_FILES[0]])
        .into_iter()
        .filter(|(_, path)| game.iter().any(|exe| same_path(path, exe)))
        .map(|(pid, _)| pid)
        .collect();
    !pids.is_empty() && win::close(&pids, timeout)
}

/// The game's window as it is drawn now, whatever is in front of it. None when it has no window, or is minimized.
pub fn game_picture(layout: &Layout) -> Option<crate::gametest::camera::Pixels> {
    let pids = processes_of(&layout.stock_game().join(GAME_EXE));
    if pids.is_empty() { None } else { win::picture(&pids) }
}

/// Close every MO2 of this workspace the way its close button does, then end any still
/// running after `timeout`. Returns how many were running. Closing MO2 while the game runs
/// takes the game's mods away, so callers check [`session`] first.
pub fn close_mo2(layout: &Layout, timeout: Duration) -> usize {
    let pids = mo2_processes(layout);
    if !pids.is_empty() {
        let _ = win::close(&pids, timeout);
    }
    pids.len()
}

/// Close every process started from `exe` the way its windows' close buttons do, dialogs included, then end
/// those still running after `timeout`. The windows are asked again every second, so one that opens late (a
/// dialog shown just after the line the caller waited for) is closed too. Returns true when one had to be ended.
pub(crate) fn close_program(exe: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let pids = processes_of(exe);
        if pids.is_empty() {
            return false;
        }
        win::ask_close(&pids);
        std::thread::sleep(Duration::from_secs(1));
    }
    let pids = processes_of(exe);
    !pids.is_empty() && win::close(&pids, Duration::ZERO)
}

/// A program that runs through MO2 needs it closed: close it, or fail when it stays open. `program` is for the message.
pub(crate) fn close_mo2_first(layout: &Layout, program: &str) -> Result<()> {
    if mo2_running(layout) {
        close_mo2(layout, Duration::from_secs(15));
        if mo2_running(layout) {
            return Err(Error::Precondition(format!(
                "Mod Organizer 2 is open and didn't close. Close it, then run {program} again."
            )));
        }
    }
    Ok(())
}

/// True while an MO2 of this workspace runs. It rewrites the profile files when it exits.
pub fn mo2_running(layout: &Layout) -> bool {
    !mo2_processes(layout).is_empty()
}

/// Wait until this workspace's game has quit: two looks in a row, `poll` apart, that find
/// neither the game nor SKSE's loader. One look could fall between the loader and the game it
/// starts, and the pause gives MO2 time to tidy up after the game (Root Builder clears the
/// root files from the Stock Game when it exits). Returns false if `cancel` was set first.
pub fn wait_for_game_exit(layout: &Layout, poll: Duration, cancel: &AtomicBool) -> bool {
    let mut quiet_looks = 0;
    while quiet_looks < 2 {
        std::thread::sleep(poll);
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        quiet_looks = if session(layout).game_running { 0 } else { quiet_looks + 1 };
    }
    !cancel.load(Ordering::Relaxed)
}

fn mo2_processes(layout: &Layout) -> Vec<u32> {
    processes_of(&layout.mo2_exe())
}

/// Running processes started from this exact program file.
pub(crate) fn processes_of(exe: &Path) -> Vec<u32> {
    win::processes(&[&file_name(exe)])
        .into_iter()
        .filter(|(_, path)| same_path(path, exe))
        .map(|(pid, _)| pid)
        .collect()
}

/// Start `exe` through Mod Organizer 2 in `profile`, so it sees the profile's mods. MO2 must be closed. `arguments` is
/// the command line as it is, quotes included.
pub(crate) fn run_in_mo2(layout: &Layout, profile: &str, exe: &Path, arguments: &str) -> Result<()> {
    mo2::select_profile(layout, profile)?;
    mo2::register_program(layout, MO2_TOOL_EXECUTABLE, exe, arguments)?;
    spawn_detached(&layout.mo2_exe(), &[&format!("moshortcut://:{MO2_TOOL_EXECUTABLE}")], &layout.mo2())
}

/// Running programs with one of these names, started from inside `dir`: the ones a tool starts for its work.
pub(crate) fn programs_in(dir: &Path, names: &[&str]) -> Vec<u32> {
    let normal = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let inside = normal(dir) + "\\";
    win::processes(names).into_iter().filter(|(_, p)| normal(p).starts_with(&inside)).map(|(pid, _)| pid).collect()
}

/// End the programs of [`programs_in`].
pub(crate) fn end_programs(dir: &Path, names: &[&str]) {
    let pids = programs_in(dir, names);
    if !pids.is_empty() {
        win::close(&pids, Duration::ZERO);
    }
}

/// The processor time these processes used so far, in seconds.
pub(crate) fn busy_seconds(pids: &[u32]) -> f64 {
    pids.iter().filter_map(|&pid| win::processor_seconds(pid)).sum()
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Windows paths compare without case, separator style or the `\\?\` prefix.
fn same_path(a: &Path, b: &Path) -> bool {
    let normal = |p: &Path| {
        let text = p.to_string_lossy().replace('/', "\\").to_lowercase();
        text.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(text)
    };
    normal(a) == normal(b)
}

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

/// Start Skyrim with the installed list: MO2's `Default` profile, through its SKSE entry.
pub fn play(layout: &Layout) -> Result<()> {
    play_profile(layout, MO2_PROFILE)
}

/// Start Skyrim with the release candidate: the curation lab's `Curation` profile, where
/// trial mods wait for the owner's test before they go into the list.
pub fn play_candidate(layout: &Layout) -> Result<()> {
    if lab::candidate(layout).is_none() {
        return Err(Error::Precondition(format!(
            "There's no release candidate to test: MO2 has no {LAB_PROFILE} profile."
        )));
    }
    play_profile(layout, LAB_PROFILE)
}

/// How long a running MO2 gets to close before the game starts with another profile.
const PROFILE_SWITCH_TIMEOUT: Duration = Duration::from_secs(15);

/// Start Skyrim through MO2's SKSE entry with `profile`. MO2 starts the game with the
/// profile it has open, so a running MO2 with another one is closed first, the way its close
/// button does (the game isn't running, so nothing loses its mods).
pub(crate) fn play_profile(layout: &Layout, profile: &str) -> Result<()> {
    let exe = layout.mo2_exe();
    if !exe.is_file() {
        return Err(Error::Precondition("Mod Organizer 2 is not installed yet.".into()));
    }
    if session(layout).game_running {
        return Err(Error::Precondition("Skyrim is already running.".into()));
    }
    if mo2::selected_profile(layout).as_deref() != Some(profile) {
        close_mo2(layout, PROFILE_SWITCH_TIMEOUT);
        if mo2_running(layout) {
            return Err(Error::Precondition(format!(
                "Mod Organizer 2 has another profile open and didn't close. Close it, then start the {profile} profile \
                 again."
            )));
        }
        mo2::select_profile(layout, profile)?;
    }
    // The app was closed while it made the distant world: the profile may still be set for that.
    lod::recover(layout, profile)?;
    // Resolution, frame rate, upscaler and frame generation, from the player's choices and this PC.
    let settings = settings::load();
    let applied = graphics::apply(layout, profile, &settings, &hardware::detect())?;
    // The list's settings (grass distance, …), with the player's choices or the ones for the preset in use.
    listoptions::apply(layout, profile, &listoptions::for_profile(layout, profile), &settings, applied.plan.preset)?;
    if !ensure_steam(Duration::from_secs(30)) {
        return Err(Error::Precondition("Steam is not running and could not be started.".into()));
    }
    // Also set by the ini step; repeated here for workspaces set up before it existed.
    let _ = compat::ensure_high_dpi_override(&layout.stock_game().join(GAME_EXE));
    spawn_detached(&exe, &[&format!("moshortcut://:{MO2_SKSE_EXECUTABLE}")], &layout.mo2())
}

/// Open the Mod Organizer 2 window, or bring it to the front when it is already open (a
/// second MO2 of the same installation only says "already running").
pub fn open_mo2(layout: &Layout) -> Result<()> {
    let exe = layout.mo2_exe();
    if !exe.is_file() {
        return Err(Error::Precondition("Mod Organizer 2 is not installed yet.".into()));
    }
    if win::focus(&mo2_processes(layout)) {
        return Ok(());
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

/// Processes and their windows.
#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{
        CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GdiFlush, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::{PW_CLIENTONLY, PrintWindow};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetClientRect, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        PW_RENDERFULLCONTENT, PostMessageW, SW_RESTORE, SetForegroundWindow, ShowWindow, WM_CLOSE,
    };

    use crate::gametest::camera::Pixels;

    /// Running processes with one of `names` as their executable, with their full paths.
    pub fn processes(names: &[&str]) -> Vec<(u32, PathBuf)> {
        let mut found = Vec::new();
        // SAFETY: the snapshot handle is checked and closed; the entry is sized as the API requires.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return found;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if names.iter().any(|wanted| wanted.eq_ignore_ascii_case(&name))
                    && let Some(path) = image_path(entry.th32ProcessID)
                {
                    found.push((entry.th32ProcessID, path));
                }
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        found
    }

    fn image_path(pid: u32) -> Option<PathBuf> {
        // SAFETY: the process handle is checked and closed; the buffer length is passed in.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len) != 0;
            CloseHandle(process);
            ok.then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize])))
        }
    }

    /// The processor time a process used so far. None when it ended.
    pub fn processor_seconds(pid: u32) -> Option<f64> {
        // SAFETY: the process handle is checked and closed; the times are valid out pointers.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut times: [FILETIME; 4] = std::mem::zeroed();
            let [created, exited, kernel, user] = &mut times;
            let ok = GetProcessTimes(process, created, exited, kernel, user) != 0;
            CloseHandle(process);
            let ticks = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
            ok.then(|| (ticks(&times[2]) + ticks(&times[3])) as f64 / 1e7)
        }
    }

    /// Visible top-level windows of the given processes (dialogs owned by them excluded).
    fn main_windows(pids: &[u32]) -> Vec<HWND> {
        struct Search<'a> {
            pids: &'a [u32],
            found: Vec<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
            // SAFETY: `lparam` is the `Search` passed to EnumWindows below, alive for the call.
            unsafe {
                let search = &mut *(lparam as *mut Search);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if search.pids.contains(&pid) && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
                    search.found.push(hwnd);
                }
            }
            1
        }
        let mut search = Search { pids, found: Vec::new() };
        // SAFETY: the callback only reads window properties and writes into `search`.
        unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
        search.found
    }

    /// Bring the first window of these processes to the front. False when they have none.
    pub fn focus(pids: &[u32]) -> bool {
        let Some(&hwnd) = main_windows(pids).first() else { return false };
        // SAFETY: plain window calls on a handle that EnumWindows just returned.
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
        true
    }

    /// The inside of the processes' first window, drawn by Windows into a bitmap of ours.
    pub fn picture(pids: &[u32]) -> Option<Pixels> {
        let hwnd = *main_windows(pids).first()?;
        // SAFETY: a handle EnumWindows just returned; each GDI object is checked, and freed before returning. The
        // bitmap's bits are read while it lives, for the size it was made with.
        unsafe {
            // Real pixels, not the ones Windows scales for programs that don't know the screen's scale.
            let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut rect = std::mem::zeroed();
            let sized = IsIconic(hwnd) == 0 && GetClientRect(hwnd, &mut rect) != 0;
            let (width, height) = (rect.right, rect.bottom);
            let mut got = None;
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if sized && width > 0 && height > 0 && !dc.is_null() {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // Negative: from the top row down.
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if !bitmap.is_null() && !bits.is_null() {
                    let old = SelectObject(dc, bitmap);
                    if PrintWindow(hwnd, dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0 {
                        GdiFlush();
                        let len = width as usize * height as usize * 4;
                        let bgra = std::slice::from_raw_parts(bits as *const u8, len).to_vec();
                        got = Some(Pixels { width: width as usize, height: height as usize, bgra });
                    }
                    SelectObject(dc, old);
                }
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if !before.is_null() {
                SetThreadDpiAwarenessContext(before);
            }
            got
        }
    }

    /// Ask every visible top-level window of the processes to close, owned dialogs included.
    pub fn ask_close(pids: &[u32]) {
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
            // SAFETY: `lparam` is the pid slice passed to EnumWindows below, alive for the call.
            unsafe {
                let pids = &*(lparam as *const &[u32]);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pids.contains(&pid) && IsWindowVisible(hwnd) != 0 {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            1
        }
        // SAFETY: the callback only reads window properties and posts messages.
        unsafe { EnumWindows(Some(visit), &pids as *const &[u32] as LPARAM) };
    }

    /// Ask the processes' windows to close, then end the processes still running after `timeout`.
    /// Returns true when one had to be ended.
    pub fn close(pids: &[u32], timeout: Duration) -> bool {
        let mut ended = false;
        // SAFETY: handles are checked, waited on and closed; messages go to windows EnumWindows found.
        unsafe {
            let handles: Vec<HANDLE> = pids
                .iter()
                .map(|&pid| OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid))
                .filter(|handle| !handle.is_null())
                .collect();
            for hwnd in main_windows(pids) {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            let deadline = Instant::now() + timeout;
            for handle in handles {
                let left = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
                if WaitForSingleObject(handle, left) == WAIT_TIMEOUT {
                    TerminateProcess(handle, 1);
                    ended = true;
                }
                CloseHandle(handle);
            }
        }
        ended
    }
}

#[cfg(not(windows))]
mod win {
    use std::path::PathBuf;
    use std::time::Duration;

    pub fn processes(_names: &[&str]) -> Vec<(u32, PathBuf)> {
        Vec::new()
    }

    pub fn processor_seconds(_pid: u32) -> Option<f64> {
        None
    }

    pub fn focus(_pids: &[u32]) -> bool {
        false
    }

    pub fn picture(_pids: &[u32]) -> Option<crate::gametest::camera::Pixels> {
        None
    }

    pub fn ask_close(_pids: &[u32]) {}

    pub fn close(_pids: &[u32], _timeout: Duration) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_compare_like_windows_does() {
        assert!(same_path(
            Path::new(r"C:\Games\Sovngarde\MO2\ModOrganizer.exe"),
            Path::new("c:/games/sovngarde/mo2/modorganizer.exe")
        ));
        assert!(same_path(Path::new(r"\\?\C:\Games\SkyrimSE.exe"), Path::new(r"C:\Games\SkyrimSE.exe")));
        assert!(!same_path(Path::new(r"C:\Games\SkyrimSE.exe"), Path::new(r"D:\Games\SkyrimSE.exe")));
    }

    #[test]
    fn this_test_is_seen_running() {
        let me = std::env::current_exe().unwrap();
        let name = file_name(&me);
        let found = programs_in(me.parent().unwrap(), &[&name]);
        assert_eq!(found.contains(&std::process::id()), cfg!(windows));
        assert!(programs_in(&me.join("elsewhere"), &[&name]).is_empty());
        assert!(!cfg!(windows) || busy_seconds(&[std::process::id()]) >= 0.0);
    }

    #[test]
    fn nothing_runs_from_an_empty_workspace() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(session(&Layout::new(dir.path())), PlaySession::default());
        assert_eq!(close_mo2(&Layout::new(dir.path()), Duration::from_millis(10)), 0);
        let started = Instant::now();
        assert!(wait_for_game_exit(&Layout::new(dir.path()), Duration::from_millis(10), &AtomicBool::new(false)));
        assert!(!wait_for_game_exit(&Layout::new(dir.path()), Duration::from_millis(10), &AtomicBool::new(true)));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(windows)]
    #[test]
    fn running_processes_are_found_by_full_path() {
        let exe = std::env::current_exe().unwrap();
        let found = win::processes(&[&file_name(&exe)]);
        assert!(found.iter().any(|(pid, path)| *pid == std::process::id() && same_path(path, &exe)), "{found:?}");
    }

    /// A process without windows ignores the close request and is ended after the timeout.
    #[cfg(windows)]
    #[test]
    fn processes_that_do_not_close_are_ended() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/c", "ping -n 30 127.0.0.1 >nul"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let started = Instant::now();
        win::close(&[child.id()], Duration::from_millis(300));
        let status = child.wait().unwrap();
        assert!(!status.success());
        assert!(started.elapsed() < Duration::from_secs(10));
    }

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
