//! `modlist lint`: the mechanical part of the list health review ("List health review" in
//! `docs/curation/TESTING.md`). It reads the list's sources and, when there is one, the workspace's lab.
//!
//! Each finding names its check. A decision record's `**Check:**` lines are checks too: one that fails on an
//! accepted record is an error, on a proposed record a warning.

use std::path::Path;

use serde::Serialize;

use crate::curate::{self, Transport};
use crate::manifest::{self, Manifest, Source, Sources};
use crate::workspace::Layout;
use crate::{lab, mo2, plugin, promote, update};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// A fact the review should know.
    Info,
    /// Something to look at before a release.
    Warn,
    /// The list isn't ready to release.
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub level: Severity,
    /// The check that found it: `sources`, `manifest`, `review`, `decisions`...
    pub check: &'static str,
    pub message: String,
    /// The decision record whose `**Check:**` line this is (its file name).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lint {
    /// The list's version in `modlist.toml`, when it could be read.
    pub version: Option<String>,
    /// The checks that ran.
    pub checks: Vec<&'static str>,
    /// Errors first.
    pub findings: Vec<Finding>,
    pub errors: usize,
    pub warnings: usize,
}

impl Lint {
    fn add(&mut self, level: Severity, check: &'static str, message: impl Into<String>) {
        self.findings.push(Finding { level, check, message: message.into(), decision: None });
    }
}

/// The review comments every mod file carries (`docs/curation/MANIFEST.md`, "1. Write the mod file").
const REVIEW_COMMENTS: [&str; 3] = ["Conflicts", "Load order", "Save safety"];

/// Lint the list's sources at `list` (the folder with `modlist.toml`). With `layout`, also the lab of that workspace
/// when it has one. With `nexus`, also ask Nexus about every pinned file.
pub fn lint(list: &Path, layout: Option<&Layout>, nexus: Option<&dyn Transport>) -> Lint {
    let mut lint = Lint { version: None, checks: vec!["sources"], findings: Vec::new(), errors: 0, warnings: 0 };
    match manifest::load_sources(list) {
        Err(e) => lint.add(Severity::Error, "sources", e.to_string()),
        Ok(sources) => {
            lint.version = Some(sources.list.version.clone());
            let manifest = check_manifest(&mut lint, list, &sources);
            check_review(&mut lint, list, &sources);
            check_changelog(&mut lint, list, &sources);
            check_translations(&mut lint, list, &sources);
            check_decisions(&mut lint, list, &sources);
            if let Some(layout) = layout {
                check_plugins(&mut lint, layout, &sources);
                check_lab(&mut lint, layout, list);
                if let Some(manifest) = &manifest {
                    check_lab_pgpatcher(&mut lint, layout, manifest);
                    check_lab_lod(&mut lint, layout, manifest);
                }
            }
            if let (Some(t), Some(manifest)) = (nexus, &manifest) {
                check_nexus(&mut lint, t, manifest);
            }
        }
    }
    lint.findings.sort_by_key(|f| std::cmp::Reverse(f.level));
    lint.errors = lint.findings.iter().filter(|f| f.level == Severity::Error).count();
    lint.warnings = lint.findings.iter().filter(|f| f.level == Severity::Warn).count();
    lint
}

/// `manifest.json` parses, passes its checks and matches the sources. Every downloaded archive has its BLAKE3, and
/// this build of the app can read the list.
fn check_manifest(lint: &mut Lint, list: &Path, sources: &Sources) -> Option<Manifest> {
    lint.checks.extend(["manifest", "checksums", "min-app"]);
    let path = list.join("manifest.json");
    let manifest = match std::fs::read_to_string(&path) {
        Err(e) => {
            lint.add(Severity::Error, "manifest", format!("{}: {e}. Run `sovngarde modlist build`.", path.display()));
            return None;
        }
        Ok(json) => match manifest::parse(&json) {
            Err(e) => {
                lint.add(Severity::Error, "manifest", e.to_string());
                return None;
            }
            Ok(m) => m,
        },
    };
    if let Err(e) = manifest::matches_sources(&manifest, sources) {
        lint.add(Severity::Error, "manifest", e.to_string());
    }
    let unpinned: Vec<&str> = manifest
        .mods
        .iter()
        .filter(|m| !matches!(m.source, Source::Bundled(_)) && m.blake3.is_none())
        .map(|m| m.id.as_str())
        .collect();
    if !unpinned.is_empty() {
        lint.add(
            Severity::Warn,
            "checksums",
            format!(
                "No BLAKE3 for {}: players' installs can't be checked against the lab's archive. Run `sovngarde \
                 modlist build --hash` with the archives on this PC.",
                unpinned.join(", ")
            ),
        );
    }
    let app = env!("CARGO_PKG_VERSION");
    if update::compare_versions(&manifest.min_app_version, app).is_gt() {
        lint.add(
            Severity::Warn,
            "min-app",
            format!(
                "The list needs Sovngarde {} (minAppVersion), newer than this build ({app}). Release that app version \
                 before the list.",
                manifest.min_app_version
            ),
        );
    }
    if let Some(clean) = manifest.clean.as_ref().filter(|c| c.sseedit != crate::constants::SSEEDIT_VERSION) {
        lint.add(
            Severity::Error,
            "clean",
            format!(
                "[clean] was made with SSEEdit {}, but this app runs {}: players' cleaned plugins wouldn't match its \
                 hashes. Run `sovngarde curate clean --write` again.",
                clean.sseedit,
                crate::constants::SSEEDIT_VERSION
            ),
        );
    }
    if let Some(spec) = &manifest.pgpatcher {
        lint.checks.push("pgpatcher");
        if spec.version != crate::constants::PGPATCHER_VERSION {
            lint.add(
                Severity::Error,
                "pgpatcher",
                format!(
                    "[pgpatcher] was tested with PGPatcher {}, but this app runs {}: players would patch with another                      PGPatcher than the lab. Run `sovngarde curate pgpatcher` with this app and set the version it ran.",
                    spec.version,
                    crate::constants::PGPATCHER_VERSION
                ),
            );
        }
    }
    Some(manifest)
}

/// The lab's PGPatcher output (`curate pgpatcher`) was made with the list's patchers, from the lab as it is now: what
/// the owner tested is what players' PCs make.
fn check_lab_pgpatcher(lint: &mut Lint, layout: &Layout, manifest: &Manifest) {
    let Some(spec) = &manifest.pgpatcher else { return };
    if !lab::profile(layout).join("modlist.txt").is_file() {
        return;
    }
    if !crate::pgpatcher::is_current(layout, crate::constants::LAB_PROFILE, &spec.patchers) {
        lint.add(
            Severity::Warn,
            "pgpatcher",
            "The lab's PGPatcher output isn't from the lab as it is now, with the list's patchers: the owner's test              didn't see what players' PCs make. Run `sovngarde curate pgpatcher` and test again.",
        );
    }
}

/// The distant world the owner tested was made from the lab as it is now.
fn check_lab_lod(lint: &mut Lint, layout: &Layout, manifest: &Manifest) {
    if manifest.lod.is_none() || !lab::profile(layout).join("modlist.txt").is_file() {
        return;
    }
    lint.checks.push("lod");
    let stale: Vec<&str> = match crate::lod::curate::check(layout, &[]) {
        Ok(steps) => steps.iter().filter(|(_, s)| *s != crate::lod::State::Current).map(|(s, _)| s.id()).collect(),
        Err(e) => return lint.add(Severity::Warn, "lod", format!("`curate lod --check` couldn't run: {e}")),
    };
    if !stale.is_empty() {
        lint.add(
            Severity::Warn,
            "lod",
            format!(
                "The lab's distant world isn't from the lab as it is now ({}): the owner's test didn't see what \
                 players' PCs make. Run `sovngarde curate lod` and test again.",
                stale.join(", ")
            ),
        );
    }
}

/// Each mod file carries the review's comments.
fn check_review(lint: &mut Lint, list: &Path, sources: &Sources) {
    lint.checks.push("review");
    for (id, _) in &sources.mods {
        let path = list.join("mods").join(format!("{id}.toml"));
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let missing: Vec<&str> = REVIEW_COMMENTS
            .iter()
            .copied()
            .filter(|c| {
                !text.lines().any(|l| l.trim_start().strip_prefix('#').is_some_and(|r| r.trim_start().starts_with(c)))
            })
            .collect();
        if !missing.is_empty() {
            lint.add(
                Severity::Warn,
                "review",
                format!(
                    "mods/{id}.toml has no {} comment: the review's results go in the mod file.",
                    missing.iter().map(|c| format!("`# {c}:`")).collect::<Vec<_>>().join(", ")
                ),
            );
        }
    }
}

/// `CHANGELOG.md` has a section for the list's version, and its heading says what happens to saves.
fn check_changelog(lint: &mut Lint, list: &Path, sources: &Sources) {
    lint.checks.push("changelog");
    let version = &sources.list.version;
    let path = list.join("CHANGELOG.md");
    let Ok(text) = std::fs::read_to_string(&path) else {
        lint.add(Severity::Error, "changelog", format!("{} is missing.", path.display()));
        return;
    };
    let heading = text.lines().find(|l| {
        l.strip_prefix("## ")
            .and_then(|r| r.strip_prefix(version.as_str()))
            .is_some_and(|r| r.is_empty() || r.starts_with([' ', ':']))
    });
    match heading {
        None => lint.add(
            Severity::Error,
            "changelog",
            format!("CHANGELOG.md has no `## {version}` section. Write the version's entry before the release."),
        ),
        Some(h) => {
            let h = h.to_lowercase();
            if !["safe", "new game", "not assessed"].iter().any(|w| h.contains(w)) {
                lint.add(
                    Severity::Warn,
                    "changelog",
                    format!(
                        "The `## {version}` heading doesn't say what happens to saves (\"safe for saves from ...\", \
                         \"new game\" or \"not assessed\")."
                    ),
                );
            }
        }
    }
}

/// The text the app shows for the list has its Portuguese in `src/lib/i18n.ts`: mod lines, section blurbs, option
/// names and choices. Runs only in the repository, where that file is.
fn check_translations(lint: &mut Lint, list: &Path, sources: &Sources) {
    let Some(text) = list.parent().and_then(|root| std::fs::read_to_string(root.join("src/lib/i18n.ts")).ok()) else {
        return;
    };
    lint.checks.push("translations");
    let mut missing = Vec::new();
    let mods = ts_block(&text, "modDescriptionsPt");
    for (id, _) in &sources.mods {
        if !ts_has_key(mods, id) {
            missing.push(format!("mod `{id}` (modDescriptionsPt)"));
        }
    }
    let sections = ts_block(&text, "sectionBlurbsPt");
    for s in sources.list.sections.iter().filter(|s| s.blurb.is_some()) {
        if !ts_has_key(sections, &s.name.to_lowercase()) {
            missing.push(format!("section `{}` (sectionBlurbsPt)", s.name));
        }
    }
    let options = ts_block(&text, "listOptionsPt");
    for o in &sources.list.options {
        match ts_key_body(options, &o.id) {
            None => missing.push(format!("option `{}` (listOptionsPt)", o.id)),
            Some(body) => {
                for c in o.choices.iter().filter(|c| !ts_has_key(body, &c.id)) {
                    missing.push(format!("choice `{}.{}` (listOptionsPt)", o.id, c.id));
                }
            }
        }
    }
    if !missing.is_empty() {
        lint.add(
            Severity::Warn,
            "translations",
            format!("No Portuguese in src/lib/i18n.ts for: {}.", missing.join(", ")),
        );
    }
}

/// The text of `const <name> ... = { ... };` in a TypeScript file, or "" when it isn't there.
fn ts_block<'a>(text: &'a str, name: &str) -> &'a str {
    let Some(start) = text.find(&format!("const {name}")) else { return "" };
    let rest = &text[start..];
    rest.find("\n};").map_or(rest, |end| &rest[..end])
}

/// A key in an object literal: `id:`, `"id":` or `'id':`, after `{`, `,` or a space.
fn ts_has_key(block: &str, key: &str) -> bool {
    [format!("\"{key}\""), format!("'{key}'"), key.to_string()].iter().any(|k| {
        block.match_indices(k.as_str()).any(|(at, _)| {
            let before = block[..at].chars().next_back();
            let after = block[at + k.len()..].trim_start();
            before.is_none_or(|c| c == '{' || c == ',' || c.is_whitespace()) && after.starts_with(':')
        })
    })
}

fn ts_key_line(block: &str, key: &str) -> Option<usize> {
    let mut offset = 0;
    for line in block.split_inclusive('\n') {
        let t = line.trim_start();
        let found =
            [format!("\"{key}\":"), format!("{key}:"), format!("'{key}':")].iter().any(|k| t.starts_with(k.as_str()));
        if found {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

/// The text from a key's line to the next line at the same indentation (its nested object).
fn ts_key_body<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let start = ts_key_line(block, key)?;
    let rest = &block[start..];
    let indent = rest.len() - rest.trim_start().len();
    let mut end = 0;
    for (i, line) in rest.split_inclusive('\n').enumerate() {
        if i > 0 && line.len() - line.trim_start().len() <= indent && !line.trim().is_empty() {
            break;
        }
        end += line.len();
    }
    Some(&rest[..end])
}

// --- Decision records --------------------------------------------------------------------

/// A decision record's `- **Status:**`.
fn status_of(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let rest = l.trim_start().trim_start_matches(['-', '*', ' ']).strip_prefix("Status:**")?;
        Some(rest.trim().to_lowercase())
    })
}

/// Read the decision records in `decisions/`: every `**Check:**` line runs. A proposed record is a reminder.
fn check_decisions(lint: &mut Lint, list: &Path, sources: &Sources) {
    let dir = list.join("decisions");
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    lint.checks.push("decisions");
    let index = std::fs::read_to_string(dir.join("README.md")).unwrap_or_default();
    let mut files: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md") && n != "README.md" && !n.starts_with("0000-"))
        .collect();
    files.sort();
    for file in files {
        let Ok(text) = std::fs::read_to_string(dir.join(&file)) else { continue };
        let status = status_of(&text).unwrap_or_default();
        let mut add = |level: Severity, message: String| {
            lint.findings.push(Finding { level, check: "decisions", message, decision: Some(file.clone()) });
        };
        if !index.contains(&format!("({file})")) {
            add(Severity::Warn, format!("{file} isn't in decisions/README.md's table of records."));
        }
        let level = if status.starts_with("accepted") {
            Severity::Error
        } else if status.starts_with("proposed") {
            add(Severity::Info, format!("{file} is proposed: it waits for the owner's answer."));
            Severity::Warn
        } else if status.is_empty() {
            add(Severity::Warn, format!("{file} has no `- **Status:**` line."));
            continue;
        } else {
            continue; // Rejected or superseded: nothing to enforce.
        };
        for check in checks_in(&text) {
            if let Err(why) = run_check(&check, sources) {
                let level = if why.starts_with("can't read") { Severity::Error } else { level };
                add(level, format!("{file} ({status}): `{check}` fails: {why}"));
            }
        }
    }
}

/// The code span after each `**Check:**` in a record.
fn checks_in(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let rest = &l[l.find("**Check:**")? + "**Check:**".len()..];
            let start = rest.find('`')? + 1;
            let end = rest[start..].find('`')? + start;
            Some(rest[start..end].trim().to_string())
        })
        .collect()
}

/// Words, with "double quotes" around one that has spaces.
fn words(check: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = check.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            out.push(chars.by_ref().take_while(|&c| c != '"').collect());
        } else {
            let mut word = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                word.push(c);
                chars.next();
            }
            out.push(word);
        }
    }
    out
}

/// One decision check against the sources. The forms:
///
/// - `mod <id>`: the list has the mod. `no-mod <id>`: it doesn't.
/// - `pin <id> <file id>`: the mod pins that Nexus file.
/// - `section <id> "<section>"`: the mod is in that section.
/// - `plugin "<name>"`: the load order has the plugin.
/// - `loads-before "<plugin>" "<plugin>"`: both are in the load order, the first one earlier.
pub fn run_check(check: &str, sources: &Sources) -> Result<(), String> {
    let w = words(check);
    let has = |id: &str| sources.mods.iter().find(|(i, _)| i == id).map(|(_, m)| m);
    let position = |p: &str| sources.list.plugins.iter().position(|x| x.eq_ignore_ascii_case(p));
    match w.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["mod", id] => has(id).map(|_| ()).ok_or_else(|| format!("the list has no mod `{id}`")),
        ["no-mod", id] => match has(id) {
            Some(_) => Err(format!("the list has the mod `{id}`")),
            None => Ok(()),
        },
        ["pin", id, file] => {
            let file: u64 = file.parse().map_err(|_| format!("can't read `{check}`: {file} isn't a file id"))?;
            let m = has(id).ok_or_else(|| format!("the list has no mod `{id}`"))?;
            match m.source.nexus() {
                Some(f) if f.file_id == file => Ok(()),
                Some(f) => Err(format!("`{id}` pins file {} of mod {}", f.file_id, f.mod_id)),
                None => Err(format!("`{id}` isn't a Nexus file")),
            }
        }
        ["section", id, section] => {
            let found = sources.list.sections.iter().find(|s| s.mods.iter().any(|m| m == id));
            match found {
                Some(s) if s.name.eq_ignore_ascii_case(section) => Ok(()),
                Some(s) => Err(format!("`{id}` is in the section {}", s.name)),
                None => Err(format!("`{id}` is in no section")),
            }
        }
        ["plugin", name] => position(name).map(|_| ()).ok_or_else(|| format!("{name} isn't in the load order")),
        ["loads-before", a, b] => match (position(a), position(b)) {
            (Some(x), Some(y)) if x < y => Ok(()),
            (Some(_), Some(_)) => Err(format!("{a} loads after {b}")),
            (None, _) => Err(format!("{a} isn't in the load order")),
            (_, None) => Err(format!("{b} isn't in the load order")),
        },
        _ => Err(format!(
            "can't read `{check}`. The forms: mod, no-mod, pin, section, plugin, loads-before (modlist/decisions/README.md)"
        )),
    }
}

// --- The workspace -----------------------------------------------------------------------

/// The plugin budget: the list's plugins, full and light, from the headers of the installed list or the lab.
fn check_plugins(lint: &mut Lint, layout: &Layout, sources: &Sources) {
    lint.checks.push("plugins");
    let folders: Vec<&str> = sources.mods.iter().map(|(_, m)| m.name.as_str()).collect();
    let (mut full, mut light, mut unknown) = (0, 0, 0);
    for p in &sources.list.plugins {
        let header = folders
            .iter()
            .map(|f| layout.mo2_mods().join(f).join(p))
            .find(|path| path.is_file())
            .and_then(|path| plugin::read_header(&path).ok());
        match header {
            Some(h) if h.light => light += 1,
            Some(_) => full += 1,
            None => unknown += 1,
        }
    }
    let total = sources.list.plugins.len();
    let mut message = format!("{total} plugins in the list's load order: {full} full, {light} light.");
    if unknown > 0 {
        message = format!(
            "{total} plugins in the list's load order: {full} full, {light} light, {unknown} not on this PC (install \
             the list or the lab to read them)."
        );
    }
    lint.add(Severity::Info, "plugins", message);
}

/// The lab's health: Overwrite empty, `Default` selected in MO2, trial mods named, `curate order` agreeing with
/// `modlist.toml`, and no water seams ([`crate::reverts`]). Runs when the workspace has a `Curation` profile.
fn check_lab(lint: &mut Lint, layout: &Layout, list: &Path) {
    let lab_profile = lab::profile(layout);
    if !lab_profile.join("modlist.txt").is_file() {
        return;
    }
    lint.checks.push("lab");
    let overwrite = layout.mo2().join("overwrite");
    let left: Vec<String> = walkdir::WalkDir::new(&overwrite)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| Some(e.path().strip_prefix(&overwrite).ok()?.to_string_lossy().replace('\\', "/")))
        .collect();
    if !left.is_empty() {
        let shown: Vec<&str> = left.iter().take(5).map(String::as_str).collect();
        lint.add(
            Severity::Warn,
            "lab",
            format!(
                "MO2's Overwrite has {} file(s) ({}{}): a mod or tool wrote outside its folder. Move them into a mod \
                 or delete them.",
                left.len(),
                shown.join(", "),
                if left.len() > 5 { ", ..." } else { "" }
            ),
        );
    }
    if let Some(selected) = mo2::selected_profile(layout).filter(|p| p != crate::constants::MO2_PROFILE) {
        lint.add(
            Severity::Warn,
            "lab",
            format!("MO2 opens the {selected} profile. Select Default again (`curate install` and Play on Curation pick it)."),
        );
    }
    if let Some(candidate) = lab::candidate(layout).filter(|c| !c.trial.is_empty()) {
        lint.add(
            Severity::Info,
            "lab",
            format!(
                "Trial mods in the lab: {}. Promote them or remove them before the release.",
                candidate.trial.join(", ")
            ),
        );
    }
    match promote::order(layout, list, false) {
        Err(e) => lint.add(Severity::Warn, "lab", format!("`curate order` couldn't run: {e}")),
        Ok(order) if !order.same => {
            let mut parts = Vec::new();
            for (what, names) in
                [("in the lab only", &order.added), ("in the list only", &order.removed), ("moved", &order.moved)]
            {
                if !names.is_empty() {
                    parts.push(format!("{what}: {}", names.join(", ")));
                }
            }
            lint.add(
                Severity::Warn,
                "lab",
                format!(
                    "The lab's load order isn't modlist.toml's ({}). Run `curate order`, then `curate order --write` \
                     if the lab is right.",
                    parts.join("; ")
                ),
            );
        }
        Ok(_) => {}
    }
    match crate::reverts::check(layout, crate::constants::LAB_PROFILE) {
        Err(e) => lint.add(Severity::Warn, "lab", format!("`curate reverts` couldn't run: {e}")),
        Ok(got) if !got.seams.is_empty() => {
            let places: Vec<String> = got
                .seams
                .iter()
                .map(|s| format!("{} {},{} and {},{}", s.world, s.cells[0].x, s.cells[0].y, s.cells[1].x, s.cells[1].y))
                .collect();
            lint.add(
                Severity::Warn,
                "lab",
                format!(
                    "Two water types meet in a straight line in {} place(s): {}. See `curate reverts`.",
                    places.len(),
                    places.join("; ")
                ),
            );
        }
        Ok(_) => {}
    }
}

/// Every pinned Nexus file is still on Nexus, and not archived or an old version.
fn check_nexus(lint: &mut Lint, t: &dyn Transport, manifest: &Manifest) {
    lint.checks.push("nexus");
    for m in &manifest.mods {
        let Some(pin) = m.nexus() else { continue };
        let files = match curate::files(t, pin.mod_id) {
            Ok(files) => files,
            Err(e) => {
                lint.add(Severity::Error, "nexus", format!("{}: {e}", m.id));
                continue;
            }
        };
        match files.iter().find(|f| f.file_id == pin.file_id) {
            None => lint.add(
                Severity::Error,
                "nexus",
                format!(
                    "{}: Nexus no longer lists file {} of mod {}. Re-pin it (\"Constraints\" in docs/MODLIST.md).",
                    m.id, pin.file_id, pin.mod_id
                ),
            ),
            Some(f) if matches!(f.category.as_str(), "ARCHIVED" | "OLD_VERSION" | "REMOVED") => lint.add(
                Severity::Warn,
                "nexus",
                format!(
                    "{}: file {} is {} on Nexus: the author can remove it. Keep its archive safe, and re-pin if it goes.",
                    m.id, pin.file_id, f.category
                ),
            ),
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
