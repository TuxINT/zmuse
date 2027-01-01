//! Playback queue view (virtualized list, no header row).

use super::tracks::fmt_secs;
use crate::interaction::state::AppState;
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
    let focused = focus.content_focused();
    if state.queue.is_empty() {
        let block = panel(theme, "≡ 队列（0 首）", focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        empty::render_empty(
            frame,
            inner,
            theme,
            "≡",
            "队列为空",
            "在曲目上按 Enter 播放，或按 a 入队",
        );
        return;
    }
    let sel = state.clamped_sel();
    render_list(
        frame,
        area,
        theme,
        ListSpec {
            title: format!("≡ 队列（{} 首）", state.queue.len()),
            focused,
            len: state.queue.len(),
            sel,
        },
        |position, selected| {
            let index = match state.queue.get(position) {
                Some(index) => *index,
                None => return Line::from(Span::raw("?")),
            };
            let track = match state.tracks.get(index) {
                Some(track) => track,
                None => return Line::from(Span::raw("?")),
            };
            let is_current = state.queue_pos == Some(position);
            let title_style = if is_current {
                theme.playing()
            } else {
                theme.strong()
            };
            Line::from(vec![
                marker_span(theme, selected, is_current),
                Span::styled(format!("{:>3}  ", position + 1), theme.subtle()),
                Span::styled(track.title.clone(), title_style),
                Span::styled(format!("  ·  {}", track.artist_display()), theme.muted()),
                Span::styled(
                    format!("   {}", fmt_secs(track.duration_secs)),
                    theme.subtle(),
                ),
            ])
        },
    );
}
