//! Progress bar component (shared by footer and detail page).

use crate::ui::theme::Theme;
use ratatui::text::{Line, Span};

/// Thin progress bar of exactly `width` cells: filled `━`, rest `─`.
pub fn progress_line(ratio: f64, width: usize, theme: &Theme) -> Line<'static> {
    let width = width.max(1);
    let filled = ((width as f64 * ratio.clamp(0.0, 1.0)).round() as usize).min(width);
    Line::from(vec![
        Span::styled("━".repeat(filled), theme.progress_played()),
        Span::styled("─".repeat(width - filled), theme.progress_rest()),
    ])
}

/// Detail-page progress bar with a knob at the playback position. Always
/// occupies exactly `width` cells.
pub fn progress_bar(ratio: f64, width: usize, theme: &Theme) -> Line<'static> {
    let width = width.max(1);
    if width < 3 {
        return progress_line(ratio, width, theme);
    }
    let track = width - 1;
    let filled = ((track as f64 * ratio.clamp(0.0, 1.0)).round() as usize).min(track);
    let rest = track - filled;
    Line::from(vec![
        Span::styled("━".repeat(filled), theme.progress_played()),
        Span::styled("●", theme.progress_knob()),
        Span::styled("─".repeat(rest), theme.progress_rest()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{Capability, Palette};

    #[test]
    fn progress_line_fills_the_requested_width_in_all_cases() {
        let theme = Theme::with_capability(Palette::Mono, Capability::Mono);
        for ratio in [-1.0, 0.0, 0.25, 0.5, 1.0, 2.0] {
            let line = progress_line(ratio, 40, &theme);
            let text: String = line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect();
            assert_eq!(text.chars().count(), 40, "ratio={ratio}");
        }
        let full: String = progress_line(1.0, 10, &theme)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(full, "━━━━━━━━━━");
        let empty: String = progress_line(0.0, 10, &theme)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(empty, "──────────");
    }

    #[test]
    fn knob_bar_keeps_exact_width_and_one_knob() {
        let theme = Theme::new(Palette::Dark);
        for ratio in [0.0, 0.33, 0.5, 1.0] {
            for width in [3usize, 20, 61] {
                let text: String = progress_bar(ratio, width, &theme)
                    .spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect();
                assert_eq!(text.chars().count(), width, "ratio={ratio} width={width}");
                assert_eq!(text.matches('●').count(), 1);
            }
        }
    }
}
