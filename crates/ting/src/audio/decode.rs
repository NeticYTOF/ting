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
pub(crate) fn lyrics_for(track: &Track) -> Option<String> {
    use lofty::file::TaggedFileExt;
    use lofty::tag::ItemKey;
    let path = track.path.as_ref()?;
    let tagged = lofty::probe::Probe::open(path).ok()?.read().ok()?;
    for tag in tagged.tags() {
        for item in tag.items() {
            if *item.key() == ItemKey::Lyrics {
                if let Some(text) = item.value().text() {
                    return Some(text.to_string());
                }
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
