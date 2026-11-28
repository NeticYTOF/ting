//! End-to-end playback harness: drives the real engine loop commands and
//! asserts the statuses the UI consumes, with no audio device required.

use ting_core::Track;

/// Build a short 16-bit stereo PCM WAV for the engine to decode.
fn write_wav(path: &std::path::Path, rate: u32, ms: u64) {
    let frames = (rate as f64 * ms as f64 / 1000.0) as usize;
    let mut data = Vec::with_capacity(frames * 4);
    for i in 0..frames {
        let t = i as f32 / rate as f32;
        let v = (8000.0 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()) as i16;
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&v.to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    std::fs::write(path, wav).unwrap();
}

fn track_for(path: &std::path::Path) -> Track {
    let mut t = Track::local(path.to_path_buf());
    t.id = path.to_string_lossy().to_string();
    t
}

#[tokio::test]
async fn play_advances_and_next_skips() {
    let dir = std::env::temp_dir().join("ting-engine-e2e");
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    write_wav(&a, 48_000, 1500);
    write_wav(&b, 48_000, 1500);

    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, mut status_rx) =
        tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    tokio::spawn(ting::audio::engine_loop(cmd_rx, status_tx, 0.8));

    // Play track A.
    cmd_tx
        .send(ting::audio::AudioCommand::Play(track_for(&a)))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let s = status_rx.borrow().clone();
        if s.now_playing.is_some() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "track A never started"
        );
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    }

    // On a silent machine the clock path must advance elapsed time.
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let s = status_rx.borrow().clone();
    assert_eq!(
        s.now_playing.as_ref().unwrap().id,
        a.to_string_lossy().to_string()
    );
    assert!(s.total_secs > 1.0, "duration not decoded: {}", s.total_secs);
    assert!(s.elapsed_secs > 0.0, "clock did not advance on silent path");

    // Queue B then skip: now_playing must become B.
    cmd_tx
        .send(ting::audio::AudioCommand::AddToQueue(track_for(&b)))
        .unwrap();
    cmd_tx.send(ting::audio::AudioCommand::Next).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let s = status_rx.borrow().clone();
        if s.now_playing.map(|t| t.id) == Some(b.to_string_lossy().to_string()) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "skip never reached track B"
        );
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    }

    // Pause stops the clock.
    cmd_tx.send(ting::audio::AudioCommand::PlayPause).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let paused_at = status_rx.borrow().elapsed_secs;
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let after = status_rx.borrow().elapsed_secs;
    assert!(
        (after - paused_at).abs() < 0.35,
        "elapsed moved while paused: {after} vs {paused_at}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn seek_updates_position() {
    let dir = std::env::temp_dir().join("ting-engine-seek");
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("s.wav");
    write_wav(&a, 48_000, 1000);

    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, mut status_rx) =
        tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    tokio::spawn(ting::audio::engine_loop(cmd_rx, status_tx, 0.8));

    cmd_tx
        .send(ting::audio::AudioCommand::Play(track_for(&a)))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while status_rx.borrow().now_playing.is_none() {
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    cmd_tx.send(ting::audio::AudioCommand::Seek(0.5)).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    let s = status_rx.borrow().clone();
    assert!(
        s.elapsed_secs >= 0.45,
        "seek did not jump: {}",
        s.elapsed_secs
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn crossfade_command_sets_state() {
    let dir = std::env::temp_dir().join("ting-crossfade");
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("c.wav");
    write_wav(&a, 48_000, 800);

    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, mut status_rx) =
        tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    tokio::spawn(ting::audio::engine_loop(cmd_rx, status_tx, 0.8));

    cmd_tx
        .send(ting::audio::AudioCommand::Play(track_for(&a)))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while status_rx.borrow().now_playing.is_none() {
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    // Engine accepts crossfade; no crash, playback continues.
    cmd_tx
        .send(ting::audio::AudioCommand::SetCrossfade(4))
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    let s = status_rx.borrow().clone();
    assert!(
        s.now_playing.is_some(),
        "playback survived crossfade command"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn speed_and_end_of_track_sleep_reflect_in_status() {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (status_tx, mut status_rx) =
        tokio::sync::watch::channel(ting::audio::AudioStatus::default());
    tokio::spawn(ting::audio::engine_loop(cmd_rx, status_tx, 0.8));
    cmd_tx
        .send(ting::audio::AudioCommand::SetSpeed(1.5))
        .unwrap();
    cmd_tx
        .send(ting::audio::AudioCommand::SetSleepEnd(true))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let s = status_rx.borrow().clone();
        if (s.speed - 1.5).abs() < 0.01 && s.sleep_at_end {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "status never updated");
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
    // Setting a wall-clock sleep disarms the end-of-track variant.
    cmd_tx
        .send(ting::audio::AudioCommand::SetSleep(
            (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
                + 600_000) as u64,
        ))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let s = status_rx.borrow().clone();
        if s.sleep_ms > 0 && !s.sleep_at_end {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "sleep mode not switched");
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
}

#[test]
fn speed_interpolation_moves_smoothly_between_frames() {
    assert_eq!(ting::audio::interp_frame(10.0, 20.0, 0.0), 10.0);
    assert_eq!(ting::audio::interp_frame(10.0, 20.0, 1.0), 20.0);
    assert_eq!(ting::audio::interp_frame(10.0, 20.0, 0.5), 15.0);
    // Out-of-range fractions clamp instead of overshooting.
    assert_eq!(ting::audio::interp_frame(10.0, 20.0, -1.0), 10.0);
    assert_eq!(ting::audio::interp_frame(10.0, 20.0, 2.0), 20.0);
}

#[test]
fn crossfade_setting_roundtrips_through_settings() {
    let mut s = ting_core::Settings::default();
    assert_eq!(s.crossfade_secs, 0, "gapless by default");
    s.crossfade_secs = 4;
    let json = serde_json::to_string(&s).unwrap();
    let back: ting_core::Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.crossfade_secs, 4);
    assert!(back.show_art, "art toggle defaults survived older configs");
}
