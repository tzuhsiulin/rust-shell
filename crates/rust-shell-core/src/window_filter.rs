//! Top-level window filters for the taskbar button list.

/// Snapshot of the Win32 properties the taskbar cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub visible: bool,
    pub tool_window: bool,
    pub app_window: bool,
    pub owned: bool,
    pub cloaked: bool,
    pub no_activate: bool,
    pub is_root: bool,
    pub title_len: usize,
    pub is_shell_window: bool,
}

/// Whether a window should appear as a taskbar button.
///
/// Tool windows, owned popups, DWM-cloaked windows, untitled windows,
/// `WS_EX_NOACTIVATE` windows, child windows, and the shell's own windows are
/// excluded. `WS_EX_APPWINDOW` keeps a tool window if the app asked to appear
/// on the taskbar.
pub fn is_taskbar_window(window: WindowSnapshot) -> bool {
    if !window.visible || window.cloaked || window.is_shell_window || !window.is_root {
        return false;
    }
    if window.title_len == 0 {
        return false;
    }
    if window.no_activate && !window.app_window {
        return false;
    }
    if window.owned && !window.app_window {
        return false;
    }
    if window.tool_window && !window.app_window {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> WindowSnapshot {
        WindowSnapshot {
            visible: true,
            tool_window: false,
            app_window: false,
            owned: false,
            cloaked: false,
            no_activate: false,
            is_root: true,
            title_len: 4,
            is_shell_window: false,
        }
    }

    #[test]
    fn ordinary_top_level_window_is_listed() {
        assert!(is_taskbar_window(base()));
    }

    #[test]
    fn filters_tool_owned_cloaked_and_shell_windows() {
        let mut tool = base();
        tool.tool_window = true;
        assert!(!is_taskbar_window(tool));

        let mut owned = base();
        owned.owned = true;
        assert!(!is_taskbar_window(owned));

        let mut cloaked = base();
        cloaked.cloaked = true;
        assert!(!is_taskbar_window(cloaked));

        let mut shell = base();
        shell.is_shell_window = true;
        assert!(!is_taskbar_window(shell));
    }

    #[test]
    fn appwindow_overrides_toolwindow() {
        let mut window = base();
        window.tool_window = true;
        window.app_window = true;
        assert!(is_taskbar_window(window));
    }

    #[test]
    fn skips_noactivate_child_and_untitled_windows() {
        let mut no_activate = base();
        no_activate.no_activate = true;
        assert!(!is_taskbar_window(no_activate));

        let mut child = base();
        child.is_root = false;
        assert!(!is_taskbar_window(child));

        let mut untitled = base();
        untitled.title_len = 0;
        assert!(!is_taskbar_window(untitled));
    }

    #[test]
    fn appwindow_keeps_noactivate_window() {
        let mut window = base();
        window.no_activate = true;
        window.app_window = true;
        assert!(is_taskbar_window(window));
    }
}
