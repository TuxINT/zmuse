//! Table component built on ratatui's `Table`, driven by pre-sliced virtual
//! rows (the view only builds rows inside the viewport).

use crate::ui::theme::Theme;
use ratatui::{
    layout::{Constraint, Rect},
    style::Style,
    widgets::{Block, Row, Table, TableState},
    Frame,
};

pub struct TableSpec<'a> {
    pub block: Block<'a>,
    pub header: Option<Row<'a>>,
    pub widths: Vec<Constraint>,
    pub spacing: u16,
    pub rows: Vec<Row<'a>>,
    /// Index of the selected row inside `rows` (already offset by `top`).
    pub selected: Option<usize>,
}

pub fn render_table(frame: &mut Frame, area: Rect, theme: &Theme, spec: TableSpec<'_>) {
    let mut state = TableState::default();
    state.select(spec.selected);
    let mut table = Table::new(spec.rows, spec.widths)
        .block(spec.block)
        .column_spacing(spec.spacing)
        .row_highlight_style(theme.row_focus());
    if let Some(header) = spec.header {
        table = table.header(
            header.style(
                Style::default()
                    .patch(theme.muted())
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ),
        );
    }
    frame.render_stateful_widget(table, area, &mut state);
}
