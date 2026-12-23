//! The message boxes TexGen and DynDOLOD share. Both end in one: "Exit TexGen", "Save and Exit". Only buttons named
//! here are ever pressed.

use std::path::Path;

use crate::winui::{self, Control, Window};

/// The class of every message box.
const CLASS: &str = "#32770";

/// What one of their message boxes is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MessageBox {
    /// "PBR textures detected": read about Community Shaders. It shows at every start, and OK is its only button.
    Notice,
    /// The last one, with its buttons. The log says whether the work went well.
    End,
}

/// None for a box Sovngarde doesn't know, and for any other window.
pub(super) fn known(window: &Window, exit: &str) -> Option<MessageBox> {
    if window.class != CLASS { None } else { kind(&winui::controls(window.handle), exit) }
}

fn kind(controls: &[Control], exit: &str) -> Option<MessageBox> {
    let buttons: Vec<&str> = controls.iter().filter(|c| c.class == "Button").map(|c| c.text.as_str()).collect();
    if buttons.contains(&exit) {
        return Some(MessageBox::End);
    }
    let notice = controls.iter().any(|c| c.text.contains("/Mods/Community-Shaders\">Community Shaders"));
    (buttons == ["OK"] && notice).then_some(MessageBox::Notice)
}

/// Press a box's button. Asked again at the next look when the box is still there: a box that isn't in front may
/// ignore the first press.
pub(super) fn answer(window: &Window, button: &str) {
    if button == "OK" {
        winui::confirm(window.handle);
    } else if let Some(button) = winui::button(&winui::controls(window.handle), button) {
        winui::press(button.handle);
    }
}

/// The options window must show the output folder it was given: a folder these programs don't accept, they replace by
/// one of their own. Says what's wrong, if anything.
pub(super) fn wrong_output(controls: &[Control], output: &Path) -> Option<String> {
    let folder = |text: &str| text.trim().trim_end_matches('\\').to_lowercase();
    let wanted = folder(&output.to_string_lossy());
    let shown = controls.iter().filter(|c| c.class == "TEdit").map(|c| c.text.as_str()).find(|t| t.contains(":\\"));
    match shown {
        Some(text) if folder(text) == wanted => None,
        Some(text) => Some(format!("it wants to write to {text} instead of {}", output.display())),
        None => Some("its window doesn't show the output folder".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(class: &str, text: &str) -> Control {
        Control { handle: 1, class: class.into(), text: text.into(), usable: true }
    }

    #[test]
    fn another_output_folder_is_noticed() {
        let output = Path::new(r"C:\Tools\Output\Curation\TexGen");
        let shows = |text: &str| wrong_output(&[control("TEdit", "0.65"), control("TEdit", text)], output);
        assert_eq!(shows(r"C:\Tools\Output\Curation\TexGen\"), None);
        assert!(shows(r"C:\Tools\DynDOLOD\TexGen_Output\").unwrap().contains("TexGen_Output"));
        assert!(wrong_output(&[], output).is_some());
    }

    #[test]
    fn only_the_boxes_seen_in_the_lab_are_known() {
        let words = "Make sure to read <a href=\"https://dyndolod.info/Mods/Community-Shaders\">Community Shaders</a>.";
        let notice = [control("SysLink", words), control("Button", "OK")];
        assert_eq!(kind(&notice, "Exit TexGen"), Some(MessageBox::Notice));
        let end = ["Exit TexGen", "Zip and Exit", "Check log", "Restart"].map(|b| control("Button", b));
        assert_eq!(kind(&end, "Exit TexGen"), Some(MessageBox::End));
        // The notice's words with a choice to make, and a plain OK about something else.
        let choice = [control("SysLink", words), control("Button", "OK"), control("Button", "Cancel")];
        assert_eq!(kind(&choice, "Exit TexGen"), None);
        assert_eq!(kind(&[control("SysLink", "Disk full"), control("Button", "OK")], "Exit TexGen"), None);
    }
}
