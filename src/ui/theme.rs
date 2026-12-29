//! Design tokens for the whole TUI: the single source of truth for colours,
//! contrast levels, spacing and layout metrics.
//!
//! * Semantic colours live in [`Tokens`] for the Dark and Light palettes.
//! * [`Capability`] degrades TrueColor → 256 colours → 16 colours → Mono.
//! * `render.rs` / `help.rs` never write literal colour values; they only call
//!   the semantic methods on [`Theme`].
//!
//! Contrast rule (checked in tests): body text ≥ 4.5:1, muted text ≥ 4.5:1,
//! borders ≥ 3:1, selected foreground on highlight ≥ 4.5:1.

use ratatui::style::{Color, Modifier, Style};

/// Layout / spacing tokens (kept here so every surface uses the same numbers).
pub const SIDEBAR_WIDTH: u16 = 20;
/// Below this terminal width the sidebar collapses and the main panel takes
/// the full width (information is never dropped, only the nav column hides).
pub const SIDEBAR_MIN_WIDTH: u16 = 100;
/// Spacing scale: 0 / 1 / 2 / 3 cells.
pub const SPACE_0: usize = 0;
pub const SPACE_1: usize = 1;
pub const SPACE_2: usize = 2;
pub const SPACE_3: usize = 3;

/// First-run stage metrics (same proportions as Miyu's OOBE: a centred
/// content column, a decorative figure column on wide terminals that drops
/// away when the window is narrow, progress on top, hints at the bottom).
pub const OOBE_CONTENT_WIDTH: u16 = 60;
pub const OOBE_MARGIN: u16 = 6;
pub const OOBE_GAP: u16 = 4;
pub const OOBE_MAX_HEIGHT: u16 = 24;
/// Below this width the figure column is hidden and only the content stays.
pub const OOBE_FIGURE_MIN_WIDTH: u16 = 96;

/// UI marks (borders, pointers, step dots). Borrowed from Miyu's default theme
/// marks so the onboarding uses the same visual vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    pub pointer: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub now: &'static str,
    pub ok: &'static str,
    pub fail: &'static str,
    pub rule: &'static str,
    pub next: &'static str,
    pub sep: &'static str,
    pub caret: &'static str,
    pub bar_full: &'static str,
    pub bar_empty: &'static str,
    pub stars: [&'static str; 5],
}

pub const MARKS: Marks = Marks {
    pointer: "❯ ",
    on: "●",
    off: "○",
    now: "◉",
    ok: "✓",
    fail: "✗",
    rule: "─",
    next: "→",
    sep: " · ",
    caret: "▏",
    bar_full: "▰",
    bar_empty: "▱",
    stars: ["·", "✦", "✧", "·", "*"],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    Dark,
    Light,
    Mono,
}

/// Colour capability chain for the terminal we are drawing to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    TrueColor,
    Ansi256,
    Ansi16,
    Mono,
}

impl Capability {
    /// Detect from the environment: NO_COLOR → Mono; TERM=dumb → Mono;
    /// COLORTERM truecolor/24bit → TrueColor; TERM *256color* → Ansi256;
    /// otherwise Ansi16.
    pub fn detect() -> Self {
        let no_color = std::env::var_os("NO_COLOR")
            .map(|value| !value.is_empty())
            .unwrap_or(false);
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        Self::detect_with(no_color, &colorterm, &term)
    }

    pub fn detect_with(no_color: bool, colorterm: &str, term: &str) -> Self {
        if no_color || term.eq_ignore_ascii_case("dumb") {
            return Self::Mono;
        }
        let colorterm = colorterm.to_ascii_lowercase();
        if colorterm.contains("truecolor") || colorterm.contains("24bit") {
            return Self::TrueColor;
        }
        if term.to_ascii_lowercase().contains("256color") {
            return Self::Ansi256;
        }
        Self::Ansi16
    }
}

/// Semantic colour set for one palette (truecolor RGB values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokens {
    pub bg: (u8, u8, u8),
    pub panel: (u8, u8, u8),
    pub panel_alt: (u8, u8, u8),
    pub border: (u8, u8, u8),
    pub text: (u8, u8, u8),
    pub strong: (u8, u8, u8),
    pub muted: (u8, u8, u8),
    pub subtle: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub highlight_bg: (u8, u8, u8),
    pub selected_fg: (u8, u8, u8),
    pub playing: (u8, u8, u8),
    pub heart: (u8, u8, u8),
    pub warn: (u8, u8, u8),
    pub error: (u8, u8, u8),
    pub chip_bg: (u8, u8, u8),
    pub progress_rest: (u8, u8, u8),
    pub badge_bg: (u8, u8, u8),
    pub badge_fg: (u8, u8, u8),
    /// Focused list row background (Miyu `row_bg`).
    pub row_focus_bg: (u8, u8, u8),
    /// Ground colour of an unfocused/grounded field (Miyu `row_dim_bg`).
    pub row_dim_bg: (u8, u8, u8),
    pub shade: (u8, u8, u8),
}

pub const DARK_TOKENS: Tokens = Tokens {
    bg: (11, 13, 18),
    panel: (17, 20, 28),
    panel_alt: (23, 27, 38),
    border: (96, 106, 128),
    text: (230, 234, 242),
    strong: (255, 255, 255),
    muted: (160, 170, 190),
    subtle: (135, 146, 168),
    accent: (182, 156, 255),
    highlight_bg: (37, 43, 59),
    selected_fg: (255, 255, 255),
    playing: (94, 234, 212),
    heart: (244, 114, 182),
    warn: (251, 191, 36),
    error: (248, 113, 113),
    chip_bg: (30, 36, 52),
    progress_rest: (69, 79, 99),
    badge_bg: (182, 156, 255),
    badge_fg: (11, 13, 18),
    row_focus_bg: (37, 43, 59),
    row_dim_bg: (23, 27, 38),
    shade: (23, 27, 38),
};

pub const LIGHT_TOKENS: Tokens = Tokens {
    bg: (247, 248, 252),
    panel: (255, 255, 255),
    panel_alt: (238, 241, 248),
    border: (124, 139, 160),
    text: (30, 41, 59),
    strong: (15, 23, 42),
    muted: (71, 85, 105),
    subtle: (82, 96, 115),
    accent: (79, 70, 205),
    highlight_bg: (224, 231, 255),
    selected_fg: (15, 23, 42),
    playing: (15, 118, 110),
    heart: (219, 39, 119),
    warn: (146, 64, 14),
    error: (185, 28, 28),
    chip_bg: (232, 236, 246),
    progress_rest: (203, 213, 225),
    badge_bg: (79, 70, 205),
    badge_fg: (255, 255, 255),
    row_focus_bg: (224, 231, 255),
    row_dim_bg: (238, 241, 248),
    shade: (238, 241, 248),
};

/// Miyu OOBE palette (Tokyo Night): used only by the first-run welcome
/// wizard so the main player palette and its exact token tests stay stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OobeTokens {
    pub bg: (u8, u8, u8),
    pub panel: (u8, u8, u8),
    pub panel_alt: (u8, u8, u8),
    pub border: (u8, u8, u8),
    pub text: (u8, u8, u8),
    pub strong: (u8, u8, u8),
    pub muted: (u8, u8, u8),
    pub faint: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub row_focus_bg: (u8, u8, u8),
    pub row_dim_bg: (u8, u8, u8),
    pub chip_bg: (u8, u8, u8),
    pub error: (u8, u8, u8),
    pub progress_played: (u8, u8, u8),
    pub progress_rest: (u8, u8, u8),
}

/// Miyu Tokyo Night tokens: bg #1a1b26, panel #24283b, text #c0caf5,
/// dim #828bb8, accent #7aa2f7, picked #bb9af7, error #f7768e, good #9ece6a.
pub const OOBE_DARK: OobeTokens = OobeTokens {
    bg: (26, 27, 38),
    panel: (36, 40, 59),
    panel_alt: (41, 46, 66),
    border: (110, 120, 160),
    text: (192, 202, 245),
    strong: (255, 255, 255),
    muted: (160, 170, 210),
    faint: (150, 160, 200),
    accent: (122, 162, 247),
    row_focus_bg: (48, 66, 124),
    row_dim_bg: (34, 37, 56),
    chip_bg: (58, 52, 80),
    error: (247, 118, 142),
    progress_played: (158, 206, 106),
    progress_rest: (59, 66, 97),
};

pub const OOBE_LIGHT: OobeTokens = OobeTokens {
    bg: (247, 248, 252),
    panel: (255, 255, 255),
    panel_alt: (238, 241, 248),
    border: (124, 139, 160),
    text: (30, 41, 59),
    strong: (15, 23, 42),
    muted: (71, 85, 105),
    faint: (82, 96, 115),
    accent: (79, 70, 205),
    row_focus_bg: (224, 231, 255),
    row_dim_bg: (238, 241, 248),
    chip_bg: (232, 236, 246),
    error: (185, 28, 28),
    progress_played: (15, 118, 110),
    progress_rest: (203, 213, 225),
};

impl Palette {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "mono" => Self::Mono,
            _ => Self::Dark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Mono => "mono",
        }
    }

    pub fn is_mono(self) -> bool {
        matches!(self, Self::Mono)
    }

    // Legacy style helpers kept for compatibility; new rendering goes through
    // `Theme` so capability fallback and background tokens are applied.
    pub fn fg(self) -> Style {
        self.legacy_theme().text()
    }

    pub fn song_title(self) -> Style {
        self.legacy_theme().strong()
    }

    pub fn dim(self) -> Style {
        self.legacy_theme().muted()
    }

    pub fn title(self) -> Style {
        self.legacy_theme().accent_bold()
    }

    pub fn accent_style(self) -> Style {
        self.legacy_theme().accent_bold()
    }

    pub fn border(self) -> Style {
        self.legacy_theme().border()
    }

    /// Reverse-video focus fallback (kept for the legacy palette API).
    pub fn highlight(self) -> Style {
        if self.is_mono() {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default().add_modifier(Modifier::REVERSED)
        }
    }

    pub fn error(self) -> Style {
        self.legacy_theme().error()
    }

    pub fn warn(self) -> Style {
        self.legacy_theme().warn()
    }

    pub fn playing(self) -> Style {
        self.legacy_theme().playing()
    }

    pub fn mode_badge(self) -> Style {
        self.legacy_theme().badge()
    }

    pub fn progress_played(self) -> Style {
        self.legacy_theme().progress_played()
    }

    pub fn progress_rest(self) -> Style {
        self.legacy_theme().progress_rest()
    }

    pub fn lyric_current(self) -> Style {
        self.legacy_theme().lyric_current()
    }

    pub fn lyric_normal(self) -> Style {
        self.legacy_theme().lyric_normal()
    }

    fn legacy_theme(self) -> Theme {
        let capability = if self.is_mono() {
            Capability::Mono
        } else {
            Capability::TrueColor
        };
        Theme::with_capability(self, capability)
    }
}

/// A palette resolved for one colour capability. This is what the renderer
/// consumes; every colour goes through a semantic token method below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    palette: Palette,
    capability: Capability,
}

impl Theme {
    pub fn new(palette: Palette) -> Self {
        let capability = if palette.is_mono() {
            Capability::Mono
        } else {
            Capability::detect()
        };
        Self {
            palette,
            capability,
        }
    }

    pub fn with_capability(palette: Palette, capability: Capability) -> Self {
        let capability = if palette.is_mono() {
            Capability::Mono
        } else {
            capability
        };
        Self {
            palette,
            capability,
        }
    }

    pub fn palette(&self) -> Palette {
        self.palette
    }

    pub fn capability(&self) -> Capability {
        self.capability
    }

    pub fn tokens(&self) -> &'static Tokens {
        match self.palette {
            Palette::Light => &LIGHT_TOKENS,
            _ => &DARK_TOKENS,
        }
    }

    pub(crate) fn is_mono(&self) -> bool {
        self.capability == Capability::Mono || self.palette.is_mono()
    }

    pub(crate) fn fg_color(&self, rgb: (u8, u8, u8), ansi_dark: Color, ansi_light: Color) -> Color {
        match self.capability {
            Capability::TrueColor => Color::Rgb(rgb.0, rgb.1, rgb.2),
            Capability::Ansi256 => ansi256(rgb),
            Capability::Ansi16 | Capability::Mono => {
                if self.palette == Palette::Light {
                    ansi_light
                } else {
                    ansi_dark
                }
            }
        }
    }

    fn fg(&self, dark: Rgb16, light: Rgb16, mono: Modifier) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(mono);
        }
        let rgb = if self.palette == Palette::Light {
            light.0
        } else {
            dark.0
        };
        Style::default()
            .fg(self.fg_color(rgb, dark.1, light.1))
            .add_modifier(mono)
    }

    fn bg(&self, dark: Rgb16, light: Rgb16) -> Style {
        if self.is_mono() {
            return Style::default();
        }
        let rgb = if self.palette == Palette::Light {
            light.0
        } else {
            dark.0
        };
        Style::default().bg(self.fg_color(rgb, dark.1, light.1))
    }

    fn combine(a: Style, b: Style) -> Style {
        let mut out = a;
        if let Some(fg) = b.fg {
            out.fg = Some(fg);
        }
        if let Some(bg) = b.bg {
            out.bg = Some(bg);
        }
        out.add_modifier |= b.add_modifier;
        out
    }

    // ---- semantic surface / text / state tokens ----

    pub fn background(&self) -> Style {
        self.bg(
            Rgb16(DARK_TOKENS.bg, Color::Reset),
            Rgb16(LIGHT_TOKENS.bg, Color::Reset),
        )
    }

    pub fn panel(&self) -> Style {
        self.bg(
            Rgb16(DARK_TOKENS.panel, Color::Reset),
            Rgb16(LIGHT_TOKENS.panel, Color::Reset),
        )
    }

    pub fn panel_alt(&self) -> Style {
        self.bg(
            Rgb16(DARK_TOKENS.panel_alt, Color::Reset),
            Rgb16(LIGHT_TOKENS.panel_alt, Color::Reset),
        )
    }

    pub fn border(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.border, Color::DarkGray),
            Rgb16(LIGHT_TOKENS.border, Color::Gray),
            Modifier::empty(),
        )
    }

    pub fn text(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.text, Color::White),
            Rgb16(LIGHT_TOKENS.text, Color::Black),
            Modifier::empty(),
        )
    }

    pub fn strong(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.strong, Color::White),
            Rgb16(LIGHT_TOKENS.strong, Color::Black),
            Modifier::BOLD,
        )
    }

    pub fn song_title(&self) -> Style {
        self.strong()
    }

    pub fn muted(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.muted, Color::Gray),
            Rgb16(LIGHT_TOKENS.muted, Color::DarkGray),
            Modifier::empty(),
        )
    }

    pub fn subtle(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.subtle, Color::DarkGray),
            Rgb16(LIGHT_TOKENS.subtle, Color::DarkGray),
            Modifier::DIM,
        )
    }

    pub fn accent(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.accent, Color::Magenta),
            Rgb16(LIGHT_TOKENS.accent, Color::Blue),
            Modifier::empty(),
        )
    }

    pub fn accent_bold(&self) -> Style {
        self.accent().add_modifier(Modifier::BOLD)
    }

    pub fn title(&self) -> Style {
        self.accent_bold()
    }

    pub fn selected(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        }
        let (fg_rgb, fg_dark, fg_light) = if self.palette == Palette::Light {
            (LIGHT_TOKENS.selected_fg, Color::White, Color::Black)
        } else {
            (DARK_TOKENS.selected_fg, Color::Black, Color::Black)
        };
        let (bg_rgb, bg_dark, bg_light) = if self.palette == Palette::Light {
            (LIGHT_TOKENS.highlight_bg, Color::Blue, Color::Blue)
        } else {
            (DARK_TOKENS.highlight_bg, Color::Blue, Color::Blue)
        };
        let fg = self.fg_color(fg_rgb, fg_dark, fg_light);
        let bg = self.fg_color(bg_rgb, bg_dark, bg_light);
        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)
    }

    pub fn selected_marker(&self) -> Style {
        self.accent_bold()
    }

    pub fn playing(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.playing, Color::Green),
            Rgb16(LIGHT_TOKENS.playing, Color::Green),
            Modifier::BOLD,
        )
    }

    pub fn heart(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.heart, Color::Magenta),
            Rgb16(LIGHT_TOKENS.heart, Color::Magenta),
            Modifier::empty(),
        )
    }

    pub fn warn(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.warn, Color::Yellow),
            Rgb16(LIGHT_TOKENS.warn, Color::Yellow),
            Modifier::empty(),
        )
    }

    pub fn error(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.error, Color::Red),
            Rgb16(LIGHT_TOKENS.error, Color::Red),
            Modifier::BOLD,
        )
    }

    pub fn chip(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::BOLD);
        }
        let bg = self.bg(
            Rgb16(DARK_TOKENS.chip_bg, Color::Reset),
            Rgb16(LIGHT_TOKENS.chip_bg, Color::Reset),
        );
        let fg = self.fg(
            Rgb16(DARK_TOKENS.accent, Color::Magenta),
            Rgb16(LIGHT_TOKENS.accent, Color::Blue),
            Modifier::empty(),
        );
        Self::combine(bg, fg)
    }

    pub fn badge(&self) -> Style {
        if self.is_mono() {
            return Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        }
        let bg = self.bg(
            Rgb16(DARK_TOKENS.badge_bg, Color::Magenta),
            Rgb16(LIGHT_TOKENS.badge_bg, Color::Blue),
        );
        let fg = self.fg(
            Rgb16(DARK_TOKENS.badge_fg, Color::Black),
            Rgb16(LIGHT_TOKENS.badge_fg, Color::White),
            Modifier::BOLD,
        );
        Self::combine(bg, fg)
    }

    pub fn progress_played(&self) -> Style {
        self.accent_bold()
    }

    pub fn progress_rest(&self) -> Style {
        self.fg(
            Rgb16(DARK_TOKENS.progress_rest, Color::DarkGray),
            Rgb16(LIGHT_TOKENS.progress_rest, Color::Gray),
            Modifier::DIM,
        )
    }

    pub fn lyric_current(&self) -> Style {
        self.accent_bold()
    }

    pub fn lyric_normal(&self) -> Style {
        self.muted()
    }

    // ---- Miyu-style OOBE / list row tokens ----

    pub fn faint(&self) -> Style {
        self.subtle()
    }

    /// Focused list row: full-width row background (TrueColor/256) or
    /// reverse+bold in 16-colour/Mono terminals (Miyu's `row_focus`).
    pub fn row_focus(&self) -> Style {
        if self.is_mono() || self.capability == Capability::Ansi16 {
            return Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        }
        let rgb = if self.palette == Palette::Light {
            LIGHT_TOKENS.row_focus_bg
        } else {
            DARK_TOKENS.row_focus_bg
        };
        Style::default().bg(self.fg_color(rgb, Color::Blue, Color::Blue))
    }

    /// Ground fill for text fields / boxes (Miyu `panel()` / `row_dim()`).
    pub fn ground(&self, focused: bool) -> Style {
        if self.is_mono() || self.capability == Capability::Ansi16 {
            return if focused {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
        }
        let rgb = if focused {
            if self.palette == Palette::Light {
                LIGHT_TOKENS.row_dim_bg
            } else {
                DARK_TOKENS.row_dim_bg
            }
        } else if self.palette == Palette::Light {
            LIGHT_TOKENS.panel_alt
        } else {
            DARK_TOKENS.panel_alt
        };
        Style::default().bg(self.fg_color(rgb, Color::DarkGray, Color::Gray))
    }

    pub fn shade(&self) -> Style {
        if self.is_mono() || self.capability == Capability::Ansi16 {
            return Style::default().add_modifier(Modifier::REVERSED);
        }
        let rgb = if self.palette == Palette::Light {
            LIGHT_TOKENS.shade
        } else {
            DARK_TOKENS.shade
        };
        Style::default().bg(self.fg_color(rgb, Color::DarkGray, Color::Gray))
    }

    pub fn pointer(&self) -> Style {
        self.accent_bold()
    }

    pub fn step_done(&self) -> Style {
        self.muted()
    }

    pub fn step_now(&self) -> Style {
        self.accent_bold()
    }

    pub fn step_todo(&self) -> Style {
        self.faint()
    }

    /// Miyu-style first-run wizard style set, derived from the same
    /// capability chain (TrueColor → 256 → 16 → Mono).
    pub fn oobe(&self) -> Oobe<'_> {
        Oobe { theme: self }
    }
}

/// Style facade for the onboarding wizard, using the Miyu/Tokyo Night tokens
/// (`OOBE_DARK` / `OOBE_LIGHT`) with the same capability degradation as
/// `Theme`. Every method returns a no-colour style under Mono.
pub struct Oobe<'a> {
    theme: &'a Theme,
}

impl Oobe<'_> {
    fn tokens(&self) -> &'static OobeTokens {
        if self.theme.palette() == Palette::Light {
            &OOBE_LIGHT
        } else {
            &OOBE_DARK
        }
    }

    fn fg_rgb(&self, rgb: (u8, u8, u8), dark: Color, light: Color) -> Style {
        if self.theme.is_mono() || self.theme.capability() == Capability::Ansi16 {
            if self.theme.capability() == Capability::Ansi16 {
                let name = if self.theme.palette() == Palette::Light {
                    light
                } else {
                    dark
                };
                return Style::default().fg(name);
            }
            return Style::default();
        }
        Style::default().fg(self.theme.fg_color(rgb, dark, light))
    }

    fn bg_rgb(&self, rgb: (u8, u8, u8), dark: Color, light: Color) -> Style {
        if self.theme.is_mono() {
            return Style::default();
        }
        Style::default().bg(self.theme.fg_color(rgb, dark, light))
    }

    pub fn background(&self) -> Style {
        self.bg_rgb(self.tokens().bg, Color::Black, Color::White)
    }

    pub fn panel(&self) -> Style {
        self.bg_rgb(self.tokens().panel, Color::Black, Color::White)
    }

    pub fn border(&self) -> Style {
        self.fg_rgb(self.tokens().border, Color::DarkGray, Color::DarkGray)
    }

    pub fn title(&self) -> Style {
        self.accent_bold()
    }

    pub fn strong(&self) -> Style {
        self.fg_rgb(self.tokens().strong, Color::White, Color::Black)
            .add_modifier(Modifier::BOLD)
    }

    pub fn text(&self) -> Style {
        self.fg_rgb(self.tokens().text, Color::White, Color::Black)
    }

    pub fn muted(&self) -> Style {
        self.fg_rgb(self.tokens().muted, Color::Gray, Color::DarkGray)
    }

    pub fn faint(&self) -> Style {
        self.fg_rgb(self.tokens().faint, Color::DarkGray, Color::Gray)
    }

    pub fn accent(&self) -> Style {
        self.fg_rgb(self.tokens().accent, Color::Blue, Color::Blue)
    }

    pub fn accent_bold(&self) -> Style {
        self.accent().add_modifier(Modifier::BOLD)
    }

    pub fn pointer(&self) -> Style {
        self.accent_bold()
    }

    pub fn error(&self) -> Style {
        self.fg_rgb(self.tokens().error, Color::Red, Color::Red)
            .add_modifier(Modifier::BOLD)
    }

    pub fn chip(&self) -> Style {
        if self.theme.is_mono() || self.theme.capability() == Capability::Ansi16 {
            return Style::default().add_modifier(Modifier::REVERSED);
        }
        let t = self.tokens();
        Style::default()
            .bg(self.theme.fg_color(t.chip_bg, Color::Blue, Color::Blue))
            .fg(self.theme.fg_color(t.accent, Color::White, Color::Blue))
    }

    pub fn progress_played(&self) -> Style {
        self.fg_rgb(self.tokens().progress_played, Color::Green, Color::Green)
            .add_modifier(Modifier::BOLD)
    }

    pub fn row_focus(&self) -> Style {
        if self.theme.is_mono() || self.theme.capability() == Capability::Ansi16 {
            return Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD);
        }
        Style::default().bg(self.theme.fg_color(
            self.tokens().row_focus_bg,
            Color::Blue,
            Color::Blue,
        ))
    }

    pub fn ground(&self, focused: bool) -> Style {
        if self.theme.is_mono() || self.theme.capability() == Capability::Ansi16 {
            return if focused {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
        }
        let t = self.tokens();
        let rgb = if focused { t.row_dim_bg } else { t.panel_alt };
        Style::default().bg(self.theme.fg_color(rgb, Color::DarkGray, Color::Gray))
    }

    pub fn step_done(&self) -> Style {
        self.muted()
    }

    pub fn step_now(&self) -> Style {
        self.accent_bold()
    }

    pub fn step_todo(&self) -> Style {
        self.faint()
    }
}

#[derive(Clone, Copy)]
struct Rgb16((u8, u8, u8), Color);

/// Convert truecolor RGB to the nearest xterm 256-colour index (6×6×6 cube or
/// the 24-step gray ramp).
pub fn ansi256(rgb: (u8, u8, u8)) -> Color {
    let (r, g, b) = (rgb.0 as i32, rgb.1 as i32, rgb.2 as i32);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 10 {
        if r < 8 {
            return Color::Indexed(16);
        }
        if r > 248 {
            return Color::Indexed(231);
        }
        let gray = ((r - 8) as f64 / 10.0).round() as i32;
        return Color::Indexed((232 + gray.clamp(0, 23)) as u8);
    }
    let level = |v: i32| -> u8 {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (((v - 35) / 40) as u8).min(5)
        }
    };
    let (ri, gi, bi) = (level(r), level(g), level(b));
    Color::Indexed(16 + 36 * ri + 6 * gi + bi)
}

/// WCAG 2.x relative luminance / contrast ratio (used by the contrast tests).
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    fn channel(v: u8) -> f64 {
        let v = v as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb.0) + 0.7152 * channel(rgb.1) + 0.0722 * channel(rgb.2)
}

pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_map_to_palettes_with_dark_default() {
        assert_eq!(Palette::from_name("dark"), Palette::Dark);
        assert_eq!(Palette::from_name("LIGHT"), Palette::Light);
        assert_eq!(Palette::from_name(" mono "), Palette::Mono);
        assert_eq!(Palette::from_name("neon"), Palette::Dark);
        assert_eq!(Palette::from_name("").name(), "dark");
    }

    #[test]
    fn mono_palette_uses_no_colors_at_all() {
        let mono = Palette::Mono;
        assert!(mono.is_mono());
        for style in [
            mono.fg(),
            mono.song_title(),
            mono.dim(),
            mono.title(),
            mono.accent_style(),
            mono.border(),
            mono.highlight(),
            mono.error(),
            mono.warn(),
            mono.progress_played(),
            mono.lyric_normal(),
        ] {
            assert_eq!(
                style.fg, None,
                "mono style must not set a foreground: {style:?}"
            );
            assert_eq!(
                style.bg, None,
                "mono style must not set a background: {style:?}"
            );
        }
    }

    #[test]
    fn colored_palettes_use_distinct_accents_and_reversed_highlight() {
        assert_ne!(Palette::Dark.title().fg, Palette::Light.title().fg);
        assert!(Palette::Dark
            .highlight()
            .add_modifier
            .contains(Modifier::REVERSED));
        assert_eq!(Palette::Mono.highlight(), Palette::Mono.highlight());
        assert!(Palette::Dark.error().add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn capability_detection_follows_no_color_colorterm_term() {
        assert_eq!(
            Capability::detect_with(true, "truecolor", "xterm-256color"),
            Capability::Mono
        );
        assert_eq!(
            Capability::detect_with(false, "truecolor", "xterm-256color"),
            Capability::TrueColor
        );
        assert_eq!(
            Capability::detect_with(false, "24bit", "xterm"),
            Capability::TrueColor
        );
        assert_eq!(
            Capability::detect_with(false, "", "xterm-256color"),
            Capability::Ansi256
        );
        assert_eq!(
            Capability::detect_with(false, "", "xterm"),
            Capability::Ansi16
        );
    }

    #[test]
    fn theme_maps_tokens_for_each_capability_chain() {
        let tc = Theme::with_capability(Palette::Dark, Capability::TrueColor);
        assert!(matches!(tc.text().fg, Some(Color::Rgb(230, 234, 242))));
        assert!(matches!(tc.panel().bg, Some(Color::Rgb(17, 20, 28))));

        let c256 = Theme::with_capability(Palette::Dark, Capability::Ansi256);
        assert!(matches!(c256.text().fg, Some(Color::Indexed(_))));
        assert!(matches!(c256.panel().bg, Some(Color::Indexed(_))));

        let c16 = Theme::with_capability(Palette::Dark, Capability::Ansi16);
        assert_eq!(c16.text().fg, Some(Color::White));
        assert_eq!(c16.border().fg, Some(Color::DarkGray));
        let l16 = Theme::with_capability(Palette::Light, Capability::Ansi16);
        assert_eq!(l16.text().fg, Some(Color::Black));
        assert_eq!(l16.accent().fg, Some(Color::Blue));

        for palette in [Palette::Dark, Palette::Light, Palette::Mono] {
            let mono = Theme::with_capability(palette, Capability::Mono);
            for style in [
                mono.background(),
                mono.panel(),
                mono.panel_alt(),
                mono.border(),
                mono.text(),
                mono.strong(),
                mono.muted(),
                mono.subtle(),
                mono.accent(),
                mono.selected(),
                mono.playing(),
                mono.heart(),
                mono.warn(),
                mono.error(),
                mono.chip(),
                mono.badge(),
                mono.progress_played(),
                mono.progress_rest(),
                mono.lyric_current(),
                mono.lyric_normal(),
            ] {
                assert_eq!(style.fg, None, "mono must not set fg: {style:?}");
                assert_eq!(style.bg, None, "mono must not set bg: {style:?}");
            }
        }
    }

    #[test]
    fn ansi256_maps_extremes_to_cube_and_gray_indices() {
        assert_eq!(ansi256((0, 0, 0)), Color::Indexed(16));
        assert_eq!(ansi256((255, 255, 255)), Color::Indexed(231));
        match ansi256((182, 156, 255)) {
            Color::Indexed(index) => assert!((16..=231).contains(&index)),
            other => panic!("expected indexed colour, got {other:?}"),
        }
    }

    #[test]
    fn oobe_miyu_tokens_pass_contrast_and_never_colour_mono() {
        for (name, t) in [("dark", OOBE_DARK), ("light", OOBE_LIGHT)] {
            for (what, fg, bg) in [
                ("text/panel", t.text, t.panel),
                ("muted/panel", t.muted, t.panel),
                ("faint/panel", t.faint, t.panel),
                ("accent/panel", t.accent, t.panel),
                ("error/panel", t.error, t.panel),
                ("strong/row_focus", t.strong, t.row_focus_bg),
                ("text/row_dim", t.text, t.row_dim_bg),
                ("border/panel", t.border, t.panel),
            ] {
                assert!(
                    contrast_ratio(fg, bg) >= 3.0,
                    "{name} {what} contrast too low: {:.2}",
                    contrast_ratio(fg, bg)
                );
            }
            for (what, fg, bg) in [
                ("text/panel", t.text, t.panel),
                ("muted/panel", t.muted, t.panel),
                ("faint/panel", t.faint, t.panel),
                ("accent/panel", t.accent, t.panel),
                ("error/panel", t.error, t.panel),
                ("strong/row_focus", t.strong, t.row_focus_bg),
                ("text/row_dim", t.text, t.row_dim_bg),
            ] {
                assert!(
                    contrast_ratio(fg, bg) >= 4.5,
                    "{name} {what} body contrast too low: {:.2}",
                    contrast_ratio(fg, bg)
                );
            }
        }
        for palette in [Palette::Dark, Palette::Light, Palette::Mono] {
            let mono_theme = Theme::with_capability(palette, Capability::Mono);
            let o = mono_theme.oobe();
            for style in [
                o.background(),
                o.panel(),
                o.border(),
                o.title(),
                o.strong(),
                o.text(),
                o.muted(),
                o.faint(),
                o.accent(),
                o.pointer(),
                o.error(),
                o.chip(),
                o.progress_played(),
                o.row_focus(),
                o.ground(true),
                o.ground(false),
                o.step_done(),
                o.step_now(),
                o.step_todo(),
            ] {
                assert_eq!(style.fg, None, "oobe mono fg: {style:?}");
                assert_eq!(style.bg, None, "oobe mono bg: {style:?}");
            }
        }
    }

    #[test]
    fn miyu_row_and_ground_tokens_meet_contrast_and_degrade_to_mono() {
        for (name, t) in [("dark", DARK_TOKENS), ("light", LIGHT_TOKENS)] {
            assert!(
                contrast_ratio(t.strong, t.row_focus_bg) >= 4.5,
                "{name} strong/row_focus contrast too low"
            );
            assert!(
                contrast_ratio(t.text, t.row_dim_bg) >= 4.5,
                "{name} text/row_dim contrast too low"
            );
            assert!(
                contrast_ratio(t.accent, t.panel) >= 4.5,
                "{name} accent/panel contrast too low"
            );
        }
        for palette in [Palette::Dark, Palette::Light, Palette::Mono] {
            let mono = Theme::with_capability(palette, Capability::Mono);
            for style in [
                mono.row_focus(),
                mono.ground(true),
                mono.ground(false),
                mono.shade(),
                mono.pointer(),
                mono.step_done(),
                mono.step_now(),
                mono.step_todo(),
                mono.faint(),
            ] {
                assert_eq!(style.fg, None, "mono/missing colour fg: {style:?}");
                assert_eq!(style.bg, None, "mono/missing colour bg: {style:?}");
            }
        }
        let c16 = Theme::with_capability(Palette::Dark, Capability::Ansi16);
        assert!(c16.row_focus().add_modifier.contains(Modifier::REVERSED));
        assert!(Theme::with_capability(Palette::Dark, Capability::TrueColor)
            .row_focus()
            .bg
            .is_some());
    }

    #[test]
    fn contrast_ratios_meet_wcag_thresholds_in_both_palettes() {
        for (name, t) in [("dark", DARK_TOKENS), ("light", LIGHT_TOKENS)] {
            let checks = [
                ("text/background", t.text, t.bg, 4.5),
                ("text/panel", t.text, t.panel, 4.5),
                ("strong/panel", t.strong, t.panel, 4.5),
                ("muted/panel", t.muted, t.panel, 4.5),
                ("muted/background", t.muted, t.bg, 4.5),
                ("subtle/panel", t.subtle, t.panel, 4.5),
                ("accent/panel", t.accent, t.panel, 4.5),
                ("accent/background", t.accent, t.bg, 4.5),
                ("border/panel", t.border, t.panel, 3.0),
                ("border/background", t.border, t.bg, 3.0),
                (
                    "selected_fg/highlight_bg",
                    t.selected_fg,
                    t.highlight_bg,
                    4.5,
                ),
                ("playing/panel", t.playing, t.panel, 4.5),
                ("heart/panel", t.heart, t.panel, 4.5),
                ("warn/panel", t.warn, t.panel, 4.5),
                ("error/panel", t.error, t.panel, 4.5),
                ("badge_fg/badge_bg", t.badge_fg, t.badge_bg, 4.5),
            ];
            for (label, a, b, minimum) in checks {
                let ratio = contrast_ratio(a, b);
                assert!(
                    ratio >= minimum,
                    "{name} {label}: contrast {ratio:.2} < {minimum}"
                );
            }
        }
    }
}
