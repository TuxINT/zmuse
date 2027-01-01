//! Settings view: schema-driven list + detail/description panel, with the
//! inline text editor rendered through the shared input styling tokens.

use crate::interaction::{keymap, state::AppState};
use crate::ui::components::{
    empty,
    input::input_style,
    list::{marker_span, render_rows},
    panel::panel,
};
use crate::ui::focus::FocusModel;
use crate::ui::layout::vstack;
use crate::ui::theme::{Theme, INPUT_CARET};
use ratatui::{
    layout::{Constraint, Rect},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme, focus: FocusModel) {
    let block = panel(theme, "✦ 设置", focus.content_focused());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let fields = state.settings_registry.fields();
    if fields.is_empty() {
        empty::render_empty(frame, inner, theme, "✦", "没有可配置的设置项", "");
        return;
    }
    let selected = state.clamped_sel().min(fields.len() - 1);
    let desc_height = 3u16.min(inner.height);
    let [list_area, desc_area] =
        vstack(inner, [Constraint::Min(0), Constraint::Length(desc_height)]);

    render_rows(
        frame,
        list_area,
        theme,
        fields.len(),
        selected,
        |index, is_selected| {
            let field = &fields[index];
            let value = field.current_text(&state.settings);
            let value_style = if field.is_editable_text() {
                theme.chip()
            } else {
                theme.accent_bold()
            };
            let mut spans = vec![
                marker_span(theme, is_selected, false),
                Span::styled(format!("{:<4}", field.group.label()), theme.subtle()),
                Span::raw(" "),
                Span::styled(format!("{:<10}", field.label), theme.strong()),
                Span::raw(" "),
                Span::styled(format!(" {value} "), value_style),
            ];
            if field.plugin {
                spans.push(Span::raw(" "));
                spans.push(Span::styled(" 插件 ", theme.chip()));
            }
            Line::from(spans)
        },
    );

    // Description panel for the selected schema field: description, default +
    // input/range hint, and the live edit buffer when Mode::Edit is active.
    let field = &fields[selected];
    let width = desc_area.width as usize;
    let mut desc_lines = vec![
        Line::from(Span::styled(
            keymap::truncate_to_width(field.description, width),
            theme.text(),
        )),
        Line::from(Span::styled(
            keymap::truncate_to_width(
                &format!("默认 {} · {}", field.default_text, field.kind.hint()),
                width,
            ),
            theme.subtle(),
        )),
    ];
    if let Some(edit) = &state.editing {
        if edit.field_index == selected {
            let focused = focus.edit_focused();
            let mut spans = vec![
                Span::styled(
                    "编辑中：",
                    if focused {
                        theme.focus_title()
                    } else {
                        theme.strong()
                    },
                ),
                Span::styled(edit.buffer.clone(), input_style(theme, focused)),
            ];
            if focused {
                spans.push(Span::styled(INPUT_CARET, theme.input_focused()));
                spans.push(Span::styled(
                    "  Enter 保存 · Esc 取消 · Ctrl-u 清空",
                    theme.subtle(),
                ));
            }
            desc_lines.push(Line::from(spans));
        }
    }
    if desc_lines.len() < desc_height as usize {
        let hint = if field.is_editable_text() {
            "按 e 编辑文本 · Esc 返回 · ? 查看键位"
        } else {
            "←/→ 或 Enter 调整 · Esc 返回 · ? 查看键位"
        };
        desc_lines.push(Line::from(Span::styled(
            keymap::truncate_to_width(hint, width),
            theme.subtle(),
        )));
    }
    desc_lines.truncate(desc_height as usize);
    frame.render_widget(Paragraph::new(desc_lines), desc_area);
}
