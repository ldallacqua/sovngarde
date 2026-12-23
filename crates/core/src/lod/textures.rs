//! TexGen: the pictures of far buildings, trees and grass, made from the textures and models the player has (decision
//! 0004). Its window opens with the settings of a file in its own folder, so [`settings`] writes that file and only
//! "Start" and "Exit TexGen" are left to press.

use std::path::{Path, PathBuf};

use crate::error::IoContext;
use crate::events::StepContext;
use crate::ini::IniDocument;
use crate::winui::{self, Window};
use crate::workspace::Layout;
use crate::{Error, Result};

use super::boxes::{self, MessageBox};
use super::drive::{Job, Look, Next, Pilot, drive};
use super::{Quality, Step, Tracker, check_paths, paths_arguments, write_plugin_list};

/// Where TexGen keeps its window's last settings, in its folder. It writes them when "Start" is pressed.
const SETTINGS_FILE: &str = r"Edit Scripts\DynDOLOD\Presets\DynDOLOD_SSE_TexGen.ini";
const SECTION: &str = "TexGen";
const OPTIONS_WINDOW: &str = "TfrmTexGen";
const MAIN_WINDOW: &str = "TfrmMain";
const EXIT: &str = "Exit TexGen";
/// The last line of a run that finished.
const DONE: &str = "TexGen completed successfully";
/// What every run makes, under the output folder.
const MADE: [&str; 3] = [r"textures\lod", r"textures\terrain\lodgen", r"textures\DynDOLOD\LOD\TexGen_SSE.ini"];

/// The settings, but the output folder. Sizes are the author's own for each screen: 2160p, 1440p and 1080p.
pub fn settings(quality: Quality) -> String {
    // Side of a building's picture; tenths of a game unit per pixel of a tree's; and the largest tree picture.
    let (object, units, billboard) = match quality {
        Quality::High => (512, 55, 1024),
        Quality::Medium => (256, 88, 1024),
        Quality::Low => (256, 110, 512),
    };
    let mut out = format!("[{SECTION}]\r\n");
    let mut set = |key: &str, value: &str| out.push_str(&format!("{key}={value}\r\n"));
    // How much a PBR texture is darkened to match the plain shader the distance uses: the author's values.
    for (key, value) in [("StitchPBRScale", "0.65"), ("RenderPBRScale", "0.65"), ("BillboardPBRScale", "0.7")] {
        set(key, value);
    }
    // BC7, made quickly.
    for key in ["DiffuseFormat", "DiffuseAlphaFormat", "NormalFormat", "NormalSpecularFormat"] {
        set(key, "225");
    }
    for (key, value) in [
        ("StitchObjects", 1),
        ("StitchObjectsSize", object),
        ("RenderObjects", 1),
        ("RenderObjectsSize", object),
        ("Billboards", 1),
        ("BillboardsUnitsPerPixel", units),
        ("BillboardsMinSize", 32),
        ("BillboardsMaxSize", billboard),
        // Plain grass pictures are for the game's own shader. Community Shaders reads the HD ones.
        ("GrassBillboards", 0),
        ("GrassHDBillboards", 1),
        ("GrassHDBillboardsDirect", 0),
        ("GrassHDBillboardsAmbient", 100),
        ("GrassHDBillboardsSmoothness", 0),
        ("TreeBillboards", 1),
        ("TreeHDBillboards", 1),
        ("RenderBillboards", 1),
    ] {
        set(key, &value.to_string());
    }
    out
}

fn settings_file(layout: &Layout) -> PathBuf {
    Step::Textures.tool().folder(layout).join(SETTINGS_FILE)
}

pub(super) fn make(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    quality: Quality,
    out: &Path,
    tracker: &mut Tracker,
) -> Result<Vec<String>> {
    let plugins = write_plugin_list(layout, profile)?;
    let file = settings_file(layout);
    let wanted = settings(quality);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    std::fs::write(&file, format!("{wanted}OutputPath={}\\\r\n", out.display())).at(&file)?;

    let job = Job {
        name: Step::Textures.program(),
        exe: Step::Textures.exe(layout),
        arguments: paths_arguments(layout, profile, &plugins, out),
    };
    let mut pilot = TexturesPilot { output: out.to_path_buf(), started: false, done: false };
    let log = drive(ctx, layout, profile, &job, &mut pilot, tracker)?;
    check_paths(&log, layout, out)?;
    check_settings(&wanted, SECTION, &file, job.name)?;
    for path in MADE {
        if !out.join(path).exists() {
            return Err(Error::Other(format!("TexGen finished without {path}.")));
        }
    }
    Ok(Vec::new())
}

/// The program saves what its window said when the button was pressed: a box it had switched by itself would make
/// something else than what was asked.
pub(super) fn check_settings(wanted: &str, section: &str, file: &Path, program: &str) -> Result<()> {
    let used = IniDocument::load(file)?;
    for (key, value) in IniDocument::parse(wanted).pairs(section) {
        let got = used.get(section, &key).unwrap_or("nothing");
        if got != value {
            return Err(Error::Other(format!("{program} used {key}={got} where Sovngarde asked for {value}.")));
        }
    }
    Ok(())
}

/// Closes the notice, presses "Start", and exits after the last line.
struct TexturesPilot {
    output: PathBuf,
    started: bool,
    done: bool,
}

impl Pilot for TexturesPilot {
    fn knows(&self, window: &Window) -> bool {
        // `TApplication` is the program's own hidden owner window.
        [MAIN_WINDOW, OPTIONS_WINDOW, "TApplication"].contains(&window.class.as_str())
            || boxes::known(window, EXIT).is_some()
    }

    fn look(&mut self, look: &Look, _: &mut Tracker) -> Next {
        self.done |= look.lines.iter().any(|l| l.contains(DONE));
        for window in look.windows {
            match boxes::known(window, EXIT) {
                Some(MessageBox::Notice) => boxes::answer(window, "OK"),
                // The box may show a moment before its line reaches the log.
                Some(MessageBox::End) if self.done => {
                    boxes::answer(window, EXIT);
                    return Next::Finished;
                }
                Some(MessageBox::End) if look.lines.is_empty() => {
                    return Next::Failed("it stopped before it finished".into());
                }
                _ => {}
            }
        }
        if !self.started
            && let Some(window) = look.window(OPTIONS_WINDOW)
        {
            let controls = winui::controls(window.handle);
            let Some(start) = winui::button(&controls, "Start") else { return Next::Wait };
            if let Some(why) = boxes::wrong_output(&controls, &self.output) {
                return Next::Failed(why);
            }
            self.started = true;
            winui::press(start.handle);
        }
        Next::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_follow_the_quality() {
        let high = settings(Quality::High);
        assert!(high.starts_with("[TexGen]\r\n"));
        for line in ["StitchObjectsSize=512", "BillboardsUnitsPerPixel=55", "GrassHDBillboards=1", "TreeHDBillboards=1"]
        {
            assert!(high.lines().any(|l| l == line), "{line}");
        }
        assert_ne!(high, settings(Quality::Medium));
        assert_ne!(settings(Quality::Medium), settings(Quality::Low));
    }

    #[test]
    fn a_setting_the_program_changed_fails_the_step() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("saved.ini");
        // It saves more than it was given, and that's fine.
        std::fs::write(&file, "[TexGen]\r\nTreeBillboards=1\r\nGrassHDBillboards=1\r\nExtra=3\r\n").unwrap();
        let wanted = "[TexGen]\r\nTreeBillboards=1\r\nGrassHDBillboards=1\r\n";
        assert!(check_settings(wanted, SECTION, &file, "TexGen").is_ok());
        std::fs::write(&file, "[TexGen]\r\nTreeBillboards=1\r\nGrassHDBillboards=0\r\n").unwrap();
        let error = check_settings(wanted, SECTION, &file, "TexGen").unwrap_err();
        assert!(error.to_string().contains("GrassHDBillboards=0"));
    }
}
