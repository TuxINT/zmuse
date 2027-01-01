//! Persistent "now playing" side pane for wide terminals (shown on library
//! pages while browsing). Gives the player a Folia-like focus on the current
//! track: title/artist, live mirrored spectrum, progress, transport state and
//! synced lyrics — everything visible without switching pages.

use super::empty::render_empty;
use super::lyrics::render_lyrics;
use super::panel::panel;
use super::progress::progress_bar;
use super::spectrum::render_spectrum;
use super::status_bar::fmt_ms;
use crate::domain::Track;
use crate::interaction::{keymap, state::AppState};
use crate::ui::layout;
use crate::ui::theme::{Theme, SPECTRUM_ROWS_PANE};
use ratatui::{
    layout::{Alignment, Constraint, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

fn duration_ms(state: &AppState, track: &Track) -> Option<u64> {
    state
        .playback
        .duration_ms
        .or_else(|| track.duration_secs.map(|secs| secs * 1000))
}

pub fn render_now_pane(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel(theme, "♪ 正在播放", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(track) = state.current_track_ref() else {
        render_empty(
            frame,
            inner,
            theme,
            "♪",
            "没有正在播放的曲目",
            "Enter 播放 · Space 暂停",
        );
        return;
    };
    if inner.width == 0 || inner.height < 10 {
        return;
    }
    // Fixed rows: chips, title, subtitle, gap, spectrum, gap, progress,
    // controls, divider. The rest is synced lyrics.
    let spectrum_h = (inner.height.saturating_sub(12)).clamp(2, SPECTRUM_ROWS_PANE);
    let [chips, title, subtitle, gap1, spectrum, gap2, progress, controls, divider, lyrics] =
        layout::vstack(
            inner,
            [
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(spectrum_h),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(0),
            ],
        );
    let _ = (gap1, gap2);
    let width = inner.width as usize;
    let clip = |text: &str| keymap::truncate_to_width(text, width);

    // Chips: quality, favourite, playback state.
    let mut chip_spans = vec![Span::styled(
        format!(" {} ", track.quality_label()),
        theme.chip(),
    )];
    if state
        .current_track()
        .map(|index| state.is_favorite(index))
        .unwrap_or(false)
    {
        chip_spans.push(Span::raw(" "));
        chip_spans.push(Span::styled(" ♥ ".to_string(), theme.heart()));
    }
    chip_spans.push(Span::raw(" "));
    let (state_label, state_style) = if state.playback.playing {
        (" ▶ 播放中 ", theme.playing())
    } else if state.playback.loaded {
        (" ⏸ 已暂停 ", theme.muted())
    } else {
        (" ■ 已停止 ", theme.muted())
    };
    chip_spans.push(Span::styled(state_label.to_string(), state_style));
    frame.render_widget(Paragraph::new(Line::from(chip_spans)), chips);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            clip(&track.title),
            theme.strong().add_modifier(Modifier::BOLD),
        ))),
        title,
    );
    let subtitle_text = format!("{}  ·  {}", track.artist_display(), track.album_display());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            clip(&subtitle_text),
            theme.muted(),
        ))),
        subtitle,
    );

    render_spectrum(
        frame,
        spectrum,
        &state.playback.waveform,
        state.playback.playing,
        theme,
    );

    // Progress with knob + elapsed / total.
    let total = duration_ms(state, track);
    let ratio = match (state.playback.position_ms, total) {
        (position, Some(duration)) if duration > 0 => {
            (position as f64 / duration as f64).clamp(0.0, 1.0)
        }
        _ => 0.0,
    };
    let time_label = format!(
        "{} / {}",
        fmt_ms(state.playback.position_ms),
        fmt_ms(total.unwrap_or(0))
    );
    let label_w = (time_label.chars().count() as u16).min(progress.width);
    let [bar_area, time_area] =
        layout::hstack(progress, [Constraint::Min(0), Constraint::Length(label_w)]);
    frame.render_widget(
        Paragraph::new(progress_bar(ratio, bar_area.width as usize, theme)),
        bar_area,
    );
    frame.render_widget(
        Paragraph::new(
            Line::from(Span::styled(time_label, theme.muted())).alignment(Alignment::Right),
        ),
        time_area,
    );

    // Transport glyphs + mode state.
    let play_glyph = if state.playback.playing { "⏸" } else { "▶" };
    let controls_line = Line::from(vec![
        Span::styled("⏮  ".to_string(), theme.muted()),
        Span::styled(format!("{play_glyph}  "), theme.playing()),
        Span::styled("⏭".to_string(), theme.muted()),
        Span::styled(
            clip(&format!(
                "  随机 {} · 循环 {} · 音量 {}%",
                if state.settings.shuffle { "开" } else { "关" },
                state.settings.repeat.label(),
                state.settings.volume
            )),
            theme.subtle(),
        ),
    ]);
    frame.render_widget(Paragraph::new(controls_line), controls);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "─".repeat(width),
            theme.progress_rest(),
        ))),
        divider,
    );

    render_lyrics(frame, lyrics, state, theme);
}
