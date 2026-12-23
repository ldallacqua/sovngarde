//! FasterNGIO: the grass cache (decision 0004). It has a real command line, so there is no window to press; the
//! Windows command prompt runs it only to keep its words in a file.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::IoContext;
use crate::events::StepContext;
use crate::ini::IniDocument;
use crate::manifest::ListOption;
use crate::workspace::Layout;
use crate::{Error, Result, generated, launch, listoptions, mo2};

use super::{Step, Tracker, state_dir};

/// Every world with ground, and grass inside objects found with the processor: the same on every PC, and seconds long.
pub const ARGUMENTS: &str = "--world all --reject cpu";
/// No Grass In Objects' settings, under Data.
const SETTINGS: [&str; 3] = ["SKSE", "Plugins", "GrassControl.ini"];
const POLL: Duration = Duration::from_millis(500);
const START_TIMEOUT: Duration = Duration::from_secs(3 * 60);
/// It takes seconds here. A slow PC with a long list gets this.
const RUN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

pub(super) fn make(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    out: &Path,
    tracker: &mut Tracker,
) -> Result<Vec<String>> {
    // The game must only read the cache, or it grows the grass the cache left out. The setting comes with the cache:
    // without the one, the other has nothing to read. The list's settings are built on this copy at the next Play
    // (`listoptions::apply`), so its two values reach the game and the list's own values still win.
    let settings = SETTINGS.iter().fold(out.to_path_buf(), |dir, part| dir.join(part));
    let folder = settings.parent().unwrap_or(out);
    std::fs::create_dir_all(folder).at(folder)?;
    with_cache(list_settings(layout, profile).as_deref())?.save(&settings)?;

    let exe = Step::Grass.exe(layout);
    let log = state_dir(layout, profile).join("grass.log");
    if log.exists() {
        std::fs::remove_file(&log).at(&log)?;
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // cmd strips the first and the last quote of what follows /c.
    let line = format!(
        "/d /c \"\"{}\" --out \"{}\" {ARGUMENTS} --threads {} --ngio-config \"{}\" > \"{}\" 2>&1\"",
        exe.display(),
        out.join("Grass").display(),
        (threads * 2 / 3).max(2),
        settings.display(),
        log.display(),
    );
    launch::run_in_mo2(layout, profile, &command_prompt(), &line)?;

    let started = Instant::now();
    let mut seen = false;
    loop {
        std::thread::sleep(POLL);
        if ctx.is_cancelled() {
            stop(layout, &exe);
            return Err(Error::Cancelled);
        }
        let lines = read(&log);
        let count = progress(&lines);
        tracker.set(count.as_ref().map(|(world, _)| world.as_str()), count.as_ref().and_then(|(_, n)| *n));
        tracker.save(ctx);
        seen |= !lines.is_empty() || !launch::processes_of(&exe).is_empty();
        if !launch::mo2_running(layout) && launch::processes_of(&exe).is_empty() && started.elapsed() > POLL * 10 {
            break;
        }
        if started.elapsed() > if seen { RUN_TIMEOUT } else { START_TIMEOUT } {
            stop(layout, &exe);
            return Err(Error::Other(format!("FasterNGIO didn't finish. Its log: {}", log.display())));
        }
    }
    let worlds =
        finished(&read(&log)).map_err(|why| Error::Other(format!("FasterNGIO {why}. Its log: {}", log.display())))?;
    Ok(worlds)
}

fn command_prompt() -> PathBuf {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    windows.join("System32").join("cmd.exe")
}

fn stop(layout: &Layout, exe: &Path) {
    launch::close_program(exe, Duration::from_secs(5));
    launch::close_mo2(layout, Duration::from_secs(15));
}

fn read(log: &Path) -> Vec<String> {
    let bytes = std::fs::read(log).unwrap_or_default();
    String::from_utf8_lossy(&bytes).lines().map(String::from).collect()
}

/// The No Grass In Objects settings the game uses: the copy that wins, most often the list settings mod's. `None`: no
/// mod has any, and the program's defaults are the game's.
fn list_settings(layout: &Layout, profile: &str) -> Option<PathBuf> {
    let profile_dir = layout.mo2().join("profiles").join(profile);
    mo2::read_modlist_in(&profile_dir)
        .into_iter()
        .filter(|m| m.enabled && m.managed && !m.separator)
        .filter(|m| !generated::is_output_mod(&m.name))
        .map(|m| SETTINGS.iter().fold(layout.mo2_mods().join(m.name), |dir, part| dir.join(part)))
        .find(|path| path.is_file())
}

/// The list's values that decide which grass the cache has, for the fingerprint. The settings file itself won't do: No
/// Grass In Objects fills in its missing values while the game runs.
pub(super) fn list_values(layout: &Layout, profile: &str) -> String {
    values_that_matter(&listoptions::for_profile(layout, profile))
}

fn values_that_matter(options: &[ListOption]) -> String {
    // How far grass is drawn, what is asked, and the cache switches change no file of the cache.
    const OTHER: [&str; 5] = ["distance", "fade-range", "cache", "message", "warning"];
    let values: BTreeSet<String> = options
        .iter()
        .flat_map(|o| &o.choices)
        .flat_map(|c| &c.ini)
        .filter(|v| v.file.to_lowercase().ends_with("grasscontrol.ini"))
        .filter(|v| !OTHER.iter().any(|o| v.key.to_lowercase().contains(o)) && v.key != "DynDOLOD-Grass-Mode")
        .map(|v| format!("{} {}={}\n", v.section, v.key, v.value))
        .collect();
    values.into_iter().collect()
}

fn with_cache(settings: Option<&Path>) -> Result<IniDocument> {
    let mut ini = settings.map(IniDocument::load).transpose()?.unwrap_or_default();
    ini.set("GrassConfig", "Use-grass-cache", "true");
    ini.set("GrassConfig", "Only-load-from-cache", "true");
    Ok(ini)
}

/// "world Tamriel (0000003C): 11187 cell(s) -> …" → "Tamriel".
fn world(line: &str) -> Option<&str> {
    line.split_once("] world ")?.1.split_once(" (").map(|(name, _)| name)
}

/// The world it's on, with the worlds done and their total when the log said it.
fn progress(lines: &[String]) -> Option<(String, Option<(u64, u64)>)> {
    let worlds: Vec<&str> = lines.iter().filter_map(|l| world(l)).collect();
    let number = |text: &str| text.split_whitespace().next()?.parse::<u64>().ok();
    let total = lines.iter().find_map(|l| {
        let line = l.split_once("] [info] ")?.1;
        line.contains("worldspace(s) with LAND records").then(|| number(line))?
    });
    let done = worlds.len().saturating_sub(1) as u64;
    Some((worlds.last()?.to_string(), total.map(|t| (done.min(t), t))))
}

/// The worlds of a run that finished with no cell failed, or what went wrong.
fn finished(lines: &[String]) -> std::result::Result<Vec<String>, String> {
    let end = lines.iter().rev().find(|l| l.contains("worldspace(s): wrote "));
    let Some(end) = end else {
        let last = lines.iter().rev().find(|l| !l.trim().is_empty());
        return Err(match last {
            Some(last) => format!("stopped before the end: {last}"),
            None => "wrote no log: Mod Organizer 2 didn't start it".into(),
        });
    };
    let number = |after: &str| -> Option<u64> {
        end.split_once(after)?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    };
    match (number(": wrote "), number("failed ")) {
        (Some(wrote), Some(0)) if wrote > 0 => Ok(lines.iter().filter_map(|l| world(l)).map(String::from).collect()),
        _ => Err(format!("didn't make the whole cache: {end}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(end: &str) -> Vec<String> {
        [
            "[2026-12-22 19:27:20.542] [info] 40 worldspace(s) with LAND records; skipping 2 as the NGIO settings ask",
            "[2026-12-22 19:27:20.580] [info] world Tamriel (0000003C): 11187 cell(s) -> C:\\Out",
            "[2026-12-22 19:27:30.580] [info] world ccKRTSSE001QNWorld (FE03FA5F): 35 cell(s) -> C:\\Out",
            end,
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn a_cache_counts_only_when_every_cell_was_made() {
        let good = "[2026-12-22 19:27:30.743] [info] all 40 worldspace(s): wrote 6656 file(s), skipped 0, empty 45077, \
                    failed 0, blades=13320746 rejected=1628450 in 11.40s";
        assert_eq!(finished(&log(good)).unwrap(), ["Tamriel", "ccKRTSSE001QNWorld"]);
        assert!(finished(&log(&good.replace("failed 0", "failed 3"))).is_err());
        assert!(finished(&log(&good.replace("wrote 6656", "wrote 0"))).is_err());
        assert!(finished(&log("[error] no Data folder")).unwrap_err().contains("no Data folder"));
        assert!(finished(&[]).unwrap_err().contains("didn't start it"));
        assert_eq!(progress(&log("")), Some(("ccKRTSSE001QNWorld".into(), Some((1, 40)))));
    }

    #[test]
    fn the_cache_brings_its_two_settings_and_keeps_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("GrassControl.ini");
        std::fs::write(&path, "[GrassConfig]\r\nUse-grass-cache = false\r\nSuper-dense-mode = 8\r\n").unwrap();
        let ini = with_cache(Some(&path)).unwrap();
        assert_eq!(ini.get("GrassConfig", "Use-grass-cache"), Some("true"));
        assert_eq!(ini.get("GrassConfig", "Only-load-from-cache"), Some("true"));
        assert_eq!(ini.get("GrassConfig", "Super-dense-mode"), Some("8"));
        assert_eq!(with_cache(None).unwrap().get("GrassConfig", "Use-grass-cache"), Some("true"));
    }

    #[test]
    fn a_longer_grass_distance_keeps_the_cache() {
        let option = |distance: &str, cliffs: &str| -> ListOption {
            serde_json::from_value(serde_json::json!({
                "id": "grass-distance", "name": "Grass", "why": "Why.", "default": "game",
                "choice": [{ "id": "game", "name": "Game", "ini": [
                    { "file": "SKSE/Plugins/GrassControl.ini", "section": "GrassConfig",
                      "key": "Overwrite-grass-distance", "value": distance },
                    { "file": "SKSE/Plugins/GrassControl.ini", "section": "RayCastConfig",
                      "key": "Grass-cliffs-enabled", "value": cliffs },
                ] }],
            }))
            .unwrap()
        };
        let near = values_that_matter(&[option("-1", "false")]);
        assert_eq!(near, "RayCastConfig Grass-cliffs-enabled=false\n");
        assert_eq!(near, values_that_matter(&[option("40000", "false")]));
        assert_ne!(near, values_that_matter(&[option("-1", "true")]));
    }
}
