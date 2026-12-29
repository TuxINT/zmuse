//! Contract tests for the interaction layer:
//! - every key in every mode and screen resolves to something (action or
//!   explicit `Unbound` with visible feedback);
//! - every binding row in the keymap is what `resolve` actually returns;
//! - every user-facing action is reachable from the keymap (no orphan key in
//!   the help panel, no action that only exists in code).

mod common;

use common::*;
use zmuse::interaction::{
    action::Action,
    key::Key,
    keymap,
    state::{Mode, Screen},
    update::update,
};

fn collect_bound_actions() -> Vec<Action> {
    let mut actions: Vec<Action> = keymap::bindings()
        .iter()
        .map(|b| b.action.clone())
        .collect();
    // The search typing rule is part of the keymap contract even though it is
    // not a table row (any printable char resolves to InputChar in Search).
    actions.push(Action::InputChar('x'));
    actions
}

#[test]
fn every_key_in_every_mode_and_screen_has_a_defined_outcome() {
    let mut checked = 0usize;
    let mut unbound = 0usize;
    for key in Key::all_for_tests() {
        for mode in [Mode::Normal, Mode::Search, Mode::Help] {
            for screen in Screen::all_for_tests() {
                let action = keymap::resolve(mode, screen, key);
                checked += 1;
                assert_eq!(
                    keymap::resolve(mode, screen, Key::Ctrl('c')),
                    Action::Quit,
                    "Ctrl-c must quit in {mode:?}/{screen:?}"
                );
                match action {
                    Action::Unbound { key: ref label } => {
                        unbound += 1;
                        let mut state = fixture();
                        state.mode = mode;
                        state.screen = screen;
                        let before = state.status_seq;
                        let effects = update(&mut state, action.clone());
                        assert!(
                            effects.is_empty(),
                            "unbound key must not act: {mode:?}/{screen:?}/{key:?}"
                        );
                        assert!(
                            state.status_seq > before && state.status.contains("无绑定"),
                            "unbound key must give visible feedback: {mode:?}/{screen:?}/{key:?} -> {}",
                            state.status
                        );
                        assert!(!label.is_empty());
                    }
                    Action::InputChar(character) => {
                        assert_eq!(mode, Mode::Search, "InputChar only in Search mode");
                        let mut state = fixture();
                        state.mode = Mode::Search;
                        state.screen = screen;
                        update(&mut state, action.clone());
                        assert_eq!(state.query, character.to_string());
                        assert_eq!(state.mode, Mode::Search);
                        assert!(!state.quit);
                    }
                    other => {
                        assert!(
                            other.is_key_driven(),
                            "resolver returned a non-key action {other:?} for {mode:?}/{screen:?}/{key:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(
        checked >= 3 * 9 * 60,
        "expected a broad matrix, got {checked}"
    );
    assert!(
        unbound > 0,
        "there must be intentionally unbound keys, each with feedback"
    );
}

#[test]
fn every_user_facing_action_is_reachable_from_the_keymap() {
    let bound = collect_bound_actions();
    let required: Vec<Action> = vec![
        Action::MoveUp,
        Action::MoveDown,
        Action::PageUp,
        Action::PageDown,
        Action::Top,
        Action::Bottom,
        Action::Confirm,
        Action::Back,
        Action::NextScreen,
        Action::PrevScreen,
        Action::GotoScreen(Screen::Songs),
        Action::GotoScreen(Screen::Albums),
        Action::GotoScreen(Screen::Artists),
        Action::GotoScreen(Screen::Favorites),
        Action::GotoScreen(Screen::Queue),
        Action::GotoScreen(Screen::Settings),
        Action::GotoScreen(Screen::NowPlaying),
        Action::OpenSearch,
        Action::InputChar('x'),
        Action::InputBackspace,
        Action::InputClear,
        Action::InputCommit,
        Action::InputCancel,
        Action::ToggleHelp,
        Action::CloseHelp,
        Action::HelpScroll(1),
        Action::HelpScroll(-1),
        Action::HelpScroll(10),
        Action::HelpScroll(-10),
        Action::TogglePlay,
        Action::NextTrack,
        Action::PrevTrack,
        Action::SeekRelative(-5_000),
        Action::SeekRelative(5_000),
        Action::VolumeDelta(-5),
        Action::VolumeDelta(5),
        Action::CycleShuffle,
        Action::CycleRepeat,
        Action::ToggleFavorite,
        Action::AddToQueue,
        Action::RemoveFromQueue,
        Action::ClearQueue,
        Action::AdjustSetting(-1),
        Action::AdjustSetting(1),
        Action::Quit,
    ];
    for action in &required {
        assert!(
            bound.contains(action),
            "user-facing action {action:?} is not reachable from any key"
        );
    }
    // Nothing else key-driven should be bound without being listed above.
    for action in &bound {
        assert!(
            required.contains(action),
            "binding action {action:?} is missing from the coverage list"
        );
    }
}

#[test]
fn every_binding_row_is_the_effective_binding_where_it_applies() {
    for binding in keymap::bindings() {
        if let Some(mode) = binding.mode {
            let screens: Vec<Screen> = match binding.scope {
                keymap::Scope::Global => Screen::all_for_tests().to_vec(),
                keymap::Scope::TrackLists => vec![
                    Screen::Songs,
                    Screen::AlbumTracks,
                    Screen::ArtistTracks,
                    Screen::Favorites,
                ],
                keymap::Scope::Screen(screen) => vec![screen],
            };
            for screen in screens {
                if binding.mode == Some(Mode::Normal) && binding.scope == keymap::Scope::Global {
                    // Skip when a screen-specific binding owns this key there.
                    let action = keymap::resolve(mode, screen, binding.key);
                    if action != binding.action {
                        let effective = keymap::effective_bindings(mode, screen);
                        assert!(
                            effective
                                .iter()
                                .any(|b| b.key == binding.key && b.action == action),
                            "global binding {:?} unexpectedly shadowed on {screen:?} by {action:?}",
                            binding.key
                        );
                        continue;
                    }
                }
                assert_eq!(
                    keymap::resolve(mode, screen, binding.key),
                    binding.action,
                    "binding {:?} in {mode:?}/{screen:?}",
                    binding.key
                );
            }
        }
    }
}

#[test]
fn hints_and_help_are_derived_from_the_binding_table() {
    for binding in keymap::bindings() {
        if !binding.help.is_empty() {
            let help = keymap::help_lines();
            let found = help.iter().any(|line| match line {
                keymap::HelpLine::Row { text, .. } => text == binding.help,
                _ => false,
            });
            assert!(found, "help missing binding text: {}", binding.help);
        }
    }
    for mode in [Mode::Normal, Mode::Search, Mode::Help] {
        for screen in Screen::all_for_tests() {
            for width in [20u16, 40, 80, 120] {
                let line = keymap::hints(mode, screen, width as usize);
                assert!(!line.is_empty(), "empty hint for {mode:?}/{screen:?}");
                assert!(
                    unicode_width_len(&line) <= width as usize,
                    "hint wider than {width}: {line}"
                );
            }
        }
    }
}

fn unicode_width_len(text: &str) -> usize {
    // Local wrapper so this integration test does not need unicode-width as a
    // direct dev-dependency.
    text.chars()
        .map(|c| if c as u32 > 0x2e80 { 2 } else { 1 })
        .sum()
}

#[test]
fn keymap_inventory_is_printed_for_review() {
    let mut normal = 0;
    let mut search = 0;
    let mut help = 0;
    let mut edit = 0;
    let mut onboarding = 0;
    let mut any = 0;
    println!("\n=== 键位表清单（来自 keymap::bindings()）===");
    for binding in keymap::bindings() {
        match binding.mode {
            None => any += 1,
            Some(Mode::Normal) => normal += 1,
            Some(Mode::Search) => search += 1,
            Some(Mode::Help) => help += 1,
            Some(Mode::Edit) => edit += 1,
            Some(Mode::Onboarding) => onboarding += 1,
        }
        let mode = binding
            .mode
            .map(|m| format!("{m:?}"))
            .unwrap_or_else(|| "Any".into());
        let scope = match binding.scope {
            keymap::Scope::Global => "global".to_string(),
            keymap::Scope::TrackLists => "track-lists".into(),
            keymap::Scope::Screen(screen) => format!("{screen:?}"),
        };
        println!(
            "{mode:8} {scope:12} {:10} -> {:<30} short={:<20} | {}",
            binding.key.label(),
            format!("{:?}", binding.action),
            binding.short,
            binding.help
        );
    }
    println!(
        "total={} normal={} search={} help={} edit={} onboarding={} any={}",
        keymap::bindings().len(),
        normal,
        search,
        help,
        edit,
        onboarding,
        any
    );
    assert_eq!(any, 1, "Ctrl-c is the single any-mode binding");
}

#[test]
fn mode_transitions_are_reversible_and_never_leak_keys() {
    let mut state = fixture();
    // Normal -> Search -> Normal keeps the query on Enter, drops it on Esc.
    press(&mut state, Key::Char('/'));
    type_text(&mut state, "q n");
    press(&mut state, Key::Enter);
    assert_eq!(state.mode, Mode::Normal);
    assert_eq!(state.query, "q n");
    press(&mut state, Key::Char('/'));
    assert_eq!(state.mode, Mode::Search);
    assert!(state.query.is_empty());
    press(&mut state, Key::Esc);
    assert_eq!(state.mode, Mode::Normal);
    assert!(state.query.is_empty());

    // Normal -> Help -> Normal: 'q' closes help instead of quitting.
    press(&mut state, Key::Char('?'));
    assert_eq!(state.mode, Mode::Help);
    press(&mut state, Key::Char('q'));
    assert_eq!(state.mode, Mode::Normal);
    assert!(!state.quit);
}
