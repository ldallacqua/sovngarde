//! Profile INIs: base templates, display settings, curated tweaks and raw edits.
//!
//! The tweak catalog lives in `data/ini-tweaks.json` (embedded at compile time) so
//! adding a tweak is a data change, not a code change. Every write to a profile INI
//! is preceded by a timestamped backup in `Backups/ini/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::error::IoContext;
use crate::ini::IniDocument;
use crate::mo2::PROFILE_INIS;
use crate::settings::{DisplaySettings, GraphicsPreset, WindowMode};
use crate::workspace::Layout;
use crate::{Error, Result};

const CATALOG_JSON: &str = include_str!("../data/ini-tweaks.json");
const TEMPLATE_SKYRIM: &str = include_str!("../data/templates/Skyrim.ini");
const TEMPLATE_PREFS: &str = include_str!("../data/templates/SkyrimPrefs.ini");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakSetting {
    pub file: String,
    pub section: String,
    pub key: String,
    pub on: String,
    /// `None`: restore the base template value (or remove the key) when disabled.
    pub off: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tweak {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub default_enabled: bool,
    pub settings: Vec<TweakSetting>,
}

#[derive(Deserialize)]
struct Catalog {
    tweaks: Vec<Tweak>,
}

pub fn catalog() -> &'static [Tweak] {
    static CATALOG: OnceLock<Vec<Tweak>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str::<Catalog>(CATALOG_JSON).expect("data/ini-tweaks.json is valid (checked by tests)").tweaks
    })
}

pub fn find(id: &str) -> Option<&'static Tweak> {
    catalog().iter().find(|t| t.id == id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakState {
    #[serde(flatten)]
    pub tweak: Tweak,
    pub enabled: bool,
}

fn check_file(file: &str) -> Result<&'static str> {
    PROFILE_INIS.iter().copied().find(|f| f.eq_ignore_ascii_case(file)).ok_or_else(|| {
        Error::Precondition(format!("Unknown INI '{file}'. Expected one of: {}", PROFILE_INIS.join(", ")))
    })
}

fn profile_ini(layout: &Layout, file: &str) -> Result<PathBuf> {
    Ok(layout.profile().join(check_file(file)?))
}

/// Base template for a profile INI: the game's own defaults when present,
/// otherwise the template bundled with Sovngarde.
pub fn base_template(layout: &Layout, preset: GraphicsPreset, file: &str) -> IniDocument {
    let stock = layout.stock_game();
    let candidates: Vec<PathBuf> = match check_file(file).unwrap_or("") {
        "Skyrim.ini" => vec![stock.join("Skyrim_Default.ini")],
        "SkyrimPrefs.ini" => vec![stock.join(preset.ini_file_name()), stock.join("Skyrim").join("SkyrimPrefs.ini")],
        _ => vec![],
    };
    for path in candidates {
        if let Ok(doc) = IniDocument::load(&path)
            && !doc.sections().is_empty()
        {
            return doc;
        }
    }
    match file {
        f if f.eq_ignore_ascii_case("Skyrim.ini") => IniDocument::parse(TEMPLATE_SKYRIM),
        f if f.eq_ignore_ascii_case("SkyrimPrefs.ini") => IniDocument::parse(TEMPLATE_PREFS),
        _ => IniDocument::default(),
    }
}

/// The graphics values of one of the game's presets (`Low.ini` … `Ultra.ini` in the game folder),
/// as `(section, key, value)`. `None` when the game folder doesn't have it.
fn preset_values(layout: &Layout, preset: GraphicsPreset) -> Option<Vec<(String, String, String)>> {
    let doc = IniDocument::load(&layout.stock_game().join(preset.ini_file_name())).ok()?;
    let values: Vec<_> = doc
        .sections()
        .into_iter()
        .flat_map(|section| doc.pairs(&section).into_iter().map(move |(k, v)| (section.clone(), k, v)))
        .collect();
    (!values.is_empty()).then_some(values)
}

/// The game preset a `SkyrimPrefs.ini` is closest to: the one it shares the most values with.
/// For profiles set up before Sovngarde recorded the preset it used. `None` when the game folder
/// has no preset INIs or nothing matches.
pub fn closest_preset(layout: &Layout, doc: &IniDocument) -> Option<GraphicsPreset> {
    let mut best: Option<(GraphicsPreset, usize)> = None;
    for preset in GraphicsPreset::CONCRETE {
        let Some(values) = preset_values(layout, preset) else { continue };
        let shared = values.iter().filter(|(s, k, v)| doc.get(s, k).is_some_and(|x| x.eq_ignore_ascii_case(v))).count();
        if shared > 0 && best.is_none_or(|(_, n)| shared > n) {
            best = Some((preset, shared));
        }
    }
    best.map(|(preset, _)| preset)
}

/// Switch a `SkyrimPrefs.ini` to another game preset: every value the preset sets, except those of
/// the tweaks that are on. Resolution and window mode aren't in the presets, so they stay too.
/// `None` when the game folder doesn't have the preset; otherwise whether a value changed.
pub fn rebase_prefs(layout: &Layout, doc: &mut IniDocument, preset: GraphicsPreset) -> Option<bool> {
    let values = preset_values(layout, preset)?;
    let prefs = |s: &&TweakSetting| s.file.eq_ignore_ascii_case("SkyrimPrefs.ini");
    let kept: Vec<&TweakSetting> = catalog()
        .iter()
        .filter(|t| {
            let mut settings = t.settings.iter().filter(prefs).peekable();
            settings.peek().is_some()
                && settings.all(|s| doc.get(&s.section, &s.key).is_some_and(|v| v.eq_ignore_ascii_case(&s.on)))
        })
        .flat_map(|t| t.settings.iter().filter(prefs))
        .collect();
    let mut changed = false;
    for (section, key, value) in values {
        let keep = kept.iter().any(|s| s.section.eq_ignore_ascii_case(&section) && s.key.eq_ignore_ascii_case(&key));
        if !keep && doc.get(&section, &key) != Some(value.as_str()) {
            doc.set(&section, &key, &value);
            changed = true;
        }
    }
    Some(changed)
}

/// Copy the current profile INIs into `Backups/ini/<timestamp>/`.
pub fn backup_profile_inis(layout: &Layout) -> Result<Option<PathBuf>> {
    backup_inis_in(layout, &layout.profile())
}

/// Copy the INIs of `profile` (a folder under `MO2/profiles`) into `Backups/ini/<timestamp>/`, with
/// the profile's name after the timestamp for a profile other than the list's.
pub fn backup_inis_in(layout: &Layout, profile: &Path) -> Result<Option<PathBuf>> {
    let existing: Vec<_> = PROFILE_INIS.iter().map(|f| profile.join(f)).filter(|p| p.is_file()).collect();
    if existing.is_empty() {
        return Ok(None);
    }
    let mut name = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S%.3f").to_string();
    if profile != layout.profile()
        && let Some(profile_name) = profile.file_name()
    {
        name = format!("{name} {}", profile_name.to_string_lossy());
    }
    let dir = layout.backups().join("ini").join(name);
    std::fs::create_dir_all(&dir).at(&dir)?;
    for path in existing {
        let target = dir.join(path.file_name().unwrap_or_default());
        std::fs::copy(&path, &target).at(&target)?;
    }
    Ok(Some(dir))
}

/// Create missing profile INIs from their base templates.
pub fn ensure_profile_inis(layout: &Layout, preset: GraphicsPreset) -> Result<Vec<&'static str>> {
    let mut created = Vec::new();
    for file in PROFILE_INIS {
        let path = layout.profile().join(file);
        if path.exists() {
            continue;
        }
        let mut doc = base_template(layout, preset, file);
        if file == "Skyrim.ini" && doc.get("General", "sLanguage").is_none() {
            doc.set("General", "sLanguage", "ENGLISH");
        }
        doc.save(&path)?;
        created.push(file);
    }
    Ok(created)
}

pub fn apply_display(layout: &Layout, display: &DisplaySettings, fallback: (u32, u32)) -> Result<()> {
    let path = profile_ini(layout, "SkyrimPrefs.ini")?;
    let mut doc = IniDocument::load(&path)?;
    let (w, h) = (display.width.unwrap_or(fallback.0), display.height.unwrap_or(fallback.1));
    set_display(&mut doc, w, h, display.mode);
    doc.save(&path)
}

/// Set the resolution and window mode in a `SkyrimPrefs.ini`. Returns true when a value changed.
pub fn set_display(doc: &mut IniDocument, width: u32, height: u32, mode: WindowMode) -> bool {
    let (full, borderless) = match mode {
        WindowMode::Fullscreen => ("1", "0"),
        WindowMode::Borderless => ("0", "1"),
        WindowMode::Windowed => ("0", "0"),
    };
    let values = [
        ("iSize W", width.to_string()),
        ("iSize H", height.to_string()),
        ("bFull Screen", full.to_string()),
        ("bBorderless", borderless.to_string()),
    ];
    let mut changed = false;
    for (key, value) in values {
        if doc.get("Display", key) != Some(value.as_str()) {
            doc.set("Display", key, &value);
            changed = true;
        }
    }
    changed
}

fn load_profile_docs(layout: &Layout) -> Result<Vec<(&'static str, IniDocument)>> {
    PROFILE_INIS.iter().map(|f| Ok((*f, IniDocument::load(&layout.profile().join(f))?))).collect()
}

fn doc_for<'a>(docs: &'a mut [(&'static str, IniDocument)], file: &str) -> Result<&'a mut IniDocument> {
    let file = check_file(file)?;
    Ok(&mut docs.iter_mut().find(|(f, _)| *f == file).expect("all profile INIs loaded").1)
}

/// Whether every profile INI exists. The `ini` step creates them.
pub fn profile_ready(layout: &Layout) -> bool {
    PROFILE_INIS.iter().all(|f| layout.profile().join(f).is_file())
}

/// Tweak choices made before the profile INIs exist (tweak id → on/off), kept in the workspace.
fn choices_file(layout: &Layout) -> PathBuf {
    layout.internal().join("tweak-choices.json")
}

fn load_choices(layout: &Layout) -> BTreeMap<String, bool> {
    std::fs::read_to_string(choices_file(layout))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// What the `ini` step turns on and off when it first sets up the INIs: the catalog defaults,
/// overridden by the choices made before then.
fn initial_selection(layout: &Layout) -> (Vec<String>, Vec<String>) {
    let choices = load_choices(layout);
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for tweak in catalog() {
        match choices.get(&tweak.id) {
            Some(true) => on.push(tweak.id.clone()),
            Some(false) => off.push(tweak.id.clone()),
            None if tweak.default_enabled => on.push(tweak.id.clone()),
            None => {}
        }
    }
    (on, off)
}

/// First setup of the INIs (the `ini` step): apply the initial selection, then forget the
/// choices, since the INIs hold them from now on. Returns how many tweaks were turned on.
pub fn apply_initial(layout: &Layout, preset: GraphicsPreset) -> Result<usize> {
    let (on, off) = initial_selection(layout);
    apply(layout, preset, &on, &off)?;
    let _ = std::fs::remove_file(choices_file(layout));
    Ok(on.len())
}

/// Every tweak with its state: read from the profile INIs once they exist; before that, what
/// the `ini` step will apply (the recommended set with the choices made so far).
pub fn list(layout: &Layout) -> Result<Vec<TweakState>> {
    if profile_ready(layout) {
        return states(layout);
    }
    let (on, _) = initial_selection(layout);
    Ok(catalog().iter().map(|t| TweakState { tweak: t.clone(), enabled: on.contains(&t.id) }).collect())
}

/// Turn tweaks on or off: in the profile INIs once they exist; before that, as choices the
/// `ini` step applies when it creates them. Unknown ids are rejected before anything is written.
pub fn set(layout: &Layout, preset: GraphicsPreset, enable: &[String], disable: &[String]) -> Result<Vec<TweakState>> {
    if profile_ready(layout) {
        return apply(layout, preset, enable, disable);
    }
    if let Some(id) = enable.iter().chain(disable).find(|id| find(id).is_none()) {
        return Err(Error::Precondition(format!("Unknown tweak id '{id}'")));
    }
    let mut choices = load_choices(layout);
    choices.extend(enable.iter().map(|id| (id.clone(), true)));
    choices.extend(disable.iter().map(|id| (id.clone(), false)));
    let dir = layout.internal();
    std::fs::create_dir_all(&dir).at(&dir)?;
    let path = choices_file(layout);
    std::fs::write(&path, serde_json::to_string_pretty(&choices)?).at(&path)?;
    list(layout)
}

/// Current state of every tweak, read from the profile INIs.
pub fn states(layout: &Layout) -> Result<Vec<TweakState>> {
    let mut docs = load_profile_docs(layout)?;
    let mut out = Vec::new();
    for tweak in catalog() {
        let mut enabled = !tweak.settings.is_empty();
        for s in &tweak.settings {
            let doc = doc_for(&mut docs, &s.file)?;
            if !doc.get(&s.section, &s.key).is_some_and(|v| v.eq_ignore_ascii_case(&s.on)) {
                enabled = false;
            }
        }
        out.push(TweakState { tweak: tweak.clone(), enabled });
    }
    Ok(out)
}

/// Enable and/or disable tweaks by id. Unknown ids are rejected before anything is written.
pub fn apply(
    layout: &Layout,
    preset: GraphicsPreset,
    enable: &[String],
    disable: &[String],
) -> Result<Vec<TweakState>> {
    let resolve = |ids: &[String]| -> Result<Vec<&'static Tweak>> {
        ids.iter().map(|id| find(id).ok_or_else(|| Error::Precondition(format!("Unknown tweak id '{id}'")))).collect()
    };
    let (to_enable, to_disable) = (resolve(enable)?, resolve(disable)?);
    if !layout.profile().is_dir() {
        return Err(Error::Precondition("The MO2 profile does not exist yet — run the setup first.".into()));
    }
    backup_profile_inis(layout)?;
    let mut docs = load_profile_docs(layout)?;
    for tweak in to_disable {
        for s in &tweak.settings {
            let restore = match &s.off {
                Some(v) => Some(v.clone()),
                None => base_template(layout, preset, &s.file).get(&s.section, &s.key).map(str::to_string),
            };
            let doc = doc_for(&mut docs, &s.file)?;
            match restore {
                Some(v) => doc.set(&s.section, &s.key, &v),
                None => {
                    doc.remove(&s.section, &s.key);
                }
            }
        }
    }
    for tweak in to_enable {
        for s in &tweak.settings {
            doc_for(&mut docs, &s.file)?.set(&s.section, &s.key, &s.on);
        }
    }
    for (file, doc) in &docs {
        doc.save(&layout.profile().join(file))?;
    }
    states(layout)
}

pub fn get_value(layout: &Layout, file: &str, section: &str, key: &str) -> Result<Option<String>> {
    let doc = IniDocument::load(&profile_ini(layout, file)?)?;
    Ok(doc.get(section, key).map(str::to_string))
}

/// Set (or remove, with `None`) a raw value in a profile INI. Backs up first.
pub fn set_value(layout: &Layout, file: &str, section: &str, key: &str, value: Option<&str>) -> Result<()> {
    let path = profile_ini(layout, file)?;
    if !layout.profile().is_dir() {
        return Err(Error::Precondition("The MO2 profile does not exist yet — run the setup first.".into()));
    }
    backup_profile_inis(layout)?;
    let mut doc = IniDocument::load(&path)?;
    match value {
        Some(v) => doc.set(section, key, v),
        None => {
            doc.remove(section, key);
        }
    }
    doc.save(&path)
}

/// Full contents of a profile INI (for display / AI inspection).
pub fn read_file(layout: &Layout, file: &str) -> Result<String> {
    let path = profile_ini(layout, file)?;
    if !path.exists() {
        return Ok(String::new());
    }
    std::fs::read_to_string(&path).at(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_valid_and_ids_are_unique() {
        let tweaks = catalog();
        assert!(tweaks.len() >= 10);
        let mut ids: Vec<_> = tweaks.iter().map(|t| t.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), tweaks.len(), "duplicate tweak ids");
        for t in tweaks {
            assert!(!t.settings.is_empty(), "{} has no settings", t.id);
            for s in &t.settings {
                assert!(check_file(&s.file).is_ok(), "{}: bad file {}", t.id, s.file);
            }
        }
    }

    #[test]
    fn apply_enable_disable_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();
        ensure_profile_inis(&layout, GraphicsPreset::High).unwrap();

        let enabled = apply(
            &layout,
            GraphicsPreset::High,
            &["mouse-acceleration-off".into(), "high-quality-shadows".into()],
            &[],
        )
        .unwrap();
        assert!(enabled.iter().find(|t| t.tweak.id == "mouse-acceleration-off").unwrap().enabled);
        assert_eq!(
            get_value(&layout, "SkyrimPrefs.ini", "Display", "iShadowMapResolution").unwrap().as_deref(),
            Some("4096")
        );

        let disabled = apply(&layout, GraphicsPreset::High, &[], &["high-quality-shadows".into()]).unwrap();
        assert!(!disabled.iter().find(|t| t.tweak.id == "high-quality-shadows").unwrap().enabled);
        // Restored from the bundled template.
        assert_eq!(
            get_value(&layout, "SkyrimPrefs.ini", "Display", "iShadowMapResolution").unwrap().as_deref(),
            Some("2048")
        );

        assert!(apply(&layout, GraphicsPreset::High, &["nope".into()], &[]).is_err());
        assert!(layout.backups().join("ini").is_dir());
    }

    #[test]
    fn choices_made_before_the_inis_exist_apply_when_they_are_created() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        std::fs::create_dir_all(layout.profile()).unwrap();
        let on = |list: &[TweakState], id: &str| list.iter().find(|t| t.tweak.id == id).unwrap().enabled;

        // Before the INIs exist: the recommended set, then the player's choices, all in memory.
        let listed = list(&layout).unwrap();
        assert!(on(&listed, "mouse-acceleration-off") && !on(&listed, "high-quality-shadows"));
        assert!(set(&layout, GraphicsPreset::High, &["nope".into()], &[]).is_err());
        let listed =
            set(&layout, GraphicsPreset::High, &["high-quality-shadows".into()], &["mouse-acceleration-off".into()])
                .unwrap();
        assert!(!on(&listed, "mouse-acceleration-off") && on(&listed, "high-quality-shadows"));
        assert!(!profile_ready(&layout), "nothing is written to the profile yet");

        // The ini step creates the INIs and applies them.
        ensure_profile_inis(&layout, GraphicsPreset::High).unwrap();
        apply_initial(&layout, GraphicsPreset::High).unwrap();
        let states = list(&layout).unwrap();
        assert!(!on(&states, "mouse-acceleration-off") && on(&states, "high-quality-shadows"));
        assert!(on(&states, "subtitles"), "untouched tweaks keep their default");
        assert!(!choices_file(&layout).exists());
    }
}
