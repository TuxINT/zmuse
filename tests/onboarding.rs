//! First-run welcome wizard: first display, completion, draft/resume,
//! validation, and keymap coverage for the new Onboarding/Edit modes.
mod common;

use common::{fixture, press, screen_text, type_text};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use zmuse::interaction::{
    action::{Action, Effect},
    key::Key,
    keymap,
    onboarding::OnboardingStep,
    state::{AppState, Mode, Screen},
    update::update,
};
use zmuse::storage::{
    load_settings_from, needs_onboarding, save_onboarding, save_settings_to, Settings,
};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zmuse-onboard-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn first_run_wizard_walks_all_steps_validates_and_saves() {
    let dir = temp_dir("full");
    let mut state = fixture();
    state.begin_onboarding();
    assert_eq!(state.mode, Mode::Onboarding);
    assert!(state.onboarding.is_some());
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Welcome
    );
    let welcome = screen_text(&state, 100, 30);
    assert!(welcome.contains("首次配置"), "{welcome}");
    assert!(welcome.contains("欢迎"), "{welcome}");
    assert!(welcome.contains("♪  zmuse"), "{welcome}");
    assert!(
        welcome.contains("Enter 继续"),
        "footer hint must come from keymap:\n{welcome}"
    );

    // Enter -> Library, buffer prefilled with current music_dir.
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Library
    );
    assert_eq!(
        state.onboarding.as_ref().unwrap().buffer,
        state.settings.music_dir.display().to_string()
    );

    // Empty directory is rejected.
    press(&mut state, Key::Ctrl('u'));
    assert!(state.onboarding.as_ref().unwrap().buffer.is_empty());
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Library
    );
    assert!(state.status.contains("不能为空"), "status={}", state.status);
    assert!(state.onboarding.as_ref().unwrap().error.is_some());

    // Nonexistent directory is rejected.
    type_text(&mut state, "/definitely/not/here/zmuse");
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Library
    );
    assert!(
        state.status.contains("目录不存在"),
        "status={}",
        state.status
    );

    // Valid existing directory advances to Audio.
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, dir.to_str().unwrap());
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Audio
    );
    assert_eq!(state.onboarding.as_ref().unwrap().buffer, "default");
    assert_eq!(state.settings.music_dir, dir);

    // Invalid audio device is rejected; valid hw: name advances.
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "bad device!");
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Audio
    );
    assert!(state.status.contains("非法字符"), "status={}", state.status);
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "hw:CARD=PCM,DEV=0");
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Volume
    );
    assert_eq!(state.settings.audio_device, "hw:CARD=PCM,DEV=0");

    // Volume +
    press(&mut state, Key::Right);
    assert_eq!(state.settings.volume, 75);
    assert!(state.status.contains("75%"));
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Playback
    );

    // Playback: shuffle on, focus -> repeat, cycle to All.
    press(&mut state, Key::Right);
    assert!(state.settings.shuffle);
    press(&mut state, Key::Down);
    assert_eq!(state.onboarding.as_ref().unwrap().focus, 1);
    press(&mut state, Key::Right);
    assert_eq!(state.settings.repeat, zmuse::domain::Repeat::All);
    press(&mut state, Key::Up);
    assert_eq!(state.onboarding.as_ref().unwrap().focus, 0);
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Appearance
    );

    // Appearance: dark -> light.
    press(&mut state, Key::Right);
    assert_eq!(state.settings.theme, "light");
    press(&mut state, Key::Enter);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Finish
    );

    let finish = screen_text(&state, 100, 32);
    assert!(finish.contains("配置确认"), "{finish}");
    assert!(finish.contains(dir.to_str().unwrap()), "{finish}");
    assert!(finish.contains("hw:CARD=PCM,DEV=0"), "{finish}");
    assert!(finish.contains("75%"), "{finish}");
    assert!(finish.contains("全部循环"), "{finish}");
    assert!(finish.contains("light"), "{finish}");

    let effects = press(&mut state, Key::Enter);
    assert!(state.onboarding.is_none());
    assert_eq!(state.mode, Mode::Normal);
    assert!(!state.quit);
    assert!(effects.contains(&Effect::SaveSettings(state.settings.clone())));
    assert!(effects.contains(&Effect::SaveOnboarding(true)));
    assert!(effects.contains(&Effect::RescanLibrary));
    assert!(
        state.status.contains("首次配置完成"),
        "status={}",
        state.status
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn esc_on_welcome_or_ctrl_c_saves_draft_and_quits() {
    let mut state = fixture();
    state.begin_onboarding();
    press(&mut state, Key::Enter); // Library
    press(&mut state, Key::Enter); // validates current /music? fixture music_dir may not exist; use valid temp
                                   // The fixture music_dir /music may not exist, so go back to a controlled path:
    let dir = temp_dir("draft");
    state.settings.music_dir = dir.clone();
    // Start fresh wizard at Welcome with known settings.
    state.begin_onboarding();
    press(&mut state, Key::Enter); // Library
    press(&mut state, Key::Enter); // Audio (dir exists)
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Audio
    );
    press(&mut state, Key::Esc);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Library
    );
    assert_eq!(
        state.onboarding.as_ref().unwrap().buffer,
        dir.display().to_string()
    );
    press(&mut state, Key::Esc);
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Welcome
    );

    // Change volume first? At Welcome Esc aborts and quits with draft effects.
    state.settings.volume = 85;
    let effects = press(&mut state, Key::Esc);
    assert!(state.quit);
    assert!(state.onboarding.is_none());
    assert_eq!(state.mode, Mode::Normal);
    assert!(effects.contains(&Effect::SaveSettings(state.settings.clone())));
    assert!(effects.contains(&Effect::SaveOnboarding(false)));
    assert!(effects.contains(&Effect::Quit));
    assert!(state.status.contains("草稿"), "status={}", state.status);

    // Ctrl-c anywhere in the wizard behaves the same way.
    let mut state = fixture();
    state.begin_onboarding();
    state.settings.volume = 42;
    let effects = press(&mut state, Key::Ctrl('c'));
    assert!(state.quit);
    assert!(state.onboarding.is_none());
    assert!(effects.contains(&Effect::SaveSettings(state.settings.clone())));
    assert!(effects.contains(&Effect::SaveOnboarding(false)));
    assert!(effects.contains(&Effect::Quit));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn interrupted_wizard_resumes_with_saved_draft_settings() {
    let dir = temp_dir("resume");
    let draft = Settings {
        music_dir: dir.clone(),
        volume: 88,
        shuffle: true,
        repeat: zmuse::domain::Repeat::One,
        theme: "mono".into(),
        audio_device: "hw:CARD=PCH,DEV=0".into(),
    };
    save_settings_to(&dir, &draft).unwrap();
    save_onboarding(&dir, false).unwrap();
    assert!(
        needs_onboarding(&dir),
        "unfinished draft must reopen the wizard"
    );

    let loaded = load_settings_from(&dir);
    assert_eq!(loaded, draft.sanitized());
    let mut state = AppState::new(Vec::new(), BTreeSet::new(), loaded);
    state.begin_onboarding();
    press(&mut state, Key::Enter); // Library
    assert_eq!(
        state.onboarding.as_ref().unwrap().buffer,
        dir.display().to_string(),
        "resumed wizard must prefill saved draft values"
    );
    // Complete the wizard from here and verify completion marker semantics.
    let effects = {
        let mut s = state.clone();
        press(&mut s, Key::Enter); // Audio
        press(&mut s, Key::Enter); // Volume
        press(&mut s, Key::Enter); // Playback
        press(&mut s, Key::Enter); // Appearance
        press(&mut s, Key::Enter); // Finish
        press(&mut s, Key::Enter)
    };
    assert!(effects.contains(&Effect::SaveOnboarding(true)));
    save_settings_to(&dir, &state.settings).unwrap();
    save_onboarding(&dir, true).unwrap();
    assert!(
        !needs_onboarding(&dir),
        "completed wizard must not show again"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn typing_in_wizard_text_steps_never_fires_shortcuts() {
    let mut state = fixture();
    state.begin_onboarding();
    press(&mut state, Key::Enter); // Library
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "q j k n p / ?");
    assert_eq!(state.onboarding.as_ref().unwrap().buffer, "q j k n p / ?");
    assert_eq!(state.mode, Mode::Onboarding);
    assert!(!state.quit);
    assert!(state.onboarding.is_some());
    // Non-text steps reject text with visible feedback.
    let mut state = fixture();
    state.begin_onboarding();
    press(&mut state, Key::Char('x'));
    assert_eq!(
        state.onboarding.as_ref().unwrap().step,
        OnboardingStep::Welcome
    );
    assert!(
        state.status.contains("不需要输入文本"),
        "status={}",
        state.status
    );
    // Text editing keys report empty buffer.
    press(&mut state, Key::Enter); // Library
    press(&mut state, Key::Ctrl('u'));
    press(&mut state, Key::Backspace);
    assert!(state.status.contains("为空"), "status={}", state.status);
    // Adjust on Welcome has visible feedback.
    let mut state = fixture();
    state.begin_onboarding();
    press(&mut state, Key::Left);
    assert!(state.status.contains("无需调整") || state.status.contains("文本输入"));
}

#[test]
fn new_modes_are_covered_by_keymap_and_feedback() {
    // Every key resolves in Edit/Onboarding without panicking; Ctrl-c quits.
    for mode in [Mode::Edit, Mode::Onboarding] {
        for screen in Screen::all_for_tests() {
            assert_eq!(keymap::resolve(mode, screen, Key::Ctrl('c')), Action::Quit);
            let hint = keymap::hints(mode, screen, 80);
            assert!(!hint.is_empty(), "empty hints for {mode:?}/{screen:?}");
            for key in Key::all_for_tests() {
                let action = keymap::resolve(mode, screen, key);
                assert!(
                    action.is_key_driven()
                        || matches!(action, Action::InputChar(_) | Action::Unbound { .. }),
                    "{mode:?}/{screen:?}/{key:?} -> {action:?}"
                );
            }
        }
    }
    // Each Edit/Onboarding binding resolves to its own action.
    for binding in keymap::bindings() {
        if matches!(binding.mode, Some(Mode::Edit) | Some(Mode::Onboarding)) {
            assert_eq!(
                keymap::resolve(binding.mode.unwrap(), Screen::Songs, binding.key),
                binding.action,
                "binding {:?} in {:?}",
                binding.key,
                binding.mode
            );
        }
    }
    // Unbound keys in the new modes give visible feedback.
    let mut state = fixture();
    state.begin_onboarding();
    let effects = update(&mut state, Action::Unbound { key: "Tab".into() });
    assert!(effects.is_empty());
    assert!(state.status.contains("无绑定"), "status={}", state.status);
    state.begin_onboarding();
    press(&mut state, Key::Tab);
    assert_eq!(state.mode, Mode::Onboarding);
    assert!(state.status.contains("无绑定"), "status={}", state.status);

    // Edit mode unbound + printable rule.
    let mut state = fixture();
    state.screen = Screen::Settings;
    state.sel_settings = 0;
    press(&mut state, Key::Char('e'));
    assert_eq!(state.mode, Mode::Edit);
    press(&mut state, Key::Tab);
    assert_eq!(state.mode, Mode::Edit);
    assert!(state.status.contains("无绑定"), "status={}", state.status);
    let resolved = keymap::resolve(Mode::Edit, Screen::Settings, Key::Char('q'));
    assert_eq!(resolved, Action::InputChar('q'));
}
