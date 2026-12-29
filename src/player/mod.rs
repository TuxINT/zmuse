//! Audio playback: one worker thread, symphonia decode -> S32_LE PCM -> ALSA.
//!
//! Resource profile:
//! - single process, single audio thread, no external player/daemon;
//! - blocking `writei` paces decoding, so playing costs no busy-wait;
//! - idle and paused states block on the command channel (zero polling);
//! - fixed-size buffers only (no full-track buffering, no cover art in RAM).
//!
//! Quality profile:
//! - lossless decoders (FLAC / ALAC / WAV) and lossy decoders (MP3 / AAC / Vorbis)
//!   via symphonia, no resampling in our code: the PCM stream is opened at the
//!   track's native sample rate and channel count;
//! - output is S32_LE, so 24/32-bit content is never squeezed into 16 bits;
//! - volume is a float gain applied before the single float -> i32 conversion,
//!   with one final clamp (no 8-bit attenuation anywhere).

use alsa::{
    pcm::{Access, Format, HwParams, PCM},
    Direction, ValueOr,
};
use std::{
    collections::VecDeque,
    fs::File,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
};
use symphonia::{
    core::{
        audio::SampleBuffer,
        codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL},
        errors::Error as SymphoniaError,
        formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
        io::MediaSourceStream,
        meta::MetadataOptions,
        probe::Hint,
        units::{Time, TimeBase},
    },
    default::{get_codecs, get_probe},
};

pub const VOLUME_STEP: i32 = 5;
pub const WAVEFORM_LEN: usize = 96;
const PERIOD_FRAMES: u32 = 1024;
const BUFFER_FRAMES: u32 = 4096;
const FLOAT_SCALE: f32 = 2_147_483_520.0; // 2^31 - 128, exactly representable in f32

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerSnapshot {
    pub loaded: bool,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub volume: u8,
    pub error: Option<String>,
    /// Bumped every time a track plays to its natural end.
    pub finished_seq: u64,
    /// Peak per decoded packet, newest last, values 0..=100.
    pub waveform: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCommand {
    Play { path: PathBuf, start_ms: u64 },
    Pause,
    Resume,
    Toggle,
    Stop,
    SeekAbsolute(u64),
    SetVolume(u8),
    Quit,
}

pub struct Player {
    tx: Sender<PlayerCommand>,
    shared: Arc<Mutex<PlayerSnapshot>>,
    handle: Option<JoinHandle<()>>,
}

impl Player {
    pub fn spawn(volume: u8, device: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(PlayerSnapshot {
            volume: volume.min(100),
            ..Default::default()
        }));
        let worker_shared = shared.clone();
        let handle = thread::Builder::new()
            .name("zmuse-audio".into())
            .stack_size(1024 * 1024)
            .spawn(move || worker(rx, worker_shared, device))
            .ok();
        Self { tx, shared, handle }
    }

    pub fn send(&self, command: PlayerCommand) {
        let _ = self.tx.send(command);
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.shared.lock().unwrap().clone()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.tx.send(PlayerCommand::Quit);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

// ---------------------------------------------------------------------------
// Pure DSP helpers (kept outside the thread so they can be unit-tested)
// ---------------------------------------------------------------------------

/// Linear float gain for a 0..=100 volume setting.
pub fn volume_gain(volume: u8) -> f32 {
    volume.min(100) as f32 / 100.0
}

/// Apply gain to one f32 sample and convert to full-range i32 with one clamp.
pub fn sample_to_i32(sample: f32, gain: f32) -> i32 {
    let scaled = sample * gain;
    if scaled >= 1.0 {
        i32::MAX
    } else if scaled <= -1.0 {
        i32::MIN
    } else {
        (scaled * FLOAT_SCALE) as i32
    }
}

/// Peak of a packet mapped to 0..=100 for the waveform display.
pub fn peak_level(samples: &[f32]) -> u8 {
    let peak = samples
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()))
        .clamp(0.0, 1.0);
    (peak * 100.0).round() as u8
}

/// New absolute playback position for a relative seek, clamped to the track.
pub fn seek_target(current_ms: u64, delta_ms: i64, duration_ms: Option<u64>) -> u64 {
    let raw = current_ms as i64 + delta_ms;
    if raw <= 0 {
        return 0;
    }
    let raw = raw as u64;
    match duration_ms {
        Some(duration) if duration > 0 => raw.min(duration),
        _ => raw,
    }
}

pub fn frames_to_ms(frames: u64, rate: u32) -> u64 {
    if rate == 0 {
        0
    } else {
        frames.saturating_mul(1000) / rate as u64
    }
}

pub fn duration_from_frames(frames: Option<u64>, rate: u32) -> Option<u64> {
    match frames {
        Some(frames) if frames > 0 && rate > 0 => Some(frames_to_ms(frames, rate)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Worker thread
// ---------------------------------------------------------------------------

enum Signal {
    Switch(PathBuf),
    Seek {
        path: PathBuf,
        position_ms: u64,
        autoplay: bool,
    },
    Stop,
    Quit,
}

type Job = (PathBuf, u64, bool); // path, start_ms, autoplay

fn worker(rx: Receiver<PlayerCommand>, shared: Arc<Mutex<PlayerSnapshot>>, device: String) {
    let mut volume = shared.lock().unwrap().volume;
    let mut next_job: Option<Job> = None;
    loop {
        let job = match next_job.take() {
            Some(job) => job,
            None => match idle_wait(&rx, &shared, &mut volume) {
                Some(job) => job,
                None => return,
            },
        };
        let (path, start_ms, autoplay) = job;
        match play_track(
            &path,
            start_ms,
            autoplay,
            &rx,
            &shared,
            &device,
            &mut volume,
        ) {
            Signal::Switch(next) => next_job = Some((next, 0, true)),
            Signal::Seek {
                path,
                position_ms,
                autoplay,
            } => next_job = Some((path, position_ms, autoplay)),
            Signal::Stop => {}
            Signal::Quit => return,
        }
    }
}

/// Nothing loaded: block on the command channel. No periodic wakeups.
fn idle_wait(
    rx: &Receiver<PlayerCommand>,
    shared: &Arc<Mutex<PlayerSnapshot>>,
    volume: &mut u8,
) -> Option<Job> {
    loop {
        match rx.recv() {
            Err(_) | Ok(PlayerCommand::Quit) => return None,
            Ok(PlayerCommand::Play { path, start_ms }) => return Some((path, start_ms, true)),
            Ok(PlayerCommand::SetVolume(v)) => {
                let v = v.min(100);
                *volume = v;
                shared.lock().unwrap().volume = v;
            }
            // Transport commands with nothing loaded are acknowledged by the
            // interaction layer, which never lets these reach an idle worker.
            Ok(_) => {}
        }
    }
}

fn play_track(
    path: &Path,
    start_ms: u64,
    autoplay: bool,
    rx: &Receiver<PlayerCommand>,
    shared: &Arc<Mutex<PlayerSnapshot>>,
    device: &str,
    volume: &mut u8,
) -> Signal {
    let mut paused = !autoplay;
    {
        let mut snapshot = shared.lock().unwrap();
        snapshot.loaded = true;
        snapshot.playing = !paused;
        snapshot.position_ms = start_ms;
        snapshot.duration_ms = None;
        snapshot.error = None;
        snapshot.waveform.clear();
    }

    let mut stream = match open_stream(path) {
        Ok(stream) => stream,
        Err(message) => return fail(shared, message),
    };
    let duration_ms = duration_from_frames(stream.total_frames, stream.rate);
    shared.lock().unwrap().duration_ms = duration_ms;

    let pcm = match open_pcm(device, stream.rate, stream.channels) {
        Ok(pcm) => pcm,
        Err(message) => return fail(shared, message),
    };
    let io = match pcm.io_i32() {
        Ok(io) => io,
        Err(error) => return fail(shared, format!("音频输出初始化失败：{error}")),
    };

    // Seek before the first packet when resuming mid-track (Enter on queue,
    // previous command that carried a position, or a paused seek).
    let mut base_ms = 0u64;
    if start_ms > 0 {
        if let Some(actual_ms) = seek_stream(&mut stream, start_ms) {
            base_ms = actual_ms;
        }
    }

    let mut rendered_frames = 0u64;
    let mut waveform: VecDeque<u8> = VecDeque::with_capacity(WAVEFORM_LEN);
    let mut i32_buf: Vec<i32> = Vec::with_capacity(PERIOD_FRAMES as usize * stream.channels);
    let mut sample_buffer: Option<SampleBuffer<f32>> = None;
    let channels = stream.channels.max(1);

    loop {
        // 1. Commands. While paused we block in `recv()`; while playing we only
        //    peek between packets so the ALSA write pace controls CPU usage.
        let command = if paused {
            match rx.recv() {
                Ok(command) => Some(command),
                Err(_) => return Signal::Quit,
            }
        } else {
            rx.try_recv().ok()
        };
        if let Some(command) = command {
            match apply_command(command, path, &mut paused, &pcm, shared, volume) {
                CmdOutcome::Continue => continue,
                CmdOutcome::Signal(signal) => return signal,
            }
        }

        if paused {
            // Still paused with nothing to do; loop back to the blocking recv.
            continue;
        }

        // 2. Decode one packet.
        let packet = match stream.format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(_)) => break, // end of stream
            Err(SymphoniaError::ResetRequired) => continue,
            Err(error) => return fail(shared, format!("读取音频包失败：{error}")),
        };
        if packet.track_id() != stream.track_id {
            continue;
        }
        let decoded = match stream.decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(error) => return fail(shared, format!("解码失败：{error}")),
        };
        let frames_in_packet = decoded.frames();
        if frames_in_packet == 0 {
            continue;
        }
        let spec = *decoded.spec();
        let needed_samples = frames_in_packet * channels;
        let needs_alloc = match &sample_buffer {
            Some(buffer) => buffer.capacity() < needed_samples,
            None => true,
        };
        if needs_alloc {
            // One buffer per track (grown only if a packet is unexpectedly
            // larger): no per-packet allocation churn while decoding.
            let capacity_frames = stream
                .max_frames_per_packet
                .max(frames_in_packet as u64)
                .max(1024);
            sample_buffer = Some(SampleBuffer::<f32>::new(capacity_frames, spec));
        }
        let samples = sample_buffer.as_mut().expect("sample buffer allocated");
        samples.copy_interleaved_ref(decoded);
        let data = samples.samples();
        if data.is_empty() {
            continue;
        }

        // Waveform: one peak per packet, tiny fixed-size ring.
        waveform.push_back(peak_level(data));
        if waveform.len() > WAVEFORM_LEN {
            waveform.pop_front();
        }

        // 3. Gain + convert + write in fixed chunks (bounded memory).
        let gain = volume_gain(*volume);
        let mut written_frames = 0u64;
        for chunk in data.chunks(channels * PERIOD_FRAMES as usize) {
            i32_buf.clear();
            i32_buf.extend(chunk.iter().map(|&sample| sample_to_i32(sample, gain)));
            if let Err(error) = write_all(&io, &pcm, &i32_buf, channels) {
                return fail(shared, format!("写入音频设备失败：{error}"));
            }
            written_frames += (chunk.len() / channels) as u64;
            // Notice a stop/switch/pause command quickly between chunks.
            if let Ok(command) = rx.try_recv() {
                match apply_command(command, path, &mut paused, &pcm, shared, volume) {
                    CmdOutcome::Continue => {
                        // Pause/toggle dropped the PCM inside apply_command:
                        // never keep writing the remaining chunks of this
                        // packet to a dropped device (that returns EBADFD 77).
                        if paused {
                            break;
                        }
                    }
                    CmdOutcome::Signal(signal) => return signal,
                }
            }
        }

        rendered_frames += written_frames;
        let rendered_ms = base_ms + frames_to_ms(rendered_frames, stream.rate);
        // Audible position = rendered minus frames still queued in the device.
        let delay_ms = pcm
            .delay()
            .map(|delay| frames_to_ms(delay as u64, stream.rate))
            .unwrap_or(0);
        {
            let mut snapshot = shared.lock().unwrap();
            snapshot.playing = !paused;
            snapshot.position_ms = rendered_ms.saturating_sub(delay_ms);
            snapshot.waveform.clear();
            snapshot.waveform.extend(waveform.iter().copied());
        }
    }

    // Natural end: drain the device so the tail is not cut, then report it.
    let _ = pcm.drain();
    let end_ms = base_ms + frames_to_ms(rendered_frames, stream.rate);
    {
        let mut snapshot = shared.lock().unwrap();
        snapshot.playing = false;
        snapshot.loaded = false;
        snapshot.position_ms = duration_ms.unwrap_or(end_ms);
        snapshot.finished_seq = snapshot.finished_seq.wrapping_add(1);
    }
    Signal::Stop
}

enum CmdOutcome {
    Continue,
    Signal(Signal),
}

fn apply_command(
    command: PlayerCommand,
    path: &Path,
    paused: &mut bool,
    pcm: &PCM,
    shared: &Arc<Mutex<PlayerSnapshot>>,
    volume: &mut u8,
) -> CmdOutcome {
    match command {
        PlayerCommand::Pause => {
            if !*paused {
                *paused = true;
                let _ = pcm.drop();
                shared.lock().unwrap().playing = false;
            }
            CmdOutcome::Continue
        }
        PlayerCommand::Resume => {
            if *paused {
                *paused = false;
                let _ = pcm.prepare();
                shared.lock().unwrap().playing = true;
            }
            CmdOutcome::Continue
        }
        PlayerCommand::Toggle => {
            if *paused {
                *paused = false;
                let _ = pcm.prepare();
                shared.lock().unwrap().playing = true;
            } else {
                *paused = true;
                let _ = pcm.drop();
                shared.lock().unwrap().playing = false;
            }
            CmdOutcome::Continue
        }
        PlayerCommand::Stop => {
            let _ = pcm.drop();
            {
                let mut snapshot = shared.lock().unwrap();
                snapshot.playing = false;
                snapshot.loaded = false;
            }
            CmdOutcome::Signal(Signal::Stop)
        }
        PlayerCommand::Quit => CmdOutcome::Signal(Signal::Quit),
        PlayerCommand::Play { path: next, .. } => CmdOutcome::Signal(Signal::Switch(next)),
        PlayerCommand::SeekAbsolute(position_ms) => {
            let _ = pcm.drop();
            CmdOutcome::Signal(Signal::Seek {
                path: path.to_path_buf(),
                position_ms,
                autoplay: !*paused,
            })
        }
        PlayerCommand::SetVolume(value) => {
            let value = value.min(100);
            *volume = value;
            shared.lock().unwrap().volume = value;
            CmdOutcome::Continue
        }
    }
}

fn fail(shared: &Arc<Mutex<PlayerSnapshot>>, message: String) -> Signal {
    let mut snapshot = shared.lock().unwrap();
    snapshot.playing = false;
    snapshot.loaded = false;
    snapshot.error = Some(message);
    Signal::Stop
}

// ---------------------------------------------------------------------------
// symphonia + ALSA plumbing
// ---------------------------------------------------------------------------

struct Stream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    rate: u32,
    channels: usize,
    total_frames: Option<u64>,
    max_frames_per_packet: u64,
    time_base: Option<TimeBase>,
}

fn open_stream(path: &Path) -> Result<Stream, String> {
    let file = File::open(path).map_err(|error| format!("无法打开 {}：{error}", path.display()))?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(ext);
    }
    let probed = get_probe()
        .format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|error| format!("无法识别音频格式 {}：{error}", path.display()))?;
    let format = probed.format;
    let (track_id, codec_params) = {
        let track = format
            .default_track()
            .ok_or_else(|| "文件里没有音频轨道".to_string())?;
        (track.id, track.codec_params.clone())
    };
    if codec_params.codec == CODEC_TYPE_NULL {
        return Err("不支持的音频编码".into());
    }
    let rate = codec_params.sample_rate.unwrap_or(44_100).max(1);
    let channels = codec_params
        .channels
        .map(|channels| channels.count())
        .unwrap_or(2)
        .max(1);
    let decoder = get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|error| format!("无法创建解码器：{error}"))?;
    Ok(Stream {
        format,
        decoder,
        track_id,
        rate,
        channels,
        total_frames: codec_params.n_frames,
        max_frames_per_packet: codec_params.max_frames_per_packet.unwrap_or(0),
        time_base: codec_params.time_base,
    })
}

fn seek_stream(stream: &mut Stream, target_ms: u64) -> Option<u64> {
    let time = Time {
        seconds: target_ms / 1000,
        frac: (target_ms % 1000) as f64 / 1000.0,
    };
    let seeked = stream
        .format
        .seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(stream.track_id),
            },
        )
        .ok()?;
    stream.decoder.reset();
    let actual_ms = stream
        .time_base
        .map(|time_base| time_base.calc_time(seeked.actual_ts))
        .map(|time| time.seconds * 1000 + (time.frac * 1000.0) as u64)
        .unwrap_or(target_ms);
    Some(actual_ms)
}

fn open_pcm(device: &str, rate: u32, channels: usize) -> Result<PCM, String> {
    let pcm = PCM::new(device, Direction::Playback, false)
        .map_err(|error| format!("打开音频设备 {device} 失败：{error}"))?;
    {
        let hwp = HwParams::any(&pcm).map_err(|error| format!("查询音频设备失败：{error}"))?;
        hwp.set_access(Access::RWInterleaved)
            .map_err(|error| format!("设置访问模式失败：{error}"))?;
        // S32_LE keeps 24/32-bit material intact; the float -> i32 conversion
        // happens once, after the volume gain.
        hwp.set_format(Format::S32LE)
            .map_err(|error| format!("设备不支持 S32_LE 输出：{error}"))?;
        hwp.set_channels(channels as u32)
            .map_err(|error| format!("设备不支持 {channels} 声道：{error}"))?;
        // Native sample rate: never resample on our side.
        hwp.set_rate(rate, ValueOr::Nearest)
            .map_err(|error| format!("设备不接受采样率 {rate}：{error}"))?;
        hwp.set_period_size(PERIOD_FRAMES as i64, ValueOr::Nearest)
            .map_err(|error| format!("设置 period 失败：{error}"))?;
        hwp.set_buffer_size(BUFFER_FRAMES as i64)
            .map_err(|error| format!("设置 buffer 失败：{error}"))?;
        pcm.hw_params(&hwp)
            .map_err(|error| format!("配置音频设备失败：{error}"))?;
    }
    let _ = pcm.prepare();
    Ok(pcm)
}

fn write_all(
    io: &alsa::pcm::IO<i32>,
    pcm: &PCM,
    buffer: &[i32],
    channels: usize,
) -> Result<(), String> {
    let mut offset = 0usize;
    let mut idle_attempts = 0usize;
    let mut hard_failures = 0usize;
    while offset < buffer.len() {
        match io.writei(&buffer[offset..]) {
            Ok(0) => {
                idle_attempts += 1;
                if idle_attempts > 400 {
                    return Err("音频设备长时间无进展".into());
                }
                let _ = pcm.wait(Some(50));
            }
            Ok(frames_written) => {
                offset = (offset + frames_written * channels).min(buffer.len());
                idle_attempts = 0;
                hard_failures = 0;
            }
            Err(error) => {
                idle_attempts += 1;
                if !recover_write(&pcm, &error) {
                    hard_failures += 1;
                    if hard_failures >= 3 {
                        return Err(write_error_detail(&error));
                    }
                }
                if idle_attempts > 400 {
                    return Err(write_error_detail(&error));
                }
                let _ = pcm.wait(Some(50));
            }
        }
    }
    Ok(())
}

/// Recover the PCM after a failed write.
///
/// `snd_pcm_recover` takes the *negative* ALSA error code (`-EPIPE`, …);
/// `alsa::Error::errno()` returns its absolute value, so pass `-errno`.
/// `snd_pcm_recover` treats a non-negative value as "nothing to do", which
/// used to turn an underrun or a dropped PCM into a long retry loop ending in
/// an `Unknown errno (77)` error. For errors it does not know (e.g. EBADFD),
/// fall back to an explicit `prepare()`.
fn recover_write(pcm: &PCM, error: &alsa::Error) -> bool {
    if error.errno() <= 0 {
        return false;
    }
    if pcm.recover(recover_errno(error), true).is_ok() {
        return true;
    }
    pcm.prepare().is_ok()
}

/// ALSA's `snd_pcm_recover` expects the negative error code returned by the
/// PCM call, while `alsa::Error::errno()` stores its absolute value.
fn recover_errno(error: &alsa::Error) -> i32 {
    -error.errno()
}

/// Human-readable detail for a write failure, keeping the ALSA text too.
fn write_error_detail(error: &alsa::Error) -> String {
    let hint = match error.errno() {
        32 => "EPIPE，音频设备欠载",
        86 => "ESTRPIPE，音频设备被挂起",
        77 => "EBADFD，音频设备状态失效（可能被暂停或重配）",
        19 => "ENODEV，音频设备已断开",
        _ => "ALSA 写入失败",
    };
    format!("{hint}：{error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_gain_is_linear_and_clamped() {
        assert_eq!(volume_gain(0), 0.0);
        assert_eq!(volume_gain(100), 1.0);
        assert_eq!(volume_gain(50), 0.5);
        assert_eq!(volume_gain(200), 1.0);
    }

    #[test]
    fn sample_conversion_is_exact_at_zero_and_full_scale() {
        assert_eq!(sample_to_i32(0.0, 1.0), 0);
        assert_eq!(sample_to_i32(1.0, 1.0), i32::MAX);
        assert_eq!(sample_to_i32(-1.0, 1.0), i32::MIN);
        let half = sample_to_i32(0.5, 1.0);
        assert!((half - i32::MAX / 2).abs() < 1024, "half={half}");
        let neg_half = sample_to_i32(-0.5, 1.0);
        assert!(
            (neg_half - i32::MIN / 2).abs() < 1024,
            "neg_half={neg_half}"
        );
    }

    #[test]
    fn gain_scales_before_conversion_and_clamps_on_overflow() {
        let unity = sample_to_i32(0.5, 1.0);
        let quiet = sample_to_i32(0.5, 0.5);
        assert!((quiet as i64 * 2 - unity as i64).abs() < 2048);
        assert_eq!(sample_to_i32(2.0, 1.0), i32::MAX);
        assert_eq!(sample_to_i32(-2.0, 1.0), i32::MIN);
        assert_eq!(
            sample_to_i32(0.8, 2.0),
            i32::MAX,
            "gain then clamp, never wrap"
        );
        assert_eq!(sample_to_i32(0.5, 0.0), 0);
    }

    #[test]
    fn alsa_write_error_recovery_uses_negative_errno_and_explains_ebadfd() {
        let ebadfd = alsa::Error::new("snd_pcm_writei", 77);
        assert_eq!(recover_errno(&ebadfd), -77);
        let message = write_error_detail(&ebadfd);
        assert!(message.contains("EBADFD"), "{message}");
        let epipe = alsa::Error::new("snd_pcm_writei", 32);
        assert_eq!(recover_errno(&epipe), -32);
        assert!(write_error_detail(&epipe).contains("EPIPE"));
    }

    #[test]
    fn peak_level_maps_amplitude_to_0_100() {
        assert_eq!(peak_level(&[]), 0);
        assert_eq!(peak_level(&[0.0, 0.0, 0.0]), 0);
        assert_eq!(peak_level(&[0.5, -0.25]), 50);
        assert_eq!(peak_level(&[-1.0]), 100);
        assert_eq!(peak_level(&[2.0, -3.0]), 100, "clamped");
    }

    #[test]
    fn seek_target_clamps_to_track_bounds() {
        assert_eq!(seek_target(10_000, -5_000, Some(200_000)), 5_000);
        assert_eq!(seek_target(2_000, -5_000, Some(200_000)), 0);
        assert_eq!(seek_target(198_000, 5_000, Some(200_000)), 200_000);
        assert_eq!(seek_target(5_000, 5_000, None), 10_000);
        assert_eq!(seek_target(0, 5_000, Some(2_000)), 2_000);
    }

    #[test]
    fn frames_and_duration_math_handles_zero_rate() {
        assert_eq!(frames_to_ms(44_100, 44_100), 1_000);
        assert_eq!(frames_to_ms(96_000, 96_000), 1_000);
        assert_eq!(frames_to_ms(10, 0), 0);
        assert_eq!(duration_from_frames(Some(44_100 * 3), 44_100), Some(3_000));
        assert_eq!(duration_from_frames(Some(0), 44_100), None);
        assert_eq!(duration_from_frames(None, 44_100), None);
    }
}
