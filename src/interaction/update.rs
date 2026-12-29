//! Pure state transition: `update(state, action) -> Vec<Effect>`.
//!
//! Rules:
//! - never touches the filesystem, player or terminal;
//! - every action that cannot change the state produces visible feedback
//!   (status message), never a silent no-op;
//! - playback / queue / settings behaviour lives here so it can be unit tested.

use super::{
    action::{Action, Effect},
    keymap, onboarding,
    state::{AppState, Mode, PlaybackView, Screen, SettingsEdit},
};
use crate::{
    domain::{Lyrics, Repeat},
    player::{seek_target, PlayerCommand},
};

fn fail(state: &mut AppState, message: impl Into<String>) -> Vec<Effect> {
    let message = message.into();
    state.set_status(message.clone());
    state.last_action_error = Some(message);
    Vec::new()
}

fn fmt_ms(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, (ms % 60_000) / 1000)
}

pub fn update(state: &mut AppState, action: Action) -> Vec<Effect> {
    state.last_action_error = None;
    // First-run wizard owns all user input while active.
    if state.onboarding.is_some() {
        return match action {
            Action::Tick
            | Action::PlayerSnapshot(_)
            | Action::TrackEnded
            | Action::LyricsLoaded { .. }
            | Action::LibraryLoaded(_) => Vec::new(),
            other => onboarding::handle(state, other),
        };
    }
    // Inline text edit owns input while active (Settings -> e).
    if state.mode == Mode::Edit
        && !matches!(
            action,
            Action::Tick
                | Action::PlayerSnapshot(_)
                | Action::TrackEnded
                | Action::LyricsLoaded { .. }
                | Action::LibraryLoaded(_)
        )
    {
        return edit_setting_action(state, action);
    }
    match action {
        Action::Tick => Vec::new(),
        Action::LibraryLoaded(tracks) => {
            let count = tracks.len();
            state.tracks = tracks;
            state.tracks.shrink_to_fit();
            state.queue.clear();
            state.queue_pos = None;
            state.shuffle_order.clear();
            state.shuffle_index = 0;
            state.sel_songs = state.sel_songs.min(count.saturating_sub(1));
            state.set_status(format!("曲库已加载：{count} 首"));
            Vec::new()
        }
        Action::PlayerSnapshot(snapshot) => {
            state.playback = PlaybackView {
                loaded: snapshot.loaded,
                playing: snapshot.playing,
                position_ms: snapshot.position_ms,
                duration_ms: snapshot.duration_ms,
                error: snapshot.error,
                waveform: snapshot.waveform,
            };
            Vec::new()
        }
        Action::LyricsLoaded { track, lyrics } => {
            if state.current_track() == Some(track) {
                state.lyrics = lyrics;
                state.lyrics_track = Some(track);
            }
            Vec::new()
        }
        Action::TrackEnded => on_track_ended(state),
        Action::Unbound { key } => {
            let hint = keymap::hints(state.mode, state.screen, 70);
            state.set_status(format!(
                "「{key}」在{}/{}页无绑定 · {hint}",
                state.mode.badge(),
                state.screen.title()
            ));
            Vec::new()
        }
        Action::Quit => {
            state.quit = true;
            state.set_status("退出");
            vec![Effect::Quit]
        }

        // ---- navigation ----
        Action::MoveUp => move_sel(state, -1),
        Action::MoveDown => move_sel(state, 1),
        Action::PageUp => move_sel(state, -10),
        Action::PageDown => move_sel(state, 10),
        Action::Top => top_or_bottom(state, true),
        Action::Bottom => top_or_bottom(state, false),
        Action::NextScreen => {
            let target = state.cycle_screen(1);
            switch_tab(state, target)
        }
        Action::PrevScreen => {
            let target = state.cycle_screen(-1);
            switch_tab(state, target)
        }
        Action::GotoScreen(target) => switch_tab(state, target),
        Action::Confirm => confirm(state),
        Action::Back => back(state),

        // ---- search ----
        Action::OpenSearch => open_search(state),
        Action::InputChar(character) => input_char(state, character),
        Action::InputBackspace => input_backspace(state),
        Action::InputClear => input_clear(state),
        Action::InputCommit => {
            if state.mode == Mode::Normal && state.screen == Screen::Settings {
                begin_setting_edit(state)
            } else {
                input_commit(state)
            }
        }
        Action::InputCancel => input_cancel(state),

        // ---- help ----
        Action::ToggleHelp => toggle_help(state),
        Action::CloseHelp => close_help(state),
        Action::HelpScroll(delta) => help_scroll(state, delta),

        // ---- transport ----
        Action::TogglePlay => toggle_play(state),
        Action::NextTrack => track_step(state, 1),
        Action::PrevTrack => track_step(state, -1),
        Action::SeekRelative(delta_ms) => seek_relative(state, delta_ms),
        Action::VolumeDelta(delta) => {
            let next = state.settings.volume as i32 + delta;
            apply_volume(state, next)
        }
        Action::CycleShuffle => set_shuffle(state, !state.settings.shuffle),
        Action::CycleRepeat => set_repeat(state, state.settings.repeat.next()),

        // ---- library / queue ----
        Action::ToggleFavorite => toggle_favorite(state),
        Action::AddToQueue => add_to_queue(state),
        Action::RemoveFromQueue => remove_from_queue(state),
        Action::ClearQueue => clear_queue(state),
        Action::AdjustSetting(delta) => adjust_setting(state, delta),

        // ---- control socket ----
        Action::ControlPlay { target } => control_play(state, target),
        Action::ControlPause => control_pause(state),
        Action::ControlResume => control_resume(state),
        Action::ControlToggle => control_toggle(state),
        Action::ControlStop => control_stop(state),
        Action::ControlNext => track_step(state, 1),
        Action::ControlPrev => track_step(state, -1),
        Action::ControlVolume { value } => {
            if value > 100 {
                fail(state, "音量范围 0..100")
            } else {
                apply_volume(state, value as i32)
            }
        }
        Action::ControlSeek { delta_secs } => seek_relative(state, delta_secs.saturating_mul(1000)),
        Action::ControlShuffle { on } => set_shuffle(state, on),
        Action::ControlRepeat { repeat } => set_repeat(state, repeat),
    }
}

// ---------------------------------------------------------------------------
// Selection & navigation
// ---------------------------------------------------------------------------

fn move_sel(state: &mut AppState, delta: isize) -> Vec<Effect> {
    if state.screen == Screen::NowPlaying {
        state.set_status("正在播放页没有列表：Space 播放/暂停 · ←/→ 快退/快进 · f 收藏");
        return Vec::new();
    }
    let len = state.list_len();
    if len == 0 {
        state.set_status("当前列表为空");
        return Vec::new();
    }
    let current = state.sel().min(len - 1);
    let next = (current as isize + delta).clamp(0, len as isize - 1) as usize;
    state.set_sel(current);
    if next == current {
        state.set_status(if delta < 0 {
            "已到列表顶部"
        } else {
            "已到列表底部"
        });
    } else {
        state.set_sel(next);
    }
    Vec::new()
}

fn top_or_bottom(state: &mut AppState, top: bool) -> Vec<Effect> {
    if state.mode == Mode::Help {
        let max = keymap::help_line_count().saturating_sub(1);
        let target = if top { 0 } else { max };
        if state.help_scroll == target {
            state.set_status(if top {
                "已在帮助顶部"
            } else {
                "已在帮助底部"
            });
        } else {
            state.help_scroll = target;
        }
        return Vec::new();
    }
    if state.screen == Screen::NowPlaying {
        state.set_status("正在播放页没有列表：Space 播放/暂停 · ←/→ 快退/快进 · f 收藏");
        return Vec::new();
    }
    let len = state.list_len();
    if len == 0 {
        state.set_status("当前列表为空");
        return Vec::new();
    }
    let current = state.sel().min(len - 1);
    let target = if top { 0 } else { len - 1 };
    if current == target {
        state.set_status(if top {
            "已到列表顶部"
        } else {
            "已到列表底部"
        });
    } else {
        state.set_sel(target);
    }
    Vec::new()
}

fn switch_tab(state: &mut AppState, target: Screen) -> Vec<Effect> {
    if state.screen == target {
        let title = target.title();
        state.set_status(format!("已在{title}页面"));
        return Vec::new();
    }
    state.mode = Mode::Normal;
    state.query.clear();
    state.album_view = None;
    state.artist_view = None;
    state.nav.clear();
    state.screen = target;
    let len = state.list_len();
    let message = if target.is_track_list() || matches!(target, Screen::Albums | Screen::Artists) {
        format!("{}（{} 项）", target.title(), len)
    } else {
        target.title().to_string()
    };
    state.set_status(message);
    Vec::new()
}

fn back(state: &mut AppState) -> Vec<Effect> {
    if state.mode == Mode::Help {
        return close_help(state);
    }
    if !state.query.is_empty() {
        state.query.clear();
        state.reset_sel();
        state.set_status("已清除过滤");
        return Vec::new();
    }
    match state.screen {
        Screen::AlbumTracks => {
            state.album_view = None;
            let parent = state.nav.pop().unwrap_or(Screen::Albums);
            state.screen = parent;
            state.set_status(format!("返回{}", parent.title()));
        }
        Screen::ArtistTracks => {
            state.artist_view = None;
            let parent = state.nav.pop().unwrap_or(Screen::Artists);
            state.screen = parent;
            state.set_status(format!("返回{}", parent.title()));
        }
        Screen::Songs => state.set_status("已在歌曲页（根页面）"),
        other => {
            state.screen = Screen::Songs;
            state.album_view = None;
            state.artist_view = None;
            state.nav.clear();
            state.set_status(format!("从{}返回歌曲页", other.title()));
        }
    }
    Vec::new()
}

fn confirm(state: &mut AppState) -> Vec<Effect> {
    match state.screen {
        Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites => {
            let visible = state.visible_track_indices();
            if visible.is_empty() {
                return fail(state, "当前列表为空，没有可播放的曲目");
            }
            let pos = state.clamped_sel().min(visible.len() - 1);
            let track_index = visible[pos];
            state.queue = visible;
            state.queue_pos = Some(pos);
            if state.settings.shuffle {
                rebuild_shuffle(state);
            } else {
                state.shuffle_order.clear();
                state.shuffle_index = 0;
            }
            start_track(state, track_index)
        }
        Screen::Albums => {
            let rows = state.album_rows();
            if rows.is_empty() {
                return fail(state, "没有专辑可选");
            }
            let row = rows[state.clamped_sel()].clone();
            state.album_view = Some((row.album.clone(), row.artist.clone()));
            state.artist_view = None;
            state.nav.push(Screen::Albums);
            state.mode = Mode::Normal;
            state.query.clear();
            state.screen = Screen::AlbumTracks;
            state.sel_album_tracks = 0;
            let count = state.list_len();
            state.set_status(format!(
                "专辑 · {} — {}（{} 首）",
                row.album, row.artist, count
            ));
            Vec::new()
        }
        Screen::Artists => {
            let rows = state.artist_rows();
            if rows.is_empty() {
                return fail(state, "没有艺人可选");
            }
            let row = rows[state.clamped_sel()].clone();
            state.artist_view = Some(row.name.clone());
            state.album_view = None;
            state.nav.push(Screen::Artists);
            state.mode = Mode::Normal;
            state.query.clear();
            state.screen = Screen::ArtistTracks;
            state.sel_artist_tracks = 0;
            let count = state.list_len();
            state.set_status(format!("艺人 · {}（{} 首）", row.name, count));
            Vec::new()
        }
        Screen::Queue => {
            if state.queue.is_empty() {
                return fail(state, "队列为空：按 1 回歌曲页按 Enter 播放");
            }
            let pos = state.clamped_sel().min(state.queue.len() - 1);
            state.queue_pos = Some(pos);
            if state.settings.shuffle {
                if let Some(index) = state.shuffle_order.iter().position(|p| *p == pos) {
                    state.shuffle_index = index;
                } else {
                    rebuild_shuffle(state);
                }
            }
            let track_index = state.queue[pos];
            start_track(state, track_index)
        }
        Screen::Settings => adjust_setting(state, 0),
        Screen::NowPlaying => {
            state.set_status("正在播放页：Space 播放/暂停 · ←/→ 快退/快进 · n/p 切歌 · f 收藏");
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------------------
// Search input mode
// ---------------------------------------------------------------------------

fn open_search(state: &mut AppState) -> Vec<Effect> {
    if !state.screen.accepts_search() {
        return fail(
            state,
            format!(
                "{}页不支持搜索：按 1 到歌曲页，或按 ? 查看键位",
                state.screen.title()
            ),
        );
    }
    state.mode = Mode::Search;
    state.query.clear();
    state.reset_sel();
    state.set_status("搜索模式：输入关键词 · Enter 确认 · Esc 取消");
    Vec::new()
}

fn input_char(state: &mut AppState, character: char) -> Vec<Effect> {
    if state.mode != Mode::Search {
        return fail(state, "当前不在搜索模式");
    }
    state.query.push(character);
    state.reset_sel();
    state.set_status("搜索模式：输入关键词 · Enter 确认 · Esc 取消");
    Vec::new()
}

fn input_backspace(state: &mut AppState) -> Vec<Effect> {
    if state.mode != Mode::Search {
        return fail(state, "当前不在搜索模式");
    }
    if state.query.pop().is_none() {
        state.set_status("搜索框已为空");
    } else {
        state.reset_sel();
    }
    Vec::new()
}

fn input_clear(state: &mut AppState) -> Vec<Effect> {
    if state.mode != Mode::Search {
        return fail(state, "当前不在搜索模式");
    }
    if state.query.is_empty() {
        state.set_status("搜索框已为空");
    } else {
        state.query.clear();
        state.reset_sel();
        state.set_status("已清空搜索词");
    }
    Vec::new()
}

fn input_commit(state: &mut AppState) -> Vec<Effect> {
    if state.mode != Mode::Search {
        return fail(state, "当前不在搜索模式");
    }
    state.mode = Mode::Normal;
    state.reset_sel();
    if state.query.is_empty() {
        state.set_status("未输入搜索词，显示全部");
    } else {
        let count = state.list_len();
        let query = state.query.clone();
        state.set_status(format!("过滤：{query}（{count} 项）"));
    }
    Vec::new()
}

fn input_cancel(state: &mut AppState) -> Vec<Effect> {
    if state.mode != Mode::Search {
        return fail(state, "当前不在搜索模式");
    }
    state.mode = Mode::Normal;
    let had_query = !state.query.is_empty();
    state.query.clear();
    state.reset_sel();
    state.set_status(if had_query {
        "已取消搜索并清空搜索词"
    } else {
        "已退出搜索"
    });
    Vec::new()
}

// ---------------------------------------------------------------------------
// Help overlay
// ---------------------------------------------------------------------------

fn toggle_help(state: &mut AppState) -> Vec<Effect> {
    if state.mode == Mode::Help {
        return close_help(state);
    }
    state.mode = Mode::Help;
    state.help_scroll = 0;
    state.set_status("帮助：j/k 滚动 · Esc 或 ? 关闭");
    Vec::new()
}

fn close_help(state: &mut AppState) -> Vec<Effect> {
    if state.mode != Mode::Help {
        return fail(state, "帮助面板没有打开");
    }
    state.mode = Mode::Normal;
    state.set_status("已关闭帮助");
    Vec::new()
}

fn help_scroll(state: &mut AppState, delta: i32) -> Vec<Effect> {
    if state.mode != Mode::Help {
        return fail(state, "帮助面板没有打开");
    }
    let max = keymap::help_line_count().saturating_sub(1);
    let current = state.help_scroll.min(max);
    let next = (current as isize + delta as isize).clamp(0, max as isize) as usize;
    if next == current {
        state.help_scroll = next;
        state.set_status(if delta < 0 {
            "已在帮助顶部"
        } else {
            "已在帮助底部"
        });
    } else {
        state.help_scroll = next;
    }
    Vec::new()
}

// ---------------------------------------------------------------------------
// Playback & queue
// ---------------------------------------------------------------------------

fn start_track(state: &mut AppState, track_index: usize) -> Vec<Effect> {
    let Some(track) = state.tracks.get(track_index).cloned() else {
        return fail(state, "曲目不存在");
    };
    state.lyrics = Lyrics::default();
    state.lyrics_track = None;
    state.set_status(format!(
        "正在播放：{} — {}",
        track.title,
        track.artist_display()
    ));
    vec![
        Effect::Play {
            track: track_index,
            path: track.path.clone(),
        },
        Effect::LoadLyrics { track: track_index },
    ]
}

fn toggle_play(state: &mut AppState) -> Vec<Effect> {
    if state.current_track().is_none() {
        return fail(
            state,
            "没有正在播放的曲目：按 1 回到歌曲页，Enter 播放选中项",
        );
    }
    let was_playing = state.playback.playing;
    state.set_status(if was_playing {
        "已暂停"
    } else {
        "继续播放"
    });
    vec![Effect::Player(PlayerCommand::Toggle)]
}

fn xorshift(state: &mut AppState) -> u64 {
    let mut x = state.rng_state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    state.rng_state = x;
    x
}

fn fisher_yates(state: &mut AppState, items: &mut [usize]) {
    if items.len() < 2 {
        return;
    }
    for i in (1..items.len()).rev() {
        let j = (xorshift(state) % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

/// Rebuild the shuffled play order, keeping the current track at the front.
fn rebuild_shuffle(state: &mut AppState) {
    let len = state.queue.len();
    if len == 0 {
        state.shuffle_order.clear();
        state.shuffle_index = 0;
        return;
    }
    if let Some(current) = state.queue_pos.filter(|pos| *pos < len) {
        let mut rest: Vec<usize> = (0..len).filter(|pos| *pos != current).collect();
        fisher_yates(state, &mut rest);
        let mut order = vec![current];
        order.extend(rest);
        state.shuffle_order = order;
    } else {
        let mut order: Vec<usize> = (0..len).collect();
        fisher_yates(state, &mut order);
        state.shuffle_order = order;
    }
    state.shuffle_index = 0;
}

enum StepOutcome {
    Track(usize),
    Boundary(&'static str),
    Empty,
}

fn queue_step(state: &mut AppState, direction: i8, manual: bool) -> StepOutcome {
    let len = state.queue.len();
    if len == 0 {
        return StepOutcome::Empty;
    }
    let wraps =
        state.settings.repeat == Repeat::All || (manual && state.settings.repeat == Repeat::One);

    if state.settings.shuffle {
        if state.shuffle_order.len() != len {
            rebuild_shuffle(state);
        }
        if state.queue_pos.is_none() {
            state.queue_pos =
                Some(state.shuffle_order[state.shuffle_index.min(state.shuffle_order.len() - 1)]);
        }
        if direction >= 0 {
            if state.shuffle_index + 1 < state.shuffle_order.len() {
                state.shuffle_index += 1;
                let pos = state.shuffle_order[state.shuffle_index];
                state.queue_pos = Some(pos);
                return StepOutcome::Track(pos);
            }
            if wraps {
                rebuild_shuffle(state);
                // On a new cycle, avoid immediately repeating the current track.
                if state.shuffle_order.len() > 1
                    && state.shuffle_order.first().copied() == state.queue_pos
                {
                    let first = state.shuffle_order.remove(0);
                    state.shuffle_order.push(first);
                }
                state.shuffle_index = 0;
                let pos = state.shuffle_order[0];
                state.queue_pos = Some(pos);
                return StepOutcome::Track(pos);
            }
            return StepOutcome::Boundary(if manual {
                "已到随机序列末尾（r 切换循环模式）"
            } else {
                "播放队列已播放完毕"
            });
        }
        if state.shuffle_index > 0 {
            state.shuffle_index -= 1;
            let pos = state.shuffle_order[state.shuffle_index];
            state.queue_pos = Some(pos);
            return StepOutcome::Track(pos);
        }
        if wraps {
            state.shuffle_index = state.shuffle_order.len() - 1;
            let pos = state.shuffle_order[state.shuffle_index];
            state.queue_pos = Some(pos);
            return StepOutcome::Track(pos);
        }
        return StepOutcome::Boundary(if manual {
            "已在随机序列开头（r 切换循环模式）"
        } else {
            "播放列表已结束"
        });
    }

    let current = state.queue_pos.unwrap_or(0).min(len - 1);
    let next = current as isize + direction as isize;
    if next < 0 {
        if wraps {
            let pos = len - 1;
            state.queue_pos = Some(pos);
            return StepOutcome::Track(pos);
        }
        return StepOutcome::Boundary(if manual {
            "已在队首（r 切换循环模式）"
        } else {
            "播放列表已结束"
        });
    }
    let next = next as usize;
    if next >= len {
        if wraps {
            state.queue_pos = Some(0);
            return StepOutcome::Track(0);
        }
        return StepOutcome::Boundary(if manual {
            "已到队尾（r 切换循环模式）"
        } else {
            "播放队列已播放完毕"
        });
    }
    state.queue_pos = Some(next);
    StepOutcome::Track(next)
}

fn track_step(state: &mut AppState, direction: i8) -> Vec<Effect> {
    if state.queue.is_empty() {
        return fail(state, "队列为空：在列表里按 Enter 开始播放，或按 a 入队");
    }
    match queue_step(state, direction, true) {
        StepOutcome::Track(pos) => {
            let track_index = state.queue[pos];
            start_track(state, track_index)
        }
        StepOutcome::Boundary(message) => fail(state, message),
        StepOutcome::Empty => fail(state, "队列为空"),
    }
}

fn on_track_ended(state: &mut AppState) -> Vec<Effect> {
    if state.queue.is_empty() || state.current_track().is_none() {
        state.playback.playing = false;
        return Vec::new();
    }
    if state.settings.repeat == Repeat::One {
        if let Some(track_index) = state.current_track() {
            if let Some(track) = state.tracks.get(track_index).cloned() {
                state.set_status(format!(
                    "单曲循环：{} — {}",
                    track.title,
                    track.artist_display()
                ));
                return vec![Effect::Play {
                    track: track_index,
                    path: track.path,
                }];
            }
        }
    }
    match queue_step(state, 1, false) {
        StepOutcome::Track(pos) => {
            let track_index = state.queue[pos];
            let Some(track) = state.tracks.get(track_index).cloned() else {
                return Vec::new();
            };
            state.set_status(format!(
                "下一首：{} — {}",
                track.title,
                track.artist_display()
            ));
            state.lyrics = Lyrics::default();
            state.lyrics_track = None;
            vec![
                Effect::Play {
                    track: track_index,
                    path: track.path,
                },
                Effect::LoadLyrics { track: track_index },
            ]
        }
        StepOutcome::Boundary(message) => {
            state.playback.playing = false;
            state.set_status(message);
            vec![Effect::Player(PlayerCommand::Stop)]
        }
        StepOutcome::Empty => {
            state.playback.playing = false;
            Vec::new()
        }
    }
}

fn seek_relative(state: &mut AppState, delta_ms: i64) -> Vec<Effect> {
    if state.current_track().is_none() {
        return fail(state, "当前没有播放中的曲目，无法跳转");
    }
    let duration_ms = state.playback.duration_ms.or_else(|| {
        state
            .current_track_ref()
            .and_then(|track| track.duration_secs.map(|secs| secs * 1000))
    });
    let current = state.playback.position_ms;
    let target = seek_target(current, delta_ms, duration_ms);
    state.playback.position_ms = target;
    let verb = if delta_ms < 0 { "快退" } else { "快进" };
    state.set_status(format!(
        "{verb} {} 秒 → {}",
        delta_ms.abs() / 1000,
        fmt_ms(target)
    ));
    vec![Effect::Player(PlayerCommand::SeekAbsolute(target))]
}

fn apply_volume(state: &mut AppState, value: i32) -> Vec<Effect> {
    let clamped = value.clamp(0, 100) as u8;
    state.settings.volume = clamped;
    state.set_status(format!("音量 {clamped}%"));
    vec![
        Effect::Player(PlayerCommand::SetVolume(clamped)),
        Effect::SaveSettings(state.settings.clone()),
    ]
}

fn set_shuffle(state: &mut AppState, on: bool) -> Vec<Effect> {
    if state.settings.shuffle == on {
        state.set_status(format!("随机播放已是：{}", if on { "开" } else { "关" }));
        return Vec::new();
    }
    state.settings.shuffle = on;
    if on {
        rebuild_shuffle(state);
    } else {
        state.shuffle_order.clear();
        state.shuffle_index = 0;
    }
    state.set_status(format!("随机播放：{}", if on { "开" } else { "关" }));
    vec![Effect::SaveSettings(state.settings.clone())]
}

fn set_repeat(state: &mut AppState, repeat: Repeat) -> Vec<Effect> {
    if state.settings.repeat == repeat {
        state.set_status(format!("循环模式已是：{}", repeat.label()));
        return Vec::new();
    }
    state.settings.repeat = repeat;
    state.set_status(format!("循环模式：{}", repeat.label()));
    vec![Effect::SaveSettings(state.settings.clone())]
}

// ---------------------------------------------------------------------------
// Library / queue / settings
// ---------------------------------------------------------------------------

fn toggle_favorite(state: &mut AppState) -> Vec<Effect> {
    let Some(track_index) = state.selected_track() else {
        return fail(state, "此页面没有可收藏的曲目");
    };
    let Some(track) = state.tracks.get(track_index).cloned() else {
        return fail(state, "曲目不存在");
    };
    let key = AppState::favorite_key(&track);
    let now_favorite = if state.favorites.contains(&key) {
        state.favorites.remove(&key);
        false
    } else {
        state.favorites.insert(key);
        true
    };
    if state.screen == Screen::Favorites {
        let len = state.list_len();
        if state.sel() >= len {
            state.set_sel(len.saturating_sub(1));
        }
    }
    state.set_status(if now_favorite {
        format!("已收藏：{}", track.title)
    } else {
        format!("已取消收藏：{}", track.title)
    });
    vec![Effect::SaveFavorites(state.favorites.clone())]
}

fn add_to_queue(state: &mut AppState) -> Vec<Effect> {
    let Some(track_index) = state.selected_track() else {
        return fail(state, "此页面没有可加入队列的曲目");
    };
    let title = state
        .tracks
        .get(track_index)
        .map(|track| track.title.clone())
        .unwrap_or_default();
    if state.queue.contains(&track_index) {
        state.set_status(format!("已在队列中：{title}"));
        return Vec::new();
    }
    state.queue.push(track_index);
    let new_pos = state.queue.len() - 1;
    if state.settings.shuffle {
        if state.shuffle_order.len() == state.queue.len() - 1 {
            state.shuffle_order.push(new_pos);
        } else {
            rebuild_shuffle(state);
        }
    }
    state.set_status(format!(
        "已加入队列：{title}（队列共 {} 首）",
        state.queue.len()
    ));
    Vec::new()
}

fn remove_from_queue(state: &mut AppState) -> Vec<Effect> {
    if state.queue.is_empty() {
        return fail(state, "队列为空，无法移除");
    }
    let pos = state.clamped_sel().min(state.queue.len() - 1);
    let removed_track = state.queue.remove(pos);
    let title = state
        .tracks
        .get(removed_track)
        .map(|track| track.title.clone())
        .unwrap_or_default();
    if state.queue.is_empty() {
        state.queue_pos = None;
        state.sel_queue = 0;
        state.shuffle_order.clear();
        state.shuffle_index = 0;
        state.set_status(format!("队列已清空并停止播放：{title}"));
        return vec![Effect::Player(PlayerCommand::Stop)];
    }
    if state.queue_pos == Some(pos) {
        let new_pos = pos.min(state.queue.len() - 1);
        state.queue_pos = Some(new_pos);
        state.sel_queue = new_pos;
        if state.settings.shuffle {
            rebuild_shuffle(state);
        } else {
            state.shuffle_order.clear();
            state.shuffle_index = 0;
        }
        let next_index = state.queue[new_pos];
        return start_track(state, next_index);
    }
    if let Some(current) = state.queue_pos {
        if pos < current {
            state.queue_pos = Some(current - 1);
        }
    }
    state.sel_queue = state.sel_queue.min(state.queue.len() - 1);
    if state.settings.shuffle {
        rebuild_shuffle(state);
    } else {
        state.shuffle_order.clear();
        state.shuffle_index = 0;
    }
    state.set_status(format!(
        "已从队列移除：{title}（剩余 {} 首）",
        state.queue.len()
    ));
    Vec::new()
}

fn clear_queue(state: &mut AppState) -> Vec<Effect> {
    if state.queue.is_empty() {
        return fail(state, "队列已经是空的");
    }
    state.queue.clear();
    state.queue_pos = None;
    state.sel_queue = 0;
    state.shuffle_order.clear();
    state.shuffle_index = 0;
    state.lyrics = Lyrics::default();
    state.lyrics_track = None;
    state.set_status("队列已清空");
    vec![Effect::Player(PlayerCommand::Stop)]
}

fn adjust_setting(state: &mut AppState, delta: i32) -> Vec<Effect> {
    let len = state.settings_registry.len();
    if len == 0 {
        return fail(state, "没有可配置的设置项");
    }
    let row = state.clamped_sel().min(len - 1);
    let Some(field) = state.settings_registry.get(row).copied() else {
        return fail(state, "设置项不存在");
    };
    let before = state.settings.clone();
    let mut after = before.clone();
    match field.apply_adjust(&mut after, delta) {
        Ok(message) => {
            // Onboarding/settings schema functions never fail for built-ins;
            // text fields return an informational message and leave values
            // unchanged (no save effect).
            state.settings = after.clone();
            state.set_status(message);
            if before == after {
                Vec::new()
            } else {
                let mut effects = vec![Effect::SaveSettings(after.clone())];
                if before.volume != after.volume {
                    effects.push(Effect::Player(PlayerCommand::SetVolume(after.volume)));
                }
                if before.music_dir != after.music_dir {
                    effects.push(Effect::RescanLibrary);
                }
                effects
            }
        }
        Err(error) => fail(state, error),
    }
}

// ---------------------------------------------------------------------------
// Inline text setting edit (Settings -> e, Mode::Edit)
// ---------------------------------------------------------------------------

fn begin_setting_edit(state: &mut AppState) -> Vec<Effect> {
    let len = state.settings_registry.len();
    if len == 0 {
        return fail(state, "没有可编辑的设置项");
    }
    let row = state.clamped_sel().min(len - 1);
    let Some(field) = state.settings_registry.get(row).copied() else {
        return fail(state, "设置项不存在");
    };
    if !field.is_editable_text() {
        return fail(
            state,
            format!("「{}」不需要文本编辑：Enter / ← → 调整即可", field.label),
        );
    }
    let current = field.current_text(&state.settings);
    state.mode = Mode::Edit;
    state.editing = Some(SettingsEdit {
        field_index: row,
        buffer: current.clone(),
    });
    state.set_status(format!(
        "编辑「{}」· Enter 保存 · Esc 取消 · 配置写入 ~/.config/zmuse/config.toml（当前：{}）",
        field.label, current
    ));
    Vec::new()
}

fn edit_setting_action(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::InputChar(character) => {
            if !character.is_control() {
                if let Some(edit) = state.editing.as_mut() {
                    edit.buffer.push(character);
                }
            }
            Vec::new()
        }
        Action::InputBackspace => {
            let popped = state
                .editing
                .as_mut()
                .and_then(|edit| edit.buffer.pop())
                .is_some();
            if !popped {
                state.set_status("输入框已为空");
            }
            Vec::new()
        }
        Action::InputClear => {
            let was_empty = state
                .editing
                .as_ref()
                .map(|edit| edit.buffer.is_empty())
                .unwrap_or(true);
            if was_empty {
                state.set_status("输入框已为空");
            } else if let Some(edit) = state.editing.as_mut() {
                edit.buffer.clear();
                state.set_status("已清空输入");
            }
            Vec::new()
        }
        Action::InputCancel => {
            state.editing = None;
            state.mode = Mode::Normal;
            state.set_status("已取消编辑");
            Vec::new()
        }
        Action::InputCommit => commit_setting_edit(state),
        Action::Quit => {
            state.editing = None;
            state.mode = Mode::Normal;
            state.quit = true;
            state.set_status("退出");
            vec![Effect::Quit]
        }
        Action::Unbound { key } => {
            let hint = keymap::hints(Mode::Edit, state.screen, 60);
            state.set_status(format!("「{key}」在编辑模式无绑定 · {hint}"));
            Vec::new()
        }
        _ => {
            state.set_status("编辑模式：直接输入 · Enter 保存 · Esc 取消");
            Vec::new()
        }
    }
}

fn commit_setting_edit(state: &mut AppState) -> Vec<Effect> {
    let Some(edit) = state.editing.clone() else {
        return fail(state, "没有正在编辑的设置项");
    };
    let Some(field) = state.settings_registry.get(edit.field_index).copied() else {
        return fail(state, "设置项不存在");
    };
    let before = state.settings.clone();
    let mut after = before.clone();
    match field.apply_text(&mut after, &edit.buffer) {
        Ok(message) => {
            state.settings = after.clone();
            state.editing = None;
            state.mode = Mode::Normal;
            state.set_status(message);
            if before == after {
                Vec::new()
            } else {
                let mut effects = vec![Effect::SaveSettings(after.clone())];
                if before.music_dir != after.music_dir {
                    effects.push(Effect::RescanLibrary);
                }
                effects
            }
        }
        Err(error) => {
            // Stay in edit mode so the user can fix the value.
            fail(state, format!("「{}」保存失败：{error}", field.label))
        }
    }
}

// ---------------------------------------------------------------------------
// Control socket actions
// ---------------------------------------------------------------------------

fn control_play(state: &mut AppState, target: Option<String>) -> Vec<Effect> {
    let target = target
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    match target {
        None => {
            if state.queue.is_empty() {
                if state.tracks.is_empty() {
                    return fail(state, "曲库为空");
                }
                state.queue = (0..state.tracks.len()).collect();
                state.queue_pos = Some(0);
                if state.settings.shuffle {
                    rebuild_shuffle(state);
                }
                return start_track(state, state.queue[0]);
            }
            let Some(current_pos) = state.queue_pos else {
                state.queue_pos = Some(0);
                let track_index = state.queue[0];
                return start_track(state, track_index);
            };
            let track_index = state.queue[current_pos];
            if state.playback.loaded {
                if state.playback.playing {
                    let title = state
                        .tracks
                        .get(track_index)
                        .map(|track| track.title.clone())
                        .unwrap_or_default();
                    state.set_status(format!("已在播放：{title}"));
                    Vec::new()
                } else {
                    let title = state
                        .tracks
                        .get(track_index)
                        .map(|track| track.title.clone())
                        .unwrap_or_default();
                    state.set_status(format!("播放：{title}"));
                    vec![Effect::Player(PlayerCommand::Resume)]
                }
            } else {
                start_track(state, track_index)
            }
        }
        Some(text) => {
            let track_index = if let Ok(number) = text.parse::<usize>() {
                if number == 0 || number > state.tracks.len() {
                    return fail(state, format!("序号超出范围：1..={}", state.tracks.len()));
                }
                number - 1
            } else {
                let needle = text.to_lowercase();
                match state.tracks.iter().position(|track| {
                    track.title.to_lowercase().contains(&needle)
                        || track.artist.to_lowercase().contains(&needle)
                        || track.album.to_lowercase().contains(&needle)
                }) {
                    Some(index) => index,
                    None => return fail(state, format!("没有匹配的曲目：{text}")),
                }
            };
            state.queue = vec![track_index];
            state.queue_pos = Some(0);
            state.sel_queue = 0;
            if state.settings.shuffle {
                rebuild_shuffle(state);
            } else {
                state.shuffle_order.clear();
                state.shuffle_index = 0;
            }
            start_track(state, track_index)
        }
    }
}

fn current_title(state: &AppState) -> String {
    state
        .current_track_ref()
        .map(|track| track.title.clone())
        .unwrap_or_default()
}

fn control_pause(state: &mut AppState) -> Vec<Effect> {
    if state.current_track().is_none() {
        return fail(state, "没有正在播放的曲目");
    }
    if !state.playback.playing {
        state.set_status("当前已是暂停状态");
        return Vec::new();
    }
    state.set_status("已暂停");
    vec![Effect::Player(PlayerCommand::Pause)]
}

fn control_resume(state: &mut AppState) -> Vec<Effect> {
    if state.current_track().is_none() {
        return fail(state, "没有正在播放的曲目");
    }
    if state.playback.playing {
        state.set_status("当前已在播放");
        return Vec::new();
    }
    state.set_status(format!("继续播放：{}", current_title(state)));
    vec![Effect::Player(PlayerCommand::Resume)]
}

fn control_toggle(state: &mut AppState) -> Vec<Effect> {
    if state.current_track().is_none() {
        return fail(state, "没有正在播放的曲目");
    }
    state.set_status(if state.playback.playing {
        "已暂停"
    } else {
        "继续播放"
    });
    vec![Effect::Player(PlayerCommand::Toggle)]
}

fn control_stop(state: &mut AppState) -> Vec<Effect> {
    state.queue_pos = None;
    state.playback.playing = false;
    state.lyrics = Lyrics::default();
    state.lyrics_track = None;
    state.set_status("已停止播放");
    vec![Effect::Player(PlayerCommand::Stop)]
}

// ---------------------------------------------------------------------------
// Tests: every action branch and every key in every mode
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Track;
    use crate::interaction::key::Key;
    use crate::player::PlayerSnapshot;
    use crate::storage::Settings;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    fn track(title: &str, artist: &str, album: &str) -> Track {
        Track {
            path: PathBuf::from(format!("/music/{artist}/{album}/{title}.flac")),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            album_artist: String::new(),
            track_no: None,
            disc_no: None,
            year: Some(2020),
            duration_secs: Some(200),
            sample_rate: Some(44_100),
            bit_depth: Some(16),
            codec: "FLAC".into(),
        }
    }

    fn fixture() -> AppState {
        let tracks = vec![
            track("晴天", "周杰伦", "叶惠美"),
            track("稻香", "周杰伦", "魔杰座"),
            track("夜曲", "周杰伦", "十一月的萧邦"),
            track("平凡之路", "朴树", "猎户星座"),
            track("生如夏花", "朴树", "生如夏花"),
        ];
        AppState::new(tracks, BTreeSet::new(), Settings::default())
    }

    fn press(state: &mut AppState, key: Key) -> Vec<Effect> {
        let action = keymap::resolve(state.mode, state.screen, key);
        update(state, action)
    }

    fn type_text(state: &mut AppState, text: &str) {
        for character in text.chars() {
            press(state, Key::Char(character));
        }
    }

    // ---- navigation vocabulary ----

    #[test]
    fn move_keys_move_selection_and_report_both_boundaries() {
        let mut state = fixture();
        press(&mut state, Key::Char('j'));
        assert_eq!(state.sel_songs, 1);
        press(&mut state, Key::Down);
        assert_eq!(state.sel_songs, 2);
        press(&mut state, Key::Char('k'));
        assert_eq!(state.sel_songs, 1);
        for _ in 0..10 {
            press(&mut state, Key::Up);
        }
        assert_eq!(state.sel_songs, 0);
        assert!(state.status.contains("顶部"), "status={}", state.status);
        press(&mut state, Key::Char('G'));
        assert_eq!(state.sel_songs, 4);
        press(&mut state, Key::Char('G'));
        assert!(state.status.contains("底部"), "status={}", state.status);
        press(&mut state, Key::Char('g'));
        assert_eq!(state.sel_songs, 0);
    }

    #[test]
    fn page_keys_jump_by_ten_and_clamp() {
        let mut state = fixture();
        state.sel_songs = 0;
        press(&mut state, Key::PageDown);
        assert_eq!(state.sel_songs, 4);
        press(&mut state, Key::PageUp);
        assert_eq!(state.sel_songs, 0);
    }

    #[test]
    fn moving_on_an_empty_list_or_now_playing_always_gives_feedback() {
        let mut state = fixture();
        state.query = "不存在".into();
        press(&mut state, Key::Char('j'));
        assert!(state.status.contains("列表为空"), "status={}", state.status);

        let mut state = fixture();
        press(&mut state, Key::Char('7'));
        let seq = state.status_seq;
        press(&mut state, Key::Char('j'));
        assert!(state.status_seq > seq);
        assert!(
            state.status.contains("正在播放页"),
            "status={}",
            state.status
        );
    }

    #[test]
    fn tab_and_number_keys_switch_tabs_and_clear_query() {
        let mut state = fixture();
        state.query = "周".into();
        state.mode = Mode::Search;
        press(&mut state, Key::Tab);
        // Tab is not bound in Search mode.
        assert_eq!(state.mode, Mode::Search);
        assert!(state.status.contains("无绑定"));

        let mut state = fixture();
        state.query = "周".into();
        press(&mut state, Key::Tab);
        assert_eq!(state.screen, Screen::Albums);
        assert!(state.query.is_empty());
        press(&mut state, Key::Char('4'));
        assert_eq!(state.screen, Screen::Favorites);
        assert!(state.status.contains("收藏"), "status={}", state.status);
        press(&mut state, Key::BackTab);
        assert_eq!(state.screen, Screen::Artists);
        press(&mut state, Key::Char('7'));
        assert_eq!(state.screen, Screen::NowPlaying);
        press(&mut state, Key::Tab);
        assert_eq!(state.screen, Screen::Songs, "tabs wrap around");
    }

    #[test]
    fn esc_clears_query_first_then_returns_to_root() {
        let mut state = fixture();
        state.screen = Screen::Favorites;
        state.query = "周".into();
        press(&mut state, Key::Esc);
        assert_eq!(state.screen, Screen::Favorites);
        assert!(state.query.is_empty());
        assert!(state.status.contains("清除过滤"));
        press(&mut state, Key::Esc);
        assert_eq!(state.screen, Screen::Songs);
        assert!(state.status.contains("返回歌曲页"));
        press(&mut state, Key::Esc);
        assert_eq!(state.screen, Screen::Songs);
        assert!(state.status.contains("根页面"));
    }

    #[test]
    fn albums_drill_down_and_back_clears_context() {
        let mut state = fixture();
        press(&mut state, Key::Char('2'));
        assert_eq!(state.screen, Screen::Albums);
        assert!(!state.album_rows().is_empty());
        state.sel_albums = 0;
        let row = state.album_rows()[0].clone();
        press(&mut state, Key::Enter);
        assert_eq!(state.screen, Screen::AlbumTracks);
        assert_eq!(
            state.album_view,
            Some((row.album.clone(), row.artist.clone()))
        );
        assert_eq!(state.list_len(), row.tracks);
        press(&mut state, Key::Esc);
        assert_eq!(state.screen, Screen::Albums);
        assert_eq!(state.album_view, None);
        assert!(state.status.contains("返回专辑"));
    }

    #[test]
    fn artists_drill_down_and_back_clears_context() {
        let mut state = fixture();
        press(&mut state, Key::Char('3'));
        let rows = state.artist_rows();
        let index = rows.iter().position(|row| row.name == "朴树").unwrap();
        state.sel_artists = index;
        press(&mut state, Key::Enter);
        assert_eq!(state.screen, Screen::ArtistTracks);
        assert_eq!(state.artist_view.as_deref(), Some("朴树"));
        assert_eq!(state.list_len(), 2);
        press(&mut state, Key::Esc);
        assert_eq!(state.screen, Screen::Artists);
        assert_eq!(state.artist_view, None);
    }

    #[test]
    fn entering_on_songs_builds_queue_from_visible_list_and_plays() {
        let mut state = fixture();
        state.sel_songs = 2;
        let effects = press(&mut state, Key::Enter);
        assert_eq!(state.queue, vec![0, 1, 2, 3, 4]);
        assert_eq!(state.queue_pos, Some(2));
        assert_eq!(state.screen, Screen::Songs, "playing does not steal focus");
        assert!(effects.contains(&Effect::Play {
            track: 2,
            path: PathBuf::from("/music/周杰伦/十一月的萧邦/夜曲.flac"),
        }));
        assert!(effects.contains(&Effect::LoadLyrics { track: 2 }));
        assert!(state.status.contains("正在播放：夜曲"));
    }

    #[test]
    fn entering_on_filtered_list_queues_only_the_visible_tracks() {
        let mut state = fixture();
        state.query = "朴树".into();
        press(&mut state, Key::Enter);
        assert_eq!(state.queue, vec![3, 4]);
        assert_eq!(state.queue_pos, Some(0));
        assert!(state.status.contains("平凡之路"));
    }

    #[test]
    fn entering_on_an_empty_list_or_now_playing_gives_feedback() {
        let mut state = fixture();
        state.query = "不存在".into();
        let effects = press(&mut state, Key::Enter);
        assert!(effects.is_empty());
        assert!(state.status.contains("列表为空"), "status={}", state.status);

        let mut state = fixture();
        press(&mut state, Key::Char('7'));
        press(&mut state, Key::Enter);
        assert!(
            state.status.contains("正在播放页"),
            "status={}",
            state.status
        );
    }

    // ---- search mode ----

    #[test]
    fn open_search_only_on_searchable_screens() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        assert_eq!(state.mode, Mode::Search);

        for screen in [Screen::Queue, Screen::Settings, Screen::NowPlaying] {
            let mut state = fixture();
            state.screen = screen;
            press(&mut state, Key::Char('/'));
            assert_eq!(state.mode, Mode::Normal, "{screen:?} must not enter search");
            assert!(
                state.status.contains("不支持搜索"),
                "status={}",
                state.status
            );
        }
    }

    #[test]
    fn typing_in_search_mode_never_fires_shortcuts_and_filters_live() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        type_text(&mut state, "q n /?");
        assert_eq!(state.query, "q n /?");
        assert!(!state.quit, "q must not quit while typing");
        assert_eq!(state.mode, Mode::Search);
        assert_eq!(
            state.queue_pos, None,
            "Space must not start playback while typing"
        );
        assert_eq!(
            keymap::resolve(Mode::Search, Screen::Songs, Key::Char(' ')),
            Action::InputChar(' ')
        );
        assert_eq!(
            keymap::resolve(Mode::Search, Screen::Songs, Key::Char('q')),
            Action::InputChar('q')
        );
    }

    #[test]
    fn enter_commits_search_keeping_filter_and_esc_cancels_clearing_it() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        type_text(&mut state, "周杰伦");
        press(&mut state, Key::Enter);
        assert_eq!(state.mode, Mode::Normal);
        assert_eq!(state.query, "周杰伦");
        assert_eq!(state.list_len(), 3);
        assert!(state.status.contains("过滤：周杰伦（3 项）"));

        press(&mut state, Key::Char('/'));
        assert!(state.query.is_empty(), "/ starts a fresh search");
        type_text(&mut state, "夜曲");
        press(&mut state, Key::Esc);
        assert_eq!(state.mode, Mode::Normal);
        assert!(state.query.is_empty());
        assert!(state.status.contains("已取消搜索"));
    }

    #[test]
    fn backspace_delete_and_ctrl_u_edit_the_query_with_empty_feedback() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        press(&mut state, Key::Backspace);
        assert!(state.status.contains("为空"));
        type_text(&mut state, "晴天x");
        press(&mut state, Key::Backspace);
        assert_eq!(state.query, "晴天");
        press(&mut state, Key::Delete);
        assert!(state.query.is_empty());
        assert!(state.status.contains("清空"));
        type_text(&mut state, "稻香");
        press(&mut state, Key::Ctrl('u'));
        assert!(state.query.is_empty());
    }

    #[test]
    fn arrows_move_through_filtered_results_while_typing() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        type_text(&mut state, "周杰伦");
        assert_eq!(state.list_len(), 3);
        press(&mut state, Key::Down);
        assert_eq!(state.sel_songs, 1);
        press(&mut state, Key::Up);
        assert_eq!(state.sel_songs, 0);
        press(&mut state, Key::PageDown);
        assert_eq!(state.sel_songs, 2);
        assert_eq!(state.mode, Mode::Search);
    }

    #[test]
    fn search_mode_unbound_key_gives_feedback_instead_of_leaking() {
        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        let seq = state.status_seq;
        press(&mut state, Key::Tab);
        assert_eq!(state.mode, Mode::Search);
        assert!(state.status_seq > seq);
        assert!(state.status.contains("Tab") && state.status.contains("无绑定"));
    }

    // ---- help ----

    #[test]
    fn help_opens_scrolls_clamps_and_closes() {
        let mut state = fixture();
        press(&mut state, Key::Char('?'));
        assert_eq!(state.mode, Mode::Help);
        assert!(state.help_scroll == 0);
        press(&mut state, Key::Char('j'));
        assert_eq!(state.help_scroll, 1);
        press(&mut state, Key::Char('k'));
        assert_eq!(state.help_scroll, 0);
        press(&mut state, Key::Char('k'));
        assert!(state.status.contains("顶部"));
        press(&mut state, Key::Char('G'));
        let max = keymap::help_line_count().saturating_sub(1);
        assert_eq!(state.help_scroll, max);
        press(&mut state, Key::Char('g'));
        assert_eq!(state.help_scroll, 0);
        press(&mut state, Key::Char('q'));
        assert_eq!(state.mode, Mode::Normal);
        assert!(!state.quit, "q closes help instead of quitting");
        assert!(state.status.contains("已关闭帮助"));
    }

    #[test]
    fn help_scroll_and_close_fail_outside_help_mode() {
        let mut state = fixture();
        let effects = update(&mut state, Action::HelpScroll(1));
        assert!(effects.is_empty());
        assert!(state.last_action_error.is_some());
        assert!(state.status.contains("帮助面板没有打开"));
        update(&mut state, Action::CloseHelp);
        assert!(state.status.contains("帮助面板没有打开"));
    }

    #[test]
    fn unbound_key_prints_hint_for_current_mode() {
        let mut state = fixture();
        state.screen = Screen::Settings;
        let effects = press(&mut state, Key::Char('a'));
        assert!(effects.is_empty());
        assert!(state.status.contains("无绑定"), "status={}", state.status);
        assert!(state.status.contains("设置"), "status={}", state.status);
        assert!(
            state.status.contains("Enter"),
            "status must include the hint: {}",
            state.status
        );
    }

    // ---- transport ----

    #[test]
    fn space_without_a_track_fails_with_guidance() {
        let mut state = fixture();
        let effects = press(&mut state, Key::Char(' '));
        assert!(effects.is_empty());
        assert!(state.last_action_error.is_some());
        assert!(state.status.contains("没有正在播放的曲目"));
    }

    #[test]
    fn space_with_a_track_sends_toggle_and_reports_state() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.playback.playing = true;
        let effects = press(&mut state, Key::Char(' '));
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Toggle)]);
        assert_eq!(state.status, "已暂停");
        state.playback.playing = false;
        press(&mut state, Key::Char(' '));
        assert_eq!(state.status, "继续播放");
    }

    #[test]
    fn next_and_prev_step_through_queue_and_report_both_ends() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 3, 4];
        state.queue_pos = Some(0);
        let effects = press(&mut state, Key::Char('n'));
        assert_eq!(state.queue_pos, Some(1));
        assert!(effects.contains(&Effect::Play {
            track: 3,
            path: PathBuf::from("/music/朴树/猎户星座/平凡之路.flac")
        }));
        press(&mut state, Key::Char('n'));
        assert_eq!(state.queue_pos, Some(2));
        let seq = state.status_seq;
        let effects = press(&mut state, Key::Char('n'));
        assert!(effects.is_empty());
        assert!(state.status_seq > seq);
        assert!(state.status.contains("已到队尾"), "status={}", state.status);
        press(&mut state, Key::Char('p'));
        assert_eq!(state.queue_pos, Some(1));
        press(&mut state, Key::Char('p'));
        press(&mut state, Key::Char('p'));
        assert_eq!(state.queue_pos, Some(0));
        assert!(state.status.contains("已在队首"), "status={}", state.status);
    }

    #[test]
    fn next_on_empty_queue_fails_with_definition() {
        let mut state = fixture();
        let effects = press(&mut state, Key::Char('n'));
        assert!(effects.is_empty());
        assert!(state.status.contains("队列为空"));
        assert!(state.last_action_error.is_some());
    }

    #[test]
    fn repeat_all_wraps_and_repeat_one_still_advances_manually() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1, 2];
        state.queue_pos = Some(2);
        state.settings.repeat = Repeat::All;
        press(&mut state, Key::Char('n'));
        assert_eq!(state.queue_pos, Some(0));
        press(&mut state, Key::Char('p'));
        assert_eq!(state.queue_pos, Some(2));

        state.settings.repeat = Repeat::One;
        state.queue_pos = Some(2);
        press(&mut state, Key::Char('n'));
        assert_eq!(
            state.queue_pos,
            Some(0),
            "manual next moves on even in repeat-one"
        );
    }

    #[test]
    fn shuffle_next_visits_every_track_once_then_stops_when_repeat_off() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1, 2, 3, 4];
        state.queue_pos = Some(0);
        press(&mut state, Key::Char('z'));
        assert!(state.settings.shuffle);
        assert_eq!(state.shuffle_order.len(), 5);
        let mut visited = vec![0usize];
        for _ in 0..4 {
            press(&mut state, Key::Char('n'));
            let pos = state.queue_pos.unwrap();
            assert!(!visited.contains(&pos), "pos {pos} repeated in one cycle");
            visited.push(pos);
        }
        let before = state.queue_pos;
        let effects = press(&mut state, Key::Char('n'));
        assert!(effects.is_empty());
        assert_eq!(state.queue_pos, before);
        assert!(
            state.status.contains("随机序列末尾"),
            "status={}",
            state.status
        );
    }

    #[test]
    fn shuffle_prev_walks_back_and_repeat_all_starts_a_new_cycle() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1, 2, 3];
        state.queue_pos = Some(2);
        press(&mut state, Key::Char('z'));
        let order = state.shuffle_order.clone();
        assert_eq!(
            order[0], 2,
            "current track stays at the front of the new order"
        );
        press(&mut state, Key::Char('n'));
        let after_next = state.queue_pos.unwrap();
        assert_eq!(after_next, order[1]);
        press(&mut state, Key::Char('p'));
        assert_eq!(state.queue_pos, Some(2));
        state.settings.repeat = Repeat::All;
        for _ in 0..10 {
            press(&mut state, Key::Char('n'));
        }
        // Never stuck: with repeat-all, next always yields a new track.
        assert!(state.queue_pos.is_some());
        assert_eq!(
            state.status.starts_with("正在播放："),
            true,
            "status={}",
            state.status
        );
    }

    #[test]
    fn track_ended_repeat_one_replays_the_same_track_without_reloading_lyrics() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.settings.repeat = Repeat::One;
        state.settings.shuffle = true;
        let effects = update(&mut state, Action::TrackEnded);
        assert_eq!(state.queue_pos, Some(0));
        assert!(effects.contains(&Effect::Play {
            track: 0,
            path: PathBuf::from("/music/周杰伦/叶惠美/晴天.flac")
        }));
        assert!(!effects
            .iter()
            .any(|effect| matches!(effect, Effect::LoadLyrics { .. })));
        assert!(state.status.contains("单曲循环"));
    }

    #[test]
    fn track_ended_advances_and_stops_at_the_end_when_repeat_off() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1];
        state.queue_pos = Some(0);
        let effects = update(&mut state, Action::TrackEnded);
        assert_eq!(state.queue_pos, Some(1));
        assert!(effects.contains(&Effect::Play {
            track: 1,
            path: PathBuf::from("/music/周杰伦/魔杰座/稻香.flac")
        }));
        assert!(effects.contains(&Effect::LoadLyrics { track: 1 }));

        state.settings.repeat = Repeat::Off;
        let effects = update(&mut state, Action::TrackEnded);
        assert!(effects.contains(&Effect::Player(PlayerCommand::Stop)));
        assert!(!state.playback.playing);
        assert!(state.status.contains("播放完毕"), "status={}", state.status);
    }

    #[test]
    fn track_ended_with_repeat_all_wraps_and_with_shuffle_advances() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1];
        state.queue_pos = Some(1);
        state.settings.repeat = Repeat::All;
        update(&mut state, Action::TrackEnded);
        assert_eq!(state.queue_pos, Some(0));

        state.settings.shuffle = true;
        state.queue = vec![0, 1, 2, 3];
        state.queue_pos = Some(0);
        update(&mut state, Action::TrackEnded);
        assert!(state.queue_pos.is_some());
        assert!(
            state.queue_pos != Some(0),
            "shuffle must move to another track"
        );
    }

    #[test]
    fn track_ended_with_nothing_playing_is_a_quiet_noop() {
        let mut state = fixture();
        let effects = update(&mut state, Action::TrackEnded);
        assert!(effects.is_empty());
        assert!(!state.playback.error.is_some());
    }

    #[test]
    fn seek_keys_clamp_to_track_bounds_and_emit_absolute_seek() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.playback.duration_ms = Some(200_000);
        state.playback.position_ms = 198_000;
        let effects = press(&mut state, Key::Right);
        assert_eq!(state.playback.position_ms, 200_000);
        assert_eq!(
            effects,
            vec![Effect::Player(PlayerCommand::SeekAbsolute(200_000))]
        );
        assert!(state.status.contains("快进 5 秒"));
        state.playback.position_ms = 2_000;
        let effects = press(&mut state, Key::Left);
        assert_eq!(state.playback.position_ms, 0);
        assert_eq!(
            effects,
            vec![Effect::Player(PlayerCommand::SeekAbsolute(0))]
        );
        assert!(state.status.contains("快退 5 秒"));
    }

    #[test]
    fn seek_without_a_track_fails_with_feedback() {
        let mut state = fixture();
        let effects = press(&mut state, Key::Right);
        assert!(effects.is_empty());
        assert!(state.status.contains("没有播放中的曲目"));
    }

    #[test]
    fn volume_keys_clamp_save_and_tell_the_player() {
        let mut state = fixture();
        press(&mut state, Key::Char('+'));
        assert_eq!(state.settings.volume, 75);
        assert_eq!(state.status, "音量 75%");
        for _ in 0..10 {
            press(&mut state, Key::Char('='));
        }
        assert_eq!(state.settings.volume, 100);
        assert!(state.status.contains("100%"));
        let effects = press(&mut state, Key::Char('-'));
        assert_eq!(state.settings.volume, 95);
        assert!(effects.contains(&Effect::Player(PlayerCommand::SetVolume(95))));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveSettings(_))));
        for _ in 0..30 {
            press(&mut state, Key::Char('-'));
        }
        assert_eq!(state.settings.volume, 0);
        assert_eq!(state.status, "音量 0%");
    }

    #[test]
    fn shuffle_and_repeat_keys_toggle_persist_and_take_effect() {
        let mut state = fixture();
        state.settings.repeat = Repeat::One;
        let effects = press(&mut state, Key::Char('r'));
        assert_eq!(state.settings.repeat, Repeat::Off);
        assert!(state.status.contains("关"));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveSettings(_))));
        let effects = press(&mut state, Key::Char('z'));
        assert!(state.settings.shuffle);
        assert_eq!(state.status, "随机播放：开");
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveSettings(_))));
        press(&mut state, Key::Char('z'));
        assert!(!state.settings.shuffle);
        assert_eq!(state.status, "随机播放：关");
    }

    // ---- queue & favorites ----

    #[test]
    fn add_to_queue_appends_reports_and_rejects_duplicates() {
        let mut state = fixture();
        state.sel_songs = 1;
        let effects = press(&mut state, Key::Char('a'));
        assert!(effects.is_empty());
        assert_eq!(state.queue, vec![1]);
        assert!(state.status.contains("已加入队列：稻香"));
        press(&mut state, Key::Char('a'));
        assert_eq!(state.queue, vec![1]);
        assert!(
            state.status.contains("已在队列中"),
            "status={}",
            state.status
        );
        state.sel_songs = 3;
        press(&mut state, Key::Char('a'));
        assert_eq!(state.queue, vec![1, 3]);
        assert!(state.status.contains("队列共 2 首"));
    }

    #[test]
    fn add_to_queue_is_unbound_on_settings_and_now_playing() {
        for screen in [Screen::Settings, Screen::NowPlaying] {
            let mut state = fixture();
            state.screen = screen;
            press(&mut state, Key::Char('a'));
            assert!(state.queue.is_empty(), "{screen:?} must not enqueue");
            assert!(
                state.status.contains("无绑定"),
                "{screen:?} status={}",
                state.status
            );
        }
    }

    #[test]
    fn favorite_key_toggles_saves_and_updates_favorites_view() {
        let mut state = fixture();
        state.sel_songs = 0;
        let effects = press(&mut state, Key::Char('f'));
        assert!(state.favorites.contains("/music/周杰伦/叶惠美/晴天.flac"));
        assert!(state.status.contains("已收藏：晴天"));
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveFavorites(_))));
        press(&mut state, Key::Char('4'));
        assert_eq!(state.visible_track_indices(), vec![0]);
        state.sel_favorites = 0;
        press(&mut state, Key::Char('f'));
        assert!(!state.favorites.contains("/music/周杰伦/叶惠美/晴天.flac"));
        assert!(state.status.contains("已取消收藏：晴天"));
        assert_eq!(state.list_len(), 0);
    }

    #[test]
    fn favorite_on_album_list_fails_with_feedback() {
        let mut state = fixture();
        press(&mut state, Key::Char('2'));
        press(&mut state, Key::Char('f'));
        assert!(state.status.contains("无绑定"), "status={}", state.status);
        let effects = update(&mut state, Action::ToggleFavorite);
        assert!(effects.is_empty());
        assert!(
            state.status.contains("没有可收藏"),
            "status={}",
            state.status
        );
    }

    #[test]
    fn favorite_works_on_now_playing_through_the_playing_track() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.playback.loaded = true;
        press(&mut state, Key::Char('7'));
        press(&mut state, Key::Char('f'));
        assert!(state.favorites.contains("/music/周杰伦/叶惠美/晴天.flac"));
        assert!(state.status.contains("已收藏：晴天"));
    }

    #[test]
    fn removing_a_track_before_the_current_one_keeps_playback_and_shifts_cursor() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1, 2];
        state.queue_pos = Some(2);
        state.sel_queue = 0;
        let effects = press(&mut state, Key::Char('d'));
        assert!(effects.is_empty());
        assert_eq!(state.queue, vec![1, 2]);
        assert_eq!(state.queue_pos, Some(1));
        assert!(state.status.contains("已从队列移除：晴天"));
    }

    #[test]
    fn removing_the_current_track_switches_to_the_next_one() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1, 2];
        state.queue_pos = Some(1);
        state.sel_queue = 1;
        let effects = press(&mut state, Key::Char('d'));
        assert_eq!(state.queue, vec![0, 2]);
        assert_eq!(state.queue_pos, Some(1));
        assert!(effects.contains(&Effect::Play {
            track: 2,
            path: PathBuf::from("/music/周杰伦/十一月的萧邦/夜曲.flac")
        }));
        assert!(state.status.contains("正在播放：夜曲"));
    }

    #[test]
    fn removing_the_last_current_track_stops_and_reports() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![0, 1];
        state.queue_pos = Some(1);
        state.sel_queue = 1;
        let effects = press(&mut state, Key::Delete);
        assert_eq!(state.queue, vec![0]);
        assert_eq!(state.queue_pos, Some(0));
        assert!(effects.contains(&Effect::Play {
            track: 0,
            path: PathBuf::from("/music/周杰伦/叶惠美/晴天.flac")
        }));

        let mut state = fixture();
        state.screen = Screen::Queue;
        state.queue = vec![2];
        state.queue_pos = Some(0);
        let effects = press(&mut state, Key::Char('d'));
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_pos, None);
        assert!(effects.contains(&Effect::Player(PlayerCommand::Stop)));
        assert!(state.status.contains("队列已清空并停止播放：夜曲"));
    }

    #[test]
    fn removing_from_empty_queue_and_clearing_empty_queue_fail_with_feedback() {
        let mut state = fixture();
        state.screen = Screen::Queue;
        press(&mut state, Key::Char('d'));
        assert!(state.status.contains("队列为空"));
        press(&mut state, Key::Char('c'));
        assert!(state.status.contains("空的"), "status={}", state.status);
    }

    #[test]
    fn clearing_the_queue_stops_playback_and_resets_state() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.screen = Screen::Queue;
        let effects = press(&mut state, Key::Char('c'));
        assert!(state.queue.is_empty());
        assert_eq!(state.queue_pos, None);
        assert!(!state.playback.playing);
        assert!(effects.contains(&Effect::Player(PlayerCommand::Stop)));
        assert_eq!(state.status, "队列已清空");
    }

    #[test]
    fn queue_confirm_jumps_to_the_selected_entry() {
        let mut state = fixture();
        state.queue = vec![4, 1, 2];
        state.queue_pos = Some(0);
        state.screen = Screen::Queue;
        state.sel_queue = 2;
        let effects = press(&mut state, Key::Enter);
        assert_eq!(state.queue_pos, Some(2));
        assert!(effects.contains(&Effect::Play {
            track: 2,
            path: PathBuf::from("/music/周杰伦/十一月的萧邦/夜曲.flac")
        }));
    }

    // ---- settings ----

    #[test]
    fn settings_enter_toggles_shuffle_cycles_repeat_and_theme() {
        let mut state = fixture();
        press(&mut state, Key::Char('6'));
        state.sel_settings = 2; // shuffle
        let effects = press(&mut state, Key::Enter);
        assert!(state.settings.shuffle);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::SaveSettings(_))));
        state.sel_settings = 3; // repeat
        press(&mut state, Key::Enter);
        assert_eq!(state.settings.repeat, Repeat::All);
        press(&mut state, Key::Enter);
        assert_eq!(state.settings.repeat, Repeat::One);
        state.sel_settings = 4; // theme
        press(&mut state, Key::Enter);
        assert_eq!(state.settings.theme, "light");
        assert_eq!(state.status, "主题：light");
        state.sel_settings = 1; // volume
        press(&mut state, Key::Enter);
        assert_eq!(state.settings.volume, 75);
        assert!(state.status.contains("音量 75%"));
    }

    #[test]
    fn settings_left_right_adjust_and_are_overridden_only_on_settings() {
        let mut state = fixture();
        press(&mut state, Key::Char('6'));
        state.sel_settings = 1;
        let effects = press(&mut state, Key::Left);
        assert_eq!(state.settings.volume, 65);
        assert!(effects
            .iter()
            .any(|effect| matches!(effect, Effect::Player(PlayerCommand::SetVolume(65)))));
        let effects = press(&mut state, Key::Right);
        assert_eq!(state.settings.volume, 70);
        assert!(effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Player(PlayerCommand::SeekAbsolute(_)))));
        state.sel_settings = 3;
        press(&mut state, Key::Left);
        assert_eq!(state.settings.repeat, Repeat::One);
        state.sel_settings = 4;
        press(&mut state, Key::Left);
        assert_eq!(state.settings.theme, "mono");
        state.sel_settings = 2;
        press(&mut state, Key::Left);
        assert!(!state.settings.shuffle);
    }

    #[test]
    fn settings_info_rows_explain_where_to_edit() {
        let mut state = fixture();
        press(&mut state, Key::Char('6'));
        state.sel_settings = 0;
        let effects = press(&mut state, Key::Enter);
        assert!(effects.is_empty());
        assert!(
            state.status.contains("config.toml"),
            "status={}",
            state.status
        );
        state.sel_settings = 5;
        press(&mut state, Key::Right);
        assert!(state.status.contains("输出设备"), "status={}", state.status);
        assert!(state.status.contains("config.toml"));
    }

    // ---- control socket actions ----

    #[test]
    fn control_play_by_one_based_index_and_by_query() {
        let mut state = fixture();
        let effects = update(
            &mut state,
            Action::ControlPlay {
                target: Some("2".into()),
            },
        );
        assert_eq!(state.queue, vec![1]);
        assert_eq!(state.queue_pos, Some(0));
        assert!(effects.contains(&Effect::Play {
            track: 1,
            path: PathBuf::from("/music/周杰伦/魔杰座/稻香.flac")
        }));
        assert!(state.last_action_error.is_none());

        let effects = update(
            &mut state,
            Action::ControlPlay {
                target: Some("夜曲".into()),
            },
        );
        assert_eq!(state.queue, vec![2]);
        assert!(effects.contains(&Effect::Play {
            track: 2,
            path: PathBuf::from("/music/周杰伦/十一月的萧邦/夜曲.flac")
        }));
    }

    #[test]
    fn control_play_rejects_out_of_range_and_unknown_tracks() {
        let mut state = fixture();
        update(
            &mut state,
            Action::ControlPlay {
                target: Some("0".into()),
            },
        );
        assert!(state
            .last_action_error
            .as_deref()
            .unwrap()
            .contains("序号超出范围"));
        update(
            &mut state,
            Action::ControlPlay {
                target: Some("99".into()),
            },
        );
        assert!(state.last_action_error.is_some());
        update(
            &mut state,
            Action::ControlPlay {
                target: Some("不存在的歌".into()),
            },
        );
        assert!(state
            .last_action_error
            .as_deref()
            .unwrap()
            .contains("没有匹配的曲目"));
        assert_eq!(state.queue_pos, None);
    }

    #[test]
    fn control_play_without_target_seeds_queue_from_library_then_resumes() {
        let mut state = fixture();
        let effects = update(&mut state, Action::ControlPlay { target: None });
        assert_eq!(state.queue, vec![0, 1, 2, 3, 4]);
        assert_eq!(state.queue_pos, Some(0));
        assert!(effects.contains(&Effect::Play {
            track: 0,
            path: PathBuf::from("/music/周杰伦/叶惠美/晴天.flac")
        }));

        state.playback.loaded = true;
        state.playback.playing = false;
        let effects = update(&mut state, Action::ControlPlay { target: None });
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Resume)]);
        assert!(state.status.contains("播放：晴天"));

        state.playback.playing = true;
        let effects = update(&mut state, Action::ControlPlay { target: None });
        assert!(effects.is_empty());
        assert!(state.status.contains("已在播放"));
    }

    #[test]
    fn control_pause_resume_toggle_report_and_guard_state() {
        let mut state = fixture();
        update(&mut state, Action::ControlPause);
        assert!(state.last_action_error.is_some());

        press(&mut state, Key::Enter);
        state.playback.loaded = true;
        state.playback.playing = false;
        let effects = update(&mut state, Action::ControlPause);
        assert!(effects.is_empty());
        assert!(state.status.contains("已是暂停"));

        state.playback.playing = true;
        let effects = update(&mut state, Action::ControlPause);
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Pause)]);
        assert_eq!(state.status, "已暂停");

        state.playback.playing = false;
        let effects = update(&mut state, Action::ControlResume);
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Resume)]);
        assert!(state.status.contains("继续播放"));

        state.playback.playing = true;
        let effects = update(&mut state, Action::ControlResume);
        assert!(effects.is_empty());

        let effects = update(&mut state, Action::ControlToggle);
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Toggle)]);
    }

    #[test]
    fn control_stop_forgets_queue_position_and_clears_lyrics() {
        let mut state = fixture();
        press(&mut state, Key::Enter);
        state.lyrics = Lyrics {
            lines: vec![crate::domain::LyricLine {
                at_ms: 0,
                text: "词".into(),
            }],
        };
        state.lyrics_track = Some(0);
        let effects = update(&mut state, Action::ControlStop);
        assert_eq!(state.queue_pos, None);
        assert!(!state.playback.playing);
        assert!(state.lyrics.lines.is_empty());
        assert_eq!(state.lyrics_track, None);
        assert_eq!(effects, vec![Effect::Player(PlayerCommand::Stop)]);
        assert_eq!(
            state.queue,
            vec![0, 1, 2, 3, 4],
            "queue itself survives stop"
        );
    }

    #[test]
    fn control_next_prev_seek_volume_shuffle_repeat_and_quit() {
        let mut state = fixture();
        update(&mut state, Action::ControlNext);
        assert!(state.last_action_error.is_some());

        state.queue = vec![0, 1, 2];
        state.queue_pos = Some(0);
        let effects = update(&mut state, Action::ControlNext);
        assert_eq!(state.queue_pos, Some(1));
        assert!(effects.contains(&Effect::Play {
            track: 1,
            path: PathBuf::from("/music/周杰伦/魔杰座/稻香.flac")
        }));
        update(&mut state, Action::ControlPrev);
        assert_eq!(state.queue_pos, Some(0));

        state.playback.position_ms = 10_000;
        state.playback.duration_ms = Some(200_000);
        let effects = update(&mut state, Action::ControlSeek { delta_secs: 5 });
        assert_eq!(
            effects,
            vec![Effect::Player(PlayerCommand::SeekAbsolute(15_000))]
        );

        update(&mut state, Action::ControlVolume { value: 101 });
        assert!(state.last_action_error.is_some());
        assert_eq!(state.settings.volume, 70);
        let effects = update(&mut state, Action::ControlVolume { value: 42 });
        assert_eq!(state.settings.volume, 42);
        assert!(effects.contains(&Effect::Player(PlayerCommand::SetVolume(42))));

        update(&mut state, Action::ControlShuffle { on: true });
        assert!(state.settings.shuffle);
        update(&mut state, Action::ControlShuffle { on: true });
        assert!(state.status.contains("已是"));
        update(
            &mut state,
            Action::ControlRepeat {
                repeat: Repeat::All,
            },
        );
        assert_eq!(state.settings.repeat, Repeat::All);

        let effects = update(&mut state, Action::Quit);
        assert!(state.quit);
        assert_eq!(effects, vec![Effect::Quit]);
    }

    #[test]
    fn player_snapshot_and_lyrics_events_only_mirror_matching_state() {
        let mut state = fixture();
        let snapshot = PlayerSnapshot {
            loaded: true,
            playing: true,
            position_ms: 1_500,
            duration_ms: Some(200_000),
            volume: 70,
            error: None,
            finished_seq: 2,
            waveform: vec![10, 20],
        };
        let effects = update(&mut state, Action::PlayerSnapshot(snapshot));
        assert!(effects.is_empty());
        assert_eq!(state.playback.position_ms, 1_500);
        assert!(state.playback.playing);

        let lyrics = Lyrics {
            lines: vec![crate::domain::LyricLine {
                at_ms: 0,
                text: "第一句".into(),
            }],
        };
        update(
            &mut state,
            Action::LyricsLoaded {
                track: 0,
                lyrics: lyrics.clone(),
            },
        );
        assert!(
            state.lyrics.lines.is_empty(),
            "lyrics for a non-current track are ignored"
        );

        press(&mut state, Key::Enter);
        update(
            &mut state,
            Action::LyricsLoaded {
                track: 0,
                lyrics: lyrics.clone(),
            },
        );
        assert_eq!(state.lyrics, lyrics);
        assert_eq!(state.lyrics_track, Some(0));
    }

    #[test]
    fn quit_key_and_ctrl_c_set_quit_and_emit_quit_effect() {
        let mut state = fixture();
        let effects = press(&mut state, Key::Char('q'));
        assert!(state.quit);
        assert_eq!(effects, vec![Effect::Quit]);

        let mut state = fixture();
        press(&mut state, Key::Char('/'));
        type_text(&mut state, "a");
        let effects = press(&mut state, Key::Ctrl('c'));
        assert!(state.quit, "Ctrl-c quits from search mode too");
        assert_eq!(effects, vec![Effect::Quit]);
    }
}
