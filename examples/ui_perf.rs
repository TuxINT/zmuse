//! Repeatable UI micro-benchmark (no external crates).
//!
//! Run: cargo run --release --offline --example ui_bench
//!
//! Reports, for the current TUI implementation:
//!   * 100_000-row library: key -> update -> render-to-backend latency
//!     (median / p95 / max over a fast scroll + jump sequence);
//!   * resize redraw latency at 80x24, 120x40, 200x60;
//!   * one frame render latency on a small 5-track library (baseline floor).

use ratatui::{backend::TestBackend, Terminal};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;
use zmuse::domain::Track;
use zmuse::interaction::key::Key;
use zmuse::interaction::{keymap, state::AppState, update::update};
use zmuse::storage::Settings;
use zmuse::ui::render;
use zmuse::ui::theme::{Capability, Palette, Theme};

fn make_track(index: usize) -> Track {
    Track {
        path: PathBuf::from(format!("/music/artist/album/t{index}.flac")),
        title: format!("曲目 {index:05} 标题"),
        artist: format!("艺人 {}", index % 997),
        album: format!("专辑 {}", index % 433),
        album_artist: String::new(),
        track_no: Some((index % 20 + 1) as u32),
        disc_no: None,
        year: Some(2024),
        duration_secs: Some(180 + (index % 120) as u64),
        sample_rate: Some(44_100),
        bit_depth: Some(16),
        codec: "FLAC".into(),
    }
}

fn state_with(count: usize) -> AppState {
    let tracks: Vec<Track> = (0..count).map(make_track).collect();
    let mut settings = Settings::default();
    settings.music_dir = PathBuf::from("/music");
    AppState::new(tracks, BTreeSet::new(), settings)
}

fn percentiles(mut samples: Vec<f64>) -> (f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len();
    let median = samples[n / 2];
    let p95 = samples[(n * 95 / 100).min(n - 1)];
    let max = samples[n - 1];
    (median, p95, max)
}

fn main() {
    let theme = Theme::with_capability(Palette::Dark, Capability::TrueColor);
    let width = 120u16;
    let height = 40u16;

    // ---- 100k-row scroll latency: key -> update -> draw ----
    let mut state = state_with(100_000);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("backend");
    // Warm up caches / allocations.
    for _ in 0..5 {
        let action = keymap::resolve(state.mode, state.screen, Key::Down);
        update(&mut state, action);
        terminal
            .draw(|frame| render::render_with_theme(frame, &state, &theme))
            .unwrap();
    }
    state.sel_songs = 0;
    let mut samples = Vec::with_capacity(420);
    let mut measure = |state: &mut AppState, key: Key, samples: &mut Vec<f64>| {
        let start = Instant::now();
        let action = keymap::resolve(state.mode, state.screen, key);
        update(state, action);
        terminal
            .draw(|frame| render::render_with_theme(frame, state, &theme))
            .unwrap();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    };
    for _ in 0..200 {
        measure(&mut state, Key::Down, &mut samples);
    }
    for _ in 0..40 {
        measure(&mut state, Key::PageDown, &mut samples);
    }
    for _ in 0..60 {
        measure(&mut state, Key::Up, &mut samples);
    }
    for _ in 0..10 {
        measure(&mut state, Key::Char('g'), &mut samples);
    }
    for _ in 0..10 {
        measure(&mut state, Key::Char('G'), &mut samples);
    }
    for _ in 0..100 {
        measure(&mut state, Key::Down, &mut samples);
    }
    let (med, p95, max) = percentiles(samples);
    println!("scroll_100k_ms median={med:.3} p95={p95:.3} max={max:.3} (n=420, 120x40)");

    // ---- resize redraw latency ----
    for (w, h) in [(80u16, 24u16), (120, 40), (200, 60)] {
        let mut term = Terminal::new(TestBackend::new(w, h)).expect("backend");
        let mut resize_samples = Vec::with_capacity(100);
        for _ in 0..100 {
            let start = Instant::now();
            term.draw(|frame| render::render_with_theme(frame, &state, &theme))
                .unwrap();
            resize_samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let (med, p95, max) = percentiles(resize_samples);
        println!("redraw_{w}x{h}_ms median={med:.3} p95={p95:.3} max={max:.3}");
    }

    // ---- small library frame floor ----
    let small = state_with(5);
    let mut term = Terminal::new(TestBackend::new(width, height)).expect("backend");
    let mut frame_samples = Vec::with_capacity(200);
    for _ in 0..200 {
        let start = Instant::now();
        term.draw(|frame| render::render_with_theme(frame, &small, &theme))
            .unwrap();
        frame_samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let (med, p95, max) = percentiles(frame_samples);
    println!("frame_small_ms median={med:.3} p95={p95:.3} max={max:.3} (120x40)");

    // ---- 100k frame only ----
    let mut frame_samples = Vec::with_capacity(100);
    for _ in 0..100 {
        let start = Instant::now();
        terminal
            .draw(|frame| render::render_with_theme(frame, &state, &theme))
            .unwrap();
        frame_samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let (med, p95, max) = percentiles(frame_samples);
    println!("frame_100k_ms median={med:.3} p95={p95:.3} max={max:.3} (120x40)");
}
