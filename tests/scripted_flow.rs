//! Scripted end-to-end session through keys -> keymap -> update -> render:
//! open -> search -> enqueue -> play -> switch mode (help / now playing /
//! settings) -> quit. The rendered frames are printed so the output can be
//! inspected with `cargo test --test scripted_flow -- --nocapture`.

mod common;

use common::*;
use zmuse::{
    domain::Repeat,
    interaction::{
        action::{Action, Effect},
        key::Key,
        state::{Mode, Screen},
        update::update,
    },
    library,
    player::{PlayerCommand, PlayerSnapshot},
};

#[test]
fn scripted_session_open_search_enqueue_play_modes_and_quit() {
    let mut state = fixture();

    // 1. Start: songs screen, normal mode, everything visible.
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("zmuse"), "frame:\n{frame}");
    assert!(frame.contains("歌曲"), "frame:\n{frame}");
    assert!(frame.contains("[正常]"), "frame:\n{frame}");
    assert!(
        frame.contains("晴天") && frame.contains("平凡之路"),
        "frame:\n{frame}"
    );
    assert!(
        frame.contains("Space 播放/暂停"),
        "hint row generated from keymap:\n{frame}"
    );
    println!("\n===== 1. 启动：歌曲页 · 正常模式 =====\n{frame}");

    // 2. '/' enters search; typing q / n / Space must be text, not shortcuts.
    press(&mut state, Key::Char('/'));
    assert_eq!(state.mode, Mode::Search);
    press(&mut state, Key::Char('q'));
    press(&mut state, Key::Char('n'));
    press(&mut state, Key::Char(' '));
    assert_eq!(state.query, "qn ");
    assert!(!state.quit, "q must not quit while typing");
    assert_eq!(state.queue_pos, None, "Space must not play while typing");
    assert!(state.status.contains("搜索模式"));
    press(&mut state, Key::Ctrl('u'));
    assert!(state.query.is_empty());
    type_text(&mut state, "周杰伦");
    assert_eq!(state.mode, Mode::Search);
    assert_eq!(state.list_len(), 3, "list filters live while typing");
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("[搜索]"), "frame:\n{frame}");
    assert!(frame.contains("/周杰伦"), "frame:\n{frame}");
    assert!(frame.contains("字符 输入搜索词"), "search hint:\n{frame}");
    assert!(!frame.contains("平凡之路"), "filtered out:\n{frame}");
    println!("\n===== 2. 搜索模式：输入“周杰伦”，列表实时过滤 =====\n{frame}");

    // Enter commits the search, keeping the filter; selection starts at 0.
    press(&mut state, Key::Enter);
    assert_eq!(state.mode, Mode::Normal);
    assert_eq!(state.query, "周杰伦");
    assert!(!state.status.contains("无绑定"));

    // 3. 'a' enqueues 晴天, j then a enqueues 稻香; duplicates are reported.
    let effects = press(&mut state, Key::Char('a'));
    assert!(effects.is_empty());
    assert_eq!(state.queue, vec![0]);
    assert!(
        state.status.contains("已加入队列：晴天"),
        "status={}",
        state.status
    );
    press(&mut state, Key::Char('a'));
    assert_eq!(state.queue, vec![0]);
    assert!(
        state.status.contains("已在队列中"),
        "status={}",
        state.status
    );
    press(&mut state, Key::Char('j'));
    press(&mut state, Key::Char('a'));
    assert_eq!(state.queue, vec![0, 1]);
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("过滤:周杰伦"), "frame:\n{frame}");
    println!("\n===== 3. 正常模式：过滤保留，a 入队两首（重复入队有提示）=====\n{frame}");

    // 4. Enter on 稻香 plays from here: queue becomes the visible list.
    let effects = press(&mut state, Key::Enter);
    assert_eq!(state.queue, vec![0, 1, 2]);
    assert_eq!(state.queue_pos, Some(1));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Play { track: 1, .. })),
        "effects={effects:?}"
    );
    assert!(effects
        .iter()
        .any(|e| matches!(e, Effect::LoadLyrics { track: 1 })));
    assert!(
        state.status.contains("正在播放：稻香"),
        "status={}",
        state.status
    );
    assert_eq!(state.screen, Screen::Songs, "playing does not steal focus");

    // Player + lyrics callbacks come back as Events from the engine.
    update(
        &mut state,
        Action::LyricsLoaded {
            track: 1,
            lyrics: library::parse_lrc(
                "[00:00.00]对这个世界如果你有太多的抱怨\n[00:03.00]跌倒了就不敢继续往前走\n",
            ),
        },
    );
    update(
        &mut state,
        Action::PlayerSnapshot(PlayerSnapshot {
            loaded: true,
            playing: true,
            position_ms: 3_500,
            duration_ms: Some(223_000),
            volume: 70,
            error: None,
            finished_seq: 0,
            waveform: vec![20, 60, 100, 40, 80, 30, 55],
        }),
    );
    assert!(state.playback.playing);

    // 5. '?' opens help, which is generated from the binding table.
    press(&mut state, Key::Char('?'));
    assert_eq!(state.mode, Mode::Help);
    let frame = screen_text(&state, 110, 30);
    println!("\n===== 4a. 帮助模式（顶部）：键位表自动生成 =====\n{frame}");
    assert!(frame.contains("键位帮助"), "frame:\n{frame}");
    assert!(frame.contains("任意模式"), "frame:\n{frame}");
    assert!(frame.contains("Ctrl-c"), "frame:\n{frame}");
    assert!(frame.contains("正常模式 · 通用"), "frame:\n{frame}");
    // Jump to the bottom: the remaining auto-generated sections are there.
    press(&mut state, Key::Char('G'));
    let frame = screen_text(&state, 110, 30);
    assert!(frame.contains("搜索模式"), "frame:\n{frame}");
    assert!(frame.contains("可打印字符"), "frame:\n{frame}");
    assert!(frame.contains("帮助模式"), "frame:\n{frame}");
    println!("\n===== 4b. 帮助模式（G 跳到底部）=====\n{frame}");
    press(&mut state, Key::Esc);
    assert_eq!(state.mode, Mode::Normal);
    assert!(
        state.status.contains("已关闭帮助"),
        "status={}",
        state.status
    );

    // 6. '7' switches to Now Playing: title, quality, waveform, lyrics, time.
    press(&mut state, Key::Char('7'));
    assert_eq!(state.screen, Screen::NowPlaying);
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("稻香"), "frame:\n{frame}");
    assert!(frame.contains("FLAC 16bit/44.1kHz"), "frame:\n{frame}");
    assert!(
        frame.contains("对这个世界如果你有太多的抱怨"),
        "lyrics:\n{frame}"
    );
    assert!(frame.contains("00:03 / 03:43"), "time label:\n{frame}");
    assert!(frame.contains("正在播放"), "header:\n{frame}");
    println!("\n===== 5. 正在播放页 =====\n{frame}");

    // 7. Transport and global toggles on the Now Playing page.
    let effects = press(&mut state, Key::Char(' '));
    assert_eq!(effects, vec![Effect::Player(PlayerCommand::Toggle)]);
    assert_eq!(state.status, "已暂停");
    state.playback.playing = true; // pretend the player confirmed
    let effects = press(&mut state, Key::Right);
    assert_eq!(
        effects,
        vec![Effect::Player(PlayerCommand::SeekAbsolute(8_500))],
        "3.5s + 5s"
    );
    assert!(
        state.status.contains("快进 5 秒"),
        "status={}",
        state.status
    );
    press(&mut state, Key::Char('+'));
    assert_eq!(state.settings.volume, 75);
    assert_eq!(state.status, "音量 75%");
    press(&mut state, Key::Char('z'));
    assert!(state.settings.shuffle);
    press(&mut state, Key::Char('r'));
    assert_eq!(state.settings.repeat, Repeat::All);
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("音量 75%"), "footer meta:\n{frame}");
    assert!(frame.contains("随机 开"), "footer meta:\n{frame}");
    assert!(frame.contains("循环 全部循环"), "footer meta:\n{frame}");
    println!("\n===== 6. 正在播放页：快进 5 秒 / 音量 75% / 随机开 / 全部循环 =====\n{frame}");

    // 8. '6' opens Settings; the values changed above are shown there too.
    press(&mut state, Key::Char('6'));
    assert_eq!(state.screen, Screen::Settings);
    let frame = screen_text(&state, 100, 24);
    assert!(frame.contains("设置"), "frame:\n{frame}");
    assert!(frame.contains("75%"), "frame:\n{frame}");
    assert!(frame.contains("全部循环"), "frame:\n{frame}");
    assert!(frame.contains("←/→ 调整"), "settings hint:\n{frame}");
    println!("\n===== 7. 设置页 =====\n{frame}");
    // Enter on row 0 (MusicDir) explains where to edit instead of doing nothing.
    press(&mut state, Key::Char('g'));
    press(&mut state, Key::Enter);
    assert!(
        state.status.contains("config.toml"),
        "status={}",
        state.status
    );

    // 9. 'q' quits and emits the quit effect.
    let effects = press(&mut state, Key::Char('q'));
    assert!(state.quit);
    assert_eq!(effects, vec![Effect::Quit]);
}
