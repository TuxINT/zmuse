//! Golden (snapshot) tests for the redesigned TUI.
//! Run with UPDATE_GOLDEN=1 to regenerate `docs/ui-snapshots/golden/*.txt`.
mod common;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use std::path::PathBuf;
use unicode_width::UnicodeWidthStr;
use zmuse::domain::{LyricLine, Lyrics};
use zmuse::interaction::state::{Mode, Screen};
use zmuse::ui::render;
use zmuse::ui::theme::{Capability, Palette, Theme};

fn buffer_lines(buffer: &ratatui::buffer::Buffer) -> Vec<String> {
    let area = buffer.area;
    let mut lines = Vec::new();
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        let mut x = area.left();
        while x < area.right() {
            let symbol = buffer[(x, y)].symbol();
            line.push_str(symbol);
            x += symbol.width().max(1) as u16;
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

fn render_text(
    state: &zmuse::interaction::state::AppState,
    w: u16,
    h: u16,
    theme: &Theme,
) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).expect("backend");
    terminal
        .draw(|frame| render::render_with_theme(frame, state, theme))
        .expect("draw");
    buffer_lines(terminal.backend().buffer()).join("\n") + "\n"
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("ui-snapshots")
        .join("golden")
}

fn check_golden(name: &str, text: &str) {
    let path = golden_dir().join(format!("{name}.txt"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        fs::create_dir_all(golden_dir()).unwrap();
        fs::write(&path, text).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {} (run UPDATE_GOLDEN=1)", path.display()));
    assert_eq!(text, expected, "golden mismatch for {name}");
}

#[test]
fn golden_songs_dark_truecolor_120x40() {
    let mut state = common::fixture();
    state.sel_songs = 2;
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 42_000;
    state.playback.duration_ms = Some(200_000);
    state.queue = vec![0, 1, 2];
    state.queue_pos = Some(1);
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    check_golden(
        "songs-dark-truecolor-120x40",
        &render_text(&state, 120, 40, &theme),
    );
}

#[test]
fn golden_help_dark_truecolor_120x40() {
    let mut state = common::fixture();
    state.mode = Mode::Help;
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    check_golden(
        "help-dark-truecolor-120x40",
        &render_text(&state, 120, 40, &theme),
    );
}

#[test]
fn golden_queue_empty_dark_ansi16_80x24() {
    let mut state = common::fixture();
    state.screen = Screen::Queue;
    let theme = Theme::with_capability(Palette::Dark, Capability::Ansi16);
    check_golden(
        "queue_empty-dark-ansi16-80x24",
        &render_text(&state, 80, 24, &theme),
    );
}

#[test]
fn golden_queue_mono_80x24() {
    let mut state = common::fixture();
    state.screen = Screen::Queue;
    let theme = Theme::with_capability(Palette::Mono, Capability::Mono);
    check_golden(
        "queue-mono-mono-80x24",
        &render_text(&state, 80, 24, &theme),
    );
}

#[test]
fn golden_now_playing_dark_truecolor_120x40() {
    let mut state = common::fixture();
    state.screen = Screen::NowPlaying;
    state.queue = (0..5).collect();
    state.queue_pos = Some(0);
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 3_500;
    state.playback.duration_ms = Some(200_000);
    state.playback.waveform = vec![10, 30, 55, 80, 65, 40, 25, 60, 90, 70, 45, 20];
    state.lyrics = Lyrics {
        lines: vec![
            LyricLine {
                at_ms: 1_000,
                text: "第一句".into(),
            },
            LyricLine {
                at_ms: 3_000,
                text: "第二句".into(),
            },
            LyricLine {
                at_ms: 5_000,
                text: "第三句".into(),
            },
        ],
    };
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    check_golden(
        "now_playing-dark-truecolor-120x40",
        &render_text(&state, 120, 40, &theme),
    );
}

// ---------------------------------------------------------------------------
// Framework v3 snapshot matrix: main pages at 80 / 120 / 200 columns, high
// contrast theme, and mixed CJK / English / emoji content.
// ---------------------------------------------------------------------------

fn matrix_state(screen: Screen) -> zmuse::interaction::state::AppState {
    let mut state = common::fixture();
    state.screen = screen;
    state.queue = (0..5).collect();
    state.queue_pos = Some(1);
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 42_000;
    state.playback.duration_ms = Some(200_000);
    state.playback.waveform = vec![10, 30, 55, 80, 65, 40, 25, 60, 90, 70, 45, 20];
    state
        .favorites
        .insert(zmuse::interaction::state::AppState::favorite_key(
            &state.tracks[0],
        ));
    state.lyrics = Lyrics {
        lines: vec![
            LyricLine {
                at_ms: 1_000,
                text: "第一句".into(),
            },
            LyricLine {
                at_ms: 40_000,
                text: "第二句 · 夜曲".into(),
            },
            LyricLine {
                at_ms: 120_000,
                text: "第三句".into(),
            },
        ],
    };
    match screen {
        Screen::Songs => state.sel_songs = 2,
        Screen::Albums => state.sel_albums = 1,
        Screen::Artists => state.sel_artists = 1,
        Screen::Favorites => state.sel_favorites = 0,
        Screen::Queue => state.sel_queue = 2,
        Screen::Settings => state.sel_settings = 1,
        Screen::NowPlaying => {}
        Screen::AlbumTracks | Screen::ArtistTracks => {}
    }
    state
}

#[test]
fn golden_matrix_main_pages_80_120_200() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let sizes = [(80u16, 24u16), (120, 40), (200, 60)];
    let screens = [
        ("songs", Screen::Songs),
        ("albums", Screen::Albums),
        ("artists", Screen::Artists),
        ("favorites", Screen::Favorites),
        ("queue", Screen::Queue),
        ("settings", Screen::Settings),
        ("now_playing", Screen::NowPlaying),
    ];
    for (name, screen) in screens {
        let state = matrix_state(screen);
        for (w, h) in sizes {
            let text = render_text(&state, w, h, &theme);
            for line in text.lines() {
                assert!(
                    line.width() <= w as usize,
                    "overflow at {name} {w}x{h}: {line:?}"
                );
            }
            check_golden(&format!("matrix-{name}-dark-truecolor-{w}x{h}"), &text);
        }
    }
    // Help overlay at all three widths.
    let mut help = common::fixture();
    help.mode = Mode::Help;
    for (w, h) in sizes {
        let text = render_text(&help, w, h, &theme);
        for line in text.lines() {
            assert!(
                line.width() <= w as usize,
                "help overflow at {w}x{h}: {line:?}"
            );
        }
        check_golden(&format!("matrix-help-dark-truecolor-{w}x{h}"), &text);
    }
}

#[test]
fn golden_contrast_theme_now_playing_120x40() {
    let state = matrix_state(Screen::NowPlaying);
    let theme = Theme::with_capability(Palette::Contrast, Capability::TrueColor);
    let text = render_text(&state, 120, 40, &theme);
    check_golden("now_playing-contrast-truecolor-120x40", &text);
}

#[test]
fn golden_mixed_cjk_english_emoji_songs_120x40() {
    let mut state = common::fixture();
    state.tracks[0].title = "晴天 ☀️ Sunny — JAY 周杰伦".into();
    state.tracks[0].artist = "周杰伦 feat. 宇多田ヒカル".into();
    state.tracks[1].title = "Nocturne 夜曲 🎵 (Live)".into();
    state.tracks[1].album = "十一月的萧邦 · November's Chopin".into();
    state.tracks[2].title = "A really long English title that must be clipped cleanly rather than pushed into the next column".into();
    state.sel_songs = 1;
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 42_000;
    state.playback.duration_ms = Some(200_000);
    state.queue = vec![0, 1, 2];
    state.queue_pos = Some(0);
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let text = render_text(&state, 120, 40, &theme);
    for line in text.lines() {
        assert!(line.width() <= 120, "mixed-script line overflow: {line:?}");
    }
    check_golden("mixed_cjk_english_emoji-songs-dark-truecolor-120x40", &text);
}
