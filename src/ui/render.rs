//! Top-level frame composition for zmuse's TUI.
//!
//! Structure: `layout::shell` declares the responsive regions (1-row header
//! with brand + navigation tabs, full-width body, 3-row footer); components
//! render each region; the
//! active view declares its own inner structure with layout primitives. No
//! literal colours, coordinates or scrolling logic live here — everything is
//! driven by `theme.rs`, `layout.rs`, `focus.rs` and `views/`.

use super::{
    components::{deck, now_pane, status_bar},
    focus::FocusModel,
    layout,
    theme::{Palette, Theme, NOW_PANE_MIN_WIDTH, NOW_PANE_WIDTH},
    views,
};
use crate::interaction::{
    keymap,
    state::{AppState, Mode, Screen},
};
use ratatui::{widgets::Block, Frame};

/// Re-exported scroll primitives (cursor-anchored viewport model).
pub use super::scroll::{window, window_with_scrolloff, SCROLLOFF};

/// Enter the renderer with the environment-detected colour capability.
pub fn render(frame: &mut Frame, state: &AppState, palette: Palette) {
    let theme = Theme::new(palette);
    render_with_theme(frame, state, &theme);
}

/// Render with an explicit theme (used by snapshots/tests for all palettes
/// and colour capabilities).
pub fn render_with_theme(frame: &mut Frame, state: &AppState, theme: &Theme) {
    let area = frame.area();
    frame.render_widget(Block::default().style(theme.background()), area);

    // First-run wizard owns the whole screen (Miyu OOBE style: no app
    // header/footer bars; progress on top, hints at the bottom).
    if state.onboarding.is_some() {
        super::onboarding::render_onboarding(frame, area, state, theme);
        return;
    }

    let focus = FocusModel::from_state(state);
    let shell = layout::shell(area);
    status_bar::render_header(frame, shell.header, state, theme);

    // Wide library pages show the persistent now-playing side pane; the
    // dedicated detail page shows its own full transport hierarchy. In both
    // cases the 2-row mini deck is absorbed by the body so every page has
    // exactly one progress bar and the content gets the extra rows.
    let wide_pane = state.mode != Mode::Help
        && state.screen != Screen::NowPlaying
        && shell.body.width >= NOW_PANE_MIN_WIDTH;
    let absorb_deck = wide_pane || (state.screen == Screen::NowPlaying && state.mode != Mode::Help);
    let body = if absorb_deck {
        layout::merge_v(shell.deck, shell.body)
    } else {
        deck::render_deck(frame, shell.deck, state, theme);
        shell.body
    };

    if state.mode == Mode::Help {
        // Modal help owns the whole body area.
        super::help::render_help(frame, shell.body, state, theme);
    } else if wide_pane {
        // Wide library pages keep a persistent now-playing/lyrics pane on the
        // right (Folia-like focus) so playback context is always visible.
        let [main, gutter, side] = layout::hstack(
            body,
            [
                ratatui::layout::Constraint::Min(0),
                ratatui::layout::Constraint::Length(1),
                ratatui::layout::Constraint::Length(NOW_PANE_WIDTH),
            ],
        );
        frame.render_widget(
            ratatui::widgets::Block::default().style(theme.background()),
            gutter,
        );
        views::render_screen(frame, main, state, theme, focus);
        now_pane::render_now_pane(frame, side, state, theme);
    } else {
        views::render_screen(frame, body, state, theme, focus);
    }

    // Hints come exclusively from the single keymap table.
    let hints = keymap::hints(
        state.mode,
        state.screen,
        shell.footer.width.saturating_sub(1) as usize,
    );
    status_bar::render_footer(frame, shell.footer, theme, &hints);
}

/// Small helper used by tests / tools to show a track's identity line.
pub fn track_line(track: &crate::domain::Track) -> String {
    format!(
        "{} — {} · {} · {}",
        track.title,
        track.artist_display(),
        track.album_display(),
        track.quality_label()
    )
}
