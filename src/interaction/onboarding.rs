//! First-run welcome configuration wizard (pure state + handler).
//!
//! The wizard edits `state.settings` directly (draft in memory); completion
//! saves settings + an onboarding marker, interruption saves the draft and
//! re-opens the wizard on the next start. All actions reuse the existing
//! semantic Action set, so the keymap contract stays intact.

use super::{
    action::{Action, Effect},
    keymap,
    state::{AppState, Mode},
};
use crate::settings_schema::SettingField;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingStep {
    #[default]
    Welcome,
    Library,
    Audio,
    Volume,
    Playback,
    Appearance,
    Finish,
}

impl OnboardingStep {
    pub const ALL: [OnboardingStep; 7] = [
        Self::Welcome,
        Self::Library,
        Self::Audio,
        Self::Volume,
        Self::Playback,
        Self::Appearance,
        Self::Finish,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    pub fn count() -> usize {
        Self::ALL.len()
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Welcome => "欢迎",
            Self::Library => "音乐目录",
            Self::Audio => "输出设备",
            Self::Volume => "音量",
            Self::Playback => "播放偏好",
            Self::Appearance => "外观主题",
            Self::Finish => "完成",
        }
    }

    pub fn short_title(self) -> &'static str {
        match self {
            Self::Welcome => "欢迎",
            Self::Library => "目录",
            Self::Audio => "输出",
            Self::Volume => "音量",
            Self::Playback => "播放",
            Self::Appearance => "外观",
            Self::Finish => "完成",
        }
    }

    pub fn is_text_input(self) -> bool {
        matches!(self, Self::Library | Self::Audio)
    }

    pub fn next(self) -> Option<Self> {
        let index = self.index();
        Self::ALL.get(index + 1).copied()
    }

    pub fn previous(self) -> Option<Self> {
        let index = self.index();
        if index == 0 {
            None
        } else {
            Self::ALL.get(index - 1).copied()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingState {
    pub step: OnboardingStep,
    /// Focus inside multi-field steps (Playback: 0 = shuffle, 1 = repeat).
    pub focus: usize,
    /// Text buffer for Library / Audio steps.
    pub buffer: String,
    /// Validation error for the current step (also mirrored in status).
    pub error: Option<String>,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: OnboardingStep::Welcome,
            focus: 0,
            buffer: String::new(),
            error: None,
        }
    }
}

impl OnboardingState {
    pub fn new() -> Self {
        Self::default()
    }
}

const FIELD_MUSIC_DIR: &str = "library.music_dir";
const FIELD_AUDIO_DEVICE: &str = "audio.device";
const FIELD_VOLUME: &str = "audio.volume";
const FIELD_SHUFFLE: &str = "playback.shuffle";
const FIELD_REPEAT: &str = "playback.repeat";
const FIELD_THEME: &str = "appearance.theme";

fn field(state: &AppState, id: &str) -> Option<SettingField> {
    state.settings_registry.find(id).copied()
}

fn current_step(state: &AppState) -> OnboardingStep {
    state
        .onboarding
        .as_ref()
        .map(|onboarding| onboarding.step)
        .unwrap_or(OnboardingStep::Welcome)
}

fn advance(state: &mut AppState, next: OnboardingStep, init_buffer: bool) {
    let fresh_buffer = if init_buffer {
        Some(match next {
            OnboardingStep::Library => state.settings.music_dir.display().to_string(),
            OnboardingStep::Audio => state.settings.audio_device.clone(),
            _ => String::new(),
        })
    } else {
        None
    };
    if let Some(onboarding) = state.onboarding.as_mut() {
        onboarding.step = next;
        onboarding.focus = 0;
        onboarding.error = None;
        if let Some(buffer) = fresh_buffer {
            onboarding.buffer = buffer;
        }
    }
    state.set_status(format!(
        "首次配置 {}/{} · {} · Enter 继续 · Esc 返回",
        next.index() + 1,
        OnboardingStep::count(),
        next.title()
    ));
}

fn set_error(state: &mut AppState, message: String) {
    state.set_status(format!("⚠ {message}"));
    state.last_action_error = Some(message.clone());
    if let Some(onboarding) = state.onboarding.as_mut() {
        onboarding.error = Some(message);
    }
}

pub fn handle(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::Tick
        | Action::PlayerSnapshot(_)
        | Action::TrackEnded
        | Action::LyricsLoaded { .. }
        | Action::LibraryLoaded(_) => Vec::new(),
        Action::Quit => abort_with_draft(state),
        Action::Unbound { key } => {
            let hint = keymap::hints(Mode::Onboarding, state.screen, 70);
            state.set_status(format!("「{key}」在首次配置中无绑定 · {hint}"));
            Vec::new()
        }
        Action::InputChar(character) => input_char(state, character),
        Action::InputBackspace => input_backspace(state),
        Action::InputClear => input_clear(state),
        Action::Confirm => confirm(state),
        Action::Back => back(state),
        Action::MoveUp => move_focus(state, -1),
        Action::MoveDown => move_focus(state, 1),
        Action::AdjustSetting(delta) => adjust(state, delta),
        Action::InputCommit | Action::InputCancel => {
            state.set_status("首次配置中请使用 Enter 继续 / Esc 返回");
            Vec::new()
        }
        _ => {
            state.set_status("首次配置中：Enter 继续 · Esc 返回 · 其余键见下方提示");
            Vec::new()
        }
    }
}

fn input_char(state: &mut AppState, character: char) -> Vec<Effect> {
    let step = current_step(state);
    if step.is_text_input() {
        if let Some(onboarding) = state.onboarding.as_mut() {
            onboarding.buffer.push(character);
            onboarding.error = None;
        }
        state.set_status(format!("输入{}：输入后 Enter 继续", step.title()));
    } else {
        state.set_status("当前步骤不需要输入文本 · Enter 继续 · Esc 返回");
    }
    Vec::new()
}

fn input_backspace(state: &mut AppState) -> Vec<Effect> {
    let step = current_step(state);
    if !step.is_text_input() {
        state.set_status("当前步骤没有文本输入 · Enter 继续 · Esc 返回");
        return Vec::new();
    }
    let popped = state
        .onboarding
        .as_mut()
        .and_then(|onboarding| onboarding.buffer.pop())
        .is_some();
    if popped {
        if let Some(onboarding) = state.onboarding.as_mut() {
            onboarding.error = None;
        }
    } else {
        state.set_status("输入框已为空");
    }
    Vec::new()
}

fn input_clear(state: &mut AppState) -> Vec<Effect> {
    let step = current_step(state);
    if !step.is_text_input() {
        state.set_status("当前步骤没有文本输入 · Enter 继续 · Esc 返回");
        return Vec::new();
    }
    let was_empty = state
        .onboarding
        .as_ref()
        .map(|onboarding| onboarding.buffer.is_empty())
        .unwrap_or(true);
    if was_empty {
        state.set_status("输入框已为空");
    } else {
        if let Some(onboarding) = state.onboarding.as_mut() {
            onboarding.buffer.clear();
            onboarding.error = None;
        }
        state.set_status("已清空输入");
    }
    Vec::new()
}

fn confirm(state: &mut AppState) -> Vec<Effect> {
    let step = current_step(state);
    match step {
        OnboardingStep::Welcome => {
            advance(state, OnboardingStep::Library, true);
            Vec::new()
        }
        OnboardingStep::Library => match apply_text_field(state, FIELD_MUSIC_DIR) {
            Ok(_) => {
                advance(state, OnboardingStep::Audio, true);
                Vec::new()
            }
            Err(error) => {
                set_error(state, error);
                Vec::new()
            }
        },
        OnboardingStep::Audio => match apply_text_field(state, FIELD_AUDIO_DEVICE) {
            Ok(_) => {
                advance(state, OnboardingStep::Volume, false);
                Vec::new()
            }
            Err(error) => {
                set_error(state, error);
                Vec::new()
            }
        },
        OnboardingStep::Volume => {
            advance(state, OnboardingStep::Playback, false);
            Vec::new()
        }
        OnboardingStep::Playback => {
            advance(state, OnboardingStep::Appearance, false);
            Vec::new()
        }
        OnboardingStep::Appearance => {
            advance(state, OnboardingStep::Finish, false);
            Vec::new()
        }
        OnboardingStep::Finish => finish(state),
    }
}

fn apply_text_field(state: &mut AppState, id: &str) -> Result<String, String> {
    let Some(field) = field(state, id) else {
        return Err(format!("设置项缺失：{id}"));
    };
    let buffer = state
        .onboarding
        .as_ref()
        .map(|onboarding| onboarding.buffer.clone())
        .unwrap_or_default();
    let mut settings = state.settings.clone();
    let message = field.apply_text(&mut settings, &buffer)?;
    state.settings = settings;
    Ok(message)
}

fn back(state: &mut AppState) -> Vec<Effect> {
    let step = current_step(state);
    match step.previous() {
        None => abort_with_draft(state),
        Some(previous) => {
            let init = previous.is_text_input();
            advance(state, previous, init);
            Vec::new()
        }
    }
}

fn abort_with_draft(state: &mut AppState) -> Vec<Effect> {
    let draft = state.settings.clone();
    state.onboarding = None;
    state.mode = Mode::Normal;
    state.quit = true;
    state.editing = None;
    state.set_status("已保存首次配置草稿，下次启动将继续配置");
    vec![
        Effect::SaveSettings(draft),
        Effect::SaveOnboarding(false),
        Effect::Quit,
    ]
}

fn finish(state: &mut AppState) -> Vec<Effect> {
    let settings = state.settings.clone();
    state.onboarding = None;
    state.mode = Mode::Normal;
    state.set_status(format!(
        "首次配置完成：音乐目录 {} · 输出 {} · 音量 {}% · 主题 {}",
        settings.music_dir.display(),
        settings.audio_device,
        settings.volume,
        settings.theme
    ));
    vec![
        Effect::SaveSettings(settings),
        Effect::SaveOnboarding(true),
        Effect::RescanLibrary,
    ]
}

fn move_focus(state: &mut AppState, delta: isize) -> Vec<Effect> {
    let step = current_step(state);
    if step != OnboardingStep::Playback {
        state.set_status("当前步骤没有多项焦点 · Enter 继续 · Esc 返回");
        return Vec::new();
    }
    let current = state.onboarding.as_ref().map(|o| o.focus).unwrap_or(0);
    let next = (current as isize + delta).clamp(0, 1) as usize;
    if next == current {
        state.set_status(if delta < 0 {
            "已在第一项（随机播放）"
        } else {
            "已在最后一项（循环模式）"
        });
    } else if let Some(onboarding) = state.onboarding.as_mut() {
        onboarding.focus = next;
    }
    Vec::new()
}

fn adjust(state: &mut AppState, delta: i32) -> Vec<Effect> {
    let step = current_step(state);
    let id = match step {
        OnboardingStep::Volume => FIELD_VOLUME,
        OnboardingStep::Playback => {
            let focus = state.onboarding.as_ref().map(|o| o.focus).unwrap_or(0);
            if focus == 0 {
                FIELD_SHUFFLE
            } else {
                FIELD_REPEAT
            }
        }
        OnboardingStep::Appearance => FIELD_THEME,
        OnboardingStep::Library | OnboardingStep::Audio => {
            state.set_status("当前步骤是文本输入：直接打字 · Backspace 删除 · Enter 继续");
            return Vec::new();
        }
        _ => {
            state.set_status("当前步骤无需调整值 · Enter 继续 · Esc 返回");
            return Vec::new();
        }
    };
    let Some(field) = field(state, id) else {
        return Vec::new();
    };
    let mut settings = state.settings.clone();
    match field.apply_adjust(&mut settings, delta) {
        Ok(message) => {
            state.settings = settings;
            state.set_status(message);
            if let Some(onboarding) = state.onboarding.as_mut() {
                onboarding.error = None;
            }
        }
        Err(error) => set_error(state, error),
    }
    Vec::new()
}
