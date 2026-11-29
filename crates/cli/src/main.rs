//! `sovngarde` — command line and MCP server for Sovngarde.
//!
//! Every command that prints data supports `--json` so scripts and AI agents can
//! consume it. `sovngarde mcp` starts a Model Context Protocol server on stdio.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use sovngarde_core::events::{LogLevel, PipelineEvent, Reporter, StepContext, StepId};
use sovngarde_core::pipeline::{self, RunOptions};
use sovngarde_core::settings::{self, Settings};
use sovngarde_core::workspace::Layout;
use sovngarde_core::{context, launch, mo2, snapshot, status, tweaks};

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
        /// Steps to run: detect, stock-copy, downgrade, seal, mod-organizer, skse, ini, finalize.
        steps: Vec<String>,
        /// Start from this step and run every step after it.
        #[arg(long)]
        from: Option<String>,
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
    /// Launch Skyrim through MO2 + SKSE.
    Play,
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
    /// display-height, window-mode, allow-adult-content, language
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
                println!();
                for step in &report.steps {
                    println!("  {:<28} {:?}", step.title, step.status);
                }
                println!("\nReady to play: {}", if report.ready { "yes" } else { "no" });
            }
        }
        Command::Setup { steps, from } => {
            let steps = parse_steps(&steps, &from)?;
            pipeline::run_steps(
                &steps,
                &settings,
                &RunOptions::default(),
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
                    let states = tweaks::states(&layout)?;
                    if json {
                        return print_json(&states);
                    }
                    states
                }
                TweaksAction::Enable { ids } => tweaks::apply(&layout, settings.graphics_preset, &ids, &[])?,
                TweaksAction::Disable { ids } => tweaks::apply(&layout, settings.graphics_preset, &[], &ids)?,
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
        Command::Mods { json } => {
            let mods = mo2::read_modlist(&layout);
            if json {
                return print_json(&mods);
            }
            for m in mods {
                println!("[{}] {}", if m.enabled { "x" } else { " " }, m.name);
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
        Command::Play => {
            launch::play(&layout)?;
            println!("Launching Skyrim through Mod Organizer 2…");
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
