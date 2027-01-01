//! Empty-state component: icon + primary message + secondary guidance, centred
//! from layout tokens.

use crate::ui::layout::centered;
use crate::ui::theme::{Theme, SPACE_2};
use ratatui::{
    layout::Alignment,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render_empty(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    icon: &str,
    title: &str,
    subtitle: &str,
) {
    let height = 3 + SPACE_2 as u16;
    let rect = centered(area, area.width, height.min(area.height));
    let lines = vec![
        Line::from(Span::styled(icon.to_string(), theme.accent_bold()))
            .alignment(Alignment::Center),
        Line::from(Span::styled(title.to_string(), theme.text())).alignment(Alignment::Center),
        Line::from(Span::styled(subtitle.to_string(), theme.muted())).alignment(Alignment::Center),
    ];
    frame.render_widget(Paragraph::new(lines), rect);
}
