//! Synced lyrics component shared by the side now-playing pane and the full
//! playback detail page.

use super::empty::render_empty;
use crate::interaction::{keymap, state::AppState};
use crate::ui::theme::Theme;
use ratatui::{
    layout::{Alignment, Rect},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Draw the current lyric line (accent) with the surrounding lines faded by
/// distance. Keeps the current line roughly centred vertically.
pub fn render_lyrics(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    if state.lyrics.lines.is_empty() {
        if area.height >= 3 {
            render_empty(
                frame,
                area,
                theme,
                "·",
                "没有歌词",
                "在音频同目录放一个同名 .lrc 文件",
            );
        } else {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled("没有歌词", theme.subtle())))
                    .alignment(Alignment::Center),
                area,
            );
        }
        return;
    }
    let height = area.height as usize;
    let current = state.lyrics.current_index(state.playback.position_ms);
    let start = current
        .map(|index| index.saturating_sub(height / 3))
        .unwrap_or(0);
    let lines: Vec<Line> = state
        .lyrics
        .lines
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(index, line)| {
            let style = match current {
                Some(now) if index == now => theme.lyric_current(),
                Some(now) if index.abs_diff(now) <= 2 => theme.lyric_normal(),
                Some(_) => theme.subtle(),
                None => theme.lyric_normal(),
            };
            Line::from(Span::styled(
                keymap::truncate_to_width(&line.text, area.width as usize),
                style,
            ))
            .alignment(Alignment::Center)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}
