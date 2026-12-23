//! DynDOLOD: everything that stands on the far ground, and what hides behind it (decision 0004). Its advanced window
//! opens with the settings of a file in its own folder, so [`settings`] writes that file. Left to press: every world,
//! the quality (it loads the rules that fit the player's mods), "OK", and "Save and Exit" at the end.

use std::path::{Path, PathBuf};

use crate::error::IoContext;
use crate::events::StepContext;
use crate::ini::IniDocument;
use crate::plugin;
use crate::winui::{self, Control, Window};
use crate::workspace::Layout;
use crate::{Error, Result};

use super::boxes::{self, MessageBox};
use super::drive::{Job, Look, Next, Pilot, drive};
use super::textures::check_settings;
use super::{Quality, Step, Tracker, check_paths, paths_arguments, state_dir, write_plugin_list};

/// Where DynDOLOD keeps its window's last settings, in its folder. It writes them when "OK" is pressed.
const SETTINGS_FILE: &str = r"Edit Scripts\DynDOLOD\Presets\DynDOLOD_SSE_Default.ini";
const SECTION: &str = "DynDOLOD";
/// The rules it loaded, one line each. It saves them with the settings.
const RULES_SECTION: &str = "Skyrim LODGen";
/// Its own options. `Wizard=0` opens the advanced window at once.
const PROGRAM_FILE: &str = r"Edit Scripts\DynDOLOD\DynDOLOD_SSE.ini";
const OPTIONS_WINDOW: &str = "TfrmDynDOLODAdvanced";
const MAIN_WINDOW: &str = "TfrmMain";
const EXIT: &str = "Save and Exit";
/// The only button of the box that ends a run with an error.
const GIVE_UP: &str = "Exit DynDOLOD";
/// The line of a run that finished.
const DONE: &str = "DynDOLOD plugins generated successfully";
/// Its plugins, in load order. The last one hides what stands behind the ground.
const PLUGINS: [&str; 3] = ["DynDOLOD.esm", "DynDOLOD.esp", "Occlusion.esp"];

fn button_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Low => "Low",
        Quality::Medium => "Medium",
        Quality::High => "High",
    }
}

/// The settings, but the output folder and the worlds.
pub fn settings(quality: Quality) -> String {
    let name = button_name(quality);
    // The largest picture of a far building or tree, of a near one, and how far things that move are shown, in cells.
    let (picture, full, near, far) = match quality {
        Quality::High => (1024, 256, 11, 21),
        Quality::Medium => (1024, 256, 9, 17),
        Quality::Low => (512, 256, 7, 13),
    };
    let mut out = format!("[{SECTION}]\r\nPreset={name}\r\nPresetCopyChild={name}\r\n");
    let mut set = |key: &str, value: i32| out.push_str(&format!("{key}={value}\r\n"));
    for (key, value) in [
        ("DoObjectLOD", 1),
        // The map's own distance.
        ("Level32", 1),
        // Trees go with the objects ("ultra"), so they can be 3D near the player.
        ("DoTreeLOD", 0),
        ("UltraTreeLOD", 1),
        ("TreeLargeRef", 0),
        ("DoDynamicLOD", 1),
        ("DoOcclusion", 1),
        ("OcclusionPlugin", 1),
        ("OcclusionQuality", 2),
        // With Community Shaders' grass this makes its far models, not grass in the distance.
        ("DoGrass", 1),
        ("DoTerrainUnderside", 1),
        ("TerrainUndersideQuality", 10),
        ("TerrainUndersideHeight", 500),
        // The list has no seasons. Northern Roads' season file alone would switch them on.
        ("DoSeasons", 0),
        ("LoadCandles", 1),
        ("LoadFXGlow", 1),
        ("FakeLights", 0),
        ("FakeLightsChildWorld", 0),
        ("Windows", 1),
        ("WindowsHigh", i32::from(quality == Quality::High)),
        ("UseOrgLOD", 0),
        ("UpgradeLargeReferences", 0),
        ("WorkaroundLargeReferencesBugs", 1),
        ("DowngradeNormalReferences", 1),
        ("CopyParent", 1),
        ("TreeLODMaxTileSize", picture),
        ("ObjectLODMaxTileSize", picture),
        ("FullTextureMaxTileSize", full),
        ("NearGrid", near),
        ("FarGrid", far),
    ] {
        set(key, value);
    }
    out
}

/// What a run made.
pub(super) struct Objects {
    pub worlds: Vec<String>,
    /// In load order.
    pub plugins: Vec<String>,
}

pub(super) fn make(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    quality: Quality,
    out: &Path,
    tracker: &mut Tracker,
) -> Result<Objects> {
    let plugins = write_plugin_list(layout, profile)?;
    let folder = Step::Objects.tool().folder(layout);
    let mut program = IniDocument::load(&folder.join(PROGRAM_FILE))?;
    program.set(SECTION, "Wizard", "0");
    program.save(&folder.join(PROGRAM_FILE))?;
    let file = folder.join(SETTINGS_FILE);
    let wanted = settings(quality);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    std::fs::write(&file, format!("{wanted}OutputPath={}\\\r\n", out.display())).at(&file)?;

    let job = Job {
        name: Step::Objects.program(),
        exe: Step::Objects.exe(layout),
        arguments: paths_arguments(layout, profile, &plugins, out),
    };
    let mut pilot = ObjectsPilot::new(out, quality, &file);
    let overwrite = layout.mo2().join("overwrite");
    let aside = state_dir(layout, profile).join("leftovers");
    set_leftovers_aside(&overwrite, &aside)?;
    let log = drive(ctx, layout, profile, &job, &mut pilot, tracker);
    set_leftovers_aside(&overwrite, &aside)?;
    let log = log?;
    check_paths(&log, layout, out)?;
    check_worlds(&pilot.worlds, &log)?;
    let plugins: Vec<String> = PLUGINS.iter().filter(|p| out.join(p).is_file()).map(|p| p.to_string()).collect();
    if let Some(missing) = PLUGINS[1..].iter().find(|p| !plugins.iter().any(|made| made == *p)) {
        return Err(Error::Other(format!("DynDOLOD finished without {missing}.")));
    }
    // Read to the end: one that was cut short would stop the game at its start.
    for plugin in &plugins {
        plugin::each_record(&out.join(plugin), |_| {})?;
    }
    Ok(Objects { worlds: pilot.worlds, plugins })
}

/// DynDOLOD writes its plugins into the game's data first, which is MO2's Overwrite, and moves them at the end. Stopped
/// between the two, it leaves one there and refuses to start the next time. Moved, not deleted: it may be the player's.
fn set_leftovers_aside(overwrite: &Path, aside: &Path) -> Result<()> {
    for plugin in PLUGINS {
        let from = overwrite.join(plugin);
        if from.is_file() {
            std::fs::create_dir_all(aside).at(aside)?;
            let to = aside.join(plugin);
            std::fs::copy(&from, &to).at(&to)?;
            std::fs::remove_file(&from).at(&from)?;
        }
    }
    Ok(())
}

/// Every world was ticked, and the rules were in.
fn check_saved(file: &Path, worlds: &[String]) -> Result<()> {
    let used = IniDocument::load(file)?;
    if let Some(world) = worlds.iter().find(|w| used.get(SECTION, w) != Some("1")) {
        return Err(Error::Other(format!("DynDOLOD left out the world {world}.")));
    }
    if used.pairs(RULES_SECTION).is_empty() {
        return Err(Error::Other("DynDOLOD ran without its rules.".into()));
    }
    Ok(())
}

/// Each world has the line that says its objects were made.
fn check_worlds(worlds: &[String], log: &[String]) -> Result<()> {
    for world in worlds {
        if !log.iter().any(|l| made_world(l) == Some(world)) {
            return Err(Error::Other(format!("DynDOLOD's log doesn't say it made the objects of {world}.")));
        }
    }
    Ok(())
}

/// Presses the quality, "OK", and "Save and Exit" after the last line.
struct ObjectsPilot {
    output: PathBuf,
    quality: Quality,
    /// Where it saves its settings.
    saved: PathBuf,
    /// The quality was pressed.
    asked: bool,
    /// Its rules are in.
    loaded: bool,
    started: bool,
    /// What it saved on "OK" was read.
    checked: bool,
    done: bool,
    /// "Save and Exit" was pressed. Its plugins are written after that.
    saving: bool,
    /// The error its log names. The box that follows leaves out the first sentence.
    error: Option<String>,
    worlds: Vec<String>,
    /// Worlds it has started on.
    begun: u64,
}

impl ObjectsPilot {
    fn new(output: &Path, quality: Quality, saved: &Path) -> Self {
        Self {
            output: output.to_path_buf(),
            quality,
            saved: saved.to_path_buf(),
            asked: false,
            loaded: false,
            started: false,
            checked: false,
            done: false,
            saving: false,
            error: None,
            worlds: Vec::new(),
            begun: 0,
        }
    }

    /// The options window: the rules first, then "OK".
    fn fill(&mut self, window: &Window) -> Next {
        let controls = winui::controls(window.handle);
        let Some(ok) = winui::button(&controls, "OK") else { return Next::Wait };
        if !self.asked {
            if let Some(button) = winui::button(&controls, button_name(self.quality)) {
                self.asked = true;
                winui::press(button.handle);
            }
            return Next::Wait;
        }
        if !self.loaded {
            return Next::Wait;
        }
        if let Some(why) = boxes::wrong_output(&controls, &self.output) {
            return Next::Failed(why);
        }
        let Some(list) = controls.iter().find(|c| c.class == "TCheckListBox") else { return Next::Wait };
        self.worlds = winui::items(list.handle).iter().map(|line| world_name(line).to_string()).collect();
        if self.worlds.is_empty() {
            return Next::Failed("its window lists no worlds".into());
        }
        // The settings file names no world, so none is ticked.
        for i in 0..self.worlds.len() {
            winui::toggle(list.handle, i);
        }
        self.started = true;
        winui::press(ok.handle);
        Next::Wait
    }
}

impl Pilot for ObjectsPilot {
    fn knows(&self, window: &Window) -> bool {
        // `TApplication` is the program's own hidden owner window.
        [MAIN_WINDOW, OPTIONS_WINDOW, "TApplication"].contains(&window.class.as_str())
            || boxes::known(window, EXIT).is_some()
    }

    fn look(&mut self, look: &Look, tracker: &mut Tracker) -> Next {
        self.done |= look.lines.iter().any(|l| l.contains(DONE));
        if let Some(error) = look.lines.iter().rev().find_map(|l| fatal_error(l)) {
            self.error = Some(error.to_string());
        }
        // It loads rules once by itself when the window opens: only those after the press count.
        if self.asked {
            let line = format!("Loading {} rules", button_name(self.quality));
            self.loaded |= look.lines.iter().any(|l| l.contains(&line));
        }
        for window in look.windows {
            match boxes::known(window, EXIT) {
                Some(MessageBox::Notice) => boxes::answer(window, "OK"),
                Some(MessageBox::End) if self.saving => {}
                Some(MessageBox::End) if self.done => {
                    self.saving = true;
                    boxes::answer(window, EXIT);
                    return Next::Saving;
                }
                Some(MessageBox::End) if look.lines.is_empty() => {
                    return Next::Failed("it stopped before it finished".into());
                }
                Some(MessageBox::End) => {}
                None => {
                    if let Some(why) = error_box(window) {
                        return Next::Failed(self.error.take().unwrap_or(why));
                    }
                }
            }
        }
        if !self.started
            && let Some(window) = look.window(OPTIONS_WINDOW)
        {
            return self.fill(window);
        }
        // A wrong setting is known now, not an hour later.
        if self.started && !self.checked && look.window(OPTIONS_WINDOW).is_none() {
            self.checked = true;
            let saved = check_settings(&settings(self.quality), SECTION, &self.saved, Step::Objects.program())
                .and_then(|()| check_saved(&self.saved, &self.worlds));
            if let Err(e) = saved {
                return Next::Failed(e.to_string());
            }
        }
        for world in look.lines.iter().filter_map(|l| begun_world(l)) {
            tracker.set(Some(world), Some((self.begun, self.worlds.len() as u64)));
            self.begun += 1;
        }
        Next::Wait
    }
}

/// The words of the box that ends a run with an error, without its links.
fn error_box(window: &Window) -> Option<String> {
    let controls = winui::controls(window.handle);
    error_words(&controls)
}

fn error_words(controls: &[Control]) -> Option<String> {
    let mut buttons = controls.iter().filter(|c| c.class == "Button");
    if !buttons.any(|b| b.is_button(GIVE_UP)) {
        return None;
    }
    let words: Vec<&str> =
        controls.iter().filter(|c| c.class != "Button").flat_map(|c| c.text.split_whitespace()).collect();
    let mut plain = String::new();
    let mut tag = false;
    for c in words.join(" ").chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => plain.push(c),
            _ => {}
        }
    }
    Some(if plain.is_empty() { "it stopped with an error".into() } else { plain.chars().take(500).collect() })
}

/// "[07:19] Error: Can not resolve cell for …" → "Can not resolve cell for …". Its warnings are "<Error: …>".
fn fatal_error(line: &str) -> Option<&str> {
    let (time, error) = line.split_once("Error: ")?;
    (time.is_empty() || time.starts_with('[') && time.ends_with("] ")).then(|| error.trim())
}

/// "Tamriel "Skyrim" [WRLD:0000003C]" → "Tamriel".
fn world_name(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or(line)
}

/// "[02:38] LODGenx64Win10.exe generated object LOD for Tamriel successfully" → "Tamriel".
fn made_world(line: &str) -> Option<&str> {
    line.split_once(" generated object LOD for ")?.1.trim_end().strip_suffix(" successfully")
}

/// "[02:19] [Tamriel] Generating object LOD" → "Tamriel".
fn begun_world(line: &str) -> Option<&str> {
    line.trim_end().strip_suffix("] Generating object LOD")?.rsplit_once('[').map(|(_, world)| world)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_names_the_error() {
        assert_eq!(fatal_error("Error: DynDOLOD.esm already exists."), Some("DynDOLOD.esm already exists."));
        assert_eq!(
            fatal_error("[07:19] Error: Can not resolve cell for a.esl"),
            Some("Can not resolve cell for a.esl")
        );
        assert_eq!(fatal_error("[01:31] <Error: Deleted reference a.esl>"), None);
    }

    #[test]
    fn a_plugin_left_in_overwrite_moves_away() {
        let dir = tempfile::tempdir().unwrap();
        let [overwrite, aside] = ["overwrite", "aside"].map(|d| dir.path().join(d));
        std::fs::create_dir_all(&overwrite).unwrap();
        set_leftovers_aside(&overwrite, &aside).unwrap();
        assert!(!aside.exists());
        std::fs::write(overwrite.join("DynDOLOD.esm"), b"half").unwrap();
        std::fs::write(overwrite.join("Mine.esp"), b"mine").unwrap();
        set_leftovers_aside(&overwrite, &aside).unwrap();
        assert!(!overwrite.join("DynDOLOD.esm").exists() && overwrite.join("Mine.esp").exists());
        assert_eq!(std::fs::read(aside.join("DynDOLOD.esm")).unwrap(), b"half");
    }

    fn control(class: &str, text: &str) -> Control {
        Control { handle: 1, class: class.into(), text: text.into(), usable: true }
    }

    #[test]
    fn the_settings_follow_the_quality() {
        let high = settings(Quality::High);
        assert!(high.starts_with("[DynDOLOD]\r\nPreset=High\r\n"));
        for line in ["DoSeasons=0", "OcclusionPlugin=1", "UltraTreeLOD=1", "WindowsHigh=1", "FarGrid=21"] {
            assert!(high.lines().any(|l| l == line), "{line}");
        }
        assert_ne!(high, settings(Quality::Medium));
        assert_ne!(settings(Quality::Medium), settings(Quality::Low));
    }

    #[test]
    fn the_log_names_the_worlds() {
        let made = "[02:38] LODGenx64Win10.exe generated object LOD for SkuldafnWorld successfully";
        assert_eq!(made_world(made), Some("SkuldafnWorld"));
        assert_eq!(made_world("[02:38] DynDOLOD plugins generated successfully"), None);
        assert_eq!(begun_world("[02:19] [JaphetsFollyWorld] Generating object LOD"), Some("JaphetsFollyWorld"));
        assert_eq!(begun_world("[02:19] [JaphetsFollyWorld] Generating tree LOD"), None);
        let worlds = ["SkuldafnWorld".to_string(), "Tamriel".to_string()];
        assert!(check_worlds(&worlds[..1], &[made.to_string()]).is_ok());
        assert!(check_worlds(&worlds, &[made.to_string()]).unwrap_err().to_string().contains("Tamriel"));
    }

    #[test]
    fn an_error_box_says_why() {
        let words = "Error: <a href=\"https://dyndolod.info/Messages/X\">Unresolved FormID</a> [0100314B]";
        let error = [control("SysLink", words), control("Button", "Exit DynDOLOD")];
        assert_eq!(error_words(&error).unwrap(), "Error: Unresolved FormID [0100314B]");
        assert_eq!(error_words(&[control("SysLink", words), control("Button", "OK")]), None);
    }

    #[test]
    fn a_world_left_out_fails_the_step() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("saved.ini");
        let worlds = ["Tamriel".to_string(), "Blackreach".to_string()];
        let rules = "[Skyrim LODGen]\r\nLODGen1=tree,Level0\r\n";
        std::fs::write(&file, format!("[DynDOLOD]\r\nTamriel=1\r\nBlackreach=0\r\n{rules}")).unwrap();
        assert!(check_saved(&file, &worlds).unwrap_err().to_string().contains("Blackreach"));
        assert!(check_saved(&file, &worlds[..1]).is_ok());
        std::fs::write(&file, "[DynDOLOD]\r\nTamriel=1\r\n").unwrap();
        assert!(check_saved(&file, &worlds[..1]).is_err());
    }
}
