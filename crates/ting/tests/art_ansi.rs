//! Art ANSI parsing regression: every glyph between escape codes must land
//! in a span. This is the fix for "album art renders empty" — the parser
//! used to drop all inter-escape text.

#[test]
fn ansi_line_keeps_glyphs_between_escapes() {
    // One cell exactly as ting-art emits it: colored block + reset.
    let raw = "\x1b[38;2;255;0;0;48;2;20;20;20m\u{2580}\x1b[0m";
    let line = ting::ui::art::ansi_line(raw);
    let text: String = line.spans.iter().map(|s| s.content.to_string()).collect();
    assert!(
        text.contains('\u{2580}'),
        "the half-block glyph must survive parsing, got {text:?}"
    );
}

#[test]
fn ansi_line_keeps_many_cells_and_styles() {
    let raw = "\x1b[38;2;10;20;30mA\x1b[0m\x1b[38;2;40;50;60mB\x1b[0mC";
    let line = ting::ui::art::ansi_line(raw);
    assert_eq!(
        line.spans.len(),
        3,
        "A, B, and trailing C are separate spans"
    );
    assert_eq!(line.spans[0].content, "A");
    assert_eq!(line.spans[1].content, "B");
    assert_eq!(line.spans[2].content, "C");
}

#[test]
fn ansi_line_plain_text_survives_without_escapes() {
    let line = ting::ui::art::ansi_line("plain glyph row");
    let text: String = line.spans.iter().map(|s| s.content.to_string()).collect();
    assert_eq!(text, "plain glyph row");
}
