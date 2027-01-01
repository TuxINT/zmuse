//! First-run welcome configuration wizard — visual language borrowed from
//! Miyu's OOBE: full-screen themed background, sparse stars, a centred
//! content card (rounded, subtle border), a progress line built from theme
//! marks (`● ── ◉ ── ○`), pointer rows (`❯`) with a full-width focus ground,
//! ground-filled fields, and a faint centred keymap hint at the bottom.
//!
//! All colours/marks/metrics come from `theme.rs`; there are no literal
//! colours or hand-written key hints in this file.

use super::theme::{Oobe, Theme, MARKS, OOBE_FIGURE_MIN_WIDTH, OOBE_MAX_HEIGHT};
use crate::interaction::{
    keymap,
    onboarding::{OnboardingState, OnboardingStep},
    state::AppState,
};
use crate::settings_schema::FieldKind;
use ratatui::{
    layout::{Alignment, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
    Frame,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const FIELD_MUSIC_DIR: &str = "library.music_dir";
const FIELD_AUDIO_DEVICE: &str = "audio.device";
const FIELD_VOLUME: &str = "audio.volume";
const FIELD_SHUFFLE: &str = "playback.shuffle";
const FIELD_REPEAT: &str = "playback.repeat";
const FIELD_THEME: &str = "appearance.theme";

const STAR_POSITIONS: [(u16, u16); 16] = [
    (8, 12),
    (16, 34),
    (5, 66),
    (22, 80),
    (72, 14),
    (84, 30),
    (92, 52),
    (78, 74),
    (30, 9),
    (52, 16),
    (68, 8),
    (40, 88),
    (64, 86),
    (88, 84),
    (12, 86),
    (96, 68),
];

pub fn render_onboarding(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let Some(onboarding) = state.onboarding.as_ref() else {
        return;
    };
    if area.width == 0 || area.height == 0 {
        return;
    }
    let oobe = theme.oobe();
    let theme = &oobe;
    frame.render_widget(Block::default().style(theme.background()), area);
    let step = onboarding.step;

    // Top overline (brand + "first-run" context) and Miyu-style progress bar.
    let brand_y = area.y;
    let brand = Line::from(Span::styled("♪ zmuse · 首次配置", theme.faint()));
    frame.render_widget(
        Paragraph::new(brand).centered(),
        Rect::new(area.x, brand_y, area.width, 1),
    );
    let progress_y = area.y + 1;
    if area.height > 2 {
        // Keep one column of breathing room on each side, like Miyu's stage.
        let progress = progress_line(step, area.width.saturating_sub(2) as usize, theme);
        frame.render_widget(
            Paragraph::new(progress).centered(),
            Rect::new(area.x, progress_y, area.width, 1),
        );
    }

    // Bottom keymap-derived hint line (centred, faint).
    let hints_y = area.bottom().saturating_sub(2).max(area.y);
    let hint_text = keymap::hints(
        crate::interaction::state::Mode::Onboarding,
        state.screen,
        area.width.saturating_sub(4) as usize,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hint_text, theme.faint()))).centered(),
        Rect::new(area.x, hints_y, area.width, 1),
    );

    if area.height < 7 {
        return;
    }
    let body_top = area.y + 3;
    let body_bottom = hints_y.saturating_sub(1);
    if body_bottom <= body_top {
        return;
    }
    let body = Rect::new(area.x, body_top, area.width, body_bottom - body_top);

    // Miyu stage layout: figure column on wide terminals, content card in the
    // centre, both as one horizontally centred group; figure hides when narrow.
    let figure_w = 14u16;
    let gap = 4u16;
    let show_figure = area.width >= OOBE_FIGURE_MIN_WIDTH && body.height >= 9;
    // Declarative stage layout: centred group (optional figure + content
    // card), then the card hugs its content and centres vertically.
    let card_column = super::layout::oobe_card(area, show_figure, figure_w, gap);
    let outer_w = card_column.width;
    let group_x = if show_figure {
        card_column.x - figure_w - gap
    } else {
        card_column.x
    };
    let figure_rect = Rect::new(group_x, body.y, figure_w, body.height);

    // Build the content lines at the card's inner text width first, so the
    // card height hugs the content (capped by the stage height).
    let text_w = outer_w.saturating_sub(6).max(16) as usize;
    let lines = content_lines(state, onboarding, text_w, theme);
    let needed_h = (lines.len() as u16 + 4).max(8);
    let card_h = needed_h.min(body.height).min(OOBE_MAX_HEIGHT.max(8));
    let card_area = super::layout::centered(
        Rect::new(card_column.x, body.y, outer_w, body.height),
        outer_w,
        card_h,
    );

    // Sparse Miyu-style stars in the background, never under/adjacent to the
    // card, figure, progress or hint lines.
    draw_stars(
        frame,
        area,
        theme,
        card_area,
        if show_figure { Some(figure_rect) } else { None },
        hints_y,
    );
    if show_figure {
        draw_figure(frame, figure_rect, theme);
    }

    let card = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
        .style(theme.panel());
    let inner = card.inner(card_area);
    frame.render_widget(card, card_area);

    // 2-column padding inside the card; 1-row vertical padding when it fits,
    // otherwise let the content use the full inner height (small terminals).
    let inner_h = inner.height as usize;
    if inner.width <= 4 || inner_h == 0 {
        return;
    }
    let pad_y: u16 = if lines.len() + 2 > inner_h { 0 } else { 1 };
    let text_h = inner.height.saturating_sub(pad_y * 2);
    let text_area = Rect::new(inner.x + 2, inner.y + pad_y, inner.width - 4, text_h);
    let clipped: Vec<Line> = lines
        .into_iter()
        .take(text_h as usize)
        .map(fit_line)
        .collect();
    frame.render_widget(Paragraph::new(clipped), text_area);
}

fn near_rect(rect: Rect, x: u16, y: u16, pad_x: u16, pad_y: u16) -> bool {
    x + pad_x >= rect.x
        && x < rect.right() + pad_x
        && y + pad_y >= rect.y
        && y < rect.bottom() + pad_y
}

fn draw_stars(
    frame: &mut Frame,
    area: Rect,
    theme: &Oobe,
    card: Rect,
    figure: Option<Rect>,
    hints_y: u16,
) {
    let marks = MARKS.stars;
    if area.width < 50 || area.height < 14 {
        return;
    }
    for (index, (fx, fy)) in STAR_POSITIONS.iter().enumerate() {
        let x = area.x + (u32::from(area.width) * u32::from(*fx) / 100) as u16;
        let y = area.y + (u32::from(area.height) * u32::from(*fy) / 100) as u16;
        if x >= area.right() || y >= area.bottom() {
            continue;
        }
        if y <= area.y + 2 || y + 1 >= hints_y {
            continue;
        }
        if near_rect(card, x, y, 2, 0) {
            continue;
        }
        if let Some(fig) = figure {
            if near_rect(fig, x, y, 1, 0) {
                continue;
            }
        }
        let mark = marks[index % marks.len()];
        let style = if index % 5 == 0 {
            theme.accent()
        } else {
            theme.faint()
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(mark, style))),
            Rect::new(x, y, 1, 1),
        );
    }
}

fn draw_figure(frame: &mut Frame, rect: Rect, theme: &Oobe) {
    const ART: [&str; 7] = [
        "    .-~~-.    ",
        "  .'      '.  ",
        " /  ╭────╮  \\ ",
        "|   │ ♪  │   |",
        " \\  ╰────╯  / ",
        "  '.      .'  ",
        "    '-..-'    ",
    ];
    let top = rect.y + rect.height.saturating_sub(ART.len() as u16) / 2;
    for (row, text) in ART.iter().enumerate() {
        let style = match row {
            3 => theme.accent_bold(),
            0 | 6 => theme.faint(),
            _ => theme.muted(),
        };
        let line = Line::from(Span::styled(*text, style));
        frame.render_widget(
            Paragraph::new(line),
            Rect::new(rect.x, top + row as u16, rect.width, 1),
        );
    }
}

/// Miyu progress bar: `● 欢迎 ── ◉ 目录 ── ○ 输出 …`; gradually narrows the
/// connector, then drops names except the current step, when it does not fit.
fn progress_line(step: OnboardingStep, width: usize, theme: &Oobe) -> Line<'static> {
    let now = step.index();
    let names: Vec<&str> = OnboardingStep::ALL
        .iter()
        .map(|item| item.short_title())
        .collect();
    let wide = format!(" {}{} ", MARKS.rule, MARKS.rule);
    let narrow = format!(" {} ", MARKS.rule);
    // (separator, show all names, tighten "mark+name" spacing)
    let levels: [(&str, bool, bool); 4] = [
        (&wide, true, false),
        (&narrow, true, false),
        (&narrow, true, true),
        (&narrow, false, true),
    ];
    let mut candidates: Vec<Line> = Vec::new();
    for (gap, all_names, tight) in levels {
        let mut spans: Vec<Span> = Vec::new();
        for (index, name) in names.iter().enumerate() {
            if index > 0 {
                spans.push(Span::styled(gap.to_string(), theme.faint()));
            }
            let (mark, style) = match index.cmp(&now) {
                std::cmp::Ordering::Less => (MARKS.on, theme.step_done()),
                std::cmp::Ordering::Equal => (MARKS.now, theme.step_now()),
                std::cmp::Ordering::Greater => (MARKS.off, theme.step_todo()),
            };
            let text = if all_names || index == now {
                if tight {
                    format!("{mark}{name}")
                } else {
                    format!("{mark} {name}")
                }
            } else {
                mark.to_string()
            };
            spans.push(Span::styled(text, style));
        }
        let line = Line::from(spans);
        if line.width() <= width {
            return line;
        }
        candidates.push(line);
    }
    candidates.pop().unwrap_or_default()
}

fn fit_line(line: Line<'static>) -> Line<'static> {
    line
}

// ---------------------------------------------------------------------------
// Content builders (Miyu-style heading / note / row / field / action)
// ---------------------------------------------------------------------------

fn content_lines(
    state: &AppState,
    onboarding: &OnboardingState,
    width: usize,
    theme: &Oobe,
) -> Vec<Line<'static>> {
    match onboarding.step {
        OnboardingStep::Welcome => welcome_lines(theme, width),
        OnboardingStep::Library | OnboardingStep::Audio => {
            let id = if onboarding.step == OnboardingStep::Library {
                FIELD_MUSIC_DIR
            } else {
                FIELD_AUDIO_DEVICE
            };
            match state.settings_registry.find(id) {
                Some(field) => text_step_lines(field, onboarding, width, theme),
                None => Vec::new(),
            }
        }
        OnboardingStep::Volume => volume_lines(state, width, theme),
        OnboardingStep::Playback => playback_lines(state, onboarding, width, theme),
        OnboardingStep::Appearance => appearance_lines(state, width, theme),
        OnboardingStep::Finish => finish_lines(state, width, theme),
    }
}

fn heading(
    lines: &mut Vec<Line<'static>>,
    title: &str,
    subtitle: &str,
    width: usize,
    theme: &Oobe,
) {
    lines.push(Line::from(Span::styled(title.to_string(), theme.strong())));
    if !subtitle.is_empty() {
        for row in wrap_text(subtitle, width) {
            lines.push(Line::from(Span::styled(row, theme.muted())));
        }
    }
    lines.push(Line::from(""));
}

fn centered(text: &str, style: Style) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), style)).alignment(Alignment::Center)
}

fn welcome_lines(theme: &Oobe, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(""),
        centered("♪  zmuse", theme.title()),
        centered("本地 Hi-Fi 音乐播放器 · 首次配置", theme.strong()),
        Line::from(""),
        centered("6 项基础设置，随时可在「设置」页修改", theme.muted()),
    ];
    for row in wrap_centered(
        "音乐目录 · 输出设备 · 音量 · 播放偏好 · 外观主题",
        width,
        theme.muted(),
    ) {
        lines.push(row);
    }
    lines.push(Line::from(""));
    for row in wrap_centered(
        "完成后写入 ~/.config/zmuse/config.toml",
        width,
        theme.faint(),
    ) {
        lines.push(row);
    }
    for row in wrap_centered("中途退出会保存草稿，下次继续", width, theme.faint()) {
        lines.push(row);
    }
    lines.push(Line::from(""));
    for row in wrap_centered("声明式设置 schema · 已预留插件扩展位", width, theme.faint())
    {
        lines.push(row);
    }
    lines
}

fn text_step_lines(
    field: &crate::settings_schema::SettingField,
    onboarding: &OnboardingState,
    width: usize,
    theme: &Oobe,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    heading(&mut lines, field.label, field.description, width, theme);

    // Focused field row: pointer + ground-filled input box with caret (Miyu style).
    let ground = theme.ground(true);
    let caret_style = ground.patch(theme.pointer());
    let pointer_w = MARKS.pointer.width();
    let room = width.saturating_sub(pointer_w).max(4);
    let buf_w = onboarding.buffer.width();
    let caretw = MARKS.caret.width();
    let mut spans = vec![Span::styled(MARKS.pointer, theme.pointer())];
    if 1 + buf_w + caretw <= room {
        spans.push(Span::styled(format!(" {}", onboarding.buffer), ground));
        spans.push(Span::styled(MARKS.caret, caret_style));
        let pad = room - 1 - buf_w - caretw;
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad), ground));
        }
    } else {
        // Long path: keep the tail next to the caret so typing stays visible.
        let avail = room.saturating_sub(1 + caretw);
        let mut tail = String::new();
        let mut used = 0usize;
        for ch in onboarding.buffer.chars().rev() {
            let cw = ch.width().unwrap_or(1);
            if used + cw > avail {
                break;
            }
            tail.insert(0, ch);
            used += cw;
        }
        spans.push(Span::styled(format!(" {tail}"), ground));
        spans.push(Span::styled(MARKS.caret, caret_style));
        let pad = room.saturating_sub(1 + used + caretw);
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad), ground));
        }
    }
    lines.push(Line::from(spans));

    if let Some(error) = &onboarding.error {
        for row in wrap_text(&format!("⚠ {error}"), width) {
            lines.push(Line::from(Span::styled(row, theme.error())));
        }
    }
    lines.push(Line::from(""));
    for row in wrap_text(
        &format!("默认 {} · {}", field.default_text, field.kind.hint()),
        width,
    ) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    let example = if field.id == FIELD_MUSIC_DIR {
        "示例：~/Music 或 /mnt/data/music（目录必须存在）"
    } else {
        "示例：default（系统）或 hw:CARD=PCH,DEV=0（独占）"
    };
    for row in wrap_text(example, width) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    lines
}

fn volume_lines(state: &AppState, width: usize, theme: &Oobe) -> Vec<Line<'static>> {
    let Some(field) = state.settings_registry.find(FIELD_VOLUME) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    heading(&mut lines, field.label, field.description, width, theme);
    lines.push(centered(
        &format!("{}%", state.settings.volume),
        theme.title(),
    ));
    lines.push(Line::from(""));
    let cells = width.saturating_sub(2).max(8);
    let full = ((state.settings.volume as f64 / 100.0) * cells as f64).round() as usize;
    let full = full.min(cells);
    let mut spans = vec![Span::raw("  ")];
    spans.push(Span::styled(
        MARKS.bar_full.repeat(full),
        theme.progress_played(),
    ));
    spans.push(Span::styled(
        MARKS.bar_empty.repeat(cells - full),
        theme.faint(),
    ));
    lines.push(Line::from(spans));
    lines.push(Line::from(""));
    for row in wrap_text(
        &format!("默认 {} · {}", field.default_text, field.kind.hint()),
        width,
    ) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    lines
}

fn row_line(focused: bool, label: &str, value: &str, width: usize, theme: &Oobe) -> Line<'static> {
    let pointer = if focused {
        Span::styled(MARKS.pointer, theme.pointer())
    } else {
        Span::raw("  ")
    };
    let label_style = if focused {
        theme.strong()
    } else {
        theme.muted()
    };
    let value_span = Span::styled(format!(" {value} "), theme.chip());
    let used = MARKS.pointer.width() + label.width() + value_span.content.width();
    let pad = width.saturating_sub(used).max(1);
    let mut spans = vec![
        pointer,
        Span::styled(label.to_string(), label_style),
        Span::raw(" ".repeat(pad)),
        value_span,
    ];
    if focused {
        let bg = theme.row_focus();
        for span in &mut spans {
            span.style = span.style.patch(bg);
        }
        let used: usize = spans.iter().map(|s| s.content.width()).sum();
        if used < width {
            spans.push(Span::styled(" ".repeat(width - used), bg));
        }
    }
    Line::from(spans)
}

fn playback_lines(
    state: &AppState,
    onboarding: &OnboardingState,
    width: usize,
    theme: &Oobe,
) -> Vec<Line<'static>> {
    let (Some(shuffle), Some(repeat)) = (
        state.settings_registry.find(FIELD_SHUFFLE),
        state.settings_registry.find(FIELD_REPEAT),
    ) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    heading(
        &mut lines,
        "播放偏好",
        "队列的随机与循环行为；两项都可以随时在设置页修改",
        width,
        theme,
    );
    lines.push(row_line(
        onboarding.focus == 0,
        shuffle.label,
        &shuffle.current_text(&state.settings),
        width,
        theme,
    ));
    lines.push(row_line(
        onboarding.focus == 1,
        repeat.label,
        &repeat.current_text(&state.settings),
        width,
        theme,
    ));
    lines.push(Line::from(""));
    let focused = if onboarding.focus == 0 {
        shuffle
    } else {
        repeat
    };
    for row in wrap_text(focused.description, width) {
        lines.push(Line::from(Span::styled(row, theme.text())));
    }
    for row in wrap_text(
        &format!("默认 {} · {}", focused.default_text, focused.kind.hint()),
        width,
    ) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    lines
}

fn appearance_lines(state: &AppState, width: usize, theme: &Oobe) -> Vec<Line<'static>> {
    let Some(field) = state.settings_registry.find(FIELD_THEME) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    heading(&mut lines, field.label, field.description, width, theme);
    if let FieldKind::Choice(choices) = field.kind {
        for choice in choices {
            let selected = state.settings.theme.eq_ignore_ascii_case(choice.value);
            let note = match choice.value {
                "dark" => "Tokyo Night 深色 · 语义令牌",
                "light" => "浅色 · 高对比",
                "mono" => "单色 · 只用字重与反白",
                _ => "",
            };
            let pointer = if selected {
                Span::styled(MARKS.pointer, theme.pointer())
            } else {
                Span::raw("  ")
            };
            let label_style = if selected {
                theme.strong()
            } else {
                theme.muted()
            };
            let mut spans = vec![
                pointer,
                Span::styled(format!("{:<6}", choice.label), label_style),
                Span::styled(note.to_string(), theme.faint()),
            ];
            if selected {
                let bg = theme.row_focus();
                for span in &mut spans {
                    span.style = span.style.patch(bg);
                }
                let used: usize = spans.iter().map(|s| s.content.width()).sum();
                if used < width {
                    spans.push(Span::styled(" ".repeat(width - used), bg));
                }
            }
            lines.push(Line::from(spans));
        }
    }
    lines.push(Line::from(""));
    for row in wrap_text(
        &format!("默认 {} · {}", field.default_text, field.kind.hint()),
        width,
    ) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    lines
}

fn finish_lines(state: &AppState, width: usize, theme: &Oobe) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    heading(
        &mut lines,
        "配置确认",
        "以下配置将写入 ~/.config/zmuse/config.toml 并立即生效：",
        width,
        theme,
    );
    for field in state.settings_registry.fields() {
        let value = field.current_text(&state.settings);
        let lead = format!("{} {}", field.group.label(), field.label);
        let lead_w = lead.width();
        let value_span = Span::styled(format!(" {value} "), theme.chip());
        if lead_w + 1 + value_span.content.width() <= width {
            let pad = width.saturating_sub(lead_w + 1 + value_span.content.width());
            lines.push(Line::from(vec![
                Span::styled(lead, theme.strong()),
                Span::raw(" ".repeat(pad.max(1))),
                value_span,
            ]));
        } else {
            lines.push(Line::from(Span::styled(lead, theme.strong())));
            for row in wrap_text(&value, width.saturating_sub(2)) {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(row, theme.chip()),
                ]));
            }
        }
    }
    lines.push(Line::from(""));
    for row in wrap_text(
        "保存后欢迎界面不会再出现；所有项可在「设置」页继续修改。",
        width,
    ) {
        lines.push(Line::from(Span::styled(row, theme.faint())));
    }
    lines
}

// ---------------------------------------------------------------------------
// Text wrapping (CJK per character, ASCII words kept together)
// ---------------------------------------------------------------------------

pub(crate) fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(4);
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        let chars: Vec<char> = paragraph.chars().collect();
        let mut line = String::new();
        let mut line_w = 0usize;
        let mut index = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            let (token, token_w, next) = if ch == ' ' {
                (" ".to_string(), 1usize, index + 1)
            } else if ch.is_ascii() {
                let mut end = index;
                while end < chars.len() && chars[end].is_ascii() && !chars[end].is_whitespace() {
                    end += 1;
                }
                let token: String = chars[index..end].iter().collect();
                let w = token.width();
                (token, w, end)
            } else {
                (ch.to_string(), ch.width().unwrap_or(1), index + 1)
            };
            if line_w + token_w > width && !line.is_empty() {
                out.push(line.trim_end().to_string());
                line.clear();
                line_w = 0;
                if token == " " {
                    index = next;
                    continue;
                }
            }
            if token_w > width {
                // Very long ASCII token: hard-split by character width.
                for part in token.chars() {
                    let cw = part.width().unwrap_or(1);
                    if line_w + cw > width && !line.is_empty() {
                        out.push(line.trim_end().to_string());
                        line.clear();
                        line_w = 0;
                    }
                    line.push(part);
                    line_w += cw;
                }
            } else {
                line.push_str(&token);
                line_w += token_w;
            }
            index = next;
        }
        out.push(line.trim_end().to_string());
    }
    out
}

fn wrap_centered(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    wrap_text(text, width)
        .into_iter()
        .map(|row| Line::from(Span::styled(row, style)).alignment(Alignment::Center))
        .collect()
}
