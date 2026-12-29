//! Which shell and accessibility events should rebuild the taskbar window list.
//!
//! The list itself still comes from `EnumWindows`. These predicates only decide
//! whether an incoming event is a reason to snapshot again. A 1-second poll is
//! not one of those reasons.

/// `HSHELL_WINDOWCREATED`
pub const HSHELL_WINDOWCREATED: u32 = 1;
/// `HSHELL_WINDOWDESTROYED`
pub const HSHELL_WINDOWDESTROYED: u32 = 2;
/// `HSHELL_WINDOWACTIVATED`
pub const HSHELL_WINDOWACTIVATED: u32 = 4;
/// `HSHELL_GETMINRECT`
pub const HSHELL_GETMINRECT: u32 = 5;
/// `HSHELL_REDRAW`
pub const HSHELL_REDRAW: u32 = 6;
/// `HSHELL_WINDOWREPLACED`
pub const HSHELL_WINDOWREPLACED: u32 = 13;
/// `HSHELL_WINDOWREPLACING`
pub const HSHELL_WINDOWREPLACING: u32 = 14;
/// `HSHELL_MONITORCHANGED`
pub const HSHELL_MONITORCHANGED: u32 = 16;
/// `HSHELL_HIGHBIT`
pub const HSHELL_HIGHBIT: u32 = 0x8000;
/// `HSHELL_RUDEAPPACTIVATED`
pub const HSHELL_RUDEAPPACTIVATED: u32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;

/// `EVENT_OBJECT_DESTROY`
pub const EVENT_OBJECT_DESTROY: u32 = 0x8001;
/// `EVENT_OBJECT_SHOW`
pub const EVENT_OBJECT_SHOW: u32 = 0x8002;
/// `EVENT_OBJECT_HIDE`
pub const EVENT_OBJECT_HIDE: u32 = 0x8003;
/// `EVENT_OBJECT_STATECHANGE`
pub const EVENT_OBJECT_STATECHANGE: u32 = 0x800A;
/// `EVENT_OBJECT_NAMECHANGE`
pub const EVENT_OBJECT_NAMECHANGE: u32 = 0x800C;
/// `EVENT_OBJECT_CLOAKED`
pub const EVENT_OBJECT_CLOAKED: u32 = 0x8017;
/// `EVENT_OBJECT_UNCLOAKED`
pub const EVENT_OBJECT_UNCLOAKED: u32 = 0x8018;
/// `EVENT_SYSTEM_FOREGROUND`
pub const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
/// `EVENT_SYSTEM_MINIMIZESTART`
pub const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
/// `EVENT_SYSTEM_MINIMIZEEND`
pub const EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
/// `OBJID_WINDOW`
pub const OBJID_WINDOW: i32 = 0;

/// Shell-hook codes whose low 15 bits should refresh the window list.
pub fn shell_hook_needs_window_refresh(code: u32) -> bool {
    matches!(
        code & !HSHELL_HIGHBIT,
        HSHELL_WINDOWCREATED
            | HSHELL_WINDOWDESTROYED
            | HSHELL_WINDOWACTIVATED
            | HSHELL_GETMINRECT
            | HSHELL_REDRAW
            | HSHELL_WINDOWREPLACED
            | HSHELL_WINDOWREPLACING
            | HSHELL_MONITORCHANGED
    )
}

/// WinEvents that change visibility, title, cloak, focus, or minimize state.
pub fn win_event_needs_window_refresh(event: u32, object_id: i32) -> bool {
    if event == EVENT_SYSTEM_FOREGROUND
        || event == EVENT_SYSTEM_MINIMIZESTART
        || event == EVENT_SYSTEM_MINIMIZEEND
    {
        return true;
    }
    if object_id != OBJID_WINDOW {
        return false;
    }
    matches!(
        event,
        EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_STATECHANGE
            | EVENT_OBJECT_NAMECHANGE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_UNCLOAKED
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_destroy_activate_and_cloak_refresh_the_list() {
        assert!(shell_hook_needs_window_refresh(HSHELL_WINDOWCREATED));
        assert!(shell_hook_needs_window_refresh(HSHELL_WINDOWDESTROYED));
        assert!(shell_hook_needs_window_refresh(HSHELL_RUDEAPPACTIVATED));
        assert!(win_event_needs_window_refresh(
            EVENT_OBJECT_CLOAKED,
            OBJID_WINDOW
        ));
        assert!(win_event_needs_window_refresh(EVENT_SYSTEM_FOREGROUND, 0));
    }

    #[test]
    fn unrelated_events_do_not_refresh_the_list() {
        assert!(!shell_hook_needs_window_refresh(3));
        assert!(!win_event_needs_window_refresh(EVENT_OBJECT_SHOW, 1));
        assert!(!win_event_needs_window_refresh(0x8000, OBJID_WINDOW));
    }
}
