//! Decoding: file -> interleaved stereo f32 at the output rate.
//! Symphonia decodes any supported format; a small linear resampler
//! brings everything to the device's real rate so playback runs at the
//! recorded tempo — the silent clock and tests use 48 kHz.

use super::LoadedTrack;
use symphonia::core::audio::SampleBuffer;
use ting_core::Track;

/// Load with the OUTPUT DEVICE's real rate (tempo fix): the resampler
/// targets the device rate so playback runs at the recorded tempo.
pub fn load_for_at(track: &Track, rate: u32) -> Option<LoadedTrack> {
    load_unless(track, rate, &|| false)
}

/// The same, giving up early once `stale` says nobody wants it any more.
pub fn load_unless(track: &Track, rate: u32, stale: &dyn Fn() -> bool) -> Option<LoadedTrack> {
    let path = track.path.clone()?;
    decode_unless(&path, rate, stale).map(|(samples, rate)| LoadedTrack {
        track: track.clone(),
        samples: std::sync::Arc::new(samples),
        rate,
    })
}

/// Test-visible wrapper for lyrics lookup.
pub fn test_lyrics_for(track: &Track) -> Option<String> {
    lyrics_for(track)
}

/// Lyrics lookup, in order: embedded tags (USLT/LYRICS/SYLT), then a
/// .lrc sidecar next to the file, then nothing. The fallback means
/// ripped collections with sidecar lyrics work without retagging.
pub(crate) fn lyrics_for(track: &Track) -> Option<String> {
    if let Some(lyrics) = embedded_lyrics(track) {
        return Some(lyrics);
    }
    lrc_sidecar(track)
}

/// Embedded lyrics from all the common tag homes: ID3v2 USLT (surfaces as
/// the Lyrics item key), Vorbis `LYRICS`, MP4 `©lyr` — and ID3v2 SYLT,
/// which lofty 0.21 parses into a Binary frame rather than an item, so we
/// decode the binary ourselves into LRC-format lines.
fn embedded_lyrics(track: &Track) -> Option<String> {
    use lofty::file::TaggedFileExt;
    use lofty::tag::ItemKey;
    let path = track.path.as_ref()?;
    // Lofty handles the well-mapped tag homes; a failed probe must not
    // stop the raw SYLT scan below, so we run it softly.
    if let Ok(tagged) = lofty::probe::Probe::open(path).and_then(|p| p.read()) {
        for tag in tagged.tags() {
            for item in tag.items() {
                if *item.key() == ItemKey::Lyrics {
                    if let Some(text) = item.value().text() {
                        if !text.trim().is_empty() {
                            return Some(text.to_string());
                        }
                    }
                }
            }
        }
    }
    // ID3v2 SYLT does not surface through lofty's generic tag items; we
    // scan the raw ID3v2 block for a SYLT frame and decode it ourselves
    // into LRC lines so synced highlighting still works.
    if let Some(lrc) = direct_sylt(path) {
        return Some(lrc);
    }
    None
}

/// Raw ID3v2 scan: find the tag block, iterate frames, decode SYLT only.
fn direct_sylt(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if &header[0..4] != b"ID3\x04" && &header[0..3] != b"ID3" {
        return None;
    }
    let size = ((header[6] as usize & 0x7F) << 21)
        | ((header[7] as usize & 0x7F) << 14)
        | ((header[8] as usize & 0x7F) << 7)
        | (header[9] as usize & 0x7F);
    let mut tag = vec![0u8; size];
    file.read_exact(&mut tag).ok()?;
    let unsync = header[5] & 0x80 != 0;
    if unsync {
        // Strip the 0xFF 0x00 unsynchronization pairs.
        let mut clean = Vec::with_capacity(tag.len());
        let mut i = 0;
        while i < tag.len() {
            clean.push(tag[i]);
            if tag[i] == 0xFF && i + 1 < tag.len() && tag[i + 1] == 0x00 {
                i += 2;
            } else {
                i += 1;
            }
        }
        tag = clean;
    }
    let mut pos = 0usize;
    while pos + 10 <= tag.len() {
        let fid = &tag[pos..pos + 4];
        if fid[0] == 0 {
            break; // padding
        }
        let fsize = ((tag[pos + 4] as usize) << 24)
            | ((tag[pos + 5] as usize) << 16)
            | ((tag[pos + 6] as usize) << 8)
            | tag[pos + 7] as usize;
        let flags = tag[pos + 9];
        pos += 10;
        let data_start = pos;
        let data_end = (pos + fsize).min(tag.len());
        if fid == b"SYLT" && flags & 0x40 == 0 && flags & 0x20 == 0 && flags & 0x80 == 0 {
            if let Some(lrc) = parse_sylt_binary(&tag[data_start..data_end]) {
                return Some(lrc);
            }
        }
        if fid == b"USLT" && flags & 0x40 == 0 && flags & 0x20 == 0 && flags & 0x80 == 0 {
            if let Some(text) = parse_uslt_body(&tag[data_start..data_end]) {
                return Some(text);
            }
        }
        pos = data_end;
    }
    None
}

/// Decode a USLT body: encoding(1) lang(3) description..00 text.
fn parse_uslt_body(data: &[u8]) -> Option<String> {
    if data.len() < 5 {
        return None;
    }
    let enc = data[0];
    let mut pos = 4usize;
    // Skip the description terminator.
    if matches!(enc, 1 | 2) {
        while pos + 1 < data.len() && !(data[pos] == 0 && data[pos + 1] == 0) {
            pos += 2;
        }
        pos += 2;
    } else {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if pos >= data.len() {
        return None;
    }
    let text = &data[pos..];
    let s = if matches!(enc, 1 | 2) {
        #[allow(clippy::chunks_exact_to_as_chunks)]
        let units: Vec<u16> = text
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        String::from_utf16(&units).unwrap_or_default()
    } else {
        String::from_utf8_lossy(text).to_string()
    };
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Decode an ID3v2 SYLT payload into `[mm:ss.xx] line` LRC text.
/// Layout: encoding(1) lang(3) format(1) type(1) description..00 then
/// repeated [text..00, u32-be timestamp] pairs.
fn parse_sylt_binary(data: &[u8]) -> Option<String> {
    if data.len() < 8 {
        return None;
    }
    let enc = data[0];
    let time_format = data[4];
    let mut pos = 6usize;
    // Skip the description string (either null-terminated single-byte
    // or UTF-16 with double-null terminator).
    if enc == 1 || enc == 2 {
        while pos + 1 < data.len() && !(data[pos] == 0 && data[pos + 1] == 0) {
            pos += 2;
        }
        pos += 2;
    } else {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    let utf16 = matches!(enc, 1 | 2);
    let mut lines = Vec::new();
    while pos < data.len() {
        // One string, then a u32-be timestamp.
        let text_bytes: Vec<u8> = if utf16 {
            let start = pos;
            while pos + 1 < data.len() && !(data[pos] == 0 && data[pos + 1] == 0) {
                pos += 2;
            }
            let slice = &data[start..pos];
            pos += 2;
            slice.to_vec()
        } else {
            let start = pos;
            while pos < data.len() && data[pos] != 0 {
                pos += 1;
            }
            let slice = &data[start..pos];
            pos += 1;
            slice.to_vec()
        };
        if pos + 4 > data.len() {
            break;
        }
        let stamp = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        pos += 4;
        if text_bytes.is_empty() && lines.is_empty() {
            continue;
        }
        let text = if utf16 {
            String::from_utf16(
                &text_bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect::<Vec<u16>>(),
            )
            .unwrap_or_default()
        } else {
            String::from_utf8_lossy(&text_bytes).to_string()
        };
        let millis = if time_format == 1 {
            stamp
        } else {
            stamp / 1000
        };
        // MPEG timestamps (2) are already milliseconds; format 1 stores
        // samples at the audio rate — the common case is 1.
        let stamp_ms = if time_format == 2 {
            stamp
        } else {
            millis.max(1)
        };
        let secs = stamp_ms as f64 / 1000.0;
        lines.push(format!("[{secs:.2}]{text}"));
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

fn lrc_sidecar(track: &Track) -> Option<String> {
    let path = track.path.as_ref()?;
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let dir = path.parent()?;
    for ext in ["lrc", "LRC"] {
        let candidate = dir.join(format!("{stem}.{ext}"));
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }
    None
}

/// Decode to the given output rate — the device rate in live playback
/// (48 kHz on the silent clock and in tests).
#[cfg(test)]
fn decode_file_at(path: &std::path::Path, target: u32) -> Option<(Vec<f32>, u32)> {
    decode_unless(path, target, &|| false)
}

fn decode_unless(
    path: &std::path::Path,
    target: u32,
    stale: &dyn Fn() -> bool,
) -> Option<(Vec<f32>, u32)> {
    let file = std::fs::File::open(path).ok()?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &Default::default(),
            mss,
            &Default::default(),
            &symphonia::core::meta::MetadataOptions::default(),
        )
        .ok()?;
    let mut format = probed.format;
    let track_info = format.tracks().first()?.clone();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track_info.codec_params, &Default::default())
        .ok()?;

    let mut out: Vec<f32> = Vec::new();
    if let Some(n) = track_info.codec_params.n_frames {
        // One allocation up front instead of doubling a huge buffer; the
        // cap keeps a corrupt header from asking for the whole machine.
        let src = track_info.codec_params.sample_rate.unwrap_or(target).max(1) as u64;
        let frames = n.saturating_mul(target as u64) / src;
        out.reserve(frames.min(target as u64 * 60 * 20) as usize * 2);
    }
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut resampler: Option<Resampler> = None;

    while let Ok(packet) = format.next_packet() {
        if stale() {
            return None;
        }
        if packet.track_id() != track_info.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        // Trust the decoded audio over the header for rate and channels.
        let spec = *decoded.spec();
        let ch = spec.channels.count().max(1);
        let needed = decoded.capacity() * ch;
        // Later packets may be larger than the first one.
        if sample_buf.as_ref().is_none_or(|b| b.capacity() < needed) {
            sample_buf = Some(SampleBuffer::new(decoded.capacity() as u64, spec));
        }
        let buf = sample_buf.as_mut()?;
        buf.copy_interleaved_ref(decoded);
        resampler
            .get_or_insert_with(|| Resampler::new(spec.rate, target))
            .push(buf.samples(), ch, &mut out);
    }
    // Nothing decoded is a failure, not a track of zero length.
    if out.is_empty() {
        return None;
    }
    Some((out, target))
}

/// Linear resampler to interleaved stereo. It remembers its phase and the
/// last frame between packets: restarting on every packet drops a sample
/// each time, which is heard as a faint crackle and a drifting tempo.
struct Resampler {
    step: f64,
    /// Next read position, in source frames counted from `last`.
    pos: f64,
    last: Option<(f32, f32)>,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Self {
        Resampler {
            step: from.max(1) as f64 / to.max(1) as f64,
            pos: 0.0,
            last: None,
        }
    }

    fn push(&mut self, src: &[f32], ch: usize, out: &mut Vec<f32>) {
        let frames = src.len() / ch;
        if frames == 0 {
            return;
        }
        let read = |i: usize| {
            let l = src[i * ch];
            (l, if ch >= 2 { src[i * ch + 1] } else { l })
        };
        if (self.step - 1.0).abs() < 1e-9 {
            for i in 0..frames {
                let (l, r) = read(i);
                out.extend_from_slice(&[l, r]);
            }
            return;
        }
        // Frame 0 is the tail of the previous packet, when there is one.
        let lead = self.last.is_some() as usize;
        let tail = self.last.unwrap_or((0.0, 0.0));
        let get = |i: usize| if i < lead { tail } else { read(i - lead) };
        let newest = frames + lead - 1;
        while self.pos <= newest as f64 {
            let i = self.pos as usize;
            let t = (self.pos - i as f64) as f32;
            let (a, b) = (get(i), get((i + 1).min(newest)));
            out.push(a.0 + (b.0 - a.0) * t);
            out.push(a.1 + (b.1 - a.1) * t);
            self.pos += self.step;
        }
        self.pos -= newest as f64;
        self.last = Some(get(newest));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Write a minimal 16-bit stereo PCM WAV at the given rate.
    fn write_test_wav(path: &std::path::Path, rate: u32, seconds: f64) {
        let frames = (rate as f64 * seconds) as usize;
        let mut data = Vec::with_capacity(frames * 4);
        for i in 0..frames {
            let t = i as f32 / rate as f32;
            let v = 12000.0 * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
            let v = v as i16;
            data.extend_from_slice(&v.to_le_bytes());
            data.extend_from_slice(&v.to_le_bytes());
        }
        let mut wav = Vec::with_capacity(44 + data.len());
        wav.extend_from_slice(b"RIFF");
        let size = (36 + data.len()) as u32;
        wav.extend_from_slice(&size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
        wav.extend_from_slice(&rate.to_le_bytes());
        let byte_rate = rate * 4;
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes()); // block align
        wav.extend_from_slice(&16u16.to_le_bytes()); // bits
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        std::fs::write(path, wav).unwrap();
    }

    #[test]
    fn decodes_wav_to_48k_stereo() {
        let dir = std::env::temp_dir().join("ting-decode-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sine-44k.wav");
        write_test_wav(&path, 44_100, 1.0);
        let (samples, rate) = decode_file_at(&path, 48_000).expect("decode failed");
        assert_eq!(rate, 48_000);
        assert_eq!(samples.len() % 2, 0, "must be interleaved stereo");
        let seconds = samples.len() / 2 / rate as usize;
        assert!(
            (seconds as i64 - 1).abs() <= 1,
            "expected ~1s, got {seconds}s"
        );
        assert!(samples.iter().all(|s| s.is_finite()));
        let peak = samples.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        assert!(peak > 0.1, "signal vanished after decode, peak {peak}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decodes_48k_passthrough_without_dupes() {
        let dir = std::env::temp_dir().join("ting-decode-passthrough");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sine-48k.wav");
        write_test_wav(&path, 48_000, 0.5);
        let (samples, rate) = decode_file_at(&path, 48_000).expect("decode failed");
        assert_eq!(rate, 48_000);
        let expected = (48_000.0 * 0.5) as usize;
        let frames = samples.len() / 2;
        assert!(
            (frames as i64 - expected as i64).abs() <= 2,
            "passthrough resampler changed length: {frames} vs {expected}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decoding_at_the_device_rate_keeps_the_recorded_tempo() {
        // Tempo fix: a 44.1 kHz source decoded AT a 44.1 kHz device
        // must keep its exact length - no 48 kHz resample drag (the
        // 0.913x playback bug). Slope == 1.00.
        let dir = std::env::temp_dir().join("ting-decode-tempo");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone-44k1.wav");
        write_test_wav(&path, 44_100, 1.0);
        let (samples, rate) = decode_file_at(&path, 44_100).expect("decode failed");
        assert_eq!(rate, 44_100, "decoded rate must equal the device rate");
        let frames = samples.len() / 2;
        let slope = frames as f64 / (44_100.0 * 1.0);
        assert!((slope - 1.0).abs() < 0.01, "tempo slope {slope} at the device rate - playback speed is off");
    }

    #[test]
    fn resampling_is_seamless_across_packets() {
        // The same tone in one go and in mp3-sized packets must come out
        // identical: no lost samples and no step at the joins.
        let tone: Vec<f32> = (0..44_100)
            .flat_map(|i| {
                let v = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44_100.0).sin();
                [v, v]
            })
            .collect();
        let (mut whole, mut parts) = (Vec::new(), Vec::new());
        Resampler::new(44_100, 48_000).push(&tone, 2, &mut whole);
        let mut r = Resampler::new(44_100, 48_000);
        for packet in tone.chunks(1152 * 2) {
            r.push(packet, 2, &mut parts);
        }
        assert!((parts.len() as i64 / 2 - 48_000).abs() <= 2, "{}", parts.len() / 2);
        let step = parts
            .chunks(2)
            .zip(parts.chunks(2).skip(1))
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(step < 0.06, "a click at a packet join: {step}");
        for (a, b) in whole.iter().zip(&parts) {
            assert!((a - b).abs() < 1e-3);
        }
    }

    #[test]
    fn a_file_with_no_audio_is_a_failure() {
        let dir = std::env::temp_dir().join("ting-decode-junk");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("junk.mp3");
        std::fs::write(&path, b"this is not music at all").unwrap();
        assert!(decode_file_at(&path, 48_000).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
