//! Embedded-lyrics regression: real tagged files prove USLT (unsynced) and
//! SYLT (synced) both reach the lyrics view, and timed SYLT lines render
//! as LRC so the sync highlight works. USLT is written with lofty itself
//! so the read goes through a real byte layout.

#[test]
fn uslt_tag_lyrics_reach_the_view() {
    // Build an ID3v2.4 block with a USLT frame by exact byte layout:
    // enc=3 (UTF-8) lang "eng" desc "d\0" then the lyrics text.
    let mut body = vec![3u8];
    body.extend_from_slice(b"eng");
    body.extend_from_slice(b"d\0");
    body.extend_from_slice(b"here are the words we sing");

    let mut frame = b"USLT".to_vec();
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(&[0u8; 2]); // status/format flags
    frame.extend_from_slice(&body);

    let mut tag = b"ID3".to_vec();
    tag.extend_from_slice(&[4, 0, 0]); // v2.4, flags
    let size = frame.len();
    tag.extend_from_slice(&[
        ((size >> 21) & 0x7F) as u8,
        ((size >> 14) & 0x7F) as u8,
        ((size >> 7) & 0x7F) as u8,
        (size & 0x7F) as u8,
    ]);
    tag.extend_from_slice(&frame);

    let dir = std::env::temp_dir().join("ting-uslt");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tagged.mp3");
    std::fs::write(&path, &tag).unwrap();

    let t = ting_core::Track::local(path.clone());
    let found = ting::audio::decode::test_lyrics_for(&t);
    assert!(
        found
            .as_deref()
            .is_some_and(|s| s.contains("words we sing")),
        "USLT text lyrics must load, got {found:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sylt_synced_lyrics_become_lrc_lines() {
    // Build an ID3v2.4 block with a SYLT frame by exact byte layout.
    // Frame body: enc=0 lang "eng" time_format=2 (ms) type=1, desc "desc\0",
    // then ("first", 1500), ("second", 4200).
    let mut body = vec![0u8];
    body.extend_from_slice(b"eng");
    body.push(2); // timestamp format: milliseconds
    body.push(1); // content type: lyrics
    body.extend_from_slice(b"desc\0");
    for (text, ms) in [("first", 1500u32), ("second", 4200u32)] {
        body.extend_from_slice(text.as_bytes());
        body.push(0);
        body.extend_from_slice(&ms.to_be_bytes());
    }

    let mut frame = b"SYLT".to_vec();
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(&[0u8; 2]); // status/format flags
    frame.extend_from_slice(&body);

    let mut tag = b"ID3".to_vec();
    tag.push(4);
    tag.push(0); // v2.4
    tag.push(0); // flags
    let size = frame.len();
    let syncsafe = [
        ((size >> 21) & 0x7F) as u8,
        ((size >> 14) & 0x7F) as u8,
        ((size >> 7) & 0x7F) as u8,
        (size & 0x7F) as u8,
    ];
    tag.extend_from_slice(&syncsafe);
    tag.extend_from_slice(&frame);

    let dir = std::env::temp_dir().join("ting-sylt");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sync.mp3");
    std::fs::write(&path, &tag).unwrap();

    let t = ting_core::Track::local(path.clone());
    let found = ting::audio::decode::test_lyrics_for(&t);
    let lrc = found.expect("SYLT frame must produce lyrics");
    assert!(
        lrc.contains("first") && lrc.contains("[1.5"),
        "timestamps become LRC stamps, got {lrc:?}"
    );
    assert!(lrc.contains("second"), "second line present");
    let _ = std::fs::remove_dir_all(&dir);
}
