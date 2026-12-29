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
