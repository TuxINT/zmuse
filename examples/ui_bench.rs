//! Frame render timing: median us/frame over several trials at 120x40.
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;
use zmuse::domain::Track;
use zmuse::interaction::state::AppState;
use zmuse::storage::Settings;
use zmuse::ui::render;
use zmuse::ui::theme::Palette;

fn fixture() -> AppState {
    let list: Vec<Track> = (1..=48)
        .map(|index| Track {
            path: PathBuf::from(format!("/music/a/t{index:02}.flac")),
            title: format!("曲目 {index:02}"),
            artist: "周杰伦".into(),
            album: "叶惠美".into(),
            album_artist: String::new(),
            track_no: Some(index as u32),
            disc_no: None,
            year: Some(2003),
            duration_secs: Some(223),
            sample_rate: Some(44_100),
            bit_depth: Some(16),
            codec: "FLAC".into(),
        })
        .collect();
    let mut state = AppState::new(list, BTreeSet::new(), Settings::default());
    state.sel_songs = 10;
    state
}

fn main() {
    let state = fixture();
    let mut terminal = Terminal::new(TestBackend::new(120, 40)).expect("backend");
    let palette = Palette::Dark;
    // warmup
    for _ in 0..100 {
        terminal
            .draw(|frame| render::render(frame, &state, palette))
            .expect("draw");
    }
    let mut trials = Vec::new();
    for _ in 0..5 {
        let frames = 500;
        let start = Instant::now();
        for _ in 0..frames {
            terminal
                .draw(|frame| render::render(frame, &state, palette))
                .expect("draw");
        }
        trials.push(start.elapsed().as_secs_f64() * 1e6 / frames as f64);
    }
    trials.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "120x40 render: median {:.1} us/frame (trials: {:.1}, {:.1}, {:.1}, {:.1}, {:.1})",
        trials[2], trials[0], trials[1], trials[2], trials[3], trials[4]
    );
}
