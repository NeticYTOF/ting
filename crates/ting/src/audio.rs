//! Audio engine: decode via symphonia, resample, output via cpal.
//! The cpal stream lives on a dedicated thread (Stream is not Send);
//! everything shared with the async side is plain data behind Arc/atomics.

pub mod decode;

use crate::app::App;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ting_core::Track;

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
    /// Jump to an absolute position, seconds.
    Seek(f64),
    /// Nudge by a signed number of seconds. Applied to the engine's live
    /// position, so a burst of presses adds up instead of collapsing.
    SeekBy(f64),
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

/// A queue snapshot that costs nothing to copy: the screen takes one every
/// frame, and a queue can hold a whole library. Reads like a `Vec`.
#[derive(Clone, Debug, Default)]
pub struct TrackList(Arc<Vec<Track>>);

impl std::ops::Deref for TrackList {
    type Target = Vec<Track>;
    fn deref(&self) -> &Vec<Track> {
        &self.0
    }
}
impl std::ops::DerefMut for TrackList {
    fn deref_mut(&mut self) -> &mut Vec<Track> {
        Arc::make_mut(&mut self.0)
    }
}
impl FromIterator<Track> for TrackList {
    fn from_iter<I: IntoIterator<Item = Track>>(it: I) -> Self {
        TrackList(Arc::new(it.into_iter().collect()))
    }
}

impl From<Vec<Track>> for TrackList {
    fn from(v: Vec<Track>) -> Self {
        TrackList(Arc::new(v))
    }
}

#[derive(Clone, Debug, Default)]
pub struct AudioStatus {
    pub now_playing: Option<Track>,
    pub playing: bool,
    pub elapsed_secs: f64,
    pub total_secs: f64,
    pub volume: f32,
    pub muted: bool,
    pub queue: TrackList,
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
    /// The last few milliseconds of sound itself, for the oscilloscope.
    pub scope: Vec<f32>,
    /// A chosen track is still being decoded.
    pub loading: bool,
    /// The last thing that went wrong, numbered so each is shown once.
    pub notice: (u64, String),
    /// Bumped whenever the current track or the queue changes.
    pub rev: u64,
}

pub struct LoadedTrack {
    pub track: Track,
    /// Interleaved stereo f32 at `rate`.
    pub samples: Arc<Vec<f32>>,
    pub rate: u32,
}

impl LoadedTrack {
    fn frames(&self) -> usize {
        self.samples.len() / 2
    }
}

/// What the output callback reads: the playing track, the one lined up
/// behind it, and where the needle is. One lock, held only for the length
/// of a callback or a few field writes.
#[derive(Default)]
struct Deck {
    cur: Option<LoadedTrack>,
    next: Option<LoadedTrack>,
    /// Position in frames of the current track's own rate.
    pos: f64,
    /// Where the running crossfade began, when one is running.
    fade_from: Option<f64>,
    /// The callback may roll into `next` on its own (gapless).
    chain: bool,
    /// Repeat-one: loop the current track without a gap.
    loop_one: bool,
    /// The needle jumped: fade in over a few milliseconds, no click.
    jumped: bool,
    /// Finished tracks, freed by the engine and never by the callback.
    retired: Vec<LoadedTrack>,
}

struct Shared {
    deck: Mutex<Deck>,
    queue: Mutex<Vec<Track>>,
    history: Mutex<Vec<Track>>,
    playing: AtomicBool,
    muted: AtomicBool,
    volume: AtomicU32,
    shuffle: AtomicBool,
    repeat: Mutex<RepeatMode>,
    /// The current track ran out with nothing to roll into.
    ended: AtomicBool,
    /// The callback rolled into the preloaded track.
    rolled: AtomicBool,
    crossfade_secs: AtomicU32,
    /// UNIX milliseconds when playback should auto-pause (0 = off).
    sleep_at_ms: AtomicU64,
    /// Playback rate multiplier stored as f32 bits (1.0 = normal).
    speed: AtomicU32,
    /// Sleep at the end of the current track rather than at a wall-clock time.
    sleep_at_end: AtomicBool,
    device_name: Mutex<Option<String>>,
    /// The output device's real sample rate (Hz): the decode target.
    device_rate: AtomicU32,
    rebuild: AtomicBool,
    /// EQ band gains (bass, mid, treble), linear.
    eq_bands: Mutex<(f32, f32, f32)>,
    /// True when sound actually reaches a device; false on silent clock.
    audible: AtomicBool,
    loading: AtomicBool,
    notice: Mutex<(u64, String)>,
    /// Bumped whenever the track, queue or notice changes.
    rev: AtomicU64,
    /// The newest load the listener asked for; older ones give up.
    load_seq: Arc<AtomicU64>,
}

impl Shared {
    fn new(volume: f32) -> Self {
        Shared {
            deck: Mutex::new(Deck {
                retired: Vec::with_capacity(8),
                ..Deck::default()
            }),
            queue: Mutex::new(Vec::new()),
            history: Mutex::new(Vec::new()),
            playing: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            volume: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            shuffle: AtomicBool::new(false),
            repeat: Mutex::new(RepeatMode::Off),
            ended: AtomicBool::new(false),
            rolled: AtomicBool::new(false),
            crossfade_secs: AtomicU32::new(0),
            sleep_at_ms: AtomicU64::new(0),
            speed: AtomicU32::new(1.0f32.to_bits()),
            sleep_at_end: AtomicBool::new(false),
            device_name: Mutex::new(None),
            device_rate: AtomicU32::new(48_000),
            rebuild: AtomicBool::new(false),
            eq_bands: Mutex::new((1.0, 1.0, 1.0)),
            audible: AtomicBool::new(false),
            loading: AtomicBool::new(false),
            notice: Mutex::new((0, String::new())),
            rev: AtomicU64::new(1),
            load_seq: Arc::new(AtomicU64::new(0)),
        }
    }

    /// The live device rate; a sane 48 kHz before any stream opens.
    fn rate_hz(&self) -> u32 {
        match self.device_rate.load(Ordering::Relaxed) {
            0 => 48_000,
            r => r,
        }
    }
    fn speed_f64(&self) -> f64 {
        f32::from_bits(self.speed.load(Ordering::Relaxed)).clamp(0.5, 2.0) as f64
    }
    /// What the listener should hear right now, 0..=1.
    fn target_gain(&self) -> f32 {
        if self.muted.load(Ordering::Relaxed) || !self.playing.load(Ordering::Relaxed) {
            0.0
        } else {
            f32::from_bits(self.volume.load(Ordering::Relaxed))
        }
    }
    fn touch(&self) {
        self.rev.fetch_add(1, Ordering::Relaxed);
    }
    fn say(&self, text: String) {
        let mut n = self.notice.lock();
        *n = (n.0 + 1, text);
        drop(n);
        self.touch();
    }
}

/// Why a track was being decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    /// Start it the moment it is ready.
    Play,
    /// Line it up behind the current track.
    Preload,
}

// A handful a second at most, moved once: the size does not matter.
#[allow(clippy::large_enum_variant)]
enum Msg {
    Cmd(AudioCommand),
    Loaded {
        seq: u64,
        purpose: Purpose,
        track: Track,
        loaded: Option<LoadedTrack>,
    },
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
    let shared = Arc::new(Shared::new(initial_volume));
    let (msg_tx, msg_rx) = std::sync::mpsc::channel::<Msg>();

    let eng_shared = shared.clone();
    let eng_tx = msg_tx.clone();
    std::thread::spawn(move || engine_thread(eng_shared, eng_tx, msg_rx));

    // Both on plain threads: runtime timers can be as coarse as 15.6 ms,
    // which is not enough to feed a 60 fps display evenly.
    std::thread::spawn(move || publish_loop(&shared, &status_tx));

    while let Some(cmd) = rx.recv().await {
        if msg_tx.send(Msg::Cmd(cmd)).is_err() {
            return;
        }
    }
    let _ = msg_tx.send(Msg::Quit);
}

/// Publish about 60 times a second while music moves; stay silent while
/// nothing changes, so an idle player costs nothing.
fn publish_loop(shared: &Shared, status_tx: &tokio::sync::watch::Sender<AudioStatus>) {
    let mut analyser = Analyser::new();
    while !status_tx.is_closed() {
        let playing = shared.playing.load(Ordering::Relaxed);
        status_tx.send_if_modified(|st| refresh_status(shared, st, &mut analyser));
        std::thread::sleep(Duration::from_millis(if playing { 16 } else { 25 }));
    }
}

/// Bring `st` up to date in place; true when anything the UI shows moved.
fn refresh_status(shared: &Shared, st: &mut AudioStatus, analyser: &mut Analyser) -> bool {
    let playing = shared.playing.load(Ordering::Relaxed);
    let rev = shared.rev.load(Ordering::Relaxed);
    let mut changed = false;

    let window = {
        let deck = shared.deck.lock();
        let (elapsed, total) = match deck.cur.as_ref() {
            Some(l) if l.rate > 0 => {
                let rate = l.rate as f64;
                let total = l.frames() as f64;
                (deck.pos.min(total) / rate, total / rate)
            }
            _ => (0.0, 0.0),
        };
        if st.elapsed_secs != elapsed || st.total_secs != total {
            st.elapsed_secs = elapsed;
            st.total_secs = total;
            changed = true;
        }
        if st.rev != rev {
            st.now_playing = deck.cur.as_ref().map(|l| l.track.clone());
        }
        // Analyse the decoded samples at the needle: no copying on the
        // audio thread, and the bars stay alive when muted or silent.
        deck.cur
            .as_ref()
            .filter(|_| playing)
            .map(|l| (l.samples.clone(), deck.pos as usize, l.rate))
    };
    let spectrum = match window {
        Some((samples, pos, rate)) => {
            fill_scope(&mut st.scope, &samples, pos);
            analyser.at(&samples, pos, rate)
        }
        None => {
            st.scope.clear();
            [0.0; 32]
        }
    };
    if st.spectrum != spectrum {
        st.spectrum = spectrum;
        changed = true;
    }
    if st.rev != rev {
        st.queue = shared.queue.lock().clone().into();
        st.notice = shared.notice.lock().clone();
        st.rev = rev;
        changed = true;
    }

    fn put<T: PartialEq>(slot: &mut T, value: T, changed: &mut bool) {
        if *slot != value {
            *slot = value;
            *changed = true;
        }
    }
    let relaxed = Ordering::Relaxed;
    put(&mut st.playing, playing, &mut changed);
    put(&mut st.volume, f32::from_bits(shared.volume.load(relaxed)), &mut changed);
    put(&mut st.muted, shared.muted.load(relaxed), &mut changed);
    put(&mut st.shuffle, shared.shuffle.load(relaxed), &mut changed);
    put(&mut st.repeat, *shared.repeat.lock(), &mut changed);
    put(&mut st.sleep_ms, shared.sleep_at_ms.load(relaxed), &mut changed);
    put(&mut st.sleep_at_end, shared.sleep_at_end.load(relaxed), &mut changed);
    put(&mut st.speed, f32::from_bits(shared.speed.load(relaxed)), &mut changed);
    put(&mut st.audible, shared.audible.load(relaxed), &mut changed);
    put(&mut st.loading, shared.loading.load(relaxed), &mut changed);
    changed
}

/// The waveform just before `pos`, thinned out and started on a rising
/// zero crossing so a steady tone stands still instead of flickering.
fn fill_scope(scope: &mut Vec<f32>, samples: &[f32], pos: usize) {
    const POINTS: usize = 160;
    const STEP: usize = 6;
    scope.clear();
    let end = pos.min(samples.len() / 2);
    let span = POINTS * STEP;
    if end < span * 2 {
        return;
    }
    let mono = |i: usize| (samples[i * 2] + samples[i * 2 + 1]) * 0.5;
    let from = end - span * 2;
    let start = (from + 1..from + span)
        .find(|&i| mono(i - 1) <= 0.0 && mono(i) > 0.0)
        .unwrap_or(from);
    scope.extend((0..POINTS).map(|i| mono(start + i * STEP)));
}

/// 32 log-spaced bands from the tail of an interleaved stereo buffer.
/// Exposed for tests that need to verify band placement directly.
pub fn test_spectrum_from_ring(ring: &[f32]) -> [f32; 32] {
    Analyser::new().at(ring, ring.len() / 2, 48_000)
}

const FFT_SIZE: usize = 4096;

/// Windowed FFT with its tables and scratch space kept between frames.
struct Analyser {
    hann: Vec<f32>,
    /// cos/sin for each step of the largest butterfly.
    twiddle: Vec<(f32, f32)>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Analyser {
    fn new() -> Self {
        let tau = 2.0 * std::f32::consts::PI;
        Analyser {
            hann: (0..FFT_SIZE)
                .map(|i| 0.5 - 0.5 * (tau * i as f32 / FFT_SIZE as f32).cos())
                .collect(),
            twiddle: (0..FFT_SIZE / 2)
                .map(|i| {
                    let a = -tau * i as f32 / FFT_SIZE as f32;
                    (a.cos(), a.sin())
                })
                .collect(),
            re: vec![0.0; FFT_SIZE],
            im: vec![0.0; FFT_SIZE],
        }
    }

    /// Bands for the audio just before frame `pos` of interleaved stereo.
    fn at(&mut self, samples: &[f32], pos: usize, rate: u32) -> [f32; 32] {
        let mut out = [0f32; 32];
        let end = pos.min(samples.len() / 2);
        let have = end.min(FFT_SIZE);
        if have < 256 {
            return out;
        }
        // Stretch the window over what exists, so the first moments of a
        // track (and short buffers) are not cut off by its edge.
        let start = end - have;
        self.im.fill(0.0);
        self.re.fill(0.0);
        for i in 0..have {
            let f = (start + i) * 2;
            let w = self.hann[i * FFT_SIZE / have];
            self.re[i] = (samples[f] + samples[f + 1]) * 0.5 * w;
        }
        self.fft();
        let rate = rate.max(1) as f32;
        let f_min = 40.0f32;
        let f_max = (rate / 2.0).min(16_000.0);
        let bins_per_hz = FFT_SIZE as f32 / rate;
        let half = FFT_SIZE / 2;
        // The window halves the level; undo that along with the length.
        let scale = 2.0 / have as f32;
        let mag = |k: usize| {
            let k = k.min(half - 1);
            (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() * scale
        };
        for (b, band) in out.iter_mut().enumerate() {
            let edge = |x: f32| f_min * (f_max / f_min).powf(x / 32.0) * bins_per_hz;
            let (k0, k1) = (edge(b as f32), edge(b as f32 + 1.0));
            // Bass bands are narrower than one bin: read between bins so
            // neighbours differ smoothly instead of moving in lockstep.
            let mid = (k0 + k1) * 0.5;
            let lo = mid.floor();
            let mut m = interp_frame(mag(lo as usize), mag(lo as usize + 1), mid - lo);
            for k in k0.ceil() as usize..k1.ceil() as usize {
                m = m.max(mag(k));
            }
            // Music thins out toward the top; a gentle tilt keeps the
            // whole width moving instead of only the left third.
            let db = 20.0 * m.max(1e-6).log10() + b as f32 * 0.4;
            *band = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
        }
        out
    }

    /// In-place radix-2 FFT of `re`/`im`.
    fn fft(&mut self) {
        let n = FFT_SIZE;
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for base in (0..n).step_by(len) {
                for k in 0..half {
                    let (c, s) = self.twiddle[k * step];
                    let (a, b) = (base + k, base + k + half);
                    let tr = self.re[b] * c - self.im[b] * s;
                    let ti = self.re[b] * s + self.im[b] * c;
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
            }
            len *= 2;
        }
    }
}

/// The engine thread's own bookkeeping.
struct Engine {
    shared: Arc<Shared>,
    tx: std::sync::mpsc::Sender<Msg>,
    /// Queue head being decoded in the background, by id.
    preloading: Option<String>,
    /// Unplayable tracks skipped in a row; stops a folder of broken files
    /// from spinning forever on repeat-all.
    misses: usize,
}

fn engine_thread(
    shared: Arc<Shared>,
    tx: std::sync::mpsc::Sender<Msg>,
    msg_rx: std::sync::mpsc::Receiver<Msg>,
) {
    // Try a real output stream; if the machine has none, keep running on a
    // software clock so the app still plays, seeks and advances tracks.
    let mut stream = connect(&shared);
    let mut retry_at = Instant::now() + Duration::from_secs(5);
    let mut engine = Engine {
        shared: shared.clone(),
        tx,
        preloading: None,
        misses: 0,
    };
    let mut silent_dsp = Dsp::default();
    let mut scratch: Vec<f32> = Vec::new();
    let mut last_tick = Instant::now();
    loop {
        // Fine-grained on the silent clock, so progress still glides.
        let wait = if stream.is_none() && shared.playing.load(Ordering::Relaxed) {
            10
        } else {
            30
        };
        match msg_rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(Msg::Quit) => break,
            Ok(Msg::Cmd(cmd)) => engine.apply(cmd),
            Ok(Msg::Loaded {
                seq,
                purpose,
                track,
                loaded,
            }) => engine.loaded(seq, purpose, track, loaded),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // Device switch, or the device went away (headphones unplugged):
        // rebuild the stream, keeping position and queue.
        let lost = shared.rebuild.swap(false, Ordering::Relaxed);
        if lost || (stream.is_none() && Instant::now() >= retry_at) {
            drop(stream.take());
            stream = connect(&shared);
            retry_at = Instant::now() + Duration::from_secs(5);
        }
        engine.check_sleep();
        // Nothing consumes samples without a device: run the very same
        // mixer against the wall clock and throw the sound away.
        let elapsed = last_tick.elapsed();
        last_tick = Instant::now();
        if stream.is_none() {
            let frames = (elapsed.as_secs_f64().min(1.0) * shared.rate_hz() as f64) as usize;
            scratch.resize(frames * 2, 0.0);
            render(&shared, &mut silent_dsp, &mut scratch, 2, shared.rate_hz());
        }
        engine.follow_deck();
        engine.preload();
        // Free finished tracks here, outside the audio callback.
        // Draining keeps the list's memory, so the callback never allocates.
        #[allow(clippy::drain_collect)]
        let done: Vec<LoadedTrack> = shared.deck.lock().retired.drain(..).collect();
        drop(done);
    }
    // Leaving: silence the stream before it is torn down.
    shared.playing.store(false, Ordering::Relaxed);
}

/// Open the wanted device, falling back to the system default.
fn connect(shared: &Arc<Shared>) -> Option<cpal::Stream> {
    let wanted = shared.device_name.lock().clone();
    let mut opened = open_stream(shared, wanted.as_deref());
    if let (Err(e), Some(name)) = (&opened, &wanted) {
        crate::log(&format!("audio: {name}: {e}; using the default device"));
        opened = open_stream(shared, None);
        if opened.is_ok() {
            shared.say(format!("{name} is not available — using the default output"));
            *shared.device_name.lock() = None;
        }
    }
    shared.audible.store(opened.is_ok(), Ordering::Relaxed);
    opened
        .map_err(|e| crate::log(&format!("audio: no output ({e}); using the silent clock")))
        .ok()
}

impl Engine {
    fn apply(&mut self, cmd: AudioCommand) {
        let shared = self.shared.clone();
        match cmd {
            AudioCommand::Play(track) => {
                self.misses = 0;
                self.load(track, Purpose::Play);
            }
            AudioCommand::PlayPause => {
                if shared.deck.lock().cur.is_some() {
                    shared.playing.fetch_xor(true, Ordering::Relaxed);
                } else if !shared.queue.lock().is_empty() {
                    self.advance(true);
                }
            }
            AudioCommand::Next => {
                self.misses = 0;
                self.advance(true);
            }
            AudioCommand::Prev => self.previous(),
            AudioCommand::Seek(secs) => seek_to(&shared, |_| secs),
            AudioCommand::SeekBy(delta) => seek_to(&shared, |now| now + delta),
            AudioCommand::SetVolume(v) => {
                if v.is_finite() {
                    shared
                        .volume
                        .store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                }
            }
            AudioCommand::AddToQueue(t) => {
                shared.queue.lock().push(t);
                shared.touch();
            }
            AudioCommand::Shuffle => {
                let on = !shared.shuffle.fetch_xor(true, Ordering::Relaxed);
                if on {
                    fastrand::shuffle(&mut shared.queue.lock()[..]);
                    shared.touch();
                }
            }
            AudioCommand::ToggleMute => {
                shared.muted.fetch_xor(true, Ordering::Relaxed);
            }
            AudioCommand::SetRepeat(mode) => *shared.repeat.lock() = mode,
            AudioCommand::QueueMove { from, to } => {
                let mut q = shared.queue.lock();
                if from < q.len() && to < q.len() {
                    let item = q.remove(from);
                    q.insert(to, item);
                }
                drop(q);
                shared.touch();
            }
            AudioCommand::QueueRemove(index) => {
                let mut q = shared.queue.lock();
                if index < q.len() {
                    q.remove(index);
                }
                drop(q);
                shared.touch();
            }
            AudioCommand::QueueClear => {
                shared.queue.lock().clear();
                shared.touch();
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
                if speed.is_finite() {
                    shared
                        .speed
                        .store(speed.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
                }
            }
            AudioCommand::SetDevice(name) => {
                let mut current = shared.device_name.lock();
                if *current != name {
                    *current = name;
                    shared.rebuild.store(true, Ordering::Relaxed);
                }
            }
            AudioCommand::SetEq(name) => {
                if let Some(p) = ting_core::eq_by_name(&name) {
                    *shared.eq_bands.lock() = p.bands();
                }
            }
            AudioCommand::SmartShuffle => self.smart_shuffle(),
        }
    }

    /// Least recently played first: history is oldest-first, so an early
    /// index means long ago, and never-played tracks lead the pack. A
    /// little jitter keeps it from feeling mechanically sorted.
    fn smart_shuffle(&self) {
        let shared = &self.shared;
        let hist = shared.history.lock().clone();
        let mut q = shared.queue.lock();
        let mut keyed: Vec<(f32, Track)> = q
            .drain(..)
            .map(|t| {
                let last = hist
                    .iter()
                    .position(|h| h.id == t.id)
                    .map_or(0.0, |i| (i + 2) as f32);
                (last + fastrand::f32() * 1.5, t)
            })
            .collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
        q.extend(keyed.into_iter().map(|(_, t)| t));
        drop(q);
        shared.shuffle.store(true, Ordering::Relaxed);
        shared.touch();
    }

    /// Decode on a thread of its own: a long file must never hold up
    /// pause, seek or volume.
    fn load(&mut self, track: Track, purpose: Purpose) {
        let shared = &self.shared;
        let seq = match purpose {
            Purpose::Play => {
                shared.loading.store(true, Ordering::Relaxed);
                shared.load_seq.fetch_add(1, Ordering::SeqCst) + 1
            }
            Purpose::Preload => {
                self.preloading = Some(track.id.clone());
                0
            }
        };
        let tx = self.tx.clone();
        let rate = shared.rate_hz();
        let latest = shared.load_seq.clone();
        std::thread::spawn(move || {
            // A newer pick makes this one pointless: stop decoding it.
            let stale = || purpose == Purpose::Play && latest.load(Ordering::SeqCst) != seq;
            let loaded = decode::load_unless(&track, rate, &stale);
            let _ = tx.send(Msg::Loaded {
                seq,
                purpose,
                track,
                loaded,
            });
        });
    }

    fn loaded(&mut self, seq: u64, purpose: Purpose, track: Track, loaded: Option<LoadedTrack>) {
        let shared = self.shared.clone();
        match purpose {
            Purpose::Play => {
                if seq != shared.load_seq.load(Ordering::SeqCst) {
                    return;
                }
                shared.loading.store(false, Ordering::Relaxed);
                match loaded {
                    Some(l) => self.start(l),
                    None => {
                        shared.say(format!("Can't play {} — skipping it", track.title));
                        self.misses += 1;
                        // Something is still playing: leave it alone.
                        let idle = {
                            let d = shared.deck.lock();
                            match &d.cur {
                                None => true,
                                Some(l) => d.pos >= l.frames() as f64,
                            }
                        };
                        if idle && self.misses <= 25 {
                            self.advance(false);
                        }
                    }
                }
            }
            Purpose::Preload => {
                if self.preloading.as_deref() == Some(track.id.as_str()) {
                    self.preloading = None;
                }
                let mut q = shared.queue.lock();
                if q.first().map(|t| &t.id) != Some(&track.id) {
                    return; // the queue moved on while this was decoding
                }
                match loaded {
                    Some(l) => shared.deck.lock().next = Some(l),
                    None => {
                        q.remove(0);
                        drop(q);
                        shared.say(format!("Can't play {} — skipping it", track.title));
                    }
                }
            }
        }
    }

    /// Put a decoded track on the deck and play it from the top.
    fn start(&mut self, loaded: LoadedTrack) {
        let shared = &self.shared;
        self.misses = 0;
        push_history(shared, &loaded.track);
        let mut deck = shared.deck.lock();
        if let Some(old) = deck.cur.replace(loaded) {
            deck.retired.push(old);
        }
        deck.pos = 0.0;
        deck.fade_from = None;
        deck.jumped = true;
        shared.ended.store(false, Ordering::SeqCst);
        drop(deck);
        shared.playing.store(true, Ordering::Relaxed);
        shared.touch();
    }

    /// Move on to whatever is lined up.
    fn advance(&mut self, manual: bool) {
        let shared = self.shared.clone();
        let repeat = *shared.repeat.lock();
        shared.ended.store(false, Ordering::SeqCst);
        let mut queue = shared.queue.lock();
        if queue.is_empty() && repeat == RepeatMode::All {
            // Go round again in the order things were played. The track
            // that just finished is newest, so it comes last.
            queue.extend(shared.history.lock().iter().cloned());
        }
        if queue.is_empty() {
            drop(queue);
            let mut deck = shared.deck.lock();
            if let Some(old) = deck.cur.take() {
                deck.retired.push(old);
            }
            deck.next = None;
            drop(deck);
            // Whatever was still loading is no longer wanted either.
            if manual {
                shared.load_seq.fetch_add(1, Ordering::SeqCst);
                shared.loading.store(false, Ordering::Relaxed);
            }
            shared.playing.store(false, Ordering::Relaxed);
            shared.touch();
            return;
        }
        let pick = queue.remove(0);
        drop(queue);
        shared.touch();
        let ready = {
            let mut deck = shared.deck.lock();
            match deck.next.take() {
                Some(n) if n.track.id == pick.id => Some(n),
                _ => None,
            }
        };
        match ready {
            Some(n) => {
                shared.load_seq.fetch_add(1, Ordering::SeqCst);
                shared.loading.store(false, Ordering::Relaxed);
                self.start(n);
            }
            None => self.load(pick, Purpose::Play),
        }
    }

    /// Back to the top of a track that is well under way, otherwise the
    /// one before it.
    fn previous(&mut self) {
        let shared = self.shared.clone();
        let elapsed = {
            let d = shared.deck.lock();
            d.cur.as_ref().map(|l| d.pos / l.rate.max(1) as f64)
        };
        let mut hist = shared.history.lock();
        // With nothing on the deck the newest entry is itself "previous".
        let back = if elapsed.is_some() { 2 } else { 1 };
        if elapsed.unwrap_or(0.0) > 3.0 || hist.len() < back {
            drop(hist);
            seek_to(&shared, |_| 0.0);
            return;
        }
        let keep = hist.len() - back;
        let prev = hist[keep].clone();
        hist.truncate(keep);
        drop(hist);
        self.load(prev, Purpose::Play);
    }

    /// Sleep timer: auto-pause once, then clear.
    fn check_sleep(&self) {
        let deadline = self.shared.sleep_at_ms.load(Ordering::Relaxed);
        if deadline == 0 {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if now >= deadline {
            // Cleared even when already paused, or the next press of play
            // would be cut off straight away.
            self.shared.sleep_at_ms.store(0, Ordering::Relaxed);
            self.shared.playing.store(false, Ordering::Relaxed);
        }
    }

    /// Catch up with what the callback did, and tell it what it may do.
    fn follow_deck(&mut self) {
        let shared = self.shared.clone();
        if shared.rolled.swap(false, Ordering::SeqCst) {
            let track = shared.deck.lock().cur.as_ref().map(|l| l.track.clone());
            if let Some(track) = track {
                let mut q = shared.queue.lock();
                if let Some(i) = q.iter().position(|t| t.id == track.id) {
                    q.remove(i);
                }
                drop(q);
                push_history(&shared, &track);
                shared.touch();
            }
        }
        if shared.ended.swap(false, Ordering::SeqCst) {
            if shared.sleep_at_end.swap(false, Ordering::SeqCst) {
                shared.playing.store(false, Ordering::SeqCst);
            } else if !shared.loading.load(Ordering::Relaxed) {
                self.advance(false);
            }
        }
        let repeat_one = *shared.repeat.lock() == RepeatMode::One;
        let sleeping = shared.sleep_at_end.load(Ordering::Relaxed);
        let mut deck = shared.deck.lock();
        deck.loop_one = repeat_one && !sleeping;
        deck.chain = !repeat_one && !sleeping;
    }

    /// Keep the head of the queue decoded and ready. Its row stays in the
    /// queue, which is what the panel shows, until it really plays.
    fn preload(&mut self) {
        let shared = self.shared.clone();
        let head = shared.queue.lock().first().cloned();
        {
            let mut deck = shared.deck.lock();
            // Removed, reordered or cleared: what was lined up is stale.
            if deck.next.is_some()
                && deck.next.as_ref().map(|l| &l.track.id) != head.as_ref().map(|t| &t.id)
            {
                deck.fade_from = None;
                if let Some(old) = deck.next.take() {
                    deck.retired.push(old);
                }
            }
            if deck.next.is_some() {
                return;
            }
        }
        if let (Some(t), None) = (head, &self.preloading) {
            self.load(t, Purpose::Preload);
        }
    }
}

/// Move the needle: `f` maps the current second to the wanted one.
fn seek_to(shared: &Shared, f: impl Fn(f64) -> f64) {
    let mut deck = shared.deck.lock();
    let Some((rate, frames)) = deck.cur.as_ref().map(|l| (l.rate as f64, l.frames())) else {
        return;
    };
    let secs = f(deck.pos / rate.max(1.0));
    if secs.is_finite() {
        deck.pos = (secs.max(0.0) * rate).min(frames as f64);
        deck.fade_from = None;
        deck.jumped = true;
    }
}

fn push_history(shared: &Shared, track: &Track) {
    let mut hist = shared.history.lock();
    hist.retain(|t| t.id != track.id);
    hist.push(track.clone());
    if hist.len() > 200 {
        let drop = hist.len() - 200;
        hist.drain(0..drop);
    }
}

fn open_stream(shared: &Arc<Shared>, wanted: Option<&str>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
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
    let format = cfg.sample_format();
    let cfg: cpal::StreamConfig = cfg.into();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(shared, &device, &cfg),
        cpal::SampleFormat::I16 => build::<i16>(shared, &device, &cfg),
        cpal::SampleFormat::U16 => build::<u16>(shared, &device, &cfg),
        cpal::SampleFormat::I32 => build::<i32>(shared, &device, &cfg),
        // Let the backend have a go at converting anything rarer.
        _ => build::<f32>(shared, &device, &cfg),
    }?;
    stream.play().map_err(|e| format!("start stream: {e}"))?;
    if rate > 0 {
        shared.device_rate.store(rate, Ordering::Relaxed);
    }
    Ok(stream)
}

fn build<T>(
    shared: &Arc<Shared>,
    device: &cpal::Device,
    cfg: &cpal::StreamConfig,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;
    let channels = cfg.channels as usize;
    let rate = cfg.sample_rate.0;
    let shared_cb = shared.clone();
    let shared_err = shared.clone();
    let mut dsp = Dsp::default();
    let mut mix: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            cfg,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                mix.resize(data.len(), 0.0);
                render(&shared_cb, &mut dsp, &mut mix, channels, rate);
                for (out, s) in data.iter_mut().zip(&mix) {
                    *out = T::from_sample(*s);
                }
            },
            move |err| {
                crate::log(&format!("audio stream: {err}"));
                shared_err.rebuild.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| format!("open stream: {e}"))
}

/// Filter and gain memory that has to survive from one callback to the
/// next; starting over each time is audible as a buzz.
#[derive(Default)]
struct Dsp {
    low: [f32; 2],
    high: [f32; 2],
    /// Gain actually applied, gliding toward the wanted one.
    gain: f32,
}

/// Interleaved stereo frame at a fractional position (linear).
fn frame_at(s: &[f32], pos: f64) -> (f32, f32) {
    let i = pos as usize;
    let last = s.len() / 2 - 1;
    if i >= last {
        return (s[last * 2], s[last * 2 + 1]);
    }
    let frac = (pos - i as f64) as f32;
    (
        interp_frame(s[i * 2], s[i * 2 + 2], frac),
        interp_frame(s[i * 2 + 1], s[i * 2 + 3], frac),
    )
}

/// Fill `data` with the next stretch of audio and move the needle.
fn render(shared: &Shared, dsp: &mut Dsp, data: &mut [f32], channels: usize, out_rate: u32) {
    let channels = channels.max(1);
    let out_rate = out_rate.max(1) as f32;
    let target = shared.target_gain();
    let playing = shared.playing.load(Ordering::Relaxed);
    let speed = shared.speed_f64();
    let fade_secs = shared.crossfade_secs.load(Ordering::Relaxed) as f64;
    let (g_bass, g_mid, g_treble) = *shared.eq_bands.lock();
    let eq_on = [g_bass, g_mid, g_treble]
        .iter()
        .any(|g| (g - 1.0).abs() > 1e-3);
    let pole = |hz: f32| 1.0 - (-2.0 * std::f32::consts::PI * hz / out_rate).exp();
    let (a_low, a_high) = (pole(250.0), pole(4000.0));
    // Volume, mute and pause all glide over a few milliseconds.
    let a_gain = pole(60.0);

    let mut deck = shared.deck.lock();
    if std::mem::take(&mut deck.jumped) {
        dsp.gain = 0.0;
    }
    for out in data.chunks_mut(channels) {
        // Paused: finish the short fade-out, then hold still.
        if !playing && dsp.gain < 1e-4 {
            dsp.gain = 0.0;
            out.fill(0.0);
            continue;
        }
        let d = &mut *deck;
        // The end of the track: loop it, roll on, or report and stop.
        if let Some(cur) = &d.cur {
            let total = cur.frames() as f64;
            if d.pos >= total || cur.samples.is_empty() {
                let from = d.fade_from.take();
                if d.loop_one && total > 0.0 {
                    d.pos -= total;
                } else if d.chain && playing && d.next.is_some() {
                    // Pick up exactly where the crossfade left the next
                    // track, or at its first sample without one.
                    let consumed = from.map_or(d.pos - total, |f| total - f);
                    let rate = cur.rate.max(1) as f64;
                    if let Some(old) = std::mem::replace(&mut d.cur, d.next.take()) {
                        d.retired.push(old);
                    }
                    let to_rate = d.cur.as_ref().map_or(rate, |l| l.rate as f64);
                    d.pos = consumed.max(0.0) * to_rate / rate;
                    shared.rolled.store(true, Ordering::SeqCst);
                } else {
                    if playing {
                        shared.ended.store(true, Ordering::SeqCst);
                    }
                    out.fill(0.0);
                    dsp.gain = 0.0;
                    continue;
                }
            }
        }
        let Some(cur) = d.cur.as_ref().filter(|l| !l.samples.is_empty()) else {
            out.fill(0.0);
            continue;
        };
        let total = cur.frames() as f64;
        let rate = cur.rate.max(1) as f64;
        let (mut l, mut r) = frame_at(&cur.samples, d.pos);

        if let Some(next) = d.next.as_ref().filter(|n| d.chain && n.frames() > 1) {
            // Never longer than half of either track.
            let span = (fade_secs * rate).min(total / 2.0).min(next.frames() as f64 / 2.0);
            if span >= 1.0 && d.pos >= total - span {
                // Counted from where the fade really began, so a track
                // that finished loading late still comes in from silence.
                let from = *d.fade_from.get_or_insert(d.pos);
                let t = ((d.pos - from) / (total - from).max(1.0)).clamp(0.0, 1.0) as f32;
                let (gn, gc) = (t * std::f32::consts::FRAC_PI_2).sin_cos();
                let (nl, nr) = frame_at(&next.samples, (d.pos - from) * next.rate as f64 / rate);
                l = l * gc + nl * gn;
                r = r * gc + nr * gn;
            }
        }
        if eq_on {
            for (c, x) in [&mut l, &mut r].into_iter().enumerate() {
                dsp.low[c] += a_low * (*x - dsp.low[c]);
                dsp.high[c] += a_high * (*x - dsp.high[c]);
                let (bass, treble) = (dsp.low[c], *x - dsp.high[c]);
                let mid = dsp.high[c] - dsp.low[c];
                *x = bass * g_bass + mid * g_mid + treble * g_treble;
            }
        }
        dsp.gain += a_gain * (target - dsp.gain);
        l = (l * dsp.gain).clamp(-1.0, 1.0);
        r = (r * dsp.gain).clamp(-1.0, 1.0);
        match out {
            [mono] => *mono = (l + r) * 0.5,
            [a, b, rest @ ..] => {
                *a = l;
                *b = r;
                rest.fill(0.0);
            }
            [] => {}
        }
        d.pos += speed * rate / out_rate as f64;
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
    let playing = app.audio_status.borrow().now_playing.is_some();
    if playing {
        let _ = app.audio_cmd.send(AudioCommand::SeekBy(delta));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A track of constant level `v`, `frames` long, at 48 kHz.
    fn tone(id: &str, v: f32, frames: usize) -> LoadedTrack {
        let mut track = Track::local(std::path::PathBuf::from(format!("{id}.wav")));
        track.id = id.into();
        LoadedTrack {
            track,
            samples: Arc::new(vec![v; frames * 2]),
            rate: 48_000,
        }
    }

    fn deck_with(cur: LoadedTrack, next: Option<LoadedTrack>) -> Shared {
        let s = Shared::new(1.0);
        s.playing.store(true, Ordering::Relaxed);
        {
            let mut d = s.deck.lock();
            d.cur = Some(cur);
            d.next = next;
            d.chain = true;
        }
        s
    }

    fn run(s: &Shared, dsp: &mut Dsp, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        render(s, dsp, &mut out, 2, 48_000);
        out
    }

    #[test]
    fn mute_silences_the_output_and_playback_keeps_moving() {
        let s = deck_with(tone("a", 0.5, 96_000), None);
        let mut dsp = Dsp::default();
        assert!(run(&s, &mut dsp, 4800).last().unwrap() > &0.45);
        s.muted.store(true, Ordering::Relaxed);
        assert!(run(&s, &mut dsp, 4800).last().unwrap().abs() < 1e-3);
        assert_eq!(s.deck.lock().pos, 9600.0, "muted music still advances");
    }

    #[test]
    fn pausing_holds_the_needle() {
        let s = deck_with(tone("a", 0.5, 96_000), None);
        let mut dsp = Dsp::default();
        run(&s, &mut dsp, 4800);
        s.playing.store(false, Ordering::Relaxed);
        run(&s, &mut dsp, 4800); // lets the fade-out finish
        let at = s.deck.lock().pos;
        assert!(run(&s, &mut dsp, 4800).iter().all(|x| *x == 0.0));
        assert_eq!(s.deck.lock().pos, at);
    }

    #[test]
    fn consecutive_buffers_never_repeat_a_frame() {
        let s = deck_with(tone("a", 0.5, 96_000), None);
        let mut dsp = Dsp::default();
        for _ in 0..10 {
            run(&s, &mut dsp, 480);
        }
        assert_eq!(s.deck.lock().pos, 4800.0);
    }

    #[test]
    fn tracks_join_without_a_gap() {
        let s = deck_with(tone("a", 0.5, 4800), Some(tone("b", 0.5, 9600)));
        let mut dsp = Dsp::default();
        let out = run(&s, &mut dsp, 7200);
        let quietest = out[4000..].iter().fold(1.0f32, |m, x| m.min(*x));
        assert!(quietest > 0.45, "a gap between tracks: {quietest}");
        let d = s.deck.lock();
        assert_eq!(d.cur.as_ref().unwrap().track.id, "b");
        assert_eq!(d.pos, 2400.0);
        assert!(s.rolled.load(Ordering::SeqCst));
    }

    #[test]
    fn a_crossfade_hands_over_mid_track() {
        let s = deck_with(tone("a", 0.5, 48_000), Some(tone("b", 0.5, 96_000)));
        s.crossfade_secs.store(1, Ordering::Relaxed); // clamps to half of a
        let mut dsp = Dsp::default();
        run(&s, &mut dsp, 48_100);
        let d = s.deck.lock();
        assert_eq!(d.cur.as_ref().unwrap().track.id, "b");
        assert!(
            (d.pos - 24_100.0).abs() < 2.0,
            "the next track must carry on from the fade, not restart: {}",
            d.pos
        );
    }

    #[test]
    fn repeat_one_loops_and_never_fades_into_the_next() {
        let s = deck_with(tone("a", 0.5, 4800), Some(tone("b", -0.5, 9600)));
        s.crossfade_secs.store(4, Ordering::Relaxed);
        {
            let mut d = s.deck.lock();
            d.loop_one = true;
            d.chain = false;
        }
        let out = run(&s, &mut Dsp::default(), 14_000);
        assert!(out[2000..].iter().all(|x| *x > 0.45));
        assert_eq!(s.deck.lock().cur.as_ref().unwrap().track.id, "a");
    }

    #[test]
    fn a_track_keeps_its_tempo_on_a_device_with_another_rate() {
        let s = deck_with(tone("a", 0.5, 480_000), None);
        let mut out = vec![0.0; 44_100 * 2];
        render(&s, &mut Dsp::default(), &mut out, 2, 44_100);
        let pos = s.deck.lock().pos;
        assert!((pos - 48_000.0).abs() < 2.0, "one second is one second: {pos}");
    }

    #[test]
    fn the_equalizer_shapes_bass_and_leaves_flat_alone() {
        let level = |bands: (f32, f32, f32)| {
            let s = deck_with(tone("a", 0.25, 96_000), None);
            *s.eq_bands.lock() = bands;
            let mut dsp = Dsp::default();
            let mut last = 0.0;
            for _ in 0..40 {
                last = *run(&s, &mut dsp, 480).last().unwrap();
            }
            last
        };
        assert!((level((1.0, 1.0, 1.0)) - 0.25).abs() < 1e-3);
        // A constant is all bass: only the bass gain may touch it, and it
        // has to hold across many small buffers.
        assert!((level((2.0, 1.0, 1.0)) - 0.5).abs() < 1e-2);
        assert!((level((1.0, 1.0, 2.0)) - 0.25).abs() < 1e-2);
    }

    #[test]
    fn seeking_by_a_step_is_relative() {
        let s = deck_with(tone("a", 0.5, 480_000), None);
        seek_to(&s, |_| 6.0);
        seek_to(&s, |now| now - 5.0);
        assert!((s.deck.lock().pos / 48_000.0 - 1.0).abs() < 1e-6);
        seek_to(&s, |now| now - 5.0);
        assert_eq!(s.deck.lock().pos, 0.0, "never before the start");
    }

    fn engine() -> (Engine, std::sync::mpsc::Receiver<Msg>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (
            Engine {
                shared: Arc::new(Shared::new(1.0)),
                tx,
                preloading: None,
                misses: 0,
            },
            rx,
        )
    }

    #[test]
    fn a_track_removed_from_the_queue_is_not_played() {
        let (mut e, _rx) = engine();
        let (b, c) = (tone("b", 0.5, 480), tone("c", 0.5, 480));
        *e.shared.queue.lock() = vec![b.track.clone(), c.track.clone()];
        e.shared.deck.lock().next = Some(b);
        e.apply(AudioCommand::QueueRemove(0));
        e.preload();
        assert!(e.shared.deck.lock().next.is_none(), "stale preload dropped");
        assert_eq!(e.preloading.as_deref(), Some("c"));
    }

    #[test]
    fn repeat_all_goes_round_in_the_same_order() {
        let (mut e, rx) = engine();
        *e.shared.repeat.lock() = RepeatMode::All;
        for id in ["a", "b", "c"] {
            e.start(tone(id, 0.5, 480));
        }
        e.advance(false);
        let queued: Vec<String> = e.shared.queue.lock().iter().map(|t| t.id.clone()).collect();
        assert_eq!(queued, ["b", "c"]);
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Msg::Loaded { track, .. }) => assert_eq!(track.id, "a"),
            _ => panic!("the first track should be loading again"),
        }
    }

    #[test]
    fn an_unplayable_queue_row_is_skipped_with_a_notice() {
        let (mut e, _rx) = engine();
        let (bad, good) = (tone("bad", 0.0, 1), tone("good", 0.5, 480));
        *e.shared.queue.lock() = vec![bad.track.clone(), good.track.clone()];
        e.loaded(0, Purpose::Preload, bad.track, None);
        assert_eq!(e.shared.queue.lock()[0].id, "good");
        assert_eq!(e.shared.notice.lock().0, 1);
    }

    #[test]
    fn a_passed_sleep_deadline_never_bites_twice() {
        let (e, _rx) = engine();
        e.shared.sleep_at_ms.store(1, Ordering::Relaxed);
        e.check_sleep();
        e.shared.playing.store(true, Ordering::Relaxed);
        e.check_sleep();
        assert!(e.shared.playing.load(Ordering::Relaxed));
    }
}
