//! Launch niceties: give ting a roomy window on first open. Terminals
//! are grown to at least 160×50 when the current window is smaller —
//! via the standard window-manipulation escape (understood by xterm and
//! almost every modern emulator, Windows Terminal included), and through
//! the console API on Windows where the escape is not honoured. Piped or
//! redirected output is never resized.

pub const TARGET_COLS: u16 = 160;
pub const TARGET_ROWS: u16 = 50;

/// The geometry a window of `cols`×`rows` should be grown to, when it
/// should be grown at all. Pure, so tests can pin the policy.
pub fn grow_target(cols: u16, rows: u16) -> Option<(u16, u16)> {
    if cols >= TARGET_COLS && rows >= TARGET_ROWS {
        None
    } else {
        Some((cols.max(TARGET_COLS), rows.max(TARGET_ROWS)))
    }
}

/// Grow the terminal once at launch. Silent no-op when not attached to a
/// terminal, when the window is already roomy, or when the user opts out
/// with `TING_NO_RESIZE=1`.
pub fn grow_terminal() {
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal() {
        return;
    }
    if std::env::var_os("TING_NO_RESIZE")
        .map(|v| v != "0")
        .unwrap_or(false)
    {
        return;
    }
    let Ok((cols, rows)) = crossterm::terminal::size() else {
        return;
    };
    let Some((want_cols, want_rows)) = grow_target(cols, rows) else {
        return;
    };
    use std::io::Write;
    // CSI 8 ; rows ; cols t — the xterm window-manipulation sequence.
    print!("\x1b[8;{want_rows};{want_cols}t");
    let _ = std::io::stdout().flush();
    #[cfg(windows)]
    grow_windows_console(want_cols, want_rows);
    // One beat for the emulator to apply the geometry before the first
    // frame is measured.
    std::thread::sleep(std::time::Duration::from_millis(120));
}

#[cfg(windows)]
fn grow_windows_console(cols: u16, rows: u16) {
    use windows::Win32::System::Console::{
        GetConsoleScreenBufferInfo, GetStdHandle, SetConsoleScreenBufferSize, SetConsoleWindowInfo,
        CONSOLE_SCREEN_BUFFER_INFO, COORD, SMALL_RECT, STD_OUTPUT_HANDLE,
    };
    // Best effort: conhost may reject a resize mid-repaint; the escape
    // above already covers modern hosts.
    unsafe {
        let Ok(handle) = GetStdHandle(STD_OUTPUT_HANDLE) else {
            return;
        };
        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
        if GetConsoleScreenBufferInfo(handle, &mut info).is_err() {
            return;
        }
        let want_cols = cols.max(info.dwSize.X as u16) as i16;
        let want_rows = rows.max(info.dwSize.Y as u16) as i16;
        let _ = SetConsoleScreenBufferSize(
            handle,
            COORD {
                X: want_cols,
                Y: want_rows,
            },
        );
        let rect = SMALL_RECT {
            Left: 0,
            Top: 0,
            Right: (cols as i16 - 1).max(info.srWindow.Right),
            Bottom: (rows as i16 - 1).max(info.srWindow.Bottom),
        };
        let _ = SetConsoleWindowInfo(handle, windows::Win32::Foundation::TRUE, &rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_windows_grow_to_the_reference_size() {
        assert_eq!(grow_target(100, 30), Some((160, 50)));
        assert_eq!(grow_target(140, 40), Some((160, 50)));
        // Each dimension grows independently: a wide-but-short window
        // gains rows without losing columns.
        assert_eq!(grow_target(200, 30), Some((200, 50)));
        assert_eq!(grow_target(100, 60), Some((160, 60)));
    }

    #[test]
    fn roomy_windows_are_left_alone() {
        assert_eq!(grow_target(160, 50), None);
        assert_eq!(grow_target(180, 50), None);
        assert_eq!(grow_target(240, 80), None);
    }
}
