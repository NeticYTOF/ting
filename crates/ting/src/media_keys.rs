//! Global media keys on Windows: play/pause, next, previous.
//!
//! A dedicated Win32 message-loop thread registers VK_MEDIA_PLAY_PAUSE,
//! VK_MEDIA_NEXT_TRACK and VK_MEDIA_PREV_TRACK, forwarding each press to
//! the audio command channel. On non-Windows this module is a no-op.

#[cfg(target_os = "windows")]
pub fn spawn(tx: tokio::sync::mpsc::UnboundedSender<crate::audio::AudioCommand>) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, MOD_NOREPEAT, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, TranslateMessage, MSG, WM_HOTKEY, WM_QUIT,
    };
    std::thread::spawn(move || unsafe {
        // Hotkey ids 1..3. Global hotkeys are process-wide; one listener
        // only, so a second run simply fails to register and stays silent.
        let _ = RegisterHotKey(None, 1, MOD_NOREPEAT, VK_MEDIA_PLAY_PAUSE.0 as u32);
        let _ = RegisterHotKey(None, 2, MOD_NOREPEAT, VK_MEDIA_NEXT_TRACK.0 as u32);
        let _ = RegisterHotKey(None, 3, MOD_NOREPEAT, VK_MEDIA_PREV_TRACK.0 as u32);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if msg.message == WM_HOTKEY {
                let cmd = match msg.wParam.0 {
                    1 => Some(crate::audio::AudioCommand::PlayPause),
                    2 => Some(crate::audio::AudioCommand::Next),
                    3 => Some(crate::audio::AudioCommand::Prev),
                    _ => None,
                };
                if let Some(cmd) = cmd {
                    let _ = tx.send(cmd);
                }
            } else {
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }
            if msg.message == WM_QUIT {
                break;
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn spawn(_tx: tokio::sync::mpsc::UnboundedSender<crate::audio::AudioCommand>) {
    // No global media-key hook on this target; in-app keys still work.
}
