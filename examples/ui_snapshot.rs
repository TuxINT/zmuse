//! Render deterministic TUI snapshots (text) for visual review/golden tests.
//! Usage: cargo run --release --example ui_snapshot -- <out-dir> <capability>
//! capacity: truecolor | ansi256 | ansi16 | mono
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use unicode_width::UnicodeWidthStr;
use zmuse::domain::{LyricLine, Lyrics, Track};
use zmuse::interaction::onboarding::OnboardingStep;
use zmuse::interaction::state::{AppState, Mode, Screen, SettingsEdit};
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
    if tracks > 0 {
        favorites.insert(list[0].path.to_string_lossy().to_string());
        favorites.insert(list[2.min(tracks - 1)].path.to_string_lossy().to_string());
    }
    let mut settings = Settings::default();
    settings.music_dir = PathBuf::from("/music");
    settings.volume = 72;
    settings.theme = "dark".into();
    let mut state = AppState::new(list, favorites, settings);
    state.sel_songs = 2;
    state
}

fn state_songs() -> AppState {
    fixture(12)
}

fn state_queue() -> AppState {
    let mut state = fixture(12);
    state.screen = Screen::Queue;
    state.queue = (0..12).collect();
    state.queue_pos = Some(1);
    state.sel_queue = 3;
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 83_500;
    state.playback.duration_ms = Some(223_000);
    state
}

fn state_empty_queue() -> AppState {
    let mut state = fixture(12);
    state.screen = Screen::Queue;
    state
}

fn state_help() -> AppState {
    let mut state = fixture(4);
    state.mode = Mode::Help;
    state.help_scroll = 0;
    state
}

fn state_now_playing() -> AppState {
    let mut state = fixture(12);
    state.screen = Screen::NowPlaying;
    state.queue = (0..12).collect();
    state.queue_pos = Some(1);
    state.playback.loaded = true;
    state.playback.playing = true;
    state.playback.position_ms = 83_500;
    state.playback.duration_ms = Some(223_000);
    state.playback.waveform = vec![
        8, 18, 30, 44, 60, 72, 88, 76, 55, 40, 66, 90, 82, 60, 35, 22, 48, 70, 86, 78, 64, 42, 26,
        14, 30, 52, 74, 88, 92, 70, 50, 30, 18, 24, 40, 58, 76, 68, 46, 28,
    ];
    state.lyrics = Lyrics {
        lines: vec![
            LyricLine {
                at_ms: 80_000,
                text: "故事的小黄花".into(),
            },
            LyricLine {
                at_ms: 82_000,
                text: "从出生那年就飘着".into(),
            },
            LyricLine {
                at_ms: 84_000,
                text: "童年的荡秋千".into(),
            },
            LyricLine {
                at_ms: 86_000,
                text: "随记忆一直晃到现在".into(),
            },
        ],
    };
    state.lyrics_track = Some(1);
    state.query.clear();
    state
}

fn state_now_playing_empty() -> AppState {
    let mut state = fixture(4);
    state.screen = Screen::NowPlaying;
    state
}

fn state_settings() -> AppState {
    let mut state = fixture(4);
    state.screen = Screen::Settings;
    state.sel_settings = 1;
    state
}

fn state_search() -> AppState {
    let mut state = fixture(12);
    state.mode = Mode::Search;
    state.query = "曲目".into();
    state
}

fn state_albums() -> AppState {
    let mut state = fixture(12);
    state.screen = Screen::Albums;
    state.sel_albums = 1;
    state
}

fn state_onboarding(step: OnboardingStep) -> AppState {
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

fn state_settings_edit() -> AppState {
    let mut state = fixture(12);
    state.screen = Screen::Settings;
    state.sel_settings = 0;
    state.mode = Mode::Edit;
    state.editing = Some(SettingsEdit {
        field_index: 0,
        buffer: "/music/lossless".into(),
    });
    state
}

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

fn snapshot(state: &AppState, width: u16, height: u16, theme: &Theme) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("backend");
    terminal
        .draw(|frame| render::render_with_theme(frame, state, theme))
        .expect("draw");
    buffer_lines(terminal.backend().buffer()).join("\n")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(
        args.first()
            .map(|s| s.as_str())
            .unwrap_or("docs/ui-snapshots/tmp"),
    );
    let capability = match args.get(1).map(|s| s.as_str()).unwrap_or("truecolor") {
        "ansi256" => Capability::Ansi256,
        "ansi16" => Capability::Ansi16,
        "mono" => Capability::Mono,
        _ => Capability::TrueColor,
    };
    fs::create_dir_all(&out).expect("out dir");
    let cap_name = match capability {
        Capability::TrueColor => "truecolor",
        Capability::Ansi256 => "ansi256",
        Capability::Ansi16 => "ansi16",
        Capability::Mono => "mono",
    };
    let themes: Vec<(&str, Theme)> = match capability {
        Capability::TrueColor => vec![
            (
                "dark",
                Theme::with_capability(Palette::Dark, Capability::TrueColor),
            ),
            (
                "light",
                Theme::with_capability(Palette::Light, Capability::TrueColor),
            ),
        ],
        Capability::Ansi256 => vec![(
            "dark",
            Theme::with_capability(Palette::Dark, Capability::Ansi256),
        )],
        Capability::Ansi16 => vec![(
            "dark",
            Theme::with_capability(Palette::Dark, Capability::Ansi16),
        )],
        Capability::Mono => vec![(
            "mono",
            Theme::with_capability(Palette::Mono, Capability::Mono),
        )],
    };
    let sizes = [(80u16, 24u16), (120, 40), (200, 60)];
    let states: Vec<(&str, AppState)> = vec![
        ("songs", state_songs()),
        ("albums", state_albums()),
        ("queue", state_queue()),
        ("queue_empty", state_empty_queue()),
        ("search", state_search()),
        ("settings", state_settings()),
        ("settings_edit", state_settings_edit()),
        (
            "onboarding_welcome",
            state_onboarding(OnboardingStep::Welcome),
        ),
        (
            "onboarding_library",
            state_onboarding(OnboardingStep::Library),
        ),
        ("onboarding_audio", state_onboarding(OnboardingStep::Audio)),
        (
            "onboarding_volume",
            state_onboarding(OnboardingStep::Volume),
        ),
        (
            "onboarding_playback",
            state_onboarding(OnboardingStep::Playback),
        ),
        (
            "onboarding_appearance",
            state_onboarding(OnboardingStep::Appearance),
        ),
        (
            "onboarding_finish",
            state_onboarding(OnboardingStep::Finish),
        ),
        ("now_playing", state_now_playing()),
        ("now_playing_empty", state_now_playing_empty()),
        ("help", state_help()),
    ];
    let mut count = 0;
    for (palette_name, theme) in &themes {
        for (state_name, state) in &states {
            for (w, h) in sizes {
                let text = snapshot(state, w, h, theme);
                let file = out.join(format!(
                    "{state_name}-{palette_name}-{cap_name}-{w}x{h}.txt"
                ));
                fs::write(&file, text + "\n").expect("write snapshot");
                count += 1;
            }
        }
    }
    println!("wrote {count} snapshots to {}", out.display());
}
