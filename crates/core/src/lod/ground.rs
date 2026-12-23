//! xLODGen: the ground seen from far away (decision 0004). It has no autorun switch, but its window opens with the
//! settings of a file next to the plugin list it's given, so [`settings`] writes that file and only the worlds and
//! "Generate" are left to press.

use std::path::Path;

use crate::error::IoContext;
use crate::events::StepContext;
use crate::winui::{self, Window};
use crate::workspace::Layout;
use crate::{Error, Result, generated, mo2};

use super::drive::{Job, Look, Next, Pilot, drive};
use super::{EXTEND_PLUGIN, Quality, Step, Tracker, check_paths, extend_mod, paths_arguments, write_plugin_list};

/// The settings file's name beside `plugins.txt`: xEdit's own rule.
const SETTINGS_FILE: &str = "plugins.sseviewsettings";
/// The window with the options, and the one behind it that shows the log and closes the program.
const OPTIONS_WINDOW: &str = "TfrmLODGen";
const MAIN_WINDOW: &str = "TfrmMain";
/// The world that is ticked when the window opens. The others are ticked one by one.
const FIRST_WORLD: &str = "Tamriel";
/// The last line of a run that finished.
const DONE: &str = "LOD generation done.";

/// One distance: LOD4 is the nearest ring, LOD32 the map.
struct Ring {
    lod: u32,
    /// How much the mesh is simplified: 0 is every point.
    quality: u32,
    /// Line of the "Optimize Unseen" list: 0 is off, 23 is 550, the units under water where the ground may go.
    unseen: u32,
    /// Side of each picture, in pixels.
    texture: u32,
    mipmaps: bool,
}

fn rings(quality: Quality) -> [Ring; 4] {
    let ring = |lod, quality, unseen, texture| Ring { lod, quality, unseen, texture, mipmaps: lod == 4 };
    match quality {
        Quality::High => [ring(4, 5, 0, 512), ring(8, 7, 23, 512), ring(16, 8, 23, 512), ring(32, 10, 23, 512)],
        Quality::Medium => [ring(4, 7, 0, 512), ring(8, 9, 23, 256), ring(16, 10, 23, 256), ring(32, 10, 23, 256)],
        Quality::Low => [ring(4, 10, 0, 256), ring(8, 10, 23, 256), ring(16, 10, 23, 256), ring(32, 10, 23, 256)],
    }
}

/// BC7, made quickly. Every card Community Shaders runs on reads it.
const BC7: u32 = 225;

/// The settings file: ground only, meshes and textures, nothing to answer at start.
pub fn settings(quality: Quality) -> String {
    let mut out = String::from("[Init]\r\nFirst64Start=0\r\nFirstStart=0\r\n\r\n[Options]\r\nShowTip=0\r\n\r\n");
    out.push_str("[SSE LOD Options]\r\n");
    let mut set = |key: &str, value: &str| out.push_str(&format!("{key}={value}\r\n"));
    for (key, value) in [
        ("ObjectsLOD", "0"),
        ("TreesLOD", "0"),
        ("TerrainLOD", "1"),
        ("Occlusion", "0"),
        ("Chunk", "0"),
        ("HeightMaps", "0"),
        ("Seasons", "0"),
        ("TerrainBuildMeshes", "1"),
        ("TerrainBuildDiffuseTextures", "1"),
        ("TerrainBuildNormalTextures", "1"),
        ("TerrainProtectCellBorders", "1"),
        ("TerrainHideQuads", "0"),
        // The mountains' own shape goes into the pictures, so far slopes keep their light.
        ("TerrainNormalBakeMaps", "1"),
        ("TerrainNormalBakeSpecs", "0"),
        ("TerrainVertexColorMultiplier", "1.00"),
        ("TerrainDefaultDiffuseSize", "32"),
        ("TerrainDefaultNormalSize", "16"),
    ] {
        set(key, value);
    }
    for ring in rings(quality) {
        let lod = ring.lod;
        for (key, value) in [
            ("TerrainQualityLOD", ring.quality),
            ("TerrainWaterDeltaLOD", ring.unseen),
            ("TerrainMaxVertsLOD", 32767),
            ("TerrainDiffuseSizeLOD", ring.texture),
            ("TerrainNormalSizeLOD", ring.texture),
            ("TerrainDiffuseCompLOD", BC7),
            ("TerrainNormalCompLOD", BC7),
            ("TerrainDiffuseMipMapLOD", u32::from(ring.mipmaps)),
            ("TerrainNormalMipMapLOD", u32::from(ring.mipmaps)),
            ("TerrainBrightnessLOD", 0),
            ("TerrainContrastLOD", 0),
            ("TerrainNormalRaiseSteepnessLOD", 0),
        ] {
            set(&format!("{key}{lod}"), &value.to_string());
        }
        set(&format!("TerrainGammaLOD{lod}"), "1.00");
    }
    out
}

/// Make the ground of every world the window lists. Returns their names.
pub(super) fn make(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    quality: Quality,
    out: &Path,
    tracker: &mut Tracker,
) -> Result<Vec<String>> {
    // The extended ground is on for this step only: `make` in the parent puts the profile's files back.
    let profile_dir = layout.mo2().join("profiles").join(profile);
    let extend = extend_mod(layout, &profile_dir);
    if let Some(name) = &extend {
        mo2::set_mods_enabled_in(&profile_dir, &[(name.clone(), true)])?;
        generated::put_last_master(&profile_dir, EXTEND_PLUGIN, |p| p.to_ascii_lowercase().ends_with(".esm"))?;
    }
    let plugins = write_plugin_list(layout, profile)?;
    let file = plugins.with_file_name(SETTINGS_FILE);
    std::fs::write(&file, settings(quality)).at(&file)?;

    let job = Job {
        name: Step::Ground.program(),
        exe: Step::Ground.exe(layout),
        arguments: paths_arguments(layout, profile, &plugins, out),
    };
    let mut pilot = GroundPilot::default();
    let log = drive(ctx, layout, profile, &job, &mut pilot, tracker)?;
    check_paths(&log, layout, out)?;
    let worlds = with_ground(pilot.worlds, &log);
    check_worlds(&worlds, out)?;
    Ok(worlds)
}

/// Ticks every world, presses "Generate", and closes the program after its last line.
#[derive(Default)]
struct GroundPilot {
    worlds: Vec<String>,
    /// The options window that was answered: it takes a moment to close.
    answered: Option<isize>,
    pressed: bool,
}

impl Pilot for GroundPilot {
    fn knows(&self, window: &Window) -> bool {
        // `TApplication` is the program's own hidden owner window.
        [MAIN_WINDOW, OPTIONS_WINDOW, "TApplication"].contains(&window.class.as_str())
    }

    fn look(&mut self, look: &Look, tracker: &mut Tracker) -> Next {
        if let Some(why) = look.lines.iter().find(|l| is_error(l)) {
            return Next::Failed(why.trim().to_string());
        }
        if let Some(window) = look.window(OPTIONS_WINDOW)
            && self.answered.is_none()
        {
            let controls = winui::controls(window.handle);
            let list = controls.iter().find(|c| c.class == "TCheckListBox" && c.usable);
            let (Some(list), Some(generate)) = (list, winui::button(&controls, "Generate")) else { return Next::Wait };
            let worlds = winui::items(list.handle);
            if worlds.is_empty() {
                return Next::Wait;
            }
            for (i, _) in worlds.iter().enumerate().filter(|(_, w)| world_name(w) != FIRST_WORLD) {
                winui::toggle(list.handle, i);
            }
            self.worlds = worlds.iter().map(|w| world_name(w).to_string()).collect();
            self.answered = Some(window.handle);
            winui::press(generate.handle);
            return Next::Wait;
        }
        if self.answered.is_some() && look.window(OPTIONS_WINDOW).is_none() {
            self.pressed = true;
        }
        if let Some(main) = look.window(MAIN_WINDOW)
            && let Some(world) = title_world(&main.title)
            && let Some(at) = self.worlds.iter().position(|w| w == world)
        {
            tracker.set(Some(world), Some((at as u64, self.worlds.len() as u64)));
        }
        if self.pressed && look.lines.iter().any(|l| l.contains(DONE)) { Next::Finished } else { Next::Wait }
    }
}

/// A line that ends the run without the ground.
fn is_error(line: &str) -> bool {
    let line = line.trim_start().to_ascii_lowercase();
    line.starts_with("fatal:") || line.contains("lod generation aborted") || line.contains("lod generation cancelled")
}

/// A line of the worlds list may carry the world's record after its name ("Tamriel "Skyrim" [WRLD:0000003C]").
fn world_name(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or(line)
}

/// "[Generating LOD] [Tamriel Default] Converting textures…" → "Tamriel".
fn title_world(title: &str) -> Option<&str> {
    let rest = title.strip_prefix("[Generating LOD] [")?;
    Some(world_name(rest.split_once(']')?.0))
}

/// The worlds without the ones the program says have no ground of their own ("[LabyrinthianMazeWorld] no useful LAND
/// data for terrain LOD generation found").
fn with_ground(worlds: Vec<String>, log: &[String]) -> Vec<String> {
    let empty = |world: &String| {
        let start = format!("[{world}] no useful LAND data");
        log.iter().any(|l| l.contains(&start))
    };
    worlds.into_iter().filter(|w| !empty(w)).collect()
}

/// Each world must have its meshes and textures: a world the program skipped would show the game's old ground.
fn check_worlds(worlds: &[String], out: &Path) -> Result<()> {
    for world in worlds {
        for kind in ["meshes", "textures"] {
            let dir = out.join(kind).join("terrain").join(world);
            let any = std::fs::read_dir(&dir).is_ok_and(|mut files| files.next().is_some());
            if !any {
                return Err(Error::Other(format!("xLODGen made no ground {kind} for {world}.")));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_open_the_window_filled_in() {
        let high = settings(Quality::High);
        assert!(high.starts_with("[Init]\r\nFirst64Start=0\r\nFirstStart=0\r\n\r\n[Options]\r\nShowTip=0\r\n"));
        for line in ["TerrainLOD=1", "ObjectsLOD=0", "TerrainQualityLOD4=5", "TerrainWaterDeltaLOD32=23"] {
            assert!(high.lines().any(|l| l == line), "{line}");
        }
        assert!(high.contains("TerrainDiffuseMipMapLOD4=1\r\n") && high.contains("TerrainDiffuseMipMapLOD8=0\r\n"));
        assert_ne!(high, settings(Quality::Low));
    }

    #[test]
    fn the_title_names_the_world() {
        let title =
            "[Generating LOD] [DLC2SolstheimWorld Default] Converting textures. Please wait..., Elapsed Time: 00:19";
        assert_eq!(title_world(title), Some("DLC2SolstheimWorld"));
        assert_eq!(title_world("[Generating LOD] [Tamriel] Building terrain LOD textures."), Some("Tamriel"));
        assert_eq!(title_world("SSELODGen 4.1.5"), None);
    }

    #[test]
    fn a_world_without_ground_is_left_out() {
        let log = ["[05:22] [LabyrinthianMazeWorld] no useful LAND data for terrain LOD generation found".to_string()];
        let worlds = vec!["Tamriel".to_string(), "LabyrinthianMazeWorld".to_string()];
        assert_eq!(with_ground(worlds, &log), ["Tamriel"]);
    }

    #[test]
    fn a_world_with_no_files_fails_the_step() {
        let dir = tempfile::tempdir().unwrap();
        for kind in ["meshes", "textures"] {
            let world = dir.path().join(kind).join("terrain").join("Tamriel");
            std::fs::create_dir_all(&world).unwrap();
            std::fs::write(world.join("a"), "x").unwrap();
        }
        assert!(check_worlds(&["Tamriel".into()], dir.path()).is_ok());
        let error = check_worlds(&["Tamriel".into(), "Sovngarde".into()], dir.path()).unwrap_err();
        assert!(error.to_string().contains("Sovngarde"));
    }
}
