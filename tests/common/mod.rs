//! Shared fixtures for the integration tests: a 5-track synthetic library and
//! helpers that drive the real keymap + update + render pipeline.

#![allow(dead_code)]

use ratatui::buffer::Buffer;
use std::collections::BTreeSet;
use std::path::PathBuf;
use zmuse::{
    domain::Track,
    interaction::{action::Effect, key::Key, keymap, state::AppState, update::update},
    storage::Settings,
};

pub fn track(title: &str, artist: &str, album: &str, album_artist: &str) -> Track {
    Track {
        path: PathBuf::from(format!("/music/{artist}/{album}/{title}.flac")),
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        album_artist: album_artist.into(),
        track_no: None,
        disc_no: None,
        year: Some(2003),
        duration_secs: Some(200),
        sample_rate: Some(44_100),
        bit_depth: Some(16),
        codec: "FLAC".into(),
    }
}

pub fn fixture() -> AppState {
    let tracks = vec![
        track("晴天", "周杰伦", "叶惠美", ""),
        track("稻香", "周杰伦", "魔杰座", ""),
        track("夜曲", "周杰伦", "十一月的萧邦", ""),
        track("平凡之路", "朴树", "猎户星座", "朴树"),
        track("生如夏花", "朴树", "生如夏花", "朴树"),
    ];
    let mut settings = Settings::default();
    settings.music_dir = PathBuf::from("/music");
    settings.volume = 70;
    AppState::new(tracks, BTreeSet::new(), settings)
}

/// One key press through the real resolver and the pure update function.
pub fn press(state: &mut AppState, key: Key) -> Vec<Effect> {
    let action = keymap::resolve(state.mode, state.screen, key);
    update(state, action)
}

pub fn type_text(state: &mut AppState, text: &str) {
    for character in text.chars() {
        press(state, Key::Char(character));
    }
}

/// Render the real UI into a ratatui `TestBackend` buffer (no terminal needed).
pub fn draw(state: &AppState, width: u16, height: u16) -> Vec<String> {
    use ratatui::{backend::TestBackend, Terminal};
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    let palette = zmuse::ui::theme::Palette::from_name(&state.theme_name());
    terminal
        .draw(|frame| zmuse::ui::render::render(frame, state, palette))
        .expect("draw");
    buffer_lines(terminal.backend().buffer())
}

pub fn buffer_lines(buffer: &Buffer) -> Vec<String> {
    use unicode_width::UnicodeWidthStr;
    let area = buffer.area;
    let mut lines = Vec::new();
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        let mut x = area.left();
        while x < area.right() {
            let symbol = buffer[(x, y)].symbol();
            line.push_str(symbol);
            // Wide glyphs occupy the next cell too; skip the continuation cell.
            x += symbol.width().max(1) as u16;
        }
        lines.push(line.trim_end().to_string());
    }
    lines
}

pub fn screen_text(state: &AppState, width: u16, height: u16) -> String {
    draw(state, width, height).join("\n")
}
