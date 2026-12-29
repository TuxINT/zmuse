//! Local library: recursive scan, metadata via `lofty`, and `.lrc` lyrics.
//! Only metadata is kept in memory; lyrics are loaded on demand.

use crate::domain::{LyricLine, Lyrics, Track};
use lofty::{
    config::ParseOptions,
    file::AudioFile,
    prelude::{Accessor, TaggedFileExt},
    probe::Probe,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const AUDIO_EXTENSIONS: &[&str] = &["flac", "wav", "mp3", "m4a", "aac", "ogg", "oga"];

/// Recursively scan `root`, returning tracks sorted by album, disc, track no, title.
pub fn scan(root: &Path) -> io::Result<Vec<Track>> {
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("音乐目录不存在：{}", root.display()),
        ));
    }
    let mut paths = Vec::new();
    collect(root, &mut paths)?;
    let mut tracks: Vec<Track> = paths.into_iter().map(read_track).collect();
    tracks.sort_by(|a, b| {
        a.album_key()
            .cmp(&b.album_key())
            .then(a.disc_no.unwrap_or(1).cmp(&b.disc_no.unwrap_or(1)))
            .then(
                a.track_no
                    .unwrap_or(u32::MAX)
                    .cmp(&b.track_no.unwrap_or(u32::MAX)),
            )
            .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then(a.path.cmp(&b.path))
    });
    // The temporary path list is dead now; drop its capacity too.
    tracks.shrink_to_fit();
    Ok(tracks)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect(&path, out)?;
        } else if file_type.is_file() && is_audio(&path) {
            out.push(path);
        }
    }
    Ok(())
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| AUDIO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Codec label from the file extension; falls back to the uppercased extension.
pub fn codec_label(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("?")
        .to_ascii_uppercase();
    match ext.as_str() {
        "M4A" | "AAC" => "AAC".into(),
        "OGA" => "OGG".into(),
        other => other.to_string(),
    }
}

/// Read a single file. Never fails: missing tags fall back to the file stem.
pub fn read_track(path: PathBuf) -> Track {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("未知曲目")
        .to_string();
    let mut track = Track {
        path: path.clone(),
        title: stem,
        artist: String::new(),
        album: String::new(),
        album_artist: String::new(),
        track_no: None,
        disc_no: None,
        year: None,
        duration_secs: None,
        sample_rate: None,
        bit_depth: None,
        codec: codec_label(&path),
    };
    let Ok(tagged) = Probe::open(&path)
        .map(|probe| probe.options(ParseOptions::new().read_cover_art(false)))
        .and_then(|probe| probe.read())
    else {
        return track;
    };
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        if let Some(title) = tag.title() {
            let title = title.trim();
            if !title.is_empty() {
                track.title = title.to_string();
            }
        }
        if let Some(artist) = tag.artist() {
            track.artist = artist.trim().to_string();
        }
        if let Some(album) = tag.album() {
            track.album = album.trim().to_string();
        }
        if let Some(album_artist) = tag.get_string(&lofty::tag::ItemKey::AlbumArtist) {
            track.album_artist = album_artist.trim().to_string();
        }
        track.track_no = tag.track();
        track.disc_no = tag.disk();
        track.year = tag.year();
    }
    let props = tagged.properties();
    let duration = props.duration();
    if !duration.is_zero() {
        track.duration_secs = Some(duration.as_secs());
    }
    track.sample_rate = props.sample_rate();
    track.bit_depth = props.bit_depth();
    track
}

/// Read a sidecar `.lrc` file next to the track, if it exists.
pub fn load_lyrics(track: &Track) -> Lyrics {
    let lrc_path = track.path.with_extension("lrc");
    match fs::read_to_string(lrc_path) {
        Ok(text) => parse_lrc(&text),
        Err(_) => Lyrics::default(),
    }
}

/// Parse LRC text. Metadata tags such as `[ar:...]` are skipped, multiple
/// timestamps per line are expanded, and empty lyric lines are dropped.
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim_start();
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(close) = rest.find(']') else { break };
            let inner = &rest[1..close];
            match parse_timestamp(inner) {
                Some(ms) => {
                    stamps.push(ms);
                    rest = rest[close + 1..].trim_start();
                }
                None => {
                    stamps.clear();
                    break;
                }
            }
        }
        let lyric = rest.trim();
        if stamps.is_empty() || lyric.is_empty() {
            continue;
        }
        for at_ms in stamps {
            lines.push(LyricLine {
                at_ms,
                text: lyric.to_string(),
            });
        }
    }
    lines.sort_by_key(|line| line.at_ms);
    lines.dedup_by(|a, b| a.at_ms == b.at_ms && a.text == b.text);
    Lyrics { lines }
}

fn parse_timestamp(text: &str) -> Option<u64> {
    let (minutes, rest) = text.trim().split_once(':')?;
    let minutes: u64 = minutes.trim().parse().ok()?;
    let (seconds, fraction) = match rest.trim().split_once('.') {
        Some((sec, frac)) => (sec, frac),
        None => (rest.trim(), ""),
    };
    let seconds: u64 = seconds.trim().parse().ok()?;
    let frac_ms = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction.get(..3)?.parse::<u64>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + frac_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zmuse-lib-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lrc_parser_expands_multiple_timestamps_and_sorts() {
        let lyrics = parse_lrc(
            "[ti:标题]\n[ar:艺人]\n[00:02.50]第二句\n[00:01.00][00:03.00]重复句\n[00:00.5]开头\n",
        );
        let texts: Vec<(&str, u64)> = lyrics
            .lines
            .iter()
            .map(|l| (l.text.as_str(), l.at_ms))
            .collect();
        assert_eq!(
            texts,
            vec![
                ("开头", 500),
                ("重复句", 1_000),
                ("第二句", 2_500),
                ("重复句", 3_000),
            ]
        );
    }

    #[test]
    fn lrc_parser_ignores_metadata_blank_lines_and_malformed_stamps() {
        let lyrics = parse_lrc("[offset:0]\n[00:01.00]\n[xx:yy]乱码\n正常文本\n[00:04]尾句\n");
        assert_eq!(lyrics.lines.len(), 1);
        assert_eq!(lyrics.lines[0].text, "尾句");
        assert_eq!(lyrics.lines[0].at_ms, 4_000);
    }

    #[test]
    fn lrc_parser_keeps_three_digit_fractions_and_duplicates_only_once() {
        let lyrics = parse_lrc("[00:00.123]甲\n[00:00.123]甲\n[00:01.9999]乙\n");
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].at_ms, 123);
        assert_eq!(lyrics.lines[1].at_ms, 1_999);
    }

    #[test]
    fn scan_finds_audio_recursively_sorted_and_ignores_other_files() {
        let root = temp_dir("scan");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("b.flac"), b"").unwrap();
        fs::write(root.join("sub").join("a.mp3"), b"").unwrap();
        fs::write(root.join("notes.txt"), b"not audio").unwrap();
        fs::write(root.join("cover.jpg"), b"").unwrap();
        let tracks = scan(&root).unwrap();
        let names: Vec<String> = tracks.iter().map(|t| t.title.clone()).collect();
        assert_eq!(names, vec!["a", "b"]);
        assert_eq!(tracks[0].codec, "MP3");
        assert_eq!(tracks[1].codec, "FLAC");
        assert_eq!(tracks[0].artist, "");
        assert_eq!(tracks[0].album_display(), "未知专辑");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn scan_missing_root_is_an_error_not_empty_list() {
        let err = scan(Path::new("/definitely/not/here/zmuse")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(err.to_string().contains("音乐目录不存在"));
    }

    #[test]
    fn sidecar_lrc_is_loaded_by_stem() {
        let root = temp_dir("lrc");
        let audio = root.join("song.flac");
        fs::write(&audio, b"").unwrap();
        fs::write(root.join("song.lrc"), "[00:01.00]你好\n").unwrap();
        let track = read_track(audio);
        let lyrics = load_lyrics(&track);
        assert_eq!(lyrics.lines.len(), 1);
        assert_eq!(lyrics.lines[0].text, "你好");
        assert!(load_lyrics(&read_track(root.join("missing.flac")))
            .lines
            .is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn codec_label_maps_containers() {
        assert_eq!(codec_label(Path::new("a.M4A")), "AAC");
        assert_eq!(codec_label(Path::new("a.oga")), "OGG");
        assert_eq!(codec_label(Path::new("a.flac")), "FLAC");
    }
}
