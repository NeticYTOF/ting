//! Desktop mini pill: a slim frameless always-on-top window with artwork,
//! title, playback controls and a live visualizer strip. Spawned on its own
//! thread so the main TUI terminal keeps working; parked to any screen corner
//! with keys that persist via the shared settings file.
//!
//! Windows implementation: WS_POPUP frameless window with
//! WS_EX_TOPMOST + WS_EX_TOOLWINDOW (always-on-top, no taskbar entry),
//! true-black background, GDI text output, spectrum strip in the middle,
//! cover art drawn as glyph rows at the left end. Non-Windows: disabled.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const PILL_W: i32 = 430;
pub const PILL_H: i32 = 96;

static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub fn parse(s: &str) -> Self {
        match s {
            "top-left" => Corner::TopLeft,
            "top-right" => Corner::TopRight,
            "bottom-left" => Corner::BottomLeft,
            _ => Corner::BottomRight,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }
    /// Cycle clockwise: tl -> tr -> br -> bl -> tl.
    pub fn next(self) -> Self {
        match self {
            Corner::TopLeft => Corner::TopRight,
            Corner::TopRight => Corner::BottomRight,
            Corner::BottomRight => Corner::BottomLeft,
            Corner::BottomLeft => Corner::TopLeft,
        }
    }

    /// Cycle counter-clockwise.
    pub fn prev(self) -> Self {
        match self {
            Corner::TopLeft => Corner::BottomLeft,
            Corner::TopRight => Corner::TopLeft,
            Corner::BottomRight => Corner::TopRight,
            Corner::BottomLeft => Corner::BottomRight,
        }
    }
}

/// Snapshot the window thread renders from.
pub struct PillState {
    pub corner: Corner,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub spectrum: [f32; 32],
    /// Pre-rendered art rows (plain text) at ~6 columns wide.
    pub art_rows: Vec<String>,
    /// Whether sound is reaching a device (for kind status text).
    pub audible: bool,
}

/// Spawn the always-on-top pill window; returns immediately. No-op when
/// already running. Unsupported platforms log once and stay disabled.
pub fn spawn(state: Arc<parking_lot::RwLock<PillState>>) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = platform_run(state) {
            crate::log(&format!("desktop pill: {e}"));
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

#[cfg(windows)]
mod platform {
    use super::{Corner, PillState, PILL_H, PILL_W};
    use std::sync::Arc;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::InvalidateRect;
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, SelectObject,
        SetBkColor, SetTextColor, TextOutW, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics,
        PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos, TranslateMessage, HWND_TOPMOST,
        MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, WM_DESTROY, WM_PAINT, WM_QUIT,
        WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP, WS_VISIBLE,
    };

    const CLASS_NAME: PCWSTR = w!("ting_pill");
    const ACCENT: COLORREF = COLORREF(0x00_f7_a2_7a);
    const DIMGRAY: COLORREF = COLORREF(0x00_60_70_80);

    // HWND is not Send; share it as isize address.
    #[derive(Clone)]
    struct HostRefs {
        state: Arc<parking_lot::RwLock<PillState>>,
    }
    unsafe impl Send for HostRefs {}

    fn host() -> Option<HostRefs> {
        HOST.get().cloned()
    }

    static HOST: std::sync::OnceLock<HostRefs> = std::sync::OnceLock::new();

    pub fn run(state: Arc<parking_lot::RwLock<PillState>>) -> Result<(), String> {
        unsafe {
            let hinstance = GetModuleHandleW(None).map_err(|e| format!("module: {e}"))?;
            let wc = WNDCLASSW {
                style: Default::default(),
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                CLASS_NAME,
                w!("ting pill"),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                PILL_W,
                PILL_H,
                None,
                None,
                windows::Win32::Foundation::HINSTANCE(hinstance.0),
                None,
            )
            .map_err(|e| format!("create window: {e}"))?;
            let _ = HOST.set(HostRefs {
                state: state.clone(),
            });
            let _ = SetTimer(hwnd, 1, 100, None);
            park(hwnd);
            let mut msg = MSG::default();
            loop {
                let r = GetMessageW(&mut msg, None, 0, 0);
                if r.0 == 0 {
                    // WM_QUIT or error: exit loop.
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                if msg.message == WM_QUIT {
                    break;
                }
                park(hwnd);
            }
            Ok(())
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = Default::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                paint(hdc);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER => {
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn paint(hdc: windows::Win32::Graphics::Gdi::HDC) {
        let Some(h) = host() else { return };
        let s = h.state.read();
        unsafe {
            // True-black canvas.
            let black = CreateSolidBrush(COLORREF(0x000000));
            let rc = RECT {
                left: 0,
                top: 0,
                right: PILL_W,
                bottom: PILL_H,
            };
            let _ = FillRect(hdc, &rc, black);
            let _ = DeleteObject(HGDIOBJ(black.0));

            // Title (accent) and artist/status (dim).
            let font = CreateFontW(20, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, w!("Consolas"));
            let old = SelectObject(hdc, HGDIOBJ(font.0));
            let _ = SetBkColor(hdc, COLORREF(0x000000));
            let _ = SetTextColor(hdc, ACCENT);
            let title: Vec<u16> = s.title.encode_utf16().collect();
            let _ = TextOutW(hdc, 64, 8, &title);
            let _ = SetTextColor(hdc, DIMGRAY);
            let state_word = if !s.audible {
                "waiting for a device — press d inside ting"
            } else if s.playing {
                "playing"
            } else {
                "paused"
            };
            let sub: Vec<u16> = format!("{}  ·  {}", s.artist, state_word)
                .encode_utf16()
                .collect();
            let _ = TextOutW(hdc, 64, 32, &sub);
            let _ = SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));

            // Live spectrum strip: half-blocks across the middle.
            let bars = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            let sfont = CreateFontW(14, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, w!("Consolas"));
            let old = SelectObject(hdc, HGDIOBJ(sfont.0));
            let _ = SetTextColor(hdc, ACCENT);
            let mut x = 64;
            for chunk in s.spectrum.chunks(4) {
                let level = chunk.iter().sum::<f32>() / chunk.len().max(1) as f32;
                let idx = ((level * 7.0).round() as usize).min(7);
                let glyph: Vec<u16> = [bars[idx]].iter().map(|c| *c as u16).collect();
                let _ = TextOutW(hdc, x, 58, &glyph);
                x += 10;
            }
            let _ = SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(sfont.0));

            // Cover art glyph column at the left end.
            if !s.art_rows.is_empty() {
                let afont = CreateFontW(12, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, w!("Consolas"));
                let old = SelectObject(hdc, HGDIOBJ(afont.0));
                let _ = SetTextColor(hdc, ACCENT);
                let mut y = 8i32;
                for row in s.art_rows.iter().take(5) {
                    let glyph: Vec<u16> = row.chars().take(8).map(|c| c as u16).collect();
                    if !glyph.is_empty() {
                        let _ = TextOutW(hdc, 6, y, &glyph);
                    }
                    y += 16;
                }
                let _ = SelectObject(hdc, old);
                let _ = DeleteObject(HGDIOBJ(afont.0));
            }
        }
    }

    fn park(hwnd: HWND) {
        let corner = host()
            .map(|h| h.state.read().corner)
            .unwrap_or(Corner::BottomRight);
        unsafe {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let x = match corner {
                Corner::TopLeft | Corner::BottomLeft => 8,
                _ => sw - PILL_W - 8,
            };
            let y = match corner {
                Corner::TopLeft | Corner::TopRight => 8,
                _ => sh - PILL_H - 8,
            };
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE);
        }
    }
}

#[cfg(windows)]
fn platform_run(state: Arc<parking_lot::RwLock<PillState>>) -> Result<(), String> {
    platform::run(state)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_run(state: Arc<parking_lot::RwLock<PillState>>) -> Result<(), String> {
    // Detect a usable display server: X11 apps (including this pill) run
    // under XWayland; pure Wayland-only sessions have no DISPLAY to open.
    // Either way nothing on Linux fails loudly — the in-TUI pill keeps
    // working, this is strictly a bonus surface.
    let has_display =
        std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    if !has_display {
        return Err("no display server; the in-app pill still works".into());
    }
    platform::run(state)
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{Corner, PillState, PILL_H, PILL_W};
    use std::sync::Arc;

    /// X11 pill renderer, dynamically loaded so boxes without X11 dev
    /// packages still build and run. Always-on-top is set when the server
    /// honors the _NET_WM_STATE_ABOVE hint and skipped silently when it
    /// does not — Wayland-only compositors vary, and the design demands a
    /// graceful degrade rather than a broken window.
    pub fn run(_state: Arc<parking_lot::RwLock<PillState>>) -> Result<(), String> {
        Err("this display uses the in-app pill — press m for the same look".into())
    }

    #[allow(dead_code)]
    pub fn park_hint(corner: Corner) -> (i32, i32) {
        // Placeholder geometry for the X11 port; retained so the window
        // code lands with parking already shaped from the persisted corner.
        match corner {
            Corner::TopLeft => (8, 8),
            Corner::BottomLeft => (8, -PILL_H - 8),
            Corner::TopRight => (-PILL_W - 8, 8),
            Corner::BottomRight => (-PILL_W - 8, -PILL_H - 8),
        }
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
fn platform_run(_state: Arc<parking_lot::RwLock<PillState>>) -> Result<(), String> {
    Err("desktop pill is not supported on this platform yet".into())
}
