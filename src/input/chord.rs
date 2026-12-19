//! The keys a terminal keeps for the clipboard.
//!
//! Control and shift together produce nothing a program reads, so every terminal spares them for
//! copy and paste. The plain control chords stay with the program.

use zgui::prelude::Modifiers;
use zgui::vocab::{Key, KeyEvent};

/// What a clipboard chord asks for.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ClipboardChord {
    /// Put the selection on the clipboard.
    Copy,
    /// Send the clipboard to the program.
    Paste,
}

/// The clipboard chord `event` is under `modifiers`, when it is one.
///
/// Uses Command+C and Command+V on macOS, and Control+Shift+C and Control+Shift+V elsewhere.
pub fn clipboard_chord(event: &KeyEvent, modifiers: Modifiers) -> Option<ClipboardChord> {
    clipboard_chord_for_platform(event, modifiers, cfg!(target_os = "macos"))
}

fn clipboard_chord_for_platform(
    event: &KeyEvent,
    modifiers: Modifiers,
    macos: bool,
) -> Option<ClipboardChord> {
    let matches_modifiers = if macos {
        modifiers.meta() && !modifiers.control() && !modifiers.alt() && !modifiers.shift()
    } else {
        modifiers.control() && modifiers.shift() && !modifiers.alt() && !modifiers.meta()
    };
    if !matches_modifiers {
        return None;
    }
    let Key::Character(text) = &event.key_without_modifiers else {
        return None;
    };
    if text.eq_ignore_ascii_case("c") {
        Some(ClipboardChord::Copy)
    } else if text.eq_ignore_ascii_case("v") {
        Some(ClipboardChord::Paste)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use zgui::prelude::Modifiers;
    use zgui::vocab::KeyEvent;

    use super::{ClipboardChord, clipboard_chord_for_platform};

    fn letter(text: &str) -> KeyEvent {
        KeyEvent::character(text.to_owned())
    }

    #[test]
    fn control_shift_c_and_v_are_the_clipboard_off_macos() {
        let both = Modifiers::CONTROL | Modifiers::SHIFT;
        assert_eq!(
            clipboard_chord_for_platform(&letter("c"), both, false),
            Some(ClipboardChord::Copy)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("C"), both, false),
            Some(ClipboardChord::Copy)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("v"), both, false),
            Some(ClipboardChord::Paste)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("c"), Modifiers::META, false),
            None
        );
    }

    #[test]
    fn command_c_and_v_are_the_clipboard_on_macos() {
        assert_eq!(
            clipboard_chord_for_platform(&letter("c"), Modifiers::META, true),
            Some(ClipboardChord::Copy)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("C"), Modifiers::META, true),
            Some(ClipboardChord::Copy)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("v"), Modifiers::META, true),
            Some(ClipboardChord::Paste)
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("c"), Modifiers::META | Modifiers::SHIFT, true),
            None
        );
        assert_eq!(
            clipboard_chord_for_platform(
                &letter("c"),
                Modifiers::CONTROL | Modifiers::SHIFT,
                true
            ),
            None
        );
    }

    #[test]
    fn plain_control_stays_with_the_program() {
        assert_eq!(
            clipboard_chord_for_platform(&letter("c"), Modifiers::CONTROL, false),
            None
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("v"), Modifiers::CONTROL, false),
            None
        );
        assert_eq!(
            clipboard_chord_for_platform(&letter("x"), Modifiers::CONTROL | Modifiers::SHIFT, false),
            None
        );
    }
}
