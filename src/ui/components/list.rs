//! Virtualized list component.
//!
//! Only rows inside the viewport window are requested from the row builder
//! and painted, so a 100_000-row list costs the same per frame as a 10-row
//! list. Selection is shown with two independent signals (row background +
//! leading marker) so it survives mono / 16-colour terminals.

use super::panel::panel;
use super::scrollbar;
use crate::ui::scroll::Viewport;
use crate::ui::theme::{Theme, SELECT_MARK};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub struct ListSpec {
    pub title: String,
    pub focused: bool,
    pub len: usize,
    pub sel: usize,
}

/// Render a virtual list inside its own panel; `row(index, selected)` is
/// called only for visible rows. Returns the painted viewport.
pub fn render_list<F>(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    spec: ListSpec,
    row: F,
) -> Viewport
where
    F: FnMut(usize, bool) -> Line<'static>,
{
    let block = panel(theme, spec.title, spec.focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    render_rows(frame, inner, theme, spec.len, spec.sel, row)
}

/// Render virtual rows into an already-framed area (used when the caller
/// owns the outer panel, e.g. the settings screen). Returns the viewport.
pub fn render_rows<F>(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    len: usize,
    sel: usize,
    mut row: F,
) -> Viewport
where
    F: FnMut(usize, bool) -> Line<'static>,
{
    let viewport = Viewport::new(sel, len, area.height as usize);
    let sb = scrollbar::reserve(len, area.height as usize);
    let data_w = area.width.saturating_sub(sb);
    for (offset, index) in viewport.range().enumerate() {
        let y = area.y + offset as u16;
        if y >= area.bottom() {
            break;
        }
        let selected = index == sel;
        let row_area = Rect::new(area.x, y, data_w, 1);
        let base = if selected {
            theme.row_focus()
        } else if index % 2 == 1 {
            theme.row_alt()
        } else {
            theme.panel()
        };
        frame.buffer_mut().set_style(row_area, base);
        frame.render_widget(Paragraph::new(row(index, selected)), row_area);
    }
    if sb > 0 {
        scrollbar::render_scrollbar(
            frame,
            Rect::new(area.x + data_w, area.y, 1, area.height),
            viewport,
            len,
            theme,
        );
    }
    viewport
}

/// Leading selection/list marker used by every list-like component.
pub fn marker_span(theme: &Theme, selected: bool, current: bool) -> Span<'static> {
    if selected {
        Span::styled(format!("{SELECT_MARK} "), theme.selected_marker())
    } else if current {
        Span::styled("♪ ".to_string(), theme.playing())
    } else {
        Span::raw("  ")
    }
}
