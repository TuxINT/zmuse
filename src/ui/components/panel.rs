//! Panel component: the single bordered surface used by every view. The focus
//! ring is drawn here (border colour + title glyph) so no view can forget it.

use crate::ui::theme::{Theme, FOCUS_MARK};
use ratatui::{
    text::Span,
    widgets::{Block, BorderType},
};

/// Bordered panel with optional focus ring.
pub fn panel(theme: &Theme, title: impl Into<String>, focused: bool) -> Block<'static> {
    let title = title.into();
    let (border_style, title_style, text) = if focused {
        (
            theme.focus_border(),
            theme.focus_title(),
            format!(" {FOCUS_MARK} {title} "),
        )
    } else {
        (theme.border(), theme.title(), format!(" {title} "))
    };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .style(theme.panel())
        .title(Span::styled(text, title_style))
}

/// Borderless panel used where an outer shell already provides the frame.
pub fn plain_panel(theme: &Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
        .style(theme.panel())
}
