//! Audio engine: decode via symphonia, resample, output via cpal.
//! The cpal stream lives on a dedicated thread (Stream is not Send);
//! everything shared with the async side is plain data behind Arc/atomics.

pub mod decode;

use crate::app::App;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use ting_core::Track;

const RING_FRAMES: usize = 8192;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    One,
    All,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::One,
            RepeatMode::One => RepeatMode::All,
            RepeatMode::All => RepeatMode::Off,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::One => "repeat one",
            RepeatMode::All => "repeat all",
        }
    }
}

#[derive(Clone, Debug)]
pub enum AudioCommand {
    Play(Track),
    PlayPause,
    Next,
    Prev,
    Seek(f64),
    SetVolume(f32),
    AddToQueue(Track),
    Shuffle,
    ToggleMute,
    SetRepeat(RepeatMode),
    /// Move queue row `from` to `to`.
    QueueMove {
        from: usize,
        to: usize,
    },
    /// Remove the queue row at `index` (next slot stays untouched).
    QueueRemove(usize),
    /// Empty the whole queue in one go.
    QueueClear,
    /// Crossfade length between tracks, seconds (0 = off).
    SetCrossfade(u32),
    /// Auto-pause at this UNIX ms timestamp (0 = off).
    SetSleep(u64),
    /// Arm sleep for the end of the current track (value=false disarms).
    SetSleepEnd(bool),
    /// Playback rate: 0.5, 0.75, 1.0, 1.25, 1.5, 2.0.
    SetSpeed(f32),
    /// Switch output device by name; rebuild the stream on next tick.
    SetDevice(Option<String>),
    /// Equalizer preset name.
    SetEq(String),
    /// Smart shuffle: least-recently-played first with a light shake.
    /// The map is track_id -> unix-ms when it was last queued.
    SmartShuffle,
}

#[derive(Clone, Debug, Default)]
pub struct AudioStatus {
    pub now_playing: Option<Track>,
    pub playing: bool,
    pub elapsed_secs: f64,
    pub total_secs: f64,
    pub volume: f32,
    pub muted: bool,
    pub queue: Vec<Track>,
    pub history: Vec<Track>,
    pub spectrum: [f32; 32],
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub sleep_ms: u64,
    /// True when sleep is armed for the end of the current track.
    pub sleep_at_end: bool,
    /// Playback rate multiplier.
    pub speed: f32,
    /// Whether sound is actually reaching an output device.
    pub audible: bool,
}

pub struct LoadedTrack {
    pub track: Track,
    /// Interleaved stereo f32 at the device sample rate.
    pub samples: Arc<Vec<f32>>,
    pub rate: u32,
}

struct Shared {
    cur: Mutex<Option<LoadedTrack>>,
    next: Mutex<Option<LoadedTrack>>,
    queue: Mutex<Vec<Track>>,
    history: Mutex<Vec<Track>>,
    pos: AtomicU64,
    playing: AtomicBool,
    muted: AtomicBool,
    volume: AtomicU32,
    shuffle: AtomicBool,
    repeat: Mutex<RepeatMode>,
    ended: AtomicBool,
    clock: AtomicBool,
    crossfade_secs: AtomicU32,
    /// UNIX milliseconds when playback should auto-pause (0 = off).
    sleep_at_ms: AtomicU64,
    /// Playback rate multiplier stored as f32 bits (1.0 = normal).
    speed: AtomicU32,
    /// Sleep at the end of the current track rather than at a wall-clock time.
    sleep_at_end: AtomicBool,
    device_name: Mutex<Option<String>>,
    /// The output device's real sample rate (Hz) — decode target and
    /// EQ/spectrum math all share it so playback tempo is exact.
    device_rate: AtomicU32,
    rebuild: AtomicBool,
    /// EQ band gains (bass, mid, treble), linear.
    eq_bands: Mutex<(f32, f32, f32)>,
    /// True when sound actually reaches a device; false on silent clock.
    audible: AtomicBool,
    ring: Mutex<Vec<f32>>,
}

impl Shared {
    /// The live device rate; a sane 48 kHz before any stream opens.
    fn rate_hz(&self) -> u32 {
        let r = self.device_rate.load(Ordering::Relaxed);
        if r > 0 {
            r
        } else {
            48_000
        }
    }
    fn volume_f32(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }
    fn set_volume_f32(&self, v: f32) {
        self.volume.store(v.to_bits(), Ordering::Relaxed);
    }
}

#[derive(Debug)]
enum Msg {
    Cmd(AudioCommand),
    Quit,
}

pub fn interp_frame(a: f32, b: f32, frac: f32) -> f32 {
    a + (b - a) * frac.clamp(0.0, 1.0)
}

pub async fn engine_loop(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<AudioCommand>,
    status_tx: tokio::sync::watch::Sender<AudioStatus>,
    initial_volume: f32,
) {
    let shared = Arc::new(Shared {
        cur: Mutex::new(None),
        next: Mutex::new(None),
        queue: Mutex::new(Vec::new()),

        history: Mutex::new(Vec::new()),
        pos: AtomicU64::new(0),
        playing: AtomicBool::new(false),
        muted: AtomicBool::new(false),
        volume: AtomicU32::new(initial_volume.clamp(0.0, 1.0).to_bits()),
        shuffle: AtomicBool::new(false),
        repeat: Mutex::new(RepeatMode::Off),
        ended: AtomicBool::new(false),
        clock: AtomicBool::new(false),
        crossfade_secs: AtomicU32::new(0),
        sleep_at_ms: AtomicU64::new(0),
        speed: AtomicU32::new(1.0f32.to_bits()),
        sleep_at_end: AtomicBool::new(false),
        device_name: Mutex::new(None),
        device_rate: AtomicU32::new(48_000),
        rebuild: AtomicBool::new(false),
        eq_bands: Mutex::new((1.0, 1.0, 1.0)),
        audible: AtomicBool::new(false),
        ring: Mutex::new(Vec::with_capacity(RING_FRAMES * 2)),
    });

    let (msg_tx, msg_rx) = std::sync::mpsc::channel::<Msg>();
    let bridge = msg_tx.clone();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            if bridge.send(Msg::Cmd(cmd)).is_err() {
                break;
            }
        }
        let _ = bridge.send(Msg::Quit);
    });

    let eng_shared = shared.clone();
    std::thread::spawn(move || engine_thread(eng_shared, msg_rx));

    // Status publisher at ~20Hz.
    let pub_shared = shared.clone();
    let mut int = tokio::time::interval(std::time::Duration::from_millis(50));
    loop {
        int.tick().await;
        let status = snapshot(&pub_shared);
        let _ = status_tx.send(status);
    }
}

fn snapshot(shared: &Shared) -> AudioStatus {
    let cur = shared.cur.lock();
    let now_playing = cur.as_ref().map(|l| l.track.clone());
    let frames = cur.as_ref().map(|l| l.samples.len() / 2).unwrap_or(0);
    let rate = cur.as_ref().map(|l| l.rate).unwrap_or(48000);
    drop(cur);
    let pos = shared.pos.load(Ordering::Relaxed).min(frames as u64);
    AudioStatus {
        now_playing,
        playing: shared.playing.load(Ordering::Relaxed),
        elapsed_secs: if rate > 0 {
            pos as f64 / rate as f64
        } else {
            0.0
        },
        total_secs: if rate > 0 {
            frames as f64 / rate as f64
        } else {
            0.0
        },
        volume: shared.volume_f32(),
        muted: shared.muted.load(Ordering::Relaxed),
        queue: shared.queue.lock().clone(),
        history: shared.history.lock().clone(),
        spectrum: spectrum_from_ring(&shared.ring.lock(), rate),
        shuffle: shared.shuffle.load(Ordering::Relaxed),
        repeat: *shared.repeat.lock(),
        sleep_ms: shared.sleep_at_ms.load(Ordering::Relaxed),
        sleep_at_end: shared.sleep_at_end.load(Ordering::Relaxed),
        speed: f32::from_bits(shared.speed.load(Ordering::Relaxed)),
        audible: shared.audible.load(Ordering::Relaxed),
    }
}

/// 32 log-spaced bands from the tail of the ring buffer (mono mix).
/// Exposed for tests that need to verify band placement directly.
pub fn test_spectrum_from_ring(ring: &[f32]) -> [f32; 32] {
    spectrum_from_ring(ring, 48_000)
}

fn spectrum_from_ring(ring: &[f32], rate_u32: u32) -> [f32; 32] {
    let mut out = [0f32; 32];
    let n = ring.len() / 2;
    if n < 256 {
        return out;
    }
    let start = n.saturating_sub(2048);
    let window: Vec<f32> = (start..n)
        .map(|i| (ring[i * 2] + ring[i * 2 + 1]) * 0.5)
        .collect();
    let m = window.len();
    // The analyser runs at the live rate (tempo fix) — never assume 48 kHz.
    let sample_rate = rate_u32.max(1) as f32;
    let f_min = 40.0f32;
    let f_max = (sample_rate / 2.0).min(16_000.0);
    // Bin resolution of the analysis window: bins per Hz. The old code used
    // the frequency in Hz directly as a bin index, which pushed the first
    // band up to ~900 Hz and made bass invisible. Convert properly.
    let bins_per_hz = m as f32 / sample_rate;
    for (b, band) in out.iter_mut().enumerate() {
        let f0 = f_min * (f_max / f_min).powf(b as f32 / 32.0);
        let f1 = f_min * (f_max / f_min).powf((b + 1) as f32 / 32.0);
        let k = (f0 * bins_per_hz).floor() as usize;
        let k_end = ((f1 * bins_per_hz).ceil() as usize).max(k + 1);
        let mut mag = 0f32;
        for kk in k..k_end.min(m / 2) {
            let (mut re, mut im) = (0f32, 0f32);
            let w = 2.0 * std::f32::consts::PI * kk as f32 / m as f32;
            for (i, s) in window.iter().enumerate() {
                let ph = w * i as f32;
                re += s * ph.cos();
                im -= s * ph.sin();
            }
            mag = mag.max(((re * re + im * im).sqrt()) / m as f32);
        }
        let db = 20.0 * (mag.max(1e-6)).log10();
        *band = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    }
    out
}

fn engine_thread(shared: Arc<Shared>, msg_rx: std::sync::mpsc::Receiver<Msg>) {
    // Try a real output stream; if the machine has none, keep running on a
    // software clock so the app still plays, seeks and advances tracks.
    let mut stream = open_stream(&shared).ok();
    shared.audible.store(stream.is_some(), Ordering::Relaxed);
    if stream.is_none() {
        eprintln!("ting audio: no output device; using silent clock");
        shared.clock.store(true, Ordering::Relaxed);
    }
    let mut last_tick = std::time::Instant::now();
    loop {
        match msg_rx.recv_timeout(std::time::Duration::from_millis(40)) {
            Ok(Msg::Quit) => break,
            Ok(Msg::Cmd(cmd)) => apply_cmd(&shared, cmd),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // Device switch: rebuild the stream, keep position and queue.
        if shared.rebuild.swap(false, Ordering::Relaxed) {
            drop(stream.take());
            match open_stream(&shared) {
                Ok(s) => {
                    stream = Some(s);
                    shared.clock.store(false, Ordering::Relaxed);
                    shared.audible.store(true, Ordering::Relaxed);
                }
                Err(e) => {
                    eprintln!("ting audio: device switch failed: {e}");
                    shared.clock.store(true, Ordering::Relaxed);
                    shared.audible.store(false, Ordering::Relaxed);
                }
            }
        }
        // Sleep timer: auto-pause once, then clear.
        let deadline_ms = shared.sleep_at_ms.load(Ordering::Relaxed);
        if deadline_ms > 0 {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if now_ms >= deadline_ms && shared.playing.load(Ordering::Relaxed) {
                shared.playing.store(false, Ordering::Relaxed);
                shared.sleep_at_ms.store(0, Ordering::Relaxed);
            }
        }
        if shared.clock.load(Ordering::Relaxed) {
            tick_silent_clock(&shared, last_tick.elapsed());
        }
        last_tick = std::time::Instant::now();
        drive_advance(&shared);
        preload_next(&shared);
    }
}

/// Advance the play position by wall-clock time when no device consumes
/// samples. Spectrum stays flat (silent), but progress works.
fn tick_silent_clock(shared: &Arc<Shared>, delta: std::time::Duration) {
    if !shared.playing.load(Ordering::Relaxed) {
        return;
    }
    let cur = shared.cur.lock();
    let Some(loaded) = cur.as_ref() else { return };
    let rate = loaded.rate as u64;
    if rate == 0 {
        return;
    }
    let advance = (delta.as_secs_f64() * rate as f64) as u64;
    let total = loaded.samples.len() as u64 / 2;
    let pos = shared.pos.load(Ordering::Relaxed);
    let new_pos = pos.saturating_add(advance);
    if new_pos >= total {
        shared.pos.store(total, Ordering::Relaxed);
        shared.ended.store(true, Ordering::SeqCst);
    } else {
        shared.pos.store(new_pos, Ordering::Relaxed);
    }
}

fn apply_cmd(shared: &Arc<Shared>, cmd: AudioCommand) {
    match cmd {
        AudioCommand::Play(track) => {
            if let Some(loaded) = decode::load_for_at(&track, shared.rate_hz()) {
                push_history(shared, &loaded.track);
                *shared.cur.lock() = Some(loaded);
                shared.pos.store(0, Ordering::Relaxed);
                shared.playing.store(true, Ordering::Relaxed);
            }
        }
        AudioCommand::PlayPause => {
            let playing = !shared.playing.load(Ordering::Relaxed);
            shared.playing.store(playing, Ordering::Relaxed);
        }
        AudioCommand::Next => advance(shared, true),
        AudioCommand::Prev => {
            let mut hist = shared.history.lock();
            if hist.len() >= 2 {
                let keep = hist.len() - 1;
                hist.truncate(keep);
                if let Some(prev) = hist.pop() {
                    drop(hist);
                    push_history(shared, &prev.clone());
                    if let Some(loaded) = decode::load_for_at(&prev, shared.rate_hz()) {
                        *shared.cur.lock() = Some(loaded);
                        shared.pos.store(0, Ordering::Relaxed);
                        shared.playing.store(true, Ordering::Relaxed);
                    }
                }
            } else {
                shared.pos.store(0, Ordering::Relaxed);
            }
        }
        AudioCommand::Seek(secs) => {
            let cur = shared.cur.lock();
            if let Some(l) = cur.as_ref() {
                let frames = (secs.max(0.0) * l.rate as f64) as u64;
                shared
                    .pos
                    .store(frames.min(l.samples.len() as u64 / 2), Ordering::Relaxed);
            }
        }
        AudioCommand::SetVolume(v) => shared.set_volume_f32(v.clamp(0.0, 1.0)),
        AudioCommand::AddToQueue(t) => shared.queue.lock().push(t),
        AudioCommand::Shuffle => {
            let sh = !shared.shuffle.load(Ordering::Relaxed);
            shared.shuffle.store(sh, Ordering::Relaxed);
            if sh {
                let mut q = shared.queue.lock();
                // The explicit deref is required through the MutexGuard;
                // clippy's auto-deref suggestion does not compile here.
                #[allow(clippy::explicit_auto_deref)]
                fastrand::shuffle(&mut *q);
            }
        }
        AudioCommand::ToggleMute => {
            let m = !shared.muted.load(Ordering::Relaxed);
            shared.muted.store(m, Ordering::Relaxed);
        }
        AudioCommand::SetRepeat(mode) => {
            *shared.repeat.lock() = mode;
        }
        AudioCommand::QueueMove { from, to } => {
            let mut q = shared.queue.lock();
            if from < q.len() && to < q.len() {
                let item = q.remove(from);
                q.insert(to, item);
            }
        }
        AudioCommand::QueueRemove(index) => {
            let mut q = shared.queue.lock();
            if index < q.len() {
                q.remove(index);
            }
        }
        AudioCommand::QueueClear => {
            shared.queue.lock().clear();
        }
        AudioCommand::SetCrossfade(secs) => {
            shared.crossfade_secs.store(secs, Ordering::Relaxed);
        }
        AudioCommand::SetSleep(at_ms) => {
            shared.sleep_at_ms.store(at_ms, Ordering::Relaxed);
            if at_ms > 0 {
                shared.sleep_at_end.store(false, Ordering::Relaxed);
            }
        }
        AudioCommand::SetSleepEnd(arm) => {
            shared.sleep_at_end.store(arm, Ordering::Relaxed);
            if arm {
                shared.sleep_at_ms.store(0, Ordering::Relaxed);
            }
        }
        AudioCommand::SetSpeed(speed) => {
            let safe = speed.clamp(0.5, 2.0);
            shared.speed.store(safe.to_bits(), Ordering::Relaxed);
        }
        AudioCommand::SetDevice(name) => {
            if *shared.device_name.lock() != name {
                *shared.device_name.lock() = name;
                shared.rebuild.store(true, Ordering::Relaxed);
            }
        }
        AudioCommand::SetEq(name) => {
            if let Some(p) = ting_core::eq_by_name(&name) {
                *shared.eq_bands.lock() = p.bands();
            }
        }
        AudioCommand::SmartShuffle => {
            // Least recently played first: history is oldest-first, so an
            // early index = long ago; never-played tracks lead the pack.
            // A small jitter keeps it from feeling mechanically sorted.
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let hist = shared.history.lock().clone();
            let mut keyed: Vec<(u64, f32, usize)> = shared
                .queue
                .lock()
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let last = match hist.iter().position(|h| h.id == t.id) {
                        Some(idx) => now_ms - (hist.len() - idx) as u64 * 60_000,
                        None => 0,
                    };
                    let jitter = fastrand::f32() * 900.0;
                    (last.saturating_sub(jitter as u64), jitter, i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
            let mut q = shared.queue.lock();
            let old = q.clone();
            for (slot, k) in keyed.iter().enumerate() {
                q[slot] = old[k.2].clone();
            }
            shared.shuffle.store(true, Ordering::Relaxed);
        }
    }
}

fn push_history(shared: &Arc<Shared>, track: &Track) {
    let mut hist = shared.history.lock();
    hist.retain(|t| t.id != track.id);
    hist.push(track.clone());
    if hist.len() > 200 {
        let drop = hist.len() - 200;
        hist.drain(0..drop);
    }
}

fn advance(shared: &Arc<Shared>, manual: bool) {
    let repeat = *shared.repeat.lock();
    // Repeat-one: rewind the current track instead of moving on.
    if repeat == RepeatMode::One && !manual && shared.cur.lock().is_some() {
        shared.pos.store(0, Ordering::Relaxed);
        shared.playing.store(true, Ordering::Relaxed);
        shared.ended.store(false, Ordering::Relaxed);
        return;
    }
    let next_loaded = shared.next.lock().take();
    let mut queue = shared.queue.lock();
    if queue.is_empty() && repeat == RepeatMode::All && !manual {
        // Repeat-all: refill the queue from history (oldest first).
        let hist = shared.history.lock();
        let start = hist.len().saturating_sub(1);
        for t in hist[..start].iter().rev() {
            queue.push(t.clone());
        }
    }
    let pick = if let Some(loaded) = &next_loaded {
        // The preloaded track stayed visible in the queue; remove that
        // exact row now that it is actually becoming the current track.
        if let Some(pos) = queue.iter().position(|t| t.id == loaded.track.id) {
            queue.remove(pos);
        }
        None
    } else if shared.shuffle.load(Ordering::Relaxed) && !queue.is_empty() {
        let i = fastrand::usize(0..queue.len());
        Some(queue.swap_remove(i))
    } else if !queue.is_empty() {
        Some(queue.remove(0))
    } else {
        None
    };
    let loaded = next_loaded.or_else(|| {
        pick.as_ref()
            .and_then(|t| decode::load_for_at(t, shared.rate_hz()))
    });
    if let Some(loaded) = loaded {
        let _ = manual;
        push_history(shared, &loaded.track);
        *shared.cur.lock() = Some(loaded);
        shared.pos.store(0, Ordering::Relaxed);
        shared.playing.store(true, Ordering::Relaxed);
    } else {
        *shared.cur.lock() = None;
        shared.playing.store(false, Ordering::Relaxed);
    }
    shared.ended.store(false, Ordering::Relaxed);
}

fn drive_advance(shared: &Arc<Shared>) {
    if shared.ended.swap(false, Ordering::SeqCst) {
        if shared.sleep_at_end.swap(false, Ordering::SeqCst) {
            shared.playing.store(false, Ordering::SeqCst);
            return;
        }
        advance(shared, false);
    }
}

fn preload_next(shared: &Arc<Shared>) {
    if shared.next.lock().is_some() {
        return;
    }
    // Keep preloaded rows in the pending queue: the status snapshot (and
    // therefore the Queue panel) is the source of truth for what is lined
    // up. Taking the row out here makes the first add vanish once the
    // engine preloads it. advance() removes the row when it actually plays.
    let first = {
        let queue = shared.queue.lock();
        if queue.is_empty() {
            None
        } else if shared.shuffle.load(Ordering::Relaxed) {
            let idx = fastrand::usize(0..queue.len());
            Some(queue[idx].clone())
        } else {
            Some(queue[0].clone())
        }
    };
    if let Some(t) = first {
        if let Some(loaded) = decode::load_for_at(&t, shared.rate_hz()) {
            *shared.next.lock() = Some(loaded);
        }
    }
}

fn open_stream(shared: &Arc<Shared>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let wanted = shared.device_name.lock().clone();
    let device = match wanted {
        Some(name) => host
            .output_devices()
            .map_err(|e| format!("enumerate: {e}"))?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))
            .ok_or_else(|| format!("device not found: {name}"))?,
        None => host
            .default_output_device()
            .ok_or("no audio output device found")?,
    };
    let cfg = device
        .default_output_config()
        .map_err(|e| format!("audio config: {e}"))?;
    let rate = cfg.sample_rate().0;
    let channels = cfg.channels() as usize;
    // Rate-consistent playback (tempo fix): the device's real rate is
    // the decode target and the rate all math shares — never assume
    // 48 kHz.
    if rate > 0 {
        shared.device_rate.store(rate, Ordering::Relaxed);
    }
    let stream_cfg: cpal::StreamConfig = cfg.into();
    let shared_cb = shared.clone();
    let stream = device
        .build_output_stream(
            &stream_cfg,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                callback(&shared_cb, data, channels);
            },
            |err| eprintln!("ting audio stream error: {err}"),
            None,
        )
        .map_err(|e| format!("open stream: {e}"))?;
    stream.play().map_err(|e| format!("start stream: {e}"))?;
    Ok(stream)
}

fn callback(shared: &Arc<Shared>, data: &mut [f32], channels: usize) {
    let volume = shared.volume_f32();
    let cur = shared.cur.lock();
    let playing = shared.playing.load(Ordering::Relaxed);
    let samples = cur.as_ref().map(|l| l.samples.clone());
    let _cur_frames = cur.as_ref().map(|l| l.samples.len() / 2).unwrap_or(0);
    let cur_rate = cur.as_ref().map(|l| l.rate).unwrap_or(48_000);
    drop(cur);
    // Crossfade source: the preloaded next track, when enabled.
    let fade_secs = shared.crossfade_secs.load(Ordering::Relaxed);
    let next_samples = if fade_secs > 0 {
        shared.next.lock().as_ref().map(|l| l.samples.clone())
    } else {
        None
    };
    let (g_bass, g_mid, g_treble) = *shared.eq_bands.lock();
    // One-pole split coefficients at ~250 Hz / ~4 kHz (48 kHz assumed).
    let a_low = 1.0 - (-2.0 * std::f32::consts::PI * 250.0 / 48000.0).exp();
    let a_high = 1.0 - (-2.0 * std::f32::consts::PI * 4000.0 / 48000.0).exp();
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut hp1 = 0.0f32;
    let mut hp2 = 0.0f32;
    let mut pos = shared.pos.load(Ordering::Relaxed);
    let mut ring = shared.ring.lock();
    ring.clear();
    let mut wrote = 0usize;
    let eq_on =
        (g_bass - 1.0).abs() > 1e-3 || (g_mid - 1.0).abs() > 1e-3 || (g_treble - 1.0).abs() > 1e-3;
    if let (true, Some(s)) = (playing, samples) {
        let frames_total = s.len() / 2;
        let out_frames = data.len() / channels.max(1);
        let fade_frames = if next_samples.is_some() {
            (fade_secs as usize).saturating_mul(cur_rate as usize)
        } else {
            0
        };
        let fade_start = frames_total.saturating_sub(fade_frames);
        let speed = f32::from_bits(shared.speed.load(Ordering::Relaxed)).clamp(0.5, 2.0);
        let mut src_pos = pos as f64;
        let mut i = 0usize;
        while i < out_frames {
            let idx = src_pos as usize;
            if idx >= frames_total {
                shared.ended.store(true, Ordering::SeqCst);
                break;
            }
            let in_fade = fade_frames > 0 && idx >= fade_start;
            // Linear interpolation between adjacent source frames keeps
            // modest speed changes smooth instead of clicking.
            let frac = (src_pos - idx as f64) as f32;
            let lerp = |a: f32, b: f32| interp_frame(a, b, frac);
            let (mut l, mut r) = if idx + 1 < frames_total {
                (
                    lerp(s[idx * 2], s[(idx + 1) * 2]) * volume,
                    lerp(s[idx * 2 + 1], s[(idx + 1) * 2 + 1]) * volume,
                )
            } else {
                (s[idx * 2] * volume, s[idx * 2 + 1] * volume)
            };
            if in_fade {
                let t = (idx - fade_start) as f32 / fade_frames as f32;
                l *= 1.0 - t;
                r *= 1.0 - t;
                if let Some(ns) = &next_samples {
                    let off = idx - fade_start;
                    if (off + 1) * 2 <= ns.len() {
                        l += ns[off * 2] * volume * t;
                        r += ns[off * 2 + 1] * volume * t;
                    }
                }
            }
            if eq_on {
                // Split, gain, recombine. lp = bass, hp = treble, rest = mid.
                lp1 += a_low * (l - lp1);
                lp2 += a_low * (r - lp2);
                hp1 = l - lp1 - (hp1 * a_high);
                hp2 = r - lp2 - (hp2 * a_high);
                let mid_l = l - lp1 - hp1;
                let mid_r = r - lp2 - hp2;
                l = lp1 * g_bass + mid_l * g_mid + hp1 * g_treble;
                r = lp2 * g_bass + mid_r * g_mid + hp2 * g_treble;
            }
            ring.extend_from_slice(&[l, r]);
            match channels {
                1 => data[i] = (l + r) * 0.5,
                2 => {
                    data[i * 2] = l;
                    data[i * 2 + 1] = r;
                }
                n => {
                    for c in 0..n {
                        data[i * n + c] = if c == 0 {
                            l
                        } else if c == 1 {
                            r
                        } else {
                            0.0
                        };
                    }
                }
            }
            src_pos += speed as f64;
            pos = idx as u64;
            i += 1;
            wrote += 1;
        }
        if wrote * channels < data.len() {
            data[wrote * channels..].fill(0.0);
        }
    } else {
        data.fill(0.0);
    }
    shared.pos.store(pos, Ordering::Relaxed);
    if ring.len() > RING_FRAMES * 2 {
        let cut = ring.len() - RING_FRAMES * 2;
        ring.drain(0..cut);
    }
}

// ---- small helpers used by the UI layer ----

pub fn on_status(app: &mut App, status: AudioStatus) {
    let id = status.now_playing.as_ref().map(|t| t.id.clone());
    if app.last_track_id != id {
        app.last_track_id = id;
        if let Some(t) = &status.now_playing {
            app.recent.retain(|r| r.id != t.id);
            app.recent.insert(0, t.clone());
            app.recent.truncate(50);
            // Persist play counts so Top lists survive restarts.
            *app.play_counts.entry(t.id.clone()).or_insert(0) += 1;
            let _ = ting_core::PlayStats::save(&app.play_counts);
            app.scrobbles.push(&t.title, &t.artist, &t.id);
            let _ = app.scrobbles.save();
            // Presence hook when the user configures one.
            if let Some(url) = app.settings.presence_url.clone() {
                if url.starts_with("http") {
                    crate::presence::announce(&url, &t.title, &t.artist, &t.album);
                }
            }
        }
    }
}

pub async fn toggle(app: &App) {
    let _ = app.audio_cmd.send(AudioCommand::PlayPause);
}

pub async fn skip(app: &App) {
    let _ = app.audio_cmd.send(AudioCommand::Next);
}

pub async fn prev(app: &App) {
    let _ = app.audio_cmd.send(AudioCommand::Prev);
}

pub async fn seek_relative(app: &App, delta: f64) {
    let status = app.audio_status.borrow().clone();
    if status.now_playing.is_some() && status.total_secs > 0.0 {
        let target = (status.elapsed_secs + delta).clamp(0.0, status.total_secs);
        let _ = app.audio_cmd.send(AudioCommand::Seek(target));
    }
}

pub async fn set_volume(app: &App, v: f32) {
    let _ = app
        .audio_cmd
        .send(AudioCommand::SetVolume(v.clamp(0.0, 1.0)));
}

pub async fn play(app: &App, track: Track) {
    let _ = app.audio_cmd.send(AudioCommand::Play(track));
}

pub async fn queue_track(app: &App, track: Track) {
    let _ = app.audio_cmd.send(AudioCommand::AddToQueue(track));
}

/// Names of every output device on the default host.
pub fn output_devices() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    cpal::default_host()
        .output_devices()
        .map(|iter| iter.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}
