//! Track-list view (songs / album tracks / artist tracks / favorites).

use crate::interaction::state::{AppState, Screen};
use crate::ui::components::{
    empty, list,
    panel::panel,
    scrollbar,
    table::{render_table, TableSpec},
};
use crate::ui::focus::FocusModel;
use crate::ui::scroll::Viewport;
use crate::ui::theme::{metrics, Theme};
use ratatui::{
    layout::{Constraint, Rect},
    text::Span,
    widgets::{Cell, Row},
    Frame,
};

/// `mm:ss` or `--:--`.
pub fn fmt_secs(secs: Option<u64>) -> String {
    match secs {
        Some(secs) => format!("{:02}:{:02}", secs / 60, secs % 60),
        None => "--:--".into(),
    }
}

fn screen_title(state: &AppState, count: usize) -> String {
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
        _ => state.screen.title().to_string(),
    }
}

fn empty_message(state: &AppState) -> String {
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

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme, focus: FocusModel) {
    let len = state.visible_track_count();
    let focused = focus.content_focused();
    let title = screen_title(state, len);
    if len == 0 {
        let block = panel(theme, title, focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        empty::render_empty(
            frame,
            inner,
            theme,
            "♪",
            &empty_message(state),
            "按 / 过滤 · ? 查看键位",
        );
        return;
    }

    let block = panel(theme, title, focused);
    let inner = block.inner(area);
    // One row for the column header.
    let table_height = inner.height.saturating_sub(1) as usize;
    let sel = state.clamped_sel();
    let viewport = Viewport::new(sel, len, table_height);
    // Virtualized page: only the rows inside the viewport are materialised.
    let page = state.visible_track_page(viewport.top, viewport.count);

    let sb = scrollbar::reserve(len, table_height);
    let inner_width = (inner.width as usize).saturating_sub(sb as usize);
    let flex = inner_width.saturating_sub(metrics::TRACK_FIXED_W).max(24);
    let title_w = (flex * 40 / 100).max(10);
    let artist_w = (flex * 25 / 100).max(8);
    let album_w = flex.saturating_sub(title_w + artist_w).max(8);

    let rows: Vec<Row<'static>> = page
        .iter()
        .enumerate()
        .map(|(offset, &index)| {
            let track = &state.tracks[index];
            let selected = viewport.top + offset == sel;
            let current = state.current_track() == Some(index);
            let marker = if selected {
                Span::styled("▎".to_string(), theme.selected_marker())
            } else if current {
                Span::styled("▶".to_string(), theme.playing())
            } else {
                Span::raw(" ".to_string())
            };
            let fav = if state.is_favorite(index) {
                Span::styled("♥".to_string(), theme.heart())
            } else {
                Span::raw(" ".to_string())
            };
            let title_style = if current {
                theme.playing()
            } else {
                theme.strong()
            };
            let row = Row::new(vec![
                Cell::from(marker),
                Cell::from(fav),
                Cell::from(Span::styled(
                    format!("{:>3}", viewport.top + offset + 1),
                    theme.subtle(),
                )),
                Cell::from(Span::styled(track.title.clone(), title_style)),
                Cell::from(Span::styled(
                    track.artist_display().to_string(),
                    theme.muted(),
                )),
                Cell::from(Span::styled(
                    track.album_display().to_string(),
                    theme.muted(),
                )),
                Cell::from(Span::styled(
                    format!("{:>5}", fmt_secs(track.duration_secs)),
                    theme.subtle(),
                )),
            ]);
            // Zebra striping keeps wide tables readable; the selected row's
            // highlight style overrides this background.
            if (viewport.top + offset) % 2 == 1 {
                row.style(theme.row_alt())
            } else {
                row
            }
        })
        .collect();

    let header = Row::new(vec![
        Cell::from(Span::styled(String::new(), theme.muted())),
        Cell::from(Span::styled("♥".to_string(), theme.muted())),
        Cell::from(Span::styled("#".to_string(), theme.muted())),
        Cell::from(Span::styled("标题".to_string(), theme.muted())),
        Cell::from(Span::styled("艺人".to_string(), theme.muted())),
        Cell::from(Span::styled("专辑".to_string(), theme.muted())),
        Cell::from(Span::styled("时长".to_string(), theme.muted())),
    ]);

    let widths = vec![
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(metrics::INDEX_W),
        Constraint::Length(title_w as u16),
        Constraint::Length(artist_w as u16),
        Constraint::Length(album_w as u16),
        Constraint::Length(metrics::DURATION_W),
    ];
    render_table(
        frame,
        area,
        theme,
        TableSpec {
            block,
            header: Some(header),
            widths,
            spacing: metrics::COL_GAP,
            rows,
            selected: Some(sel.saturating_sub(viewport.top)),
        },
    );
    if sb > 0 {
        scrollbar::render_scrollbar(
            frame,
            Rect::new(
                inner.x + inner.width - 1,
                inner.y + 1,
                1,
                table_height as u16,
            ),
            viewport,
            len,
            theme,
        );
    }
    let _ = list::marker_span(theme, false, false);
}
