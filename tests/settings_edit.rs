//! Detailed settings screen: inline text edit (Mode::Edit), schema-driven
//! rows/validation, and future plugin field registration.
mod common;

use common::{fixture, press, screen_text, type_text};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use zmuse::interaction::{
    action::Effect,
    key::Key,
    state::{Mode, Screen},
    update::update,
    Action,
};
use zmuse::settings_schema::{FieldKind, SettingField, SettingGroup, SettingsRegistry};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zmuse-settings-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn open_settings(state: &mut zmuse::interaction::state::AppState) {
    state.screen = Screen::Settings;
    state.mode = Mode::Normal;
}

#[test]
fn detailed_settings_screen_shows_groups_descriptions_defaults_and_ranges() {
    let mut state = fixture();
    open_settings(&mut state);
    state.sel_settings = 0;
    let frame = screen_text(&state, 120, 40);
    for group in ["曲库", "音频", "播放", "外观"] {
        assert!(frame.contains(group), "group {group} missing:\n{frame}");
    }
    for label in [
        "音乐目录",
        "音量",
        "随机播放",
        "循环模式",
        "主题",
        "输出设备",
    ] {
        assert!(frame.contains(label), "label {label} missing:\n{frame}");
    }
    // Selected row description + default + kind hint for each schema row.
    state.sel_settings = 0;
    let f = screen_text(&state, 120, 40);
    assert!(f.contains("本地曲库根目录"), "{f}");
    assert!(f.contains("默认 ~/Music"), "{f}");
    assert!(f.contains("目录必须存在"), "{f}");
    assert!(f.contains("按 e 编辑文本"), "{f}");
    assert!(f.contains("e 编辑"), "footer hint from keymap:\n{f}");

    state.sel_settings = 1;
    let f = screen_text(&state, 120, 40);
    assert!(f.contains("软件音量"), "{f}");
    assert!(f.contains("默认 70%"), "{f}");
    assert!(f.contains("整数 0–100 · 步进 5"), "{f}");

    state.sel_settings = 5;
    let f = screen_text(&state, 120, 40);
    assert!(f.contains("ALSA PCM"), "{f}");
    assert!(f.contains("默认 default"), "{f}");
    assert!(f.contains("非空 · 合法设备名"), "{f}");
}

#[test]
fn music_dir_inline_edit_validates_rejects_and_rescans_on_save() {
    let dir = temp_dir("music");
    let mut state = fixture();
    open_settings(&mut state);
    state.sel_settings = 0;
    let before = state.settings.music_dir.clone();

    // 'e' enters Edit mode with the current value prefilled.
    press(&mut state, Key::Char('e'));
    assert_eq!(state.mode, Mode::Edit);
    let editing = state.editing.clone().expect("editing state");
    assert_eq!(editing.field_index, 0);
    assert_eq!(editing.buffer, before.display().to_string());
    let edit_frame = screen_text(&state, 120, 40);
    assert!(edit_frame.contains("[编辑]"), "{edit_frame}");
    assert!(edit_frame.contains("编辑中："), "{edit_frame}");

    // Invalid path stays in Edit with an error, no save effect.
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "/no/such/zmuse-dir");
    let effects = press(&mut state, Key::Enter);
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Edit);
    assert!(state.editing.is_some());
    assert!(state.status.contains("保存失败"), "status={}", state.status);
    assert!(
        state.status.contains("目录不存在"),
        "status={}",
        state.status
    );
    assert!(state.last_action_error.is_some());
    assert_eq!(state.settings.music_dir, before);

    // Valid path commits, saves and requests a library rescan.
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, dir.to_str().unwrap());
    let effects = press(&mut state, Key::Enter);
    assert_eq!(state.mode, Mode::Normal);
    assert!(state.editing.is_none());
    assert_eq!(state.settings.music_dir, dir);
    assert!(effects.contains(&Effect::SaveSettings(state.settings.clone())));
    assert!(effects.contains(&Effect::RescanLibrary));
    assert!(
        state.status.contains("已更新音乐目录"),
        "status={}",
        state.status
    );

    // Esc cancels without changing anything.
    state.sel_settings = 0;
    press(&mut state, Key::Char('e'));
    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "/tmp/ignored");
    let effects = press(&mut state, Key::Esc);
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Normal);
    assert!(state.editing.is_none());
    assert_eq!(state.settings.music_dir, dir);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn audio_device_inline_edit_validates_and_saves_without_rescan() {
    let mut state = fixture();
    open_settings(&mut state);
    state.sel_settings = 5;
    press(&mut state, Key::Char('e'));
    assert_eq!(state.mode, Mode::Edit);
    assert_eq!(
        state.editing.as_ref().unwrap().buffer,
        state.settings.audio_device
    );

    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "bad dev!");
    let effects = press(&mut state, Key::Enter);
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Edit);
    assert!(state.status.contains("非法字符"), "status={}", state.status);

    press(&mut state, Key::Ctrl('u'));
    type_text(&mut state, "hw:CARD=PCH,DEV=0");
    let effects = press(&mut state, Key::Enter);
    assert_eq!(state.mode, Mode::Normal);
    assert_eq!(state.settings.audio_device, "hw:CARD=PCH,DEV=0");
    assert!(effects.contains(&Effect::SaveSettings(state.settings.clone())));
    assert!(!effects.contains(&Effect::RescanLibrary));
    assert!(
        state.status.contains("已更新输出设备"),
        "status={}",
        state.status
    );
}

#[test]
fn edit_mode_only_applies_to_text_fields_and_handles_buffer_keys() {
    let mut state = fixture();
    open_settings(&mut state);
    state.sel_settings = 1; // volume (not text editable)
    let effects = press(&mut state, Key::Char('e'));
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Normal);
    assert!(
        state.status.contains("不需要文本编辑"),
        "status={}",
        state.status
    );
    assert!(state.last_action_error.is_some());

    state.sel_settings = 0;
    press(&mut state, Key::Char('e'));
    press(&mut state, Key::Ctrl('u'));
    assert!(state.editing.as_ref().unwrap().buffer.is_empty());
    type_text(&mut state, "abc");
    press(&mut state, Key::Backspace);
    assert_eq!(state.editing.as_ref().unwrap().buffer, "ab");
    press(&mut state, Key::Delete);
    assert!(state.editing.as_ref().unwrap().buffer.is_empty());
    press(&mut state, Key::Backspace);
    assert!(state.status.contains("为空"), "status={}", state.status);
    // Quit from Edit mode resets mode and quits cleanly.
    let effects = update(&mut state, Action::Quit);
    assert_eq!(effects, vec![Effect::Quit]);
    assert!(state.quit);
    assert_eq!(state.mode, Mode::Normal);
    assert!(state.editing.is_none());
}

static PLUGIN_FLAG: AtomicBool = AtomicBool::new(false);

fn plugin_value(_: &zmuse::storage::Settings) -> String {
    if PLUGIN_FLAG.load(Ordering::Relaxed) {
        "on".into()
    } else {
        "off".into()
    }
}

fn plugin_adjust(_: &mut zmuse::storage::Settings, _delta: i32) -> Result<String, String> {
    let next = !PLUGIN_FLAG.fetch_xor(true, Ordering::Relaxed);
    Ok(format!("插件示例项：{}", if next { "开" } else { "关" }))
}

#[test]
fn plugin_fields_register_into_schema_without_ui_or_update_changes() {
    PLUGIN_FLAG.store(false, Ordering::Relaxed);
    let plugin_field = SettingField {
        id: "plugin.demo.flag",
        group: SettingGroup::Appearance,
        label: "插件示例项",
        description: "由未来插件通过 schema 注册表追加的声明式设置行",
        default_text: "off",
        kind: FieldKind::Toggle,
        value: plugin_value,
        adjust: plugin_adjust,
        set_text: None,
        plugin: true,
    };
    let registry = SettingsRegistry::builtin().with_plugin_fields(vec![plugin_field]);
    let mut state = fixture();
    state.settings_registry = registry;
    open_settings(&mut state);
    state.sel_settings = 6;

    let frame = screen_text(&state, 120, 40);
    assert!(frame.contains("插件示例项"), "{frame}");
    assert!(frame.contains("插件"), "{frame}");
    assert!(frame.contains("由未来插件"), "{frame}");
    assert!(frame.contains("off"), "{frame}");

    // Enter/Right route through the schema adjust callback (no new match arm).
    let effects = press(&mut state, Key::Right);
    assert!(PLUGIN_FLAG.load(Ordering::Relaxed));
    assert!(
        state.status.contains("插件示例项：开"),
        "status={}",
        state.status
    );
    assert!(
        effects.is_empty(),
        "unrelated settings unchanged → no SaveSettings"
    );
    let frame = screen_text(&state, 120, 40);
    assert!(frame.contains("on"), "{frame}");
}
