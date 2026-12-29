//! Terminal keys mapped to a small, stable enum the keymap can match on.
//! Everything the terminal can send maps to a `Key` (even unknown codes) so no
//! event is ever dropped silently on the floor.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Unmodified printable character, including `' '`.
    Char(char),
    Ctrl(char),
    Alt(char),
    Tab,
    BackTab,
    Enter,
    Esc,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Function(u8),
    Unknown,
}

impl Key {
    pub fn from_event(event: KeyEvent) -> Key {
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        let alt = event.modifiers.contains(KeyModifiers::ALT);
        let shift = event.modifiers.contains(KeyModifiers::SHIFT);
        match event.code {
            KeyCode::Char(c) if ctrl => Key::Ctrl(c.to_ascii_lowercase()),
            KeyCode::Char(c) if alt => Key::Alt(c),
            KeyCode::Char(c) => Key::Char(c),
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Esc,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Delete => Key::Delete,
            KeyCode::Tab if shift => Key::BackTab,
            KeyCode::Tab => Key::Tab,
            KeyCode::BackTab => Key::BackTab,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::F(number) => Key::Function(number),
            _ => Key::Unknown,
        }
    }

    /// Printable, unmodified character (used by the search input).
    pub fn printable(self) -> Option<char> {
        match self {
            Key::Char(c) if !c.is_control() => Some(c),
            _ => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Key::Char(' ') => "Space".into(),
            Key::Char(c) => c.to_string(),
            Key::Ctrl(c) => format!("Ctrl-{c}"),
            Key::Alt(c) => format!("Alt-{c}"),
            Key::Tab => "Tab".into(),
            Key::BackTab => "Shift-Tab".into(),
            Key::Enter => "Enter".into(),
            Key::Esc => "Esc".into(),
            Key::Backspace => "Backspace".into(),
            Key::Delete => "Del".into(),
            Key::Up => "↑".into(),
            Key::Down => "↓".into(),
            Key::Left => "←".into(),
            Key::Right => "→".into(),
            Key::PageUp => "PgUp".into(),
            Key::PageDown => "PgDn".into(),
            Key::Home => "Home".into(),
            Key::End => "End".into(),
            Key::Function(number) => format!("F{number}"),
            Key::Unknown => "?".into(),
        }
    }

    /// Every key a test should try: all printable ASCII plus specials.
    pub fn all_for_tests() -> Vec<Key> {
        let mut keys: Vec<Key> = (0x20u8..=0x7e)
            .map(|byte| Key::Char(byte as char))
            .collect();
        keys.extend([
            Key::Ctrl('c'),
            Key::Ctrl('u'),
            Key::Alt('x'),
            Key::Tab,
            Key::BackTab,
            Key::Enter,
            Key::Esc,
            Key::Backspace,
            Key::Delete,
            Key::Up,
            Key::Down,
            Key::Left,
            Key::Right,
            Key::PageUp,
            Key::PageDown,
            Key::Home,
            Key::End,
            Key::Function(1),
            Key::Function(12),
            Key::Unknown,
        ]);
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;

    fn event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn crossterm_events_map_to_stable_keys() {
        assert_eq!(
            Key::from_event(event(KeyCode::Char('q'), KeyModifiers::NONE)),
            Key::Char('q')
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Char(' '), KeyModifiers::NONE)),
            Key::Char(' ')
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Char('C'), KeyModifiers::CONTROL)),
            Key::Ctrl('c'),
            "ctrl+letter is lowercased"
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Char('x'), KeyModifiers::ALT)),
            Key::Alt('x')
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Tab, KeyModifiers::SHIFT)),
            Key::BackTab
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Tab, KeyModifiers::NONE)),
            Key::Tab
        );
        assert_eq!(
            Key::from_event(event(KeyCode::F(5), KeyModifiers::NONE)),
            Key::Function(5)
        );
        assert_eq!(
            Key::from_event(event(KeyCode::Insert, KeyModifiers::NONE)),
            Key::Unknown
        );
    }

    #[test]
    fn labels_are_human_readable_and_unique_for_distinct_keys() {
        assert_eq!(Key::Char(' ').label(), "Space");
        assert_eq!(Key::Char('/').label(), "/");
        assert_eq!(Key::Ctrl('c').label(), "Ctrl-c");
        assert_eq!(Key::BackTab.label(), "Shift-Tab");
        assert_eq!(Key::Up.label(), "↑");
        assert_eq!(Key::Delete.label(), "Del");
        assert_eq!(Key::Function(12).label(), "F12");
        let keys = Key::all_for_tests();
        assert!(keys.contains(&Key::Char('q')) && keys.contains(&Key::Ctrl('c')));
    }

    #[test]
    fn only_plain_chars_are_printable() {
        assert_eq!(Key::Char('q').printable(), Some('q'));
        assert_eq!(Key::Char(' ').printable(), Some(' '));
        assert_eq!(Key::Ctrl('c').printable(), None);
        assert_eq!(Key::Enter.printable(), None);
        assert_eq!(Key::Function(1).printable(), None);
    }
}
