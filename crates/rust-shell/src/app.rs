use crate::desktop;
use crate::dpi::{dpi_for_window, enable_per_monitor_dpi};
use crate::ime::start_ex_style;
use crate::launch::{detach_console_and_sanitize_stdio, spawn_quiet};
use crate::render::{
    paint_desktop as gdi_paint_desktop, paint_start, paint_taskbar as gdi_paint_taskbar, HitTarget,
    ShellEffects, TaskbarPaint,
};
use crate::start_menu::{enumerate_start_menu, launch_start_item, StartItem};
use crate::taskbar;
use crate::theme::{apply_fluent_chrome, effect_settings, Theme};
use crate::window_list::{activate_window, enumerate_task_windows, TaskWindow};
use rust_shell_core::{scale_px, EffectsLayer, TaskbarLayout};
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, EWX_LOGOFF, EWX_REBOOT, EWX_SHUTDOWN, SHUTDOWN_REASON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    RegisterClassW, ShowWindow, TranslateMessage, HMENU, IDC_ARROW, MSG, SW_SHOW, WM_DESTROY,
    WM_LBUTTONUP, WM_PAINT, WNDCLASSW, WS_POPUP,
};

const START_CLASS: windows::core::PCWSTR = w!("RustShellStart");

thread_local! {
    static STATE: RefCell<AppState> = RefCell::new(AppState::default());
}

#[derive(Default)]
struct AppState {
    dev: bool,
    desktop: isize,
    taskbar: isize,
    start: isize,
    windows: Vec<TaskWindow>,
    start_items: Vec<StartItem>,
    taskbar_hits: Vec<(RECT, HitTarget)>,
    start_hits: Vec<(RECT, HitTarget)>,
    effects: Option<ShellEffects>,
}

pub fn run(dev: bool) -> windows::core::Result<()> {
    if !dev {
        detach_console_and_sanitize_stdio();
    }
    crate::runtime::refuse_if_elevated().map_err(|e| windows::core::Error::new(windows::core::HRESULT(0x80004005u32 as i32), e))?;
    let _mutex = crate::runtime::claim_single_instance()?;
    if !dev {
        crate::runtime::start_shell_app_runtime();
    }
    enable_per_monitor_dpi();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }

    desktop::register()?;
    taskbar::register()?;
    register_start()?;

    let theme = Theme::current();
    let mut effects = ShellEffects::create(effect_settings());

    let desktop_hwnd = if dev {
        HWND::default()
    } else {
        desktop::create(theme)?
    };
    let taskbar_hwnd = taskbar::create(theme)?;
    if let Err(error) = effects.attach_functional_window(taskbar_hwnd.0 as isize) {
        eprintln!("composition attach failed: {error}");
    }

    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.dev = dev;
        state.desktop = desktop_hwnd.0 as isize;
        state.taskbar = taskbar_hwnd.0 as isize;
        state.start_items = enumerate_start_menu();
        state.effects = Some(effects);
    });
    refresh_taskbar();

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

pub fn paint_desktop(hwnd: HWND) {
    gdi_paint_desktop(hwnd, Theme::current());
}

pub fn paint_taskbar(hwnd: HWND) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let dpi = dpi_for_window(hwnd);
        let paint = TaskbarPaint {
            layout: TaskbarLayout::for_dpi(dpi),
            theme: Theme::current(),
            windows: &state.windows,
            clock: &clock_text(),
        };
        state.taskbar_hits = gdi_paint_taskbar(hwnd, &paint);
    });
}

pub fn refresh_taskbar() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let shell = [state.desktop, state.taskbar, state.start];
        state.windows = enumerate_task_windows(&shell);
        if state.taskbar != 0 {
            let hwnd = HWND(state.taskbar as *mut _);
            taskbar::position_appbar(hwnd);
            unsafe {
                if !windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true).as_bool()
                {
                    eprintln!("InvalidateRect failed");
                }
            }
        }
    });
}

pub fn taskbar_click(x: i32, y: i32) {
    let target = STATE.with(|state| {
        let state = state.borrow();
        state
            .taskbar_hits
            .iter()
            .find(|(rect, _)| hit(*rect, x, y))
            .map(|(_, target)| target.clone())
    });
    match target {
        Some(HitTarget::Start) => toggle_start(),
        Some(HitTarget::Window(hwnd)) => activate_window(hwnd),
        _ => {}
    }
}

pub fn taskbar_key(vk: u32) {
    const VK_RETURN: u32 = 0x0D;
    const VK_ESCAPE: u32 = 0x1B;
    const VK_SPACE: u32 = 0x20;
    match vk {
        VK_RETURN | VK_SPACE => toggle_start(),
        VK_ESCAPE => close_start(),
        _ => {}
    }
}

fn toggle_start() {
    let open = STATE.with(|state| state.borrow().start != 0);
    if open {
        close_start();
    } else {
        let _ = open_start();
    }
}

fn open_start() -> windows::core::Result<()> {
    let theme = Theme::current();
    unsafe {
        let instance = crate::win::module_instance()?;
        let taskbar = STATE.with(|state| HWND(state.borrow().taskbar as *mut _));
        let dpi = dpi_for_window(taskbar);
        let width = scale_px(360, dpi);
        let height = scale_px(520, dpi);
        let mut rect = RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(taskbar, &mut rect);
        let hwnd = CreateWindowExW(
            start_ex_style(),
            START_CLASS,
            w!("rust-shell start"),
            WS_POPUP,
            rect.left + scale_px(12, dpi),
            rect.top - height - scale_px(8, dpi),
            width,
            height,
            None,
            None::<HMENU>,
            Some(instance),
            None,
        )?;
        apply_fluent_chrome(hwnd, theme.dark);
        crate::theme::apply_backdrop(hwnd, crate::theme::Backdrop::Acrylic);
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.start = hwnd.0 as isize;
            state.start_items = enumerate_start_menu();
            if let Some(effects) = state.effects.as_mut() {
                let _ = effects.attach_functional_window(hwnd.0 as isize);
                let _ = effects.play_popover_open();
            }
        });
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    Ok(())
}

fn close_start() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.start != 0 {
            unsafe {
                let _ = DestroyWindow(HWND(state.start as *mut _));
            }
            state.start = 0;
        }
    });
}

fn register_start() -> windows::core::Result<()> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(start_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: START_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(crate::win::last_error());
        }
    }
    Ok(())
}

unsafe extern "system" fn start_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                let dpi = dpi_for_window(hwnd);
                state.start_hits = paint_start(hwnd, Theme::current(), dpi, &state.start_items);
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            start_click(x, y);
            LRESULT(0)
        }
        WM_DESTROY => {
            STATE.with(|state| state.borrow_mut().start = 0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn start_click(x: i32, y: i32) {
    let action = STATE.with(|state| {
        let state = state.borrow();
        state
            .start_hits
            .iter()
            .find(|(rect, _)| hit(*rect, x, y))
            .map(|(_, target)| target.clone())
    });
    match action {
        Some(HitTarget::StartItem(index)) => {
            let item = STATE.with(|state| state.borrow().start_items.get(index).cloned());
            if let Some(item) = item {
                launch_start_item(&item);
            }
            close_start();
        }
        Some(HitTarget::LogOff) => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_LOGOFF, SHUTDOWN_REASON(0));
            }
        }
        Some(HitTarget::Restart) => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_REBOOT, SHUTDOWN_REASON(0));
            }
        }
        Some(HitTarget::ShutDown) => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_SHUTDOWN, SHUTDOWN_REASON(0));
            }
        }
        Some(HitTarget::LaunchExplorer) => {
            close_start();
            let explorer = PathBuf::from(r"C:\Windows\explorer.exe");
            let _ = spawn_quiet(explorer);
        }
        _ => {}
    }
}

fn hit(rect: RECT, x: i32, y: i32) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

fn clock_text() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}", now.wHour, now.wMinute)
}
