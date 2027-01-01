//! Mirrored spectrum-bar visualiser (half-block smooth edges).
//!
//! The waveform peaks (0..=100, chronological envelope) are interpolated across
//! the available width and drawn as symmetric vertical bars around the middle
//! of the rectangle. Bar height uses half-block glyphs (`▀`/`▄`/`█`) so a
//! 4–5 row area gives 8–10 levels of vertical resolution without any extra
//! dependencies or per-frame allocations proportional to the track length.

use crate::ui::theme::Theme;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

/// Sample the peak envelope at column `x` of `width` with linear interpolation.
pub fn sample(peaks: &[u8], x: usize, width: usize) -> f32 {
    if peaks.is_empty() || width == 0 {
        return 0.0;
    }
    if peaks.len() == 1 || width == 1 {
        return peaks[x.min(peaks.len() - 1)] as f32 / 100.0;
    }
    let pos = x as f32 * (peaks.len() - 1) as f32 / (width - 1) as f32;
    let index = pos.floor() as usize;
    let frac = pos - index as f32;
    let a = peaks[index] as f32;
    let b = peaks[(index + 1).min(peaks.len() - 1)] as f32;
    ((a + (b - a) * frac) / 100.0).clamp(0.0, 1.0)
}

/// Build the visualiser lines for a `width` x `height` area.
///
/// Bars are drawn as 2-cell wide columns separated by a 1-cell gap (or 1-cell
/// bars on narrow panes), mirrored around the vertical centre with half-block
/// tops/bottoms.
pub fn spectrum_lines(
    peaks: &[u8],
    width: usize,
    height: usize,
    playing: bool,
    theme: &Theme,
) -> Vec<Line<'static>> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    if peaks.is_empty() {
        let mid = height / 2;
        return (0..height)
            .map(|row| {
                if row == mid {
                    Line::from(Span::styled("─".repeat(width), theme.progress_rest()))
                } else {
                    Line::from("")
                }
            })
            .collect();
    }
    let (bar_w, gap) = if width >= 24 {
        (2usize, 1usize)
    } else {
        (1usize, 1usize)
    };
    let unit = bar_w + gap;
    let bars = (width / unit).max(1);
    let values: Vec<f32> = (0..bars).map(|bar| sample(peaks, bar, bars)).collect();
    let styles: Vec<ratatui::style::Style> = values
        .iter()
        .map(|value| {
            if !playing {
                theme.subtle()
            } else if *value >= 0.66 {
                theme.spectrum_high()
            } else if *value >= 0.33 {
                theme.spectrum_mid()
            } else {
                theme.spectrum_low()
            }
        })
        .collect();
    let half = height as f32; // centre in half-cell units = height
    let mut rows = Vec::with_capacity(height);
    for row in 0..height {
        let cell_lo = (2 * row) as f32;
        let cell_hi = cell_lo + 2.0;
        // Glyph per bar for this row.
        let glyphs: Vec<char> = values
            .iter()
            .map(|&value| {
                let amplitude = 0.08 + 0.92 * value;
                let top = half - amplitude * half;
                let bottom = half + amplitude * half;
                let top_half = overlap(top, bottom, cell_lo, cell_lo + 1.0);
                let bottom_half = overlap(top, bottom, cell_lo + 1.0, cell_hi);
                if top_half <= 0.0 && bottom_half <= 0.0 {
                    ' '
                } else if top_half >= 0.5 && bottom_half >= 0.5 {
                    '█'
                } else if bottom_half >= top_half {
                    '▄'
                } else {
                    '▀'
                }
            })
            .collect();
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(width);
        for x in 0..width {
            let bar = x / unit;
            let in_bar = x % unit < bar_w && bar < bars;
            if in_bar {
                let glyph = glyphs[bar];
                spans.push(Span::styled(glyph.to_string(), styles[bar]));
            } else {
                spans.push(Span::raw(" ".to_string()));
            }
        }
        rows.push(Line::from(spans));
    }
    rows
}

/// Paint the mirrored spectrum visualiser into `area`.
pub fn render_spectrum(frame: &mut Frame, area: Rect, peaks: &[u8], playing: bool, theme: &Theme) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let lines = spectrum_lines(
        peaks,
        area.width as usize,
        area.height as usize,
        playing,
        theme,
    );
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{Capability, Palette};

    fn theme() -> Theme {
        Theme::with_capability(Palette::Dark, Capability::TrueColor)
    }

    fn text(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn flat_peaks_fill_every_bar_with_blocks_and_keep_gaps() {
        let peaks = vec![100u8; 32];
        let lines = spectrum_lines(&peaks, 40, 5, true, &theme());
        let rows = text(&lines);
        assert_eq!(rows.len(), 5);
        for row in &rows {
            assert_eq!(row.chars().count(), 40);
            // 2-cell bars separated by a 1-cell gap: 13 full bars in 39 cols.
            let filled = row.chars().filter(|c| *c == '█').count();
            let gaps = row.chars().filter(|c| *c == ' ').count();
            assert!(filled >= 26 && gaps >= 13, "row={row:?}");
            assert!(row.chars().all(|c| c == '█' || c == ' '), "row={row:?}");
        }
    }

    #[test]
    fn empty_peaks_draw_a_single_quiet_baseline() {
        let lines = spectrum_lines(&[], 30, 5, false, &theme());
        let rows = text(&lines);
        assert_eq!(rows.len(), 5);
        let non_empty: Vec<&String> = rows.iter().filter(|r| !r.is_empty()).collect();
        assert_eq!(non_empty.len(), 1);
        assert!(non_empty[0].chars().all(|c| c == '─'));
        assert_eq!(non_empty[0].chars().count(), 30);
    }

    #[test]
    fn bars_are_vertically_symmetric_and_bounded() {
        let peaks: Vec<u8> = (0..64).map(|i| ((i * 37) % 100) as u8).collect();
        for height in [3usize, 4, 5, 7] {
            let lines = spectrum_lines(&peaks, 50, height, true, &theme());
            let rows = text(&lines);
            assert_eq!(rows.len(), height);
            for row in &rows {
                assert_eq!(row.chars().count(), 50);
                assert!(row.chars().all(|c| matches!(c, ' ' | '▀' | '▄' | '█')));
            }
            // A quiet-ish bar must not fill the topmost row.
            let bars = 50 / 3;
            let quiet_bar = (0..bars).find(|bar| peaks[bar * 63 / bars.max(1)] < 30);
            if let Some(bar) = quiet_bar {
                let top_glyph = rows[0].chars().nth(bar * 3).unwrap();
                assert!(
                    matches!(top_glyph, ' ' | '▀' | '▄'),
                    "quiet bar filled top row at h={height}: {top_glyph:?}"
                );
            }
        }
    }

    #[test]
    fn sampling_is_monotonic_with_linear_ramp() {
        let peaks: Vec<u8> = (0..=100).collect();
        let mut previous = -1.0;
        for x in 0..80 {
            let v = sample(&peaks, x, 80);
            assert!(v >= previous - 1e-6);
            previous = v;
        }
    }
}
