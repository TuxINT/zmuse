//! Plain data types shared by the library, storage, player and interaction layers.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One audio file in the local library. Kept deliberately small (no artwork, no
/// embedded tags blob) so a large library stays cheap in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub year: Option<u32>,
    pub duration_secs: Option<u64>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    /// Short codec label derived from the file extension ("FLAC", "MP3", ...).
    pub codec: String,
}

impl Track {
    pub fn album_display(&self) -> &str {
        if self.album.trim().is_empty() {
            "未知专辑"
        } else {
            &self.album
        }
    }

    pub fn artist_display(&self) -> &str {
        if self.artist.trim().is_empty() {
            "未知艺人"
        } else {
            &self.artist
        }
    }

    /// Album grouping identity: (album name, album artist or track artist).
    pub fn album_key(&self) -> (String, String) {
        let artist = if self.album_artist.trim().is_empty() {
            self.artist_display().to_string()
        } else {
            self.album_artist.trim().to_string()
        };
        (self.album_display().to_string(), artist)
    }

    /// Human readable stream description, e.g. `FLAC 24bit/96kHz`.
    pub fn quality_label(&self) -> String {
        match (self.bit_depth, self.sample_rate) {
            (Some(bits), Some(rate)) => {
                format!("{} {}bit/{}", self.codec, bits, format_rate(rate))
            }
            (Some(bits), None) => format!("{} {}bit", self.codec, bits),
            (None, Some(rate)) => format!("{} {}", self.codec, format_rate(rate)),
            (None, None) => self.codec.clone(),
        }
    }
}

fn format_rate(rate: u32) -> String {
    if rate % 1000 == 0 {
        format!("{}kHz", rate / 1000)
    } else {
        format!("{:.1}kHz", rate as f64 / 1000.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub at_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    /// Index of the last lyric line whose timestamp is <= `position_ms`.
    pub fn current_index(&self, position_ms: u64) -> Option<usize> {
        self.lines
            .iter()
            .enumerate()
            .take_while(|(_, line)| line.at_ms <= position_ms)
            .map(|(index, _)| index)
            .last()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Off => Self::One,
            Self::All => Self::Off,
            Self::One => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "关",
            Self::All => "全部循环",
            Self::One => "单曲循环",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "off" | "关" => Some(Self::Off),
            "all" | "全部" | "全部循环" => Some(Self::All),
            "one" | "单曲" | "单曲循环" => Some(Self::One),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, album: &str, artist: &str) -> Track {
        Track {
            path: PathBuf::from(format!("/music/{title}.flac")),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            album_artist: String::new(),
            track_no: None,
            disc_no: None,
            year: None,
            duration_secs: Some(200),
            sample_rate: Some(96_000),
            bit_depth: Some(24),
            codec: "FLAC".into(),
        }
    }

    #[test]
    fn album_key_falls_back_to_track_artist_and_unknown_album() {
        let t = track("A", "", "");
        assert_eq!(
            t.album_key(),
            ("未知专辑".to_string(), "未知艺人".to_string())
        );
        let mut t2 = track("B", "专辑", "艺人");
        t2.album_artist = "Various".into();
        assert_eq!(t2.album_key(), ("专辑".to_string(), "Various".to_string()));
    }

    #[test]
    fn quality_label_formats_common_rates() {
        assert_eq!(track("A", "B", "C").quality_label(), "FLAC 24bit/96kHz");
        let mut cd = track("A", "B", "C");
        cd.bit_depth = Some(16);
        cd.sample_rate = Some(44_100);
        assert_eq!(cd.quality_label(), "FLAC 16bit/44.1kHz");
        let mut bare = track("A", "B", "C");
        bare.bit_depth = None;
        bare.sample_rate = None;
        assert_eq!(bare.quality_label(), "FLAC");
    }

    #[test]
    fn lyrics_current_index_handles_before_first_and_exact_hits() {
        let lyrics = Lyrics {
            lines: vec![
                LyricLine {
                    at_ms: 1_000,
                    text: "one".into(),
                },
                LyricLine {
                    at_ms: 2_000,
                    text: "two".into(),
                },
                LyricLine {
                    at_ms: 3_000,
                    text: "three".into(),
                },
            ],
        };
        assert_eq!(lyrics.current_index(0), None);
        assert_eq!(lyrics.current_index(1_000), Some(0));
        assert_eq!(lyrics.current_index(2_500), Some(1));
        assert_eq!(lyrics.current_index(99_999), Some(2));
    }

    #[test]
    fn repeat_cycles_both_ways_and_parses_wire_names() {
        assert_eq!(Repeat::Off.next(), Repeat::All);
        assert_eq!(Repeat::All.next(), Repeat::One);
        assert_eq!(Repeat::One.next(), Repeat::Off);
        assert_eq!(Repeat::Off.prev(), Repeat::One);
        assert_eq!(Repeat::parse("all"), Some(Repeat::All));
        assert_eq!(Repeat::parse("ONE"), Some(Repeat::One));
        assert_eq!(Repeat::parse("nope"), None);
        assert_eq!(Repeat::One.as_str(), "one");
        assert_eq!(Repeat::All.label(), "全部循环");
    }

    #[test]
    fn repeat_serde_uses_lowercase_wire_names() {
        assert_eq!(serde_json::to_string(&Repeat::One).unwrap(), "\"one\"");
        assert_eq!(
            serde_json::from_str::<Repeat>("\"all\"").unwrap(),
            Repeat::All
        );
        assert_eq!(
            serde_json::from_str::<Repeat>("\"off\"").unwrap(),
            Repeat::Off
        );
    }
}
