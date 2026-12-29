//! Declarative settings schema.
//!
//! Every settings row that the UI renders and the pure `update` function
//! adjusts is described here as data (id, group, label, description, default,
//! kind/validation, value/adjust/set_text callbacks). Navigation and update
//! code consume this registry generically, so future plugin settings only need
//! to register extra [`SettingField`] entries via
//! [`SettingsRegistry::with_plugin_fields`] — no new match arms in the UI or
//! interaction layer.
//!
//! This module only *describes* settings; plugin loading/runtime is out of
//! scope for now (see docs/PLUGINS.md).

use crate::storage::{step_theme, Settings};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingGroup {
    Library,
    Audio,
    Playback,
    Appearance,
}

impl SettingGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "曲库",
            Self::Audio => "音频",
            Self::Playback => "播放",
            Self::Appearance => "外观",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Free-form directory path (must exist).
    Directory,
    /// Free-form text with field-specific validation in `set_text`.
    Text,
    /// Bounded integer adjusted in steps.
    Integer { min: i64, max: i64, step: i64 },
    /// Boolean toggle.
    Toggle,
    /// One-of options, cycled with left/right/enter.
    Choice(&'static [Choice]),
}

impl FieldKind {
    /// Human readable input/range description shown under the selected row.
    pub fn hint(&self) -> String {
        match self {
            Self::Directory => "文本输入 · ~ 可展开 · 目录必须存在".into(),
            Self::Text => "文本输入 · 非空 · 合法设备名".into(),
            Self::Integer { min, max, step } => {
                format!("整数 {min}–{max} · 步进 {step} · ←/→ 调整，Enter +{step}")
            }
            Self::Toggle => "开关 · Enter 切换（← 关 / → 开）".into(),
            Self::Choice(choices) => format!(
                "选项：{} · ←/→ 切换",
                choices
                    .iter()
                    .map(|choice| choice.label)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ),
        }
    }
}

/// One settings row. Function pointers keep the schema declarative while still
/// working against the existing flat [`Settings`] struct.
#[derive(Clone, Copy)]
pub struct SettingField {
    /// Stable identifier (also used to route text editing).
    pub id: &'static str,
    pub group: SettingGroup,
    pub label: &'static str,
    /// One sentence explaining what this setting affects.
    pub description: &'static str,
    /// Default value rendered as text (kept in sync with `Settings::default`).
    pub default_text: &'static str,
    pub kind: FieldKind,
    /// Current value as display text.
    pub value: fn(&Settings) -> String,
    /// Left/right/enter adjustment; returns a feedback message or an error.
    pub adjust: fn(&mut Settings, i32) -> Result<String, String>,
    /// Text edit commit (only for text/directory fields); returns feedback/error.
    pub set_text: Option<fn(&mut Settings, &str) -> Result<String, String>>,
    /// Reserved for plugin-provided fields; built-in fields are false.
    pub plugin: bool,
}

impl std::fmt::Debug for SettingField {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SettingField")
            .field("id", &self.id)
            .field("group", &self.group)
            .field("label", &self.label)
            .field("kind", &self.kind)
            .field("plugin", &self.plugin)
            .finish()
    }
}

impl SettingField {
    pub fn is_editable_text(&self) -> bool {
        self.set_text.is_some()
    }

    pub fn current_text(&self, settings: &Settings) -> String {
        (self.value)(settings)
    }

    pub fn apply_adjust(&self, settings: &mut Settings, delta: i32) -> Result<String, String> {
        (self.adjust)(settings, delta)
    }

    pub fn apply_text(&self, settings: &mut Settings, input: &str) -> Result<String, String> {
        match self.set_text {
            Some(func) => func(settings, input),
            None => Err(format!("「{}」不接受文本编辑", self.label)),
        }
    }
}

// ---------------------------------------------------------------------------
// Built-in field callbacks
// ---------------------------------------------------------------------------

fn expand_tilde(input: &str) -> PathBuf {
    if input == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));
    }
    if let Some(rest) = input.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(input)
}

fn music_dir_value(settings: &Settings) -> String {
    settings.music_dir.display().to_string()
}

fn music_dir_adjust(settings: &mut Settings, _delta: i32) -> Result<String, String> {
    Ok(format!(
        "音乐目录在 ~/.config/zmuse/config.toml 中修改（当前：{}）· 按 e 编辑",
        settings.music_dir.display()
    ))
}

fn music_dir_set(settings: &mut Settings, input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("音乐目录不能为空".into());
    }
    let path = expand_tilde(trimmed);
    if !path.is_dir() {
        return Err(format!("目录不存在或不是文件夹：{}", path.display()));
    }
    settings.music_dir = path.clone();
    Ok(format!("已更新音乐目录：{}", path.display()))
}

fn volume_value(settings: &Settings) -> String {
    format!("{}%", settings.volume)
}

fn volume_adjust(settings: &mut Settings, delta: i32) -> Result<String, String> {
    let step = 5i32;
    let change = if delta == 0 { step } else { delta * step };
    let next = (settings.volume as i32 + change).clamp(0, 100) as u8;
    settings.volume = next;
    Ok(format!("音量 {next}%"))
}

fn shuffle_value(settings: &Settings) -> String {
    if settings.shuffle { "开" } else { "关" }.to_string()
}

fn shuffle_adjust(settings: &mut Settings, delta: i32) -> Result<String, String> {
    let on = if delta == 0 {
        !settings.shuffle
    } else {
        delta > 0
    };
    settings.shuffle = on;
    Ok(format!("随机播放：{}", if on { "开" } else { "关" }))
}

fn repeat_value(settings: &Settings) -> String {
    settings.repeat.label().to_string()
}

fn repeat_adjust(settings: &mut Settings, delta: i32) -> Result<String, String> {
    let next = if delta < 0 {
        settings.repeat.prev()
    } else {
        settings.repeat.next()
    };
    settings.repeat = next;
    Ok(format!("循环模式：{}", next.label()))
}

fn theme_value(settings: &Settings) -> String {
    settings.theme.clone()
}

fn theme_adjust(settings: &mut Settings, delta: i32) -> Result<String, String> {
    let step = if delta < 0 { -1 } else { 1 };
    let next = step_theme(&settings.theme, step);
    settings.theme = next.clone();
    Ok(format!("主题：{next}"))
}

fn audio_device_value(settings: &Settings) -> String {
    settings.audio_device.clone()
}

fn audio_device_adjust(settings: &mut Settings, _delta: i32) -> Result<String, String> {
    Ok(format!(
        "输出设备在 ~/.config/zmuse/config.toml 中修改（当前：{}）· 按 e 编辑",
        settings.audio_device
    ))
}

fn audio_device_set(settings: &mut Settings, input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() {
        return Err("输出设备不能为空（示例：default 或 hw:CARD=DAC,DEV=0）".into());
    }
    if name.len() > 64 {
        return Err("输出设备名称太长（最多 64 个字符）".into());
    }
    if name
        .chars()
        .any(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-' | ',' | '=' | '.')))
    {
        return Err("输出设备名称包含非法字符（仅允许字母、数字与 : _ - , = .）".into());
    }
    settings.audio_device = name.to_string();
    Ok(format!("已更新输出设备：{name}（下次播放生效）"))
}

const THEME_CHOICES: &[Choice] = &[
    Choice {
        value: "dark",
        label: "dark",
    },
    Choice {
        value: "light",
        label: "light",
    },
    Choice {
        value: "mono",
        label: "mono",
    },
];

const REPEAT_CHOICES: &[Choice] = &[
    Choice {
        value: "off",
        label: "关",
    },
    Choice {
        value: "all",
        label: "全部循环",
    },
    Choice {
        value: "one",
        label: "单曲循环",
    },
];

/// Built-in settings rows. Order matches the historic `SETTINGS_ROWS` index
/// order used by the interaction tests (MusicDir, Volume, Shuffle, Repeat,
/// Theme, AudioDevice).
pub const BUILTIN_FIELDS: [SettingField; 6] = [
    SettingField {
        id: "library.music_dir",
        group: SettingGroup::Library,
        label: "音乐目录",
        description: "本地曲库根目录，递归扫描 FLAC / WAV / MP3 / M4A / AAC / OGG",
        default_text: "~/Music",
        kind: FieldKind::Directory,
        value: music_dir_value,
        adjust: music_dir_adjust,
        set_text: Some(music_dir_set),
        plugin: false,
    },
    SettingField {
        id: "audio.volume",
        group: SettingGroup::Audio,
        label: "音量",
        description: "软件音量（f32 高精度增益，0–100%，在音频转换前应用）",
        default_text: "70%",
        kind: FieldKind::Integer {
            min: 0,
            max: 100,
            step: 5,
        },
        value: volume_value,
        adjust: volume_adjust,
        set_text: None,
        plugin: false,
    },
    SettingField {
        id: "playback.shuffle",
        group: SettingGroup::Playback,
        label: "随机播放",
        description: "按随机顺序播放队列，一轮内不重复；播完一轮后按循环模式决定",
        default_text: "关",
        kind: FieldKind::Toggle,
        value: shuffle_value,
        adjust: shuffle_adjust,
        set_text: None,
        plugin: false,
    },
    SettingField {
        id: "playback.repeat",
        group: SettingGroup::Playback,
        label: "循环模式",
        description: "队列播完后的行为：停止 / 列表循环 / 单曲循环",
        default_text: "关",
        kind: FieldKind::Choice(REPEAT_CHOICES),
        value: repeat_value,
        adjust: repeat_adjust,
        set_text: None,
        plugin: false,
    },
    SettingField {
        id: "appearance.theme",
        group: SettingGroup::Appearance,
        label: "主题",
        description: "界面配色；mono 只用字重/反白，不设置任何前景或背景色",
        default_text: "dark",
        kind: FieldKind::Choice(THEME_CHOICES),
        value: theme_value,
        adjust: theme_adjust,
        set_text: None,
        plugin: false,
    },
    SettingField {
        id: "audio.device",
        group: SettingGroup::Audio,
        label: "输出设备",
        description:
            "ALSA PCM 名；default 交给系统（PipeWire/Pulse），hw:CARD=...,DEV=0 为独占输出",
        default_text: "default",
        kind: FieldKind::Text,
        value: audio_device_value,
        adjust: audio_device_adjust,
        set_text: Some(audio_device_set),
        plugin: false,
    },
];

/// Ordered registry of settings fields. Future plugins extend it through
/// [`SettingsRegistry::with_plugin_fields`]; the UI/update loops never need to
/// know which rows came from a plugin.
#[derive(Debug, Clone)]
pub struct SettingsRegistry {
    fields: Vec<SettingField>,
}

impl Default for SettingsRegistry {
    fn default() -> Self {
        Self::builtin()
    }
}

impl SettingsRegistry {
    pub fn builtin() -> Self {
        Self {
            fields: BUILTIN_FIELDS.to_vec(),
        }
    }

    /// Extension point for future plugin-contributed rows. The fields are
    /// appended after the built-ins and need no UI/update changes.
    pub fn with_plugin_fields(mut self, mut extra: Vec<SettingField>) -> Self {
        self.fields.append(&mut extra);
        self
    }

    pub fn fields(&self) -> &[SettingField] {
        &self.fields
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&SettingField> {
        self.fields.get(index)
    }

    pub fn find(&self, id: &str) -> Option<&SettingField> {
        self.fields.iter().find(|field| field.id == id)
    }
}

/// Default schema used by the app and tests.
pub fn builtin_registry() -> SettingsRegistry {
    SettingsRegistry::builtin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Repeat;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zmuse-schema-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn builtin_schema_covers_all_settings_fields_with_metadata() {
        let ids: Vec<&str> = BUILTIN_FIELDS.iter().map(|f| f.id).collect();
        assert_eq!(
            ids,
            vec![
                "library.music_dir",
                "audio.volume",
                "playback.shuffle",
                "playback.repeat",
                "appearance.theme",
                "audio.device"
            ]
        );
        let labels: Vec<&str> = BUILTIN_FIELDS.iter().map(|f| f.label).collect();
        assert_eq!(
            labels,
            vec![
                "音乐目录",
                "音量",
                "随机播放",
                "循环模式",
                "主题",
                "输出设备"
            ]
        );
        for field in BUILTIN_FIELDS {
            assert!(
                !field.description.is_empty(),
                "{} lacks description",
                field.id
            );
            assert!(
                field.description.chars().count() >= 8,
                "{} description too short",
                field.id
            );
            assert!(!field.default_text.is_empty(), "{} lacks default", field.id);
            assert!(!field.group.label().is_empty());
            assert!(
                !field.kind.hint().is_empty(),
                "{} lacks kind hint",
                field.id
            );
            assert!(!field.plugin);
        }
    }

    #[test]
    fn schema_default_texts_match_settings_default() {
        let defaults = Settings::default();
        for field in BUILTIN_FIELDS {
            if field.id == "library.music_dir" {
                assert_eq!(field.default_text, "~/Music");
                continue;
            }
            let shown = field.current_text(&defaults);
            assert_eq!(
                shown, field.default_text,
                "{} default_text out of sync with Settings::default()",
                field.id
            );
        }
    }

    #[test]
    fn volume_adjust_clamps_and_steps() {
        let mut settings = Settings::default();
        assert_eq!(volume_adjust(&mut settings, 0).unwrap(), "音量 75%");
        assert_eq!(settings.volume, 75);
        volume_adjust(&mut settings, -1).unwrap();
        assert_eq!(settings.volume, 70);
        for _ in 0..30 {
            volume_adjust(&mut settings, 1).unwrap();
        }
        assert_eq!(settings.volume, 100);
        assert_eq!(volume_adjust(&mut settings, 0).unwrap(), "音量 100%");
        for _ in 0..30 {
            volume_adjust(&mut settings, -1).unwrap();
        }
        assert_eq!(settings.volume, 0);
    }

    #[test]
    fn toggle_and_choice_adjustments_follow_the_documented_cycles() {
        let mut settings = Settings::default();
        shuffle_adjust(&mut settings, 0).unwrap();
        assert!(settings.shuffle);
        shuffle_adjust(&mut settings, -1).unwrap();
        assert!(!settings.shuffle);
        shuffle_adjust(&mut settings, 1).unwrap();
        assert!(settings.shuffle);

        assert_eq!(settings.repeat, Repeat::Off);
        repeat_adjust(&mut settings, 0).unwrap();
        assert_eq!(settings.repeat, Repeat::All);
        repeat_adjust(&mut settings, 0).unwrap();
        assert_eq!(settings.repeat, Repeat::One);
        repeat_adjust(&mut settings, -1).unwrap();
        assert_eq!(settings.repeat, Repeat::All);

        assert_eq!(settings.theme, "dark");
        theme_adjust(&mut settings, 0).unwrap();
        assert_eq!(settings.theme, "light");
        theme_adjust(&mut settings, -1).unwrap();
        assert_eq!(settings.theme, "dark");
    }

    #[test]
    fn music_dir_validation_rejects_empty_and_missing_paths() {
        let mut settings = Settings::default();
        let err = music_dir_set(&mut settings, "   ").unwrap_err();
        assert!(err.contains("不能为空"), "{err}");
        let err = music_dir_set(&mut settings, "/definitely/not/here/zmuse").unwrap_err();
        assert!(err.contains("目录不存在"), "{err}");
        assert!(music_dir_set(&mut settings, "~").is_ok());
        let existing = Settings::default().music_dir;
        let before = settings.music_dir.clone();
        assert!(existing.is_absolute() || existing == PathBuf::from("~/Music"));
        let dir = temp_dir("music");
        let message = music_dir_set(&mut settings, dir.to_str().unwrap()).unwrap();
        assert!(message.contains("已更新音乐目录"), "{message}");
        assert_eq!(settings.music_dir, dir);
        assert_ne!(settings.music_dir, before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn audio_device_validation_rejects_empty_whitespace_and_bad_chars() {
        let mut settings = Settings::default();
        assert!(audio_device_set(&mut settings, "")
            .unwrap_err()
            .contains("不能为空"));
        assert!(audio_device_set(&mut settings, "a b")
            .unwrap_err()
            .contains("非法字符"));
        assert!(audio_device_set(&mut settings, "default;rm -rf")
            .unwrap_err()
            .contains("非法字符"));
        let long = "a".repeat(65);
        assert!(audio_device_set(&mut settings, &long)
            .unwrap_err()
            .contains("太长"));
        assert!(audio_device_set(&mut settings, "hw:CARD=DAC,DEV=0").is_ok());
        assert_eq!(settings.audio_device, "hw:CARD=DAC,DEV=0");
        assert!(audio_device_set(&mut settings, "default").is_ok());
        assert_eq!(settings.audio_device, "default");
    }

    #[test]
    fn registry_supports_future_plugin_fields_without_changing_builtins() {
        let plugin_field = SettingField {
            id: "plugin.example.foo",
            group: SettingGroup::Appearance,
            label: "示例插件项",
            description: "由插件注册的声明式设置行",
            default_text: "off",
            kind: FieldKind::Toggle,
            value: |_| "off".into(),
            adjust: |_, _| Ok("ok".into()),
            set_text: None,
            plugin: true,
        };
        let registry = SettingsRegistry::builtin().with_plugin_fields(vec![plugin_field]);
        assert_eq!(registry.len(), 7);
        assert_eq!(
            registry.find("plugin.example.foo").unwrap().label,
            "示例插件项"
        );
        assert!(registry.find("plugin.example.foo").unwrap().plugin);
        assert_eq!(registry.get(0).unwrap().id, "library.music_dir");
        assert!(registry.get(99).is_none());
    }
}
