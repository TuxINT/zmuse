//! Global focus model.
//!
//! Every screen derives one [`FocusTarget`] from the interaction state; the
//! focus ring drawn by components is a pure function of that target, so the
//! keyboard focus and the visible ring can never drift apart. Interactive
//! surfaces are all driven by the single keymap table (no second key list).

use super::theme::Theme;
use crate::interaction::state::{AppState, Mode};
use ratatui::style::Style;

/// Where keyboard input currently lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    /// The main content panel (lists, tables, settings, now playing).
    Content,
    /// The header search input (Mode::Search).
    SearchInput,
    /// The inline text editor in Settings (Mode::Edit).
    EditField,
    /// The modal help overlay (Mode::Help).
    HelpOverlay,
    /// The full-screen first-run wizard (Mode::Onboarding).
    Onboarding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusModel {
    target: FocusTarget,
}

impl FocusModel {
    pub fn from_state(state: &AppState) -> Self {
        let target = match state.mode {
            Mode::Search => FocusTarget::SearchInput,
            Mode::Edit => FocusTarget::EditField,
            Mode::Help => FocusTarget::HelpOverlay,
            Mode::Onboarding => FocusTarget::Onboarding,
            Mode::Normal => FocusTarget::Content,
        };
        Self { target }
    }

    pub fn target(self) -> FocusTarget {
        self.target
    }

    /// Main content panel owns the focus ring.
    pub fn content_focused(self) -> bool {
        self.target == FocusTarget::Content
    }

    pub fn search_focused(self) -> bool {
        self.target == FocusTarget::SearchInput
    }

    pub fn edit_focused(self) -> bool {
        self.target == FocusTarget::EditField
    }

    pub fn overlay_focused(self) -> bool {
        self.target == FocusTarget::HelpOverlay
    }

    /// Style for a panel border based on whether the panel holds focus.
    pub fn border_style(self, focused: bool, theme: &Theme) -> Style {
        if focused {
            theme.focus_border()
        } else {
            theme.border()
        }
    }

    /// Title prefix that makes the focus ring visible even in monochrome
    /// terminals: `▸ ` on the focused panel, two spaces otherwise.
    pub fn title_prefix(self, focused: bool, theme: &Theme) -> &'static str {
        if focused {
            theme.focus_glyph()
        } else {
            " "
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interaction::state::AppState;
    use crate::storage::Settings;
    use std::collections::BTreeSet;

    #[test]
    fn every_mode_maps_to_exactly_one_focus_target() {
        let mut state = AppState::new(Vec::new(), BTreeSet::new(), Settings::default());
        for (mode, expected) in [
            (Mode::Normal, FocusTarget::Content),
            (Mode::Search, FocusTarget::SearchInput),
            (Mode::Edit, FocusTarget::EditField),
            (Mode::Help, FocusTarget::HelpOverlay),
            (Mode::Onboarding, FocusTarget::Onboarding),
        ] {
            state.mode = mode;
            let focus = FocusModel::from_state(&state);
            assert_eq!(focus.target(), expected, "mode {mode:?}");
            // Exactly one focusable surface owns the ring.
            let owned = [
                focus.content_focused(),
                focus.search_focused(),
                focus.edit_focused(),
                focus.overlay_focused(),
                focus.target() == FocusTarget::Onboarding,
            ]
            .into_iter()
            .filter(|x| *x)
            .count();
            assert_eq!(owned, 1, "mode {mode:?} must focus exactly one surface");
        }
    }

    #[test]
    fn focus_ring_differs_from_unfocused_border_in_every_palette() {
        let focus = FocusModel {
            target: FocusTarget::Content,
        };
        for palette in [
            super::super::theme::Palette::Dark,
            super::super::theme::Palette::Light,
            super::super::theme::Palette::Contrast,
        ] {
            let theme = Theme::with_capability(palette, super::super::theme::Capability::TrueColor);
            assert_ne!(
                focus.border_style(true, &theme),
                focus.border_style(false, &theme)
            );
            assert_ne!(
                focus.title_prefix(true, &theme),
                focus.title_prefix(false, &theme)
            );
        }
    }
}
