//! Artwork / hero illustration component for the playback detail page.
//!
//! zmuse deliberately does not cache cover images (low footprint), so the
//! detail page shows a themed vinyl-record illustration in a framed card.

use super::panel::panel;
use crate::ui::layout::centered;
use crate::ui::theme::{Theme, SPACE_1};
use ratatui::{
    layout::{Alignment, Rect},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Vinyl record glyphs; each string is narrow (single-cell) so mixed CJK
/// terminals keep alignment.
const ART_LINES: [&str; 9] = [
    "  ▄▄█████▄▄  ",
    " ▄█▀▀▀▀▀▀▀█▄ ",
    " █▀  ▄▄▄  ▀█ ",
    " █  ▄█▀█▄  █ ",
    " █  █ ◉ █  █ ",
    " █  ▀█▄█▀  █ ",
    " █▄  ▀▀▀  ▄█ ",
    " ▀█▄▄▄▄▄▄▄█▀ ",
    "  ▀▀█████▀▀  ",
];

/// Draw the framed record illustration inside `area`.
pub fn render_artwork(frame: &mut Frame, area: Rect, theme: &Theme, title: &str, playing: bool) {
    if area.width < 12 || area.height < 4 {
        return;
    }
    let block = panel(theme, " 专辑封面 ", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let line_count = ART_LINES.len().min(inner.height as usize);
    let start_line = (ART_LINES.len() - line_count) / 2;
    let block_h = line_count as u16;
    let rect = centered(inner, inner.width, block_h);
    for (offset, art) in ART_LINES[start_line..start_line + line_count]
        .iter()
        .enumerate()
    {
        let y = rect.y + offset as u16;
        if y >= inner.bottom() {
            break;
        }
        let is_center = start_line + offset == 4;
        let style = if is_center && playing {
            theme.playing()
        } else if art.contains('█') {
            theme.artwork()
        } else {
            theme.artwork_groove()
        };
        let line = Line::from(Span::styled((*art).to_string(), style)).alignment(Alignment::Center);
        frame.render_widget(Paragraph::new(line), Rect::new(inner.x, y, inner.width, 1));
    }
    if inner.height > block_h as u16 + SPACE_1 as u16 && !title.is_empty() {
        let y = rect.y + block_h;
        let clipped = crate::interaction::keymap::truncate_to_width(
            title,
            inner.width.saturating_sub(2) as usize,
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(clipped, theme.muted())))
                .alignment(Alignment::Center),
            Rect::new(inner.x, y, inner.width, 1),
        );
    }
}
