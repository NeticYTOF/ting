//! Tag editor lite: a failed write must leave the original file untouched.

#[test]
fn failed_tag_write_leaves_original_intact() {
    let dir = std::env::temp_dir().join("ting-tag-edit-safe");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("garbage.mp3");
    let original = b"not a real media file at all";
    std::fs::write(&path, original).unwrap();

    let result = ting::tag_edit::write_tags(&path, "New title", "New artist");
    assert!(result.is_err(), "unsupported file fails politely");
    assert_eq!(std::fs::read(&path).unwrap(), original, "original unchanged");
    assert!(
        !std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains("ting-tmp")),
        "no temp files left behind"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
