//! Rendered scroll behaviour: the viewport must begin scrolling while the
//! cursor still has context rows below it (not only once it hits the bottom
//! edge / last visible song).

mod common;

use common::*;
use std::collections::BTreeSet;
use std::path::PathBuf;
use zmuse::domain::Track;
use zmuse::interaction::state::{AppState, Screen};
use zmuse::storage::Settings;

fn long_fixture(count: usize) -> AppState {
    let tracks: Vec<Track> = (1..=count)
        .map(|index| Track {
            path: PathBuf::from(format!("/music/t{:02}.flac", index)),
            title: format!("曲目{index:02}"),
            artist: "歌手".into(),
            album: "专辑".into(),
            album_artist: String::new(),
            track_no: Some(index as u32),
            disc_no: None,
            year: Some(2024),
            duration_secs: Some(200),
            sample_rate: Some(44_100),
            bit_depth: Some(16),
            codec: "FLAC".into(),
        })
        .collect();
    let mut settings = Settings::default();
    settings.music_dir = PathBuf::from("/music");
    AppState::new(tracks, BTreeSet::new(), settings)
}

/// Screen: header 1 + body 10 + footer 3 = 14 rows; inside the bordered table
/// that leaves 7 visible song rows.
const WIDTH: u16 = 80;
const HEIGHT: u16 = 14;

fn frame_for(sel: usize) -> String {
    let mut state = long_fixture(30);
    state.sel_songs = sel;
    screen_text(&state, WIDTH, HEIGHT)
}

#[test]
fn scrolling_starts_three_rows_before_the_bottom_edge() {
    // Cursor inside the first page: the top stays at the very first song.
    let top = frame_for(0);
    assert!(
        top.contains("曲目01") && top.contains("曲目07"),
        "top:\n{top}"
    );
    assert!(!top.contains("曲目08"), "only 7 rows fit:\n{top}");

    let still_top = frame_for(3);
    assert!(
        still_top.contains("曲目01"),
        "sel=3 still shows the first song:\n{still_top}"
    );

    // sel=4 is early: the 7th visible row is still 曲目07, yet the viewport
    // has already moved one line so three rows remain below the cursor.
    let early_scroll = frame_for(4);
    assert!(
        !early_scroll.contains("曲目01"),
        "viewport should have scrolled at sel=4, not at the bottom edge:\n{early_scroll}"
    );
    assert!(
        early_scroll.contains("曲目02") && early_scroll.contains("曲目08"),
        "frame:\n{early_scroll}"
    );

    // sel=6: top = 3 → rows 4..10, cursor on row 4 with 3 rows (8,9,10) below.
    let middle = frame_for(6);
    assert!(
        middle.contains("曲目04") && middle.contains("曲目10"),
        "frame:\n{middle}"
    );
    assert!(!middle.contains("曲目03"), "frame:\n{middle}");

    // Walking one step further scrolls one line; the last visible row advances
    // while the cursor keeps its 3-row margin.
    let next = frame_for(7);
    assert!(
        next.contains("曲目05") && next.contains("曲目11"),
        "frame:\n{next}"
    );
    assert!(!next.contains("曲目04"), "frame:\n{next}");

    // End of the list: the viewport clamps to the last 7 rows.
    let end = frame_for(29);
    assert!(
        end.contains("曲目24") && end.contains("曲目30"),
        "frame:\n{end}"
    );
    assert!(!end.contains("曲目23"), "frame:\n{end}");
}

#[test]
fn queue_screen_uses_the_same_scrolloff_window() {
    let mut state = long_fixture(30);
    state.queue = (0..30).collect();
    state.queue_pos = Some(0);
    state.screen = Screen::Queue;
    state.sel_queue = 6;
    let frame = screen_text(&state, WIDTH, HEIGHT);
    // Queue rows have no table header, so 8 rows fit: sel=6 → top=2, cursor
    // on row 4 with 3 rows (8, 9, 10) below it.
    assert!(frame.contains("队列（30 首）"), "frame:\n{frame}");
    assert!(
        frame.contains("曲目03") && frame.contains("曲目10"),
        "frame:\n{frame}"
    );
    assert!(!frame.contains("曲目02"), "frame:\n{frame}");
}

#[test]
fn short_lists_never_scroll() {
    let mut state = long_fixture(5);
    state.sel_songs = 4;
    let frame = screen_text(&state, WIDTH, HEIGHT);
    assert!(
        frame.contains("曲目01") && frame.contains("曲目05"),
        "frame:\n{frame}"
    );
    assert!(!frame.contains("曲目06"));
}

#[test]
fn long_titles_are_clipped_by_the_column_not_overflowed() {
    // Table cells now borrow &str directly (no pre-truncate allocation); this
    // guards that ratatui clips them to the title column so artist/album/time
    // stay aligned.
    let mut state = long_fixture(1);
    state.tracks[0].title = "非常非常长的歌曲标题".repeat(20);
    let frame = screen_text(&state, WIDTH, HEIGHT);
    let row = frame
        .lines()
        .find(|line| line.contains("非常非常长的歌曲标题"))
        .unwrap_or_else(|| panic!("title row missing:\n{frame}"));
    assert!(
        row.contains("歌手"),
        "artist column pushed out by long title:\n{row}"
    );
    assert!(row.contains("03:20"), "duration column pushed out:\n{row}");
}
