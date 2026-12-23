//! The whole distant world: every step in order, and how it stands, for the app.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::constants::MO2_PROFILE;
use crate::events::StepContext;
use crate::manifest::LodSpec;
use crate::update::compare_versions;
use crate::workspace::Layout;
use crate::{Error, Result, generated, pgpatcher, update_records};

use super::{Live, Quality, Run, State, Step, last_run, live, run, set_aside, state_from, tools};

/// The oldest .NET Desktop Runtime the programs' helpers run on.
pub const DOTNET_MINIMUM: &str = "10.0";
/// Microsoft's permanent link to its x64 installer. It changes Windows, so the player runs it.
pub const DOTNET_URL: &str = "https://aka.ms/dotnet/10.0/windowsdesktop-runtime-win-x64.exe";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DotNet {
    /// The newest one that is installed.
    pub version: Option<String>,
    pub minimum: &'static str,
    pub ok: bool,
    pub download_url: &'static str,
}

/// The .NET Desktop Runtime on this PC.
pub fn dotnet() -> DotNet {
    let programs = std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
    dotnet_in(&programs.join("dotnet").join("shared").join("Microsoft.WindowsDesktop.App"))
}

/// Each installed version has its own folder. A program made for one major version doesn't start on another.
fn dotnet_in(folder: &Path) -> DotNet {
    let major = |v: &str| v.split('.').next().map(String::from);
    let mut versions: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    versions.sort_by(|a, b| compare_versions(a, b));
    let fits = |v: &&String| major(v) == major(DOTNET_MINIMUM) && compare_versions(v, DOTNET_MINIMUM) != Ordering::Less;
    let fitting = versions.iter().rfind(fits).cloned();
    let ok = fitting.is_some();
    let version = fitting.or_else(|| versions.pop());
    DotNet { version, minimum: DOTNET_MINIMUM, ok, download_url: DOTNET_URL }
}

/// One step, for the app.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub step: Step,
    pub program: &'static str,
    /// The version the list pins.
    pub version: String,
    pub state: State,
    /// The last run that finished.
    pub last: Option<Run>,
}

/// The distant world of a profile.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub steps: Vec<StepView>,
    /// The step under way, or the last one that stopped (`failed` says why).
    pub live: Option<Live>,
    /// Every step's output matches the mods, the load order and the graphics preset.
    pub current: bool,
    /// No step finished yet: the game shows its own distant world.
    pub missing: bool,
    /// Making it again replaces plugins the profile's saves already use: the player must say yes first.
    pub changes_saves: bool,
    /// What the programs take to download.
    pub download_size: u64,
    pub dotnet: DotNet,
}

pub fn view(layout: &Layout, profile: &str, spec: &LodSpec, quality: Quality) -> Result<View> {
    let sources = generated::sources(layout, &layout.mo2().join("profiles").join(profile));
    let mut steps = Vec::new();
    for step in Step::ALL {
        let tool = spec.tools.iter().find(|t| t.program == step.tool());
        steps.push(StepView {
            step,
            program: step.program(),
            version: tool.map(|t| t.version.clone()).unwrap_or_default(),
            state: state_from(layout, profile, step, quality, &sources)?,
            last: last_run(layout, profile, step),
        });
    }
    Ok(View {
        current: steps.iter().all(|s| s.state == State::Current),
        missing: steps.iter().all(|s| s.state == State::Missing),
        changes_saves: changes_saves(layout, profile, &steps),
        live: live(layout, profile),
        download_size: tools::download_size(layout, spec),
        dotnet: dotnet(),
        steps,
    })
}

/// DynDOLOD's plugins are in the load order the saves were made with, and a new run would write others: the game can
/// crash or keep old objects on such a save, unless it goes through DynDOLOD's clean save steps. The first run on a
/// save is safe.
fn changes_saves(layout: &Layout, profile: &str, steps: &[StepView]) -> bool {
    let objects = steps.iter().find(|s| s.step == Step::Objects);
    let replaces = objects
        .is_some_and(|s| s.state == State::Stale && s.last.as_ref().is_some_and(|run| !run.plugins.is_empty()))
        // A step before it runs again: DynDOLOD does too.
        || objects.is_some_and(|s| s.state == State::Current) && steps.iter().any(|s| s.state != State::Current);
    replaces && has_saves(&layout.mo2().join("profiles").join(profile))
}

fn has_saves(profile_dir: &Path) -> bool {
    std::fs::read_dir(profile_dir.join("saves")).is_ok_and(|entries| {
        entries.flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ess")))
    })
}

/// How the whole world is made.
pub struct Options<'a> {
    pub quality: Quality,
    /// PGPatcher's patchers, when the list runs it: its output is what TexGen and DynDOLOD read.
    pub patchers: Option<&'a [pgpatcher::Patcher]>,
    /// The Nexus key, for the programs that come from there.
    pub key: Option<&'a str>,
    /// The player said yes to new DynDOLOD plugins on their saves.
    pub change_saves: bool,
}

/// Make what is missing or out of date, in order, for `profile`: the programs first. Returns the steps that ran.
pub fn make(ctx: &StepContext, layout: &Layout, profile: &str, spec: &LodSpec, options: &Options) -> Result<Vec<Run>> {
    let before = view(layout, profile, spec, options.quality)?;
    if before.changes_saves && !options.change_saves {
        return Err(Error::Precondition(
            "Your saves use the distant world's plugins, and making it again changes them. Say yes to that first, or \
             start a new game after it."
                .into(),
        ));
    }
    if !before.dotnet.ok {
        return Err(Error::Precondition(format!(
            "DynDOLOD needs the Microsoft .NET Desktop Runtime 10 (x64). Get it from {DOTNET_URL}, run it, then try \
             again."
        )));
    }
    tools::install(ctx, layout, spec, options.key)?;
    update_records::apply(ctx, layout, profile)?;
    let mut ran = Vec::new();
    for step in Step::ALL {
        ctx.check_cancelled()?;
        if step == Step::Textures
            && let Some(patchers) = options.patchers
            && !pgpatcher::is_current(layout, profile, patchers)
        {
            pgpatcher::run(ctx, layout, profile, patchers)?;
        }
        let was = super::state(layout, profile, step, options.quality)?;
        let made = run(ctx, layout, profile, step, options.quality)?;
        if matches!(was, State::Stale | State::Missing) {
            ran.push(made);
        }
    }
    Ok(ran)
}

/// The installed list doesn't make a distant world: turn off what an older one made. True when something was on.
pub fn retire(layout: &Layout) -> Result<bool> {
    let profile_dir = layout.mo2().join("profiles").join(MO2_PROFILE);
    if !profile_dir.join("modlist.txt").is_file() {
        return Ok(false);
    }
    Ok(!set_aside(MO2_PROFILE, &profile_dir, &Step::ALL)?.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dotnet_10_runs_the_programs() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(dotnet_in(dir.path()).version, None);
        let with = |versions: &[&str]| {
            versions.iter().for_each(|v| std::fs::create_dir_all(dir.path().join(v)).unwrap());
            dotnet_in(dir.path())
        };
        let old = with(&["8.0.11", "9.0.2"]);
        assert_eq!((old.ok, old.version.as_deref()), (false, Some("9.0.2")));
        let good = with(&["10.0.1", "10.0.10", "11.0.0"]);
        assert_eq!((good.ok, good.version.as_deref()), (true, Some("10.0.10")));
    }

    #[test]
    fn a_first_run_never_asks_about_saves() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let saves = layout.mo2().join("profiles").join(MO2_PROFILE).join("saves");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("Save1.ess"), "x").unwrap();
        let run = |step: Step| Run {
            step,
            quality: Quality::High,
            fingerprint: String::new(),
            finished: chrono::Utc::now(),
            seconds: 1,
            files: 1,
            bytes: 1,
            plugins: vec!["DynDOLOD.esp".into()],
            worlds: Vec::new(),
        };
        let steps = |others: State, objects: State| -> Vec<StepView> {
            Step::ALL
                .into_iter()
                .map(|step| {
                    let state = if step == Step::Objects { objects } else { others };
                    let last = (state != State::Missing).then(|| run(step));
                    StepView { step, program: step.program(), version: String::new(), state, last }
                })
                .collect()
        };
        let asks = |steps: Vec<StepView>| changes_saves(&layout, MO2_PROFILE, &steps);
        assert!(!asks(steps(State::Missing, State::Missing)));
        assert!(!asks(steps(State::Stale, State::Missing)), "DynDOLOD never finished");
        assert!(!asks(steps(State::Current, State::Current)));
        assert!(asks(steps(State::Current, State::Stale)));
        assert!(asks(steps(State::Stale, State::Current)), "DynDOLOD runs after the step before it");
        std::fs::remove_file(saves.join("Save1.ess")).unwrap();
        assert!(!asks(steps(State::Current, State::Stale)));
    }
}
