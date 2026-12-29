//! Narrow terminal (60 cols), TERM=dumb/mono and capability-chain rendering
//! contract for the Miyu-style onboarding wizard.
mod common;

use common::fixture;
use ratatui::backend::TestBackend;
use ratatui::style::Color;
use ratatui::Terminal;
use unicode_width::UnicodeWidthStr;
use zmuse::interaction::onboarding::OnboardingStep;
use zmuse::ui::render;
use zmuse::ui::theme::{Capability, Palette, Theme};

fn width_ok_render(
    state: &zmuse::interaction::state::AppState,
    w: u16,
    h: u16,
    theme: &Theme,
) -> (String, Vec<(Color, Color)>) {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).expect("backend");
    terminal
        .draw(|frame| render::render_with_theme(frame, state, theme))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    let mut lines = Vec::new();
    let mut colors = Vec::new();
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        let mut x = area.left();
        while x < area.right() {
            let cell = &buffer[(x, y)];
            let symbol = cell.symbol();
            line.push_str(symbol);
            colors.push((cell.fg, cell.bg));
            x += symbol.width().max(1) as u16;
        }
        assert!(
            line.width() <= w as usize,
            "line wider than {w} at row {y}: {line:?}"
        );
        lines.push(line.trim_end().to_string());
    }
    (lines.join("\n"), colors)
}

fn onboarding_at(step: OnboardingStep) -> zmuse::interaction::state::AppState {
    let mut state = fixture();
    state.begin_onboarding();
    let onboarding = state.onboarding.as_mut().unwrap();
    onboarding.step = step;
    onboarding.buffer = match step {
        OnboardingStep::Library => state.settings.music_dir.display().to_string(),
        OnboardingStep::Audio => "default".into(),
        _ => String::new(),
    };
    state
}

#[test]
fn onboarding_fits_60_columns_in_every_step_and_capability() {
    let caps = [
        Capability::TrueColor,
        Capability::Ansi256,
        Capability::Ansi16,
        Capability::Mono,
    ];
    for cap in caps {
        for palette in [Palette::Dark, Palette::Light] {
            let theme = Theme::with_capability(palette, cap);
            for step in OnboardingStep::ALL {
                let state = onboarding_at(step);
                let (frame, _) = width_ok_render(&state, 60, 20, &theme);
                assert!(frame.contains("首次配置"), "60x20 {step:?}:\n{frame}");
                assert!(
                    frame.contains(step.short_title()),
                    "60x20 progress missing {step:?}:\n{frame}"
                );
                assert!(frame.contains("Enter 继续"), "60x20 hints:\n{frame}");
                assert!(
                    frame.contains('╭')
                        && frame.contains('╰')
                        && frame.contains('╮')
                        && frame.contains('╯'),
                    "60x20 card border:\n{frame}"
                );
                // Every progress step name is still present at 60 columns
                // (narrow connector mode), not only the current step.
                for other in OnboardingStep::ALL {
                    assert!(
                        frame.contains(other.short_title()),
                        "60x20 progress hides {}:\n{frame}",
                        other.short_title()
                    );
                }
                assert!(
                    frame.contains(" ♪ zmuse · 首次配置") || frame.contains("♪ zmuse · 首次配置")
                );
            }
        }
    }
}

#[test]
fn onboarding_error_and_finish_remain_visible_at_60_columns() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let mut state = onboarding_at(OnboardingStep::Library);
    state.onboarding.as_mut().unwrap().buffer.clear();
    state.onboarding.as_mut().unwrap().error = Some("音乐目录不能为空".into());
    let (frame, _) = width_ok_render(&state, 60, 20, &theme);
    assert!(frame.contains("⚠ 音乐目录不能为空"), "{frame}");

    let finish = onboarding_at(OnboardingStep::Finish);
    let (frame, _) = width_ok_render(&finish, 60, 20, &theme);
    assert!(frame.contains("配置确认"), "{frame}");
}

#[test]
fn mono_and_ansi_chains_never_emit_unsupported_colors() {
    for step in OnboardingStep::ALL {
        let state = onboarding_at(step);
        let mono = Theme::with_capability(Palette::Dark, Capability::Mono);
        let (_, colors) = width_ok_render(&state, 80, 24, &mono);
        for (fg, bg) in colors {
            assert_eq!(fg, Color::Reset, "mono fg must be unset ({step:?})");
            assert_eq!(bg, Color::Reset, "mono bg must be unset ({step:?})");
        }
        let ansi16 = Theme::with_capability(Palette::Dark, Capability::Ansi16);
        let (_, colors) = width_ok_render(&state, 80, 24, &ansi16);
        for (fg, bg) in colors {
            assert!(
                !matches!(fg, Color::Rgb(..) | Color::Indexed(..)),
                "ansi16 fg must be named ({step:?}): {fg:?}"
            );
            assert!(
                !matches!(bg, Color::Rgb(..) | Color::Indexed(..)),
                "ansi16 bg must be named ({step:?}): {bg:?}"
            );
        }
        let ansi256 = Theme::with_capability(Palette::Dark, Capability::Ansi256);
        let (_, colors) = width_ok_render(&state, 80, 24, &ansi256);
        for (fg, bg) in colors {
            assert!(
                !matches!(fg, Color::Rgb(..)) && !matches!(bg, Color::Rgb(..)),
                "ansi256 must not use rgb ({step:?})"
            );
        }
        let tc = Theme::with_capability(Palette::Dark, Capability::TrueColor);
        let (_, colors) = width_ok_render(&state, 80, 24, &tc);
        assert!(
            colors
                .iter()
                .any(|(fg, bg)| matches!(fg, Color::Rgb(..)) || matches!(bg, Color::Rgb(..))),
            "truecolor should use rgb colors ({step:?})"
        );
    }
}

#[test]
fn dumb_terminal_is_detected_as_mono() {
    assert_eq!(
        Capability::detect_with(false, "truecolor", "dumb"),
        Capability::Mono
    );
    assert_eq!(Capability::detect_with(false, "", "dumb"), Capability::Mono);
    // Existing mapping stays intact for normal terminals.
    assert_eq!(
        Capability::detect_with(false, "", "xterm"),
        Capability::Ansi16
    );
    assert_eq!(
        Capability::detect_with(false, "", "xterm-256color"),
        Capability::Ansi256
    );
}

#[test]
fn onboarding_layout_marks_and_progress_follow_miyu_tokens() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let state = onboarding_at(OnboardingStep::Volume);
    let (frame, _) = width_ok_render(&state, 120, 40, &theme);
    let lines: Vec<&str> = frame.lines().collect();
    // Progress line uses ● done / ◉ now / ○ todo and the rule token.
    let progress = lines
        .iter()
        .find(|line| line.contains("◉ 音量"))
        .expect("progress line with current mark");
    assert!(progress.contains("● 欢迎"), "{progress}");
    assert!(progress.contains("○ 播放"), "{progress}");
    assert!(progress.contains("──"), "{progress}");
    // Wide terminals show the decorative figure next to the card.
    assert!(
        frame.contains("│ ♪  │"),
        "figure hidden at 120 cols:\n{frame}"
    );
    // Narrow terminals hide the figure and still show the card.
    let (narrow, _) = width_ok_render(&state, 80, 24, &theme);
    assert!(!narrow.contains("│ ♪  │"), "figure should hide:\n{narrow}");
    // Focus pointer rows use ❯ and fields use the caret mark.
    let playback = onboarding_at(OnboardingStep::Playback);
    let (frame, _) = width_ok_render(&playback, 120, 40, &theme);
    assert!(frame.contains("❯ 随机播放"), "{frame}");
    let library = onboarding_at(OnboardingStep::Library);
    let (frame, _) = width_ok_render(&library, 120, 40, &theme);
    assert!(frame.contains("❯"), "{frame}");
    assert!(frame.contains('▏'), "caret missing:\n{frame}");
}
