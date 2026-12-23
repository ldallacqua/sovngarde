//! Other programs' windows, read and pressed with window messages (`crate::lod`): the screen and the mouse stay the
//! player's, and the window can sit on any monitor, behind anything.
//!
//! xLODGen, TexGen and DynDOLOD are Delphi programs with no autorun switch. Their controls answer the plain Windows
//! messages: a button is pressed with `BM_CLICK`, a list is read with `LB_GETTEXT`, a memo with `WM_GETTEXT`. Every
//! message that waits for an answer has a time limit, so a program that hangs never hangs Sovngarde.

/// A visible top-level window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub handle: isize,
    pub class: String,
    pub title: String,
}

/// A control inside a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub handle: isize,
    pub class: String,
    pub text: String,
    /// It shows, and takes input.
    pub usable: bool,
}

impl Control {
    /// A button whose face says `text` ("&Start" and "Start" are the same).
    pub fn is_button(&self, text: &str) -> bool {
        self.class.to_ascii_lowercase().contains("button") && plain(&self.text).eq_ignore_ascii_case(text)
    }
}

/// A caption without its keyboard shortcut mark.
fn plain(text: &str) -> String {
    text.replace('&', "").trim().to_string()
}

/// xLODGen's memos answer a Unicode read with the text in the PC's own code page: one byte per character, packed in
/// the first half of the buffer. Their bytes, or None for real UTF-16, which has no zero inside.
fn packed_bytes(units: &[u16]) -> Option<Vec<u8>> {
    let half = units.len().div_ceil(2);
    (units.len() > 1 && units[half..].iter().all(|&u| u == 0))
        .then(|| units[..half].iter().flat_map(|u| u.to_le_bytes()).take(units.len()).collect())
}

pub use win::{below_normal_priority, confirm, controls, items, memo_from, press, toggle, windows};

/// The usable button `text` of a window's controls.
pub fn button<'a>(controls: &'a [Control], text: &str) -> Option<&'a Control> {
    controls.iter().find(|c| c.usable && c.is_button(text))
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
    use windows_sys::Win32::System::Threading::{
        BELOW_NORMAL_PRIORITY_CLASS, OpenProcess, PROCESS_SET_INFORMATION, SetPriorityClass,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, CB_GETCOUNT, CB_GETLBTEXT, EnumChildWindows, EnumWindows, GetClassNameW, GetWindowThreadProcessId,
        IDOK, IsWindowVisible, LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, PostMessageW, SMTO_ABORTIFHUNG,
        SendMessageTimeoutW, WM_CHAR, WM_GETTEXT, WM_GETTEXTLENGTH,
    };
    use windows_sys::core::BOOL;

    use super::{Control, Window, packed_bytes};

    /// A program that doesn't answer in this time is taken as silent.
    const ANSWER_MS: u32 = 2_000;

    fn send(handle: isize, message: u32, w: WPARAM, l: LPARAM) -> Option<isize> {
        let mut answer = 0usize;
        // SAFETY: `answer` is a valid out pointer; `l` is 0 or a buffer the caller keeps alive for this call.
        let sent =
            unsafe { SendMessageTimeoutW(handle as HWND, message, w, l, SMTO_ABORTIFHUNG, ANSWER_MS, &mut answer) };
        (sent != 0).then_some(answer as isize)
    }

    /// The text a message writes into a buffer (`WM_GETTEXT`, `LB_GETTEXT`, `CB_GETLBTEXT`: Windows copies it
    /// between the processes).
    fn read(handle: isize, message: u32, w: WPARAM, room: usize) -> String {
        let mut buffer = vec![0u16; room];
        let len = send(handle, message, w, buffer.as_mut_ptr() as LPARAM).unwrap_or(0).max(0) as usize;
        String::from_utf16_lossy(&buffer[..len.min(room)])
    }

    fn text(handle: isize) -> String {
        let len = send(handle, WM_GETTEXTLENGTH, 0, 0).unwrap_or(0).max(0) as usize;
        if len == 0 { String::new() } else { read(handle, WM_GETTEXT, len + 1, len + 2) }
    }

    fn class(hwnd: HWND) -> String {
        let mut buffer = [0u16; 256];
        // SAFETY: the buffer's length is passed in.
        let len = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..len.max(0) as usize])
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` is the list passed to EnumWindows or EnumChildWindows below, alive for the call.
        unsafe { (*(lparam as *mut Vec<HWND>)).push(hwnd) };
        1
    }

    /// The visible top-level windows of these processes, the front one first.
    pub fn windows(pids: &[u32]) -> Vec<Window> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: the callback writes only into `all`.
        unsafe { EnumWindows(Some(collect), &mut all as *mut Vec<HWND> as LPARAM) };
        all.into_iter()
            .filter(|&hwnd| {
                let mut pid = 0;
                // SAFETY: plain reads of a window's properties; a window that just closed answers 0.
                unsafe {
                    GetWindowThreadProcessId(hwnd, &mut pid);
                    pids.contains(&pid) && IsWindowVisible(hwnd) != 0
                }
            })
            .map(|hwnd| Window { handle: hwnd as isize, class: class(hwnd), title: text(hwnd as isize) })
            .collect()
    }

    /// Every control inside a window. A memo's text is left out ([`memo_from`] reads it): it can be megabytes.
    pub fn controls(window: isize) -> Vec<Control> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: the callback writes only into `all`.
        unsafe { EnumChildWindows(window as HWND, Some(collect), &mut all as *mut Vec<HWND> as LPARAM) };
        all.into_iter()
            .map(|hwnd| {
                let class = class(hwnd);
                let text = if class == "TMemo" { String::new() } else { text(hwnd as isize) };
                // SAFETY: plain reads of a window's properties.
                let usable = unsafe { IsWindowVisible(hwnd) != 0 && IsWindowEnabled(hwnd) != 0 };
                Control { handle: hwnd as isize, class, text, usable }
            })
            .collect()
    }

    /// What a memo says from character `from` on, and where it ends now. None when it doesn't answer.
    pub fn memo_from(memo: isize, from: usize) -> Option<(String, usize)> {
        let len = send(memo, WM_GETTEXTLENGTH, 0, 0)?.max(0) as usize;
        if len <= from {
            return Some((String::new(), len));
        }
        let mut buffer = vec![0u16; len + 2];
        let got = send(memo, WM_GETTEXT, len + 1, buffer.as_mut_ptr() as LPARAM)?.max(0) as usize;
        let got = got.min(len + 1);
        let new = from.min(got)..got;
        let text = match packed_bytes(&buffer[..got]) {
            Some(bytes) => from_code_page(&bytes[new]),
            None => String::from_utf16_lossy(&buffer[new]),
        };
        Some((text, got))
    }

    fn from_code_page(bytes: &[u8]) -> String {
        if bytes.is_empty() {
            return String::new();
        }
        let mut wide = vec![0u16; bytes.len()];
        // SAFETY: both lengths are passed in; no code page gives more UTF-16 units than bytes.
        let len = unsafe {
            MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), bytes.len() as i32, wide.as_mut_ptr(), wide.len() as i32)
        };
        String::from_utf16_lossy(&wide[..len.max(0) as usize])
    }

    /// Press a button, or tick a box. Posted, not sent: a press that opens a box would only answer when it closes.
    pub fn press(control: isize) {
        // SAFETY: a posted message to a window that just closed is ignored.
        unsafe { PostMessageW(control as HWND, BM_CLICK, 0, 0) };
    }

    /// Answer a message box with OK, the way Windows' task dialogs take it (`TDM_CLICK_BUTTON`): pressing the button
    /// itself does nothing while the box isn't in front.
    pub fn confirm(window: isize) {
        const TDM_CLICK_BUTTON: u32 = 0x400 + 102;
        // SAFETY: as in `press`.
        unsafe { PostMessageW(window as HWND, TDM_CLICK_BUTTON, IDOK as usize, 0) };
    }

    /// The lines of a list (a `ListBox`, or Delphi's `TCheckListBox`) or of a drop-down.
    pub fn items(control: isize) -> Vec<String> {
        let combo = class(control as HWND).to_ascii_lowercase().contains("combo");
        let (count, line) = if combo { (CB_GETCOUNT, CB_GETLBTEXT) } else { (LB_GETCOUNT, LB_GETTEXT) };
        let count = send(control, count, 0, 0).unwrap_or(0).max(0) as usize;
        (0..count).map(|i| read(control, line, i, 1024)).collect()
    }

    /// Switch the tick of line `index` of a `TCheckListBox`: select it and press the space bar. The control doesn't
    /// say which lines are ticked.
    pub fn toggle(list: isize, index: usize) {
        send(list, LB_SETCURSEL, index, 0);
        // Sent, so the next line isn't selected before this one's tick changes.
        send(list, WM_CHAR, 32, 1);
    }

    /// Hours of work must not slow down what the player does meanwhile. Programs it starts later inherit this.
    pub fn below_normal_priority(pid: u32) {
        // SAFETY: the process handle is checked and closed.
        unsafe {
            let process = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
            if !process.is_null() {
                SetPriorityClass(process, BELOW_NORMAL_PRIORITY_CLASS);
                CloseHandle(process);
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    use super::{Control, Window};

    pub fn windows(_: &[u32]) -> Vec<Window> {
        Vec::new()
    }
    pub fn controls(_: isize) -> Vec<Control> {
        Vec::new()
    }
    pub fn memo_from(_: isize, _: usize) -> Option<(String, usize)> {
        None
    }
    pub fn press(_: isize) {}
    pub fn confirm(_: isize) {}
    pub fn items(_: isize) -> Vec<String> {
        Vec::new()
    }
    pub fn toggle(_: isize, _: usize) {}
    pub fn below_normal_priority(_: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(class: &str, text: &str, usable: bool) -> Control {
        Control { handle: 1, class: class.into(), text: text.into(), usable }
    }

    #[test]
    fn a_memo_that_answers_in_bytes_is_told_from_utf16() {
        let text = "LOD generation done.";
        let mut packed: Vec<u16> =
            text.as_bytes().chunks(2).map(|b| u16::from_le_bytes([b[0], *b.get(1).unwrap_or(&0)])).collect();
        packed.resize(text.len(), 0);
        assert_eq!(packed_bytes(&packed).as_deref(), Some(text.as_bytes()));
        assert_eq!(packed_bytes(&text.encode_utf16().collect::<Vec<_>>()), None);
        assert_eq!(packed_bytes(&[]), None);
    }

    #[test]
    fn buttons_are_found_by_their_words() {
        let all = [
            control("TEdit", "Start", true),
            control("TButton", "&Start", false),
            control("Button", "Exit TexGen", true),
            control("TButton", "Save, Zip and Exit", true),
            control("TButton", "&Start", true),
        ];
        assert_eq!(button(&all, "Start"), Some(&all[4]));
        assert_eq!(button(&all, "exit texgen"), Some(&all[2]));
        assert_eq!(button(&all, "Save and Exit"), None);
    }
}
