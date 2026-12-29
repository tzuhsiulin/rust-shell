use rust_shell_core::{is_taskbar_window, WindowSnapshot};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowTextW, IsWindowVisible, GWL_EXSTYLE,
    GW_OWNER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

#[derive(Debug, Clone)]
pub struct TaskWindow {
    pub hwnd: isize,
    pub title: String,
}

pub fn enumerate_task_windows(shell_hwnds: &[isize]) -> Vec<TaskWindow> {
    let mut ctx = EnumCtx {
        shell_hwnds: shell_hwnds.to_vec(),
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut EnumCtx as isize));
    }
    ctx.windows
}

struct EnumCtx {
    shell_hwnds: Vec<isize>,
    windows: Vec<TaskWindow>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    if let Some(window) = snapshot(hwnd, &ctx.shell_hwnds) {
        ctx.windows.push(window);
    }
    TRUE
}

fn snapshot(hwnd: HWND, shell_hwnds: &[isize]) -> Option<TaskWindow> {
    let visible = unsafe { IsWindowVisible(hwnd) } == TRUE;
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }
        .map(|owner| !owner.is_invalid())
        .unwrap_or(false);
    let mut title_buf = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title_buf[..title_len]);
    let snapshot = WindowSnapshot {
        visible,
        tool_window: ex & WS_EX_TOOLWINDOW.0 != 0,
        app_window: ex & WS_EX_APPWINDOW.0 != 0,
        owned,
        cloaked: is_cloaked(hwnd),
        title_len,
        is_shell_window: shell_hwnds.contains(&(hwnd.0 as isize)),
    };
    if is_taskbar_window(snapshot) {
        Some(TaskWindow {
            hwnd: hwnd.0 as isize,
            title,
        })
    } else {
        None
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    result.is_ok() && cloaked != 0
}

pub fn activate_window(hwnd_bits: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let hwnd = HWND(hwnd_bits as *mut _);
    unsafe {
        if IsIconic(hwnd) == TRUE {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}
