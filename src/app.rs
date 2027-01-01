//! Entry point: CLI dispatch, terminal/daemon setup, and the shared engine
//! loop (TUI and daemon run the exact same state machine and control socket).

use crate::{
    control,
    engine::{self, LoopEvent, Runtime},
    interaction::{key::Key, state::AppState},
    library,
    player::Player,
    storage,
    ui::{self, theme::Palette, tui::TuiTerminal},
};
use crossterm::event::{self, Event, KeyEventKind, MouseEventKind};
use std::{
    error::Error,
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

/// 5 redraws/s while something plays; no ticks are drawn while idle/paused.
const TICK: Duration = Duration::from_millis(200);

pub fn run() -> Result<(), Box<dyn Error>> {
    crate::alloc::limit_arenas();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|arg| arg.as_str()) {
        None => run_tui(None),
        Some("tui") => run_tui(args.get(1).map(|arg| arg.as_str())),
        Some("daemon") => run_daemon(args.get(1).map(|arg| arg.as_str())),
        Some("help") | Some("-h") | Some("--help") => {
            print_help();
            Ok(())
        }
        Some("version") | Some("-V") | Some("--version") => {
            println!("zmuse {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(verb) if control::is_client_verb(verb) => {
            std::process::exit(control::run_client(verb, &args[1..]));
        }
        Some(dir) if !dir.starts_with('-') => run_tui(Some(dir)),
        Some(other) => {
            eprintln!("zmuse: 未知参数 {other}（zmuse help 查看用法）");
            std::process::exit(2);
        }
    }
}

struct Setup {
    state: AppState,
    runtime: Runtime,
}

fn init(dir_override: Option<&str>) -> Result<Setup, Box<dyn Error>> {
    let config_dir = storage::config_dir();
    let settings = storage::load_settings_from(&config_dir);
    let first_run = storage::needs_onboarding(&config_dir);
    let scan_dir = dir_override
        .map(PathBuf::from)
        .unwrap_or_else(|| settings.music_dir.clone());
    let favorites = storage::load_favorites_from(&config_dir);
    // A brand-new user may not have ~/Music yet; let the wizard fix the
    // directory instead of failing before it can be shown.
    let tracks = match library::scan(&scan_dir) {
        Ok(tracks) => tracks,
        Err(_) if first_run && dir_override.is_none() => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let mut state = AppState::new(tracks, favorites, settings.clone());
    state.dir_override = dir_override.map(PathBuf::from);
    if first_run && dir_override.is_none() {
        // Mark the draft as in progress; completing the wizard flips this to true.
        let _ = storage::save_onboarding(&config_dir, false);
        state.begin_onboarding();
    }
    let player = Player::spawn(settings.volume, settings.audio_device.clone());
    // The scan's temporary paths/buffers are gone by now; hand the pages back.
    crate::alloc::trim_heap();
    Ok(Setup {
        state,
        runtime: Runtime { player, config_dir },
    })
}

fn run_tui(dir_override: Option<&str>) -> Result<(), Box<dyn Error>> {
    let Setup { mut state, runtime } = init(dir_override)?;
    let mut terminal = ui::tui::enter()?;
    let (tx, rx) = mpsc::channel::<LoopEvent>();

    // Input reader: the only thread that touches stdin. Everything it reads
    // becomes a `LoopEvent::Key`, including unknown keys (so nothing is dropped
    // before the keymap gets to say "unbound").
    let input_tx = tx.clone();
    thread::Builder::new()
        .name("zmuse-input".into())
        .stack_size(256 * 1024)
        .spawn(move || loop {
            match event::read() {
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    if input_tx.send(LoopEvent::Key(Key::from_event(key))).is_err() {
                        break;
                    }
                }
                Ok(Event::Resize(_, _)) => {
                    if input_tx.send(LoopEvent::Resize).is_err() {
                        break;
                    }
                }
                // Mouse wheel is folded into the same Up/Down actions as the
                // keyboard, so lists/overlays scroll identically.
                Ok(Event::Mouse(mouse)) => {
                    if let Some(key) = wheel_key(mouse.kind) {
                        if input_tx.send(LoopEvent::Key(key)).is_err() {
                            break;
                        }
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        })?;

    let socket = control::socket_path();
    if let Err(error) = control::spawn_server(socket.clone(), tx.clone()) {
        eprintln!("zmuse: {error}，继续运行（无外部控制）");
    }

    let result = engine_loop(&mut state, &runtime, &rx, Some(&mut terminal));
    let _ = std::fs::remove_file(&socket);
    ui::tui::leave(&mut terminal);
    result
}

fn run_daemon(dir_override: Option<&str>) -> Result<(), Box<dyn Error>> {
    let Setup { mut state, runtime } = init(dir_override)?;
    if state.onboarding.is_some() {
        return Err("首次使用请先在终端运行 zmuse 完成欢迎配置（daemon 不显示向导）".into());
    }
    let (tx, rx) = mpsc::channel::<LoopEvent>();
    let socket = control::socket_path();
    control::spawn_server(socket.clone(), tx)
        .map_err(|error| -> Box<dyn Error> { error.into() })?;
    println!(
        "zmuse daemon: {} 首曲目，控制 socket {}",
        state.tracks.len(),
        socket.display()
    );
    let result = engine_loop(&mut state, &runtime, &rx, None);
    let _ = std::fs::remove_file(&socket);
    result
}

fn engine_loop(
    state: &mut AppState,
    runtime: &Runtime,
    rx: &mpsc::Receiver<LoopEvent>,
    mut terminal: Option<&mut TuiTerminal>,
) -> Result<(), Box<dyn Error>> {
    let mut last_finished = runtime.player.snapshot().finished_seq;
    let mut needs_draw = terminal.is_some();
    let mut frames_since_trim = 0u32;
    loop {
        if state.quit {
            break;
        }
        // Paint before blocking for the next event: the first frame lands as
        // soon as setup finishes instead of waiting one 200 ms tick.
        if let Some(term) = terminal.as_deref_mut() {
            if needs_draw {
                let palette = Palette::from_name(&state.theme_name());
                term.draw(|frame| ui::render::render(frame, state, palette))?;
                // Rendering allocates short-lived rows/spans. Hand the freed
                // pages back about once per second so the heap does not keep a
                // high-water mark while a track plays for minutes.
                frames_since_trim += 1;
                if frames_since_trim >= 5 {
                    frames_since_trim = 0;
                    crate::alloc::trim_heap();
                }
                // While playing keep one redraw per tick for the progress bar;
                // when idle/paused stop drawing until the next event arrives.
                needs_draw = state.playback.playing;
            }
        }
        match rx.recv_timeout(TICK) {
            Ok(event) => {
                if engine::process_event(state, runtime, event) {
                    needs_draw = true;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if engine::poll_player(state, runtime, &mut last_finished) {
                    needs_draw = true;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

/// Map a terminal mouse wheel notch to the same semantic key as the keyboard
/// (wheel up = ↑, wheel down = ↓), so every list/overlay scrolls identically.
fn wheel_key(kind: MouseEventKind) -> Option<Key> {
    match kind {
        MouseEventKind::ScrollUp => Some(Key::Up),
        MouseEventKind::ScrollDown => Some(Key::Down),
        _ => None,
    }
}

fn print_help() {
    println!(
        "zmuse {} — 低占用本地 Hi-Fi 音乐播放器（TUI + ALSA）

用法：
  zmuse [音乐目录]           启动 TUI（目录默认取配置 music_dir）
  zmuse tui [音乐目录]       同上
  zmuse daemon [音乐目录]    无界面模式（仅音频 + 控制 socket）
  zmuse help | --help        显示本帮助
  zmuse version              显示版本

控制正在运行的 zmuse（TUI 或 daemon，socket ~/.config/zmuse/control.sock）：
  zmuse status                 当前播放状态（JSON）
  zmuse list [关键词]          列出曲库，可按关键词过滤
  zmuse search <关键词>        搜索曲库
  zmuse queue                  查看队列
  zmuse play [序号|关键词]     省略参数=继续/从头播放当前；数字=曲库序号（1 起）；文本=匹配曲目
  zmuse pause | resume | toggle | stop
  zmuse next | prev            切歌
  zmuse seek <±秒>             相对跳转（例：+5 / -5）
  zmuse volume <0-100>         设置音量
  zmuse shuffle on|off         随机播放
  zmuse repeat off|all|one     循环模式
  zmuse quit                   退出正在运行的实例

配置：~/.config/zmuse/config.toml（music_dir / volume / shuffle / repeat / theme / audio_device）
按键：运行后按 ? 查看由键位表自动生成的帮助",
        env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_wheel_maps_to_the_keyboard_scroll_keys() {
        assert_eq!(wheel_key(MouseEventKind::ScrollUp), Some(Key::Up));
        assert_eq!(wheel_key(MouseEventKind::ScrollDown), Some(Key::Down));
        assert_eq!(wheel_key(MouseEventKind::Moved), None);
        assert_eq!(wheel_key(MouseEventKind::ScrollLeft), None);
    }
}
