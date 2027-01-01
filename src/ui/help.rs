//! Help overlay, rendered directly from `keymap::help_lines()` inside the
//! shared modal dialog component. There is no hand-written key list in this
//! module or anywhere else in the UI.

use super::{components::dialog, theme::Theme};
use crate::interaction::{
    keymap::{self, HelpLine},
    state::AppState,
};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub const KEY_COL_WIDTH: usize = 22;

pub fn render_help(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let all = keymap::help_lines();
    dialog::render_dialog(
        frame,
        area,
        theme,
        "? 键位帮助 · 由键位表自动生成",
        true,
        |frame, inner| {
            let height = inner.height as usize;
            let max_scroll = all.len().saturating_sub(height);
            let scroll = state.help_scroll.min(max_scroll);

            let lines: Vec<Line> = all
                .into_iter()
                .skip(scroll)
                .take(height)
                .map(|entry| match entry {
                    HelpLine::Section(title) => {
                        Line::from(Span::styled(format!("── {title} ──"), theme.accent_bold()))
                    }
                    HelpLine::Row { keys, text } => {
                        let keys_display = keymap::truncate_to_width(&keys, KEY_COL_WIDTH);
                        let padding = KEY_COL_WIDTH.saturating_sub(keys_display.width());
                        let available = (inner.width as usize).saturating_sub(KEY_COL_WIDTH + 2);
                        let text_display = keymap::truncate_to_width(&text, available.max(8));
                        Line::from(vec![
                            Span::styled(
                                format!("{keys_display}{}", " ".repeat(padding)),
                                theme.accent_bold(),
                            ),
                            Span::raw("  "),
                            Span::styled(text_display, theme.muted()),
                        ])
                    }
                })
                .collect();

            frame.render_widget(Paragraph::new(lines), inner);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_column_width_leaves_room_for_descriptions() {
        assert!(KEY_COL_WIDTH >= 16 && KEY_COL_WIDTH <= 30);
    }
}
