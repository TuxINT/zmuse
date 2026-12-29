//! Dump styled cells for a TUI frame as JSON (used to render PNG screenshots).
//! Usage: cargo run --release --example ui_shot -- <state> <out.json> [w] [h]
use ratatui::backend::TestBackend;
use ratatui::style::Color;
use ratatui::Terminal;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use zmuse::domain::{LyricLine, Lyrics, Track};
use zmuse::interaction::onboarding::OnboardingStep;
use zmuse::interaction::state::{AppState, Screen};
use zmuse::storage::Settings;
use zmuse::ui::render;
use zmuse::ui::theme::{Capability, Palette, Theme};

fn track(index: usize) -> Track {
    Track {
        path: PathBuf::from(format!("/music/album/track-{index:02}.flac")),
        title: format!("曲目 {index:02} · 夜色温柔"),
        artist: if index % 2 == 0 {
            "周杰伦"
        } else {
            "朴树"
        }
        .into(),
        album: if index % 2 == 0 {
            "叶惠美"
        } else {
            "猎户星座"
        }
        .into(),
        album_artist: String::new(),
        track_no: Some(index as u32),
        disc_no: None,
        year: Some(2003),
        duration_secs: Some(223),
        sample_rate: Some(44_100),
        bit_depth: Some(16),
        codec: "FLAC".into(),
    }
}

fn fixture(tracks: usize) -> AppState {
    let list: Vec<Track> = (1..=tracks).map(track).collect();
    let mut favorites = BTreeSet::new();
    favorites.insert(list[0].path.to_string_lossy().to_string());
    let mut settings = Settings::default();
    settings.music_dir = PathBuf::from("/home/you/Music");
    settings.volume = 70;
    settings.theme = "dark".into();
    let mut state = AppState::new(list, favorites, settings);
    state.sel_songs = 1;
    state
}

fn onboarding(step: OnboardingStep) -> AppState {
    let mut state = fixture(12);
    state.begin_onboarding();
    let music = state.settings.music_dir.display().to_string();
    let audio = state.settings.audio_device.clone();
    let onboarding = state.onboarding.as_mut().unwrap();
    onboarding.step = step;
    onboarding.buffer = match step {
        OnboardingStep::Library => music,
        OnboardingStep::Audio => audio,
        _ => String::new(),
    };
    if step == OnboardingStep::Playback {
        onboarding.focus = 1;
    }
    state
}

fn color_json(color: Color) -> Value {
    match color {
        Color::Reset => Value::Null,
        Color::Rgb(r, g, b) => json!([r, g, b]),
        Color::Indexed(index) => json!({"indexed": index}),
        other => json!(format!("{other:?}")),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let state_name = args
        .first()
        .map(|s| s.as_str())
        .unwrap_or("onboarding_welcome");
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "/tmp/frame.json".into());
    let width: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
    let height: u16 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30);
    let state = match state_name {
        "onboarding_welcome" => onboarding(OnboardingStep::Welcome),
        "onboarding_library" => onboarding(OnboardingStep::Library),
        "onboarding_audio" => onboarding(OnboardingStep::Audio),
        "onboarding_volume" => onboarding(OnboardingStep::Volume),
        "onboarding_playback" => onboarding(OnboardingStep::Playback),
        "onboarding_appearance" => onboarding(OnboardingStep::Appearance),
        "onboarding_finish" => onboarding(OnboardingStep::Finish),
        "settings" => {
            let mut s = fixture(12);
            s.screen = Screen::Settings;
            s.sel_settings = 0;
            s
        }
        "now_playing" => {
            let mut s = fixture(12);
            s.screen = Screen::NowPlaying;
            s.queue = (0..12).collect();
            s.queue_pos = Some(1);
            s.playback.loaded = true;
            s.playback.playing = true;
            s.playback.position_ms = 83_500;
            s.playback.duration_ms = Some(223_000);
            s.playback.waveform = vec![8, 18, 30, 44, 60, 72, 88, 76, 55, 40, 66, 90, 82, 60];
            s.lyrics = Lyrics {
                lines: vec![
                    LyricLine {
                        at_ms: 80_000,
                        text: "故事的小黄花".into(),
                    },
                    LyricLine {
                        at_ms: 84_000,
                        text: "童年的荡秋千".into(),
                    },
                ],
            };
            s
        }
        _ => fixture(12),
    };
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("backend");
    terminal
        .draw(|frame| render::render_with_theme(frame, &state, &theme))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    let mut cells = Vec::new();
    for y in 0..height {
        let mut row = Vec::new();
        for x in 0..width {
            let cell = &buffer[(x, y)];
            let mut modifiers = Vec::new();
            let modifier = cell.modifier;
            if modifier.contains(ratatui::style::Modifier::BOLD) {
                modifiers.push("bold");
            }
            if modifier.contains(ratatui::style::Modifier::DIM) {
                modifiers.push("dim");
            }
            if modifier.contains(ratatui::style::Modifier::REVERSED) {
                modifiers.push("reversed");
            }
            row.push(json!({
                "s": cell.symbol(),
                "fg": color_json(cell.fg),
                "bg": color_json(cell.bg),
                "m": modifiers,
            }));
        }
        cells.push(row);
    }
    let doc = json!({"width": width, "height": height, "rows": cells});
    fs::write(&out, serde_json::to_string(&doc).expect("json")).expect("write frame");
    println!("wrote {}", out);
}
