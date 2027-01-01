//! Persistent now-playing deck: a 2-row band directly under the header that
//! is visible on every screen (like rmpc's header, ncspot's statusbar and
//! spotify-player's playback window).
//!
//! row 1: transport chip · track title · artist · album · quality/favourite
//!        chips · right-aligned queue / volume / shuffle / repeat state
//! row 2: progress bar with knob · elapsed / total time

use super::progress::{progress_bar, progress_line};
use super::status_bar::fmt_ms;
use crate::interaction::state::AppState;
use crate::ui::layout;
use crate::ui::theme::{Theme, SPACE_1};
use ratatui::{
    layout::{Alignment, Constraint, Rect},
    text::{Line, Span},
    widgets::{Block, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

fn duration_ms(state: &AppState) -> Option<u64> {
    state.playback.duration_ms.or_else(|| {
        state
            .current_track_ref()
            .and_then(|track| track.duration_secs.map(|secs| secs * 1000))
    })
}

pub fn render_deck(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.width == 0 || area.height < 2 {
        return;
    }
    frame.render_widget(Block::default().style(theme.deck()), area);
    let [row1, row2] = layout::vstack(area, [Constraint::Length(1), Constraint::Length(1)]);
    render_info_row(frame, row1, state, theme);
    render_progress_row(frame, row2, state, theme);
}

fn render_info_row(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    // Right side: queue position + volume always; shuffle/repeat only when
    // the terminal is wide enough for the full transport state.
    let compact = area.width < crate::ui::theme::SIDEBAR_MIN_WIDTH;
    let clip = |text: &str, max: usize| crate::interaction::keymap::truncate_to_width(text, max);
    let mut meta_parts: Vec<String> = Vec::new();
    if let Some(position) = state.queue_pos {
        meta_parts.push(format!("队列 {}/{}", position + 1, state.queue.len()));
    }
    meta_parts.push(format!("音量 {}%", state.settings.volume));
    if !compact {
        meta_parts.push(format!(
            "随机 {}",
            if state.settings.shuffle { "开" } else { "关" }
        ));
        meta_parts.push(format!("循环 {}", state.settings.repeat.label()));
    }
    let meta = clip(
        &meta_parts.join("  "),
        area.width.saturating_sub(16) as usize,
    );
    let meta_w = (meta.width() as u16 + 2).min(area.width);
    let [left, right] = layout::hstack(area, [Constraint::Min(0), Constraint::Length(meta_w)]);

    let total_w = left.width as usize;
    let mut budget = total_w;
    let (icon, icon_style) = if state.playback.playing {
        (" ▶ ", theme.badge())
    } else if state.playback.loaded {
        (" ⏸ ", theme.chip())
    } else {
        (" ■ ", theme.chip())
    };
    let mut spans: Vec<Span<'static>> = Vec::new();
    // " ⏸ " chip + one separating space.
    let prefix_w = icon.width() + 1;
    spans.push(Span::raw(" ".to_string()));
    spans.push(Span::styled(icon.to_string(), icon_style));
    spans.push(Span::raw(" ".to_string()));
    budget = budget.saturating_sub(prefix_w);

    match state.current_track_ref() {
        Some(track) => {
            let title = clip(&track.title, budget);
            budget = budget.saturating_sub(title.width());
            spans.push(Span::styled(title, theme.strong()));

            let artist = track.artist_display().to_string();
            if !artist.is_empty() && budget > 6 {
                let sep = " — ";
                let artist = clip(&artist, budget.saturating_sub(sep.width()));
                budget = budget.saturating_sub(sep.width() + artist.width());
                spans.push(Span::styled(sep.to_string(), theme.subtle()));
                spans.push(Span::styled(artist, theme.muted()));
            }
            let album = track.album_display().to_string();
            if !album.is_empty() && album != "未知专辑" && budget > 6 {
                let sep = " · ";
                let album = clip(&album, budget.saturating_sub(sep.width()));
                budget = budget.saturating_sub(sep.width() + album.width());
                spans.push(Span::styled(sep.to_string(), theme.subtle()));
                spans.push(Span::styled(album, theme.muted()));
            }
            let quality = if compact {
                track.quality_label()
            } else {
                format!(" {} ", track.quality_label())
            };
            let gap = if compact { 1 } else { 0 };
            if budget >= quality.width() + gap {
                if gap > 0 {
                    spans.push(Span::raw(" ".to_string()));
                }
                budget = budget.saturating_sub(quality.width() + gap);
                spans.push(Span::styled(quality, theme.chip()));
            }
            if state
                .current_track()
                .map(|index| state.is_favorite(index))
                .unwrap_or(false)
                && budget >= 4
            {
                spans.push(Span::styled(" ♥ ".to_string(), theme.heart()));
            }
        }
        None => {
            let idle = clip("未播放  在歌曲页按 Enter 开始播放", budget);
            spans.push(Span::styled("未播放".to_string(), theme.muted()));
            let hint = idle.strip_prefix("未播放").unwrap_or("");
            if !hint.is_empty() {
                spans.push(Span::styled(hint.to_string(), theme.subtle()));
            }
        }
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), left);
    frame.render_widget(
        Paragraph::new(
            Line::from(Span::styled(format!("{meta} "), theme.subtle()))
                .alignment(Alignment::Right),
        ),
        right,
    );
}

fn render_progress_row(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.width < 8 {
        return;
    }
    let total = duration_ms(state);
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
    let label_w = (time_label.width() as u16).min(area.width);
    let [_, bar_area, time_area, _] = layout::hstack(
        area,
        [
            Constraint::Length(SPACE_1 as u16),
            Constraint::Min(0),
            Constraint::Length(label_w),
            Constraint::Length(SPACE_1 as u16),
        ],
    );
    let bar = if state.current_track_ref().is_some() {
        progress_bar(ratio, bar_area.width as usize, theme)
    } else {
        progress_line(0.0, bar_area.width as usize, theme)
    };
    frame.render_widget(Paragraph::new(bar), bar_area);
    frame.render_widget(
        Paragraph::new(
            Line::from(Span::styled(time_label, theme.muted())).alignment(Alignment::Right),
        ),
        time_area,
    );
}
