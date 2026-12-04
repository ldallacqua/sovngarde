//! `Sovngarde-Setup-<version>.exe`: installs, updates or uninstalls Sovngarde for the current user.
//!
//! ```text
//! Sovngarde-Setup.exe                          the window (language from the app's settings, else Windows')
//!   --lang pt-BR|en-US                         the window's language
//!   --dir FOLDER                               where to install (first install only)
//!   --update --wait-pid PID [--relaunch]       started by the app: waits for it to close, updates, reopens it
//!   --silent                                   no window: installs or updates where Sovngarde is installed
//!                                              (errors in %TEMP%\Sovngarde-Setup.log)
//! uninstall.exe --uninstall [--silent] [--delete-settings]
//! ```
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Sovngarde's setup runs on Windows only.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    app::main();
}

#[cfg(windows)]
mod app {
    use std::cmp::Ordering;
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use sovngarde_setup::install::{self, APP_EXE, APP_MUTEX, MARKER};
    use sovngarde_setup::window::{self, Control};
    use sovngarde_setup::{VERSION, arg, compare_versions, has, payload, system};

    const TITLE: &str = "Sovngarde";
    const WIDTH: f64 = 760.0;
    const HEIGHT: f64 = 600.0;
    /// How long an update waits for the app (it closes Mod Organizer 2 first).
    const APP_EXIT_TIMEOUT: Duration = Duration::from_secs(120);
    const ISSUES: &str = "https://github.com/ldallacqua/sovngarde/issues";

    fn log(text: &str) {
        if let Ok(mut f) =
            fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("Sovngarde-Setup.log"))
        {
            let _ = writeln!(f, "[{}] {text}", system::today());
        }
    }

    fn webview_data(kind: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sovngarde-{kind}-{}", std::process::id()))
    }

    /// The window's language: asked for, else the app's, else Windows'.
    fn language(args: &[String]) -> String {
        match arg(args, "--lang").as_deref() {
            Some("pt" | "pt-BR") => "pt-BR".into(),
            Some("en" | "en-US") => "en-US".into(),
            _ => install::app_settings().0.unwrap_or_else(|| system::windows_language().to_string()),
        }
    }

    fn webview_missing(error: &str) {
        let pt = system::windows_language() == "pt-BR";
        system::message(
            TITLE,
            &if pt {
                format!(
                    "Não deu para abrir o instalador: {error}\n\nEle precisa do Microsoft Edge WebView2, que já vem no \
                     Windows 11. Instale em https://go.microsoft.com/fwlink/p/?LinkId=2124703 e tente de novo."
                )
            } else {
                format!(
                    "Couldn't open the setup: {error}\n\nIt needs Microsoft Edge WebView2, built into Windows 11. Get it \
                     at https://go.microsoft.com/fwlink/p/?LinkId=2124703 and try again."
                )
            },
            true,
        );
    }

    /// Waits until the app's window is closed: the process the app named, then its mutex.
    fn wait_for_app(pid: Option<u32>, timeout: Duration) -> bool {
        let start = Instant::now();
        if let Some(pid) = pid
            && !system::wait_for_exit(pid, timeout)
        {
            return false;
        }
        while system::app_running(APP_MUTEX) {
            if start.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        true
    }

    fn open_app(dir: &Path) -> bool {
        system::spawn_detached(&dir.join(APP_EXE), &[]).is_ok()
    }

    fn open_url(url: &str) {
        if url.starts_with("https://github.com/ldallacqua/sovngarde") {
            let _ = system::spawn_detached(Path::new("explorer.exe"), &[url.to_string()]);
        }
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("uninstall.exe"));
        let bytes = match fs::read(&me) {
            Ok(b) => b,
            Err(e) => {
                system::message(TITLE, &format!("{}: {e}", me.display()), true);
                std::process::exit(1);
            }
        };
        let (program, payload) = payload::split(&bytes);
        match payload {
            Some(payload) if !has(&args, "--uninstall") => setup(&args, program, payload),
            _ => uninstall(&args, &me),
        }
    }

    // ───────────────────────────── install / update ─────────────────────────────

    fn setup(args: &[String], program: &[u8], payload: &[u8]) {
        let manifest = match payload::manifest(payload) {
            Ok(m) => m,
            Err(e) => {
                log(&format!("broken setup: {e}"));
                system::message(
                    TITLE,
                    &format!("This setup file is damaged: {e}\n\nDownload it again from GitHub."),
                    true,
                );
                std::process::exit(1);
            }
        };
        let silent = has(args, "--silent");
        let update = has(args, "--update");
        let relaunch = has(args, "--relaunch");
        let wait_pid = arg(args, "--wait-pid").and_then(|p| p.parse::<u32>().ok());
        let installed = install::installed();
        let dir = arg(args, "--dir")
            .map(|d| install::normalize(Path::new(&d)))
            .filter(|_| installed.is_none())
            .or_else(|| installed.as_ref().map(|i| i.dir.clone()))
            .unwrap_or_else(install::default_dir);

        if silent {
            let code = silent_install(&dir, program, payload, wait_pid, relaunch);
            std::process::exit(code);
        }

        let state = match &installed {
            None => "new",
            Some(i) => match compare_versions(&i.version, &manifest.version) {
                Ordering::Less => "update",
                Ordering::Equal => "same",
                Ordering::Greater => "newer",
            },
        };
        let init = json!({
            "mode": "install",
            "state": state,
            "auto": update,
            "lang": language(args),
            "version": manifest.version,
            "installedVersion": installed.as_ref().map(|i| i.version.clone()),
            "dir": dir,
            "canChangeDir": installed.is_none() && !update,
            "size": manifest.size + program.len() as u64,
            "appRunning": system::app_running(APP_MUTEX),
            "workspace": Value::Null,
            "settingsDir": Value::Null,
            "hasSettings": false,
        });

        let dir = Arc::new(Mutex::new(dir));
        let busy = Arc::new(AtomicBool::new(false));
        let program = program.to_vec();
        let payload = payload.to_vec();
        let data = webview_data("setup");
        let options =
            window::Options { title: TITLE.into(), width: WIDTH, height: HEIGHT, init, webview_data: data.clone() };
        let mut watcher_started = false;
        let result = window::run(options, move |v: Value, control| {
            if !watcher_started {
                watcher_started = true;
                watch_app(control.clone());
            }
            match v.get("t").and_then(Value::as_str).unwrap_or("") {
                "dirPicked" => {
                    let chosen = install::normalize(Path::new(v.get("dir").and_then(Value::as_str).unwrap_or("")));
                    let ok = install::writable(&chosen);
                    if ok {
                        *dir.lock().unwrap() = chosen.clone();
                    }
                    control.send(json!({"t": "dir", "dir": chosen, "ok": ok}));
                }
                "install" => {
                    if busy.swap(true, AtomicOrdering::SeqCst) {
                        return;
                    }
                    let target = dir.lock().unwrap().clone();
                    let desktop = if update || installed_somewhere(&target) {
                        None
                    } else {
                        Some(v.get("desktopShortcut").and_then(Value::as_bool).unwrap_or(true))
                    };
                    let (control, busy, program, payload) =
                        (control.clone(), busy.clone(), program.clone(), payload.clone());
                    std::thread::spawn(move || {
                        let result = run_install(&control, &target, &program, &payload, desktop, wait_pid);
                        match result {
                            Ok(res) => {
                                let reopened = relaunch && open_app(&target);
                                control.send(json!({"t": "done", "ok": true, "result": res, "reopened": reopened}));
                            }
                            Err(e) => {
                                log(&format!("install failed: {e}"));
                                control.send(json!({"t": "done", "ok": false, "error": e}));
                            }
                        }
                        busy.store(false, AtomicOrdering::SeqCst);
                    });
                }
                "open" => {
                    open_app(&dir.lock().unwrap());
                    control.close();
                }
                "openUrl" => open_url(v.get("url").and_then(Value::as_str).unwrap_or(ISSUES)),
                "close" => {
                    if busy.load(AtomicOrdering::SeqCst) {
                        control.send(json!({"t": "busy"}));
                    } else {
                        control.close();
                    }
                }
                _ => {}
            }
        });
        window::clean_webview_data(&data);
        if let Err(e) = result {
            log(&format!("window: {e}"));
            webview_missing(&e);
            std::process::exit(1);
        }
    }

    fn installed_somewhere(dir: &Path) -> bool {
        dir.join(MARKER).exists()
    }

    /// Tells the page when the app's window opens or closes, so "Install" waits for it.
    fn watch_app(control: Control) {
        std::thread::spawn(move || {
            let mut last = None;
            loop {
                let running = system::app_running(APP_MUTEX);
                if last != Some(running) {
                    last = Some(running);
                    control.send(json!({"t": "appRunning", "running": running}));
                }
                std::thread::sleep(Duration::from_millis(700));
            }
        });
    }

    fn run_install(
        control: &Control,
        dir: &Path,
        program: &[u8],
        payload: &[u8],
        desktop: Option<bool>,
        wait_pid: Option<u32>,
    ) -> Result<Value, String> {
        if wait_pid.is_some() || system::app_running(APP_MUTEX) {
            control.send(json!({"t": "step", "id": "wait", "state": "running"}));
            if !wait_for_app(wait_pid, APP_EXIT_TIMEOUT) {
                return Err("Sovngarde is still open. Close it and try again.".into());
            }
            control.send(json!({"t": "step", "id": "wait", "state": "ok"}));
        }
        if !install::writable(dir) {
            return Err(format!("Can't write to {} without admin rights. Pick a folder of your own.", dir.display()));
        }
        let request =
            install::Request { dir: dir.to_path_buf(), payload, uninstaller: program, desktop_shortcut: desktop };
        install::install(&request, &|m| control.send(m))
    }

    fn silent_install(dir: &Path, program: &[u8], payload: &[u8], wait_pid: Option<u32>, relaunch: bool) -> i32 {
        if !wait_for_app(wait_pid, APP_EXIT_TIMEOUT) {
            log("update skipped: Sovngarde didn't close");
            return 2;
        }
        let request =
            install::Request { dir: dir.to_path_buf(), payload, uninstaller: program, desktop_shortcut: None };
        match install::install(&request, &|_| {}) {
            Ok(res) => {
                log(&format!("Sovngarde installed: {res}"));
                if relaunch {
                    open_app(dir);
                }
                0
            }
            Err(e) => {
                log(&format!("Sovngarde not installed: {e}"));
                1
            }
        }
    }

    // ───────────────────────────── uninstall ─────────────────────────────

    fn uninstall(args: &[String], me: &Path) {
        let silent = has(args, "--silent");
        let installed = install::installed();
        let dir = arg(args, "--dir")
            .map(PathBuf::from)
            .or_else(|| installed.as_ref().map(|i| i.dir.clone()))
            .or_else(|| me.parent().filter(|d| d.join(MARKER).exists()).map(Path::to_path_buf));
        let Some(dir) = dir else {
            if !silent {
                let pt = language(args) == "pt-BR";
                system::message(
                    TITLE,
                    if pt { "O Sovngarde não está instalado." } else { "Sovngarde isn't installed." },
                    false,
                );
            }
            std::process::exit(0);
        };

        // Run from a copy in %TEMP%: a program can't delete its own folder while it runs from it.
        if system::is_inside(me, &dir) && !has(args, "--from-temp") {
            let copy = std::env::temp_dir().join(format!("Sovngarde-Uninstall-{}.exe", std::process::id()));
            let mut next: Vec<String> = args.iter().filter(|a| *a != "--uninstall").cloned().collect();
            next.splice(
                0..0,
                ["--uninstall".to_string(), "--from-temp".to_string(), "--dir".to_string(), dir.display().to_string()],
            );
            if fs::copy(me, &copy).is_ok() && system::spawn_detached(&copy, &next).is_ok() {
                return;
            }
            log("couldn't run the uninstaller from %TEMP%; running in place");
        }
        let from_temp = has(args, "--from-temp");
        let cleanup = || {
            if from_temp {
                system::delete_after_exit(&[me.to_path_buf()]);
            }
        };

        if silent {
            let code = match wait_for_app(None, APP_EXIT_TIMEOUT)
                .then(|| install::uninstall(&dir, has(args, "--delete-settings"), &|_| {}))
            {
                Some(Ok(res)) => {
                    log(&format!("Sovngarde uninstalled: {res}"));
                    0
                }
                Some(Err(e)) => {
                    log(&format!("Sovngarde not uninstalled: {e}"));
                    1
                }
                None => {
                    log("uninstall skipped: Sovngarde didn't close");
                    2
                }
            };
            cleanup();
            std::process::exit(code);
        }

        let (_, workspace) = install::app_settings();
        let settings_dir = install::settings_dir();
        let version = install::read_marker(&dir)
            .map(|m| m.version)
            .or(installed.map(|i| i.version))
            .unwrap_or_else(|| VERSION.into());
        let init = json!({
            "mode": "uninstall",
            "state": "same",
            "auto": false,
            "lang": language(args),
            "version": version,
            "installedVersion": version,
            "dir": dir,
            "canChangeDir": false,
            "size": 0,
            "appRunning": system::app_running(APP_MUTEX),
            "workspace": workspace.unwrap_or_else(install::default_workspace),
            "settingsDir": settings_dir,
            "hasSettings": settings_dir.exists(),
        });
        let busy = Arc::new(AtomicBool::new(false));
        let data = webview_data("uninstall");
        let options =
            window::Options { title: TITLE.into(), width: WIDTH, height: HEIGHT, init, webview_data: data.clone() };
        let mut watcher_started = false;
        let result = window::run(options, move |v: Value, control| {
            if !watcher_started {
                watcher_started = true;
                watch_app(control.clone());
            }
            match v.get("t").and_then(Value::as_str).unwrap_or("") {
                "uninstall" => {
                    if busy.swap(true, AtomicOrdering::SeqCst) {
                        return;
                    }
                    let delete_settings = v.get("deleteSettings").and_then(Value::as_bool).unwrap_or(false);
                    let (control, busy, dir) = (control.clone(), busy.clone(), dir.clone());
                    std::thread::spawn(move || {
                        let result = if wait_for_app(None, APP_EXIT_TIMEOUT) {
                            install::uninstall(&dir, delete_settings, &|m| control.send(m))
                        } else {
                            Err("Sovngarde is still open. Close it and try again.".into())
                        };
                        match result {
                            Ok(res) => control.send(json!({"t": "done", "ok": true, "result": res})),
                            Err(e) => {
                                log(&format!("uninstall failed: {e}"));
                                control.send(json!({"t": "done", "ok": false, "error": e}));
                            }
                        }
                        busy.store(false, AtomicOrdering::SeqCst);
                    });
                }
                "openUrl" => open_url(v.get("url").and_then(Value::as_str).unwrap_or(ISSUES)),
                "close" => {
                    if busy.load(AtomicOrdering::SeqCst) {
                        control.send(json!({"t": "busy"}));
                    } else {
                        control.close();
                    }
                }
                _ => {}
            }
        });
        window::clean_webview_data(&data);
        cleanup();
        if let Err(e) = result {
            log(&format!("window: {e}"));
            webview_missing(&e);
            std::process::exit(1);
        }
    }
}
