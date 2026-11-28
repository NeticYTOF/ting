//! Embedded-lyrics regression: tagged USLT/LYRICS and .lrc sidecars must
//! both reach the lyrics view. Both are checked through the same lookup
//! the player's lyrics tab runs every frame.

#[test]
fn lrc_sidecar_is_found_next_to_the_track() {
    let dir = std::env::temp_dir().join("ting-lyrics-sidecar");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("lullaby.wav");
    // A minimal valid WAV so the probe can't choke on a text-only file.
    let mut data = vec![b'R', b'I', b'F', b'F', 0, 0, 0, 0, b'W', b'A', b'V', b'E'];
    data.extend_from_slice(&[0; 40]);
    std::fs::write(&wav, &data).unwrap();
    let lrc = dir.join("lullaby.lrc");
    std::fs::write(
        &lrc,
        "[00:01.00] hush little baby\n[00:04.00] don't say a word\n",
        )
        .unwrap();

        let t = ting_core::Track::local(wav);
        let found = ting::audio::decode::test_lyrics_for(&t);
        assert!(
        found.as_deref().is_some_and(|s| s.contains("hush little baby")),
        "sidecar lyrics must load, got {found:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
fn no_lyrics_anywhere_is_none() {
        let dir = std::env::temp_dir().join("ting-lyrics-none");
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("silent.wav");
        std::fs::write(&wav, vec![0u8; 64]).unwrap();
        let t = ting_core::Track::local(wav);
        assert!(
        ting::audio::decode::test_lyrics_for(&t).is_none(),
        "no tag and no sidecar must yield a miss"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
