//! Control socket: a line protocol (`VERB [arg]` -> one JSON line) that lets
//! scripts and agents drive a running zmuse (TUI or daemon). Read-only verbs
//! answer from state; mutating verbs are turned into the same `Action`s the
//! keyboard produces, so both paths share one state machine.

use crate::{
    domain::Repeat,
    engine::LoopEvent,
    interaction::{action::Action, state::AppState},
};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    sync::mpsc::{self, Sender},
    thread,
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlCommand {
    Status,
    List { query: Option<String> },
    Search { query: String },
    Queue,
    Play { target: Option<String> },
    Pause,
    Resume,
    Toggle,
    Stop,
    Next,
    Prev,
    Volume { value: u8 },
    Seek { delta_secs: i64 },
    Shuffle { on: bool },
    Repeat { repeat: Repeat },
    Quit,
}

pub const CLIENT_VERBS: [&str; 16] = [
    "status", "list", "search", "play", "pause", "resume", "toggle", "stop", "next", "prev",
    "queue", "volume", "seek", "shuffle", "repeat", "quit",
];

pub fn is_client_verb(verb: &str) -> bool {
    CLIENT_VERBS.contains(&verb)
}

pub fn parse_line(line: &str) -> Result<ControlCommand, String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("空命令".into());
    }
    let (verb, rest) = match line.split_once(char::is_whitespace) {
        Some((verb, rest)) => (verb, rest.trim()),
        None => (line, ""),
    };
    match verb {
        "status" => Ok(ControlCommand::Status),
        "list" => Ok(ControlCommand::List {
            query: if rest.is_empty() {
                None
            } else {
                Some(rest.to_string())
            },
        }),
        "search" => {
            if rest.is_empty() {
                Err("search 需要关键词".into())
            } else {
                Ok(ControlCommand::Search {
                    query: rest.to_string(),
                })
            }
        }
        "queue" => Ok(ControlCommand::Queue),
        "play" => Ok(ControlCommand::Play {
            target: if rest.is_empty() {
                None
            } else {
                Some(rest.to_string())
            },
        }),
        "pause" => Ok(ControlCommand::Pause),
        "resume" => Ok(ControlCommand::Resume),
        "toggle" => Ok(ControlCommand::Toggle),
        "stop" => Ok(ControlCommand::Stop),
        "next" => Ok(ControlCommand::Next),
        "prev" => Ok(ControlCommand::Prev),
        "volume" => {
            let value: i32 = rest
                .parse()
                .map_err(|_| "volume 需要 0..100 的数字".to_string())?;
            if !(0..=100).contains(&value) {
                return Err("音量范围 0..100".into());
            }
            Ok(ControlCommand::Volume { value: value as u8 })
        }
        "seek" => {
            let delta_secs: i64 = rest
                .parse()
                .map_err(|_| "seek 需要整数秒，例如 +5 或 -5".to_string())?;
            Ok(ControlCommand::Seek { delta_secs })
        }
        "shuffle" => match rest.to_ascii_lowercase().as_str() {
            "on" | "1" | "true" => Ok(ControlCommand::Shuffle { on: true }),
            "off" | "0" | "false" => Ok(ControlCommand::Shuffle { on: false }),
            _ => Err("shuffle 需要 on 或 off".into()),
        },
        "repeat" => match Repeat::parse(rest) {
            Some(repeat) => Ok(ControlCommand::Repeat { repeat }),
            None => Err("repeat 需要 off / all / one".into()),
        },
        "quit" => Ok(ControlCommand::Quit),
        other => Err(format!("未知命令：{other}")),
    }
}

/// Read-only verbs have no `Action`; everything else runs through `update`.
pub fn action_for(command: &ControlCommand) -> Option<Action> {
    match command {
        ControlCommand::Status
        | ControlCommand::List { .. }
        | ControlCommand::Search { .. }
        | ControlCommand::Queue => None,
        ControlCommand::Play { target } => Some(Action::ControlPlay {
            target: target.clone(),
        }),
        ControlCommand::Pause => Some(Action::ControlPause),
        ControlCommand::Resume => Some(Action::ControlResume),
        ControlCommand::Toggle => Some(Action::ControlToggle),
        ControlCommand::Stop => Some(Action::ControlStop),
        ControlCommand::Next => Some(Action::ControlNext),
        ControlCommand::Prev => Some(Action::ControlPrev),
        ControlCommand::Volume { value } => Some(Action::ControlVolume { value: *value }),
        ControlCommand::Seek { delta_secs } => Some(Action::ControlSeek {
            delta_secs: *delta_secs,
        }),
        ControlCommand::Shuffle { on } => Some(Action::ControlShuffle { on: *on }),
        ControlCommand::Repeat { repeat } => Some(Action::ControlRepeat { repeat: *repeat }),
        ControlCommand::Quit => Some(Action::Quit),
    }
}

pub fn status_json(state: &AppState) -> Value {
    let track = state.current_track_ref().map(|track| {
        json!({
            "title": track.title,
            "artist": track.artist_display(),
            "album": track.album_display(),
            "duration_secs": track.duration_secs,
            "quality": track.quality_label(),
            "path": track.path.to_string_lossy(),
        })
    });
    json!({
        "playing": state.playback.playing,
        "loaded": state.playback.loaded,
        "position_ms": state.playback.position_ms,
        "duration_ms": state.playback.duration_ms,
        "volume": state.settings.volume,
        "shuffle": state.settings.shuffle,
        "repeat": state.settings.repeat.as_str(),
        "track": track,
        "queue_index": state.queue_pos,
        "queue_len": state.queue.len(),
        "screen": state.screen.title(),
        "status": state.status,
        "playback_error": state.playback.error,
    })
}

pub fn list_json(state: &AppState, query: Option<&str>) -> Value {
    let needle = query.unwrap_or("").trim().to_lowercase();
    let tracks: Vec<Value> = state
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| {
            needle.is_empty()
                || track.title.to_lowercase().contains(&needle)
                || track.artist.to_lowercase().contains(&needle)
                || track.album.to_lowercase().contains(&needle)
        })
        .map(|(index, track)| {
            json!({
                "n": index + 1,
                "title": track.title,
                "artist": track.artist_display(),
                "album": track.album_display(),
                "duration_secs": track.duration_secs,
                "quality": track.quality_label(),
                "path": track.path.to_string_lossy(),
            })
        })
        .collect();
    json!({"ok": true, "count": tracks.len(), "tracks": tracks})
}

pub fn queue_json(state: &AppState) -> Value {
    let items: Vec<Value> = state
        .queue
        .iter()
        .enumerate()
        .filter_map(|(position, &index)| {
            state.tracks.get(index).map(|track| {
                json!({
                    "queue_index": position,
                    "current": state.queue_pos == Some(position),
                    "n": index + 1,
                    "title": track.title,
                    "artist": track.artist_display(),
                    "path": track.path.to_string_lossy(),
                })
            })
        })
        .collect();
    json!({
        "ok": true,
        "count": items.len(),
        "queue_index": state.queue_pos,
        "playing": state.playback.playing,
        "items": items,
    })
}

fn wrap_with_status(mut body: Value, ok: bool, error: Option<&str>) -> String {
    if let Some(map) = body.as_object_mut() {
        map.insert("ok".into(), json!(ok));
        map.insert("error".into(), json!(error));
        return body.to_string();
    }
    json!({"ok": ok, "error": error, "result": body}).to_string()
}

pub fn reply_read_only(command: &ControlCommand, state: &AppState) -> String {
    match command {
        ControlCommand::Status => wrap_with_status(status_json(state), true, None),
        ControlCommand::List { query } => list_json(state, query.as_deref()).to_string(),
        ControlCommand::Search { query } => list_json(state, Some(query)).to_string(),
        ControlCommand::Queue => queue_json(state).to_string(),
        _ => wrap_with_status(status_json(state), true, None),
    }
}

pub fn reply_after_action(_command: &ControlCommand, state: &AppState) -> String {
    let ok = state.last_action_error.is_none();
    let error = state.last_action_error.clone();
    wrap_with_status(status_json(state), ok, error.as_deref())
}

pub fn socket_path() -> PathBuf {
    crate::storage::config_dir().join("control.sock")
}

/// Bind the control socket and serve clients from background threads. A stale
/// socket file (nobody listening) is replaced; a live instance is reported.
pub fn spawn_server(path: PathBuf, tx: Sender<LoopEvent>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建目录：{error}"))?;
    }
    if path.exists() {
        match UnixStream::connect(&path) {
            Ok(_) => return Err("已有 zmuse 实例占用控制 socket".into()),
            Err(_) => {
                let _ = fs::remove_file(&path);
            }
        }
    }
    let listener = UnixListener::bind(&path)
        .map_err(|error| format!("无法监听 {}：{error}", path.display()))?;
    thread::Builder::new()
        .name("zmuse-control".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let tx = tx.clone();
                let _ = thread::Builder::new()
                    .name("zmuse-control-conn".into())
                    .stack_size(256 * 1024)
                    .spawn(move || handle_client(stream, tx));
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn handle_client(stream: UnixStream, tx: Sender<LoopEvent>) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let response = match parse_line(&line) {
        Err(error) => json!({"ok": false, "error": error}).to_string(),
        Ok(cmd) => {
            let (reply_tx, reply_rx) = mpsc::channel::<String>();
            if tx
                .send(LoopEvent::Control {
                    cmd,
                    reply: reply_tx,
                })
                .is_err()
            {
                json!({"ok": false, "error": "zmuse 主循环已退出"}).to_string()
            } else {
                reply_rx
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap_or_else(|_| json!({"ok": false, "error": "zmuse 响应超时"}).to_string())
            }
        }
    };
    let _ = writer.write_all(response.as_bytes());
    let _ = writer.write_all(b"\n");
    let _ = writer.flush();
}

/// CLI client: connect to the socket, send `verb args...`, print the JSON line.
pub fn run_client(verb: &str, args: &[String]) -> i32 {
    let mut line = verb.to_string();
    if !args.is_empty() {
        line.push(' ');
        line.push_str(&args.join(" "));
    }
    let path = socket_path();
    let Ok(stream) = UnixStream::connect(&path) else {
        eprintln!(
            "zmuse: 连不上控制 socket {}（zmuse 正在运行吗？）",
            path.display()
        );
        return 1;
    };
    let Ok(mut writer) = stream.try_clone() else {
        eprintln!("zmuse: 无法写入控制 socket");
        return 2;
    };
    let mut reader = BufReader::new(stream);
    if let Err(error) = writeln!(writer, "{line}") {
        eprintln!("zmuse: 发送命令失败：{error}");
        return 2;
    }
    let _ = writer.flush();
    let mut response = String::new();
    if reader.read_line(&mut response).is_err() {
        eprintln!("zmuse: 读取回复失败");
        return 2;
    }
    let trimmed = response.trim();
    println!("{trimmed}");
    match serde_json::from_str::<Value>(trimmed) {
        Ok(value) => {
            if value.get("ok").and_then(|v| v.as_bool()).unwrap_or(true) {
                0
            } else {
                1
            }
        }
        Err(_) => 0,
    }
}

/// Small extraction helper used by the tests: is this JSON reply ok?
pub fn reply_ok(reply: &str) -> Option<bool> {
    serde_json::from_str::<Map<String, Value>>(reply)
        .ok()
        .and_then(|map| map.get("ok").and_then(|value| value.as_bool()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interaction::state::AppState;
    use crate::storage::Settings;
    use std::collections::BTreeSet;

    fn state() -> AppState {
        let tracks = vec![
            crate::interaction::state::tests::track("晴天", "周杰伦", "叶惠美", ""),
            crate::interaction::state::tests::track("稻香", "周杰伦", "魔杰座", ""),
            crate::interaction::state::tests::track("平凡之路", "朴树", "猎户星座", "朴树"),
        ];
        AppState::new(tracks, BTreeSet::new(), Settings::default())
    }

    #[test]
    fn parser_accepts_every_documented_verb() {
        assert_eq!(parse_line("status"), Ok(ControlCommand::Status));
        assert_eq!(parse_line("list"), Ok(ControlCommand::List { query: None }));
        assert_eq!(
            parse_line("list 周杰伦"),
            Ok(ControlCommand::List {
                query: Some("周杰伦".into())
            })
        );
        assert_eq!(
            parse_line("search 晴天"),
            Ok(ControlCommand::Search {
                query: "晴天".into()
            })
        );
        assert_eq!(parse_line("queue"), Ok(ControlCommand::Queue));
        assert_eq!(
            parse_line("play 2"),
            Ok(ControlCommand::Play {
                target: Some("2".into())
            })
        );
        assert_eq!(
            parse_line("play"),
            Ok(ControlCommand::Play { target: None })
        );
        assert_eq!(parse_line("pause"), Ok(ControlCommand::Pause));
        assert_eq!(parse_line("resume"), Ok(ControlCommand::Resume));
        assert_eq!(parse_line("toggle"), Ok(ControlCommand::Toggle));
        assert_eq!(parse_line("stop"), Ok(ControlCommand::Stop));
        assert_eq!(parse_line("next"), Ok(ControlCommand::Next));
        assert_eq!(parse_line("prev"), Ok(ControlCommand::Prev));
        assert_eq!(
            parse_line("volume 65"),
            Ok(ControlCommand::Volume { value: 65 })
        );
        assert_eq!(
            parse_line("seek -5"),
            Ok(ControlCommand::Seek { delta_secs: -5 })
        );
        assert_eq!(
            parse_line("shuffle on"),
            Ok(ControlCommand::Shuffle { on: true })
        );
        assert_eq!(
            parse_line("repeat all"),
            Ok(ControlCommand::Repeat {
                repeat: Repeat::All
            })
        );
        assert_eq!(parse_line("quit"), Ok(ControlCommand::Quit));
    }

    #[test]
    fn parser_reports_clear_errors() {
        assert!(parse_line("").unwrap_err().contains("空命令"));
        assert!(parse_line("dance").unwrap_err().contains("未知命令"));
        assert!(parse_line("search").unwrap_err().contains("需要关键词"));
        assert!(parse_line("volume").unwrap_err().contains("0..100"));
        assert!(parse_line("volume 101").unwrap_err().contains("0..100"));
        assert!(parse_line("seek abc").unwrap_err().contains("整数秒"));
        assert!(parse_line("shuffle maybe").unwrap_err().contains("on"));
        assert!(parse_line("repeat sometimes").unwrap_err().contains("off"));
    }

    #[test]
    fn read_only_commands_have_no_action_and_mutating_ones_do() {
        for cmd in [
            ControlCommand::Status,
            ControlCommand::List { query: None },
            ControlCommand::Search { query: "x".into() },
            ControlCommand::Queue,
        ] {
            assert_eq!(action_for(&cmd), None, "{cmd:?}");
        }
        assert_eq!(
            action_for(&ControlCommand::Play {
                target: Some("晴天".into())
            }),
            Some(Action::ControlPlay {
                target: Some("晴天".into())
            })
        );
        assert_eq!(
            action_for(&ControlCommand::Volume { value: 30 }),
            Some(Action::ControlVolume { value: 30 })
        );
        assert_eq!(
            action_for(&ControlCommand::Repeat {
                repeat: Repeat::One
            }),
            Some(Action::ControlRepeat {
                repeat: Repeat::One
            })
        );
        assert_eq!(action_for(&ControlCommand::Quit), Some(Action::Quit));
    }

    #[test]
    fn status_reply_reflects_playing_track_and_settings() {
        let mut state = state();
        state.queue = vec![0, 1];
        state.queue_pos = Some(1);
        state.playback.loaded = true;
        state.playback.playing = true;
        state.playback.position_ms = 12_000;
        state.settings.volume = 55;
        state.settings.shuffle = true;
        state.settings.repeat = Repeat::One;
        let reply = reply_read_only(&ControlCommand::Status, &state);
        assert_eq!(reply_ok(&reply), Some(true));
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["playing"], true);
        assert_eq!(value["volume"], 55);
        assert_eq!(value["shuffle"], true);
        assert_eq!(value["repeat"], "one");
        assert_eq!(value["queue_len"], 2);
        assert_eq!(value["queue_index"], 1);
        assert_eq!(value["track"]["title"], "稻香");
        assert_eq!(value["track"]["quality"], "FLAC 16bit/44.1kHz");
        assert_eq!(value["position_ms"], 12_000);
    }

    #[test]
    fn list_and_search_replies_carry_one_based_numbers() {
        let state = state();
        let reply = reply_read_only(
            &ControlCommand::Search {
                query: "周杰伦".into(),
            },
            &state,
        );
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["count"], 2);
        assert_eq!(value["tracks"][0]["n"], 1);
        assert_eq!(value["tracks"][0]["title"], "晴天");
        assert_eq!(value["tracks"][1]["n"], 2);
        assert_eq!(value["tracks"][1]["title"], "稻香");

        let reply = reply_read_only(
            &ControlCommand::List {
                query: Some("朴树".into()),
            },
            &state,
        );
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["count"], 1);
        assert_eq!(value["tracks"][0]["n"], 3, "n is the 1-based library index");
    }

    #[test]
    fn queue_reply_marks_the_current_entry() {
        let mut state = state();
        state.queue = vec![2, 0];
        state.queue_pos = Some(1);
        state.playback.playing = true;
        let reply = reply_read_only(&ControlCommand::Queue, &state);
        let value: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(value["count"], 2);
        assert_eq!(value["queue_index"], 1);
        assert_eq!(value["items"][0]["current"], false);
        assert_eq!(value["items"][1]["current"], true);
        assert_eq!(value["items"][1]["title"], "晴天");
    }

    #[test]
    fn mutating_reply_reports_ok_and_error_from_state() {
        let mut state = state();
        state.last_action_error = None;
        let reply = reply_after_action(&ControlCommand::Pause, &state);
        assert_eq!(reply_ok(&reply), Some(true));
        assert!(serde_json::from_str::<Value>(&reply).unwrap()["error"].is_null());

        state.last_action_error = Some("没有正在播放的曲目".into());
        let reply = reply_after_action(&ControlCommand::Pause, &state);
        assert_eq!(reply_ok(&reply), Some(false));
        assert_eq!(
            serde_json::from_str::<Value>(&reply).unwrap()["error"],
            "没有正在播放的曲目"
        );
    }

    #[test]
    fn socket_server_round_trips_a_request() {
        let dir = std::env::temp_dir().join(format!("zmuse-ctl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("control.sock");
        let (tx, rx) = mpsc::channel::<LoopEvent>();
        let worker_state = state();
        let worker = thread::spawn(move || {
            if let Ok(LoopEvent::Control { cmd, reply }) = rx.recv() {
                let response = match &cmd {
                    ControlCommand::List { query } => {
                        list_json(&worker_state, query.as_deref()).to_string()
                    }
                    _ => wrap_with_status(status_json(&worker_state), true, None),
                };
                let _ = reply.send(response);
            }
        });
        spawn_server(path.clone(), tx).unwrap();
        let mut stream = UnixStream::connect(&path).unwrap();
        writeln!(stream, "list 周杰伦").unwrap();
        let mut reader = BufReader::new(stream);
        let mut response = String::new();
        reader.read_line(&mut response).unwrap();
        let value: Value = serde_json::from_str(response.trim()).unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["count"], 2);
        assert_eq!(value["tracks"][0]["title"], "晴天");
        worker.join().unwrap();
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn socket_server_rejects_unknown_commands_with_json_error() {
        let dir = std::env::temp_dir().join(format!("zmuse-ctl-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("control.sock");
        let (tx, _rx) = mpsc::channel::<LoopEvent>();
        spawn_server(path.clone(), tx).unwrap();
        let mut stream = UnixStream::connect(&path).unwrap();
        writeln!(stream, "bogus").unwrap();
        let mut reader = BufReader::new(stream);
        let mut response = String::new();
        reader.read_line(&mut response).unwrap();
        let value: Value = serde_json::from_str(response.trim()).unwrap();
        assert_eq!(value["ok"], false);
        assert!(value["error"].as_str().unwrap().contains("未知命令"));
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_client_verb_is_recognised_and_parseable_as_a_command() {
        for verb in CLIENT_VERBS {
            assert!(is_client_verb(verb), "{verb}");
            // Minimal valid argument per verb with required arguments.
            let sample = match verb {
                "search" => "search 晴天",
                "volume" => "volume 50",
                "seek" => "seek +5",
                "shuffle" => "shuffle on",
                "repeat" => "repeat all",
                other => other,
            };
            assert!(parse_line(sample).is_ok(), "sample for {verb}: {sample}");
        }
        assert!(!is_client_verb("daemon"));
        assert!(!is_client_verb("tui"));
    }
}
