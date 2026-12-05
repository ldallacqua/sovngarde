//! SSEEdit (xEdit) for the curation lab, and for cleaning Bethesda's plugins on the player's PC
//! ([`crate::clean`]). It never goes in a profile or the list. The process: docs/curation/CONFLICTS.md.
//!
//! | Function | What it does |
//! |---|---|
//! | [`plan`] | The pinned release, its size, and whether it's installed. |
//! | [`install`] | Downloads the official release from GitHub into `Tools\SSEEdit`, checks its size and BLAKE3, and unpacks it. |
//! | [`records`] | Runs SSEEdit without a click on `Curation`, and reports each record where a plugin's change loses to a later plugin. |
//! | [`open`] | Starts SSEEdit with its window on `Curation`, for a look by hand. |
//!
//! SSEEdit reads one Data folder, not MO2's virtual one. So [`records`] and [`open`] first build
//! `.sovngarde\sseedit\Data`: hard links to the plugins and BSAs the game sees with `Curation`
//! (the Stock Game's, then each enabled mod's by priority, then Overwrite's). A hard link is the
//! same file under a second name: it takes no space, and nothing is copied. SSEEdit saves nothing
//! unless asked; saving in [`open`]'s window would change the mod's own file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::conflicts::{self, Focus};
use crate::constants::{SSEEDIT_BLAKE3, SSEEDIT_DIR, SSEEDIT_EXE, SSEEDIT_SIZE, SSEEDIT_URL, SSEEDIT_VERSION};
use crate::curate::{Flag, info_flag, warn_flag};
use crate::error::IoContext;
use crate::events::StepContext;
use crate::ini::IniDocument;
use crate::workspace::Layout;
use crate::{Error, Result, archive, download, lab, launch, modlist, plugin};

/// Loading the whole list and comparing takes seconds to minutes; past this, SSEEdit is stuck.
const TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Loading takes a minute or two. Past this with no sign of the script, a fatal error holds it.
const START_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// After the report, how long SSEEdit gets to close its window before it's stopped.
const CLOSE_WAIT: Duration = Duration::from_secs(20);
/// Written next to the program: the version [`install`] unpacked.
const VERSION_FILE: &str = "sovngarde-version.txt";
const SCRIPT: &str = "sovngarde-records.pas";
/// Fields whose loss breaks something rather than looks different. Prefixes of SSEEdit's names.
const SENSITIVE: [(&str, &str); 9] = [
    ("VMAD", "scripts on the record"),
    ("KWDA", "keywords"),
    ("Leveled List Entries", "leveled list entries"),
    ("Factions", "factions"),
    ("Perks", "perks"),
    ("Actor Effects", "spells"),
    ("Items", "inventory"),
    ("NVNM", "navmesh"),
    ("Packages", "AI packages"),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub version: String,
    pub url: String,
    /// Bytes: what the owner says yes to.
    pub size: u64,
    pub folder: PathBuf,
    pub installed: bool,
}

/// The pinned SSEEdit, and whether this workspace has it.
pub fn plan(layout: &Layout) -> Plan {
    let folder = layout.tools().join(SSEEDIT_DIR);
    let installed = folder.join(SSEEDIT_EXE).is_file()
        && std::fs::read_to_string(folder.join(VERSION_FILE)).is_ok_and(|v| v.trim() == SSEEDIT_VERSION);
    Plan { version: SSEEDIT_VERSION.into(), url: SSEEDIT_URL.into(), size: SSEEDIT_SIZE, folder, installed }
}

/// Download and unpack the pinned SSEEdit into `Tools\SSEEdit`. `confirmed_size` is the size in
/// bytes the owner said yes to: it must be the pinned one.
pub fn install(ctx: &StepContext, layout: &Layout, confirmed_size: u64) -> Result<Plan> {
    let plan = plan(layout);
    if plan.installed {
        ctx.success(format!("SSEEdit {SSEEDIT_VERSION} is already installed"));
        return Ok(plan);
    }
    if confirmed_size != SSEEDIT_SIZE {
        return Err(Error::Precondition(format!(
            "SSEEdit {SSEEDIT_VERSION} is {SSEEDIT_SIZE} bytes, not {confirmed_size}. Ask the owner about this size."
        )));
    }
    let tools = layout.tools();
    let archive_path = tools.join(format!("xEdit.{SSEEDIT_VERSION}.7z"));
    download::download_file(ctx, SSEEDIT_URL, &archive_path, Some(SSEEDIT_SIZE))?;
    let hash = modlist::hash_file(&archive_path)?;
    if hash != SSEEDIT_BLAKE3 {
        std::fs::remove_file(&archive_path).at(&archive_path)?;
        return Err(Error::Other(format!(
            "The SSEEdit download isn't the pinned file (BLAKE3 {hash}). It was deleted. Check SSEEDIT_URL in constants.rs."
        )));
    }
    let staging = tools.join(format!("{SSEEDIT_DIR}.new"));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    ctx.progress(None, "Unpacking SSEEdit");
    archive::extract(&archive_path, &staging)?;
    let found = archive::find_dir_containing(&staging, SSEEDIT_EXE)
        .ok_or_else(|| Error::Other(format!("The SSEEdit archive has no {SSEEDIT_EXE}.")))?;
    if plan.folder.exists() {
        std::fs::remove_dir_all(&plan.folder).at(&plan.folder)?;
    }
    std::fs::rename(&found, &plan.folder).at(&plan.folder)?;
    if staging.exists() {
        std::fs::remove_dir_all(&staging).at(&staging)?;
    }
    let marker = plan.folder.join(VERSION_FILE);
    std::fs::write(&marker, SSEEDIT_VERSION).at(&marker)?;
    std::fs::remove_file(&archive_path).at(&archive_path)?;
    ctx.success(format!("SSEEdit {SSEEDIT_VERSION} installed in {}", plan.folder.display()));
    Ok(self::plan(layout))
}

fn exe(layout: &Layout) -> Result<PathBuf> {
    let plan = plan(layout);
    if !plan.installed {
        return Err(Error::Precondition(format!(
            "SSEEdit {SSEEDIT_VERSION} isn't installed. `sovngarde curate sseedit` shows the download ({SSEEDIT_SIZE} \
             bytes, from GitHub); with the owner's yes, add --yes."
        )));
    }
    Ok(plan.folder.join(SSEEDIT_EXE))
}

// --- The Data folder SSEEdit reads ---------------------------------------------------------

struct View {
    root: PathBuf,
    profile: PathBuf,
}

/// Build `.sovngarde\sseedit`: `Data` (hard links), `plugins.txt` (every active plugin, in
/// order), `Skyrim.ccc`, and empty folders for SSEEdit's cache, backups and temporary files.
fn build_view(layout: &Layout) -> Result<View> {
    if !launch::processes_of(&plan(layout).folder.join(SSEEDIT_EXE)).is_empty() {
        // It holds the files of the view open.
        return Err(Error::Precondition("SSEEdit is open. Close it first.".into()));
    }
    let profile = lab::profile(layout);
    let root = layout.internal().join("sseedit");
    let data = root.join("Data");
    if data.exists() {
        // Hard links only: removing one leaves the file it points to.
        std::fs::remove_dir_all(&data).at(&data)?;
    }
    for dir in [data.clone(), root.join("cache"), root.join("backups"), root.join("temp"), root.join("scripts")] {
        std::fs::create_dir_all(&dir).at(&dir)?;
    }
    for source in conflicts::sources(layout, &profile) {
        for (from, to) in game_files(&source.dir, &data) {
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).at(parent)?;
            }
            if to.exists() {
                // A copy with a higher priority replaces it.
                std::fs::remove_file(&to).at(&to)?;
            }
            std::fs::hard_link(&from, &to).map_err(|e| {
                Error::Other(format!(
                    "Couldn't link {} into SSEEdit's Data folder ({e}). The workspace must be on one NTFS drive.",
                    from.display()
                ))
            })?;
        }
    }
    let ccc = layout.stock_game().join("Skyrim.ccc");
    if ccc.is_file() {
        let to = root.join("Skyrim.ccc");
        std::fs::copy(&ccc, &to).at(&to)?;
    }
    let lines: Vec<String> = conflicts::load_order(layout, &profile).iter().map(|p| format!("*{p}")).collect();
    let path = root.join("plugins.txt");
    std::fs::write(&path, lines.join("\r\n") + "\r\n").at(&path)?;
    Ok(View { root, profile })
}

/// The files of `dir` SSEEdit reads: its plugins and BSAs, and loose string tables.
fn game_files(dir: &Path, data: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_file()
            && (plugin::is_plugin(&path) || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsa")))
        {
            out.push((path, data.join(name)));
        } else if path.is_dir() && name.to_string_lossy().eq_ignore_ascii_case("strings") {
            for file in std::fs::read_dir(&path).into_iter().flatten().flatten().filter(|e| e.path().is_file()) {
                out.push((file.path(), data.join("Strings").join(file.file_name())));
            }
        }
    }
    out
}

/// SSEEdit's arguments for the view. Folders end in a backslash and paths sit in quotes, the way
/// its command line reads them.
fn arguments(view: &View) -> Vec<String> {
    let dir = |p: &Path| format!("\"{}\\\"", p.display());
    let file = |p: &Path| format!("\"{}\"", p.display());
    let mut args = vec![
        "-SSE".into(),
        format!("-D:{}", dir(&view.root.join("Data"))),
        format!("-P:{}", file(&view.root.join("plugins.txt"))),
    ];
    // The profile's own Skyrim.ini (`-I:` takes the file, not its folder). Without one, SSEEdit
    // reads the one in Documents\My Games.
    let ini = view.profile.join("Skyrim.ini");
    if ini.is_file() {
        args.push(format!("-I:{}", file(&ini)));
    }
    args.extend([
        format!("-C:{}", dir(&view.root.join("cache"))),
        format!("-B:{}", dir(&view.root.join("backups"))),
        format!("-T:{}", dir(&view.root.join("temp"))),
        format!("-S:{}", dir(&view.root.join("scripts"))),
        format!("-R:{}", file(&view.root.join("sseedit.log"))),
    ]);
    args
}

pub(crate) fn command(exe: &Path, args: &[String]) -> Command {
    let mut command = Command::new(exe);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    // Our standard handles stay ours: an MCP server talks over its stdin and stdout, and a CLI's
    // pipe would stay open until SSEEdit quits.
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        win::keep_std_handles();
        // SSEEdit reads its command line itself: pass the quotes as they are.
        for arg in args {
            command.raw_arg(arg);
        }
    }
    #[cfg(not(windows))]
    command.args(args);
    command
}

/// SSEEdit's settings that keep its windows from waiting on a click, written before it starts:
/// - `[Init] First64Start=0`: on its first start the 64-bit build asks whether to go on rather
///   than use the 32-bit one. The 64-bit build is the one a whole list needs (the 32-bit one runs
///   out of memory).
/// - `[Options] ShowTip=0`: no "Tip" window in front at each start.
pub(crate) const QUIET_SETTINGS: [(&str, &str, &str); 2] = [("Init", "First64Start", "0"), ("Options", "ShowTip", "0")];

/// [`QUIET_SETTINGS`] in the view's settings file (its name follows `plugins.txt`). Everything
/// else in the file is SSEEdit's.
fn quiet_settings(view: &View) -> Result<()> {
    let path = view.root.join("plugins.sseviewsettings");
    let text = std::fs::read(&path).map(|raw| decode(&raw)).unwrap_or_default();
    let mut doc = IniDocument::parse(&text);
    for (section, key, value) in QUIET_SETTINGS {
        doc.set(section, key, value);
    }
    let quiet = doc.to_string();
    if quiet == text {
        return Ok(());
    }
    std::fs::write(&path, quiet).at(&path)
}

/// Start SSEEdit with its window on `Curation`, every active plugin loaded. Saving there would
/// change the mod's own file: look, don't save.
pub fn open(layout: &Layout) -> Result<PathBuf> {
    let exe = exe(layout)?;
    let view = build_view(layout)?;
    quiet_settings(&view)?;
    // In its normal mode SSEEdit honours `-autoload`: no plugin dialog.
    let mut args = arguments(&view);
    args.insert(1, "-autoload".into());
    let mut detached = command(&exe, &args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Outlive `tauri dev`'s job object, like MO2 (see launch::spawn_detached).
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        detached.creation_flags(CREATE_BREAKAWAY_FROM_JOB);
    }
    match detached.spawn() {
        Ok(_) => Ok(view.root),
        Err(_) => {
            command(&exe, &args).spawn().map_err(|e| Error::Other(format!("SSEEdit didn't start: {e}")))?;
            Ok(view.root)
        }
    }
}

// --- Records -------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordReport {
    /// The mods checked.
    pub mods: Vec<String>,
    /// Their plugins: every record one of them has was compared.
    pub plugins: Vec<String>,
    /// Records two or more plugins change, among those.
    pub compared: usize,
    /// Records where a plugin's change loses to a later plugin (SSEEdit's red), in load order.
    pub records: Vec<RecordConflict>,
    /// Per losing plugin and winner: how many records, and which fields.
    pub losses: Vec<Loss>,
    pub seconds: u64,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordConflict {
    /// `CELL`, `NPC_`, `REFR`, …
    pub signature: String,
    /// The plugin that made the record, and its object id there: `Skyrim.esm:01A26F`.
    pub form: String,
    pub editor_id: String,
    /// SSEEdit's path to the winning version: plugin, group, cell, …
    pub path: String,
    /// SSEEdit's pink: the data that differs matters to the game.
    pub critical: bool,
    /// Every version, in load order: the last one is what the game uses.
    pub versions: Vec<Version>,
    /// The plugins whose change loses, and the fields where theirs differs from the winner's.
    pub lost: Vec<Lost>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub plugin: String,
    /// SSEEdit's verdict on this version: `master`, `loses`, `wins`, `wins-as-master` (the winner
    /// is the same as the master: it undoes the others), `override`, `same-as-master`, …
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    pub plugin: String,
    /// SSEEdit's field names, like `XCLL - Lighting` or `KWDA - Keywords`. Empty: SSEEdit marks
    /// the record but no single field differs (an array lines up differently, say): look in SSEEdit.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    pub plugin: String,
    pub winner: String,
    pub records: usize,
    pub critical: usize,
    /// Fields by how many records lose them.
    pub fields: BTreeMap<String, usize>,
}

/// Compare, with SSEEdit, every record the plugins of the `focus` mods take part in, and report
/// where a plugin's change loses to a later one. SSEEdit opens a window and loads `Curation`'s
/// whole load order; Sovngarde presses OK in its plugin dialog, waits for the script and closes
/// the window. About 15 seconds, and nobody clicks.
pub fn records(ctx: &StepContext, layout: &Layout, focus: &Focus) -> Result<RecordReport> {
    let exe = exe(layout)?;
    let (mods, plugins) = conflicts::focus_plugins(layout, focus)?;
    if plugins.is_empty() {
        return Err(Error::Precondition(
            "The mods checked have no active plugin, so there's no record to compare. Their files: `curate conflicts`."
                .into(),
        ));
    }
    let view = build_view(layout)?;
    quiet_settings(&view)?;
    let out = view.root.join("records.tsv");
    let marker = started_marker(&out);
    for old in [&out, &marker] {
        if old.exists() {
            std::fs::remove_file(old).at(old)?;
        }
    }
    let script = view.root.join("scripts").join(SCRIPT);
    std::fs::write(&script, script_text(&plugins, &out)).at(&script)?;
    // A `.pas` script puts SSEEdit in its script mode. That mode ignores `-autoload` and
    // `-autoexit`: it shows the plugin dialog (the active plugins ticked) and stays open after the
    // script. So Sovngarde presses OK and closes the window itself. `-nobuildrefs` skips the
    // "referenced by" index, which the script doesn't use: loading takes seconds, not minutes.
    let mut args = arguments(&view);
    args.push("-nobuildrefs".into());
    args.push(format!("-script:\"{}\"", script.display()));

    let loaded = std::fs::read_to_string(view.root.join("plugins.txt")).map(|t| t.lines().count()).unwrap_or(0);
    ctx.info(format!("SSEEdit compares the records of {} ({loaded} plugins loaded)", plugins.join(", ")));
    let started = Instant::now();
    let mut child = command(&exe, &args).spawn().map_err(|e| Error::Other(format!("SSEEdit didn't start: {e}")))?;
    let (mut pressed, mut closing) = (false, None::<Instant>);
    loop {
        if child.try_wait().map_err(|e| Error::Other(format!("Lost track of SSEEdit: {e}")))?.is_some() {
            break;
        }
        if !pressed && !marker.exists() {
            pressed = win::press_ok(child.id());
        }
        if closing.is_none() && finished(&out) {
            win::close(child.id());
            closing = Some(Instant::now());
        }
        if closing.is_some_and(|since| since.elapsed() > CLOSE_WAIT) {
            // The report is written; nothing else is at stake.
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        let elapsed = started.elapsed();
        let stop = ctx.check_cancelled().err().or_else(|| {
            if elapsed > START_TIMEOUT && !marker.exists() {
                // SSEEdit shows a fatal error in its window and waits there.
                Some(Error::Other(format!(
                    "SSEEdit didn't load the plugins in {} minutes. It may show an error in its window: \
                     `sovngarde curate sseedit --open` opens it the same way.",
                    START_TIMEOUT.as_secs() / 60
                )))
            } else {
                (elapsed > TIMEOUT).then(|| {
                    Error::Other(format!(
                        "SSEEdit didn't finish in {} minutes: it may wait on a dialog. Its log: {}",
                        TIMEOUT.as_secs() / 60,
                        view.root.join("sseedit.log").display()
                    ))
                })
            }
        });
        if let Some(e) = stop {
            let _ = child.kill();
            return Err(e);
        }
        let doing = match (closing.is_some(), marker.exists()) {
            (true, _) => "closing",
            (false, true) => "comparing records",
            (false, false) => "loading the plugins",
        };
        ctx.progress(None, format!("SSEEdit is {doing} ({} s)", elapsed.as_secs()));
        std::thread::sleep(Duration::from_millis(500));
    }
    let seconds = started.elapsed().as_secs();
    let raw = std::fs::read(&out).map_err(|_| {
        Error::Other(format!(
            "SSEEdit closed without a report. The end of its log ({}):\n{}",
            view.root.join("sseedit.log").display(),
            log_tail(&view.root.join("sseedit.log"))
        ))
    })?;
    let (records, compared, found) = parse(&decode(&raw))?;
    let missing: Vec<&String> = plugins.iter().filter(|p| !found.iter().any(|f| f.eq_ignore_ascii_case(p))).collect();
    if !missing.is_empty() {
        return Err(Error::Other(format!(
            "SSEEdit didn't load {}. Its log: {}",
            missing.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", "),
            view.root.join("sseedit.log").display()
        )));
    }
    ctx.success(format!("SSEEdit compared {compared} records in {seconds} s: {} lose a change", records.len()));
    let losses = losses(&records);
    let flags = flags(&records, &losses, &plugins);
    Ok(RecordReport { mods, plugins, compared, records, losses, seconds, flags })
}

/// The script SSEEdit runs: for each record a checked plugin has, when two or more plugins change
/// it and SSEEdit marks it red or pink, every version's verdict and, for each losing version, the
/// fields it changed that the winner doesn't keep.
fn script_text(plugins: &[String], out: &Path) -> String {
    let targets: String =
        plugins.iter().map(|p| format!("  Targets.Add('{}');\n", p.to_lowercase().replace('\'', "''"))).collect();
    let quote = |p: &Path| p.display().to_string().replace('\'', "''");
    SCRIPT_TEMPLATE
        .replace("{TARGETS}", &targets)
        .replace("{START}", &quote(&started_marker(out)))
        .replace("{OUT}", &quote(out))
}

/// The file the script writes once SSEEdit has loaded the plugins and runs it.
fn started_marker(out: &Path) -> PathBuf {
    out.with_extension("start")
}

const SCRIPT_TEMPLATE: &str = r#"unit SovngardeRecords;
{ Written by Sovngarde for `curate records` (crates/core/src/sseedit.rs). Read-only: it changes no record.
  Our own names start with Sov: xEdit's built-ins (Check, ...) win over a script's function of the same name. }

var
  Targets, Done, Lines: TStringList;
  Compared: integer;

function SovClean(s: string): string;
begin
  Result := StringReplace(s, #9, ' ', [rfReplaceAll]);
  Result := StringReplace(Result, #13, ' ', [rfReplaceAll]);
  Result := StringReplace(Result, #10, ' ', [rfReplaceAll]);
end;

function SovState(c: integer): string;
begin
  if c = ctConflictLoses then Result := 'loses'
  else if c = ctConflictWins then Result := 'wins'
  else if c = ctIdenticalToMasterWinsConflict then Result := 'wins-as-master'
  else if c = ctMaster then Result := 'master'
  else if c = ctIdenticalToMaster then Result := 'same-as-master'
  else if c = ctOverride then Result := 'override'
  else if c = ctConflictBenign then Result := 'benign'
  else Result := 'other';
end;

function SovDiffers(a, b: IInterface; injected: boolean): boolean;
begin
  if not Assigned(a) and not Assigned(b) then
    Result := False
  else if not Assigned(a) or not Assigned(b) then
    Result := True
  else
    Result := ConflictAllForElements(a, b, False, injected) >= caOverride;
end;

procedure SovCompare(m: IInterface);
var
  i, j, n, c: integer;
  w, v, fm, fv, fw: IInterface;
  fields: TStringList;
  versions, status: string;
  injected: boolean;
begin
  n := OverrideCount(m);
  Inc(Compared);
  c := ConflictAllForMainRecord(m);
  if c < caConflict then Exit;
  if c = caConflictCritical then status := 'critical' else status := 'conflict';
  w := WinningOverride(m);
  injected := IsInjected(m);
  versions := GetFileName(GetFile(m)) + '=' + SovState(ConflictThisForMainRecord(m));
  for j := 0 to Pred(n) do begin
    v := OverrideByIndex(m, j);
    versions := versions + '|' + GetFileName(GetFile(v)) + '=' + SovState(ConflictThisForMainRecord(v));
  end;
  Lines.Add('R' + #9 + Signature(m) + #9 + GetFileName(GetFile(m)) + #9 + IntToHex(FormID(m) and $FFFFFF, 6) + #9
    + SovClean(EditorID(m)) + #9 + status + #9 + versions + #9 + SovClean(FullPath(w)));
  fields := TStringList.Create;
  fields.Sorted := True;
  fields.Duplicates := dupIgnore;
  for i := 0 to Pred(ElementCount(m)) do
    fields.Add(Name(ElementByIndex(m, i)));
  for j := 0 to Pred(n) do begin
    v := OverrideByIndex(m, j);
    for i := 0 to Pred(ElementCount(v)) do
      fields.Add(Name(ElementByIndex(v, i)));
  end;
  for j := 0 to Pred(n) do begin
    v := OverrideByIndex(m, j);
    if ConflictThisForMainRecord(v) = ctConflictLoses then begin
      Lines.Add('L' + #9 + GetFileName(GetFile(v)) + #9);
      for i := 0 to Pred(fields.Count) do begin
        if fields[i] <> 'Record Header' then begin
          fm := ElementByName(m, fields[i]);
          fv := ElementByName(v, fields[i]);
          fw := ElementByName(w, fields[i]);
          if SovDiffers(fm, fv, injected) and SovDiffers(fv, fw, injected) then
            Lines.Add('L' + #9 + GetFileName(GetFile(v)) + #9 + SovClean(fields[i]));
        end;
      end;
    end;
  end;
  fields.Free;
end;

function Initialize: integer;
var
  i, j: integer;
  f, m: IInterface;
  key: string;
begin
  Targets := TStringList.Create;
{TARGETS}
  Done := TStringList.Create;
  Done.Sorted := True;
  Lines := TStringList.Create;
  Lines.Add('STARTED');
  Lines.SaveToFile('{START}');
  Lines.Clear;
  Compared := 0;
  for i := 0 to Pred(FileCount) do begin
    f := FileByIndex(i);
    if Targets.IndexOf(LowerCase(GetFileName(f))) >= 0 then begin
      Lines.Add('F' + #9 + GetFileName(f));
      for j := 0 to Pred(RecordCount(f)) do begin
        m := MasterOrSelf(RecordByIndex(f, j));
        if OverrideCount(m) >= 2 then begin
          key := IntToHex(GetLoadOrderFormID(m), 8);
          if Done.IndexOf(key) < 0 then begin
            Done.Add(key);
            SovCompare(m);
          end;
        end;
      end;
    end;
  end;
  Lines.Add('C' + #9 + IntToStr(Compared));
  Lines.Add('DONE');
  Lines.SaveToFile('{OUT}');
  Result := 0;
end;

end.
"#;

/// The report file: UTF-8 (with or without a byte order mark), else Windows' ANSI code page.
fn decode(raw: &[u8]) -> String {
    let raw = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    match std::str::from_utf8(raw) {
        Ok(text) => text.to_string(),
        Err(_) => raw.iter().map(|b| *b as char).collect(),
    }
}

/// Whether the script has written its whole report.
fn finished(out: &Path) -> bool {
    std::fs::read(out).is_ok_and(|raw| decode(&raw).trim_end().ends_with("DONE"))
}

/// The records, how many were compared, and the checked plugins SSEEdit had loaded. A report
/// without its last line means SSEEdit stopped halfway.
fn parse(text: &str) -> Result<(Vec<RecordConflict>, usize, Vec<String>)> {
    let mut records: Vec<RecordConflict> = Vec::new();
    let (mut compared, mut done, mut found) = (0, false, Vec::new());
    for line in text.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        match cols[0] {
            "R" if cols.len() >= 8 => records.push(RecordConflict {
                signature: cols[1].into(),
                form: format!("{}:{}", cols[2], cols[3]),
                editor_id: cols[4].into(),
                critical: cols[5] == "critical",
                versions: cols[6]
                    .split('|')
                    .filter_map(|v| v.rsplit_once('='))
                    .map(|(plugin, state)| Version { plugin: plugin.into(), state: state.into() })
                    .collect(),
                path: cols[7].trim().trim_start_matches('\\').trim().into(),
                lost: Vec::new(),
            }),
            "L" if cols.len() >= 3 => {
                let Some(record) = records.last_mut() else { continue };
                let index = match record.lost.iter().position(|l| l.plugin == cols[1]) {
                    Some(i) => i,
                    None => {
                        record.lost.push(Lost { plugin: cols[1].into(), fields: Vec::new() });
                        record.lost.len() - 1
                    }
                };
                if !cols[2].is_empty() {
                    record.lost[index].fields.push(cols[2].into());
                }
            }
            "F" if cols.len() >= 2 => found.push(cols[1].trim().to_string()),
            "C" => compared = cols.get(1).and_then(|c| c.trim().parse().ok()).unwrap_or(0),
            "DONE" => done = true,
            _ => {}
        }
    }
    if !done {
        return Err(Error::Other("SSEEdit's report stops halfway: the script didn't finish.".into()));
    }
    Ok((records, compared, found))
}

fn losses(records: &[RecordConflict]) -> Vec<Loss> {
    let mut out: Vec<Loss> = Vec::new();
    for record in records {
        let Some(winner) = record.versions.last() else { continue };
        for lost in &record.lost {
            let index = match out.iter().position(|l| l.plugin == lost.plugin && l.winner == winner.plugin) {
                Some(i) => i,
                None => {
                    out.push(Loss {
                        plugin: lost.plugin.clone(),
                        winner: winner.plugin.clone(),
                        records: 0,
                        critical: 0,
                        fields: BTreeMap::new(),
                    });
                    out.len() - 1
                }
            };
            let loss = &mut out[index];
            loss.records += 1;
            loss.critical += usize::from(record.critical);
            for field in &lost.fields {
                *loss.fields.entry(field.clone()).or_insert(0) += 1;
            }
        }
    }
    out.sort_by(|a, b| b.records.cmp(&a.records).then_with(|| (&a.plugin, &a.winner).cmp(&(&b.plugin, &b.winner))));
    out
}

fn flags(records: &[RecordConflict], losses: &[Loss], plugins: &[String]) -> Vec<Flag> {
    let mut flags = Vec::new();
    if records.is_empty() {
        flags.push(info_flag(format!(
            "No record loses a change: SSEEdit marks nothing red for {}.",
            plugins.join(", ")
        )));
        return flags;
    }
    for loss in losses {
        let sensitive: Vec<&str> = SENSITIVE
            .iter()
            .filter(|(prefix, _)| loss.fields.keys().any(|f| f.starts_with(prefix)))
            .map(|(_, what)| *what)
            .collect();
        if !sensitive.is_empty() {
            flags.push(warn_flag(format!(
                "{} loses changes that matter to {}: {}. Check each record: a patch, a LOOT rule, or a note that it's on purpose.",
                loss.plugin,
                loss.winner,
                sensitive.join(", "),

            )));
        }
    }
    let critical = records.iter().filter(|r| r.critical).count();
    if critical > 0 {
        flags.push(warn_flag(format!(
            "{critical} records are critical conflicts (SSEEdit's pink): the data that differs matters to the game."
        )));
    }
    let undo = records.iter().filter(|r| r.versions.last().is_some_and(|v| v.state == "wins-as-master")).count();
    if undo > 0 {
        flags.push(warn_flag(format!(
            "On {undo} records the winner is the same as the master: it undoes every other plugin's change there."
        )));
    }
    flags
}

fn log_tail(path: &Path) -> String {
    let text = std::fs::read(path).map(|raw| decode(&raw)).unwrap_or_else(|_| "(no log)".into());
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(15)..].join("\n")
}

/// SSEEdit's windows, found by their Delphi class names. Window messages, not mouse clicks: the
/// screen and the mouse stay the user's.
#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, BM_GETCHECK, EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
        PostMessageW, SendMessageW, WM_CLOSE,
    };
    use windows_sys::core::BOOL;

    fn class(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: the buffer's length is passed in.
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    fn title(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: the buffer's length is passed in.
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    /// The process's top-level windows of one class.
    fn windows_of(pid: u32, wanted: &str) -> Vec<HWND> {
        struct Search<'a> {
            pid: u32,
            wanted: &'a str,
            found: Vec<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the `Search` passed to EnumWindows below, alive for the call.
            let search = unsafe { &mut *(lparam as *mut Search) };
            let mut pid = 0;
            // SAFETY: `pid` is a valid out pointer.
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == search.pid && class(hwnd) == search.wanted {
                search.found.push(hwnd);
            }
            1
        }
        let mut search = Search { pid, wanted, found: Vec::new() };
        // SAFETY: the callback only reads window properties and writes into `search`.
        unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
        search.found
    }

    /// Press OK in the plugin dialog, if it's up. True once pressed.
    pub fn press_ok(pid: u32) -> bool {
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if class(hwnd) == "TButton" && title(hwnd) == "OK" {
                // SAFETY: `lparam` is the `HWND` passed to EnumChildWindows below, alive for the call.
                unsafe { *(lparam as *mut HWND) = hwnd };
                return 0;
            }
            1
        }
        for dialog in windows_of(pid, "TfrmModuleSelect") {
            let mut ok: HWND = std::ptr::null_mut();
            // SAFETY: the callback writes only into `ok`.
            unsafe { EnumChildWindows(dialog, Some(visit), &mut ok as *mut HWND as LPARAM) };
            if !ok.is_null() {
                // SAFETY: posting a message to a window handle is safe even if it has just closed.
                unsafe { PostMessageW(ok, BM_CLICK, 0, 0) };
                return true;
            }
        }
        false
    }

    /// Close the main window, as its X button does.
    pub fn close(pid: u32) {
        for main in windows_of(pid, "TfrmMain") {
            // SAFETY: as above.
            unsafe { PostMessageW(main, WM_CLOSE, 0, 0) };
        }
    }

    /// Close the developer message, if it's up: tick "Don't show again for a while", press Close, and close the
    /// window as its X button does (a posted click can land before the dialog takes input; the caller retries).
    /// True when the message was there.
    pub fn close_developer_message(pid: u32) -> bool {
        struct Found {
            tick: HWND,
            close: HWND,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the `Found` passed to EnumChildWindows below, alive for the call.
            let found = unsafe { &mut *(lparam as *mut Found) };
            let text = title(hwnd);
            if text.contains("show again for a while") {
                found.tick = hwnd;
            }
            if class(hwnd) == "TButton" && text == "Close" {
                found.close = hwnd;
            }
            1
        }
        let dialogs = windows_of(pid, "TfrmDeveloperMessage");
        for &dialog in &dialogs {
            let mut found = Found { tick: std::ptr::null_mut(), close: std::ptr::null_mut() };
            // SAFETY: the callback writes only into `found`.
            unsafe { EnumChildWindows(dialog, Some(visit), &mut found as *mut Found as LPARAM) };
            // SAFETY: messages to window handles of another process; a handle that just closed is ignored.
            unsafe {
                if !found.tick.is_null() && SendMessageW(found.tick, BM_GETCHECK, 0, 0) == 0 {
                    SendMessageW(found.tick, BM_CLICK, 0, 0);
                }
                if !found.close.is_null() {
                    PostMessageW(found.close, BM_CLICK, 0, 0);
                }
                PostMessageW(dialog, WM_CLOSE, 0, 0);
            }
        }
        !dialogs.is_empty()
    }

    /// Windows gives a new process every inheritable handle of its parent, whatever its own
    /// standard handles are. Ours can be a pipe from a shell or an MCP client: SSEEdit would keep
    /// it open as long as it runs. Rust's `Stdio::inherit` duplicates the handle it hands on, so
    /// other children are unaffected.
    pub fn keep_std_handles() {
        use std::os::windows::io::AsRawHandle;

        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

        let handles =
            [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()];
        for handle in handles.into_iter().filter(|h| !h.is_null()) {
            // SAFETY: only the inherit flag of this process's own standard handles changes.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn press_ok(_: u32) -> bool {
        false
    }
    pub fn close(_: u32) {}
    pub fn close_developer_message(_: u32) -> bool {
        false
    }
}

/// Close SSEEdit's developer message for process `pid`, if it shows. True when it was up.
pub(crate) fn close_developer_message(pid: u32) -> bool {
    win::close_developer_message(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_report() {
        let text = "F\tLux.esp\n\
                    R\tCELL\tSkyrim.esm\t01A26F\tWhiterunBanneredMare\tcritical\tSkyrim.esm=master|USSEP.esp=loses|Lux.esp=wins\tLux.esp \\ Cell\n\
                    L\tUSSEP.esp\t\n\
                    L\tUSSEP.esp\tXCLW - Water Height\n\
                    L\tUSSEP.esp\tKWDA - Keywords\n\
                    R\tNPC_\tSkyrim.esm\t000ABC\tGuard\tconflict\tSkyrim.esm=master|A.esp=loses|B.esp=wins-as-master\tB.esp\n\
                    L\tA.esp\t\n\
                    C\t12\n\
                    DONE\n";
        let (records, compared, found) = parse(text).unwrap();
        assert_eq!(compared, 12);
        assert_eq!(found, ["Lux.esp"]);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].form, "Skyrim.esm:01A26F");
        assert!(records[0].critical && !records[1].critical);
        assert_eq!(records[0].versions.len(), 3);
        assert_eq!(records[0].lost.len(), 1);
        assert_eq!(records[0].lost[0].fields, ["XCLW - Water Height", "KWDA - Keywords"]);
        assert!(records[1].lost[0].fields.is_empty());

        let losses = losses(&records);
        assert_eq!(losses.len(), 2);
        assert_eq!((&losses[0].plugin[..], &losses[0].winner[..], losses[0].critical), ("A.esp", "B.esp", 0));
        let usse = losses.iter().find(|l| l.plugin == "USSEP.esp").unwrap();
        assert_eq!((usse.records, usse.critical, usse.fields.len()), (1, 1, 2));

        let flags = flags(&records, &losses, &["Lux.esp".into()]);
        assert!(flags.iter().any(|f| f.message.contains("USSEP.esp loses changes that matter to Lux.esp: keywords")));
        assert!(flags.iter().any(|f| f.message.starts_with("1 records are critical")));
        assert!(flags.iter().any(|f| f.message.contains("undoes every other plugin's change")));

        assert!(parse("R\tCELL\n").is_err());
    }

    #[test]
    fn writes_the_targets_and_the_report_path_into_the_script() {
        let text =
            script_text(&["Lux.esp".into(), "O'Brien.esp".into()], Path::new(r"C:\W\.sovngarde\sseedit\records.tsv"));
        assert!(text.contains("  Targets.Add('lux.esp');\n  Targets.Add('o''brien.esp');\n"));
        assert!(text.contains(r"Lines.SaveToFile('C:\W\.sovngarde\sseedit\records.tsv');"));
        assert!(text.contains(r"Lines.SaveToFile('C:\W\.sovngarde\sseedit\records.start');"));
        assert!(!text.contains("{TARGETS}") && !text.contains("{OUT}") && !text.contains("{START}"));
    }

    #[test]
    fn answers_the_first_64_bit_start_and_the_tip_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let view = View { root: dir.path().to_path_buf(), profile: dir.path().to_path_buf() };
        let path = dir.path().join("plugins.sseviewsettings");
        quiet_settings(&view).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[Init]\r\nFirst64Start=0\r\n\r\n[Options]\r\nShowTip=0\r\n"
        );

        // The owner ticked "Show tip" again in SSEEdit's window: the tip stays off for Sovngarde's runs.
        std::fs::write(&path, "[frmMain]\r\nLeft=881\r\n\r\n[Init]\r\nFirstStart=1\r\n\r\n[Options]\r\nShowTip=1\r\n")
            .unwrap();
        quiet_settings(&view).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            "[frmMain]\r\nLeft=881\r\n\r\n[Init]\r\nFirstStart=1\r\nFirst64Start=0\r\n\r\n[Options]\r\nShowTip=0\r\n"
        );
        quiet_settings(&view).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn links_the_files_sseedit_reads_by_priority() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let write = |p: PathBuf, b: &[u8]| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        };
        write(layout.stock_game().join("Data/Skyrim.esm"), b"game");
        write(layout.stock_game().join("Data/Skyrim - Textures0.bsa"), b"game bsa");
        write(layout.stock_game().join("Skyrim.ccc"), b"ccBGSSSE001-Fish.esm\r\n");
        write(layout.mo2_mods().join("A/A.esp"), b"a");
        write(layout.mo2_mods().join("A/Shared.esp"), b"from a");
        write(layout.mo2_mods().join("A/meshes/x.nif"), b"mesh");
        write(layout.mo2_mods().join("B/Shared.esp"), b"from b");
        write(layout.mo2_mods().join("B/Strings/B_English.strings"), b"strings");
        let lab = lab::profile(&layout);
        write(lab.join("modlist.txt"), b"+B\r\n+A\r\n");
        write(lab.join("plugins.txt"), b"*A.esp\r\n*Shared.esp\r\n");
        write(lab.join("loadorder.txt"), b"Skyrim.esm\r\nA.esp\r\nShared.esp\r\n");
        write(lab.join("Skyrim.ini"), b"[General]\r\n");
        // A stale view from an earlier run goes away.
        write(layout.internal().join("sseedit/Data/Old.esp"), b"old");

        let view = build_view(&layout).unwrap();
        let data = view.root.join("Data");
        let mut names: Vec<String> = walkdir::WalkDir::new(&data)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .map(|e| e.path().strip_prefix(&data).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        names.sort();
        assert_eq!(names, ["A.esp", "Shared.esp", "Skyrim - Textures0.bsa", "Skyrim.esm", "Strings/B_English.strings"]);
        assert_eq!(std::fs::read(data.join("Shared.esp")).unwrap(), b"from b");
        assert!(view.root.join("Skyrim.ccc").is_file());
        let plugins = std::fs::read_to_string(view.root.join("plugins.txt")).unwrap();
        assert!(plugins.contains("*A.esp\r\n*Shared.esp\r\n"));
        // The links are the files themselves: the mods keep theirs when the view goes.
        std::fs::remove_dir_all(&data).unwrap();
        assert_eq!(std::fs::read(layout.mo2_mods().join("B/Shared.esp")).unwrap(), b"from b");

        let args = arguments(&view);
        assert!(args.contains(&format!("-D:\"{}\\\"", data.display())));
        assert!(args.iter().any(|a| a.starts_with("-P:\"") && a.ends_with("plugins.txt\"")));
        assert!(args.contains(&format!("-I:\"{}\"", lab.join("Skyrim.ini").display())));
    }
}
