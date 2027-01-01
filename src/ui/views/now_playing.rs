//! Playback detail page: Folia-inspired immersive stage built from shared
//! layout primitives and components.
//!
//! Wide layout: framed record artwork + info column on top, a full-width
//! mirrored spectrum visualiser, a divider, then centred synced lyrics.
//! Compact layouts stack info → spectrum → lyrics in a single column.

use crate::domain::Track;
use crate::interaction::{keymap, state::AppState};
use crate::ui::components::{
    artwork, empty, lyrics, panel::panel, progress::progress_bar, spectrum::render_spectrum,
    status_bar::fmt_ms,
};
use crate::ui::focus::FocusModel;
use crate::ui::layout;
use crate::ui::theme::{Theme, SPECTRUM_ROWS_DETAIL};
use ratatui::{
    layout::{Alignment, Constraint, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme, focus: FocusModel) {
    let block = panel(theme, "♪ 正在播放", focus.content_focused());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(track) = state.current_track_ref() else {
        empty::render_empty(
            frame,
            inner,
            theme,
            "♪",
            "没有正在播放的曲目",
            "在歌曲页按 Enter 开始播放",
        );
        return;
    };
    if inner.width == 0 || inner.height < 8 {
        return;
    }
    let compact = inner.width < 76 || inner.height < 24;
    if compact {
        let [info, spectrum, lyrics_area] = layout::vstack(
            inner,
            [
                Constraint::Length(6),
                Constraint::Length(3),
                Constraint::Min(0),
            ],
        );
        render_info(frame, info, state, track, theme, focus);
        render_spectrum(
            frame,
            spectrum,
            &state.playback.waveform,
            state.playback.playing,
            theme,
        );
        lyrics::render_lyrics(frame, lyrics_area, state, theme);
    } else {
        let hero_h = (inner.height * 38 / 100)
            .clamp(10, 14)
            .min(inner.height.saturating_sub(8));
        let [hero, spectrum, divider, lyrics_area] = layout::vstack(
            inner,
            [
                Constraint::Length(hero_h),
                Constraint::Length(SPECTRUM_ROWS_DETAIL),
                Constraint::Length(1),
                Constraint::Min(0),
            ],
        );
        let art_w = (hero_h * 2).clamp(22, 30).min(hero.width / 3);
        let [art, _gap, info] = layout::hstack(
            hero,
            [
                Constraint::Length(art_w),
                Constraint::Length(2),
                Constraint::Min(0),
            ],
        );
        artwork::render_artwork(
            frame,
            art,
            theme,
            track.album_display(),
            state.playback.playing,
        );
        render_info(frame, info, state, track, theme, focus);
        render_spectrum(
            frame,
            spectrum,
            &state.playback.waveform,
            state.playback.playing,
            theme,
        );
        if divider.width > 0 {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    "─".repeat(divider.width as usize),
                    theme.progress_rest(),
                ))),
                divider,
            );
        }
        lyrics::render_lyrics(frame, lyrics_area, state, theme);
    }
}

fn duration_ms(state: &AppState, track: &Track) -> Option<u64> {
    state
        .playback
        .duration_ms
        .or_else(|| track.duration_secs.map(|secs| secs * 1000))
}

fn render_info(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    track: &Track,
    theme: &Theme,
    focus: FocusModel,
) {
    if area.width == 0 || area.height < 3 {
        return;
    }
    const INFO_ROWS: u16 = 6;
    let block_h = INFO_ROWS.min(area.height);
    let offset = area.height.saturating_sub(block_h) / 2;
    let area = Rect::new(area.x, area.y + offset, area.width, block_h);
    let width = area.width as usize;
    let clip = |text: &str| keymap::truncate_to_width(text, width);
    let rows: [Rect; 6] = layout::vstack(
        area,
        [
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ],
    );

    // Overline with focus marker.
    let overline = if focus.content_focused() {
        format!("{} 正在播放", theme.focus_glyph())
    } else {
        "正在播放".to_string()
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            clip(&overline),
            theme.focus_title(),
        ))),
        rows[0],
    );

    // Title (primary hierarchy).
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            clip(&track.title),
            theme.strong().add_modifier(Modifier::BOLD),
        ))),
        rows[1],
    );

    // Artist · Album.
    let subtitle = format!("{}  ·  {}", track.artist_display(), track.album_display());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(clip(&subtitle), theme.muted()))),
        rows[2],
    );

    // Chips: format/quality, favourite, transport state.
    let mut chips = vec![Span::styled(
        format!(" {} ", track.quality_label()),
        theme.chip(),
    )];
    if state.is_favorite(state.current_track().unwrap_or(usize::MAX)) {
        chips.push(Span::raw("  "));
        chips.push(Span::styled(" ♥ 已收藏 ".to_string(), theme.heart()));
    }
    chips.push(Span::raw("  "));
    let (state_label, state_style) = if state.playback.playing {
        (" ▶ 播放中 ", theme.playing())
    } else if state.playback.loaded {
        (" ⏸ 已暂停 ", theme.muted())
    } else {
        (" ■ 已停止 ", theme.muted())
    };
    chips.push(Span::styled(state_label.to_string(), state_style));
    frame.render_widget(Paragraph::new(Line::from(chips)), rows[3]);

    // Progress bar with knob + elapsed/total.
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
    let label_w = (time_label.chars().count() as u16 + 1).min(rows[4].width);
    let [bar_area, time_area] =
        layout::hstack(rows[4], [Constraint::Min(0), Constraint::Length(label_w)]);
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

    // Transport / state line.
    let play_glyph = if state.playback.playing { "⏸" } else { "▶" };
    let mut transport = vec![
        Span::styled("⏮  ".to_string(), theme.muted()),
        Span::styled(format!("{play_glyph}  "), theme.playing()),
        Span::styled("⏭".to_string(), theme.muted()),
    ];
    let mut meta = format!(
        "    随机 {} · 循环 {} · 音量 {}%",
        if state.settings.shuffle { "开" } else { "关" },
        state.settings.repeat.label(),
        state.settings.volume
    );
    if let Some(position) = state.queue_pos {
        meta.push_str(&format!(" · 队列 {}/{}", position + 1, state.queue.len()));
    }
    transport.push(Span::styled(clip(&meta), theme.subtle()));
    frame.render_widget(Paragraph::new(Line::from(transport)), rows[5]);
}
