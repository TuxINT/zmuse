//! Thin vertical scrollbar for overflowing lists/tables (inspired by rmpc,
//! gitui and lazygit). One column wide, placed inside the panel's inner right
//! edge; the thumb scales with `viewport / len`.

use crate::ui::scroll::Viewport;
use crate::ui::theme::Theme;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Whether a list of `len` rows overflows a viewport of `height` rows and
/// therefore needs one column reserved for the scrollbar.
pub fn reserve(len: usize, height: usize) -> u16 {
    if len > height.max(1) {
        1
    } else {
        0
    }
}

/// Thumb `(start, size)` in row units for a track of `track_h` cells.
pub fn thumb(top: usize, len: usize, viewport_h: usize, track_h: usize) -> (usize, usize) {
    let track_h = track_h.max(1);
    if len <= viewport_h.max(1) || len == 0 {
        return (0, 0);
    }
    let max_top = len.saturating_sub(viewport_h.max(1));
    let size = ((track_h * viewport_h.max(1)) / len).max(1).min(track_h);
    let max_start = track_h - size;
    let start = if max_top == 0 {
        0
    } else {
        (top.min(max_top) * max_start) / max_top
    };
    (start, size)
}

/// Draw the scrollbar into `area` (normally 1 column wide, one row per
/// visible list row). Does nothing when the list fits.
pub fn render_scrollbar(
    frame: &mut Frame,
    area: Rect,
    viewport: Viewport,
    len: usize,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 || len <= viewport.count.max(1) {
        return;
    }
    let track_h = area.height as usize;
    let (thumb_start, thumb_size) = thumb(viewport.top, len, viewport.count, track_h);
    let mut lines: Vec<Line> = Vec::with_capacity(track_h);
    for row in 0..track_h {
        if row >= thumb_start && row < thumb_start + thumb_size {
            lines.push(Line::from(Span::styled(
                "┃".to_string(),
                theme.scrollbar_thumb(),
            )));
        } else {
            lines.push(Line::from(Span::styled(
                "│".to_string(),
                theme.scrollbar_track(),
            )));
        }
    }
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_only_when_list_overflows() {
        assert_eq!(reserve(30, 10), 1);
        assert_eq!(reserve(10, 10), 0);
        assert_eq!(reserve(5, 10), 0);
        assert_eq!(reserve(5, 0), 1);
    }

    #[test]
    fn thumb_is_proportional_and_stays_inside_the_track() {
        for len in [21usize, 100, 1000] {
            for height in [1usize, 5, 20] {
                for top in [0usize, 1, len / 2, len] {
                    let (start, size) = thumb(top, len, height, height);
                    assert!(size >= 1 && size <= height, "size={size}");
                    assert!(start + size <= height, "start={start} size={size}");
                }
            }
        }
        // At the top the thumb sits at row 0; at the bottom it ends at the
        // end of the track.
        let (s0, sz) = thumb(0, 100, 10, 10);
        assert_eq!(s0, 0);
        let (s1, sz1) = thumb(90, 100, 10, 10);
        assert_eq!(sz1, sz);
        assert_eq!(s1 + sz1, 10);
        // Long lists keep at least one row of thumb.
        let (_, tiny) = thumb(0, 100_000, 10, 10);
        assert_eq!(tiny, 1);
    }
}
