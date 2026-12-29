//! Runtime glue: feeds events through `update`, executes the returned effects,
//! and answers control commands. No state transitions live here.

use crate::{
    control::{self, ControlCommand},
    interaction::{
        action::{Action, Effect},
        keymap,
        state::AppState,
        update::update,
        Key,
    },
    library,
    player::{Player, PlayerCommand, PlayerSnapshot},
    storage,
};
use std::{path::PathBuf, sync::mpsc::Sender};

/// Events the main loop consumes (terminal keys, control socket requests).
pub enum LoopEvent {
    Key(Key),
    Resize,
    Control {
        cmd: ControlCommand,
        reply: Sender<String>,
    },
}

pub struct Runtime {
    pub player: Player,
    pub config_dir: PathBuf,
}

/// Run one action through the pure `update`, then execute its effects.
/// Synchronous follow-ups (lyrics loading) are fed back through `update`.
pub fn dispatch(state: &mut AppState, runtime: &Runtime, action: Action) -> bool {
    let mut pending = vec![action];
    let mut changed = false;
    while let Some(action) = pending.pop() {
        let effects = update(state, action);
        changed = true;
        for effect in effects {
            match effect {
                Effect::Play { path, .. } => {
                    runtime
                        .player
                        .send(PlayerCommand::Play { path, start_ms: 0 });
                }
                Effect::Player(command) => runtime.player.send(command),
                Effect::LoadLyrics { track } => {
                    if let Some(track_ref) = state.tracks.get(track).cloned() {
                        let lyrics = library::load_lyrics(&track_ref);
                        pending.push(Action::LyricsLoaded { track, lyrics });
                    }
                }
                Effect::SaveSettings(settings) => {
                    if let Err(error) = storage::save_settings_to(&runtime.config_dir, &settings) {
                        state.set_status(format!("保存设置失败：{error}"));
                    }
                }
                Effect::SaveFavorites(favorites) => {
                    if let Err(error) = storage::save_favorites_to(&runtime.config_dir, &favorites)
                    {
                        state.set_status(format!("保存收藏失败：{error}"));
                    }
                }
                Effect::SaveOnboarding(completed) => {
                    if let Err(error) = storage::save_onboarding(&runtime.config_dir, completed) {
                        state.set_status(format!("保存首次配置状态失败：{error}"));
                    }
                }
                Effect::RescanLibrary => {
                    let dir = state.settings.music_dir.clone();
                    match library::scan(&dir) {
                        Ok(tracks) => pending.push(Action::LibraryLoaded(tracks)),
                        Err(error) => state.set_status(format!("重新扫描曲库失败：{error}")),
                    }
                }
                Effect::Quit => {
                    runtime.player.send(PlayerCommand::Quit);
                }
            }
        }
    }
    changed
}

/// Handle one loop event; returns true when the screen may need a redraw.
pub fn process_event(state: &mut AppState, runtime: &Runtime, event: LoopEvent) -> bool {
    match event {
        LoopEvent::Key(key) => {
            let action = keymap::resolve(state.mode, state.screen, key);
            dispatch(state, runtime, action);
            true
        }
        LoopEvent::Resize => true,
        LoopEvent::Control { cmd, reply } => {
            let response = handle_control(state, runtime, &cmd);
            let _ = reply.send(response);
            true
        }
    }
}

/// Control commands: read-only ones answer straight from state; mutating ones
/// go through the same `update` as keyboard actions, then report `ok/error`.
pub fn handle_control(state: &mut AppState, runtime: &Runtime, cmd: &ControlCommand) -> String {
    match control::action_for(cmd) {
        None => control::reply_read_only(cmd, state),
        Some(action) => {
            dispatch(state, runtime, action);
            control::reply_after_action(cmd, state)
        }
    }
}

/// Poll the player: mirror its snapshot into state and turn the end-of-track
/// counter into a `TrackEnded` action. Returns true when a redraw is useful.
pub fn poll_player(state: &mut AppState, runtime: &Runtime, last_finished: &mut u64) -> bool {
    let snapshot: PlayerSnapshot = runtime.player.snapshot();
    if snapshot.finished_seq != *last_finished {
        *last_finished = snapshot.finished_seq;
        dispatch(state, runtime, Action::PlayerSnapshot(snapshot));
        dispatch(state, runtime, Action::TrackEnded);
        return true;
    }
    let was_playing = state.playback.playing;
    let before = (
        state.playback.playing,
        state.playback.position_ms,
        state.playback.loaded,
        state.playback.error.clone(),
    );
    dispatch(state, runtime, Action::PlayerSnapshot(snapshot));
    let after = (
        state.playback.playing,
        state.playback.position_ms,
        state.playback.loaded,
        state.playback.error.clone(),
    );
    if was_playing && !after.0 {
        // Playback stopped or the track ended: release decode/ALSA buffers.
        crate::alloc::trim_heap();
    }
    before != after || state.playback.playing
}
