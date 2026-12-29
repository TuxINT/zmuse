//! Semantic actions (decoupled from keys) and the side effects that `update`
//! returns instead of performing IO itself.

use super::state::Screen;
use crate::{
    domain::{Lyrics, Repeat, Track},
    player::{PlayerCommand, PlayerSnapshot},
    storage::Settings,
};
use std::{collections::BTreeSet, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    // --- list / navigation vocabulary (same meaning on every panel) ---
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    Top,
    Bottom,
    Confirm,
    Back,
    NextScreen,
    PrevScreen,
    GotoScreen(Screen),

    // --- search input mode ---
    OpenSearch,
    InputChar(char),
    InputBackspace,
    InputClear,
    InputCommit,
    InputCancel,

    // --- help overlay ---
    ToggleHelp,
    CloseHelp,
    HelpScroll(i32),

    // --- transport ---
    TogglePlay,
    NextTrack,
    PrevTrack,
    SeekRelative(i64),
    VolumeDelta(i32),
    CycleShuffle,
    CycleRepeat,

    // --- library / queue ---
    ToggleFavorite,
    AddToQueue,
    RemoveFromQueue,
    ClearQueue,

    // --- settings ---
    AdjustSetting(i32),

    // --- system / internal events ---
    Quit,
    Tick,
    PlayerSnapshot(PlayerSnapshot),
    TrackEnded,
    LyricsLoaded {
        track: usize,
        lyrics: Lyrics,
    },
    /// A library rescan finished (produced by `Effect::RescanLibrary`).
    LibraryLoaded(Vec<Track>),
    /// A key that has no binding in the current mode/screen.
    Unbound {
        key: String,
    },

    // --- control socket commands ---
    ControlPlay {
        target: Option<String>,
    },
    ControlPause,
    ControlResume,
    ControlToggle,
    ControlStop,
    ControlNext,
    ControlPrev,
    ControlVolume {
        value: u8,
    },
    ControlSeek {
        delta_secs: i64,
    },
    ControlShuffle {
        on: bool,
    },
    ControlRepeat {
        repeat: Repeat,
    },
}

impl Action {
    /// True for actions that are produced by the keymap (or the search-char
    /// rule). Tests assert that every such variant is reachable from a key.
    pub fn is_key_driven(&self) -> bool {
        match self {
            Action::MoveUp
            | Action::MoveDown
            | Action::PageUp
            | Action::PageDown
            | Action::Top
            | Action::Bottom
            | Action::Confirm
            | Action::Back
            | Action::NextScreen
            | Action::PrevScreen
            | Action::GotoScreen(_)
            | Action::OpenSearch
            | Action::InputBackspace
            | Action::InputClear
            | Action::InputCommit
            | Action::InputCancel
            | Action::ToggleHelp
            | Action::CloseHelp
            | Action::HelpScroll(_)
            | Action::TogglePlay
            | Action::NextTrack
            | Action::PrevTrack
            | Action::SeekRelative(_)
            | Action::VolumeDelta(_)
            | Action::CycleShuffle
            | Action::CycleRepeat
            | Action::ToggleFavorite
            | Action::AddToQueue
            | Action::RemoveFromQueue
            | Action::ClearQueue
            | Action::AdjustSetting(_)
            | Action::Quit => true,
            Action::InputChar(_)
            | Action::Unbound { .. }
            | Action::Tick
            | Action::PlayerSnapshot(_)
            | Action::TrackEnded
            | Action::LyricsLoaded { .. }
            | Action::LibraryLoaded(_)
            | Action::ControlPlay { .. }
            | Action::ControlPause
            | Action::ControlResume
            | Action::ControlToggle
            | Action::ControlStop
            | Action::ControlNext
            | Action::ControlPrev
            | Action::ControlVolume { .. }
            | Action::ControlSeek { .. }
            | Action::ControlShuffle { .. }
            | Action::ControlRepeat { .. } => false,
        }
    }
}

/// Side effects returned by `update`; executed by the engine, never inside the
/// pure state transition.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Start a track from its beginning.
    Play {
        track: usize,
        path: PathBuf,
    },
    Player(PlayerCommand),
    LoadLyrics {
        track: usize,
    },
    SaveSettings(Settings),
    SaveFavorites(BTreeSet<String>),
    /// Persist the first-run onboarding marker (true = finished, false = draft).
    SaveOnboarding(bool),
    /// Rescan the library after music_dir changed (engine dispatches LibraryLoaded).
    RescanLibrary,
    Quit,
}
