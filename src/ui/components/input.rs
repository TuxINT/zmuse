//! Text input component shared by the search bar and the settings inline
//! editor. Focus is always visible: ground fill + accent caret.

use crate::ui::theme::{Theme, INPUT_CARET};
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Style for an input's value: focused inputs get a ground fill + accent text.
pub fn input_style(theme: &Theme, focused: bool) -> Style {
    if focused {
        theme.input_focused()
    } else {
        theme.chip()
    }
}

/// One-line text input: label + value + caret (only while focused).
pub fn input_line(theme: &Theme, label: &str, value: &str, focused: bool) -> Line<'static> {
    let label_style = if focused {
        theme.focus_title()
    } else {
        theme.strong()
    };
    let mut spans = vec![
        Span::styled(label.to_string(), label_style),
        Span::styled(format!(" {value} "), input_style(theme, focused)),
    ];
    if focused {
        spans.push(Span::styled(INPUT_CARET.to_string(), theme.input_focused()));
    }
    Line::from(spans)
}

/// Paint a single-line input into `area`.
pub fn render_input(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    label: &str,
    value: &str,
    focused: bool,
) {
    frame.render_widget(
        Paragraph::new(input_line(theme, label, value, focused)),
        area,
    );
}
