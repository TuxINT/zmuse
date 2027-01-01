//! Top navigation tab strip. Replaces the old vertical sidebar: the active
//! panel is an accent-filled pill, inactive tabs stay one click of a number
//! key away. Wide terminals show the full strip (with the `曲库` section
//! label); compact terminals show only the active tab so the header stays
//! readable.

use crate::interaction::state::{AppState, Screen};
use crate::ui::theme::Theme;
use ratatui::text::Span;

pub fn tab_icon(screen: Screen) -> &'static str {
    match screen {
        Screen::Songs => "♪",
        Screen::Albums | Screen::AlbumTracks => "▦",
        Screen::Artists | Screen::ArtistTracks => "◉",
        Screen::Favorites => "♥",
        Screen::Queue => "≡",
        Screen::Settings => "✦",
        Screen::NowPlaying => "▶",
    }
}

/// Spans for the navigation tab strip. `wide` = show all seven tabs plus the
/// `曲库` label; compact = only the active tab.
pub fn tab_spans(state: &AppState, theme: &Theme, wide: bool) -> Vec<Span<'static>> {
    let mut spans = Vec::with_capacity(if wide { 22 } else { 1 });
    if wide {
        spans.push(Span::styled("曲库 ".to_string(), theme.subtle()));
    }
    let active = state.screen.tab_index();
    for (index, screen) in Screen::TABS.iter().enumerate() {
        if !wide && index != active {
            continue;
        }
        let label = format!("{} {} {}", index + 1, tab_icon(*screen), screen.title());
        if index == active {
            spans.push(Span::styled(format!(" {label} "), theme.badge()));
        } else {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(format!("{}", index + 1), theme.subtle()));
            spans.push(Span::styled(
                format!(" {}", tab_icon(*screen)),
                theme.accent(),
            ));
            spans.push(Span::styled(format!(" {} ", screen.title()), theme.muted()));
        }
    }
    spans
}
