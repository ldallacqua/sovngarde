//! `sovngarde` — command line and MCP server for Sovngarde.
//!
//! Every command that prints data supports `--json` so scripts and AI agents can
//! consume it. `sovngarde mcp` starts a Model Context Protocol server on stdio.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use sovngarde_core::constants::{LAB_PROFILE, MO2_PROFILE};
use sovngarde_core::download::human_bytes;
use sovngarde_core::events::{LogLevel, PipelineEvent, Reporter, StepContext, StepId};
use sovngarde_core::manifest::{self, ResolvedFile};
use sovngarde_core::pipeline::{self, RunOptions};
use sovngarde_core::settings::{self, Settings};
use sovngarde_core::workspace::Layout;
use sovngarde_core::{
    clean, conflicts, context, coverage, curate, gametest, graphics, hardware, lab, launch, lint, listfeed,
    listoptions, lod, mo2, modlist, nexus, pgpatcher, promote, reverts, snapshot, sseedit, status, tweaks, usage,
};

#[derive(Parser)]
#[command(name = "sovngarde", version, about = "Skyrim SE 1.5.97 + Mod Organizer 2 setup, for humans and AI agents")]
struct Cli {
    /// Override the workspace folder for this invocation.
    #[arg(long, global = true)]
    workspace: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the full status (game, workspace, steps, readiness).
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Run the setup pipeline (all steps, or the ones given).
    Setup {
        /// Steps to run: detect, stock-copy, downgrade, seal, mod-organizer, skse, modlist, ini, finalize,
        /// distant-world.
        steps: Vec<String>,
        /// Start from this step and run every step after it.
        #[arg(long)]
        from: Option<String>,
        /// distant-world: yes, make its plugins again even though the saves already use the ones there are.
        #[arg(long)]
        change_saves: bool,
    },
    /// Verify the Stock Game against its sealed BLAKE3 manifest.
    Verify {
        #[arg(long)]
        json: bool,
    },
    /// List, enable or disable curated INI tweaks.
    Tweaks {
        #[command(subcommand)]
        action: TweaksAction,
    },
    /// Read or write raw values in the MO2 profile INIs.
    Ini {
        #[command(subcommand)]
        action: IniAction,
    },
    /// Show the curated mod list, or build its manifest (for list curators).
    Modlist {
        #[command(subcommand)]
        action: ModlistAction,
    },
    /// Research mods on Nexus for the list and try them in the Curation lab (docs/curation). Only
    /// `get` downloads, and only with --yes.
    Curate {
        #[command(subcommand)]
        action: CurateAction,
    },
    /// List mods in the MO2 profile.
    Mods {
        #[arg(long)]
        json: bool,
    },
    /// List plugins in the MO2 profile.
    Plugins {
        #[arg(long)]
        json: bool,
    },
    /// Print the Markdown briefing for AI agents (also written to AI_CONTEXT.md).
    Context,
    /// Launch Skyrim through MO2 + SKSE, with the installed list (MO2's Default profile).
    Play {
        /// Play the release candidate instead: the curation lab's Curation profile.
        #[arg(long)]
        candidate: bool,
    },
    /// Start the list the way Play does, wait for the main menu, close the game and report what the logs
    /// and MO2's Overwrite show. The game opens on screen; it doesn't enter the world (see --world).
    Test {
        /// Test the release candidate instead: the curation lab's Curation profile.
        #[arg(long)]
        candidate: bool,
        /// The in-world test: a throwaway game in a hidden test profile, where AutoTest visits places and
        /// photographs NPCs, then its save is loaded. Takes 10 to 40 minutes.
        #[arg(long)]
        world: bool,
        /// With --world: go only to this place and photograph it, with no save check. Repeat it for more. A stop of
        /// the tour ("Riverwood"), an outdoor cell (Tamriel/4/-12), a cell's editor ID, or an NPC
        /// (Skyrim.esm/0x13BA1).
        #[arg(long, requires = "world", allow_hyphen_values = true)]
        visit: Vec<String>,
        /// With --world: the hour the new game starts at (0 to 24).
        #[arg(long, requires = "world")]
        hour: Option<f32>,
        /// With --visit: stand still and photograph the four sides, the same in every run, to compare a change. Choose
        /// a view with Place@heading (90 is east), or stand at an object with Place@0xID or Place@0xID,heading. Noon and clear
        /// weather, or --hour and --weather.
        #[arg(long, requires = "visit")]
        still: bool,
        /// With --still: the weather outdoors: clear (the default), cloudy, fog, rain, storm, snow, snowstorm, or a
        /// weather's form ID (0x10A241).
        #[arg(long, requires = "still")]
        weather: Option<String>,
        /// With --world: only load a copy of this save (.ess) and photograph it, to see whether an older save still works.
        #[arg(long, requires = "world", conflicts_with_all = ["visit", "hour"], value_name = "SAVE")]
        load: Option<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Show the graphics settings the game gets (resolution, frame rate, upscaler, frame generation) and
    /// what this PC offers. Play writes them; --apply writes them now, without starting the game.
    Graphics {
        /// Write them now, for the installed list (Default profile).
        #[arg(long)]
        apply: bool,
        /// With --apply: for the release candidate (Curation profile) instead.
        #[arg(long, requires = "apply")]
        candidate: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show or change settings.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Start the MCP server on stdio (for Claude Code and other MCP clients).
    Mcp,
}

#[derive(Subcommand)]
enum TweaksAction {
    List {
        #[arg(long)]
        json: bool,
    },
    Enable {
        ids: Vec<String>,
    },
    Disable {
        ids: Vec<String>,
    },
}

#[derive(Subcommand)]
enum ModlistAction {
    /// The list this app offers (compiled in, or newer from GitHub) and what is installed of it.
    Show {
        #[arg(long)]
        json: bool,
    },
    /// Download the latest published list from GitHub; it is kept when its signature checks out.
    Fetch {
        #[arg(long)]
        json: bool,
    },
    /// Build manifest.json from modlist.toml and mods/*.toml (asks Nexus for versions and sizes).
    Build {
        /// Folder with modlist.toml.
        #[arg(long, default_value = "modlist")]
        dir: PathBuf,
        /// Only check that manifest.json matches the TOML files (offline; for CI).
        #[arg(long)]
        check: bool,
        /// Also pin each archive found on this PC (the installer's cache or MO2's downloads): record its
        /// BLAKE3, and check a FOMOD mod's choices against its installer.
        #[arg(long, conflicts_with = "check")]
        hash: bool,
        /// Don't ask Nexus: take each file's version and size from the current manifest.json. For a list
        /// version that changes no pinned file (settings, order). A new pin fails.
        #[arg(long, conflicts_with = "check")]
        offline: bool,
    },
    /// The list health review's mechanical checks: the sources and manifest.json, each mod file's review
    /// comments, the changelog, the Portuguese text, the decision records' checks, and this workspace's lab when it
    /// has one. Fails when a check finds an error.
    Lint {
        /// Folder with modlist.toml.
        #[arg(long, default_value = "modlist")]
        dir: PathBuf,
        /// Also ask Nexus about every pinned file: archived, old version or gone.
        #[arg(long)]
        nexus: bool,
        #[arg(long)]
        json: bool,
    },
    /// The list's settings (grass distance, …): each option, its choices and the one in use.
    Options {
        /// Pick a choice: `<option>=<choice>`, or `<option>=auto` to let Sovngarde pick. Repeatable.
        #[arg(long = "set", value_name = "OPTION=CHOICE")]
        set: Vec<String>,
        /// Write them now, as Play does (Default; `--candidate`: the curation lab's profile).
        #[arg(long)]
        apply: bool,
        #[arg(long, requires = "apply")]
        candidate: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum CurateAction {
    /// Find Skyrim SE mods by name.
    Search {
        /// Words from the mod's name.
        #[arg(required = true, num_args = 1..)]
        words: Vec<String>,
        #[arg(long, default_value = "endorsements", value_parser = clap::builder::PossibleValuesParser::new(curate::SearchSort::NAMES))]
        sort: String,
        /// How many hits to show (1-50).
        #[arg(long, default_value_t = 10)]
        count: u32,
        #[arg(long)]
        json: bool,
    },
    /// A mod's facts, requirements (followed recursively), main files and flags.
    Info {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        #[arg(long)]
        json: bool,
    },
    /// Every file of a mod, newest first, with hints about Skyrim 1.5.97.
    Files {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        /// Also show removed files.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// The mod page's description, as plain text.
    Describe {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        /// Print the author's BBCode as it is.
        #[arg(long)]
        raw: bool,
        #[arg(long)]
        json: bool,
    },
    /// What one file contains, from Nexus's index. Nothing is downloaded.
    Preview {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        /// File id, or a link with file_id=.
        #[arg(value_name = "FILE")]
        file_ref: String,
        #[arg(long)]
        json: bool,
    },
    /// Download one file into MO2's downloads for the lab, checked against Nexus's MD5 (or, with
    /// --url, a file from a link outside Nexus, with its BLAKE3 for the manifest). Without --yes it
    /// only shows the file, its size and where it would go.
    Get {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD", required_unless_present = "url")]
        mod_ref: Option<String>,
        /// File id, or a link with file_id=.
        #[arg(value_name = "FILE", required_unless_present = "url")]
        file_ref: Option<String>,
        /// An https:// link to a file outside Nexus (a manifest `url` source) instead.
        #[arg(long, value_name = "LINK", conflicts_with_all = ["mod_ref", "file_ref"])]
        url: Option<String>,
        /// Download it: the owner said yes to this file and size. A Nexus file needs Nexus Premium.
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Install a file `get` downloaded (or the list's own files) as an MO2 mod, on top of the
    /// Curation profile, and check its plugins. MO2 must be closed.
    Install {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD", required_unless_present_any = ["url", "bundled"])]
        mod_ref: Option<String>,
        /// File id, or a link with file_id=.
        #[arg(value_name = "FILE", required_unless_present_any = ["url", "bundled"])]
        file_ref: Option<String>,
        /// A file `get --url` downloaded, by its link, instead.
        #[arg(long, value_name = "LINK", conflicts_with_all = ["mod_ref", "file_ref", "bundled"])]
        url: Option<String>,
        /// The list's own files instead: the folder files/<FOLDER> of the list.
        #[arg(long, value_name = "FOLDER", conflicts_with_all = ["mod_ref", "file_ref"])]
        bundled: Option<String>,
        /// The list's folder (with modlist.toml), for --bundled.
        #[arg(long, default_value = "modlist")]
        list: PathBuf,
        /// MO2 folder name (default: the Nexus mod name, the link's file name, or the list mod's name).
        #[arg(long)]
        name: Option<String>,
        /// Run the archive's FOMOD installer with these choices: a TOML file with [[choices]] tables
        /// (or a mod file with [[install.choices]]). See `curate fomod`.
        #[arg(long, value_name = "TOML")]
        choices: Option<PathBuf>,
        /// Hide these files (the manifest's `hide`): renamed to .mohidden, as MO2 hides a file.
        /// A path in the mod folder with '/'; `*` and `**` work. Repeatable.
        #[arg(long, value_name = "PATTERN")]
        hide: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// A downloaded file's FOMOD installer: its steps, groups and options, and which groups need a
    /// choice. With --choices, also what they install. Installs nothing.
    Fomod {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        /// File id, or a link with file_id=.
        #[arg(value_name = "FILE")]
        file_ref: String,
        /// A TOML file with [[choices]] tables (or a mod file with [[install.choices]]).
        #[arg(long, value_name = "TOML")]
        choices: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Sort the Curation profile's plugins with LOOT (needs `cargo build -p sovngarde-loot`), with the
    /// list's own rules (`modlist/loot/userlist.yaml`). Sorts twice: the second sort must change nothing.
    /// MO2 must be closed.
    Sort {
        /// The list's folder (with modlist.toml).
        #[arg(long, default_value = "modlist")]
        list: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// The files and records the trial mods share with other mods in the Curation profile, and
    /// which copy wins. Reads files only: no program opens, MO2 may stay open.
    Conflicts {
        /// Check this mod (MO2 folder name) instead of the trial mods. Repeat for several.
        #[arg(long = "mod", value_name = "NAME")]
        mods: Vec<String>,
        /// Check every mod.
        #[arg(long, conflicts_with = "mods")]
        all: bool,
        /// List every path and record, not the first few.
        #[arg(long)]
        paths: bool,
        #[arg(long)]
        json: bool,
    },
    /// Changes the load order undoes: fields that are Skyrim.esm's again after an earlier plugin changed them
    /// (Bethesda's and the unofficial patch's fixes first), and neighboring cells whose water no longer matches.
    /// Reads every active plugin, in seconds: no program opens.
    Reverts {
        /// The MO2 profile to read.
        #[arg(long, default_value = "Curation")]
        profile: String,
        /// List the records this plugin puts back.
        #[arg(long)]
        plugin: Option<String>,
        /// List every record, other mods' undone changes too.
        #[arg(long, conflicts_with = "plugin")]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// SSEEdit for the lab, from xEdit's official GitHub release. Without --yes it shows the
    /// download and its size. With --open, starts it on the Curation profile, for a look.
    Sseedit {
        /// Download and unpack it into the workspace's Tools folder: the owner said yes to this size.
        #[arg(long)]
        yes: bool,
        /// Start SSEEdit with its window, every plugin of Curation loaded. Look, don't save.
        #[arg(long, conflicts_with = "yes")]
        open: bool,
        #[arg(long)]
        json: bool,
    },
    /// Compare records with SSEEdit, no click needed: for each record the trial mods' plugins
    /// take part in, the plugins whose change a later plugin overwrites, field by field.
    /// SSEEdit's window opens and closes by itself (about 15 seconds).
    Records {
        /// Check this mod (MO2 folder name) instead of the trial mods. Repeat for several.
        #[arg(long = "mod", value_name = "NAME")]
        mods: Vec<String>,
        /// Check the plugins of every mod.
        #[arg(long, conflicts_with = "mods")]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Clean Bethesda's dirty plugins with SSEEdit's Quick Auto Clean, into the mod "Sovngarde Clean Masters"
    /// at the bottom of Curation, and record their hashes (decision 0002). SSEEdit runs minimized, one plugin
    /// at a time, nothing to click (Update.esm takes about two minutes). MO2 must be closed.
    Clean {
        /// Clean this plugin. Repeat for several. Default: the ones LOOT finds dirty.
        #[arg(long = "plugin", value_name = "PLUGIN")]
        plugins: Vec<String>,
        /// Write the cleaned plugins' hashes into modlist.toml as `[clean]`.
        #[arg(long)]
        write: bool,
        /// The list's folder (with modlist.toml).
        #[arg(long, default_value = "modlist")]
        list: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Run PGPatcher for the release candidate (decision 0003): through MO2, nothing to click, into the mod
    /// "Sovngarde PGPatcher (RC)" at the top of Curation, its plugins last. Run it after `curate sort`. Takes
    /// minutes. MO2 is closed first. Without PGPatcher installed, shows its download; --yes installs it.
    Pgpatcher {
        /// Download and unpack PGPatcher into the workspace's Tools folder first: the owner said yes to this size.
        #[arg(long)]
        yes: bool,
        /// Don't run: say whether the output is up to date with the lab's mods and load order.
        #[arg(long, conflicts_with = "yes")]
        check: bool,
        #[arg(long)]
        json: bool,
    },
    /// Make the distant world for the release candidate (decision 0004): the grass cache, the ground, the textures
    /// and the objects, each through MO2 with nothing to click, each into its own "(RC)" mod on top of Curation.
    /// Without --step, does every step whose mods, load order or settings changed. MO2 is closed first.
    Lod {
        /// Do only this step: grass, ground, textures or objects. Repeat for several.
        #[arg(long = "step", value_name = "STEP", value_parser = lod_step)]
        steps: Vec<lod::Step>,
        /// Don't run: say which steps are up to date.
        #[arg(long)]
        check: bool,
        #[arg(long)]
        json: bool,
    },
    /// Move a mod in the Curation profile's priority order, where the list will put it. "After" is a higher
    /// priority, as in the list's `mods`: the mod wins the other one's file conflicts. MO2 must be closed.
    Place {
        /// The mod's MO2 folder name.
        #[arg(value_name = "MOD")]
        name: String,
        /// Just after this mod (a higher priority).
        #[arg(long, value_name = "MOD", group = "to")]
        after: Option<String>,
        /// Just before this mod (a lower priority).
        #[arg(long, value_name = "MOD", group = "to")]
        before: Option<String>,
        /// At the end of this section (MO2 separator): its highest priority. A section the lab doesn't
        /// have yet is made: where modlist.toml puts it, or where --after-section/--before-section say.
        #[arg(long, value_name = "SECTION", group = "to")]
        section: Option<String>,
        /// A new section goes just after this one (a higher priority).
        #[arg(long, value_name = "SECTION", requires = "section", conflicts_with = "before_section")]
        after_section: Option<String>,
        /// A new section goes just before this one (a lower priority).
        #[arg(long, value_name = "SECTION", requires = "section")]
        before_section: Option<String>,
        /// The list's folder (with modlist.toml), where a new section's place is read.
        #[arg(long, default_value = "modlist")]
        list: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Compare the Curation profile's load order with `plugins = [...]` in modlist.toml. Only plugins
    /// from mods the list has count. `--write` puts the lab's order there.
    Order {
        /// The list's folder (with modlist.toml).
        #[arg(long, default_value = "modlist")]
        list: PathBuf,
        /// Write the lab's order into modlist.toml.
        #[arg(long)]
        write: bool,
        #[arg(long)]
        json: bool,
    },
    /// The Wabbajack lists that use a mod, and the files they pin, from Wabbajack's published reports
    /// (cached for a day). Lists with BEES most likely run 1.5.97, as Sovngarde does.
    Usage {
        /// Mod id or Nexus link.
        #[arg(value_name = "MOD")]
        mod_ref: String,
        /// How many list reports to read (1-40).
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Download the reports again.
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        json: bool,
    },
    /// Which of the game's textures and meshes the lab's mods replace (Default without a lab), folder by
    /// folder, and how many a mod or a Nexus file would replace.
    Coverage {
        /// An MO2 mod folder to measure, enabled or not. Repeatable.
        #[arg(long = "mod", value_name = "FOLDER")]
        mods: Vec<String>,
        /// A Nexus file to measure from Nexus's index of its archive, without downloading it.
        #[arg(long, num_args = 2, value_names = ["MOD", "FILE"])]
        file: Vec<String>,
        /// Only folders under this one, e.g. textures/architecture.
        #[arg(long)]
        under: Option<String>,
        /// Folder levels per group (textures/architecture is 2).
        #[arg(long, default_value_t = 2)]
        depth: usize,
        #[arg(long)]
        json: bool,
    },
    /// Compare the Curation profile with the one-click install (Default): enabled mods, active
    /// plugins, trial mods left, and the files of each mod against a record. `--record` takes the
    /// record: run it before the Mod list stage, which replaces mod folders of the same name.
    Diff {
        /// Record the files of the mods Curation enables, for the comparison after the install.
        #[arg(long)]
        record: bool,
        #[arg(long)]
        json: bool,
    },
    /// Pick the profile MO2 opens when started by hand. The app's Play buttons pick their own:
    /// Play starts Default, "Play release candidate" starts Curation.
    Select {
        #[arg(value_name = "PROFILE")]
        profile: String,
    },
}

#[derive(Subcommand)]
enum IniAction {
    /// Print a whole profile INI.
    Show {
        file: String,
    },
    Get {
        file: String,
        section: String,
        key: String,
    },
    Set {
        file: String,
        section: String,
        key: String,
        value: String,
    },
    Unset {
        file: String,
        section: String,
        key: String,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    Show,
    /// Keys: workspace-root, game-path, steam-login (steam-console | qr | username), steam-username, graphics-preset, display-width,
    /// display-height, window-mode, vsync, fps-limit, upscaler (auto | dlss | fsr | taa | off), upscale-quality (auto |
    /// native-aa | quality | balanced | performance | ultra-performance), dlss-preset (default | j | k | l | m),
    /// frame-generation, allow-adult-content, language
    Set {
        key: String,
        value: String,
    },
}

/// Prints pipeline events to the terminal.
struct TerminalReporter;

impl Reporter for TerminalReporter {
    fn emit(&self, event: PipelineEvent) {
        match event {
            PipelineEvent::Log { level, message, timestamp, .. } => {
                let tag = match level {
                    LogLevel::Debug => "debug",
                    LogLevel::Info => " info",
                    LogLevel::Success => "   ok",
                    LogLevel::Warn => " warn",
                    LogLevel::Error => "error",
                };
                eprintln!("{timestamp} {tag}  {message}");
            }
            PipelineEvent::Progress { fraction, message, .. } => {
                if let Some(f) = fraction {
                    eprint!("\r      {:>5.1}%  {:<90}", f * 100.0, truncate(&message, 90));
                    if f >= 1.0 {
                        eprintln!();
                    }
                }
            }
            PipelineEvent::StepStatus { .. } => {}
            PipelineEvent::SteamQr { rows, .. } => {
                if rows.is_empty() {
                    eprintln!();
                } else {
                    eprintln!(
                        "
  Scan this QR code with the Steam mobile app:
"
                    );
                    for row in rows {
                        eprintln!("    {row}");
                    }
                }
            }
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max - 1).collect::<String>() + "…" }
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn print_test_report(report: &gametest::Report) {
    use gametest::{Outcome, Verdict};
    let outcome = match report.outcome {
        Outcome::MainMenu => "reached the main menu",
        Outcome::NotStarted => "the game didn't start",
        Outcome::QuitBeforeMenu => "the game quit on its own while loading (a crash)",
        Outcome::QuitAtMenu => "the game quit on its own at the main menu (a crash)",
        Outcome::NoMenu => "no main menu in time",
    };
    println!("\nGame         {outcome}");
    if let Some(secs) = report.main_menu_secs {
        println!("Main menu    {secs} s after Play");
    }
    if let Some(secs) = report.shaders_secs {
        println!("Shaders      compiled in {} min {} s (Community Shaders)", secs / 60, secs % 60);
    }
    if !report.settled && report.outcome == Outcome::MainMenu {
        println!("Settle       the logs were still busy at the limit");
    }
    if report.forced_close {
        println!("Closing      the game didn't quit when asked; it was ended");
    }
    let loaded = report.plugins.iter().filter(|p| p.loaded).count();
    println!("SKSE         {loaded} of {} plugins loaded", report.plugins.len());
    for plugin in report.plugins.iter().filter(|p| !p.loaded) {
        println!("  not loaded {}  {}", plugin.file, plugin.message.as_deref().unwrap_or("(no result in skse64.log)"));
    }
    print_findings(&report.crash_logs, &report.issues, &report.overwrite);
    let verdict = match report.verdict {
        Verdict::Passed => "PASSED",
        Verdict::Warnings => "PASSED, WITH THINGS TO LOOK AT",
        Verdict::Failed => "FAILED",
    };
    println!("\nResult       {verdict}  ({} min {} s)", report.total_secs / 60, report.total_secs % 60);
    println!("Not covered  a new game, places and the save: the in-world test does those (--world).");
}

/// Crash logs, log errors and Overwrite, as both tests report them.
fn print_findings(crash_logs: &[String], issues: &[gametest::LogIssue], overwrite: &[gametest::OverwriteGroup]) {
    use gametest::Level;
    for name in crash_logs {
        println!("Crash log    {name}");
    }
    let errors: Vec<_> = issues.iter().filter(|i| i.level == Level::Error).collect();
    let warnings = issues.iter().filter(|i| i.level == Level::Warning).map(|i| i.count).sum::<usize>();
    println!(
        "Log errors   {}{}",
        errors.len(),
        if warnings > 0 { format!(" (and {warnings} warnings)") } else { String::new() }
    );
    for issue in errors {
        let times = if issue.count > 1 { format!(" (x{})", issue.count) } else { String::new() };
        println!("  {}  {}{times}", issue.log, truncate(&issue.text, 140));
    }
    if overwrite.is_empty() {
        println!("Overwrite    nothing written");
    } else {
        let new: usize = overwrite.iter().map(|g| g.new).sum();
        let changed: usize = overwrite.iter().map(|g| g.changed).sum();
        let bytes: u64 = overwrite.iter().map(|g| g.bytes).sum();
        println!("Overwrite    {new} new and {changed} rewritten files, {}", human_bytes(bytes));
        for group in overwrite {
            let (path, new, changed) = (&group.path, group.new, group.changed);
            let cache = if group.cache { "  (a cache, expected)" } else { "" };
            println!("  {path:<44} {new:>5} new {changed:>5} rewritten  {}{cache}", human_bytes(group.bytes));
        }
    }
}

fn print_world_progress(p: &gametest::world::WorldProgress) {
    use gametest::world::WorldPhase;
    let text = match p.phase {
        WorldPhase::Preparing => "Installing the test tools and making the test profile".to_owned(),
        WorldPhase::Shaders => {
            "Main menu first: Community Shaders compiles its shaders before the tour (its cache is out of date)"
                .to_owned()
        }
        WorldPhase::Launching if p.launch > 1 => format!("Starting the game again (start {})", p.launch),
        WorldPhase::Launching => "Starting through Mod Organizer 2".to_owned(),
        WorldPhase::Loading => "Loading the game".to_owned(),
        WorldPhase::Testing => match &p.current {
            Some(test) => format!("Test {} of {}: {test}", (p.done + 1).min(p.total), p.total),
            None => format!("{} of {} tests done", p.done, p.total),
        },
        WorldPhase::SaveLoad => format!("Save check (start {}): one start saves, the next loads the save", p.launch),
        WorldPhase::Closing => "Closing the game".to_owned(),
    };
    eprintln!("  … {text}");
}

fn print_world_report(layout: &Layout, report: &gametest::world::WorldReport) {
    use gametest::Verdict;
    use gametest::world::{GameEnd, GameStart, Halt, SaveLoad, TestOutcome};
    if let Some(halt) = report.halt {
        let why = match halt {
            Halt::NotStarted => "the game didn't start",
            Halt::NoTests => "AutoTest never started a test: something stops the game before (a menu, a plugin)",
            Halt::Crashing => "the game crashed twice in a row with no test running",
            Halt::TooManyLaunches => "the game had to be started too many times",
        };
        println!("\nStopped      {why}");
    }
    if report.no_screen {
        println!(
            "\nNo screen    no screen was on, so the NPC screenshots were left out (without one each takes minutes \
             and saves no picture), and Engine Fixes' save screenshot fix was off. Turn the monitor on and test \
             again for those."
        );
    }
    let passed = report.tests.iter().filter(|t| t.outcome == TestOutcome::Passed).count();
    if !report.tests.is_empty() {
        println!("\nTests        {passed} of {} passed", report.tests.len());
    }
    for test in report.tests.iter().filter(|t| t.outcome != TestOutcome::Passed) {
        let what = match test.outcome {
            TestOutcome::Crashed => "crashed",
            TestOutcome::Frozen => "froze",
            _ => "not run",
        };
        println!("  {what:<10} {}  ({})", test.label, test.name);
    }
    let shots = gametest::world::shots_dir(layout, report);
    match (&shots, report.screenshots.len()) {
        (Some(dir), n) if n > 0 => println!("Screenshots  {n} in {}", dir.display()),
        _ => println!("Screenshots  none"),
    }
    for test in &report.tests {
        let own = test.screenshot.iter().filter(|s| !test.pictures.contains(s));
        let files: Vec<&str> = own.chain(&test.pictures).map(String::as_str).collect();
        if !files.is_empty() {
            println!("  {:<20} {}", test.label, files.join(", "));
        }
    }
    for odd in &report.odd_pictures {
        let what = match odd.oddity {
            gametest::camera::Oddity::Black => "black",
            gametest::camera::Oddity::Purple => "purple, the color of a missing texture",
        };
        println!("Look at      {} ({}): {what}", odd.file, odd.label);
    }
    let save = match report.save_load {
        SaveLoad::Loaded => "loaded",
        SaveLoad::NotSaved => "not tested: AutoTest's save didn't finish (the game stopped answering while saving)",
        SaveLoad::NotLoaded => "didn't load: the game stayed at the main menu",
        SaveLoad::Crashed => "the game crashed loading it",
        SaveLoad::Frozen => "loaded, then the game stopped answering",
        SaveLoad::NotRun if report.visit => "not tested: a visit only looks",
        SaveLoad::NotRun => "not tested: the tour stopped early",
    };
    println!("Save         {save}");
    if report.tests.is_empty() && !report.screenshots.is_empty() {
        println!("  {}", report.screenshots.join(", "));
    }
    let starts: Vec<String> = report
        .launches
        .iter()
        .map(|l| {
            let start = match l.start {
                GameStart::NewGame => "new game",
                GameStart::LoadedSave => "loaded save",
                GameStart::Neither => "no game",
            };
            let end = match l.end {
                GameEnd::Finished => "finished",
                GameEnd::Crashed => "crashed",
                GameEnd::Frozen => "froze",
                GameEnd::NotStarted => "didn't start",
            };
            format!("{start}, {end} ({} s)", l.secs)
        })
        .collect();
    println!("Starts       {}", starts.join("; "));
    if let Some(warm) = report.warm_up {
        let end = match warm.end {
            GameEnd::Finished => "compiled, then closed",
            GameEnd::Crashed => "the game crashed at the main menu",
            GameEnd::Frozen => "still compiling at the limit, or no main menu; the tour started anyway",
            GameEnd::NotStarted => "the game didn't start",
        };
        println!(
            "Warm-up      a start before the tour, at the main menu for Community Shaders: {end} ({} s)",
            warm.secs
        );
    }
    if let Some(secs) = report.shaders_secs {
        println!("Shaders      compiled in {} min {} s (Community Shaders)", secs / 60, secs % 60);
    }
    for name in &report.disabled_mods {
        println!("Turned off   {name} (it starts a new game in a menu, which pauses AutoTest)");
    }
    for plugin in &report.failed_plugins {
        println!("Not loaded   {}  {}", plugin.file, plugin.message.as_deref().unwrap_or("(no result in skse64.log)"));
    }
    print_findings(&report.crash_logs, &report.issues, &report.overwrite);
    let verdict = match report.verdict {
        Verdict::Passed => "PASSED",
        Verdict::Warnings => "PASSED, WITH THINGS TO LOOK AT",
        Verdict::Failed => "FAILED",
    };
    println!("\nResult       {verdict}  ({} min {} s)", report.total_secs / 60, report.total_secs % 60);
}

fn print_graphics_plan(plan: &graphics::Plan) {
    let mode = match plan.mode {
        settings::WindowMode::Fullscreen => "exclusive fullscreen",
        settings::WindowMode::Borderless => "borderless",
        settings::WindowMode::Windowed => "windowed",
    };
    let hz = plan.refresh_rate.map(|r| format!(" at {r} Hz")).unwrap_or_default();
    println!("Output      {}x{}, {mode}{hz}", plan.width, plan.height);
    println!("VSync       {}", if plan.vsync { "on" } else { "off" });
    match plan.fps_limit {
        Some(fps) => println!("FPS cap     {fps}"),
        None => println!("FPS cap     SSE Display Tweaks' default (240)"),
    }
    let method = match plan.method {
        graphics::Method::Dlss => "DLSS",
        graphics::Method::Fsr => "FSR",
        graphics::Method::Taa => "TAA (no upscaling)",
        graphics::Method::Off => "off",
    };
    match plan.quality {
        Some(q) => println!("Upscaler    {method} {q:?}, renders at {}x{}", plan.render_width, plan.render_height),
        None => println!("Upscaler    {method}"),
    }
    if let Some(preset) = plan.dlss_preset {
        println!("DLSS preset {preset:?}");
    }
    println!("Frame gen   {}", if plan.frame_generation { "on" } else { "off" });
    println!("Preset      {:?}", plan.preset);
    for note in &plan.notes {
        println!("  note: {}", note.message());
    }
}

fn load_settings(workspace: &Option<PathBuf>) -> Settings {
    let mut s = settings::load();
    if let Some(ws) = workspace {
        s.workspace_root = ws.clone();
    }
    s
}

fn parse_steps(steps: &[String], from: &Option<String>) -> Result<Vec<StepId>> {
    if let Some(from) = from {
        let start = StepId::parse(from).with_context(|| format!("unknown step '{from}'"))?;
        return Ok(StepId::ALL.into_iter().filter(|s| *s >= start).collect());
    }
    if steps.is_empty() {
        return Ok(StepId::ALL.to_vec());
    }
    steps.iter().map(|s| StepId::parse(s).with_context(|| format!("unknown step '{s}'"))).collect()
}

fn print_flags(flags: &[curate::Flag], indent: &str) {
    for flag in flags {
        let tag = match flag.level {
            curate::Level::Warn => "warn",
            curate::Level::Info => "info",
        };
        println!("{indent}{tag}  {}", flag.message);
    }
}

fn print_file(file: &curate::ModFile, indent: &str) {
    println!(
        "{indent}{:>7}  {:<13} {:<12} {:>9}  {}  {}{}",
        file.file_id,
        file.category,
        truncate(&file.version, 12),
        match (file.size, file.size_exact) {
            (0, _) => "?".to_string(),
            (size, true) => human_bytes(size),
            (size, false) => format!("~{}", human_bytes(size)),
        },
        file.uploaded.format("%Y-%m-%d"),
        file.name,
        if file.primary { "  (primary)" } else { "" }
    );
    print_flags(&file.flags, &format!("{indent}         "));
}

fn date(iso: &str) -> &str {
    iso.get(..10).unwrap_or(iso)
}

fn print_get_plan(plan: &curate::GetPlan) {
    println!("{} ({})", plan.mod_name, plan.mod_id);
    print_file(&plan.file, "");
    println!();
    println!("  size {}", plan.file.size_label());
    println!("  to   {}{}", plan.destination.display(), if plan.downloaded { "  (already there)" } else { "" });
}

fn focus(mods: Vec<String>, all: bool) -> conflicts::Focus {
    if all {
        conflicts::Focus::All
    } else if mods.is_empty() {
        conflicts::Focus::Trial
    } else {
        conflicts::Focus::Mods(mods)
    }
}

fn kinds<K: std::fmt::Display>(kinds: &std::collections::BTreeMap<K, usize>) -> String {
    kinds.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")
}

/// How many file or record pairs the text report shows. One line sums up the rest.
const SHOWN_PAIRS: usize = 12;
/// How many records `curate records` shows in text.
const SHOWN_RECORDS: usize = 30;

fn print_reverts(got: &reverts::RevertReport, only: Option<&str>, all: bool) {
    println!("Read {} plugins of the {} profile.", got.plugins, got.profile);
    println!();
    if got.seams.is_empty() {
        println!("Water: no new seam between neighboring cells.");
    } else {
        println!("Water that no longer matches between neighboring cells ({}):", got.seams.len());
        for s in &got.seams {
            let [a, b] = &s.cells;
            let side = |c: &reverts::CellWater| {
                let name = c.name.as_deref().map(|n| format!(" {n}")).unwrap_or_default();
                format!("{},{}{name}: {} ({})", c.x, c.y, c.water, c.plugin)
            };
            println!("  {}  {}  |  {}", s.world, side(a), side(b));
        }
    }
    println!();
    println!("Fixes of Bethesda or the unofficial patch that are undone: {} records", got.fixes);
    let shown = |fix: bool, plugin: &str| match only {
        Some(name) => plugin.eq_ignore_ascii_case(name),
        None => fix || all,
    };
    for p in got.pairs.iter().filter(|p| shown(p.fix, &p.plugin)) {
        println!("  {} over {}: {} ({})", p.plugin, p.loser, p.records, kinds(&p.fields));
        if only.is_none() && !all {
            continue;
        }
        for u in got.undone.iter().filter(|u| u.plugin == p.plugin && u.loser == p.loser) {
            let name = u.name.as_deref().map(|n| format!(" {n}")).unwrap_or_default();
            println!("    {}{name}: {}", u.record, u.fields.join(", "));
        }
    }
    if only.is_none() && !all {
        println!("Other mods' changes undone: {} records.", got.undone.len() - got.fixes);
        println!("--plugin <name> lists one plugin's records, --all every record.");
    }
    print_flags(&got.flags, "");
}

fn print_conflicts(got: &conflicts::LabConflicts) {
    println!(
        "Checked: {} ({} plugins: {}). Read {} mods and {} active plugins.",
        got.focus.join(", "),
        got.focus_plugins.len(),
        if got.focus_plugins.is_empty() { "none".to_string() } else { got.focus_plugins.join(", ") },
        got.mods,
        got.plugins
    );
    println!();
    if got.files.is_empty() {
        println!("Files: no file is shared with another mod.");
    } else {
        println!("Files (the first one wins; loose files beat BSAs, then MO2 priority or the plugin order):");
        let copy = |m: &str, a: &Option<String>| match a {
            Some(a) => format!("{m} ({a})"),
            None => m.to_string(),
        };
        // The biggest pairs, and every pair with a warning. `--json` has them all.
        let warns = |f: &conflicts::FileConflict| f.flags.iter().any(|x| matches!(x.level, curate::Level::Warn));
        let (shown, hidden): (Vec<_>, Vec<_>) =
            got.files.iter().enumerate().partition(|(i, f)| *i < SHOWN_PAIRS || warns(f));
        for (_, f) in &shown {
            println!(
                "  {}  over  {}: {} files ({})",
                copy(&f.winner, &f.winner_archive),
                copy(&f.loser, &f.loser_archive),
                f.count,
                kinds(&f.kinds)
            );
            for p in &f.paths {
                println!("      {p}");
            }
            print_flags(&f.flags, "    ");
        }
        if !hidden.is_empty() {
            let files: usize = hidden.iter().map(|(_, f)| f.count).sum();
            println!("  ...and {} smaller pairs ({files} files). --json lists them all.", hidden.len());
        }
    }
    println!();
    if !got.edits.is_empty() {
        println!("What their plugins change:");
        for e in &got.edits {
            println!("  {} ({}): {} new records, changes {}", e.plugin, e.source, e.new, kinds(&e.changes));
        }
        println!();
    }
    if got.records.is_empty() {
        println!("Records: no record is changed by another plugin too.");
    } else {
        println!("Records both plugins change (the first one loads later and wins):");
        let (shown, rest) = got.records.split_at(got.records.len().min(SHOWN_PAIRS));
        for r in shown {
            println!("  {}  over  {}: {} records ({})", r.winner, r.loser, r.count, kinds(&r.kinds));
            for rec in &r.records {
                println!("      {rec}");
            }
        }
        if !rest.is_empty() {
            let mut left = std::collections::BTreeMap::<&str, usize>::new();
            for r in rest {
                for (k, n) in &r.kinds {
                    *left.entry(k.as_str()).or_default() += n;
                }
            }
            println!(
                "  ...and {} smaller pairs ({} records: {}). --json lists them all.",
                rest.len(),
                rest.iter().map(|r| r.count).sum::<usize>(),
                kinds(&left)
            );
        }
    }
    if !got.flags.is_empty() {
        println!();
        print_flags(&got.flags, "");
    }
}

fn print_loot_note(n: &lab::LootNote) {
    println!("  {:<5}  {}", n.level, n.text);
    if !n.root_files.is_empty() {
        println!(
            "         Unsure: LOOT looks in the game folder, where Root Builder puts {} only while the game runs.",
            n.root_files.join(", ")
        );
    }
}

fn print_order(got: &promote::ListOrder, list: &Path) {
    let path = list.join("modlist.toml");
    println!("The {LAB_PROFILE} profile's order for the list's plugins ({}):", got.lab.len());
    for (i, p) in got.lab.iter().enumerate() {
        let mark = if got.added.contains(p) {
            "  [new]"
        } else if got.moved.contains(p) {
            "  [moved]"
        } else {
            ""
        };
        println!("  {:>3}  {p}{mark}", i + 1);
    }
    if !got.removed.is_empty() {
        println!("In {} but not active in the lab: {}", path.display(), got.removed.join(", "));
    }
    for l in &got.left_out {
        let from = l.provider.as_deref().map(|m| format!("the mod {m}")).unwrap_or_else(|| "the game's Data".into());
        println!("Left out: {} (from {from}, which the list doesn't have; add its mods/<id>.toml first)", l.plugin);
    }
    if got.written {
        println!("Wrote this order into {}.", path.display());
    } else if got.same {
        println!("{} has this order already.", path.display());
    } else {
        println!("{} has another order. `--write` puts this one there.", path.display());
    }
}

fn print_diff(got: &promote::LabDiff) {
    let line = |what: &str, names: &[String]| {
        if !names.is_empty() {
            println!("{what} ({}): {}", names.len(), names.join(", "));
        }
    };
    println!(
        "Mods: {} in the lab, {} in the installed list. Plugins: {} and {}.",
        got.lab_mods, got.list_mods, got.lab_plugins, got.list_plugins
    );
    line("Mods only the lab enables", &got.mods_only_lab);
    line("Mods only the installed list enables", &got.mods_only_list);
    line("Mods in another place", &got.mods_moved);
    line("Plugins only the lab has active", &got.plugins_only_lab);
    line("Plugins only the installed list has active", &got.plugins_only_list);
    line("Plugins in another place", &got.plugins_moved);
    line("Trial mods the lab still enables (the list doesn't install them)", &got.trial);
    match got.recorded {
        None => println!("Files: not compared. `curate diff --record` before the Mod list stage records them."),
        Some(when) => {
            println!("Files: compared with the record from {}.", when.format("%Y-%m-%d %H:%M UTC"));
            for f in &got.files {
                println!("  {}: {} missing, {} extra, {} with another size", f.name, f.missing, f.extra, f.resized);
                for p in &f.missing_paths {
                    println!("    - {p}");
                }
                for p in &f.extra_paths {
                    println!("    + {p}");
                }
                for p in &f.resized_paths {
                    println!("    ~ {p}");
                }
            }
        }
    }
    println!(
        "{}",
        if got.same { "The lab and the installed list match." } else { "The lab and the installed list differ." }
    );
}

/// A step of the distant world, by its id.
fn lod_step(name: &str) -> std::result::Result<lod::Step, String> {
    let all = lod::Step::ALL;
    let ids = all.map(lod::Step::id).join(", ");
    all.into_iter().find(|s| s.id() == name).ok_or_else(|| format!("not a step. Steps: {ids}"))
}

fn print_pgpatcher(got: &pgpatcher::Run) {
    println!(
        "PGPatcher {} patched {} files for {} in {} s, into \"{}\".",
        got.version, got.files, got.profile, got.seconds, got.output
    );
    if let Some(n) = got.truepbr_entries {
        println!("It found {n} TruePBR entries in the mods.");
    }
    println!("Its plugins load last: {}", got.plugins.join(", "));
    for (label, list) in [("Errors", &got.errors), ("Warnings", &got.warnings)] {
        if list.is_empty() {
            continue;
        }
        println!("{label} ({}):", list.len());
        for message in list.iter().take(20) {
            println!("  {message}");
        }
        if list.len() > 20 {
            println!("  … {} more in its log", list.len() - 20);
        }
    }
    println!("Its log: {}", got.log.display());
}

fn print_records(got: &sseedit::RecordReport) {
    println!(
        "SSEEdit compared {} records that {} take part in, with others, in {} s.",
        got.compared,
        got.plugins.join(", "),
        got.seconds
    );
    if got.losses.is_empty() {
        println!("No plugin loses a change.");
    } else {
        println!("Changes that lose to a later plugin:");
        for l in &got.losses {
            let critical = if l.critical > 0 { format!(", {} critical", l.critical) } else { String::new() };
            println!("  {} loses to {} on {} records{critical}", l.plugin, l.winner, l.records);
            if !l.fields.is_empty() {
                println!("      fields: {}", kinds(&l.fields));
            }
        }
        println!();
        println!("Records (the last plugin wins):");
        let (shown, rest) = got.records.split_at(got.records.len().min(SHOWN_RECORDS));
        for r in shown {
            // Versions that only repeat the master add nothing here; `--json` keeps them.
            let versions: Vec<String> = r
                .versions
                .iter()
                .filter(|v| v.state != "same-as-master")
                .map(|v| format!("{} {}", v.plugin, v.state))
                .collect();
            let same = r.versions.len() - versions.len();
            let same = if same > 0 { format!("  [+{same} same as the master]") } else { String::new() };
            let name = if r.editor_id.is_empty() { String::new() } else { format!(" {}", r.editor_id) };
            println!(
                "  {} {}{name}{}: {}{same}",
                r.signature,
                r.form,
                if r.critical { " (critical)" } else { "" },
                versions.join(" > ")
            );
            for lost in &r.lost {
                let fields = if lost.fields.is_empty() { "see SSEEdit".to_string() } else { lost.fields.join(", ") };
                println!("      {} loses: {fields}", lost.plugin);
            }
        }
        if !rest.is_empty() {
            println!("  ...and {} more records. --json lists them all.", rest.len());
        }
    }
    if !got.flags.is_empty() {
        println!();
        print_flags(&got.flags, "");
    }
}

fn run_curate(action: CurateAction, layout: &Layout) -> Result<()> {
    let nexus = curate::Nexus;
    let list = listfeed::current().ok();
    match action {
        CurateAction::Search { words, sort, count, json } => {
            let sort = curate::SearchSort::parse(&sort).context("unknown sort")?;
            let results = curate::search(&nexus, &words.join(" "), sort, count, list.as_ref())?;
            if json {
                return print_json(&results);
            }
            println!("{} mods match \"{}\" (showing {}):", results.total, results.query, results.hits.len());
            for hit in &results.hits {
                let mut tags = Vec::new();
                if hit.in_list {
                    tags.push("in the list".to_string());
                }
                if hit.adult {
                    tags.push("adult".to_string());
                }
                if hit.status != "published" {
                    tags.push(hit.status.clone());
                }
                let tags = if tags.is_empty() { String::new() } else { format!("  [{}]", tags.join(", ")) };
                println!(
                    "  {:>6}  {}  {}  by {}  ({} endorsements, updated {}){tags}",
                    hit.mod_id,
                    hit.name,
                    hit.version,
                    hit.author,
                    hit.endorsements,
                    date(&hit.updated_at)
                );
                println!("          {}", truncate(&hit.summary.replace('\n', " "), 110));
            }
        }
        CurateAction::Info { mod_ref, json } => {
            let info = curate::info(&nexus, curate::parse_mod_ref(&mod_ref)?, list.as_ref())?;
            if json {
                return print_json(&info);
            }
            println!("{} ({})  {}  by {}", info.name, info.mod_id, info.version, info.author);
            println!("{}", info.page_url);
            println!(
                "{} · {} · {} endorsements · {} downloads · created {} · updated {}",
                info.category,
                info.status,
                info.endorsements,
                info.downloads,
                date(&info.created_at),
                date(&info.updated_at)
            );
            println!("{}", info.summary);
            println!();
            if info.requirements.is_empty() && info.dlc_requirements.is_empty() {
                println!("Requirements: none listed on Nexus.");
            } else {
                println!("Requirements:");
                for r in &info.requirements {
                    let indent = "  ".repeat(r.depth as usize);
                    let id = r.mod_id.map(|id| id.to_string()).unwrap_or_else(|| "-".into());
                    let mut extra = Vec::new();
                    if let Some(v) = &r.version {
                        extra.push(v.clone());
                    }
                    if r.in_list {
                        extra.push("in the list".into());
                    }
                    if r.external {
                        extra.push(format!("outside Nexus: {}", r.url));
                    }
                    let extra = if extra.is_empty() { String::new() } else { format!("  ({})", extra.join(", ")) };
                    println!("{indent}{id:>6}  {}{extra}", r.name);
                    if !r.notes.is_empty() {
                        println!("{indent}        note: {}", r.notes.replace('\n', " "));
                    }
                }
                for d in &info.dlc_requirements {
                    println!("  DLC     {} (for mod {})", d.name, d.needed_by);
                }
            }
            println!("Required by {} Nexus mods.", info.required_by);
            println!();
            println!("Main files:");
            for file in &info.main_files {
                print_file(file, "  ");
            }
            if let Some(file) = &info.newest_pre_ae_file {
                println!("Newest file from before Skyrim 1.6:");
                print_file(file, "  ");
            }
            if !info.flags.is_empty() {
                println!();
                println!("Flags:");
                print_flags(&info.flags, "  ");
            }
        }
        CurateAction::Files { mod_ref, all, json } => {
            let mod_id = curate::parse_mod_ref(&mod_ref)?;
            let mut files = curate::files(&nexus, mod_id)?;
            let removed = files.iter().filter(|f| f.category == "REMOVED").count();
            if !all {
                files.retain(|f| f.category != "REMOVED");
            }
            if json {
                return print_json(&files);
            }
            println!("Mod {mod_id}: {} files, newest first. {}", files.len(), curate::mod_page_url(mod_id));
            for file in &files {
                print_file(file, "");
            }
            if !all && removed > 0 {
                println!("{removed} removed files hidden (--all shows them).");
            }
        }
        CurateAction::Describe { mod_ref, raw, json } => {
            let description = curate::describe(&nexus, curate::parse_mod_ref(&mod_ref)?, raw)?;
            if json {
                return print_json(&description);
            }
            println!("{} ({})  {}", description.name, description.mod_id, description.page_url);
            println!();
            println!("{}", description.text);
        }
        CurateAction::Preview { mod_ref, file_ref, json } => {
            let preview =
                curate::preview(&nexus, curate::parse_mod_ref(&mod_ref)?, curate::parse_file_ref(&file_ref)?)?;
            if json {
                return print_json(&preview);
            }
            print_file(&preview.file, "");
            println!();
            println!("{} entries:", preview.total);
            for entry in &preview.entries {
                println!("  {:>9}  {}", human_bytes(entry.size), entry.path);
            }
        }
        CurateAction::Get { url: Some(link), yes, json, .. } => {
            let plan = curate::plan_get_url(layout, &link)?;
            if !yes {
                if json {
                    return print_json(&plan);
                }
                println!("{}  ({} bytes, {})", plan.file_name, plan.size, human_bytes(plan.size));
                println!("  from  {}", plan.link);
                println!(
                    "  to    {}{}",
                    plan.destination.display(),
                    if plan.downloaded { "  (already there)" } else { "" }
                );
                println!();
                println!(
                    "Nothing downloaded. Downloads need the owner's yes on this file and size: run again with --yes."
                );
                return Ok(());
            }
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = curate::get_url(&ctx, layout, &link, plan.size)?;
            if json {
                return print_json(&got);
            }
            println!("{}  →  {}", got.plan.file_name, got.plan.destination.display());
            println!("  bytes   {}", got.bytes);
            println!("  blake3  {}", got.blake3);
            println!();
            println!("Install it in the lab with `sovngarde curate install --url {link}` (docs/curation/INSTALL.md).");
        }
        CurateAction::Get { mod_ref, file_ref, yes, json, .. } => {
            let mod_ref = mod_ref.context("Name the mod and the file, or --url")?;
            let file_ref = file_ref.context("Name the mod and the file, or --url")?;
            let (mod_id, file_id) = (curate::parse_mod_ref(&mod_ref)?, curate::parse_file_ref(&file_ref)?);
            let plan = curate::plan_get(&nexus, layout, mod_id, file_id)?;
            if !yes {
                if json {
                    return print_json(&plan);
                }
                print_get_plan(&plan);
                println!();
                println!(
                    "Nothing downloaded. Downloads need the owner's yes on this file and size: run again with --yes."
                );
                return Ok(());
            }
            let downloader = curate::PremiumDownloader::from_stored_key()?;
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = curate::get(&ctx, &nexus, &downloader, layout, mod_id, file_id, plan.file.size)?;
            if json {
                return print_json(&got);
            }
            print_get_plan(&got.plan);
            println!("  bytes   {}", got.bytes);
            println!("  md5     {}{}", got.md5, if got.verified { "  (Nexus lists it for this file)" } else { "" });
            println!("  blake3  {}", got.blake3);
            print_flags(&got.flags, "  ");
            println!();
            println!(
                "Install it in the lab with `sovngarde curate install {mod_id} {file_id}` (docs/curation/INSTALL.md)."
            );
        }
        CurateAction::Install { mod_ref, file_ref, url, bundled, list, name, choices, hide, json } => {
            let source = match (&url, &bundled, mod_ref, file_ref) {
                (Some(link), _, _, _) => lab::LabSource::Url(link),
                (_, Some(folder), _, _) => lab::LabSource::Bundled { list: &list, folder },
                (_, _, Some(m), Some(f)) => {
                    lab::LabSource::Nexus { mod_id: curate::parse_mod_ref(&m)?, file_id: curate::parse_file_ref(&f)? }
                }
                _ => bail!("Name the mod and the file, or --url, or --bundled."),
            };
            let choices = choices.as_deref().map(read_choices).transpose()?;
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = lab::install(&ctx, &nexus, layout, source, name.as_deref(), choices.as_deref(), &hide)?;
            if json {
                return print_json(&got);
            }
            println!("{} {}  →  MO2/mods/{}  ({} files)", got.mod_name, got.version, got.folder, got.files);
            if got.hidden > 0 {
                println!("  {} file(s) hidden (.mohidden)", got.hidden);
            }
            if got.profile_created {
                println!("Created the Curation profile from Default.");
            }
            for p in &got.plugins {
                let kind = match (p.header.master, p.header.light) {
                    (_, true) => "light",
                    (true, false) => "master",
                    _ => "plugin",
                };
                println!(
                    "  {}  {kind}, header {:.2}, form {}, masters: {}",
                    p.name,
                    p.header.version,
                    p.header.form_version,
                    p.header.masters.join(", ")
                );
            }
            for a in &got.archives {
                println!("  {a}");
            }
            for i in &got.inis {
                println!("  {i}");
            }
            if !got.choices.is_empty() {
                println!("  FOMOD: {} choice(s), as recorded", got.choices.len());
            }
            print_flags(&got.flags, "  ");
            println!();
            println!(
                "Test it in the app with \"Play release candidate\" (or `sovngarde play --candidate`). Play still starts \
                 the list."
            );
        }
        CurateAction::Fomod { mod_ref, file_ref, choices, json } => {
            let (mod_id, file_id) = (curate::parse_mod_ref(&mod_ref)?, curate::parse_file_ref(&file_ref)?);
            let choices = choices.as_deref().map(read_choices).transpose()?.unwrap_or_default();
            let preview = lab::fomod(layout, mod_id, file_id, &choices)?;
            if json {
                return print_json(&preview);
            }
            print_fomod(&preview, !choices.is_empty());
        }
        CurateAction::Sort { list, json } => {
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = lab::sort(&ctx, layout, &list)?;
            if json {
                return print_json(&got);
            }
            println!("Load order of the Curation profile, after the base game and Creation Club:");
            for (i, p) in got.order.iter().enumerate() {
                println!("  {:>3}  {p}", i + 1);
            }
            println!("{}", if got.changed { "The order changed." } else { "The order didn't change." });
            if got.stable {
                println!("A second sort changes nothing.");
            } else {
                println!("A second sort moves {}: LOOT's rules don't settle.", got.moved_again.join(", "));
            }
            println!("Masterlist: {}", got.masterlist);
            match &got.userlist {
                Some(path) => println!("The list's LOOT rules: {path} ({} on installed plugins)", got.user_rules.len()),
                None => println!("The list's LOOT rules: none yet ({}/{})", list.display(), lab::USERLIST),
            }
            for r in &got.user_rules {
                let missing = if r.installed { "" } else { "  [not installed]" };
                let reason = if r.reason.is_empty() { String::new() } else { format!(": {}", r.reason) };
                println!("  {} {} {}{missing}{reason}", r.plugin, r.kind, r.target);
            }
            for n in &got.general {
                print_loot_note(n);
            }
            for p in &got.plugins {
                let group = p.group.as_deref().map(|g| format!("  (group: {g})")).unwrap_or_default();
                println!("{}{group}", p.name);
                for n in &p.notes {
                    print_loot_note(n);
                }
            }
            if !got.inactive.is_empty() {
                println!("Installed but not active ({}): {}", got.inactive.len(), got.inactive.join(", "));
            }
            if !got.official_dirty.is_empty() {
                println!(
                    "LOOT finds {} of Bethesda's own plugins dirty (base game and Creation Club). Cleaning them is a \
                     decision for the whole list, not for one mod (--json lists them).",
                    got.official_dirty.len()
                );
            }
        }
        CurateAction::Conflicts { mods, all, paths, json } => {
            let got = conflicts::lab(layout, &focus(mods, all), paths)?;
            if json {
                return print_json(&got);
            }
            print_conflicts(&got);
        }
        CurateAction::Reverts { profile, plugin, all, json } => {
            let got = reverts::check(layout, &profile)?;
            if json {
                return print_json(&got);
            }
            print_reverts(&got, plugin.as_deref(), all);
        }
        CurateAction::Sseedit { yes, open, json } => {
            if open {
                let root = sseedit::open(layout)?;
                println!("SSEEdit is starting with every plugin of Curation (its Data folder: {}).", root.display());
                println!("Look, don't save: saving would change the mod's own plugin.");
                println!("Every 14 days SSEEdit first shows a message from its developer: read it and close it.");
                return Ok(());
            }
            let plan = sseedit::plan(layout);
            if !yes {
                if json {
                    return print_json(&plan);
                }
                println!("SSEEdit {} (xEdit's official release on GitHub)", plan.version);
                println!("  from {}", plan.url);
                println!("  size {} bytes ({})", plan.size, human_bytes(plan.size));
                println!("  to   {}", plan.folder.display());
                if plan.installed {
                    println!("Already installed.");
                } else {
                    println!("With the owner's yes on this file and size, run it again with --yes.");
                }
                return Ok(());
            }
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = sseedit::install(&ctx, layout, plan.size)?;
            if json {
                return print_json(&got);
            }
            println!("SSEEdit {} is in {}.", got.version, got.folder.display());
            println!("Compare records with `sovngarde curate records` (docs/curation/CONFLICTS.md).");
        }
        CurateAction::Records { mods, all, json } => {
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = sseedit::records(&ctx, layout, &focus(mods, all))?;
            if json {
                return print_json(&got);
            }
            print_records(&got);
        }
        CurateAction::Clean { plugins, write, list, json } => {
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let got = clean::curate(&ctx, layout, &list, &plugins, write)?;
            if json {
                return print_json(&got);
            }
            println!("SSEEdit {} cleaned {} plugins in {} s:", got.lab.sseedit, got.lab.cleaned.len(), got.lab.seconds);
            for c in &got.lab.cleaned {
                let navmeshes =
                    if c.navmeshes > 0 { format!(", {} deleted navmeshes left", c.navmeshes) } else { String::new() };
                println!(
                    "  {}: {} identical to master removed, {} undeleted{navmeshes}",
                    c.plugin, c.removed, c.undeleted
                );
            }
            if !got.lab.unchanged.is_empty() {
                println!("Left as they were: {}", got.lab.unchanged.join(", "));
            }
            if !got.lab.cleaned.is_empty() {
                println!("The copies are in the mod \"{}\", at the bottom of {LAB_PROFILE}.", clean::MOD_NAME);
            }
            match &got.still_dirty {
                Some(d) if !d.is_empty() => println!("LOOT still finds dirty: {}", d.join(", ")),
                Some(_) => println!("LOOT finds none of Bethesda's plugins dirty now."),
                None => {}
            }
            if got.written {
                println!("modlist.toml's [clean] lists them. Next: `sovngarde modlist build --hash`.");
            } else if !got.lab.cleaned.is_empty() {
                println!("Add --write to put their hashes into modlist.toml.");
            }
        }
        CurateAction::Pgpatcher { yes, check, json } => {
            if check {
                let got = pgpatcher::status(layout, LAB_PROFILE, &pgpatcher::DEFAULT_PATCHERS)?;
                if json {
                    return print_json(&got);
                }
                match (&got.last, got.current) {
                    (Some(last), true) => println!(
                        "{LAB_PROFILE}'s PGPatcher output is up to date: {} files, made {}.",
                        last.files,
                        last.finished.format("%Y-%m-%d %H:%M UTC")
                    ),
                    (Some(last), false) => println!(
                        "{LAB_PROFILE}'s PGPatcher output is out of date: the mods, the load order or the settings \
                         changed since {}. Run `curate pgpatcher`.",
                        last.finished.format("%Y-%m-%d %H:%M UTC")
                    ),
                    (None, _) => println!("{LAB_PROFILE} has no PGPatcher output yet. Run `curate pgpatcher`."),
                }
                return Ok(());
            }
            let plan = pgpatcher::plan(layout);
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            if !plan.installed {
                if !yes {
                    if json {
                        return print_json(&plan);
                    }
                    println!("PGPatcher {} (its official release on GitHub, GPL-3.0)", plan.version);
                    println!("  from {}", plan.url);
                    println!("  size {} bytes ({})", plan.size, human_bytes(plan.size));
                    println!("  to   {}", plan.folder.display());
                    println!("With the owner's yes on this file and size, run it again with --yes.");
                    return Ok(());
                }
                pgpatcher::install(&ctx, layout, plan.size)?;
            }
            let got = pgpatcher::run(&ctx, layout, LAB_PROFILE, &pgpatcher::DEFAULT_PATCHERS)?;
            if json {
                return print_json(&got);
            }
            print_pgpatcher(&got);
        }
        CurateAction::Lod { steps, check, json } => {
            if check {
                let states = lod::curate::check(layout, &steps)?;
                if json {
                    return print_json(&states);
                }
                for (step, state) in states {
                    println!("{:<10} {:<10} {state:?}", step.id(), step.program());
                }
                return Ok(());
            }
            let ctx = StepContext::new(StepId::Modlist, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let runs = lod::curate::make(&ctx, layout, &steps)?;
            if json {
                return print_json(&runs);
            }
            for run in &runs {
                println!(
                    "{}: {} files, {} in {} s, {} worlds",
                    run.step.program(),
                    run.files,
                    human_bytes(run.bytes),
                    run.seconds,
                    run.worlds.len()
                );
            }
        }
        CurateAction::Place { name, after, before, section, after_section, before_section, list, json } => {
            let to = match (after, before, section) {
                (Some(m), _, _) => mo2::Place::After(m),
                (_, Some(m), _) => mo2::Place::Before(m),
                (_, _, Some(s)) => mo2::Place::EndOf(s),
                _ => bail!("Say where: --after <mod>, --before <mod> or --section <name>."),
            };
            let new_at = match (after_section, before_section) {
                (Some(s), _) => Some(mo2::SectionAt::After(s)),
                (_, Some(s)) => Some(mo2::SectionAt::Before(s)),
                _ => None,
            };
            let got = lab::place(layout, &name, &to, new_at.as_ref(), &list)?;
            if json {
                return print_json(&got);
            }
            if let (Some(section), Some(at)) = (&got.section, &got.section_at) {
                println!("Made the section {section} in {LAB_PROFILE}, {at}.");
                println!("  Add it to modlist.toml as a [[section]] with a blurb, and its Portuguese to i18n.ts.");
            }
            let section = got.section.as_deref().map(|s| format!(" in {s}")).unwrap_or_default();
            println!("{} now sits{section} in {LAB_PROFILE}.", got.name);
            if let Some(m) = &got.after {
                println!("  It wins file conflicts over {m} (just below it).");
            }
            if let Some(m) = &got.before {
                println!("  {m} (just above it) wins over it.");
            }
        }
        CurateAction::Order { list, write, json } => {
            let got = promote::order(layout, &list, write)?;
            if json {
                return print_json(&got);
            }
            print_order(&got, &list);
        }
        CurateAction::Usage { mod_ref, limit, refresh, json } => {
            let cache = layout.internal().join("wabbajack");
            let got = usage::usage(&nexus, &usage::Http, &cache, curate::parse_mod_ref(&mod_ref)?, limit, refresh)?;
            if json {
                return print_json(&got);
            }
            println!(
                "{} (mod {}): named in {} of {} Wabbajack lists",
                got.mod_name, got.mod_id, got.named_in, got.lists
            );
            for list in &got.checked {
                let bees = if list.bees { "  [BEES: likely 1.5.97]" } else { "" };
                if list.files.is_empty() {
                    println!("  {}  ({}): another mod of that name{bees}", list.name, list.machine_url);
                    continue;
                }
                let files: Vec<String> = list.files.iter().map(|f| format!("{} ({})", f.file_id, f.version)).collect();
                println!("  {}  ({}): file {}{bees}", list.name, list.machine_url, files.join(", "));
            }
            if !got.not_checked.is_empty() {
                let shown: Vec<&str> = got.not_checked.iter().take(8).map(String::as_str).collect();
                let more = got.not_checked.len() - shown.len();
                let more = if more > 0 { format!(" and {more} more") } else { String::new() };
                println!("  not read: {}{more}", shown.join(", "));
            }
            for f in &got.files {
                println!(
                    "  file {} (version {}): {} list(s), {} with BEES",
                    f.file_id, f.version, f.lists, f.bees_lists
                );
            }
            print_flags(&got.flags, "");
        }
        CurateAction::Coverage { mods, file, under, depth, json } => {
            let file = match file.as_slice() {
                [m, f] => Some((curate::parse_mod_ref(m)?, curate::parse_file_ref(f)?)),
                _ => None,
            };
            let query = coverage::Query { mods, file, under, depth };
            let got = coverage::coverage(layout, &nexus, &query)?;
            if json {
                return print_json(&got);
            }
            println!(
                "{} profile: mods replace {} of the game's {} textures and meshes",
                got.profile, got.replaced, got.vanilla
            );
            let measuring = got.measured_replace.is_some();
            if measuring {
                println!(
                    "Measured {}: replaces {}, {} that no other enabled mod replaces",
                    got.measured.join(", "),
                    got.measured_replace.unwrap_or(0),
                    got.measured_only.unwrap_or(0)
                );
            }
            for g in &got.groups {
                if measuring && g.measured == Some(0) {
                    continue;
                }
                let extra = match (g.measured, g.measured_only) {
                    (Some(m), Some(only)) => format!("  measured {m} ({only} still vanilla now)"),
                    _ => String::new(),
                };
                println!("  {:<44} {:>6} game  {:>6} replaced{extra}", g.folder, g.vanilla, g.replaced);
            }
            print_flags(&got.flags, "");
        }
        CurateAction::Diff { record, json } => {
            if record {
                let got = promote::record(layout)?;
                if json {
                    return print_json(&got);
                }
                println!(
                    "Recorded {} files in {} mods of the {LAB_PROFILE} profile: {}",
                    got.files, got.mods, got.path
                );
                println!("Run the Mod list stage now, then `curate diff` to compare.");
                return Ok(());
            }
            let got = promote::diff(layout)?;
            if json {
                return print_json(&got);
            }
            print_diff(&got);
        }
        CurateAction::Select { profile } => {
            lab::select_profile(layout, &profile)?;
            println!("MO2 now opens the {profile} profile when started by hand.");
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let settings = load_settings(&cli.workspace);
    let layout = Layout::new(&settings.workspace_root);

    match cli.command {
        Command::Status { json } => {
            let report = status::collect(&settings);
            if json {
                print_json(&report)?;
            } else {
                println!("Sovngarde {}  —  workspace: {}", report.app_version, report.paths.root.display());
                match &report.source_game {
                    Some(g) => println!(
                        "Source game : {} ({})",
                        g.path.display(),
                        g.version.map(|v| v.to_string()).unwrap_or_default()
                    ),
                    None => println!("Source game : {}", report.source_error.as_deref().unwrap_or("not found")),
                }
                match &report.stock_game {
                    Some(g) => println!(
                        "Stock Game  : {} ({})",
                        g.path.display(),
                        g.version.map(|v| v.to_string()).unwrap_or_default()
                    ),
                    None => println!("Stock Game  : not created"),
                }
                println!("MO2         : {}", report.mo2_version.as_deref().unwrap_or("not installed"));
                println!("SKSE64      : {}", if report.skse_installed { report.skse_version } else { "not installed" });
                println!("Root Builder: {}", report.root_builder_version.as_deref().unwrap_or("not installed"));
                let update = report.modlist_update.as_ref().map(|u| format!(" (v{} available)", u.version));
                println!(
                    "Mod list    : {}{}",
                    report.modlist_installed_version.as_deref().unwrap_or("not installed"),
                    update.unwrap_or_default()
                );
                println!(
                    "VC++ runtime: {}{}",
                    report.vc_runtime.version.as_deref().unwrap_or("not installed"),
                    if report.vc_runtime.ok { "" } else { " (too old or missing: the list needs 14.40+)" }
                );
                println!();
                for step in &report.steps {
                    println!("  {:<28} {:?}", step.title, step.status);
                }
                println!("\nReady to play: {}", if report.ready { "yes" } else { "no" });
            }
        }
        Command::Setup { steps, from, change_saves } => {
            let steps = parse_steps(&steps, &from)?;
            pipeline::run_steps(
                &steps,
                &settings,
                &RunOptions { change_saves, ..RunOptions::default() },
                Arc::new(TerminalReporter),
                Arc::new(AtomicBool::new(false)),
            )?;
        }
        Command::Verify { json } => {
            let ctx = StepContext::new(StepId::Finalize, Arc::new(TerminalReporter), Arc::new(AtomicBool::new(false)));
            let report = snapshot::verify(&ctx, &layout)?;
            if json {
                print_json(&report)?;
            } else {
                println!(
                    "Checked {} files: {} missing, {} modified — {}",
                    report.checked,
                    report.missing.len(),
                    report.modified.len(),
                    if report.ok { "stock is intact" } else { "stock differs from the sealed manifest" }
                );
                for m in report.missing.iter().chain(report.modified.iter()) {
                    println!("  {m}");
                }
            }
        }
        Command::Tweaks { action } => {
            let states = match action {
                TweaksAction::List { json } => {
                    let states = tweaks::list(&layout)?;
                    if json {
                        return print_json(&states);
                    }
                    states
                }
                TweaksAction::Enable { ids } => tweaks::set(&layout, settings.graphics_preset, &ids, &[])?,
                TweaksAction::Disable { ids } => tweaks::set(&layout, settings.graphics_preset, &[], &ids)?,
            };
            for t in states {
                println!(
                    "[{}] {:<26} {:<10} {}",
                    if t.enabled { "x" } else { " " },
                    t.tweak.id,
                    t.tweak.category,
                    t.tweak.title
                );
            }
        }
        Command::Ini { action } => match action {
            IniAction::Show { file } => print!("{}", tweaks::read_file(&layout, &file)?),
            IniAction::Get { file, section, key } => match tweaks::get_value(&layout, &file, &section, &key)? {
                Some(v) => println!("{v}"),
                None => bail!("[{section}] {key} is not set in {file}"),
            },
            IniAction::Set { file, section, key, value } => {
                tweaks::set_value(&layout, &file, &section, &key, Some(&value))?;
                println!("{file}: [{section}] {key}={value}");
            }
            IniAction::Unset { file, section, key } => {
                tweaks::set_value(&layout, &file, &section, &key, None)?;
                println!("{file}: removed [{section}] {key}");
            }
        },
        Command::Modlist { action } => match action {
            ModlistAction::Show { json } => {
                let list = listfeed::current()?;
                let report = modlist::status(&layout, &list);
                if json {
                    return print_json(&report);
                }
                println!(
                    "{} {} ({}) — {} mods, {}",
                    report.name,
                    report.version,
                    report.channel,
                    report.mods.len(),
                    human_bytes(report.total_size)
                );
                for m in &report.mods {
                    println!(
                        "  {:<10} {:<36} {:<8} {}",
                        format!("{:?}", m.state),
                        m.name,
                        m.version,
                        m.page_url.as_deref().unwrap_or("(the list's own files or a link)")
                    );
                }
                println!("Load order: {}", report.plugins.join(", "));
                println!("Up to date: {}", if report.up_to_date { "yes" } else { "no" });
            }
            ModlistAction::Fetch { json } => {
                let check = listfeed::fetch()?;
                if json {
                    return print_json(&check);
                }
                match &check.needs_app {
                    Some(app) => println!("List {} is published. It needs Sovngarde {app} or newer.", check.version),
                    None if check.changed => println!("List {} is published. Saved.", check.version),
                    None => println!("List {} is published. Already here.", check.version),
                }
            }
            ModlistAction::Lint { dir, nexus, json } => {
                let transport = curate::Nexus;
                let report = lint::lint(&dir, Some(&layout), nexus.then_some(&transport as &dyn curate::Transport));
                if json {
                    print_json(&report)?;
                } else {
                    for f in &report.findings {
                        let tag = match f.level {
                            lint::Severity::Error => "error",
                            lint::Severity::Warn => " warn",
                            lint::Severity::Info => " info",
                        };
                        println!("{tag}  [{}] {}", f.check, f.message);
                    }
                    println!(
                        "List {}: {} error(s), {} warning(s). Checks: {}.",
                        report.version.as_deref().unwrap_or("?"),
                        report.errors,
                        report.warnings,
                        report.checks.join(", ")
                    );
                }
                if report.errors > 0 {
                    bail!("modlist lint found {} error(s)", report.errors);
                }
            }
            ModlistAction::Options { set, apply, candidate, json } => {
                let mut settings = settings;
                if !set.is_empty() {
                    let offered = listfeed::current()?;
                    let installed = listoptions::for_profile(&layout, MO2_PROFILE);
                    for pair in &set {
                        let (id, choice) =
                            pair.split_once('=').with_context(|| format!("'{pair}': write <option>=<choice>"))?;
                        let option = installed
                            .iter()
                            .chain(&offered.options)
                            .find(|o| o.id == id)
                            .with_context(|| format!("The list has no option '{id}'"))?;
                        if choice == "auto" {
                            settings.list_options.remove(id);
                        } else if option.choice(choice).is_some() {
                            settings.list_options.insert(id.to_string(), choice.to_string());
                        } else {
                            let ids: Vec<&str> = option.choices.iter().map(|c| c.id.as_str()).collect();
                            bail!("'{choice}' is not a choice of {id}: {} or auto", ids.join(", "));
                        }
                    }
                    let mut saved = settings::load();
                    saved.list_options = settings.list_options.clone();
                    settings::save(&saved)?;
                }
                if apply {
                    let profile = if candidate { LAB_PROFILE } else { MO2_PROFILE };
                    let options = listoptions::for_profile(&layout, profile);
                    let applied = listoptions::apply(&layout, profile, &options, &settings, settings.graphics_preset)?;
                    if json {
                        return print_json(&applied);
                    }
                    if applied.closed_mo2 {
                        println!("Closed Mod Organizer 2 first.");
                    }
                    for (option, choice) in &applied.choices {
                        println!("{option:<20} {choice}");
                    }
                    for file in &applied.missing {
                        println!("{profile} has no {file} yet: the ini step makes it.");
                    }
                    for file in &applied.absent {
                        println!("{profile}: no mod has {file}, so there is nothing to set.");
                    }
                    if let Some(backup) = &applied.overwrite_backup {
                        for file in &applied.moved_from_overwrite {
                            println!("MO2/{file} hid the list's copy: moved to {}", backup.display());
                        }
                    }
                    if applied.written.is_empty() {
                        println!("{profile}: every file already matched.");
                    } else {
                        println!("{profile}: wrote");
                        for file in &applied.written {
                            println!("  MO2/{file}");
                        }
                    }
                    return Ok(());
                }
                let offered = listfeed::current().ok();
                let states = listoptions::states(&layout, &settings, offered.as_ref());
                if json {
                    return print_json(&states);
                }
                if states.is_empty() {
                    println!("The installed list has no options.");
                }
                let preset = format!("{:?}", settings.graphics_preset.concrete());
                for s in &states {
                    let auto = s.presets.get(&preset).unwrap_or(&s.default);
                    let now = match &s.chosen {
                        Some(choice) => choice.clone(),
                        None => format!("auto ({auto} on {preset})"),
                    };
                    let choices: Vec<&str> = s.choices.iter().map(|c| c.id.as_str()).collect();
                    println!("{:<20} {now:<24} {}{}", s.id, choices.join(" | "), if s.unseen { "  [new]" } else { "" });
                    println!("{:<20} {}", "", s.why);
                }
            }
            ModlistAction::Build { dir, check, hash, offline } => {
                let sources = manifest::load_sources(&dir)?;
                let out = dir.join("manifest.json");
                let previous = std::fs::read_to_string(&out).ok().and_then(|raw| manifest::parse(&raw).ok());
                if check {
                    let built = previous.with_context(|| format!("{} is missing or invalid", out.display()))?;
                    manifest::matches_sources(&built, &sources)?;
                    println!("{} matches the TOML files", out.display());
                    return Ok(());
                }
                if offline {
                    let previous = previous.with_context(|| format!("{} is missing or invalid", out.display()))?;
                    let mut known = |source: &manifest::Source| {
                        if let Some(found) = url_archive(&layout, source)? {
                            return Ok(found);
                        }
                        let m = previous.mods.iter().find(|m| m.source == *source).ok_or_else(|| {
                            sovngarde_core::Error::Precondition(format!(
                                "{} is new: build without --offline",
                                describe_source(source)
                            ))
                        })?;
                        Ok(ResolvedFile {
                            version: m.version.clone(),
                            size: m.size,
                            category: "MAIN".into(),
                            blake3: m.blake3.clone(),
                        })
                    };
                    let (mut built, _) = manifest::build(&sources, Some(&previous), &mut known)?;
                    if hash {
                        for line in modlist::pin_archives(&layout, &mut built)? {
                            eprintln!("  {line}");
                        }
                    }
                    std::fs::write(&out, manifest::to_json(&built)?)?;
                    println!(
                        "Wrote {} offline ({} mods, {}, {} options)",
                        out.display(),
                        built.mods.len(),
                        human_bytes(built.total_size()),
                        built.options.len()
                    );
                    return Ok(());
                }
                let mut resolve = |source: &manifest::Source| {
                    if let Some(found) = url_archive(&layout, source)? {
                        return Ok(found);
                    }
                    let Some(file) = source.nexus() else {
                        // A link whose archive isn't here: the size and BLAKE3 the list had for it.
                        let m = previous.as_ref().and_then(|p| p.mods.iter().find(|m| m.source == *source));
                        return m
                            .map(|m| ResolvedFile {
                                version: m.version.clone(),
                                size: m.size,
                                category: "URL".into(),
                                blake3: m.blake3.clone(),
                            })
                            .ok_or_else(|| {
                                sovngarde_core::Error::Precondition(format!(
                                    "{} isn't on this PC. Download it first: `sovngarde curate get --url <link> --yes`.",
                                    describe_source(source)
                                ))
                            });
                    };
                    let info = nexus::file_info(file.mod_id, file.file_id)?;
                    // Without Nexus's size: the lab's download (its MD5 was checked by `curate get`), else the
                    // size the list already had for this file.
                    let size = info
                        .size
                        .or_else(|| {
                            curate::local_archive(&layout, file.mod_id, file.file_id)
                                .and_then(|p| std::fs::metadata(p).ok())
                                .map(|meta| meta.len())
                        })
                        .or_else(|| previous.as_ref()?.mods.iter().find(|m| m.nexus() == Some(file)).map(|m| m.size))
                        .ok_or_else(|| {
                            sovngarde_core::Error::Precondition(format!(
                                "Nexus doesn't list the size of file {} of mod {}. Download it first: \
                                 `sovngarde curate get {} {}`.",
                                file.file_id, file.mod_id, file.mod_id, file.file_id
                            ))
                        })?;
                    eprintln!(
                        "  {:>6}/{:<7} {} {} ({}{})",
                        file.mod_id,
                        file.file_id,
                        info.name,
                        info.version,
                        human_bytes(size),
                        if info.size.is_none() { ", from the download: Nexus lists no size" } else { "" }
                    );
                    Ok(ResolvedFile { version: info.version, size, category: info.category, blake3: None })
                };
                let (mut built, warnings) = manifest::build(&sources, previous.as_ref(), &mut resolve)?;
                for warning in &warnings {
                    eprintln!("warning: {warning}");
                }
                if hash {
                    for line in modlist::pin_archives(&layout, &mut built)? {
                        eprintln!("  {line}");
                    }
                }
                std::fs::write(&out, manifest::to_json(&built)?)?;
                println!("Wrote {} ({} mods, {})", out.display(), built.mods.len(), human_bytes(built.total_size()));
            }
        },
        Command::Curate { action } => run_curate(action, &layout)?,
        Command::Mods { json } => {
            let mods = mo2::read_modlist(&layout);
            if json {
                return print_json(&mods);
            }
            let mut last: Option<String> = None;
            for (m, section) in mods.iter().zip(mo2::section_of_each(&mods)) {
                if m.separator {
                    continue;
                }
                if section.is_some() && section != last {
                    println!("{}", section.as_deref().unwrap_or_default());
                }
                let indent = if section.is_some() { "  " } else { "" };
                println!("{indent}[{}] {}", if m.enabled { "x" } else { " " }, m.name);
                last = section;
            }
        }
        Command::Plugins { json } => {
            let plugins = mo2::read_plugins(&layout);
            if json {
                return print_json(&plugins);
            }
            for p in plugins {
                println!("[{}] {}", if p.enabled { "x" } else { " " }, p.name);
            }
        }
        Command::Context => {
            let report = status::collect(&settings);
            print!("{}", context::markdown(&report));
        }
        Command::Play { candidate } => {
            if candidate {
                launch::play_candidate(&layout)?;
                println!("Launching the release candidate (Curation profile) through Mod Organizer 2…");
            } else {
                launch::play(&layout)?;
                println!("Launching Skyrim through Mod Organizer 2…");
            }
        }
        Command::Test { candidate, world, visit, hour, still, weather, load, json } => {
            let build = if candidate { gametest::Build::Candidate } else { gametest::Build::List };
            if world {
                eprintln!(
                    "In-world test: {} ({} profile, in a copy of it)",
                    if candidate { "release candidate" } else { "installed list" },
                    build.profile()
                );
                let report = gametest::world::run(
                    &layout,
                    build,
                    &gametest::world::Options { visit, hour, still, weather, load },
                    &print_world_progress,
                    &AtomicBool::new(false),
                )?;
                if json {
                    return print_json(&report);
                }
                print_world_report(&layout, &report);
                return Ok(());
            }
            let progress = |phase: gametest::Phase| {
                let text = match phase {
                    gametest::Phase::Launching => "Starting through Mod Organizer 2",
                    gametest::Phase::Loading => "Loading, up to the main menu",
                    gametest::Phase::Shaders => "Main menu. Community Shaders is compiling its shaders",
                    gametest::Phase::Settling => "Main menu. Waiting for the plugins' logs to go quiet",
                    gametest::Phase::Closing => "Closing the game",
                };
                eprintln!("  … {text}");
            };
            eprintln!(
                "Startup test: {} ({} profile)",
                if candidate { "release candidate" } else { "installed list" },
                build.profile()
            );
            let report = gametest::run(&layout, build, &progress, &AtomicBool::new(false))?;
            if json {
                return print_json(&report);
            }
            print_test_report(&report);
        }
        Command::Graphics { apply, candidate, json } => {
            if apply {
                let profile = if candidate { LAB_PROFILE } else { MO2_PROFILE };
                let applied = graphics::apply(&layout, profile, &settings, &hardware::detect())?;
                if json {
                    return print_json(&applied);
                }
                print_graphics_plan(&applied.plan);
                if applied.closed_mo2 {
                    println!("Closed Mod Organizer 2 first.");
                }
                if let Some(preset) = applied.rebased_preset {
                    println!("Switched SkyrimPrefs.ini to the {preset:?} preset (tweaks, resolution and window kept).");
                }
                if applied.written.is_empty() {
                    println!("{profile}: every file already matched.");
                } else {
                    println!("{profile}: wrote");
                    for file in &applied.written {
                        println!("  MO2/{file}");
                    }
                }
            } else {
                let info = graphics::info(&layout, &settings);
                if json {
                    return print_json(&info);
                }
                match &info.hardware.monitor {
                    Some(m) => println!(
                        "Monitor     {}x{} at {} Hz (up to {} Hz)",
                        m.width, m.height, m.refresh_rate, m.max_refresh_rate
                    ),
                    None => println!("Monitor     unknown"),
                }
                match &info.hardware.gpu {
                    Some(g) => {
                        println!("GPU         {} ({} MB{})", g.name, g.vram_mb, if g.dlss { ", DLSS" } else { "" })
                    }
                    None => println!("GPU         unknown"),
                }
                println!();
                print_graphics_plan(&info.plan);
                println!();
                for p in &info.profiles {
                    let has = |yes: bool| if yes { "yes" } else { "no" };
                    let preset = match p.applied_preset {
                        Some(now) if now != info.plan.preset => {
                            format!("{now:?}, {:?} at the next Play", info.plan.preset)
                        }
                        Some(now) => format!("{now:?}"),
                        None => "none yet".into(),
                    };
                    println!(
                        "{:<10}  Display Tweaks {}, Community Shaders {}, Upscaling {}, preset {preset}",
                        p.profile,
                        has(p.display_tweaks),
                        has(p.community_shaders),
                        has(p.upscaling)
                    );
                }
            }
        }
        Command::Config { action } => match action {
            ConfigAction::Show => print_json(&settings)?,
            ConfigAction::Set { key, value } => {
                let mut s = settings::load();
                settings::apply_key(&mut s, &key, &value)?;
                settings::save(&s)?;
                print_json(&s)?;
            }
        },
        Command::Mcp => sovngarde_core::mcp::serve(cli.workspace)?,
    }
    Ok(())
}

/// A URL source's archive on this PC (MO2's downloads, from `curate get --url`): its size and BLAKE3.
fn url_archive(layout: &Layout, source: &manifest::Source) -> sovngarde_core::Result<Option<ResolvedFile>> {
    let manifest::Source::Url(url) = source else { return Ok(None) };
    let Some(path) = curate::local_url_archive(layout, url) else { return Ok(None) };
    let size = std::fs::metadata(&path).map_err(sovngarde_core::Error::IoPlain)?.len();
    let blake3 = modlist::hash_archive(&path)?;
    eprintln!("  {:<14} {} {} ({}, from MO2's downloads)", "link", url.file_name(), url.version, human_bytes(size));
    Ok(Some(ResolvedFile { version: url.version.clone(), size, category: "URL".into(), blake3: Some(blake3) }))
}

fn describe_source(source: &manifest::Source) -> String {
    match source {
        manifest::Source::Nexus(f) => format!("file {} of mod {}", f.file_id, f.mod_id),
        manifest::Source::Url(u) => format!("the file {}", u.link),
        manifest::Source::Bundled(folder) => format!("files/{folder}"),
    }
}

fn read_choices(path: &Path) -> Result<Vec<sovngarde_core::manifest::FomodChoice>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(sovngarde_core::fomod::read_choices(&text)?)
}

fn print_fomod(preview: &lab::FomodPreview, with_choices: bool) {
    use sovngarde_core::fomod::OptionType;
    let run = &preview.installer;
    println!("{}  ({})", if run.module.is_empty() { "FOMOD installer" } else { &run.module }, preview.archive);
    for step in &run.steps {
        match (&step.shown_when, step.shown) {
            (Some(when), true) => println!("\nStep \"{}\"  (shown: {when})", step.name),
            (Some(when), false) => println!("\nStep \"{}\"  (hidden with these choices; shown when {when})", step.name),
            (None, _) => println!("\nStep \"{}\"", step.name),
        }
        for group in &step.groups {
            let need = match (group.needs_choice, group.answered) {
                (true, false) if step.shown => "  ← needs a choice",
                (false, false) => "  (no choice needed)",
                _ => "",
            };
            println!("  Group \"{}\": {}{need}", group.name, group.kind.rule());
            for option in &group.options {
                let kind = match option.kind {
                    OptionType::Recommended => " (recommended)",
                    OptionType::Required => " (required)",
                    OptionType::NotUsable => " (not usable)",
                    OptionType::CouldBeUsable => " (could be usable)",
                    OptionType::Optional => "",
                };
                let mark = if option.selected { "[x]" } else { "[ ]" };
                println!("    {mark} {}{kind}", option.name);
                if let Some(line) = option.description.lines().find(|l| !l.trim().is_empty()) {
                    let line: String = line.chars().take(110).collect();
                    println!("        {line}");
                }
            }
        }
    }
    if !run.problems.is_empty() {
        println!();
        for problem in &run.problems {
            println!("! {problem}");
        }
    }
    if run.problems.is_empty() {
        println!("\nInstalls {} file(s):", preview.installed.len());
        for file in preview.installed.iter().take(40) {
            println!("  {file}");
        }
        if preview.installed.len() > 40 {
            println!("  … and {} more (--json for all)", preview.installed.len() - 40);
        }
    } else if !with_choices {
        println!(
            "\nWrite a choice for each group that needs one in a TOML file ([[choices]] with step, group and select),\n\
             then run this again with --choices. The same tables go in the mod's file as [[install.choices]]."
        );
    }
}
