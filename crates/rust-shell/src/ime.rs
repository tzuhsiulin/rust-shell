//! IME candidate windows must stay visible (Microsoft Pinyin / Zhuyin).
//!
//! The shell avoids styles that hide or clip IME popups:
//! - no `WS_EX_LAYERED` color-key or `WS_EX_TRANSPARENT` on shell HWNDs
//! - desktop stays at the bottom of the z-order and is not topmost
//! - Start popup is activatable so composition can continue
//! - we never call `ImmDisableIME`

use windows::Win32::UI::WindowsAndMessaging::{
    WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// Desktop: tool window, no-activate, never topmost, never layered.
pub fn desktop_ex_style() -> WINDOW_EX_STYLE {
    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
}

/// Taskbar: app window so it can host buttons; topmost like a taskbar.
/// Not layered and not transparent, so IME candidate windows remain visible.
pub fn taskbar_ex_style() -> WINDOW_EX_STYLE {
    WS_EX_APPWINDOW | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
}

/// Start popup must be able to activate; IME candidate windows follow focus.
pub fn start_ex_style() -> WINDOW_EX_STYLE {
    WS_EX_TOOLWINDOW | WS_EX_TOPMOST
}
