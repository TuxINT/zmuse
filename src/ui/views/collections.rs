//! Albums and artists collection views (virtualized lists).

use crate::interaction::state::{AppState, Screen};
use crate::ui::components::{
    empty,
    list::{marker_span, render_list, ListSpec},
    panel::panel,
};
use crate::ui::focus::FocusModel;
use crate::ui::theme::Theme;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme, focus: FocusModel) {
    match state.screen {
        Screen::Albums => render_albums(frame, area, state, theme, focus),
        Screen::Artists => render_artists(frame, area, state, theme, focus),
        _ => {}
    }
}

fn render_albums(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    focus: FocusModel,
) {
    let rows_data = state.album_rows();
    let focused = focus.content_focused();
    if rows_data.is_empty() {
        let message = if state.query.trim().is_empty() {
            "没有专辑".to_string()
        } else {
            format!("没有匹配「{}」的专辑", state.query.trim())
        };
        let block = panel(theme, "▦ 专辑（0 张）", focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        empty::render_empty(frame, inner, theme, "▦", &message, "按 1 回歌曲页找歌");
        return;
    }
    let sel = state.clamped_sel();
    render_list(
        frame,
        area,
        theme,
        ListSpec {
            title: format!("▦ 专辑（{} 张）", rows_data.len()),
            focused,
            len: rows_data.len(),
            sel,
        },
        |index, selected| {
            let row = &rows_data[index];
            Line::from(vec![
                marker_span(theme, selected, false),
                Span::styled(row.album.clone(), theme.strong()),
                Span::styled(format!("  ·  {}", row.artist), theme.muted()),
                Span::styled(format!("   {} 首", row.tracks), theme.subtle()),
            ])
        },
    );
}

fn render_artists(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    focus: FocusModel,
) {
    let rows_data = state.artist_rows();
    let focused = focus.content_focused();
    if rows_data.is_empty() {
        let message = if state.query.trim().is_empty() {
            "没有艺人".to_string()
        } else {
            format!("没有匹配「{}」的艺人", state.query.trim())
        };
        let block = panel(theme, "◉ 艺人（0 位）", focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        empty::render_empty(frame, inner, theme, "◉", &message, "按 1 回歌曲页找歌");
        return;
    }
    let sel = state.clamped_sel();
    render_list(
        frame,
        area,
        theme,
        ListSpec {
            title: format!("◉ 艺人（{} 位）", rows_data.len()),
            focused,
            len: rows_data.len(),
            sel,
        },
        |index, selected| {
            let row = &rows_data[index];
            Line::from(vec![
                marker_span(theme, selected, false),
                Span::styled(row.name.clone(), theme.strong()),
                Span::styled(
                    format!("   {} 首 · {} 张专辑", row.tracks, row.albums),
                    theme.subtle(),
                ),
            ])
        },
    );
}
