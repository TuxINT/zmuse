//! Header status bar and footer transport/hint bar components.

use super::input::input_style;
use super::nav::tab_spans;
use crate::interaction::state::{AppState, Mode};
use crate::ui::theme::{Theme, SPACE_1};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};

/// Top bar: accent brand pill, navigation tab strip (full on wide terminals,
/// active tab only on compact ones), mode badge, search/filter indicator,
/// status message and error.
pub fn render_header(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    frame.render_widget(Block::default().style(theme.panel()), area);
    let wide = area.width >= crate::ui::theme::FULL_TABS_MIN_WIDTH;
    let mut spans = vec![
        Span::styled(" ♪ zmuse ".to_string(), theme.badge()),
        Span::raw(" "),
    ];
    spans.extend(tab_spans(state, theme, wide));
    spans.push(Span::raw("  "));
    spans.push(Span::styled(
        format!("[{}]", state.mode.badge()),
        theme.chip(),
    ));
    if state.mode == Mode::Search {
        // Focused input: ground fill + accent caret.
        spans.push(Span::styled(
            format!(" /{}▌ ", state.query),
            input_style(theme, true),
        ));
    } else if !state.query.is_empty() {
        spans.push(Span::styled(
            format!(" 过滤:{} ", state.query),
            theme.chip(),
        ));
    }
    spans.push(Span::raw(" "));
    spans.push(Span::styled(state.status.clone(), theme.muted()));
    if let Some(error) = &state.playback.error {
        spans.push(Span::styled(format!("  ✖ {error}"), theme.error()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Format milliseconds as `mm:ss`.
pub fn fmt_ms(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, (ms % 60_000) / 1000)
}

/// One-row footer: the keymap-derived contextual hints. The persistent
/// now-playing summary and progress bar live in the deck above the body.
pub fn render_footer(frame: &mut Frame, area: Rect, theme: &Theme, hints: &str) {
    frame.render_widget(Block::default().style(theme.panel()), area);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{}{hints}", " ".repeat(SPACE_1)),
            theme.muted(),
        ))),
        area,
    );
}
