//! Decoding: file -> interleaved stereo f32 at 48 kHz.
//! Symphonia decodes any supported format; a small linear resampler
//! brings everything to 48 kHz stereo so the output stage stays simple.

use super::LoadedTrack;
use symphonia::core::audio::SampleBuffer;
use ting_core::Track;

const TARGET_RATE: f32 = 48_000.0;

pub fn load_for(track: &Track) -> Option<LoadedTrack> {
    let path = track.path.clone()?;
    decode_file(&path).map(|(samples, rate)| LoadedTrack {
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
    use lofty::file::TaggedFileExt;
    use lofty::tag::ItemKey;
    let path = track.path.as_ref()?;

    // 1) Embedded tags.
    if let Ok(tagged) = lofty::probe::Probe::open(path).and_then(|p| p.read()) {
        for tag in tagged.tags() {
            for item in tag.items() {
                if *item.key() == ItemKey::Lyrics {
                    if let Some(text) = item.value().text() {
                        return Some(text.to_string());
                    }
                }
            }
        }
    }

    // 2) .lrc sidecar: "song.mp3" -> "song.lrc" next to it.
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

pub(crate) fn decode_file(path: &std::path::Path) -> Option<(Vec<f32>, u32)> {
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

    let src_rate = track_info.codec_params.sample_rate.unwrap_or(48_000) as f32;
    let src_ch = track_info
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(2)
        .max(1);

    let mut out: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_info.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        if sample_buf.is_none() {
            sample_buf = Some(SampleBuffer::new(
                decoded.capacity() as u64,
                *decoded.spec(),
            ));
        }
        let mut buf = sample_buf.take().unwrap();
        buf.copy_interleaved_ref(decoded);
        resample_into(buf.samples(), src_ch, src_rate, &mut out);
        sample_buf = Some(buf);
    }
    Some((out, TARGET_RATE as u32))
}

/// Linear-resample interleaved `src_ch` input to interleaved stereo at 48 kHz.
fn resample_into(src: &[f32], src_ch: usize, src_rate: f32, out: &mut Vec<f32>) {
    let ch = src_ch.max(1);
    let frames = src.len() / ch;
    if frames == 0 {
        return;
    }
    if (src_rate - TARGET_RATE).abs() < 1.0 {
        for f in 0..frames {
            push_frame(out, src, ch, f as f32);
        }
        return;
    }
    let step = src_rate / TARGET_RATE;
    let out_frames = ((frames as f32 - 1.0) / step).max(0.0) as usize;
    for i in 0..out_frames {
        let pos = i as f32 * step;
        push_frame(out, src, ch, pos);
    }
}

fn push_frame(out: &mut Vec<f32>, src: &[f32], ch: usize, pos: f32) {
    let i0 = pos.floor() as usize;
    let i1 = (i0 + 1).min(src.len() / ch - 1);
    let t = pos - i0 as f32;
    let l = src[i0 * ch] + (src[i1 * ch] - src[i0 * ch]) * t;
    let r = if ch >= 2 {
        src[i0 * ch + 1] + (src[i1 * ch + 1] - src[i0 * ch + 1]) * t
    } else {
        l
    };
    out.push(l);
    out.push(r);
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
        let (samples, rate) = decode_file(&path).expect("decode failed");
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
        let (samples, rate) = decode_file(&path).expect("decode failed");
        assert_eq!(rate, 48_000);
        let expected = (48_000.0 * 0.5) as usize;
        let frames = samples.len() / 2;
        assert!(
            (frames as i64 - expected as i64).abs() <= 2,
            "passthrough resampler changed length: {frames} vs {expected}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
