//! UI design contract:
//! - no literal colours outside theme.rs (static source check);
//! - every screen renders at 80x24 / 120x40 / 200x60 in all four colour
//!   capabilities without overflowing the terminal;
//! - sidebar collapses below 100 columns and shows all tabs above it;
//! - focus state has two signals (highlight + leading marker);
//! - help and hints stay keymap-derived.
mod common;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use unicode_width::UnicodeWidthStr;
use zmuse::interaction::state::{Mode, Screen};
use zmuse::ui::render;
use zmuse::ui::theme::{Capability, Palette, Theme, SIDEBAR_MIN_WIDTH};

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
    let lines = buffer_lines(terminal.backend().buffer());
    // Nothing may overflow the terminal width (wide glyphs included).
    for line in &lines {
        assert!(line.width() <= w as usize, "line wider than {w}: {line:?}");
    }
    lines.join("\n")
}

#[test]
fn ui_source_contains_no_literal_colours() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["src/ui/render.rs", "src/ui/help.rs", "src/ui/tui.rs"] {
        let source = fs::read_to_string(root.join(file)).expect(file);
        assert!(
            !source.contains("Color::"),
            "{file} must use semantic theme tokens, found a literal Color::"
        );
        assert!(
            !source.contains("Rgb(") && !source.contains("Indexed("),
            "{file} must not construct raw colours"
        );
    }
    // Theme tokens live only in theme.rs.
    let theme_src = fs::read_to_string(root.join("src/ui/theme.rs")).unwrap();
    assert!(theme_src.contains("DARK_TOKENS") && theme_src.contains("LIGHT_TOKENS"));
    // Help/hints must stay derived from keymap, not hand-written key lists.
    let help_src = fs::read_to_string(root.join("src/ui/help.rs")).unwrap();
    assert!(help_src.contains("keymap::help_lines()"));
    let render_src = fs::read_to_string(root.join("src/ui/render.rs")).unwrap();
    assert!(render_src.contains("keymap::hints("));
    assert!(!render_src.contains("Space 播放"));
}

#[test]
fn every_screen_renders_at_every_size_and_capability() {
    let caps = [
        Capability::TrueColor,
        Capability::Ansi256,
        Capability::Ansi16,
        Capability::Mono,
    ];
    let sizes = [(80u16, 24u16), (120, 40), (200, 60)];
    for cap in caps {
        for palette in [Palette::Dark, Palette::Light] {
            let theme = Theme::with_capability(
                palette,
                if palette == Palette::Light && cap == Capability::Mono {
                    Capability::Mono
                } else {
                    cap
                },
            );
            for (w, h) in sizes {
                // main list
                let mut state = common::fixture();
                state.sel_songs = 2;
                let frame = render_text(&state, w, h, &theme);
                assert!(frame.contains("zmuse"));
                assert!(frame.contains("歌曲"));
                assert!(frame.contains("[正常]"));
                assert!(
                    frame.contains("▎"),
                    "selected row needs a leading marker:\n{frame}"
                );
                assert!(frame.contains("晴天"));
                if w < SIDEBAR_MIN_WIDTH {
                    assert!(
                        !frame.contains("曲库"),
                        "sidebar must collapse below {SIDEBAR_MIN_WIDTH}:\n{frame}"
                    );
                } else {
                    assert!(frame.contains("曲库"), "sidebar missing:\n{frame}");
                    for tab in ["歌曲", "专辑", "艺人", "收藏", "队列", "设置", "正在播放"]
                    {
                        assert!(
                            frame.contains(tab),
                            "tab {tab} missing at {w}x{h}:\n{frame}"
                        );
                    }
                }

                // queue (non-empty + empty)
                let mut state = common::fixture();
                state.screen = Screen::Queue;
                state.queue = vec![0, 1, 2];
                state.queue_pos = Some(1);
                let frame = render_text(&state, w, h, &theme);
                assert!(frame.contains("队列（3 首）"), "{frame}");
                let mut empty = common::fixture();
                empty.screen = Screen::Queue;
                let frame = render_text(&empty, w, h, &theme);
                assert!(frame.contains("队列为空"), "{frame}");
                assert!(
                    frame.contains('╭') && frame.contains('╰'),
                    "empty state keeps the panel border:\n{frame}"
                );

                // settings
                let mut state = common::fixture();
                state.screen = Screen::Settings;
                let frame = render_text(&state, w, h, &theme);
                assert!(
                    frame.contains("设置") && frame.contains("音量") && frame.contains("随机播放")
                );

                // help overlay
                let mut state = common::fixture();
                state.mode = Mode::Help;
                let frame = render_text(&state, w, h, &theme);
                assert!(frame.contains("键位帮助"));
                assert!(frame.contains("任意模式"));
                assert!(frame.contains("Ctrl-c"));

                // now playing + empty now playing
                let mut state = common::fixture();
                state.screen = Screen::NowPlaying;
                state.queue = vec![0, 1];
                state.queue_pos = Some(0);
                state.playback.loaded = true;
                state.playback.playing = true;
                state.playback.position_ms = 12_000;
                state.playback.duration_ms = Some(200_000);
                let frame = render_text(&state, w, h, &theme);
                assert!(frame.contains("晴天") && frame.contains("FLAC 16bit/44.1kHz"));
                let mut state = common::fixture();
                state.screen = Screen::NowPlaying;
                let frame = render_text(&state, w, h, &theme);
                assert!(frame.contains("没有正在播放的曲目"));
            }
        }
    }
}

#[test]
fn focus_state_has_colour_plus_marker_and_header_shows_context() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let mut state = common::fixture();
    state.mode = Mode::Search;
    state.query = "周杰伦".into();
    state.sel_songs = 1;
    let frame = render_text(&state, 120, 40, &theme);
    assert!(frame.contains("[搜索]"));
    assert!(frame.contains("/周杰伦▌"));
    assert!(frame.contains('▎'));
    // Search hint comes from the keymap rule, not a hand-written string.
    assert!(frame.contains("字符 输入搜索词"));
}

// ---------------------------------------------------------------------------
// Framework v3 contracts: token discipline, focus model, large-list virtual
// rendering, high-contrast palette and mixed-script layout.
// ---------------------------------------------------------------------------

fn ui_sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut paths = Vec::new();
    walk(&root, &mut paths);
    paths.sort();
    paths
        .into_iter()
        .filter(|path| path.file_name().and_then(|n| n.to_str()) != Some("theme.rs"))
        .map(|path| {
            let rel = path
                .strip_prefix(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
                .unwrap()
                .display()
                .to_string();
            (rel, fs::read_to_string(&path).unwrap())
        })
        .collect()
}

#[test]
fn every_ui_module_outside_theme_uses_semantic_tokens_only() {
    let sources = ui_sources();
    assert!(sources.len() >= 15, "expected the full ui module tree");
    for (name, source) in &sources {
        assert!(
            !source.contains("Color::"),
            "{name} must not contain literal Color:: values"
        );
        assert!(
            !source.contains("Rgb(") && !source.contains("Indexed("),
            "{name} must not construct raw colours"
        );
    }
    // Views declare structure with the layout primitives instead of raw
    // ratatui `Layout::...` coordinates or their own scroll window maths.
    for (name, source) in &sources {
        if name.contains("/views/") {
            assert!(
                !source.contains("Layout::"),
                "{name} must use ui::layout primitives, not ratatui Layout"
            );
            assert!(
                !source.contains("window_with_scrolloff"),
                "{name} must use the shared scroll viewport"
            );
        }
    }
}

#[test]
fn focus_ring_is_visible_in_every_interactive_mode() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);

    // Normal: focused content panel carries the focus glyph + selected marker.
    let mut state = common::fixture();
    state.sel_songs = 2;
    let frame = render_text(&state, 120, 40, &theme);
    assert!(frame.contains("▸ ♪ 歌曲"), "focus glyph missing:\n{frame}");
    assert!(frame.contains('▎'));

    // Search: focus moves to the input (caret + ground style); content panel
    // loses the focus glyph.
    state.mode = Mode::Search;
    state.query = "周杰伦".into();
    let frame = render_text(&state, 120, 40, &theme);
    assert!(frame.contains("/周杰伦▌"), "search caret missing:\n{frame}");
    assert!(frame.contains("[搜索]"));
    assert!(
        !frame.contains("▸ ♪ 歌曲"),
        "content panel must not look focused while typing:\n{frame}"
    );

    // Help: the modal owns focus and shows the glyph on its title.
    let mut help = common::fixture();
    help.mode = Mode::Help;
    let frame = render_text(&help, 120, 40, &theme);
    assert!(frame.contains("▸ ? 键位帮助"), "{frame}");

    // Edit: inline editor shows caret styling and the mode badge.
    let mut edit = common::fixture();
    edit.screen = Screen::Settings;
    edit.mode = Mode::Edit;
    edit.editing = Some(zmuse::interaction::state::SettingsEdit {
        field_index: 0,
        buffer: "/music/lossy".into(),
    });
    let frame = render_text(&edit, 120, 40, &theme);
    assert!(frame.contains("[编辑]"), "{frame}");
    assert!(frame.contains("编辑中：/music/lossy▌"), "{frame}");
    assert!(frame.contains('▌'));
}

#[test]
fn every_palette_including_high_contrast_renders_mixed_scripts_without_overflow() {
    let caps = [
        Capability::TrueColor,
        Capability::Ansi256,
        Capability::Ansi16,
        Capability::Mono,
    ];
    let sizes = [(80u16, 24u16), (120, 40), (200, 60)];
    for palette in [
        Palette::Dark,
        Palette::Light,
        Palette::Contrast,
        Palette::Mono,
    ] {
        for cap in caps {
            let theme = Theme::with_capability(palette, cap);
            for (w, h) in sizes {
                for screen in Screen::all_for_tests() {
                    let mut state = common::fixture();
                    state.screen = screen;
                    state.tracks[0].title = "晴天 ☀️ Sunny — JAY 周杰伦".into();
                    state.tracks[0].artist = "周杰伦 feat. 宇多田ヒカル".into();
                    state.tracks[1].title = "Nocturne 夜曲 🎵 (Live)".into();
                    state.tracks[2].album = "十一月的萧邦 · November's Chopin".into();
                    state.queue = vec![0, 1, 2];
                    state.queue_pos = Some(1);
                    state.playback.loaded = true;
                    state.playback.playing = true;
                    state.playback.position_ms = 42_000;
                    state.playback.duration_ms = Some(200_000);
                    state
                        .favorites
                        .insert(zmuse::interaction::state::AppState::favorite_key(
                            &state.tracks[0],
                        ));
                    if screen == Screen::NowPlaying {
                        state.lyrics = zmuse::domain::Lyrics {
                            lines: vec![
                                zmuse::domain::LyricLine {
                                    at_ms: 1_000,
                                    text: "第一句 · first line".into(),
                                },
                                zmuse::domain::LyricLine {
                                    at_ms: 40_000,
                                    text: "夜曲 🎵 在月光下".into(),
                                },
                            ],
                        };
                    }
                    let frame = render_text(&state, w, h, &theme);
                    assert!(
                        !frame.is_empty(),
                        "empty frame for {palette:?}/{cap:?} {screen:?} {w}x{h}"
                    );
                    if screen == Screen::Songs && w >= 120 {
                        assert!(frame.contains("zmuse"));
                    }
                }
            }
        }
    }
}

#[test]
fn large_library_virtual_page_renders_the_anchor_not_the_whole_list() {
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use zmuse::domain::Track;
    use zmuse::interaction::state::AppState;
    use zmuse::storage::Settings;

    let tracks: Vec<Track> = (0..50_000)
        .map(|index| Track {
            path: PathBuf::from(format!("/music/t{index}.flac")),
            title: format!("曲目 {:05}", index + 1),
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
    let mut state = AppState::new(tracks, BTreeSet::new(), settings);
    state.sel_songs = 25_000;
    let page = state.visible_track_page(state.sel_songs.saturating_sub(2), 8);
    assert_eq!(page.len(), 8);

    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let frame = render_text(&state, 120, 40, &theme);
    assert!(frame.contains("曲目 25001"), "anchor row missing:\n{frame}");
    assert!(frame.contains("歌曲（50000 首）"), "{frame}");
    // Far-away rows are not rendered.
    assert!(!frame.contains("曲目 00001"));
    assert!(!frame.contains("曲目 50000"));
}

// ---------------------------------------------------------------------------
// Mature-player layout contracts (v5): persistent now-playing deck,
// scrollbar on overflow, current-track emphasis, single progress per page.
// ---------------------------------------------------------------------------

fn playing_state(screen: Screen) -> zmuse::interaction::state::AppState {
    let mut state = common::fixture();
    state.screen = screen;
    state.queue = vec![0, 1, 2];
    state.queue_pos = Some(0);
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 42_000;
    state.playback.duration_ms = Some(200_000);
    state
}

#[test]
fn persistent_now_playing_deck_shows_transport_and_progress_on_every_screen() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    for screen in Screen::all_for_tests() {
        let state = playing_state(screen);
        for (w, h) in [(80u16, 24u16), (120, 40), (200, 60)] {
            let frame = render_text(&state, w, h, &theme);
            assert!(
                frame.contains("00:42 / 03:20"),
                "deck/progress time missing on {screen:?} at {w}x{h}:\n{frame}"
            );
            assert!(
                frame.contains("FLAC 16bit/44.1kHz"),
                "track quality missing on {screen:?} at {w}x{h}:\n{frame}"
            );
            assert!(
                frame.contains("晴天"),
                "current track missing on {screen:?} at {w}x{h}:\n{frame}"
            );
            assert!(
                frame.contains("音量 70%"),
                "deck volume missing on {screen:?} at {w}x{h}:\n{frame}"
            );
            if w >= 120 {
                assert!(
                    frame.contains("随机 关") && frame.contains("循环 关"),
                    "deck transport state missing on {screen:?} at {w}x{h}:\n{frame}"
                );
            }
            // One progress time per page: the dedicated detail page absorbs
            // the deck instead of showing two progress bars.
            assert_eq!(
                frame.matches("00:42 / 03:20").count(),
                1,
                "duplicated progress on {screen:?} at {w}x{h}:\n{frame}"
            );
        }
    }
}

#[test]
fn scrollbar_appears_only_when_the_list_overflows() {
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use zmuse::domain::Track;
    use zmuse::interaction::state::AppState;
    use zmuse::storage::Settings;
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);

    let make = |count: usize| {
        let tracks: Vec<Track> = (0..count)
            .map(|index| Track {
                path: PathBuf::from(format!("/music/t{index}.flac")),
                title: format!("曲目 {:03}", index + 1),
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
    };

    let short = make(5);
    let frame = render_text(&short, 80, 24, &theme);
    assert!(
        !frame.contains('┃'),
        "no scrollbar for short list:\n{frame}"
    );

    let mut long = make(200);
    long.sel_songs = 100;
    let frame = render_text(&long, 80, 24, &theme);
    assert!(frame.contains('┃'), "scrollbar thumb missing:\n{frame}");
    assert!(frame.contains("曲目 101"), "anchor row missing:\n{frame}");

    // Queue and albums lists also gain a scrollbar on overflow.
    let mut queue = make(200);
    queue.screen = Screen::Queue;
    queue.queue = (0..200).collect();
    queue.queue_pos = Some(0);
    let frame = render_text(&queue, 80, 24, &theme);
    assert!(frame.contains('┃'), "queue scrollbar missing:\n{frame}");
}

#[test]
fn current_track_row_is_marked_in_the_list_while_deck_shows_transport() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let mut state = playing_state(Screen::Songs);
    state.sel_songs = 2; // selected row differs from the playing row
    let frame = render_text(&state, 120, 40, &theme);
    // Playing marker and selected marker coexist on different rows.
    let playing_row = frame
        .lines()
        .find(|line| line.contains('▶') && line.contains("晴天"))
        .unwrap_or_else(|| panic!("playing row marker missing:\n{frame}"));
    assert!(
        playing_row.contains('▶'),
        "playing row must carry ▶:\n{playing_row}"
    );
    assert!(frame.contains('▎'), "selected marker missing:\n{frame}");
}

// ---------------------------------------------------------------------------
// Folia-inspired stage (v6): wide terminals keep a now-playing / lyrics side
// pane with the mirrored spectrum; the detail page shows a full spectrum.
// ---------------------------------------------------------------------------

fn playing_with_visual() -> zmuse::interaction::state::AppState {
    let mut state = playing_state(Screen::Songs);
    state.playback.waveform = vec![
        10, 30, 55, 80, 65, 40, 25, 60, 90, 70, 45, 20, 35, 75, 95, 50,
    ];
    state.lyrics = zmuse::domain::Lyrics {
        lines: vec![
            zmuse::domain::LyricLine {
                at_ms: 1_000,
                text: "第一句 · first line".into(),
            },
            zmuse::domain::LyricLine {
                at_ms: 40_000,
                text: "第二句 · 夜曲".into(),
            },
        ],
    };
    state
}

#[test]
fn wide_terminals_show_side_pane_with_now_playing_spectrum_and_lyrics() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let state = playing_with_visual();

    let wide = render_text(&state, 120, 40, &theme);
    assert!(wide.contains("♪ 正在播放"), "side pane missing:\n{wide}");
    assert!(wide.contains("晴天"), "current track missing:\n{wide}");
    assert!(wide.contains("FLAC 16bit/44.1kHz"));
    assert!(
        wide.contains("第一句") && wide.contains("第二句"),
        "synced lyrics preview missing:\n{wide}"
    );
    assert!(
        wide.contains('█') || wide.contains('▄') || wide.contains('▀'),
        "spectrum bars missing:\n{wide}"
    );
    // Narrow terminals keep the deck instead of the side pane.
    let narrow = render_text(&state, 80, 24, &theme);
    assert!(
        !narrow.contains("♪ 正在播放"),
        "compact layout must not show side pane:\n{narrow}"
    );
    assert!(narrow.contains("在歌曲页") || narrow.contains("晴天"));
}

#[test]
fn detail_page_has_a_full_width_mirrored_spectrum_with_gaps() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let mut state = playing_with_visual();
    state.screen = Screen::NowPlaying;
    for (w, h) in [(80u16, 24u16), (120, 40), (200, 60)] {
        let frame = render_text(&state, w, h, &theme);
        let spec_rows: Vec<&str> = frame
            .lines()
            .filter(|line| {
                line.contains("██")
                    && line.chars().any(|c| matches!(c, '▄' | '▀' | '█'))
                    && line.chars().any(|c| c == ' ')
            })
            .collect();
        assert!(
            !spec_rows.is_empty(),
            "spectrum rows missing at {w}x{h}:\n{frame}"
        );
        assert!(frame.contains("第一句") && frame.contains("第二句"));
        assert!(frame.contains("00:42 / 03:20"));
    }
}
