//! Application state: plain data + pure derived views (no IO, no player handle).

use super::onboarding::OnboardingState;
use crate::{
    domain::{Lyrics, Track},
    settings_schema::SettingsRegistry,
    storage::{Settings, THEMES},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    Songs,
    Albums,
    Artists,
    Favorites,
    Queue,
    Settings,
    NowPlaying,
    AlbumTracks,
    ArtistTracks,
}

impl Screen {
    /// Top-level panels in tab order (also the order of the 1..=7 shortcuts).
    pub const TABS: [Screen; 7] = [
        Screen::Songs,
        Screen::Albums,
        Screen::Artists,
        Screen::Favorites,
        Screen::Queue,
        Screen::Settings,
        Screen::NowPlaying,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Songs => "歌曲",
            Screen::Albums => "专辑",
            Screen::Artists => "艺人",
            Screen::Favorites => "收藏",
            Screen::Queue => "队列",
            Screen::Settings => "设置",
            Screen::NowPlaying => "正在播放",
            Screen::AlbumTracks => "专辑曲目",
            Screen::ArtistTracks => "艺人曲目",
        }
    }

    /// Which tab this screen belongs to (drill-down screens belong to Albums /
    /// Artists); `NextScreen`/`PrevScreen` cycle over this.
    pub fn tab_index(self) -> usize {
        match self {
            Screen::Songs => 0,
            Screen::Albums | Screen::AlbumTracks => 1,
            Screen::Artists | Screen::ArtistTracks => 2,
            Screen::Favorites => 3,
            Screen::Queue => 4,
            Screen::Settings => 5,
            Screen::NowPlaying => 6,
        }
    }

    /// Screens that show a track list (move/confirm act on tracks).
    pub fn is_track_list(self) -> bool {
        matches!(
            self,
            Screen::Songs
                | Screen::AlbumTracks
                | Screen::ArtistTracks
                | Screen::Favorites
                | Screen::Queue
        )
    }

    /// Screens whose list can be filtered with `/`.
    pub fn accepts_search(self) -> bool {
        matches!(
            self,
            Screen::Songs
                | Screen::Albums
                | Screen::Artists
                | Screen::Favorites
                | Screen::AlbumTracks
                | Screen::ArtistTracks
        )
    }

    pub fn all_for_tests() -> [Screen; 9] {
        [
            Screen::Songs,
            Screen::Albums,
            Screen::Artists,
            Screen::Favorites,
            Screen::Queue,
            Screen::Settings,
            Screen::NowPlaying,
            Screen::AlbumTracks,
            Screen::ArtistTracks,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Search,
    Help,
    /// Editing a text setting (music_dir / audio_device) in place.
    Edit,
    /// First-run welcome configuration wizard.
    Onboarding,
}

impl Mode {
    pub fn badge(self) -> &'static str {
        match self {
            Mode::Normal => "正常",
            Mode::Search => "搜索",
            Mode::Help => "帮助",
            Mode::Edit => "编辑",
            Mode::Onboarding => "引导",
        }
    }
}

/// Active inline text edit on the Settings screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsEdit {
    pub field_index: usize,
    pub buffer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumRow {
    pub album: String,
    pub artist: String,
    pub tracks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistRow {
    pub name: String,
    pub tracks: usize,
    pub albums: usize,
}

/// Mirror of the player snapshot inside the UI state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackView {
    pub loaded: bool,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub error: Option<String>,
    pub waveform: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingRow {
    MusicDir,
    Volume,
    Shuffle,
    Repeat,
    Theme,
    AudioDevice,
}

pub const SETTINGS_ROWS: [SettingRow; 6] = [
    SettingRow::MusicDir,
    SettingRow::Volume,
    SettingRow::Shuffle,
    SettingRow::Repeat,
    SettingRow::Theme,
    SettingRow::AudioDevice,
];

impl SettingRow {
    pub fn label(self) -> &'static str {
        match self {
            SettingRow::MusicDir => "音乐目录",
            SettingRow::Volume => "音量",
            SettingRow::Shuffle => "随机播放",
            SettingRow::Repeat => "循环模式",
            SettingRow::Theme => "主题",
            SettingRow::AudioDevice => "输出设备",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub tracks: Vec<Track>,
    pub screen: Screen,
    pub mode: Mode,
    pub nav: Vec<Screen>,

    pub sel_songs: usize,
    pub sel_albums: usize,
    pub sel_artists: usize,
    pub sel_favorites: usize,
    pub sel_queue: usize,
    pub sel_settings: usize,
    pub sel_album_tracks: usize,
    pub sel_artist_tracks: usize,

    pub album_view: Option<(String, String)>,
    pub artist_view: Option<String>,
    /// Filter / search text. Applies to every searchable list.
    pub query: String,
    pub help_scroll: usize,

    pub queue: Vec<usize>,
    pub queue_pos: Option<usize>,
    /// Shuffled play order over queue positions (empty when shuffle is off).
    pub shuffle_order: Vec<usize>,
    pub shuffle_index: usize,
    /// xorshift state for shuffle; kept in state so `update` stays pure.
    pub rng_state: u64,

    pub favorites: BTreeSet<String>,
    pub settings: Settings,
    /// Declarative settings schema; future plugins append fields here.
    pub settings_registry: SettingsRegistry,

    pub playback: PlaybackView,
    pub lyrics: Lyrics,
    pub lyrics_track: Option<usize>,
    /// Directory given on the command line for this session only; never
    /// written back to config.toml.
    pub dir_override: Option<std::path::PathBuf>,
    /// First-run wizard state (Some only while onboarding is active).
    pub onboarding: Option<OnboardingState>,
    /// Inline text edit state (Some only while mode == Edit).
    pub editing: Option<SettingsEdit>,

    /// Latest visible feedback message and its revision counter.
    pub status: String,
    pub status_seq: u64,
    /// Set when the last action failed semantically (used by control replies).
    pub last_action_error: Option<String>,
    pub quit: bool,
}

impl AppState {
    pub fn new(tracks: Vec<Track>, favorites: BTreeSet<String>, settings: Settings) -> Self {
        Self {
            tracks,
            screen: Screen::Songs,
            mode: Mode::Normal,
            nav: Vec::new(),
            sel_songs: 0,
            sel_albums: 0,
            sel_artists: 0,
            sel_favorites: 0,
            sel_queue: 0,
            sel_settings: 0,
            sel_album_tracks: 0,
            sel_artist_tracks: 0,
            album_view: None,
            artist_view: None,
            query: String::new(),
            help_scroll: 0,
            queue: Vec::new(),
            queue_pos: None,
            shuffle_order: Vec::new(),
            shuffle_index: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            favorites,
            settings: settings.sanitized(),
            settings_registry: SettingsRegistry::builtin(),
            playback: PlaybackView::default(),
            lyrics: Lyrics::default(),
            lyrics_track: None,
            dir_override: None,
            onboarding: None,
            editing: None,
            status: "就绪".into(),
            status_seq: 0,
            last_action_error: None,
            quit: false,
        }
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.status_seq = self.status_seq.wrapping_add(1);
    }

    /// Enter the first-run welcome wizard (fresh state or resuming a draft).
    pub fn begin_onboarding(&mut self) {
        self.onboarding = Some(OnboardingState::new());
        self.editing = None;
        self.mode = Mode::Onboarding;
        self.screen = Screen::Songs;
        self.query.clear();
        self.set_status("首次配置：按 Enter 开始 · Esc 退出并保存草稿");
    }

    /// Music directory actually in use: CLI override for this session, else
    /// the persisted setting.
    pub fn active_music_dir(&self) -> &std::path::PathBuf {
        self.dir_override
            .as_ref()
            .unwrap_or(&self.settings.music_dir)
    }

    pub fn favorite_key(track: &Track) -> String {
        track.path.to_string_lossy().to_string()
    }

    pub fn is_favorite(&self, track_index: usize) -> bool {
        self.tracks
            .get(track_index)
            .map(|track| self.favorites.contains(&Self::favorite_key(track)))
            .unwrap_or(false)
    }

    pub fn needle(&self) -> String {
        self.query.trim().to_lowercase()
    }

    pub fn track_matches(&self, track: &Track, needle: &str) -> bool {
        needle.is_empty()
            || track.title.to_lowercase().contains(needle)
            || track.artist.to_lowercase().contains(needle)
            || track.album.to_lowercase().contains(needle)
    }

    /// All library indices matching the current query (library order).
    pub fn filtered_indices(&self) -> Vec<usize> {
        let needle = self.needle();
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| self.track_matches(track, &needle))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn album_rows(&self) -> Vec<AlbumRow> {
        let needle = self.needle();
        let mut map: BTreeMap<(String, String), AlbumRow> = BTreeMap::new();
        for track in &self.tracks {
            let (album, artist) = track.album_key();
            let row = map
                .entry((artist.clone(), album.clone()))
                .or_insert(AlbumRow {
                    album,
                    artist,
                    tracks: 0,
                });
            row.tracks += 1;
        }
        map.into_values()
            .filter(|row| {
                needle.is_empty()
                    || row.album.to_lowercase().contains(&needle)
                    || row.artist.to_lowercase().contains(&needle)
            })
            .collect()
    }

    pub fn artist_rows(&self) -> Vec<ArtistRow> {
        let needle = self.needle();
        let mut map: BTreeMap<String, (usize, BTreeSet<(String, String)>)> = BTreeMap::new();
        for track in &self.tracks {
            let name = track.artist_display().to_string();
            let entry = map.entry(name).or_default();
            entry.0 += 1;
            entry.1.insert(track.album_key());
        }
        map.into_iter()
            .filter(|(name, _)| needle.is_empty() || name.to_lowercase().contains(&needle))
            .map(|(name, (tracks, albums))| ArtistRow {
                name,
                tracks,
                albums: albums.len(),
            })
            .collect()
    }

    /// Track indices currently visible on a track-list screen (with query and
    /// drill-down context applied). Empty on non-track-list screens.
    pub fn visible_track_indices(&self) -> Vec<usize> {
        match self.screen {
            Screen::Songs | Screen::AlbumTracks | Screen::ArtistTracks | Screen::Favorites => {
                self.visible_track_page(0, usize::MAX)
            }
            Screen::Queue => self.queue.clone(),
            _ => Vec::new(),
        }
    }

    /// Number of visible entries on a track-list screen. O(n) scan with no
    /// allocation; used by the virtualized renderer and by list navigation.
    pub fn visible_track_count(&self) -> usize {
        let needle = self.needle();
        match self.screen {
            Screen::Songs => self
                .tracks
                .iter()
                .filter(|track| self.track_matches(track, &needle))
                .count(),
            Screen::AlbumTracks => match &self.album_view {
                Some(view) => self
                    .tracks
                    .iter()
                    .filter(|track| {
                        &track.album_key() == view && self.track_matches(track, &needle)
                    })
                    .count(),
                None => 0,
            },
            Screen::ArtistTracks => match &self.artist_view {
                Some(view) => self
                    .tracks
                    .iter()
                    .filter(|track| {
                        &track.artist_display() == view && self.track_matches(track, &needle)
                    })
                    .count(),
                None => 0,
            },
            Screen::Favorites => self
                .tracks
                .iter()
                .filter(|track| {
                    self.favorites.contains(&Self::favorite_key(track))
                        && self.track_matches(track, &needle)
                })
                .count(),
            Screen::Queue => self.queue.len(),
            _ => 0,
        }
    }

    /// Only the visible page `top..top + count` of the current track list.
    /// This is the virtualized access path: it walks the library once but
    /// allocates at most `count` indices (the viewport height), never the full
    /// list, so rendering a 100_000-track library stays cheap.
    pub fn visible_track_page(&self, top: usize, count: usize) -> Vec<usize> {
        if count == 0 {
            return Vec::new();
        }
        let needle = self.needle();
        match self.screen {
            Screen::Queue => self.queue.iter().skip(top).take(count).copied().collect(),
            Screen::Songs => self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, track)| self.track_matches(track, &needle))
                .map(|(index, _)| index)
                .skip(top)
                .take(count)
                .collect(),
            Screen::AlbumTracks => match &self.album_view {
                Some(view) => self
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| {
                        &track.album_key() == view && self.track_matches(track, &needle)
                    })
                    .map(|(index, _)| index)
                    .skip(top)
                    .take(count)
                    .collect(),
                None => Vec::new(),
            },
            Screen::ArtistTracks => match &self.artist_view {
                Some(view) => self
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| {
                        &track.artist_display() == view && self.track_matches(track, &needle)
                    })
                    .map(|(index, _)| index)
                    .skip(top)
                    .take(count)
                    .collect(),
                None => Vec::new(),
            },
            Screen::Favorites => self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, track)| {
                    self.favorites.contains(&Self::favorite_key(track))
                        && self.track_matches(track, &needle)
                })
                .map(|(index, _)| index)
                .skip(top)
                .take(count)
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn list_len(&self) -> usize {
        match self.screen {
            Screen::Songs
            | Screen::AlbumTracks
            | Screen::ArtistTracks
            | Screen::Favorites
            | Screen::Queue => self.visible_track_count(),
            Screen::Albums => self.album_rows().len(),
            Screen::Artists => self.artist_rows().len(),
            Screen::Settings => self.settings_registry.len(),
            Screen::NowPlaying => 0,
        }
    }

    pub fn sel(&self) -> usize {
        match self.screen {
            Screen::Songs => self.sel_songs,
            Screen::Albums => self.sel_albums,
            Screen::Artists => self.sel_artists,
            Screen::Favorites => self.sel_favorites,
            Screen::Queue => self.sel_queue,
            Screen::Settings => self.sel_settings,
            Screen::AlbumTracks => self.sel_album_tracks,
            Screen::ArtistTracks => self.sel_artist_tracks,
            Screen::NowPlaying => 0,
        }
    }

    pub fn set_sel(&mut self, value: usize) {
        match self.screen {
            Screen::Songs => self.sel_songs = value,
            Screen::Albums => self.sel_albums = value,
            Screen::Artists => self.sel_artists = value,
            Screen::Favorites => self.sel_favorites = value,
            Screen::Queue => self.sel_queue = value,
            Screen::Settings => self.sel_settings = value,
            Screen::AlbumTracks => self.sel_album_tracks = value,
            Screen::ArtistTracks => self.sel_artist_tracks = value,
            Screen::NowPlaying => {}
        }
    }

    /// Selection clamped into the current list (never out of bounds).
    pub fn clamped_sel(&self) -> usize {
        let len = self.list_len();
        self.sel().min(len.saturating_sub(1))
    }

    pub fn reset_sel(&mut self) {
        self.set_sel(0);
    }

    pub fn current_track(&self) -> Option<usize> {
        self.queue_pos.and_then(|pos| self.queue.get(pos).copied())
    }

    pub fn current_track_ref(&self) -> Option<&Track> {
        self.current_track()
            .and_then(|index| self.tracks.get(index))
    }

    /// Track index under the cursor on the current screen, if the screen has
    /// one (Songs / Album tracks / Artist tracks / Favorites / Queue / NowPlaying).
    pub fn selected_track(&self) -> Option<usize> {
        match self.screen {
            Screen::Songs
            | Screen::AlbumTracks
            | Screen::ArtistTracks
            | Screen::Favorites
            | Screen::Queue => self
                .visible_track_indices()
                .get(self.clamped_sel())
                .copied(),
            Screen::NowPlaying => self.current_track(),
            Screen::Albums | Screen::Artists | Screen::Settings => None,
        }
    }

    /// Cycle target for `NextScreen` / `PrevScreen` (drill-down screens move
    /// from their parent tab).
    pub fn cycle_screen(&self, delta: isize) -> Screen {
        let len = Screen::TABS.len() as isize;
        let current = self.screen.tab_index() as isize;
        let next = ((current + delta) % len + len) % len;
        Screen::TABS[next as usize]
    }

    pub fn theme_name(&self) -> String {
        let name = self.settings.theme.trim().to_lowercase();
        if THEMES.contains(&name.as_str()) {
            name
        } else {
            "dark".into()
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::domain::Track;
    use std::path::PathBuf;

    pub fn track(title: &str, artist: &str, album: &str, album_artist: &str) -> Track {
        Track {
            path: PathBuf::from(format!("/music/{artist}/{album}/{title}.flac")),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            album_artist: album_artist.into(),
            track_no: None,
            disc_no: None,
            year: Some(2020),
            duration_secs: Some(180),
            sample_rate: Some(44_100),
            bit_depth: Some(16),
            codec: "FLAC".into(),
        }
    }

    pub fn state_with_tracks() -> AppState {
        let tracks = vec![
            track("晴天", "周杰伦", "叶惠美", ""),
            track("稻香", "周杰伦", "魔杰座", ""),
            track("夜曲", "周杰伦", "十一月的萧邦", ""),
            track("平凡之路", "朴树", "猎户星座", "朴树"),
            track("生如夏花", "朴树", "生如夏花", "朴树"),
        ];
        AppState::new(tracks, BTreeSet::new(), Settings::default())
    }

    #[test]
    fn new_state_starts_on_songs_in_normal_mode_with_no_selection_pinned() {
        let state = state_with_tracks();
        assert_eq!(state.screen, Screen::Songs);
        assert_eq!(state.mode, Mode::Normal);
        assert_eq!(state.list_len(), 5);
        assert!(!state.quit);
    }

    #[test]
    fn query_filters_songs_case_insensitively_on_title_artist_album() {
        let mut state = state_with_tracks();
        state.query = "周杰伦".into();
        assert_eq!(state.filtered_indices(), vec![0, 1, 2]);
        state.query = "猎户".into();
        assert_eq!(state.filtered_indices(), vec![3]);
        state.query = "不存在".into();
        assert!(state.filtered_indices().is_empty());
    }

    #[test]
    fn album_rows_group_by_album_artist_and_sort_by_artist_then_album() {
        let state = state_with_tracks();
        let rows = state.album_rows();
        let names: Vec<(&str, &str, usize)> = rows
            .iter()
            .map(|row| (row.artist.as_str(), row.album.as_str(), row.tracks))
            .collect();
        // 朴树 sorts before 周杰伦 by unicode code point; within an artist albums sort by name.
        assert!(names.contains(&("朴树", "猎户星座", 1)));
        assert!(names.contains(&("朴树", "生如夏花", 1)));
        assert!(names.contains(&("周杰伦", "叶惠美", 1)));
        assert_eq!(names.len(), 5);
    }

    #[test]
    fn artist_rows_count_tracks_and_distinct_albums() {
        let state = state_with_tracks();
        let rows = state.artist_rows();
        let zhou = rows.iter().find(|row| row.name == "周杰伦").unwrap();
        assert_eq!(zhou.tracks, 3);
        assert_eq!(zhou.albums, 3);
        let pu = rows.iter().find(|row| row.name == "朴树").unwrap();
        assert_eq!(pu.tracks, 2);
        assert_eq!(pu.albums, 2);
    }

    #[test]
    fn album_drill_down_only_shows_that_album_and_respects_query() {
        let mut state = state_with_tracks();
        state.album_view = Some(("叶惠美".into(), "周杰伦".into()));
        state.screen = Screen::AlbumTracks;
        assert_eq!(state.visible_track_indices(), vec![0]);
        state.query = "稻香".into();
        assert!(state.visible_track_indices().is_empty());
    }

    #[test]
    fn artist_drill_down_shows_that_artist_tracks() {
        let mut state = state_with_tracks();
        state.artist_view = Some("朴树".into());
        state.screen = Screen::ArtistTracks;
        assert_eq!(state.visible_track_indices(), vec![3, 4]);
    }

    #[test]
    fn favorites_view_contains_only_favorited_tracks_and_respects_query() {
        let mut state = state_with_tracks();
        let key = AppState::favorite_key(&state.tracks[1]);
        state.favorites.insert(key);
        state.screen = Screen::Favorites;
        assert_eq!(state.visible_track_indices(), vec![1]);
        state.query = "晴".into();
        assert!(state.visible_track_indices().is_empty());
    }

    #[test]
    fn queue_screen_shows_queue_order_and_ignores_query() {
        let mut state = state_with_tracks();
        state.queue = vec![4, 1];
        state.screen = Screen::Queue;
        state.query = "晴".into();
        assert_eq!(state.visible_track_indices(), vec![4, 1]);
        assert_eq!(state.list_len(), 2);
    }

    #[test]
    fn clamped_sel_never_exceeds_list_len() {
        let mut state = state_with_tracks();
        state.sel_songs = 99;
        assert_eq!(state.clamped_sel(), 4);
        state.query = "夜曲".into();
        assert_eq!(state.clamped_sel(), 0);
    }

    #[test]
    fn selected_track_tracks_cursor_per_screen() {
        let mut state = state_with_tracks();
        state.sel_songs = 2;
        assert_eq!(state.selected_track(), Some(2));
        state.screen = Screen::Albums;
        assert_eq!(state.selected_track(), None);
        state.queue = vec![1, 3];
        state.queue_pos = Some(1);
        state.screen = Screen::NowPlaying;
        assert_eq!(state.selected_track(), Some(3));
        assert_eq!(state.current_track(), Some(3));
    }

    #[test]
    fn cycle_screen_wraps_and_maps_drill_down_screens_to_their_tab() {
        let mut state = state_with_tracks();
        assert_eq!(state.cycle_screen(1), Screen::Albums);
        assert_eq!(state.cycle_screen(-1), Screen::NowPlaying);
        state.screen = Screen::AlbumTracks;
        assert_eq!(state.cycle_screen(1), Screen::Artists);
        state.screen = Screen::NowPlaying;
        assert_eq!(state.cycle_screen(1), Screen::Songs);
        state.screen = Screen::ArtistTracks;
        assert_eq!(state.cycle_screen(-1), Screen::Albums);
    }

    #[test]
    fn settings_rows_cover_the_six_documented_settings() {
        let labels: Vec<&str> = SETTINGS_ROWS.iter().map(|row| row.label()).collect();
        assert_eq!(
            labels,
            vec![
                "音乐目录",
                "音量",
                "随机播放",
                "循环模式",
                "主题",
                "输出设备"
            ]
        );
    }

    #[test]
    fn theme_name_falls_back_to_dark() {
        let mut state = state_with_tracks();
        state.settings.theme = "neon".into();
        assert_eq!(state.theme_name(), "dark");
        state.settings.theme = "MONO".into();
        assert_eq!(state.theme_name(), "mono");
    }

    #[test]
    fn virtual_track_page_matches_full_visible_indices() {
        let mut state = state_with_tracks();
        // A larger list to exercise paging beyond the viewport.
        for index in 0..200 {
            state.tracks.push(track(
                &format!("extra {index}"),
                "周杰伦",
                &format!("专辑 {}", index % 7),
                "",
            ));
        }
        for (screen, query) in [
            (Screen::Songs, ""),
            (Screen::Songs, "周杰伦"),
            (Screen::Favorites, ""),
        ] {
            state.screen = screen;
            state.query = query.into();
            state.favorites = state
                .tracks
                .iter()
                .step_by(3)
                .map(AppState::favorite_key)
                .collect();
            let full = state.visible_track_indices();
            assert_eq!(state.visible_track_count(), full.len());
            for (top, count) in [(0usize, 7usize), (5, 10), (full.len(), 5), (3, 0)] {
                let page = state.visible_track_page(top, count);
                let expected: Vec<usize> = full.iter().skip(top).take(count).copied().collect();
                assert_eq!(page, expected, "top={top} count={count}");
                assert!(page.len() <= count, "virtual page must stay small");
            }
        }
    }
}
