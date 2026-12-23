//! One tool, from Mod Organizer 2 starting it to its exit, with nobody at the mouse (decision 0004, "One step").
//!
//! [`drive`] starts the tool through MO2, so it sees the profile's mods, and looks at its windows once a second. A
//! [`Pilot`] knows one tool: which button to press, and which words mean it finished. A window neither of them knows
//! is never answered: the tool is closed and the step fails with what the window said.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::events::StepContext;
use crate::winui::{self, Window};
use crate::workspace::Layout;
use crate::{Error, Result, launch};

use super::Tracker;

const POLL: Duration = Duration::from_secs(1);
/// From MO2's start until the tool runs. Past this, MO2 waits on something.
const START_TIMEOUT: Duration = Duration::from_secs(3 * 60);
/// An MO2 that exits this soon, with the tool never seen, didn't start it.
const MO2_START: Duration = Duration::from_secs(20);
/// Neither the log nor the processor time moves for this long: the tool is stuck. They print nothing for many
/// minutes while they work, so the log alone doesn't say.
const STUCK: Duration = Duration::from_secs(15 * 60);
/// A window nobody knows gets this long to go away by itself (a splash, a hint).
const UNKNOWN_WAIT: Duration = Duration::from_secs(10);
/// How long the tool gets to close its windows and exit.
const CLOSE_WAIT: Duration = Duration::from_secs(60);
const MO2_EXIT_WAIT: Duration = Duration::from_secs(60);
const MO2_CLOSE_TIMEOUT: Duration = Duration::from_secs(15);
/// The programs these tools start for the heavy work, from their own `Edit Scripts` folder.
const HELPERS: [&str; 6] =
    ["LODGenx64.exe", "LODGenx64Win10.exe", "LODGenx64Win6.exe", "LODGen.exe", "Texconvx64.exe", "Texconv.exe"];

/// A tool to run, and how.
pub(super) struct Job {
    /// As the player reads it.
    pub name: &'static str,
    pub exe: PathBuf,
    /// The command line after the program, quotes included.
    pub arguments: String,
}

/// What a pilot makes of the tool's windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Next {
    Wait,
    /// It finished, and can be closed.
    Finished,
    /// It finished, and saves its work before it closes by itself. Asked to close now, it would leave half of it.
    Saving,
    Failed(String),
}

/// What a tool shows, once a second.
pub(super) struct Look<'a> {
    pub windows: &'a [Window],
    /// The lines its log gained since the last look.
    pub lines: &'a [String],
}

impl Look<'_> {
    pub fn window(&self, class: &str) -> Option<&Window> {
        self.windows.iter().find(|w| w.class == class)
    }
}

pub(super) trait Pilot {
    /// Windows this tool shows that need no answer, or that [`Pilot::look`] answers.
    fn knows(&self, window: &Window) -> bool;
    fn look(&mut self, look: &Look, tracker: &mut Tracker) -> Next;
}

/// The lines a window's memo gains.
#[derive(Default)]
struct MemoTail {
    memo: Option<isize>,
    at: usize,
    partial: String,
}

impl MemoTail {
    fn read_new(&mut self, windows: &[Window]) -> Vec<String> {
        // The log is the main window's memo. It moves to another control when the tool rebuilds its window.
        let memo = windows
            .iter()
            .filter(|w| w.class == "TfrmMain")
            .find_map(|w| winui::controls(w.handle).into_iter().find(|c| c.class == "TMemo" && c.usable))
            .map(|c| c.handle);
        let Some(memo) = memo else { return Vec::new() };
        if self.memo != Some(memo) {
            (self.memo, self.at) = (Some(memo), 0);
            self.partial.clear();
        }
        let Some((text, at)) = winui::memo_from(memo, self.at) else { return Vec::new() };
        self.at = at;
        self.add(&text)
    }

    /// The whole lines `text` completes. The memo's last line has no line break after it: it counts once a look
    /// passes with nothing new.
    fn add(&mut self, text: &str) -> Vec<String> {
        if text.is_empty() {
            let last = std::mem::take(&mut self.partial);
            return if last.trim().is_empty() { Vec::new() } else { vec![last] };
        }
        self.partial.push_str(text);
        let mut lines: Vec<String> = self.partial.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        self.partial = lines.pop().unwrap_or_default();
        lines
    }
}

/// Run `job` in `profile` until its pilot says it finished and it has closed. Returns the log it showed.
pub(super) fn drive(
    ctx: &StepContext,
    layout: &Layout,
    profile: &str,
    job: &Job,
    pilot: &mut dyn Pilot,
    tracker: &mut Tracker,
) -> Result<Vec<String>> {
    let dir = job.exe.parent().unwrap_or(Path::new(".")).to_path_buf();
    launch::run_in_mo2(layout, profile, &job.exe, &job.arguments)?;
    let result = watch(ctx, layout, job, &dir, pilot, tracker);
    // Whatever happened, nothing of the tool stays open.
    if result.is_err() {
        launch::close_program(&job.exe, Duration::from_secs(5));
        launch::end_programs(&dir, &HELPERS);
    } else {
        launch::close_program(&job.exe, CLOSE_WAIT);
    }
    let deadline = Instant::now() + MO2_EXIT_WAIT;
    while launch::mo2_running(layout) && Instant::now() < deadline {
        std::thread::sleep(POLL);
    }
    if launch::mo2_running(layout) {
        launch::close_mo2(layout, MO2_CLOSE_TIMEOUT);
    }
    result
}

fn watch(
    ctx: &StepContext,
    layout: &Layout,
    job: &Job,
    dir: &Path,
    pilot: &mut dyn Pilot,
    tracker: &mut Tracker,
) -> Result<Vec<String>> {
    let fail = |why: String| Err(Error::Other(format!("{}: {why}", job.name)));
    let started = Instant::now();
    let mut log: Vec<String> = Vec::new();
    let mut tail = MemoTail::default();
    let (mut seen, mut saving) = (false, false);
    let mut unknown: Option<(Window, Instant)> = None;
    let (mut moved, mut busy) = (Instant::now(), 0.0);
    loop {
        std::thread::sleep(POLL);
        if ctx.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let pids = launch::processes_of(&job.exe);
        if pids.is_empty() {
            if saving {
                return Ok(log);
            }
            if seen {
                return fail(format!("it closed before it finished{}", last_words(&log)));
            }
            if started.elapsed() > MO2_START && !launch::mo2_running(layout) {
                return fail("Mod Organizer 2 closed without starting it".into());
            }
            if started.elapsed() > START_TIMEOUT {
                return fail("Mod Organizer 2 didn't start it. A question may be waiting in its window".into());
            }
            continue;
        }
        if !seen {
            seen = true;
            moved = Instant::now();
        }
        // The player can use the PC meanwhile. DynDOLOD puts itself and its helpers back to normal, so this is said
        // again each time.
        let helpers = launch::programs_in(dir, &HELPERS);
        pids.iter().chain(&helpers).for_each(|&pid| winui::below_normal_priority(pid));
        let windows = winui::windows(&pids);
        let lines = tail.read_new(&windows);
        let next = pilot.look(&Look { windows: &windows, lines: &lines }, tracker);
        tracker.save(ctx);
        let quiet = lines.is_empty();
        log.extend(lines);
        match next {
            Next::Wait => {}
            Next::Finished => return Ok(log),
            Next::Saving => saving = true,
            Next::Failed(why) => return fail(why),
        }

        match windows.iter().find(|w| !pilot.knows(w)) {
            None => unknown = None,
            Some(w) => match &unknown {
                Some((before, since)) if before.handle == w.handle => {
                    if since.elapsed() > UNKNOWN_WAIT {
                        return fail(format!(
                            "it asked something Sovngarde doesn't know: {}{}",
                            says(w),
                            last_words(&log)
                        ));
                    }
                }
                _ => unknown = Some((w.clone(), Instant::now())),
            },
        }

        let now = launch::busy_seconds(&pids) + launch::busy_seconds(&helpers);
        // A helper that ends takes its time away with it: any change counts.
        if !quiet || (now - busy).abs() > 1.0 {
            (moved, busy) = (Instant::now(), now);
        } else if moved.elapsed() > STUCK {
            return fail(format!("it did nothing for {} minutes{}", STUCK.as_secs() / 60, last_words(&log)));
        }
    }
}

/// A window's title and words, on one line.
fn says(window: &Window) -> String {
    let mut parts = vec![window.title.trim().to_string()];
    parts.extend(
        winui::controls(window.handle).into_iter().map(|c| c.text.split_whitespace().collect::<Vec<_>>().join(" ")),
    );
    parts.retain(|p| !p.is_empty());
    parts.dedup();
    let text: String = parts.join(" | ").chars().take(400).collect();
    format!("\"{text}\" ({})", window.class)
}

/// The end of the log, for an error: that's where these tools say what went wrong.
fn last_words(log: &[String]) -> String {
    let lines: Vec<&str> = log.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let text = lines[lines.len().saturating_sub(4)..].join(" / ");
    let skip = text.chars().count().saturating_sub(500);
    format!(". Its last words: {}", text.chars().skip(skip).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_counts_without_its_line_break() {
        let mut tail = MemoTail::default();
        assert_eq!(tail.add("one\r\ntw"), ["one"]);
        assert_eq!(tail.add("o\r\nLOD generation done."), ["two"]);
        assert_eq!(tail.add(""), ["LOD generation done."]);
        assert!(tail.add("").is_empty());
    }

    #[test]
    fn an_error_ends_with_the_tools_last_words() {
        assert_eq!(last_words(&[]), "");
        let log: Vec<String> = ["one", "", "two", "three", "four", "Error: five"].map(String::from).to_vec();
        assert_eq!(last_words(&log), ". Its last words: two / three / four / Error: five");
    }
}
