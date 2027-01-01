//! Settings and favorites on disk. Everything goes through `*_from(dir)` so the
//! logic is testable without touching the real config directory.

use crate::domain::Repeat;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub music_dir: PathBuf,
    /// 0..=100, applied as a high precision gain in the player.
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// "dark" | "light" | "contrast" | "mono"
    pub theme: String,
    /// ALSA PCM name ("default" or e.g. "hw:CARD=DAC,DEV=0").
    pub audio_device: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_dir: dirs::audio_dir()
                .or_else(|| dirs::home_dir().map(|home| home.join("Music")))
                .unwrap_or_else(|| PathBuf::from("Music")),
            volume: 70,
            shuffle: false,
            repeat: Repeat::Off,
            theme: "dark".into(),
            audio_device: "default".into(),
        }
    }
}

impl Settings {
    /// Clamp values that might come from a hand-edited config file.
    pub fn sanitized(mut self) -> Self {
        self.volume = self.volume.min(100);
        if self.audio_device.trim().is_empty() {
            self.audio_device = "default".into();
        }
        if self.theme.trim().is_empty() {
            self.theme = "dark".into();
        }
        self
    }
}

pub const THEMES: [&str; 4] = ["dark", "light", "contrast", "mono"];

/// Next/previous theme name, wrapping. Unknown names start from the first theme.
pub fn step_theme(name: &str, delta: i32) -> String {
    let current = THEMES
        .iter()
        .position(|theme| theme.eq_ignore_ascii_case(name.trim()))
        .unwrap_or(0) as i32;
    let len = THEMES.len() as i32;
    let next = ((current + delta) % len + len) % len;
    THEMES[next as usize].to_string()
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zmuse")
}

pub fn load_settings_from(dir: &Path) -> Settings {
    fs::read_to_string(dir.join("config.toml"))
        .ok()
        .and_then(|text| toml::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save_settings_to(dir: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = toml::to_string_pretty(settings).map_err(io::Error::other)?;
    fs::write(dir.join("config.toml"), text)
}

pub fn load_favorites_from(dir: &Path) -> BTreeSet<String> {
    fs::read_to_string(dir.join("favorites.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_favorites_to(dir: &Path, favorites: &BTreeSet<String>) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(favorites).map_err(io::Error::other)?;
    fs::write(dir.join("favorites.json"), text)
}

// ---------------------------------------------------------------------------
// First-run onboarding state (separate metadata file so config.toml stays the
// flat, backward-compatible schema shared with older versions).
// ---------------------------------------------------------------------------

const ONBOARDING_FILE: &str = "onboarding.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct OnboardingMeta {
    completed: bool,
}

/// `None` = no marker yet (legacy/user already configured, or brand new).
/// `Some(false)` = wizard was started but not finished (resume).
/// `Some(true)` = onboarding finished.
pub fn load_onboarding(dir: &Path) -> Option<bool> {
    let text = fs::read_to_string(dir.join(ONBOARDING_FILE)).ok()?;
    serde_json::from_str::<OnboardingMeta>(&text)
        .ok()
        .map(|meta| meta.completed)
}

pub fn save_onboarding(dir: &Path, completed: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let text =
        serde_json::to_string_pretty(&OnboardingMeta { completed }).map_err(io::Error::other)?;
    fs::write(dir.join(ONBOARDING_FILE), text)
}

pub fn config_exists(dir: &Path) -> bool {
    dir.join("config.toml").is_file()
}

/// First run = no config.toml yet, or a wizard draft was left unfinished
/// (`onboarding.json` with `completed: false`). Existing configs without a
/// marker are treated as already configured so upgrades never force the wizard.
pub fn needs_onboarding(dir: &Path) -> bool {
    !config_exists(dir) || load_onboarding(dir) == Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zmuse-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_config_falls_back_to_defaults() {
        let dir = temp_dir("missing");
        let settings = load_settings_from(&dir);
        assert_eq!(settings.volume, 70);
        assert_eq!(settings.repeat, Repeat::Off);
        assert_eq!(settings.audio_device, "default");
        assert_eq!(settings.theme, "dark");
        assert!(settings.music_dir.is_absolute() || settings.music_dir == PathBuf::from("Music"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_round_trip_through_toml() {
        let dir = temp_dir("roundtrip");
        let settings = Settings {
            music_dir: PathBuf::from("/music"),
            volume: 65,
            shuffle: true,
            repeat: Repeat::One,
            theme: "light".into(),
            audio_device: "hw:CARD=DAC,DEV=0".into(),
        };
        save_settings_to(&dir, &settings).unwrap();
        assert_eq!(load_settings_from(&dir), settings);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_config_falls_back_instead_of_panicking() {
        let dir = temp_dir("malformed");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), "volume = \"loud\"").unwrap();
        assert_eq!(load_settings_from(&dir).volume, 70);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn out_of_range_volume_is_clamped_and_blank_device_restored() {
        let dir = temp_dir("clamp");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.toml"),
            "volume = 250\naudio_device = \"\"\ntheme = \"\"",
        )
        .unwrap();
        let s = load_settings_from(&dir);
        assert_eq!(s.volume, 100);
        assert_eq!(s.audio_device, "default");
        assert_eq!(s.theme, "dark");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn theme_stepping_wraps_both_ways() {
        assert_eq!(step_theme("dark", 1), "light");
        assert_eq!(step_theme("light", 1), "contrast");
        assert_eq!(step_theme("contrast", 1), "mono");
        assert_eq!(step_theme("mono", 1), "dark");
        assert_eq!(step_theme("dark", -1), "mono");
        assert_eq!(step_theme("unknown", 1), "light");
    }

    #[test]
    fn onboarding_marker_detection_and_resume_semantics() {
        let dir = temp_dir("onboarding");
        // Brand new: no config, no marker.
        assert!(!config_exists(&dir));
        assert!(needs_onboarding(&dir));
        assert_eq!(load_onboarding(&dir), None);

        // Existing config with no marker (upgrade from older version): no wizard.
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), "volume = 60\n").unwrap();
        assert!(!needs_onboarding(&dir));

        // Wizard started but interrupted: marker false → resume even though
        // a draft config exists; the draft values are still readable.
        save_onboarding(&dir, false).unwrap();
        assert_eq!(load_onboarding(&dir), Some(false));
        assert!(needs_onboarding(&dir));
        assert_eq!(load_settings_from(&dir).volume, 60);

        // Completed: marker true → wizard never shows again.
        save_onboarding(&dir, true).unwrap();
        assert_eq!(load_onboarding(&dir), Some(true));
        assert!(!needs_onboarding(&dir));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupted_onboarding_marker_is_ignored_when_config_exists() {
        let dir = temp_dir("onboarding-bad");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), "volume = 50\n").unwrap();
        fs::write(dir.join("onboarding.json"), "{not json").unwrap();
        assert_eq!(load_onboarding(&dir), None);
        assert!(!needs_onboarding(&dir));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn favorites_round_trip_and_missing_file_is_empty() {
        let dir = temp_dir("fav");
        assert!(load_favorites_from(&dir).is_empty());
        let mut favs = BTreeSet::new();
        favs.insert("/music/a.flac".to_string());
        favs.insert("/music/b.flac".to_string());
        save_favorites_to(&dir, &favs).unwrap();
        assert_eq!(load_favorites_from(&dir), favs);
        let _ = fs::remove_dir_all(dir);
    }
}
