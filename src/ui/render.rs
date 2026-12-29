//! Drawing only: reads `AppState` and renders it through the semantic design
//! tokens in `theme.rs`. No literal colour values live here, and no key list
//! lives here (hints and help come from `keymap`).

use super::{
    help,
    theme::{Palette, Theme, SIDEBAR_MIN_WIDTH, SIDEBAR_WIDTH},
};
use crate::domain::Track;
use crate::interaction::{
    keymap,
    state::{AppState, Mode, Screen},
};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table,
        TableState,
    },
    Frame,
};
use unicode_width::UnicodeWidthStr;

/// Enter the renderer with the environment-detected colour capability.
pub fn render(frame: &mut Frame, state: &AppState, palette: Palette) {
    let theme = Theme::new(palette);
    render_with_theme(frame, state, &theme);
}

/// Render with an explicit theme (used by snapshots/tests for 256/16/mono).
pub fn render_with_theme(frame: &mut Frame, state: &AppState, theme: &Theme) {
    let area = frame.area();
    frame.render_widget(Block::default().style(theme.background()), area);
    // First-run wizard owns the whole screen (Miyu OOBE style: no app
    // header/footer bars; progress on top, hints at the bottom).
    if state.onboarding.is_some() {
        super::onboarding::render_onboarding(frame, area, state, theme);
        return;
    }
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .areas(area);
    render_header(frame, header, state, theme);
    if state.mode == Mode::Help {
        help::render_help(frame, body, state, theme);
    } else {
        render_body(frame, body, state, theme);
    }
    render_footer(frame, footer, state, theme);
}

// ---------------------------------------------------------------------------
// Shared components
// ---------------------------------------------------------------------------

pub(crate) fn panel(theme: &Theme, title: String) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
        .style(theme.panel())
        .title(Span::styled(format!(" {title} "), theme.title()))
}

fn panel_plain(theme: &Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
        .style(theme.panel())
}

pub(crate) fn render_center(
    frame: &mut Frame,
    area: Rect,
    icon: &str,
    title: &str,
    subtitle: &str,
    theme: &Theme,
) {
    let [_, middle, _] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .areas(area);
    let lines = vec![
        Line::from(Span::styled(icon.to_string(), theme.accent_bold()))
            .alignment(Alignment::Center),
        Line::from(Span::styled(title.to_string(), theme.text())).alignment(Alignment::Center),
        Line::from(Span::styled(subtitle.to_string(), theme.muted())).alignment(Alignment::Center),
    ];
    frame.render_widget(Paragraph::new(lines), middle);
}

fn render_sidebar(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(theme.border())
        .style(theme.panel());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(" 曲库", theme.subtle())));
    lines.push(Line::from(""));
    let tabs = [
        ("♪", "歌曲"),
        ("▦", "专辑"),
        ("◉", "艺人"),
        ("♥", "收藏"),
        ("≡", "队列"),
        ("✦", "设置"),
        ("▶", "正在播放"),
    ];
    let active = state.screen.tab_index();
    for (index, (icon, name)) in tabs.iter().enumerate() {
        let label = format!("{icon} {name}");
        let number = format!("{}", index + 1);
        if index == active {
            let left = format!(" ▎ {label}");
            let right = format!("{number} ");
            let pad = width.saturating_sub(left.width() + right.width());
            lines.push(Line::from(Span::styled(
                format!("{left}{}{right}", " ".repeat(pad)),
                theme.selected(),
            )));
        } else {
            let left = format!("   {label}");
            let pad = width.saturating_sub(left.width() + number.width() + 1);
            lines.push(Line::from(vec![
                Span::styled(left, theme.muted()),
                Span::raw(" ".repeat(pad)),
                Span::styled(format!("{number} "), theme.subtle()),
            ]));
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

// ---------------------------------------------------------------------------
// Header
// ---------------------------------------------------------------------------

fn render_header(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    frame.render_widget(Block::default().style(theme.panel()), area);
    let screen_label = if state.onboarding.is_some() {
        "首次配置"
    } else {
        state.screen.title()
    };
    let mut spans = vec![
        Span::styled(" ♪ zmuse ", theme.title()),
        Span::styled("│ ", theme.border()),
        Span::styled(format!("{} ", screen_label), theme.strong()),
        Span::styled(format!("[{}]", state.mode.badge()), theme.badge()),
    ];
    if state.mode == Mode::Search {
        spans.push(Span::styled(format!(" /{}▌ ", state.query), theme.chip()));
    } else if !state.query.is_empty() {
        spans.push(Span::styled(
            format!(" 过滤:{} ", state.query),
            theme.chip(),
        ));
    }
    spans.push(Span::raw(" "));
    spans.push(Span::styled(state.status.clone(), theme.muted()));
    if let Some(error) = &state.playback.error {
        spans.push(Span::styled(format!("  ✖ {error}"), theme.error()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_body(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if area.width >= SIDEBAR_MIN_WIDTH {
        let [sidebar, main] =
            Layout::horizontal([Constraint::Length(SIDEBAR_WIDTH), Constraint::Min(0)]).areas(area);
        render_sidebar(frame, sidebar, state, theme);
        render_main(frame, main, state, theme);
    } else {
        render_main(frame, area, state, theme);
    }
}

fn render_main(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    match state.screen {
        Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites => {
            render_tracks(frame, area, state, theme)
        }
        Screen::Albums => render_albums(frame, area, state, theme),
        Screen::Artists => render_artists(frame, area, state, theme),
        Screen::Queue => render_queue(frame, area, state, theme),
        Screen::Settings => render_settings(frame, area, state, theme),
        Screen::NowPlaying => render_now_playing(frame, area, state, theme),
    }
}

// ---------------------------------------------------------------------------
// Scroll window (unchanged semantics: scrolloff = 3 on every list)
// ---------------------------------------------------------------------------

/// Rows kept between the cursor and the top/bottom edge of a list viewport
/// (vim `scrolloff` style). Shared by every scrolling list: songs, albums,
/// artists, favorites, queue. 3 rows is enough breathing room on a typical
/// terminal while still leaving most of a short screen for content, and it is
/// capped to `height - 1` when the viewport is tiny.
pub const SCROLLOFF: usize = 3;

/// Viewport window for a cursor-based list using the shared [`SCROLLOFF`].
pub fn window(sel: usize, len: usize, height: usize) -> (usize, usize) {
    window_with_scrolloff(sel, len, height, SCROLLOFF)
}

/// Returns `(top, count)` for a viewport of `height` rows over `len` items.
///
/// Invariants:
/// - `top <= len.saturating_sub(height)` (never scrolls past the end);
/// - `top == 0` when `len <= height` (short lists never scroll);
/// - the cursor is always visible: `top <= sel < top + count`;
/// - `top` is a pure, non-decreasing function of `sel` (no oscillation);
/// - at least `scrolloff` rows stay below the cursor until the list end is
///   reached; near the top/bottom the margin naturally collapses.
pub fn window_with_scrolloff(
    sel: usize,
    len: usize,
    height: usize,
    scrolloff: usize,
) -> (usize, usize) {
    let height = height.max(1);
    if len == 0 {
        return (0, 0);
    }
    if len <= height {
        return (0, len);
    }
    let sel = sel.min(len - 1);
    let margin = scrolloff.min(height.saturating_sub(1));
    let max_top = len - height;
    let top = (sel + 1 + margin).saturating_sub(height).min(max_top);
    let count = len.saturating_sub(top).min(height);
    (top, count)
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

fn fmt_secs(secs: Option<u64>) -> String {
    match secs {
        Some(secs) => format!("{:02}:{:02}", secs / 60, secs % 60),
        None => "--:--".into(),
    }
}

fn fmt_ms(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, (ms % 60_000) / 1000)
}

fn track_screen_title(state: &AppState) -> String {
    let count = state.list_len();
    match state.screen {
        Screen::Songs => format!("♪ 歌曲（{count} 首）"),
        Screen::AlbumTracks => match &state.album_view {
            Some((album, artist)) => format!("▦ 专辑 · {album} — {artist}（{count} 首）"),
            None => format!("▦ 专辑曲目（{count} 首）"),
        },
        Screen::ArtistTracks => match &state.artist_view {
            Some(artist) => format!("◉ 艺人 · {artist}（{count} 首）"),
            None => format!("◉ 艺人曲目（{count} 首）"),
        },
        Screen::Favorites => format!("♥ 收藏（{count} 首）"),
        Screen::Queue => format!("≡ 队列（{count} 首）"),
        _ => format!("{}", state.screen.title()),
    }
}

fn empty_track_message(state: &AppState) -> String {
    if !state.query.trim().is_empty() {
        return format!("没有匹配「{}」的曲目", state.query.trim());
    }
    match state.screen {
        Screen::Songs => "音乐目录里没有可播放的音频文件".into(),
        Screen::AlbumTracks => "这个专辑里没有曲目".into(),
        Screen::ArtistTracks => "这个艺人下没有曲目".into(),
        Screen::Favorites => "还没有收藏 · 在曲目上按 f 收藏".into(),
        _ => "列表为空".into(),
    }
}

// ---------------------------------------------------------------------------
// Track table (songs / album tracks / artist tracks / favorites)
// ---------------------------------------------------------------------------

fn render_tracks<'a>(frame: &mut Frame, area: Rect, state: &'a AppState, theme: &Theme) {
    let visible = state.visible_track_indices();
    if visible.is_empty() {
        let block = panel(theme, track_screen_title(state));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        render_center(
            frame,
            inner,
            "♪",
            &empty_track_message(state),
            "按 / 过滤 · ? 查看键位",
            theme,
        );
        return;
    }
    let block = panel(theme, track_screen_title(state));
    let inner = block.inner(area);
    let sel = state.clamped_sel();
    let height = (inner.height as usize).saturating_sub(1).max(1);
    let (top, count) = window(sel, visible.len(), height);

    // 7 columns: marker, ♥, #, title, artist, album, time (6 gaps).
    let flex = (inner.width as usize).saturating_sub(11 + 6).max(24);
    let title_w = (flex * 42 / 100).max(10);
    let artist_w = (flex * 27 / 100).max(8);
    let album_w = flex.saturating_sub(title_w + artist_w).max(8);

    let rows: Vec<Row<'a>> = visible
        .iter()
        .skip(top)
        .take(count)
        .enumerate()
        .map(|(offset, &index)| {
            let track = &state.tracks[index];
            let selected = top + offset == sel;
            let current = state.current_track() == Some(index);
            let marker = if selected {
                Span::styled("▎", theme.selected_marker())
            } else if current {
                Span::styled("♪", theme.playing())
            } else {
                Span::raw(" ")
            };
            let fav = if state.is_favorite(index) {
                Span::styled("♥", theme.heart())
            } else {
                Span::raw(" ")
            };
            let title_style = if current {
                theme.playing()
            } else {
                theme.strong()
            };
            Row::new(vec![
                Cell::from(marker),
                Cell::from(fav),
                Cell::from(Span::styled(
                    format!("{:>3}", top + offset + 1),
                    theme.subtle(),
                )),
                Cell::from(Span::styled(track.title.as_str(), title_style)),
                Cell::from(Span::styled(track.artist_display(), theme.muted())),
                Cell::from(Span::styled(track.album_display(), theme.muted())),
                Cell::from(Span::styled(
                    format!("{:>5}", fmt_secs(track.duration_secs)),
                    theme.subtle(),
                )),
            ])
        })
        .collect();

    let header = Row::new(vec![
        Cell::from(Span::styled("", theme.muted())),
        Cell::from(Span::styled("♥", theme.muted())),
        Cell::from(Span::styled("#", theme.muted())),
        Cell::from(Span::styled("标题", theme.muted())),
        Cell::from(Span::styled("艺人", theme.muted())),
        Cell::from(Span::styled("专辑", theme.muted())),
        Cell::from(Span::styled("时长", theme.muted())),
    ]);
    let header = header.style(theme.muted().add_modifier(Modifier::BOLD));
    let widths = [
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(title_w as u16),
        Constraint::Length(artist_w as u16),
        Constraint::Length(album_w as u16),
        Constraint::Length(5),
    ];
    let mut table_state = TableState::default();
    table_state.select(Some(sel.saturating_sub(top)));
    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .column_spacing(1)
        .row_highlight_style(theme.selected());
    frame.render_stateful_widget(table, area, &mut table_state);
}

// ---------------------------------------------------------------------------
// Albums / artists
// ---------------------------------------------------------------------------

fn render_albums(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let rows_data = state.album_rows();
    if rows_data.is_empty() {
        let message = if state.query.trim().is_empty() {
            "没有专辑".to_string()
        } else {
            format!("没有匹配「{}」的专辑", state.query.trim())
        };
        let block = panel(theme, "▦ 专辑（0 张）".to_string());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        render_center(frame, inner, "▦", &message, "按 1 回歌曲页找歌", theme);
        return;
    }
    let block = panel(theme, format!("▦ 专辑（{} 张）", rows_data.len()));
    let inner = block.inner(area);
    let sel = state.clamped_sel();
    let (top, count) = window(sel, rows_data.len(), inner.height as usize);
    let items: Vec<ListItem> = rows_data
        .iter()
        .enumerate()
        .skip(top)
        .take(count)
        .map(|(index, row)| {
            let marker = if index == sel {
                Span::styled("▎ ", theme.selected_marker())
            } else {
                Span::raw("  ")
            };
            ListItem::new(Line::from(vec![
                marker,
                Span::styled(row.album.clone(), theme.strong()),
                Span::styled(format!("  ·  {}", row.artist), theme.muted()),
                Span::styled(format!("   {} 首", row.tracks), theme.subtle()),
            ]))
        })
        .collect();
    let mut list_state = ListState::default();
    list_state.select(Some(sel.saturating_sub(top)));
    let list = List::new(items)
        .block(block)
        .highlight_style(theme.selected());
    frame.render_stateful_widget(list, area, &mut list_state);
}

fn render_artists(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let rows_data = state.artist_rows();
    if rows_data.is_empty() {
        let message = if state.query.trim().is_empty() {
            "没有艺人".to_string()
        } else {
            format!("没有匹配「{}」的艺人", state.query.trim())
        };
        let block = panel(theme, "◉ 艺人（0 位）".to_string());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        render_center(frame, inner, "◉", &message, "按 1 回歌曲页找歌", theme);
        return;
    }
    let block = panel(theme, format!("◉ 艺人（{} 位）", rows_data.len()));
    let inner = block.inner(area);
    let sel = state.clamped_sel();
    let (top, count) = window(sel, rows_data.len(), inner.height as usize);
    let items: Vec<ListItem> = rows_data
        .iter()
        .enumerate()
        .skip(top)
        .take(count)
        .map(|(index, row)| {
            let marker = if index == sel {
                Span::styled("▎ ", theme.selected_marker())
            } else {
                Span::raw("  ")
            };
            ListItem::new(Line::from(vec![
                marker,
                Span::styled(row.name.clone(), theme.strong()),
                Span::styled(
                    format!("   {} 首 · {} 张专辑", row.tracks, row.albums),
                    theme.subtle(),
                ),
            ]))
        })
        .collect();
    let mut list_state = ListState::default();
    list_state.select(Some(sel.saturating_sub(top)));
    let list = List::new(items)
        .block(block)
        .highlight_style(theme.selected());
    frame.render_stateful_widget(list, area, &mut list_state);
}

// ---------------------------------------------------------------------------
// Queue
// ---------------------------------------------------------------------------

fn render_queue<'a>(frame: &mut Frame, area: Rect, state: &'a AppState, theme: &Theme) {
    if state.queue.is_empty() {
        let block = panel(theme, "≡ 队列（0 首）".to_string());
        let inner = block.inner(area);
        frame.render_widget(block, area);
        render_center(
            frame,
            inner,
            "≡",
            "队列为空",
            "在曲目上按 Enter 播放，或按 a 入队",
            theme,
        );
        return;
    }
    let block = panel(theme, format!("≡ 队列（{} 首）", state.queue.len()));
    let inner = block.inner(area);
    let sel = state.clamped_sel();
    let (top, count) = window(sel, state.queue.len(), inner.height as usize);
    let items: Vec<ListItem<'a>> = state
        .queue
        .iter()
        .enumerate()
        .skip(top)
        .take(count)
        .map(|(position, &index)| {
            let track = match state.tracks.get(index) {
                Some(track) => track,
                None => return ListItem::new(Line::from(Span::raw("?"))),
            };
            let selected = position == sel;
            let is_current = state.queue_pos == Some(position);
            let marker = if selected {
                Span::styled("▎ ", theme.selected_marker())
            } else if is_current {
                Span::styled("♪ ", theme.playing())
            } else {
                Span::raw("  ")
            };
            let title_style = if is_current {
                theme.playing()
            } else {
                theme.strong()
            };
            ListItem::new(Line::from(vec![
                marker,
                Span::styled(format!("{:>3}  ", position + 1), theme.subtle()),
                Span::styled(track.title.as_str(), title_style),
                Span::styled(format!("  ·  {}", track.artist_display()), theme.muted()),
                Span::styled(
                    format!("   {}", fmt_secs(track.duration_secs)),
                    theme.subtle(),
                ),
            ]))
        })
        .collect();
    let mut list_state = ListState::default();
    list_state.select(Some(sel.saturating_sub(top)));
    let list = List::new(items)
        .block(block)
        .highlight_style(theme.selected());
    frame.render_stateful_widget(list, area, &mut list_state);
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn render_settings(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel(theme, "✦ 设置".to_string());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let fields = state.settings_registry.fields();
    if fields.is_empty() {
        render_center(frame, inner, "✦", "没有可配置的设置项", "", theme);
        return;
    }
    let selected = state.clamped_sel().min(fields.len() - 1);
    let desc_height = 3u16.min(inner.height);
    let [list_area, desc_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(desc_height)]).areas(inner);
    let (top, count) = window(selected, fields.len(), list_area.height as usize);
    let rows: Vec<ListItem> = fields
        .iter()
        .enumerate()
        .skip(top)
        .take(count)
        .map(|(index, field)| {
            let is_selected = index == selected;
            let marker = if is_selected {
                Span::styled("▎ ", theme.selected_marker())
            } else {
                Span::raw("  ")
            };
            let value = field.current_text(&state.settings);
            let value_style = if field.is_editable_text() {
                theme.chip()
            } else {
                theme.accent_bold()
            };
            let mut spans = vec![
                marker,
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
            ListItem::new(Line::from(spans))
        })
        .collect();
    let mut list_state = ListState::default();
    list_state.select(Some(selected.saturating_sub(top)));
    let list = List::new(rows).highlight_style(theme.selected());
    frame.render_stateful_widget(list, list_area, &mut list_state);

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
            desc_lines.push(Line::from(Span::styled(
                keymap::truncate_to_width(
                    &format!(
                        "编辑中：{}▌  Enter 保存 · Esc 取消 · Ctrl-u 清空",
                        edit.buffer
                    ),
                    width,
                ),
                theme.accent_bold(),
            )));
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

// ---------------------------------------------------------------------------
// Now playing
// ---------------------------------------------------------------------------

fn render_now_playing(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = panel_plain(theme).title(Span::styled(" ♪ 正在播放 ", theme.title()));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(track) = state.current_track_ref() else {
        render_center(
            frame,
            inner,
            "♪",
            "没有正在播放的曲目",
            "在歌曲页按 Enter 开始播放",
            theme,
        );
        return;
    };
    let [title_area, sub_area, chip_area, wave_area, progress_area, lyrics_area] =
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {}  ", track.title),
            theme.strong().add_modifier(Modifier::BOLD),
        )))
        .alignment(Alignment::Center),
        title_area,
    );
    let subtitle = format!("{}  ·  {}", track.artist_display(), track.album_display());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {subtitle}  "),
            theme.muted(),
        )))
        .alignment(Alignment::Center),
        sub_area,
    );

    let mut chip_spans = vec![Span::styled(
        format!(" {} ", track.quality_label()),
        theme.chip(),
    )];
    if state.is_favorite(state.current_track().unwrap_or(usize::MAX)) {
        chip_spans.push(Span::raw("  "));
        chip_spans.push(Span::styled(" ♥ 已收藏 ", theme.heart()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(chip_spans)).alignment(Alignment::Center),
        chip_area,
    );

    if !state.playback.waveform.is_empty() {
        const STEPS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let columns = wave_area.width as usize;
        let drawn: String = state
            .playback
            .waveform
            .iter()
            .rev()
            .take(columns)
            .rev()
            .map(|value| STEPS[((*value as usize) * 8 / 100).min(8)])
            .collect();
        frame.render_widget(
            Paragraph::new(
                Line::from(Span::styled(drawn, theme.accent())).alignment(Alignment::Center),
            ),
            wave_area,
        );
    }

    let duration_ms = state
        .playback
        .duration_ms
        .or_else(|| track.duration_secs.map(|secs| secs * 1000));
    let ratio = match (state.playback.position_ms, duration_ms) {
        (position, Some(duration)) if duration > 0 => {
            (position as f64 / duration as f64).clamp(0.0, 1.0)
        }
        _ => 0.0,
    };
    let time_label = format!(
        "{} / {}",
        fmt_ms(state.playback.position_ms),
        fmt_ms(duration_ms.unwrap_or(0))
    );
    let label_width = (time_label.width() as u16 + 2).min(progress_area.width);
    let [bar_area, label_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(label_width)])
            .areas(progress_area);
    frame.render_widget(
        Paragraph::new(progress_line(ratio, bar_area.width as usize, theme)),
        bar_area,
    );
    frame.render_widget(
        Paragraph::new(
            Line::from(Span::styled(time_label, theme.muted())).alignment(Alignment::Right),
        ),
        label_area,
    );

    if state.lyrics.lines.is_empty() {
        render_center(
            frame,
            lyrics_area,
            "·",
            "没有歌词",
            "在音频同目录放一个同名 .lrc 文件",
            theme,
        );
        return;
    }
    let current = state.lyrics.current_index(state.playback.position_ms);
    let height = lyrics_area.height as usize;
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
            let style = if Some(index) == current {
                theme.lyric_current()
            } else {
                theme.lyric_normal()
            };
            Line::from(Span::styled(
                keymap::truncate_to_width(&line.text, lyrics_area.width as usize),
                style,
            ))
            .alignment(Alignment::Center)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), lyrics_area);
}

// ---------------------------------------------------------------------------
// Footer: now playing · progress · contextual hints
// ---------------------------------------------------------------------------

pub(crate) fn progress_line(ratio: f64, width: usize, theme: &Theme) -> Line<'static> {
    let width = width.max(1);
    let filled = ((width as f64 * ratio.clamp(0.0, 1.0)).round() as usize).min(width);
    Line::from(vec![
        Span::styled("━".repeat(filled), theme.progress_played()),
        Span::styled("─".repeat(width - filled), theme.progress_rest()),
    ])
}

fn render_footer(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    frame.render_widget(Block::default().style(theme.panel()), area);
    let [row1, row2, row3] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);

    let (icon, icon_style) = if state.playback.playing {
        ("▶", theme.playing())
    } else {
        ("⏸", theme.muted())
    };
    let duration_ms = state.playback.duration_ms.or_else(|| {
        state
            .current_track_ref()
            .and_then(|track| track.duration_secs.map(|secs| secs * 1000))
    });
    let mut meta = format!(
        "{} / {}",
        fmt_ms(state.playback.position_ms),
        fmt_ms(duration_ms.unwrap_or(0))
    );
    if let Some(position) = state.queue_pos {
        meta.push_str(&format!("  队列 {}/{}", position + 1, state.queue.len()));
    }
    meta.push_str(&format!(
        "  音量 {}%  随机 {}  循环 {}",
        state.settings.volume,
        if state.settings.shuffle { "开" } else { "关" },
        state.settings.repeat.label()
    ));
    let meta_width = (meta.width() as u16).min(row1.width);
    let [left, right] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(meta_width)]).areas(row1);
    let mut left_spans = vec![Span::styled(format!(" {icon} "), icon_style)];
    match state.current_track_ref() {
        Some(track) => {
            left_spans.push(Span::styled(track.title.clone(), theme.strong()));
            left_spans.push(Span::styled("  —  ", theme.subtle()));
            left_spans.push(Span::styled(track.artist_display(), theme.muted()));
        }
        None => left_spans.push(Span::styled("未播放", theme.muted())),
    }
    frame.render_widget(Paragraph::new(Line::from(left_spans)), left);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(meta, theme.muted())).alignment(Alignment::Right)),
        right,
    );

    let ratio = match (state.playback.position_ms, duration_ms) {
        (position, Some(duration)) if duration > 0 => {
            (position as f64 / duration as f64).clamp(0.0, 1.0)
        }
        _ => 0.0,
    };
    frame.render_widget(
        Paragraph::new(progress_line(ratio, row2.width as usize, theme)),
        row2,
    );
    let hints = keymap::hints(
        state.mode,
        state.screen,
        row3.width.saturating_sub(1) as usize,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(format!(" {hints}"), theme.muted()))),
        row3,
    );
}

/// Small helper used by tests / tools to show a track's identity line.
pub fn track_line(track: &Track) -> String {
    format!(
        "{} — {} · {} · {}",
        track.title,
        track.artist_display(),
        track.album_display(),
        track.quality_label()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::Theme;

    #[test]
    fn window_keeps_selection_visible_and_scrolls_with_three_row_margin() {
        assert_eq!(window(0, 100, 10), (0, 10));
        assert_eq!(window(15, 100, 10), (9, 10)); // cursor row 6, 3 rows below
        assert_eq!(window(99, 100, 10), (90, 10));
        assert_eq!(window(0, 0, 10), (0, 0));
        assert_eq!(window(5, 3, 10), (0, 3), "short list never scrolls");
        assert_eq!(window(0, 5, 0), (0, 1), "height is at least one row");
    }

    #[test]
    fn scrolloff_zero_reproduces_the_old_bottom_pinned_behaviour() {
        assert_eq!(window_with_scrolloff(0, 100, 10, 0), (0, 10));
        assert_eq!(window_with_scrolloff(9, 100, 10, 0), (0, 10));
        assert_eq!(window_with_scrolloff(10, 100, 10, 0), (1, 10));
        assert_eq!(window_with_scrolloff(15, 100, 10, 0), (6, 10));
        assert_eq!(window_with_scrolloff(99, 100, 10, 0), (90, 10));
    }

    #[test]
    fn scrolling_starts_before_the_cursor_reaches_the_bottom_edge() {
        let height = 10;
        let len = 30;
        assert_eq!(window(6, len, height), (0, 10), "still at the top edge");
        assert_eq!(window(7, len, height), (1, 10), "scrolls one line early");
        let (top, count) = window(7, len, height);
        assert_eq!(count, 10);
        let cursor_row = 7 - top;
        assert_eq!(cursor_row, 6);
        assert_eq!(
            height - 1 - cursor_row,
            SCROLLOFF,
            "margin rows below cursor"
        );
    }

    #[test]
    fn scrolloff_margin_table_matches_expected_tops() {
        let cases = [
            (0usize, 30usize, 10usize, 3usize, 0usize),
            (3, 30, 10, 3, 0),
            (6, 30, 10, 3, 0),
            (7, 30, 10, 3, 1),
            (15, 30, 10, 3, 9),
            (20, 30, 10, 3, 14),
            (26, 30, 10, 3, 20),
            (29, 30, 10, 3, 20),
            (0, 10, 10, 3, 0),
            (9, 10, 10, 3, 0),
            (0, 1, 10, 3, 0),
            (0, 30, 1, 3, 0),
            (29, 30, 1, 3, 29),
            (12, 30, 10, 0, 3),
            (12, 30, 10, 5, 8),
            (12, 30, 4, 9, 9),
        ];
        for (sel, len, height, scrolloff, expected_top) in cases {
            let (top, _count) = window_with_scrolloff(sel, len, height, scrolloff);
            if (sel, len, height, scrolloff) == (12, 30, 4, 9) {
                assert_eq!(top, 12, "margin cannot exceed height-1");
            } else {
                assert_eq!(
                    top, expected_top,
                    "sel={sel} len={len} height={height} scrolloff={scrolloff}"
                );
            }
        }
    }

    #[test]
    fn window_invariants_hold_for_every_combination() {
        for scrolloff in 0..=8usize {
            for height in 1..=25usize {
                for len in 0..=40usize {
                    let max_sel = len.saturating_sub(1);
                    for sel in 0..=max_sel {
                        let (top, count) = window_with_scrolloff(sel, len, height, scrolloff);
                        if len == 0 {
                            assert_eq!((top, count), (0, 0));
                            continue;
                        }
                        let max_top = len.saturating_sub(height);
                        assert!(top <= max_top, "top={top} max_top={max_top}");
                        if len <= height {
                            assert_eq!(top, 0, "short list must not scroll");
                            assert_eq!(count, len);
                        }
                        assert_eq!(count, len.saturating_sub(top).min(height.max(1)));
                        assert!(
                            sel >= top && sel < top + count,
                            "sel={sel} top={top} count={count} len={len} height={height}"
                        );
                        let margin = scrolloff.min(height.saturating_sub(1));
                        if len > height {
                            let cursor_row = sel - top;
                            let rows_below = count - 1 - cursor_row;
                            if rows_below < margin {
                                assert_eq!(
                                    top, max_top,
                                    "margin only collapses at the end of the list"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn top_is_monotonic_and_never_oscillates() {
        let (len, height) = (40usize, 8usize);
        let mut previous_top = 0usize;
        for sel in 0..len {
            let top = window(sel, len, height).0;
            assert!(
                top >= previous_top,
                "top went backwards at sel={sel}: {previous_top} -> {top}"
            );
            previous_top = top;
        }
        let mut sel = 0usize;
        for step in 0..100usize {
            let (top, count) = window(sel, len, height);
            assert!(sel >= top && sel < top + count, "step {step}");
            sel = (sel + 1).min(len - 1);
        }
        let bottom_window = window(sel, len, height);
        assert_eq!(bottom_window.0, len - height);
        for _ in 0..100 {
            sel = sel.saturating_sub(1);
            let (top, count) = window(sel, len, height);
            assert!(sel >= top && sel < top + count);
        }
        assert_eq!(
            window(sel, len, height),
            (0, height),
            "back at the top cleanly"
        );
        assert_eq!(window(0, len, height), (0, height));
    }

    #[test]
    fn time_formatters_handle_unknown_durations() {
        assert_eq!(fmt_secs(Some(83)), "01:23");
        assert_eq!(fmt_secs(None), "--:--");
        assert_eq!(fmt_ms(83_000), "01:23");
        assert_eq!(fmt_ms(0), "00:00");
    }

    #[test]
    fn progress_line_fills_the_requested_width_in_all_cases() {
        // Rendering expectation updated with the redesign: the bar now uses
        // thin heavy/light box-drawing glyphs instead of full blocks.
        let theme = Theme::new(Palette::Mono);
        for ratio in [-1.0, 0.0, 0.25, 0.5, 1.0, 2.0] {
            let line = progress_line(ratio, 40, &theme);
            let text: String = line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect();
            assert_eq!(text.chars().count(), 40, "ratio={ratio}");
        }
        let full: String = progress_line(1.0, 10, &theme)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(full, "━━━━━━━━━━");
        let empty: String = progress_line(0.0, 10, &theme)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(empty, "──────────");
    }
}
