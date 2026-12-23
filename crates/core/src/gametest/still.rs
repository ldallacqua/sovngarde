//! Still views: a visit where the player stands at one exact spot and looks one exact way, so two runs give the same
//! picture and a change can be compared.
//!
//! AutoTest only knows how to go to a place and turn a camera around the player. The run mod gets a copy of its
//! places script ([`patch`]) that doesn't turn the camera, and that runs each test's name as a console command
//! instead of putting `coc` before it. So a place is a few tests: go there, look level, then turn to each view.
//! AutoTest waits [`SECS`] after each, and a view's picture is the last one before the next command.
//!
//! One command per test, not a batch file: `bat` from a script crashes the game (2026-12-22).

use crate::{Error, Result};

/// How long each command gets, in seconds. The place fades in during the first two, and the exposure settles in a
/// view's.
pub const SECS: u64 = 3;
/// The hour when none is asked for: two runs must have the same light.
pub const HOUR: f32 = 12.0;
/// How fast the clock runs (20 in the game), and the global that says so: the hour stays the same for the whole run.
pub const TIME_SCALE: (&str, f32) = ("TimeScale", 1.0);
/// AutoTest's compiled script for places.
pub const SCRIPT: &str = "Scripts/AutoTest_Suite_Locations.pex";
/// Without a view asked for, the four sides.
const SIDES: [f32; 4] = [0.0, 90.0, 180.0, 270.0];
/// The weathers a still visit can have outdoors, by Skyrim.esm's form ID. Weather mods change these records, so each
/// one looks as the list's weather mod makes it. The first is the one when none is asked for.
const WEATHERS: [(&str, u32); 7] = [
    ("clear", 0x81A),       // SkyrimClear
    ("cloudy", 0x12F89),    // SkyrimCloudy
    ("fog", 0xC821E),       // SkyrimFog
    ("rain", 0xC821F),      // SkyrimOvercastRain
    ("storm", 0xC8220),     // SkyrimStormRain
    ("snow", 0x4D7FB),      // SkyrimOvercastSnow
    ("snowstorm", 0xC8221), // SkyrimStormSnow
];
/// The script's strings that change. The first three run once before the tests: they start the turning camera. Now
/// NPCs stand still, the HUD hides, and the camera the game turns when nobody plays never starts. The last goes before
/// a cell's name.
const STRINGS: [(&str, &str); 4] = [
    ("setini \"fAutoVanityIncrement:Camera\" 0.05", "tai"),
    ("setini \"fDefaultAutoVanityZoom:Camera\" 5000", "tm"),
    ("setini \"bForceAutoVanityMode:Camera\" 1", "setini \"fAutoVanityModeDelay:Camera\" 100000"),
    ("coc ", ""),
];

/// Where to stand and look, after the `@` of a visit.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    /// The object to stand at, by its reference ID as the console shows it. `None`: where the game puts the player
    /// on arrival (indoors always the same spot).
    pub at: Option<u32>,
    /// Compass degrees: 0 is north, 90 east.
    pub headings: Vec<f32>,
    /// Degrees; above 0 looks down.
    pub pitch: f32,
}

/// One AutoTest test of a still visit.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The console command, which is AutoTest's test name.
    pub command: String,
    pub label: String,
    /// The view's picture. `None` for the steps before the views.
    pub picture: Option<String>,
}

/// The form ID of a weather by its name in [`WEATHERS`], or as the console shows it (`0x10A241`).
pub fn weather(asked: Option<&str>) -> Result<u32> {
    let Some(asked) = asked.map(str::trim) else { return Ok(WEATHERS[0].1) };
    let by_name = WEATHERS.iter().find(|(name, _)| name.eq_ignore_ascii_case(asked)).map(|(_, id)| *id);
    let id = || {
        asked.strip_prefix("0x").or_else(|| asked.strip_prefix("0X")).and_then(|id| u32::from_str_radix(id, 16).ok())
    };
    by_name.or_else(id).ok_or_else(|| {
        let names: Vec<&str> = WEATHERS.iter().map(|(name, _)| *name).collect();
        Error::Precondition(format!(
            "{asked} isn't a weather. Give one of {}, or its form ID (0x10A241).",
            names.join(", ")
        ))
    })
}

/// Split `Place@heading` or `Place@0xID`, `Place@0xID,heading`, each with a pitch last if it isn't level (then with a
/// heading). Without an `@`: on arrival, the four sides.
pub fn parse(asked: &str) -> Result<(&str, Pose)> {
    let (place, pose) = asked.split_once('@').map_or((asked, None), |(place, pose)| (place, Some(pose)));
    let bad = || {
        Error::Precondition(format!(
            "{asked} isn't a still view. After the @ give a heading (0 is north, 90 east), an object's reference ID \
             (0x1A2B3), or both (0x1A2B3,90), with a pitch last if it isn't level."
        ))
    };
    let mut parts: Vec<&str> = pose.map(|p| p.split(',').map(str::trim).collect()).unwrap_or_default();
    let id = parts.first().and_then(|p| p.strip_prefix("0x").or_else(|| p.strip_prefix("0X")));
    let at = id.map(|id| u32::from_str_radix(id, 16).map_err(|_| bad())).transpose()?;
    if at.is_some() {
        parts.remove(0);
    }
    let angles: Option<Vec<f32>> = parts.iter().map(|n| n.parse::<f32>().ok().filter(|n| n.is_finite())).collect();
    let (headings, pitch) = match angles.as_deref() {
        Some([]) if pose.is_none() || at.is_some() => (SIDES.to_vec(), 0.0),
        Some(&[heading]) => (vec![heading], 0.0),
        Some(&[heading, pitch]) => (vec![heading], pitch),
        _ => return Err(bad()),
    };
    Ok((place.trim(), Pose { at, headings, pitch }))
}

/// The steps of one place. `place` counts them from 0, `test` is AutoTest's name for it (a cell, or `World/x/y`).
/// The pictures' names say the place and the view, so two runs give the same names. Only places outdoors get
/// `weather`.
pub fn steps(place: usize, test: &str, label: &str, pose: &Pose, weather: u32) -> Vec<Step> {
    let outdoors = test.contains('/');
    // AutoTest keeps a status by name, so the same command at two places needs two names: spaces at the end.
    let step = |command: String, label: String, picture| Step {
        command: format!("{command}{}", " ".repeat(place)),
        label,
        picture,
    };
    let before = |command: String| step(command, label.to_owned(), None);
    let mut all =
        vec![before(if outdoors { format!("cow {}", test.replace('/', " ")) } else { format!("coc {test}") })];
    let mut file = format!("still-{}", slug(test));
    if let Some(id) = pose.at {
        all.push(before(format!("player.moveto {id:08x}")));
        file += &format!("-{id:08x}");
    }
    // Last: the game picks a weather itself on arrival.
    if outdoors {
        all.push(before(format!("fw {weather:08x}")));
    }
    all.push(before(format!("player.setangle x {}", pose.pitch)));
    if pose.pitch != 0.0 {
        file += &format!("-pitch{}", pose.pitch);
    }
    all.extend(pose.headings.iter().map(|heading| {
        step(
            format!("player.setangle z {heading}"),
            format!("{label}, {heading}°"),
            Some(format!("{file}-{heading:03}.jpg")),
        )
    }));
    all
}

/// Only letters, digits and dashes, for a file name.
fn slug(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

/// AutoTest's places script with [`STRINGS`] changed. A compiled script keeps its strings in one table at the start
/// and names them by number, so their length may change.
pub fn patch(pex: &[u8]) -> Result<Vec<u8>> {
    patched(pex).ok_or_else(|| Error::Other("AutoTest's script isn't the version still views know.".into()))
}

fn patched(pex: &[u8]) -> Option<Vec<u8>> {
    let count = |at: usize| Some(usize::from(u16::from_be_bytes(pex.get(at..at + 2)?.try_into().ok()?)));
    if pex.get(..4)? != [0xFA, 0x57, 0xC0, 0xDE] {
        return None;
    }
    // The version, the game and the time of the compile, then three strings: source, user and machine.
    let mut at = 16;
    for _ in 0..3 {
        at += 2 + count(at)?;
    }
    let strings = count(at)?;
    at += 2;
    let mut out = pex.get(..at)?.to_vec();
    let mut found = 0;
    for _ in 0..strings {
        let len = count(at)?;
        let text = pex.get(at + 2..at + 2 + len)?;
        at += 2 + len;
        let new = STRINGS.iter().find(|(old, _)| old.as_bytes() == text).map(|(_, new)| new.as_bytes());
        found += usize::from(new.is_some());
        let new = new.unwrap_or(text);
        out.extend_from_slice(&u16::try_from(new.len()).ok()?.to_be_bytes());
        out.extend_from_slice(new);
    }
    out.extend_from_slice(&pex[at..]);
    (found == STRINGS.len()).then_some(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A compiled script with only these strings, and three bytes after them.
    fn script(strings: &[&str]) -> Vec<u8> {
        let string = |s: &str| [&(s.len() as u16).to_be_bytes()[..], s.as_bytes()].concat();
        let mut pex = vec![0xFA, 0x57, 0xC0, 0xDE];
        pex.extend([0; 12]);
        for s in ["a.psc", "user", "pc"] {
            pex.extend(string(s));
        }
        pex.extend((strings.len() as u16).to_be_bytes());
        strings.iter().for_each(|s| pex.extend(string(s)));
        pex.extend([1, 2, 3]);
        pex
    }

    /// AutoTest's script, as far as [`patch`] looks.
    pub fn autotest_script() -> Vec<u8> {
        script(&["tgm", STRINGS[0].0, STRINGS[1].0, STRINGS[2].0, "cow ", STRINGS[3].0])
    }

    #[test]
    fn reads_where_to_stand_and_look() {
        let pose = |at, headings: &[f32], pitch| Pose { at, headings: headings.to_vec(), pitch };
        assert_eq!(parse("Riverwood").unwrap(), ("Riverwood", pose(None, &SIDES, 0.0)));
        assert_eq!(parse("Riverwood@90").unwrap(), ("Riverwood", pose(None, &[90.0], 0.0)));
        assert_eq!(parse("Riverwood@90,-10").unwrap().1, pose(None, &[90.0], -10.0));
        assert_eq!(parse("Cave01@0x1A2B").unwrap().1, pose(Some(0x1A2B), &SIDES, 0.0));
        assert_eq!(parse("Cave01@0x1A2B, 45, 5").unwrap().1, pose(Some(0x1A2B), &[45.0], 5.0));
        for bad in ["Cave01@", "Cave01@north", "Cave01@1,2,3", "Cave01@NaN", "Cave01@1;tgm", "Cave01@0xZ", "C@0x1,a"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn goes_there_then_turns_to_each_view() {
        let commands = |all: &[Step]| all.iter().map(|s| s.command.clone()).collect::<Vec<_>>();
        let (_, pose) = parse("Tamriel/4/-12@0x1A2B,90,5").unwrap();
        let all = steps(1, "Tamriel/4/-12", "Riverwood", &pose, weather(None).unwrap());
        assert_eq!(
            commands(&all),
            [
                "cow Tamriel 4 -12 ",
                "player.moveto 00001a2b ",
                "fw 0000081a ",
                "player.setangle x 5 ",
                "player.setangle z 90 "
            ]
        );
        assert!(all[..4].iter().all(|s| s.picture.is_none() && s.label == "Riverwood"));
        assert_eq!(all[4].label, "Riverwood, 90°");
        assert_eq!(all[4].picture.as_deref(), Some("still-tamriel-4--12-00001a2b-pitch5-090.jpg"));

        let all = steps(0, "Cave01", "Cave01", &parse("Cave01").unwrap().1, 0x81A);
        assert_eq!(commands(&all)[..3], ["coc Cave01", "player.setangle x 0", "player.setangle z 0"]);
        assert_eq!((all.len(), all[5].picture.as_deref()), (6, Some("still-cave01-270.jpg")));
    }

    #[test]
    fn a_weather_has_a_name_or_a_form_id() {
        assert_eq!(weather(None).unwrap(), 0x81A);
        assert_eq!(weather(Some("Storm")).unwrap(), 0xC8220);
        assert_eq!(weather(Some("0x10A241")).unwrap(), 0x10A241);
        for bad in ["", "windy", "10A241", "0x1;tgm"] {
            assert!(weather(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn changes_the_scripts_commands() {
        let got = patch(&autotest_script()).unwrap();
        assert_eq!(got, script(&["tgm", "tai", "tm", STRINGS[2].1, "cow ", ""]));
        assert!(patch(&script(&["tgm", "coc "])).is_err());
        assert!(patch(b"not a script").is_err());
        assert!(patch(&autotest_script()[..60]).is_err());
    }
}
