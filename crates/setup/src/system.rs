//! The Windows pieces the setup uses: language, known folders, processes, shortcuts, the app's "running" mutex,
//! message boxes and rounded window corners.
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HWND, WAIT_OBJECT_0};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, SYNCHRONIZATION_SYNCHRONIZE, TerminateProcess,
    WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    SHChangeNotify, SHGetKnownFolderPath, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW};
use windows::core::{GUID, HSTRING, Interface, PWSTR};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// "pt-BR" when Windows shows Portuguese, else "en-US".
pub fn windows_language() -> &'static str {
    let lang = unsafe { GetUserDefaultUILanguage() };
    if lang & 0x3ff == 0x16 { "pt-BR" } else { "en-US" }
}

fn env_dir(var: &str, fallback: &[&str]) -> PathBuf {
    if let Some(v) = std::env::var_os(var) {
        return PathBuf::from(v);
    }
    let mut p = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    p.extend(fallback);
    p
}

/// `%LOCALAPPDATA%`
pub fn local_appdata() -> PathBuf {
    env_dir("LOCALAPPDATA", &["AppData", "Local"])
}

/// `%APPDATA%`
pub fn roaming_appdata() -> PathBuf {
    env_dir("APPDATA", &["AppData", "Roaming"])
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const c_void));
        path
    }
}

/// The Start menu's Programs folder (this user's).
pub fn start_menu_programs() -> PathBuf {
    known_folder(&FOLDERID_Programs).unwrap_or_else(|| roaming_appdata().join(r"Microsoft\Windows\Start Menu\Programs"))
}

/// The desktop (follows a desktop moved to OneDrive).
pub fn desktop() -> PathBuf {
    known_folder(&FOLDERID_Desktop).unwrap_or_else(|| env_dir("USERPROFILE", &[]).join("Desktop"))
}

/// A native message box: only when even the setup window can't open (no WebView2, for example).
pub fn message(title: &str, text: &str, error: bool) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | if error { MB_ICONERROR } else { MB_ICONINFORMATION },
        );
    }
}

/// Windows 11's rounded corners on a window without a frame (does nothing on Windows 10).
pub fn round_corners(hwnd: isize) {
    let preference = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut c_void),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const c_void,
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

/// Starts a program that keeps running after this one exits.
pub fn spawn_detached(exe: &Path, args: &[String]) -> std::io::Result<()> {
    Command::new(exe)
        .args(args)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

/// Whether Sovngarde's window is open: the app holds this mutex while it runs (not `Sovngarde.exe mcp`).
pub fn app_running(mutex: &str) -> bool {
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(mutex)) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
        }
    }
}

/// Waits for a process to exit. True when it is gone.
pub fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            return true;
        };
        let result = WaitForSingleObject(handle, timeout.as_millis().min(u32::MAX as u128) as u32);
        let _ = CloseHandle(handle);
        result == WAIT_OBJECT_0
    }
}

fn process_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(handle);
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// True when `path` is inside `dir` (case-insensitive, either slash).
pub fn is_inside(path: &Path, dir: &Path) -> bool {
    let a = path.to_string_lossy().to_lowercase().replace('/', "\\");
    let mut b = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    if !b.ends_with('\\') {
        b.push('\\');
    }
    a.starts_with(&b)
}

/// Processes running a program from inside `dir`, except this one.
pub fn processes_in(dir: &Path) -> Vec<u32> {
    let me = unsafe { GetCurrentProcessId() };
    let mut pids = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return pids;
        };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                if pid != me && pid != 0 && process_path(pid).is_some_and(|p| is_inside(&p, dir)) {
                    pids.push(pid);
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    pids
}

/// Ends every process running from inside `dir` and waits for each (up to 3 s). Returns how many.
pub fn kill_processes_in(dir: &Path) -> usize {
    let pids = processes_in(dir);
    for &pid in &pids {
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                let _ = TerminateProcess(handle, 1);
                WaitForSingleObject(handle, 3000);
                let _ = CloseHandle(handle);
            }
        }
    }
    pids.len()
}

/// A `.lnk` shortcut to `target`, with the target's own icon.
pub fn create_shortcut(lnk: &Path, target: &Path, description: &str) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
        link.SetDescription(&HSTRING::from(description))?;
        if let Some(dir) = lnk.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk.as_os_str()), true)?;
    }
    Ok(())
}

/// Explorer redraws icons (an app installed or removed).
pub fn notify_explorer() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Today as YYYYMMDD ("Installed on" in Installed apps).
pub fn today() -> String {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}{:02}{:02}", st.wYear, st.wMonth, st.wDay)
}

/// Deletes a saved Windows credential (generic), if it exists.
pub fn delete_credential(target: &str) {
    unsafe {
        let _ = CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None);
    }
}

/// Deletes files after this process exits (a running program can't delete itself).
pub fn delete_after_exit(paths: &[PathBuf]) {
    let mut cmd = String::from("ping 127.0.0.1 -n 4 >nul");
    for p in paths {
        let p = p.display();
        cmd.push_str(&format!(" & del /f /q \"{p}\" 2>nul"));
    }
    // raw_arg: the quotes reach cmd as written (args() would escape them as \").
    let _ = Command::new("cmd").arg("/c").raw_arg(&cmd).creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS).spawn();
}
