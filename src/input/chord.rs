//! The keys a terminal keeps for the clipboard.
//!
//! Control and shift together produce nothing a program reads, so every terminal spares them for
//! copy and paste. The plain control chords stay with the program.

use zgui::prelude::Modifiers;
use zgui::vocab::{Key, KeyEvent, NamedKey};

/// What a clipboard chord asks for.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ClipboardChord {
    /// Put the selection on the clipboard.
    Copy,
    /// Send the clipboard to the program.
    Paste,
}

/// What a terminal action chord asks for.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TerminalChord {
    /// Select all text in the scrollback and viewport.
    SelectAll,
    /// Clear the screen and scrollback history.
    Clear,
}

/// The clipboard chord `event` is under `modifiers`, when it is one.
///
/// Matches dedicated Copy/Paste keys on every platform, Command+C and Command+V on macOS, and
/// Control+Shift+C and Control+Shift+V elsewhere.
pub fn clipboard_chord(event: &KeyEvent, modifiers: Modifiers) -> Option<ClipboardChord> {
    clipboard_chord_for_platform(event, modifiers, cfg!(target_os = "macos"))
}

fn clipboard_chord_for_platform(
    event: &KeyEvent,
    modifiers: Modifiers,
    macos: bool,
) -> Option<ClipboardChord> {
    if modifiers == Modifiers::NONE {
        match event.key {
            Key::Named(NamedKey::Copy) => return Some(ClipboardChord::Copy),
            Key::Named(NamedKey::Paste) => return Some(ClipboardChord::Paste),
            _ => {}
        }
    }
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

/// The terminal action chord `event` is under `modifiers`, when it is one.
///
/// Matches Command+A and Command+K on macOS, and Control+Shift+A elsewhere.
pub fn terminal_chord(event: &KeyEvent, modifiers: Modifiers) -> Option<TerminalChord> {
    terminal_chord_for_platform(event, modifiers, cfg!(target_os = "macos"))
}

fn terminal_chord_for_platform(
    event: &KeyEvent,
    modifiers: Modifiers,
    macos: bool,
) -> Option<TerminalChord> {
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
    if text.eq_ignore_ascii_case("a") {
        Some(TerminalChord::SelectAll)
    } else if macos && text.eq_ignore_ascii_case("k") {
        Some(TerminalChord::Clear)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use zgui::prelude::Modifiers;
    use zgui::vocab::KeyEvent;

    use super::{
        ClipboardChord, TerminalChord, clipboard_chord_for_platform, terminal_chord_for_platform,
    };
    use zgui::vocab::{NamedKey, PhysicalKey};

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

    #[test]
    fn named_copy_and_paste_keys_match_without_modifiers() {
        let copy = KeyEvent::named(NamedKey::Copy, PhysicalKey::Unidentified(0));
        let paste = KeyEvent::named(NamedKey::Paste, PhysicalKey::Unidentified(0));
        assert_eq!(
            clipboard_chord_for_platform(&copy, Modifiers::NONE, false),
            Some(ClipboardChord::Copy)
        );
        assert_eq!(
            clipboard_chord_for_platform(&paste, Modifiers::NONE, true),
            Some(ClipboardChord::Paste)
        );
        assert_eq!(
            clipboard_chord_for_platform(&copy, Modifiers::CONTROL, false),
            None
        );
    }

    #[test]
    fn select_all_and_macos_clear_chords_match() {
        assert_eq!(
            terminal_chord_for_platform(&letter("a"), Modifiers::META, true),
            Some(TerminalChord::SelectAll)
        );
        assert_eq!(
            terminal_chord_for_platform(&letter("k"), Modifiers::META, true),
            Some(TerminalChord::Clear)
        );
        assert_eq!(
            terminal_chord_for_platform(&letter("a"), Modifiers::CONTROL | Modifiers::SHIFT, false),
            Some(TerminalChord::SelectAll)
        );
        assert_eq!(
            terminal_chord_for_platform(&letter("k"), Modifiers::CONTROL | Modifiers::SHIFT, false),
            None
        );
        assert_eq!(
            terminal_chord_for_platform(&letter("a"), Modifiers::CONTROL, false),
            None
        );
    }
}
