//! Page views: each view only declares structure with layout primitives and
//! composes shared components. No view contains literal colours or its own
//! scroll/selection implementation.

pub mod collections;
pub mod now_playing;
pub mod queue;
pub mod settings;
pub mod tracks;

use crate::interaction::state::{AppState, Screen};
use crate::ui::focus::FocusModel;
use crate::ui::theme::Theme;
use ratatui::{layout::Rect, Frame};

pub fn render_screen(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    focus: FocusModel,
) {
    match state.screen {
        Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites => {
            tracks::render(frame, area, state, theme, focus)
        }
        Screen::Albums | Screen::Artists => collections::render(frame, area, state, theme, focus),
        Screen::Queue => queue::render(frame, area, state, theme, focus),
        Screen::Settings => settings::render(frame, area, state, theme, focus),
        Screen::NowPlaying => now_playing::render(frame, area, state, theme, focus),
    }
}
