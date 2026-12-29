//! Onboarding wizard + detailed settings visual contract and golden snapshots.
mod common;

use common::fixture;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::fs;
use std::path::PathBuf;
use unicode_width::UnicodeWidthStr;
use zmuse::interaction::{
    onboarding::{OnboardingState, OnboardingStep},
    state::{Mode, Screen, SettingsEdit},
};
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
    let lines = buffer_lines(terminal.backend().buffer());
    for line in &lines {
        assert!(line.width() <= w as usize, "line wider than {w}: {line:?}");
    }
    lines.join("\n")
}

fn onboarding_at(step: OnboardingStep) -> zmuse::interaction::state::AppState {
    let mut state = fixture();
    state.begin_onboarding();
    let onboarding = state.onboarding.as_mut().unwrap();
    onboarding.step = step;
    onboarding.buffer = match step {
        OnboardingStep::Library => state_music_dir(),
        OnboardingStep::Audio => "default".into(),
        _ => String::new(),
    };
    state
}

fn state_music_dir() -> String {
    fixture().settings.music_dir.display().to_string()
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
        fs::write(&path, format!("{text}\n")).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {} (run UPDATE_GOLDEN=1)", path.display()));
    assert_eq!(format!("{text}\n"), expected, "golden mismatch for {name}");
}

#[test]
fn onboarding_and_settings_sources_use_theme_tokens_only() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["src/ui/onboarding.rs", "src/ui/render.rs"] {
        let source = fs::read_to_string(root.join(file)).expect(file);
        assert!(!source.contains("Color::"), "{file} has literal colors");
        assert!(
            !source.contains("Indexed(") && !source.contains("Rgb("),
            "{file} has raw colors"
        );
    }
    let onboarding_src = fs::read_to_string(root.join("src/ui/onboarding.rs")).unwrap();
    assert!(onboarding_src.contains("settings_registry.find("));
    assert!(onboarding_src.contains("field.description"));
    // No duplicate hand-written key hints in the wizard body.
    assert!(!onboarding_src.contains("按 Enter"));
    assert!(!onboarding_src.contains("按 Esc"));
}

#[test]
fn onboarding_wizard_renders_every_step_in_all_capabilities_and_sizes() {
    let caps = [
        Capability::TrueColor,
        Capability::Ansi256,
        Capability::Ansi16,
        Capability::Mono,
    ];
    let sizes = [(80u16, 24u16), (120, 40), (200, 60)];
    for cap in caps {
        for palette in [Palette::Dark, Palette::Light] {
            let theme = Theme::with_capability(palette, cap);
            for (w, h) in sizes {
                for step in OnboardingStep::ALL {
                    let state = onboarding_at(step);
                    let frame = render_text(&state, w, h, &theme);
                    assert!(
                        frame.contains("首次配置"),
                        "step {step:?} {w}x{h}:\n{frame}"
                    );
                    assert!(
                        frame.contains(step.short_title()),
                        "stepper missing {step:?}:\n{frame}"
                    );
                    assert!(
                        frame.contains("Enter 继续"),
                        "keymap footer hint missing:\n{frame}"
                    );
                    assert!(
                        frame.contains('╭') && frame.contains('╰'),
                        "panel border missing:\n{frame}"
                    );
                }
                // Key step contents.
                let welcome = render_text(&onboarding_at(OnboardingStep::Welcome), w, h, &theme);
                assert!(welcome.contains("♪  zmuse") && welcome.contains("本地 Hi-Fi"));
                let library = onboarding_at(OnboardingStep::Library);
                let frame = render_text(&library, w, h, &theme);
                assert!(frame.contains("音乐目录") && frame.contains("默认 ~/Music"));
                let audio = onboarding_at(OnboardingStep::Audio);
                let frame = render_text(&audio, w, h, &theme);
                assert!(frame.contains("输出设备") && frame.contains("hw:CARD="));
                let volume = onboarding_at(OnboardingStep::Volume);
                let frame = render_text(&volume, w, h, &theme);
                assert!(frame.contains("70%") && frame.contains("默认 70%"));
                let playback = onboarding_at(OnboardingStep::Playback);
                let frame = render_text(&playback, w, h, &theme);
                assert!(frame.contains("随机播放") && frame.contains("循环模式"));
                let appearance = onboarding_at(OnboardingStep::Appearance);
                let frame = render_text(&appearance, w, h, &theme);
                assert!(
                    frame.contains("dark") && frame.contains("light") && frame.contains("mono")
                );
                let finish = onboarding_at(OnboardingStep::Finish);
                let frame = render_text(&finish, w, h, &theme);
                assert!(
                    frame.contains("配置确认") && frame.contains("~/.config/zmuse/config.toml")
                );
            }
            // Error state is visible in the wizard.
            let mut state = onboarding_at(OnboardingStep::Library);
            state.onboarding.as_mut().unwrap().buffer.clear();
            state.onboarding.as_mut().unwrap().error = Some("音乐目录不能为空".into());
            let frame = render_text(&state, 100, 30, &theme);
            assert!(frame.contains("⚠ 音乐目录不能为空"), "{frame}");
        }
    }
}

#[test]
fn detailed_settings_and_edit_mode_render_in_all_capabilities() {
    let caps = [
        Capability::TrueColor,
        Capability::Ansi256,
        Capability::Ansi16,
        Capability::Mono,
    ];
    for cap in caps {
        let theme = Theme::with_capability(Palette::Dark, cap);
        let mut state = fixture();
        state.screen = Screen::Settings;
        state.sel_settings = 0;
        let frame = render_text(&state, 120, 40, &theme);
        assert!(
            frame.contains("曲库")
                && frame.contains("音频")
                && frame.contains("播放")
                && frame.contains("外观")
        );
        assert!(frame.contains("本地曲库根目录") && frame.contains("默认 ~/Music"));
        assert!(frame.contains("e 编辑"));

        // Inline edit mode
        state.mode = Mode::Edit;
        state.editing = Some(SettingsEdit {
            field_index: 0,
            buffer: "/tmp/example".into(),
        });
        let frame = render_text(&state, 120, 40, &theme);
        assert!(frame.contains("[编辑]"), "{frame}");
        assert!(frame.contains("编辑中：/tmp/example▌"), "{frame}");
    }
}

#[test]
fn golden_onboarding_welcome_dark_truecolor_120x40() {
    let state = onboarding_at(OnboardingStep::Welcome);
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    check_golden(
        "onboarding_welcome-dark-truecolor-120x40",
        &render_text(&state, 120, 40, &theme),
    );
}

#[test]
fn golden_onboarding_library_error_dark_ansi16_80x24() {
    let mut state = onboarding_at(OnboardingStep::Library);
    state.onboarding.as_mut().unwrap().buffer = "/definitely/not/here".into();
    state.onboarding.as_mut().unwrap().error =
        Some("目录不存在或不是文件夹：/definitely/not/here".into());
    let theme = Theme::with_capability(Palette::Dark, Capability::Ansi16);
    check_golden(
        "onboarding_library_error-dark-ansi16-80x24",
        &render_text(&state, 80, 24, &theme),
    );
}

#[test]
fn golden_onboarding_volume_mono_80x24() {
    let mut state = onboarding_at(OnboardingStep::Volume);
    state.settings.volume = 75;
    let theme = Theme::with_capability(Palette::Mono, Capability::Mono);
    check_golden(
        "onboarding_volume-mono-mono-80x24",
        &render_text(&state, 80, 24, &theme),
    );
}

#[test]
fn golden_settings_detailed_dark_truecolor_120x40() {
    let mut state = fixture();
    state.screen = Screen::Settings;
    state.sel_settings = 1;
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    check_golden(
        "settings_detailed-dark-truecolor-120x40",
        &render_text(&state, 120, 40, &theme),
    );
}

#[test]
fn golden_settings_edit_mono_80x24() {
    let mut state = fixture();
    state.screen = Screen::Settings;
    state.sel_settings = 0;
    state.mode = Mode::Edit;
    state.editing = Some(SettingsEdit {
        field_index: 0,
        buffer: "/music/lossless".into(),
    });
    let theme = Theme::with_capability(Palette::Mono, Capability::Mono);
    check_golden(
        "settings_edit-mono-mono-80x24",
        &render_text(&state, 80, 24, &theme),
    );
}

#[test]
fn onboarding_state_default_and_step_helpers_are_consistent() {
    let state = OnboardingState::new();
    assert_eq!(state.step, OnboardingStep::Welcome);
    assert_eq!(OnboardingStep::Welcome.index(), 0);
    assert_eq!(OnboardingStep::Finish.index() + 1, OnboardingStep::count());
    assert_eq!(
        OnboardingStep::Welcome.next(),
        Some(OnboardingStep::Library)
    );
    assert_eq!(OnboardingStep::Welcome.previous(), None);
    assert_eq!(OnboardingStep::Finish.next(), None);
    assert_eq!(
        OnboardingStep::Finish.previous(),
        Some(OnboardingStep::Appearance)
    );
}
