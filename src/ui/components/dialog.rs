//! Modal dialog component: clears its rectangle, draws a focused panel and
//! hands the inner area to the caller's content closure.

use super::panel::panel;
use crate::ui::{layout, theme::Theme};
use ratatui::{layout::Rect, widgets::Clear, Frame};

/// Draw a modal dialog centred in `area` with the unified focus ring.
/// Returns the inner content rectangle.
pub fn render_dialog<F>(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    focused: bool,
    draw: F,
) -> Rect
where
    F: FnOnce(&mut Frame, Rect),
{
    let rect = layout::modal(area);
    if rect.width == 0 || rect.height == 0 {
        return rect;
    }
    frame.render_widget(Clear, rect);
    let block = panel(theme, title, focused);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    draw(frame, inner);
    inner
}
