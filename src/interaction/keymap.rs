//! The single source of truth for keys: every binding lives here once, the
//! resolver reads it, the hint row is generated from it, and the help panel is
//! generated from it. There is deliberately no second key list anywhere.

use super::{
    action::Action,
    key::Key,
    state::{Mode, Screen},
};
use std::sync::OnceLock;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Any Normal-mode screen, unless a more specific binding owns the key.
    Global,
    /// Songs / AlbumTracks / ArtistTracks / Favorites (the track lists).
    TrackLists,
    /// Only this Normal-mode screen.
    Screen(Screen),
}

impl Scope {
    pub fn matches_screen(self, screen: Screen) -> bool {
        match self {
            Scope::Global => true,
            Scope::TrackLists => matches!(
                screen,
                Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites
            ),
            Scope::Screen(scope_screen) => scope_screen == screen,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Binding {
    /// `None` = active in every mode (only Ctrl-c).
    pub mode: Option<Mode>,
    pub scope: Scope,
    pub key: Key,
    pub action: Action,
    /// Short label for the hint row; empty = omitted from hints.
    pub short: &'static str,
    /// Full description for the generated help panel.
    pub help: &'static str,
}

fn normal(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Normal),
        scope: Scope::Global,
        key,
        action,
        short,
        help,
    }
}

fn normal_on(
    screen: Screen,
    key: Key,
    action: Action,
    short: &'static str,
    help: &'static str,
) -> Binding {
    Binding {
        mode: Some(Mode::Normal),
        scope: Scope::Screen(screen),
        key,
        action,
        short,
        help,
    }
}

fn track_lists(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Normal),
        scope: Scope::TrackLists,
        key,
        action,
        short,
        help,
    }
}

fn search(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Search),
        scope: Scope::Global,
        key,
        action,
        short,
        help,
    }
}

fn help_mode(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Help),
        scope: Scope::Global,
        key,
        action,
        short,
        help,
    }
}

fn edit_mode(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Edit),
        scope: Scope::Global,
        key,
        action,
        short,
        help,
    }
}

fn onboarding(key: Key, action: Action, short: &'static str, help: &'static str) -> Binding {
    Binding {
        mode: Some(Mode::Onboarding),
        scope: Scope::Global,
        key,
        action,
        short,
        help,
    }
}

fn build_table() -> Vec<Binding> {
    vec![
        // ---- any mode ----
        Binding {
            mode: None,
            scope: Scope::Global,
            key: Key::Ctrl('c'),
            action: Action::Quit,
            short: "",
            help: "立即退出程序",
        },
        // ---- Normal, global: ordered so the most useful hints come first ----
        normal(
            Key::Enter,
            Action::Confirm,
            "Enter 确认/播放",
            "确认：播放选中曲目、打开专辑/艺人、切换设置项",
        ),
        normal(
            Key::Esc,
            Action::Back,
            "Esc 返回",
            "返回：先清除过滤，再返回上一级（子页面→父面板，其他面板→歌曲页）",
        ),
        normal(
            Key::Char('/'),
            Action::OpenSearch,
            "/ 搜索",
            "进入搜索模式（列表页生效；队列/设置/正在播放会提示不支持）",
        ),
        normal(
            Key::Char('?'),
            Action::ToggleHelp,
            "? 帮助",
            "打开键位帮助（由键位表自动生成）",
        ),
        normal(
            Key::Char(' '),
            Action::TogglePlay,
            "Space 播放/暂停",
            "播放或暂停当前曲目",
        ),
        normal(
            Key::Char('n'),
            Action::NextTrack,
            "n/p 切歌",
            "下一首（随机开启时随机选曲）",
        ),
        normal(Key::Char('p'), Action::PrevTrack, "", "上一首"),
        normal(
            Key::Char('-'),
            Action::VolumeDelta(-5),
            "-/+ 音量",
            "音量减 5%",
        ),
        normal(Key::Char('+'), Action::VolumeDelta(5), "", "音量加 5%"),
        normal(Key::Char('='), Action::VolumeDelta(5), "", "音量加 5%"),
        normal(
            Key::Char('z'),
            Action::CycleShuffle,
            "z 随机",
            "切换随机播放（立即生效并保存）",
        ),
        normal(
            Key::Char('r'),
            Action::CycleRepeat,
            "r 循环",
            "切换循环模式：关 / 全部 / 单曲（立即生效并保存）",
        ),
        normal(
            Key::Tab,
            Action::NextScreen,
            "Tab 下一面板",
            "切换到下一个面板",
        ),
        normal(Key::BackTab, Action::PrevScreen, "", "切换到上一个面板"),
        normal(
            Key::Char('1'),
            Action::GotoScreen(Screen::Songs),
            "1-7 面板",
            "直接打开 歌曲",
        ),
        normal(
            Key::Char('2'),
            Action::GotoScreen(Screen::Albums),
            "",
            "直接打开 专辑",
        ),
        normal(
            Key::Char('3'),
            Action::GotoScreen(Screen::Artists),
            "",
            "直接打开 艺人",
        ),
        normal(
            Key::Char('4'),
            Action::GotoScreen(Screen::Favorites),
            "",
            "直接打开 收藏",
        ),
        normal(
            Key::Char('5'),
            Action::GotoScreen(Screen::Queue),
            "",
            "直接打开 队列",
        ),
        normal(
            Key::Char('6'),
            Action::GotoScreen(Screen::Settings),
            "",
            "直接打开 设置",
        ),
        normal(
            Key::Char('7'),
            Action::GotoScreen(Screen::NowPlaying),
            "",
            "直接打开 正在播放",
        ),
        normal(
            Key::Char('j'),
            Action::MoveDown,
            "j/k ↑↓ 移动",
            "向下移动光标",
        ),
        normal(Key::Down, Action::MoveDown, "", "向下移动光标"),
        normal(Key::Char('k'), Action::MoveUp, "", "向上移动光标"),
        normal(Key::Up, Action::MoveUp, "", "向上移动光标"),
        normal(
            Key::PageDown,
            Action::PageDown,
            "PgUp/PgDn 翻页",
            "向下翻一页（10 行）",
        ),
        normal(Key::PageUp, Action::PageUp, "", "向上翻一页（10 行）"),
        normal(Key::Char('g'), Action::Top, "g/G 首/尾", "跳到列表顶部"),
        normal(Key::Home, Action::Top, "", "跳到列表顶部"),
        normal(Key::Char('G'), Action::Bottom, "", "跳到列表底部"),
        normal(Key::End, Action::Bottom, "", "跳到列表底部"),
        normal(
            Key::Left,
            Action::SeekRelative(-5_000),
            "←/→ 快退/快进 5s",
            "快退 5 秒（设置页里 ←/→ 改为调整设置项）",
        ),
        normal(
            Key::Right,
            Action::SeekRelative(5_000),
            "",
            "快进 5 秒（设置页里 ←/→ 改为调整设置项）",
        ),
        normal(Key::Char('q'), Action::Quit, "q 退出", "退出程序"),
        // ---- Normal, track lists (Songs / AlbumTracks / ArtistTracks / Favorites) ----
        track_lists(
            Key::Char('a'),
            Action::AddToQueue,
            "a 入队",
            "把选中曲目追加到队列末尾（已在队列中则提示）",
        ),
        track_lists(
            Key::Char('f'),
            Action::ToggleFavorite,
            "f 收藏",
            "收藏 / 取消收藏选中曲目",
        ),
        // ---- Normal, Queue ----
        normal_on(
            Screen::Queue,
            Key::Char('d'),
            Action::RemoveFromQueue,
            "d 移出队列",
            "把选中项移出队列（移除当前项会自动切到下一首）",
        ),
        normal_on(Screen::Queue, Key::Delete, Action::RemoveFromQueue, "", ""),
        normal_on(
            Screen::Queue,
            Key::Char('c'),
            Action::ClearQueue,
            "c 清空队列",
            "清空队列并停止播放",
        ),
        normal_on(
            Screen::Queue,
            Key::Char('f'),
            Action::ToggleFavorite,
            "f 收藏",
            "收藏 / 取消收藏选中曲目",
        ),
        // ---- Normal, Settings ----
        normal_on(
            Screen::Settings,
            Key::Left,
            Action::AdjustSetting(-1),
            "←/→ 调整",
            "减小 / 上一个选项（音量 -5、循环上一档、主题上一个）",
        ),
        normal_on(
            Screen::Settings,
            Key::Right,
            Action::AdjustSetting(1),
            "",
            "增大 / 下一个选项（音量 +5、循环下一档、主题下一个）",
        ),
        normal_on(
            Screen::Settings,
            Key::Char('e'),
            Action::InputCommit,
            "e 编辑",
            "编辑选中的文本设置项（音乐目录 / 输出设备）",
        ),
        // ---- Normal, NowPlaying ----
        normal_on(
            Screen::NowPlaying,
            Key::Char('f'),
            Action::ToggleFavorite,
            "f 收藏",
            "收藏 / 取消收藏当前曲目",
        ),
        // ---- Search mode ----
        search(
            Key::Enter,
            Action::InputCommit,
            "Enter 确认",
            "确认搜索词并回到正常模式（保留过滤）",
        ),
        search(
            Key::Esc,
            Action::InputCancel,
            "Esc 取消",
            "取消搜索并清空搜索词",
        ),
        search(
            Key::Backspace,
            Action::InputBackspace,
            "Backspace 删除",
            "删除搜索词最后一个字符",
        ),
        search(Key::Delete, Action::InputClear, "Del 清空", "清空搜索词"),
        search(Key::Ctrl('u'), Action::InputClear, "", "清空搜索词"),
        search(Key::Up, Action::MoveUp, "↑↓ 选结果", "在过滤结果中向上移动"),
        search(Key::Down, Action::MoveDown, "", "在过滤结果中向下移动"),
        search(
            Key::PageUp,
            Action::PageUp,
            "PgUp/PgDn 翻页",
            "结果列表向上翻页",
        ),
        search(Key::PageDown, Action::PageDown, "", "结果列表向下翻页"),
        // ---- Help mode ----
        help_mode(Key::Esc, Action::CloseHelp, "Esc/? 关闭", "关闭帮助面板"),
        help_mode(Key::Char('?'), Action::CloseHelp, "", "关闭帮助面板"),
        help_mode(Key::Char('q'), Action::CloseHelp, "", "关闭帮助面板"),
        help_mode(
            Key::Char('j'),
            Action::HelpScroll(1),
            "j/k ↑↓ 滚动",
            "向下滚动帮助",
        ),
        help_mode(Key::Down, Action::HelpScroll(1), "", "向下滚动帮助"),
        help_mode(Key::Char('k'), Action::HelpScroll(-1), "", "向上滚动帮助"),
        help_mode(Key::Up, Action::HelpScroll(-1), "", "向上滚动帮助"),
        help_mode(
            Key::PageDown,
            Action::HelpScroll(10),
            "PgUp/PgDn 翻页",
            "帮助向下翻页",
        ),
        help_mode(Key::PageUp, Action::HelpScroll(-10), "", "帮助向上翻页"),
        help_mode(Key::Char('g'), Action::Top, "g/G 首/尾", "跳到帮助顶部"),
        help_mode(Key::Home, Action::Top, "", "跳到帮助顶部"),
        help_mode(Key::Char('G'), Action::Bottom, "", "跳到帮助底部"),
        help_mode(Key::End, Action::Bottom, "", "跳到帮助底部"),
        // ---- Edit mode (inline text settings) ----
        edit_mode(
            Key::Enter,
            Action::InputCommit,
            "Enter 保存",
            "保存当前文本设置并返回设置页",
        ),
        edit_mode(
            Key::Esc,
            Action::InputCancel,
            "Esc 取消",
            "放弃修改并返回设置页",
        ),
        edit_mode(
            Key::Backspace,
            Action::InputBackspace,
            "Backspace 删除",
            "删除最后一个字符",
        ),
        edit_mode(Key::Delete, Action::InputClear, "Del 清空", "清空输入"),
        edit_mode(Key::Ctrl('u'), Action::InputClear, "", "清空输入"),
        // ---- Onboarding mode (first-run wizard; special keys only — every
        // printable character is text so paths can contain j/k/q etc.) ----
        onboarding(
            Key::Enter,
            Action::Confirm,
            "Enter 继续",
            "下一步；完成页保存并开始使用",
        ),
        onboarding(
            Key::Esc,
            Action::Back,
            "Esc 上一步",
            "返回上一步；欢迎页按 Esc 退出并保存草稿",
        ),
        onboarding(
            Key::Up,
            Action::MoveUp,
            "↑↓ 切换项",
            "多字段步骤中切换焦点（仅播放偏好）",
        ),
        onboarding(Key::Down, Action::MoveDown, "", "多字段步骤中切换焦点"),
        onboarding(
            Key::Left,
            Action::AdjustSetting(-1),
            "←/→ 调整",
            "减少 / 上一个选项",
        ),
        onboarding(
            Key::Right,
            Action::AdjustSetting(1),
            "",
            "增加 / 下一个选项",
        ),
        onboarding(
            Key::Backspace,
            Action::InputBackspace,
            "Backspace 删除",
            "删除文本最后一个字符（文本步骤）",
        ),
        onboarding(
            Key::Ctrl('u'),
            Action::InputClear,
            "Ctrl-u 清空",
            "清空当前文本输入",
        ),
    ]
}

pub fn bindings() -> &'static [Binding] {
    static TABLE: OnceLock<Vec<Binding>> = OnceLock::new();
    TABLE.get_or_init(build_table)
}

/// Screen-specific / TrackLists binding for `key` in Normal mode, if any.
fn specific_binding(screen: Screen, key: Key) -> Option<&'static Binding> {
    bindings().iter().find(|binding| {
        binding.mode == Some(Mode::Normal)
            && binding.scope != Scope::Global
            && binding.scope.matches_screen(screen)
            && binding.key == key
    })
}

fn global_normal_binding(key: Key) -> Option<&'static Binding> {
    bindings().iter().find(|binding| {
        binding.mode == Some(Mode::Normal) && binding.scope == Scope::Global && binding.key == key
    })
}

/// Resolve one key in a given mode/screen to a semantic action. Never fails:
/// keys without a binding resolve to `Action::Unbound`, which the update
/// function turns into visible feedback (no silent key swallowing).
pub fn resolve(mode: Mode, screen: Screen, key: Key) -> Action {
    if let Some(binding) = bindings()
        .iter()
        .find(|binding| binding.mode.is_none() && binding.key == key)
    {
        return binding.action.clone();
    }
    match mode {
        Mode::Normal => {
            if let Some(binding) = specific_binding(screen, key) {
                return binding.action.clone();
            }
            if let Some(binding) = global_normal_binding(key) {
                return binding.action.clone();
            }
            Action::Unbound { key: key.label() }
        }
        Mode::Search => {
            if let Some(binding) = bindings()
                .iter()
                .find(|binding| binding.mode == Some(Mode::Search) && binding.key == key)
            {
                return binding.action.clone();
            }
            // Rule: any printable character goes into the search box, so keys
            // like q / Space / n keep their literal meaning while typing.
            if let Some(character) = key.printable() {
                return Action::InputChar(character);
            }
            Action::Unbound { key: key.label() }
        }
        Mode::Help => {
            if let Some(binding) = bindings()
                .iter()
                .find(|binding| binding.mode == Some(Mode::Help) && binding.key == key)
            {
                return binding.action.clone();
            }
            Action::Unbound { key: key.label() }
        }
        Mode::Edit | Mode::Onboarding => {
            let wanted = mode;
            if let Some(binding) = bindings()
                .iter()
                .find(|binding| binding.mode == Some(wanted) && binding.key == key)
            {
                return binding.action.clone();
            }
            // Rule: printable characters are text in Edit/Onboarding modes, so
            // j / k / q / Space never fire shortcuts while typing a path.
            if let Some(character) = key.printable() {
                return Action::InputChar(character);
            }
            Action::Unbound { key: key.label() }
        }
    }
}

/// The bindings that actually take effect in `(mode, screen)` — for each key,
/// the screen-specific binding wins over the global one. Used by the hint row.
pub fn effective_bindings(mode: Mode, screen: Screen) -> Vec<&'static Binding> {
    match mode {
        Mode::Normal => {
            let mut seen_keys: Vec<Key> = Vec::new();
            let mut out = Vec::new();
            // Screen-specific / track-list bindings come first so the hint row
            // always shows the keys that are special where the user is.
            for binding in bindings() {
                if binding.mode != Some(Mode::Normal)
                    || binding.scope == Scope::Global
                    || !binding.scope.matches_screen(screen)
                {
                    continue;
                }
                if seen_keys.contains(&binding.key) {
                    continue;
                }
                seen_keys.push(binding.key);
                out.push(binding);
            }
            for binding in bindings() {
                if binding.mode != Some(Mode::Normal) || binding.scope != Scope::Global {
                    continue;
                }
                if seen_keys.contains(&binding.key) {
                    continue;
                }
                seen_keys.push(binding.key);
                out.push(binding);
            }
            out
        }
        Mode::Search => bindings()
            .iter()
            .filter(|binding| binding.mode == Some(Mode::Search))
            .collect(),
        Mode::Help => bindings()
            .iter()
            .filter(|binding| binding.mode == Some(Mode::Help))
            .collect(),
        Mode::Edit => bindings()
            .iter()
            .filter(|binding| binding.mode == Some(Mode::Edit))
            .collect(),
        Mode::Onboarding => bindings()
            .iter()
            .filter(|binding| binding.mode == Some(Mode::Onboarding))
            .collect(),
    }
}

pub fn truncate_to_width(text: &str, max_width: usize) -> String {
    if text.width() <= max_width {
        return text.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0usize;
    for character in text.chars() {
        let char_width = character.width().unwrap_or(0);
        if width + char_width + 1 > max_width {
            break;
        }
        out.push(character);
        width += char_width;
    }
    out.push('…');
    out
}

/// Priority of a binding in the compact footer hint row. `None` keeps the
/// binding documented in the help panel only; lower ranks are shown first.
/// The footer stays short on purpose: context-critical keys only, with the
/// full list one `?` away (help is still generated from every binding).
fn hint_rank(mode: Mode, screen: Screen, action: &Action) -> Option<u8> {
    use Action::*;
    match mode {
        Mode::Search => match action {
            InputCommit => Some(0),    // Enter 确认
            InputCancel => Some(1),    // Esc 取消
            InputBackspace => Some(2), // Backspace 删除
            MoveDown | MoveUp => Some(3),
            PageDown | PageUp => Some(4),
            _ => None,
        },
        Mode::Edit => match action {
            InputCommit => Some(0), // Enter 保存
            InputCancel => Some(1), // Esc 取消
            InputBackspace => Some(2),
            _ => None,
        },
        Mode::Help => match action {
            CloseHelp => Some(0),
            HelpScroll(_) => Some(1),
            Top => Some(2),
            _ => None,
        },
        Mode::Onboarding => match action {
            Confirm => Some(0),
            Back => Some(1),
            AdjustSetting(_) => Some(2),
            MoveDown | MoveUp => Some(3),
            _ => None,
        },
        Mode::Normal => match screen {
            Screen::Settings => match action {
                AdjustSetting(_) => Some(0), // ←/→ 调整
                InputCommit => Some(1),      // e 编辑
                Confirm => Some(2),          // Enter 调整/切换
                Back => Some(3),
                ToggleHelp => Some(4),
                _ => None,
            },
            Screen::Queue => match action {
                RemoveFromQueue => Some(0),
                ClearQueue => Some(1),
                Confirm => Some(2),
                TogglePlay => Some(3),
                Back => Some(4),
                ToggleHelp => Some(5),
                _ => None,
            },
            Screen::NowPlaying => match action {
                TogglePlay => Some(0),
                SeekRelative(_) => Some(1),
                ToggleFavorite => Some(2),
                Back => Some(3),
                ToggleHelp => Some(4),
                _ => None,
            },
            Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites => {
                match action {
                    AddToQueue => Some(0),
                    ToggleFavorite => Some(1),
                    Confirm => Some(2),
                    TogglePlay => Some(3),
                    OpenSearch => Some(4),
                    ToggleHelp => Some(5),
                    _ => None,
                }
            }
            _ => match action {
                Confirm => Some(0),
                TogglePlay => Some(1),
                OpenSearch => Some(2),
                ToggleHelp => Some(3),
                Back => Some(4),
                _ => None,
            },
        },
    }
}

/// Maximum number of hints per mode; context-critical bindings are ranked in
/// `hint_rank`, and anything beyond the cap stays discoverable via `?`.
fn hint_cap(mode: Mode) -> usize {
    match mode {
        Mode::Normal => 6,
        Mode::Search => 4,
        Mode::Edit => 3,
        Mode::Help => 3,
        Mode::Onboarding => 3,
    }
}

/// Bottom hint row, generated from the binding table for the current
/// mode + screen: compact (ranked context-critical keys only) and trimmed by
/// display width. The help panel still lists every binding.
pub fn hints(mode: Mode, screen: Screen, max_width: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    if mode == Mode::Search {
        parts.push("字符 输入搜索词".into());
    } else if mode == Mode::Edit {
        parts.push("字符 编辑文本".into());
    } else if mode == Mode::Onboarding {
        parts.push("文本步骤直接输入".into());
    }
    let mut ranked: Vec<(u8, usize, &'static str)> = effective_bindings(mode, screen)
        .into_iter()
        .enumerate()
        .filter(|(_, binding)| !binding.short.is_empty())
        .filter_map(|(index, binding)| {
            hint_rank(mode, screen, &binding.action).map(|rank| (rank, index, binding.short))
        })
        .collect();
    ranked.sort_by_key(|(rank, index, _)| (*rank, *index));
    ranked.truncate(hint_cap(mode));
    for (_, _, short) in ranked {
        if parts.iter().any(|part| part == short) {
            continue;
        }
        parts.push(short.to_string());
    }
    truncate_to_width(&parts.join(" · "), max_width)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpLine {
    Section(String),
    Row { keys: String, text: String },
}

fn rows_for<'a>(bindings: Vec<&'a Binding>) -> Vec<HelpLine> {
    // Stable grouping: consecutive bindings with the same action share a row.
    let mut rows = Vec::new();
    let mut index = 0;
    while index < bindings.len() {
        let action = &bindings[index].action;
        let start = index;
        let mut keys = vec![bindings[index].key.label()];
        index += 1;
        while index < bindings.len() && &bindings[index].action == action {
            keys.push(bindings[index].key.label());
            index += 1;
        }
        let text = bindings[start..index]
            .iter()
            .find(|binding| !binding.help.is_empty())
            .map(|binding| binding.help)
            .unwrap_or("");
        if !text.is_empty() {
            rows.push(HelpLine::Row {
                keys: keys.join(" / "),
                text: text.to_string(),
            });
        }
    }
    rows
}

fn push_section<'a>(lines: &mut Vec<HelpLine>, title: &str, bindings: Vec<&'a Binding>) {
    let rows = rows_for(bindings);
    if rows.is_empty() {
        return;
    }
    lines.push(HelpLine::Section(title.to_string()));
    lines.extend(rows);
}

/// The help panel content, generated purely from the binding table.
pub fn help_lines() -> Vec<HelpLine> {
    let mut lines = Vec::new();
    push_section(
        &mut lines,
        "任意模式",
        bindings().iter().filter(|b| b.mode.is_none()).collect(),
    );
    push_section(
        &mut lines,
        "正常模式 · 通用",
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Normal) && b.scope == Scope::Global)
            .collect(),
    );
    push_section(
        &mut lines,
        "正常模式 · 曲目列表（歌曲 / 专辑曲目 / 艺人曲目 / 收藏）",
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Normal) && b.scope == Scope::TrackLists)
            .collect(),
    );
    for screen in [Screen::Queue, Screen::Settings, Screen::NowPlaying] {
        push_section(
            &mut lines,
            &format!("正常模式 · {}", screen.title()),
            bindings()
                .iter()
                .filter(|b| b.mode == Some(Mode::Normal) && b.scope == Scope::Screen(screen))
                .collect(),
        );
    }

    // Edit / Onboarding sections come before Search/Help so the bottom of the
    // help panel (where Scroll-to-bottom lands) still starts with Search.
    let mut edit_rows = vec![HelpLine::Row {
        keys: "可打印字符".into(),
        text: "输入到当前编辑的文本设置（音乐目录 / 输出设备）".into(),
    }];
    edit_rows.extend(rows_for(
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Edit))
            .collect(),
    ));
    lines.push(HelpLine::Section("编辑模式（设置页按 e）".into()));
    lines.extend(edit_rows);

    let mut onboarding_rows = vec![HelpLine::Row {
        keys: "可打印字符".into(),
        text: "在音乐目录 / 输出设备步骤输入文本（Backspace 删除，Enter 继续）".into(),
    }];
    onboarding_rows.extend(rows_for(
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Onboarding))
            .collect(),
    ));
    lines.push(HelpLine::Section("首次配置引导（Onboarding）".into()));
    lines.extend(onboarding_rows);

    let mut search_rows = vec![HelpLine::Row {
        keys: "可打印字符".into(),
        text: "输入到搜索框（包括 q / 空格 / n 等，不再触发快捷键）".into(),
    }];
    search_rows.extend(rows_for(
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Search))
            .collect(),
    ));
    lines.push(HelpLine::Section("搜索模式".into()));
    lines.extend(search_rows);

    push_section(
        &mut lines,
        "帮助模式",
        bindings()
            .iter()
            .filter(|b| b.mode == Some(Mode::Help))
            .collect(),
    );
    lines
}

pub fn help_line_count() -> usize {
    help_lines().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_row_resolves_to_its_own_action() {
        for binding in bindings() {
            let screen = match binding.mode {
                Some(Mode::Normal) => match binding.scope {
                    Scope::Screen(screen) => screen,
                    Scope::TrackLists => Screen::Songs,
                    Scope::Global => Screen::Songs,
                },
                _ => Screen::Songs,
            };
            let mode = binding.mode.unwrap_or(Mode::Normal);
            let resolved = resolve(mode, screen, binding.key);
            assert_eq!(
                resolved, binding.action,
                "binding {:?} in {:?}/{:?} resolved to {:?}",
                binding.key, mode, screen, resolved
            );
        }
    }

    #[test]
    fn screen_specific_binding_overrides_global_on_that_screen() {
        // Left/Right seek globally, but adjust settings on the Settings screen.
        assert_eq!(
            resolve(Mode::Normal, Screen::Songs, Key::Left),
            Action::SeekRelative(-5_000)
        );
        assert_eq!(
            resolve(Mode::Normal, Screen::Settings, Key::Left),
            Action::AdjustSetting(-1)
        );
        assert_eq!(
            resolve(Mode::Normal, Screen::Settings, Key::Right),
            Action::AdjustSetting(1)
        );
    }

    #[test]
    fn ctrl_c_quits_in_every_mode_and_screen() {
        for mode in [Mode::Normal, Mode::Search, Mode::Help] {
            for screen in Screen::all_for_tests() {
                assert_eq!(resolve(mode, screen, Key::Ctrl('c')), Action::Quit);
            }
        }
    }

    #[test]
    fn search_mode_types_letters_instead_of_firing_shortcuts() {
        for character in [
            'q', ' ', 'n', 'p', 'z', 'r', 'f', 'a', 'j', 'k', '/', '?', '1',
        ] {
            assert_eq!(
                resolve(Mode::Search, Screen::Songs, Key::Char(character)),
                Action::InputChar(character),
                "typing {character:?} in search must be text input"
            );
        }
        assert_eq!(
            resolve(Mode::Search, Screen::Songs, Key::Tab),
            Action::Unbound { key: "Tab".into() }
        );
        assert_eq!(
            resolve(Mode::Search, Screen::Songs, Key::Function(1)),
            Action::Unbound { key: "F1".into() }
        );
    }

    #[test]
    fn unbound_keys_resolve_to_unbound_with_their_label() {
        assert_eq!(
            resolve(Mode::Normal, Screen::Settings, Key::Char('a')),
            Action::Unbound { key: "a".into() }
        );
        assert_eq!(
            resolve(Mode::Normal, Screen::NowPlaying, Key::Char('a')),
            Action::Unbound { key: "a".into() }
        );
        assert_eq!(
            resolve(Mode::Normal, Screen::Albums, Key::Char('f')),
            Action::Unbound { key: "f".into() }
        );
        assert_eq!(
            resolve(Mode::Help, Screen::Songs, Key::Char('x')),
            Action::Unbound { key: "x".into() }
        );
        assert_eq!(
            resolve(Mode::Normal, Screen::Songs, Key::Alt('x')),
            Action::Unbound {
                key: "Alt-x".into()
            }
        );
    }

    #[test]
    fn every_key_in_every_mode_and_screen_resolves_without_panicking() {
        for key in Key::all_for_tests() {
            for mode in [Mode::Normal, Mode::Search, Mode::Help] {
                for screen in Screen::all_for_tests() {
                    let action = resolve(mode, screen, key);
                    assert!(
                        action.is_key_driven()
                            || matches!(action, Action::InputChar(_) | Action::Unbound { .. })
                    );
                }
            }
        }
    }

    #[test]
    fn hints_are_generated_from_bindings_and_fit_the_width() {
        for mode in [Mode::Normal, Mode::Search, Mode::Help] {
            for screen in Screen::all_for_tests() {
                let wide = hints(mode, screen, 400);
                assert!(!wide.is_empty(), "no hints for {mode:?}/{screen:?}");
                for width in [20usize, 40, 60, 80] {
                    let line = hints(mode, screen, width);
                    assert!(
                        line.width() <= width,
                        "{mode:?}/{screen:?} width {} > {}: {line}",
                        line.width(),
                        width
                    );
                }
            }
        }
    }

    #[test]
    fn settings_hints_show_adjust_and_hide_overridden_seek_bindings() {
        let line = hints(Mode::Normal, Screen::Settings, 400);
        assert!(line.contains("←/→ 调整"), "line={line}");
        assert!(
            !line.contains("快退"),
            "seek hint must be overridden on Settings: {line}"
        );
    }

    #[test]
    fn hints_are_concise_ranked_context_keys() {
        // Track lists: at most 6 key hints, all essential ones present, and
        // the row fits an 80-column terminal without an ellipsis.
        let songs = hints(Mode::Normal, Screen::Songs, 400);
        assert!(songs.split(" · ").count() <= 6, "too many hints: {songs}");
        for needed in ["a 入队", "f 收藏", "Space 播放/暂停", "/ 搜索", "? 帮助"] {
            assert!(songs.contains(needed), "missing {needed}: {songs}");
        }
        let at80 = hints(Mode::Normal, Screen::Songs, 79);
        assert!(
            at80.width() <= 79 && !at80.contains('…'),
            "hints clipped: {at80}"
        );

        // Settings keeps only adjust/edit/confirm/back/help.
        let settings = hints(Mode::Normal, Screen::Settings, 400);
        assert!(settings.split(" · ").count() <= 5, "too many: {settings}");
        assert!(
            settings.contains("←/→ 调整")
                && settings.contains("e 编辑")
                && settings.contains("Enter")
        );

        // Search keeps the typing rule plus four keys.
        let search = hints(Mode::Search, Screen::Songs, 400);
        assert!(search.starts_with("字符 输入搜索词"));
        assert!(search.split(" · ").count() <= 5, "too many: {search}");
        assert!(search.contains("Enter 确认") && search.contains("Esc 取消"));

        // Onboarding never grows beyond the rule + 3 keys.
        let onboarding = hints(Mode::Onboarding, Screen::Songs, 400);
        assert!(
            onboarding.split(" · ").count() <= 4,
            "too many: {onboarding}"
        );
        assert!(onboarding.contains("Enter 继续"));

        // Queue / NowPlaying stay compact too.
        assert!(hints(Mode::Normal, Screen::Queue, 400).split(" · ").count() <= 6);
        assert!(
            hints(Mode::Normal, Screen::NowPlaying, 400)
                .split(" · ")
                .count()
                <= 5
        );
    }

    #[test]
    fn search_hints_start_with_the_character_rule() {
        let line = hints(Mode::Search, Screen::Songs, 400);
        assert!(line.starts_with("字符 输入搜索词"), "line={line}");
        assert!(line.contains("Enter 确认") && line.contains("Esc 取消"));
    }

    #[test]
    fn help_is_generated_from_every_binding() {
        let lines = help_lines();
        let mut flat = String::new();
        for line in &lines {
            match line {
                HelpLine::Section(title) => {
                    flat.push_str(title);
                    flat.push('\n');
                }
                HelpLine::Row { keys, text } => {
                    flat.push_str(keys);
                    flat.push(' ');
                    flat.push_str(text);
                    flat.push('\n');
                }
            }
        }
        for binding in bindings() {
            if !binding.help.is_empty() {
                assert!(
                    flat.contains(binding.help),
                    "help text missing for {:?}: {}",
                    binding.key,
                    binding.help
                );
            }
        }
        assert!(
            flat.contains("可打印字符"),
            "search typing rule must be documented"
        );
        assert!(
            flat.contains("Ctrl-c") || flat.contains("Ctrl-C"),
            "quit shortcut must be documented"
        );
        assert!(help_line_count() > 20);
    }

    #[test]
    fn effective_bindings_have_unique_keys() {
        for mode in [Mode::Normal, Mode::Search, Mode::Help] {
            for screen in Screen::all_for_tests() {
                let effective = effective_bindings(mode, screen);
                let mut keys: Vec<Key> = effective.iter().map(|b| b.key).collect();
                let total = keys.len();
                keys.sort_by_key(|key| key.label());
                keys.dedup();
                assert_eq!(
                    keys.len(),
                    total,
                    "duplicate effective key on {mode:?}/{screen:?}"
                );
            }
        }
    }
}
