use crate::desktop;
use crate::dpi::{dpi_for_window, enable_per_monitor_dpi};
use crate::icons::{current_user_name, IconCache, WM_START_ICONS};
use crate::ime::start_ex_style;
use crate::launch::{detach_console_and_sanitize_stdio, spawn_quiet};
use crate::render::{
    paint_desktop as gdi_paint_desktop, paint_search_edit, paint_start,
    paint_taskbar as gdi_paint_taskbar, HitTarget, ShellEffects, StartPaint, TaskbarPaint,
};
use crate::start_menu::{enumerate_start_menu, launch_start_item, StartItem};
use crate::taskbar;
use crate::theme::{apply_start_backdrop, effect_settings, log_start_window_chrome, Theme};
use crate::window_list::{activate_window, enumerate_task_windows, TaskWindow};
use rust_shell_core::{
    all_apps_rows, filter_start_indices, jump_key_enabled, jump_keys, next_enabled_jump_key,
    scale_px, sort_all_apps_indices, sort_start_indices, split_start_browse, start_motion_offset,
    start_popup_height, start_popup_left, start_scene, taskbar_scene, AllAppsRow, EffectsLayer,
    StartFocus, StartView, TaskbarLayout, TraySpec, START_MOTION_MS, START_MOTION_OFFSET_PX,
    START_WIDTH,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, EndPaint, InvalidateRect, SetBkColor, SetTextColor, UpdateWindow,
    PAINTSTRUCT,
};
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, EWX_LOGOFF, EWX_REBOOT, EWX_SHUTDOWN, SHUTDOWN_REASON,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_LWIN, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, PostMessageW,
    RegisterClassW, SendMessageW, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    CS_DROPSHADOW, EN_CHANGE, ES_AUTOHSCROLL, GWLP_WNDPROC, HMENU, IDC_ARROW, MSG,
    SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOW, WA_INACTIVE,
    WM_ACTIVATE, WM_APP, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_KILLFOCUS, WM_LBUTTONUP, WM_PAINT, WM_SETFOCUS, WNDCLASSW, WNDPROC, WS_CHILD,
    WS_CLIPCHILDREN, WS_POPUP, WS_VISIBLE,
};

const START_CLASS: windows::core::PCWSTR = w!("RustShellStart");
const WM_START_DEACTIVATE: u32 = WM_APP + 8;
const WM_START_MOTION_TICK: u32 = WM_APP + 9;

thread_local! {
    static REFRESHING_TASKBAR: Cell<bool> = const { Cell::new(false) };
}

struct TaskbarPaintSnapshot {
    dpi: u32,
    windows: Vec<TaskWindow>,
    clock: String,
    date: String,
    hover: Option<HitTarget>,
    pressed: Option<HitTarget>,
    icons: std::collections::HashMap<std::path::PathBuf, isize>,
    overflow_open: bool,
    mica: bool,
}

struct StartPaintSnapshot {
    dpi: u32,
    items: Vec<StartItem>,
    visible: Vec<usize>,
    recommended_count: usize,
    query: String,
    focus: StartFocus,
    hover: Option<HitTarget>,
    pressed: Option<HitTarget>,
    power_open: bool,
    all_apps: bool,
    scroll: i32,
    jump_open: bool,
    jump_progress: f32,
    scrollbar_visible: bool,
    rows: Vec<AllAppsRow>,
    user_name: String,
    icons: std::collections::HashMap<std::path::PathBuf, isize>,
    acrylic: bool,
}

thread_local! {
    static STATE: RefCell<AppState> = RefCell::new(AppState::default());
}

#[derive(Default)]
struct AppState {
    dev: bool,
    desktop: isize,
    taskbar: isize,
    taskbars: Vec<isize>,
    start: isize,
    start_edit: isize,
    windows: Vec<TaskWindow>,
    start_items: Vec<StartItem>,
    start_visible: Vec<usize>,
    start_query: String,
    start_focus: StartFocus,
    taskbar_hits: Vec<(isize, RECT, HitTarget)>,
    start_hits: Vec<(RECT, HitTarget)>,
    hover: Option<HitTarget>,
    pressed: Option<HitTarget>,
    start_hover: Option<HitTarget>,
    start_pressed: Option<HitTarget>,
    power_open: bool,
    all_apps: bool,
    jump_open: bool,
    jump_closing: bool,
    jump_anim_ms: u32,
    start_motion_ms: u32,
    start_motion_started: Option<Instant>,
    start_closing: bool,
    start_rest_x: i32,
    start_rest_y: i32,
    start_scroll: i32,
    start_scroll_target: i32,
    scrollbar_visible: bool,
    user_name: String,
    icons: IconCache,
    recent_apps: Vec<String>,
    recommended_count: usize,
    clock: String,
    date: String,
    search_brush: isize,
    start_acrylic: bool,
    taskbar_mica: Vec<isize>,
    effects: Option<ShellEffects>,
}

const SEARCH_ID: isize = 100;
static EDIT_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static START_MOTION_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn run(dev: bool) -> windows::core::Result<()> {
    if !dev {
        detach_console_and_sanitize_stdio();
    }
    if !dev {
        crate::runtime::refuse_if_elevated().map_err(|e| {
            windows::core::Error::new(windows::core::HRESULT(0x80004005u32 as i32), e)
        })?;
    }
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
    let effects = ShellEffects::create(effect_settings());

    let capture_desktop = std::env::var("RUST_SHELL_CAPTURE_DESKTOP")
        .ok()
        .is_some_and(|value| value == "1");
    let desktop_hwnd = if dev && !capture_desktop {
        HWND::default()
    } else {
        desktop::create(theme)?
    };
    if !dev {
        crate::tray::register()?;
        let _ = crate::tray::create()?;
    }
    let taskbar_hwnds = taskbar::create_all(theme)?;
    let taskbar_hwnd = taskbar_hwnds[0];

    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.dev = dev;
        state.desktop = desktop_hwnd.0 as isize;
        state.taskbar = taskbar_hwnd.0 as isize;
        state.taskbars = taskbar_hwnds.iter().map(|hwnd| hwnd.0 as isize).collect();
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

pub fn set_taskbar_mica(hwnd: HWND, mica: bool) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let bits = hwnd.0 as isize;
        state.taskbar_mica.retain(|bar| *bar != bits);
        if mica {
            state.taskbar_mica.push(bits);
        }
    });
}

pub fn taskbar_mica(hwnd: HWND) -> bool {
    STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.taskbar_mica.contains(&(hwnd.0 as isize)))
            .unwrap_or(false)
    })
}

fn validate_paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let _ = BeginPaint(hwnd, &mut ps);
        let _ = EndPaint(hwnd, &ps);
    }
}

pub fn paint_taskbar(hwnd: HWND) {
    let dpi = dpi_for_window(hwnd);
    let overflow_open = crate::tray::overflow_open();
    let snapshot = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return None;
        };
        if state.clock.is_empty() {
            state.clock = clock_text();
            state.date = date_text();
        }
        if state.icons.drain() {
            request_taskbar_icons(&mut state);
        }
        Some(TaskbarPaintSnapshot {
            dpi,
            windows: state.windows.clone(),
            clock: state.clock.clone(),
            date: state.date.clone(),
            hover: state.hover.clone(),
            pressed: state.pressed.clone(),
            icons: state.icons.snapshot(false),
            overflow_open,
            mica: state.taskbar_mica.contains(&(hwnd.0 as isize)),
        })
    });
    let Some(snapshot) = snapshot else {
        validate_paint(hwnd);
        return;
    };
    let icon_for = |path: &std::path::Path| snapshot.icons.get(path).copied();
    let paint = TaskbarPaint {
        layout: TaskbarLayout::for_dpi(snapshot.dpi),
        theme: Theme::current(),
        windows: &snapshot.windows,
        clock: &snapshot.clock,
        date: &snapshot.date,
        hover: snapshot.hover.clone(),
        pressed: snapshot.pressed.clone(),
        icon_for: &icon_for,
        tray: taskbar_tray_spec(),
        overflow_open: snapshot.overflow_open,
        mica: snapshot.mica,
    };
    let hits = gdi_paint_taskbar(hwnd, &paint);
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        state
            .taskbar_hits
            .retain(|(bar, _, _)| *bar != hwnd.0 as isize);
        state.taskbar_hits.extend(
            hits.into_iter()
                .map(|(rect, target)| (hwnd.0 as isize, rect, target)),
        );
    });
}

pub fn refresh_taskbar() {
    if REFRESHING_TASKBAR.with(|flag| flag.replace(true)) {
        return;
    }
    struct ClearRefresh;
    impl Drop for ClearRefresh {
        fn drop(&mut self) {
            REFRESHING_TASKBAR.with(|flag| flag.set(false));
        }
    }
    let _guard = ClearRefresh;

    // EnumWindows and SHAppBarMessage dispatch window messages. Holding
    // STATE across those calls re-enters Start/taskbar procs and panics.
    let shell = STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            return None;
        };
        let mut shell = vec![state.desktop, state.start];
        shell.extend(state.taskbars.iter().copied());
        Some(shell)
    });
    let Some(shell) = shell else {
        return;
    };
    let windows = enumerate_task_windows(&shell);
    let bars = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return Vec::new();
        };
        state.windows = windows;
        request_taskbar_icons(&mut state);
        state.taskbars.clone()
    });
    for bar in bars {
        let hwnd = HWND(bar as *mut _);
        taskbar::position_appbar(hwnd);
        invalidate(hwnd);
    }
}

pub fn refresh_clock() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let next = clock_text();
        let next_date = date_text();
        if next == state.clock && next_date == state.date {
            return;
        }
        state.clock = next;
        state.date = next_date;
        for bar in state.taskbars.clone() {
            invalidate(HWND(bar as *mut _));
        }
    });
}

pub fn drain_taskbar_icons(hwnd: HWND) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        if state.icons.drain() {
            request_taskbar_icons(&mut state);
            for bar in state.taskbars.clone() {
                invalidate(HWND(bar as *mut _));
            }
        } else {
            invalidate(hwnd);
        }
    });
}

pub fn taskbar_hover(hwnd: HWND, x: i32, y: i32) {
    track_mouse_leave(hwnd);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let next = state
            .taskbar_hits
            .iter()
            .find(|(bar, rect, _)| *bar == hwnd.0 as isize && hit(*rect, x, y))
            .map(|(_, _, target)| target.clone());
        if next != state.hover {
            state.hover = next;
            invalidate(hwnd);
        }
    });
}

pub fn taskbar_hover_clear() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.hover.is_some() {
            state.hover = None;
            for bar in state.taskbars.clone() {
                invalidate(HWND(bar as *mut _));
            }
        }
    });
}

pub fn primary_taskbar() -> Option<isize> {
    STATE.with(|state| {
        let taskbar = state.borrow().taskbar;
        if taskbar == 0 {
            None
        } else {
            Some(taskbar)
        }
    })
}

pub(crate) fn invalidate(hwnd: HWND) {
    unsafe {
        if !windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true).as_bool() {
            eprintln!("InvalidateRect failed");
        }
    }
}

fn track_mouse_leave(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    let mut track = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = TrackMouseEvent(&mut track);
    }
}

pub fn taskbar_press(hwnd: HWND, x: i32, y: i32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.pressed = state
            .taskbar_hits
            .iter()
            .find(|(bar, rect, _)| *bar == hwnd.0 as isize && hit(*rect, x, y))
            .map(|(_, _, target)| target.clone());
        invalidate(hwnd);
    });
}

pub fn taskbar_right_click(hwnd: HWND, x: i32, y: i32) {
    let target = STATE.with(|state| {
        state
            .borrow()
            .taskbar_hits
            .iter()
            .find(|(bar, rect, _)| *bar == hwnd.0 as isize && hit(*rect, x, y))
            .map(|(_, _, target)| target.clone())
    });
    if let Some(HitTarget::TrayApp(index)) = target {
        crate::tray::forward(index, false, 0x0205);
    }
}

pub fn taskbar_click(hwnd: HWND, x: i32, y: i32) {
    let target = STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.pressed = None;
        state
            .taskbar_hits
            .iter()
            .find(|(bar, rect, _)| *bar == hwnd.0 as isize && hit(*rect, x, y))
            .map(|(_, _, target)| target.clone())
    });
    match target {
        Some(HitTarget::Start) => toggle_start(),
        Some(HitTarget::Search) => open_taskbar_search(),
        Some(HitTarget::TaskView) => send_win_chord(VK_TAB.0),
        Some(HitTarget::ShowDesktop) => send_win_chord(b'D' as u16),
        Some(HitTarget::Window(hwnd)) => activate_window(hwnd),
        Some(HitTarget::TrayApp(index)) => {
            crate::tray::forward(index, false, 0x0202);
            crate::tray::hide_overflow();
        }
        Some(HitTarget::TrayOverflow) => {
            let dpi = dpi_for_window(hwnd);
            let titles: Vec<String> = STATE.with(|state| {
                state
                    .borrow()
                    .windows
                    .iter()
                    .map(|window| window.title.clone())
                    .collect()
            });
            let title_refs: Vec<&str> = titles.iter().map(String::as_str).collect();
            let mut rect = windows::Win32::Foundation::RECT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
            }
            let scene = rust_shell_core::taskbar_scene(
                rect.right - rect.left,
                rect.bottom - rect.top,
                dpi,
                &title_refs,
                taskbar_tray_spec(),
            );
            crate::tray::toggle_overflow(hwnd, scene.tray_overflow);
        }
        Some(HitTarget::Clock) | Some(HitTarget::TraySystemPill) => {
            crate::tray::hide_overflow();
        }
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

fn taskbar_tray_spec() -> TraySpec {
    if std::env::var("RUST_SHELL_PREVIEW_TRAY").ok().as_deref() == Some("1") {
        TraySpec::preview()
    } else {
        TraySpec::live(crate::tray::icons().len())
    }
}

fn send_win_chord(vk: u16) {
    unsafe {
        let inputs = [
            keyboard_input(VK_LWIN.0, false),
            keyboard_input(vk, false),
            keyboard_input(vk, true),
            keyboard_input(VK_LWIN.0, true),
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn keyboard_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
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

fn open_taskbar_search() {
    let open = STATE.with(|state| state.borrow().start != 0);
    if !open {
        let _ = open_start();
        return;
    }
    STATE.with(|state| {
        let edit = state.borrow().start_edit;
        if edit != 0 {
            unsafe {
                let _ = SetFocus(Some(HWND(edit as *mut _)));
            }
        }
        state.borrow_mut().start_focus = StartFocus::Search;
    });
}

fn start_allows_animation() -> bool {
    STATE.with(|state| start_allows_animation_locked(&state.borrow()))
}

fn open_start() -> windows::core::Result<()> {
    if STATE.with(|state| state.borrow().start != 0) {
        return Ok(());
    }
    let theme = Theme::flyout();
    unsafe {
        let instance = crate::win::module_instance()?;
        let taskbar = STATE.with(|state| HWND(state.borrow().taskbar as *mut _));
        let dpi = dpi_for_window(taskbar);
        let width = scale_px(START_WIDTH, dpi);
        let items = enumerate_start_menu();
        let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
        let mut visible = filter_start_indices(&names, "");
        sort_start_indices(&names, &mut visible);
        let (pinned, _, _) = split_start_browse(visible.len(), false);
        let recommended = recent_recommended_count(&items, &visible, pinned);
        let height = start_popup_height(dpi, pinned, recommended, 0, false);
        let (popup_left, popup_top) = start_popup_origin(taskbar, dpi, width, height);
        let animate = start_allows_animation();
        let offset = if animate {
            scale_px(START_MOTION_OFFSET_PX, dpi)
        } else {
            0
        };
        let hwnd = CreateWindowExW(
            start_ex_style(),
            START_CLASS,
            w!("rust-shell start"),
            WS_POPUP | WS_CLIPCHILDREN,
            popup_left,
            popup_top + offset,
            width,
            height,
            None,
            None::<HMENU>,
            Some(instance),
            None,
        )?;
        let acrylic = apply_start_backdrop(hwnd, theme.dark);
        log_start_window_chrome(hwnd, true);
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.start = hwnd.0 as isize;
            state.start_acrylic = acrylic;
            state.start_items = items;
            state.start_query.clear();
            state.start_focus = StartFocus::Search;
            state.power_open = false;
            state.all_apps = false;
            state.jump_open = false;
            state.jump_closing = false;
            state.jump_anim_ms = 150;
            state.start_motion_ms = if animate { 0 } else { START_MOTION_MS };
            state.start_motion_started = None;
            state.start_closing = false;
            state.start_rest_x = popup_left;
            state.start_rest_y = popup_top;
            state.start_scroll = 0;
            state.start_scroll_target = 0;
            state.start_hover = None;
            state.start_pressed = None;
            if state.user_name.is_empty() {
                state.user_name = current_user_name();
            }
            state.recent_apps = load_recent_apps();
            refresh_start_visible(&mut state);
            request_start_icons(&mut state);
            if let Some(effects) = state.effects.as_mut() {
                let _ = effects.play_popover_open();
            }
        });
        create_search_edit(hwnd, dpi)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        if animate {
            STATE.with(|state| {
                state.borrow_mut().start_motion_started = Some(Instant::now());
            });
            eprintln!(
                "start_motion path=slide opening=true duration_ms={START_MOTION_MS} offset_px={offset}"
            );
            arm_start_motion(hwnd);
        } else {
            eprintln!("start_motion path=instant opening=true");
        }
        let _ = SetFocus(Some(hwnd));
        STATE.with(|state| {
            let edit = state.borrow().start_edit;
            if edit != 0 {
                let _ = SetFocus(Some(HWND(edit as *mut _)));
            }
        });
    }
    Ok(())
}

fn create_search_edit(parent: HWND, dpi: u32) -> windows::core::Result<()> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let mut rect = RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(parent, &mut rect);
        let scene = start_scene(
            rect.right - rect.left,
            rect.bottom - rect.top,
            dpi,
            StartView::default(),
        );
        let edit = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD
                | WS_VISIBLE
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            scene.search.left + scale_px(36, dpi),
            scene.search.top + scale_px(8, dpi),
            scene.search.width() - scale_px(48, dpi),
            scene.search.height() - scale_px(16, dpi),
            Some(parent),
            Some(HMENU(SEARCH_ID as *mut _)),
            Some(instance),
            None,
        )?;
        let previous = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize);
        EDIT_PROC.store(previous, std::sync::atomic::Ordering::SeqCst);
        let cue: Vec<u16> = "搜尋應用程式"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let _ = SendMessageW(
            edit,
            0x1501,
            Some(WPARAM(1)),
            Some(LPARAM(cue.as_ptr() as isize)),
        );
        let font = windows::Win32::Graphics::Gdi::CreateFontW(
            -scale_px(14, dpi),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
            windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY,
            windows::Win32::Graphics::Gdi::FF_DONTCARE.0 as u32,
            w!("Segoe UI Variable Text"),
        );
        if !font.is_invalid() {
            let _ = SendMessageW(edit, 0x0030, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        }
        STATE.with(|state| state.borrow_mut().start_edit = edit.0 as isize);
        Ok(())
    }
}

unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        match wparam.0 as u32 {
            0x1B | 0x0D | 0x21 | 0x22 | 0x26 | 0x28 => {
                start_key(wparam.0 as u32);
                return LRESULT(0);
            }
            _ => {}
        }
    }
    let acrylic = STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.start_acrylic)
            .unwrap_or(false)
    });
    if acrylic && msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if acrylic && msg == WM_PAINT {
        let empty = unsafe { GetWindowTextLengthW(hwnd) == 0 };
        paint_search_edit(
            hwnd,
            EDIT_PROC.load(std::sync::atomic::Ordering::SeqCst),
            empty,
        );
        return LRESULT(0);
    }
    let previous = EDIT_PROC.load(std::sync::atomic::Ordering::SeqCst);
    let proc: WNDPROC = std::mem::transmute(previous);
    let result = CallWindowProcW(proc, hwnd, msg, wparam, lparam);
    if msg == WM_SETFOCUS || msg == WM_KILLFOCUS || msg == WM_KEYDOWN {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }
    result
}

fn start_popup_origin(taskbar: HWND, dpi: u32, width: i32, height: i32) -> (i32, i32) {
    let titles: Vec<String> = STATE.with(|state| {
        state
            .borrow()
            .windows
            .iter()
            .map(|window| window.title.clone())
            .collect()
    });
    let title_refs: Vec<&str> = titles.iter().map(String::as_str).collect();
    let mut client = RECT::default();
    let mut window = RECT::default();
    unsafe {
        let _ = GetClientRect(taskbar, &mut client);
        let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(taskbar, &mut window);
    }
    let scene = taskbar_scene(
        client.right - client.left,
        client.bottom - client.top,
        dpi,
        &title_refs,
        taskbar_tray_spec(),
    );
    let left = window.left
        + start_popup_left(
            client.right - client.left,
            scene.start,
            width,
            scale_px(12, dpi),
        );
    let top = window.top - height - scale_px(8, dpi);
    (left, top)
}

fn resize_start_popup() {
    let layout = STATE.with(|state| {
        let state = state.borrow();
        if state.start == 0 || state.taskbar == 0 {
            return None;
        }
        let hwnd = HWND(state.start as *mut _);
        let taskbar = HWND(state.taskbar as *mut _);
        let dpi = dpi_for_window(taskbar);
        let searching = !state.start_query.trim().is_empty();
        let (pinned, _, list) = split_start_browse(state.start_visible.len(), searching);
        let recommended = if searching || state.all_apps {
            0
        } else {
            state.recommended_count
        };
        let width = scale_px(START_WIDTH, dpi);
        let height = start_popup_height(dpi, pinned, recommended, list, state.all_apps || searching);
        Some((
            hwnd,
            taskbar,
            dpi,
            width,
            height,
            start_motion_elapsed_ms(&state),
            state.start_closing,
        ))
    });
    let Some((hwnd, taskbar, dpi, width, height, motion_ms, closing)) = layout else {
        return;
    };
    unsafe {
        let (popup_left, popup_top) = start_popup_origin(taskbar, dpi, width, height);
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.start_rest_x = popup_left;
            state.start_rest_y = popup_top;
        });
        let offset = scale_px(START_MOTION_OFFSET_PX, dpi);
        let dy = start_motion_offset(motion_ms, !closing, offset);
        let _ = SetWindowPos(
            hwnd,
            None,
            popup_left,
            popup_top + dy,
            width,
            height,
            SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0),
        );
    }
}

fn refresh_start_visible(state: &mut AppState) {
    let names: Vec<&str> = state
        .start_items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    state.start_visible = filter_start_indices(&names, &state.start_query);
    if state.all_apps && state.start_query.trim().is_empty() {
        sort_all_apps_indices(&names, &mut state.start_visible);
        state.recommended_count = 0;
    } else if !state.start_query.trim().is_empty() {
        sort_start_indices(&names, &mut state.start_visible);
        state.recommended_count = 0;
    } else {
        sort_start_indices(&names, &mut state.start_visible);
        arrange_browse_visible(state);
    }
    if let StartFocus::Item(index) = state.start_focus {
        if index >= state.start_visible.len() {
            state.start_focus = if state.start_visible.is_empty() {
                StartFocus::Search
            } else {
                StartFocus::Item(state.start_visible.len() - 1)
            };
        }
    }
}

fn read_search_query() {
    let edit = STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.start_edit)
            .unwrap_or(0)
    });
    if edit == 0 {
        return;
    }
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(HWND(edit as *mut _), &mut buf) }.max(0) as usize;
    let start = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return 0;
        };
        state.start_query = String::from_utf16_lossy(&buf[..len]);
        refresh_start_visible(&mut state);
        request_start_icons(&mut state);
        state.start
    });
    if start != 0 {
        resize_start_popup();
        invalidate(HWND(start as *mut _));
    }
}

fn close_start() {
    let action = STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.start == 0 || state.start_closing {
            return None;
        }
        let hwnd = state.start;
        if start_allows_animation_locked(&state) {
            state.start_closing = true;
            state.start_motion_ms = 0;
            state.start_motion_started = Some(Instant::now());
            Some((hwnd, true))
        } else {
            START_MOTION_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            state.start = 0;
            state.start_edit = 0;
            state.start_acrylic = false;
            state.start_query.clear();
            Some((hwnd, false))
        }
    });
    let Some((hwnd, animate)) = action else {
        return;
    };
    if animate {
        eprintln!("start_motion path=slide opening=false duration_ms={START_MOTION_MS}");
        arm_start_motion(HWND(hwnd as *mut _));
    } else {
        eprintln!("start_motion path=instant opening=false");
        unsafe {
            let _ = DestroyWindow(HWND(hwnd as *mut _));
        }
    }
}

fn start_allows_animation_locked(state: &AppState) -> bool {
    state
        .effects
        .as_ref()
        .map(|effects| effects.settings().allow_animation())
        .unwrap_or(false)
}

fn finish_close_start(hwnd: HWND) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.start == hwnd.0 as isize {
            state.start = 0;
            state.start_edit = 0;
            state.start_acrylic = false;
            state.start_closing = false;
            state.start_motion_started = None;
            state.start_query.clear();
        }
    });
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

fn start_motion_elapsed_ms(state: &AppState) -> u32 {
    state
        .start_motion_started
        .map(|started| started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32)
        .unwrap_or(state.start_motion_ms)
}

fn arm_start_motion(hwnd: HWND) {
    let motion_gen = START_MOTION_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    unsafe {
        let timer = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), 5, 16, None);
        eprintln!("start_motion timer={timer}");
    }
    let bits = hwnd.0 as isize;
    let _ = std::thread::Builder::new()
        .name("start-motion".into())
        .spawn(move || {
            for _ in 0..64 {
                std::thread::sleep(Duration::from_millis(16));
                if START_MOTION_GEN.load(std::sync::atomic::Ordering::SeqCst) != motion_gen {
                    break;
                }
                let posted = unsafe {
                    PostMessageW(
                        Some(HWND(bits as *mut _)),
                        WM_START_MOTION_TICK,
                        WPARAM(0),
                        LPARAM(0),
                    )
                };
                if posted.is_err() {
                    break;
                }
            }
        });
}

fn start_motion_tick(hwnd: HWND) {
    let step = STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.start != hwnd.0 as isize {
            return None;
        }
        state.start_motion_started?;
        let elapsed = start_motion_elapsed_ms(&state);
        state.start_motion_ms = elapsed;
        let dpi = dpi_for_window(hwnd);
        let offset = scale_px(START_MOTION_OFFSET_PX, dpi);
        let dy = start_motion_offset(elapsed, !state.start_closing, offset);
        let finished = elapsed >= START_MOTION_MS;
        if finished {
            state.start_motion_ms = START_MOTION_MS;
            state.start_motion_started = None;
            START_MOTION_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        Some((
            state.start_rest_x,
            state.start_rest_y + dy,
            finished,
            state.start_closing,
        ))
    });
    let Some((x, y, finished, closing)) = step else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0),
        );
        if finished {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), 5);
            eprintln!("start_motion done opening={} y={y}", !closing);
            if closing {
                finish_close_start(hwnd);
            }
        }
    }
}

fn start_deactivate(other: HWND) {
    let taskbars = STATE.with(|state| state.borrow().taskbars.clone());
    if taskbars.contains(&(other.0 as isize)) {
        return;
    }
    close_start();
}

fn queue_start_deactivate(hwnd: HWND, other: HWND) {
    unsafe {
        let _ = PostMessageW(
            Some(hwnd),
            WM_START_DEACTIVATE,
            WPARAM(0),
            LPARAM(other.0 as isize),
        );
    }
}

fn register_start() -> windows::core::Result<()> {
    unsafe {
        let instance = crate::win::module_instance()?;
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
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
        WM_ERASEBKGND => {
            let acrylic = STATE.with(|state| {
                state
                    .try_borrow()
                    .map(|state| state.start_acrylic)
                    .unwrap_or(false)
            });
            if acrylic {
                LRESULT(1)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_PAINT => {
            let dpi = dpi_for_window(hwnd);
            let snapshot = STATE.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return None;
                };
                if state.icons.drain() {
                    request_start_icons(&mut state);
                }
                let names: Vec<&str> = state
                    .start_items
                    .iter()
                    .map(|item| item.name.as_str())
                    .collect();
                let rows = if state.all_apps && state.start_query.trim().is_empty() {
                    all_apps_rows(&names, &state.start_visible)
                } else {
                    Vec::new()
                };
                Some(StartPaintSnapshot {
                    dpi,
                    items: state.start_items.clone(),
                    visible: state.start_visible.clone(),
                    recommended_count: state.recommended_count,
                    query: state.start_query.clone(),
                    focus: state.start_focus,
                    hover: state.start_hover.clone(),
                    pressed: state.start_pressed.clone(),
                    power_open: state.power_open,
                    all_apps: state.all_apps,
                    scroll: state.start_scroll,
                    jump_open: state.jump_open,
                    jump_progress: jump_progress(&state),
                    scrollbar_visible: state.scrollbar_visible,
                    rows,
                    user_name: state.user_name.clone(),
                    icons: state.icons.snapshot(true),
                    acrylic: state.start_acrylic,
                })
            });
            let Some(snapshot) = snapshot else {
                validate_paint(hwnd);
                return LRESULT(0);
            };
            let icon_for = |path: &std::path::Path| snapshot.icons.get(path).copied();
            let paint = StartPaint {
                theme: Theme::flyout(),
                dpi: snapshot.dpi,
                items: &snapshot.items,
                visible: &snapshot.visible,
                recommended_count: snapshot.recommended_count,
                query: &snapshot.query,
                focus: snapshot.focus,
                hover: snapshot.hover.clone(),
                pressed: snapshot.pressed.clone(),
                power_open: snapshot.power_open,
                all_apps: snapshot.all_apps,
                scroll: snapshot.scroll,
                jump_open: snapshot.jump_open,
                jump_progress: snapshot.jump_progress,
                scrollbar_visible: snapshot.scrollbar_visible,
                rows: &snapshot.rows,
                user_name: &snapshot.user_name,
                icon_for: &icon_for,
                acrylic: snapshot.acrylic,
            };
            let hits = paint_start(hwnd, &paint);
            STATE.with(|state| {
                if let Ok(mut state) = state.try_borrow_mut() {
                    state.start_hits = hits;
                }
            });
            let edit = STATE.with(|state| {
                state
                    .try_borrow()
                    .map(|state| state.start_edit)
                    .unwrap_or(0)
            });
            if edit != 0 {
                unsafe {
                    let edit = HWND(edit as *mut _);
                    let _ = InvalidateRect(Some(edit), None, true);
                    let _ = UpdateWindow(edit);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as isize;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if id == SEARCH_ID && code == EN_CHANGE {
                read_search_query();
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let theme = Theme::flyout();
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            unsafe {
                SetTextColor(hdc, COLORREF(theme.foreground));
                SetBkColor(hdc, COLORREF(theme.muted));
            }
            let brush = STATE.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return 0;
                };
                if state.search_brush == 0 {
                    let brush = unsafe { CreateSolidBrush(COLORREF(theme.muted)) };
                    state.search_brush = brush.0 as isize;
                }
                state.search_brush
            });
            if brush == 0 {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            } else {
                LRESULT(brush)
            }
        }
        WM_KEYDOWN => {
            start_key(wparam.0 as u32);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            start_hover(hwnd, x, y);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            start_press(hwnd, x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            start_click(x, y);
            LRESULT(0)
        }
        0x020A => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            start_wheel(hwnd, delta);
            LRESULT(0)
        }
        0x0113 => {
            if wparam.0 == 3 {
                hide_scrollbar(hwnd);
            } else if wparam.0 == 4 {
                jump_anim_tick(hwnd);
            } else if wparam.0 == 5 {
                start_motion_tick(hwnd);
            } else {
                start_scroll_tick(hwnd);
            }
            LRESULT(0)
        }
        WM_START_MOTION_TICK => {
            start_motion_tick(hwnd);
            LRESULT(0)
        }
        WM_START_ICONS => {
            STATE.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return;
                };
                if state.icons.drain() {
                    request_start_icons(&mut state);
                    invalidate(hwnd);
                    for bar in state.taskbars.clone() {
                        invalidate(HWND(bar as *mut _));
                    }
                }
            });
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 as u32) & 0xFFFF == WA_INACTIVE {
                // Destroying the Start HWND inside WM_ACTIVATE can tear down the
                // process after focus moves to another window. Close on the next
                // turn of the message loop instead.
                queue_start_deactivate(hwnd, HWND(lparam.0 as *mut _));
            }
            LRESULT(0)
        }
        WM_START_DEACTIVATE => {
            let current =
                STATE.with(|state| state.try_borrow().map(|state| state.start).unwrap_or(0));
            if current == hwnd.0 as isize {
                start_deactivate(HWND(lparam.0 as *mut _));
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            START_MOTION_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            STATE.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return;
                };
                state.start = 0;
                state.start_edit = 0;
                state.start_acrylic = false;
                state.start_closing = false;
                state.start_motion_started = None;
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn start_click(x: i32, y: i32) {
    STATE.with(|state| state.borrow_mut().start_pressed = None);
    let action = STATE.with(|state| {
        let state = state.borrow();
        state
            .start_hits
            .iter()
            .find(|(rect, _)| hit(*rect, x, y))
            .map(|(_, target)| target.clone())
    });
    match action {
        Some(HitTarget::AllApps) => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.all_apps = true;
                state.jump_open = false;
                state.jump_closing = false;
                state.jump_anim_ms = 150;
                state.start_scroll = 0;
                state.start_scroll_target = 0;
                state.start_focus = StartFocus::Item(0);
                refresh_start_visible(&mut state);
            });
            resize_start_popup();
            STATE.with(|state| {
                let start = state.borrow().start;
                if start != 0 {
                    invalidate(HWND(start as *mut _));
                }
            });
        }
        Some(HitTarget::Back) => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.all_apps = false;
                state.jump_open = false;
                state.jump_closing = false;
                state.jump_anim_ms = 150;
                state.start_scroll = 0;
                state.start_scroll_target = 0;
                state.start_focus = StartFocus::AllApps;
                refresh_start_visible(&mut state);
            });
            resize_start_popup();
            STATE.with(|state| {
                let start = state.borrow().start;
                if start != 0 {
                    invalidate(HWND(start as *mut _));
                }
            });
        }
        Some(HitTarget::GroupHeader(_)) => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                open_jump(&mut state);
            });
        }
        Some(HitTarget::JumpKey(index)) => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                activate_jump_key(&mut state, index);
            });
        }
        Some(HitTarget::Power) => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.power_open = !state.power_open;
                state.start_focus = StartFocus::Power;
                if state.start != 0 {
                    invalidate(HWND(state.start as *mut _));
                }
            });
        }
        Some(HitTarget::User) => {}
        Some(HitTarget::Search) => {
            STATE.with(|state| {
                let edit = state.borrow().start_edit;
                if edit != 0 {
                    unsafe {
                        let _ = SetFocus(Some(HWND(edit as *mut _)));
                    }
                }
                state.borrow_mut().start_focus = StartFocus::Search;
            });
        }
        Some(HitTarget::StartItem(index)) => {
            let item = STATE.with(|state| state.borrow().start_items.get(index).cloned());
            if let Some(item) = item {
                record_launch(&item.path);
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

fn start_key(vk: u32) {
    const VK_RETURN: u32 = 0x0D;
    const VK_ESCAPE: u32 = 0x1B;
    const VK_UP: u32 = 0x26;
    const VK_DOWN: u32 = 0x28;
    const VK_PRIOR: u32 = 0x21;
    const VK_NEXT: u32 = 0x22;
    match vk {
        VK_ESCAPE => {
            let (all_apps, jump_open) =
                STATE.with(|state| (state.borrow().all_apps, state.borrow().jump_open));
            if jump_open {
                STATE.with(|state| {
                    close_jump(&mut state.borrow_mut());
                });
            } else if all_apps {
                start_click_target(HitTarget::Back);
            } else {
                close_start();
            }
        }
        VK_DOWN => move_start_focus(true),
        VK_UP => move_start_focus(false),
        VK_NEXT => start_page(true),
        VK_PRIOR => start_page(false),
        VK_RETURN => activate_start_focus(),
        _ => {}
    }
}

fn start_wheel(hwnd: HWND, delta: i32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if !state.all_apps && state.start_query.trim().is_empty() {
            return;
        }
        let step = if delta > 0 { -40 } else { 40 };
        state.start_scroll_target = (state.start_scroll_target + step).max(0);
        show_scrollbar(&mut state, hwnd);
        let reduced = state
            .effects
            .as_ref()
            .map(|effects| effects.settings().reduced_motion)
            .unwrap_or(false);
        if reduced {
            state.start_scroll = state.start_scroll_target;
        } else {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), 2, 16, None);
            }
        }
        invalidate(hwnd);
    });
}

fn show_scrollbar(state: &mut AppState, hwnd: HWND) {
    state.scrollbar_visible = true;
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), 3, 800, None);
    }
}

fn jump_progress(state: &AppState) -> f32 {
    let t = (state.jump_anim_ms.min(150) as f32) / 150.0;
    if state.jump_closing {
        1.0 - t
    } else {
        t
    }
}

fn jump_allows_animation(state: &AppState) -> bool {
    state
        .effects
        .as_ref()
        .map(|effects| effects.settings().allow_animation())
        .unwrap_or(false)
}

fn jump_present_groups(
    state: &AppState,
) -> (
    Vec<rust_shell_core::AllAppsGroup>,
    Vec<rust_shell_core::AllAppsGroup>,
) {
    let names: Vec<&str> = state
        .start_items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    let rows = all_apps_rows(&names, &state.start_visible);
    let present = rust_shell_core::all_apps_groups(&rows);
    let keys = jump_keys(&present);
    (keys, present)
}

fn activate_jump_key(state: &mut AppState, index: usize) {
    let names: Vec<&str> = state
        .start_items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    let rows = all_apps_rows(&names, &state.start_visible);
    let present = rust_shell_core::all_apps_groups(&rows);
    let keys = jump_keys(&present);
    if !jump_key_enabled(&keys, &present, index) {
        return;
    }
    if let Some(group) = keys.get(index).copied() {
        state.start_scroll = scroll_to_group(&rows, group);
        state.start_scroll_target = state.start_scroll;
        let start = state.start;
        if start != 0 {
            show_scrollbar(state, HWND(start as *mut _));
        }
    }
    close_jump(state);
}

fn open_jump(state: &mut AppState) {
    state.jump_open = true;
    state.jump_closing = false;
    let (keys, present) = jump_present_groups(state);
    if let Some(index) = next_enabled_jump_key(&keys, &present, None, true) {
        state.start_focus = StartFocus::JumpKey(index);
    }
    if jump_allows_animation(state) {
        state.jump_anim_ms = 0;
        if let Some(effects) = state.effects.as_mut() {
            let _ = effects.play_jump_grid(true);
        }
        if state.start != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    Some(HWND(state.start as *mut _)),
                    4,
                    16,
                    None,
                );
            }
        }
    } else {
        state.jump_anim_ms = 150;
    }
    if state.start != 0 {
        invalidate(HWND(state.start as *mut _));
    }
}

fn close_jump(state: &mut AppState) {
    if !state.jump_open {
        return;
    }
    if jump_allows_animation(state) {
        state.jump_closing = true;
        state.jump_anim_ms = 0;
        if let Some(effects) = state.effects.as_mut() {
            let _ = effects.play_jump_grid(false);
        }
        if state.start != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    Some(HWND(state.start as *mut _)),
                    4,
                    16,
                    None,
                );
            }
            invalidate(HWND(state.start as *mut _));
        }
    } else {
        state.jump_open = false;
        state.jump_closing = false;
        state.jump_anim_ms = 150;
        if matches!(state.start_focus, StartFocus::JumpKey(_)) {
            state.start_focus = StartFocus::Back;
        }
        if state.start != 0 {
            invalidate(HWND(state.start as *mut _));
        }
    }
}

fn jump_anim_tick(hwnd: HWND) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.jump_anim_ms = state.jump_anim_ms.saturating_add(16);
        if state.jump_anim_ms >= 150 {
            state.jump_anim_ms = 150;
            if state.jump_closing {
                state.jump_open = false;
                state.jump_closing = false;
                if matches!(state.start_focus, StartFocus::JumpKey(_)) {
                    state.start_focus = StartFocus::Back;
                }
            }
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), 4);
            }
        }
        invalidate(hwnd);
    });
}

fn hide_scrollbar(hwnd: HWND) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), 3);
        }
        if matches!(state.start_hover, Some(HitTarget::Scrollbar)) {
            return;
        }
        if state.scrollbar_visible {
            state.scrollbar_visible = false;
            invalidate(hwnd);
        }
    });
}

fn start_scroll_tick(hwnd: HWND) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let delta = state.start_scroll_target - state.start_scroll;
        if delta.abs() <= 2 {
            state.start_scroll = state.start_scroll_target;
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), 2);
            }
        } else {
            state.start_scroll += delta / 3;
        }
        invalidate(hwnd);
    });
}

fn start_page(forward: bool) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if !state.all_apps && state.start_query.trim().is_empty() {
            return;
        }
        let step = 40 * 6;
        state.start_scroll_target = if forward {
            state.start_scroll_target + step
        } else {
            (state.start_scroll_target - step).max(0)
        };
        state.start_scroll = state.start_scroll_target;
        let start = state.start;
        if start != 0 {
            show_scrollbar(&mut state, HWND(start as *mut _));
            invalidate(HWND(start as *mut _));
        }
    });
}

fn move_start_focus(forward: bool) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let visible = state.start_visible.len();
        let power_open = state.power_open;
        if state.jump_open {
            let (keys, present) = jump_present_groups(&state);
            let current = match state.start_focus {
                StartFocus::JumpKey(index) => Some(index),
                _ => None,
            };
            if let Some(index) = next_enabled_jump_key(&keys, &present, current, forward) {
                state.start_focus = StartFocus::JumpKey(index);
            }
        } else {
            state.start_focus = if forward {
                state.start_focus.next(visible, power_open)
            } else {
                state.start_focus.prev(visible, power_open)
            };
        }
        if matches!(
            state.start_focus,
            StartFocus::LogOff
                | StartFocus::Restart
                | StartFocus::ShutDown
                | StartFocus::LaunchExplorer
        ) {
            state.power_open = true;
        }
        if let StartFocus::Item(index) = state.start_focus {
            if state.all_apps || !state.start_query.trim().is_empty() {
                let row_top = index as i32 * 40;
                let before = state.start_scroll;
                if row_top < state.start_scroll {
                    state.start_scroll_target = row_top;
                    state.start_scroll = row_top;
                } else if row_top > state.start_scroll + 40 * 8 {
                    state.start_scroll_target = row_top - 40 * 7;
                    state.start_scroll = state.start_scroll_target;
                }
                let start = state.start;
                if start != 0 && state.start_scroll != before {
                    show_scrollbar(&mut state, HWND(start as *mut _));
                }
            }
        }
        if state.start != 0 {
            invalidate(HWND(state.start as *mut _));
        }
        unsafe {
            if state.start_focus == StartFocus::Search && state.start_edit != 0 {
                let _ = SetFocus(Some(HWND(state.start_edit as *mut _)));
            } else if state.start != 0 {
                let _ = SetFocus(Some(HWND(state.start as *mut _)));
            }
        }
    });
}

fn activate_start_focus() {
    let focus = STATE.with(|state| state.borrow().start_focus);
    match focus {
        StartFocus::Search => {
            let first = STATE.with(|state| state.borrow().start_visible.first().copied());
            if let Some(index) = first {
                launch_visible_item(index);
            }
        }
        StartFocus::Item(visible) => {
            let index = STATE.with(|state| state.borrow().start_visible.get(visible).copied());
            if let Some(index) = index {
                launch_visible_item(index);
            }
        }
        StartFocus::User => {}
        StartFocus::AllApps => start_click_target(HitTarget::AllApps),
        StartFocus::Back => start_click_target(HitTarget::Back),
        StartFocus::Power => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.power_open = !state.power_open;
                if state.start != 0 {
                    invalidate(HWND(state.start as *mut _));
                }
            });
        }
        StartFocus::LogOff => start_click_target(HitTarget::LogOff),
        StartFocus::Restart => start_click_target(HitTarget::Restart),
        StartFocus::ShutDown => start_click_target(HitTarget::ShutDown),
        StartFocus::LaunchExplorer => start_click_target(HitTarget::LaunchExplorer),
        StartFocus::JumpKey(index) => {
            STATE.with(|state| {
                activate_jump_key(&mut state.borrow_mut(), index);
            });
        }
    }
}

fn launch_visible_item(index: usize) {
    let item = STATE.with(|state| state.borrow().start_items.get(index).cloned());
    if let Some(item) = item {
        record_launch(&item.path);
        launch_start_item(&item);
    }
    close_start();
}

fn scroll_to_group(rows: &[AllAppsRow], group: rust_shell_core::AllAppsGroup) -> i32 {
    let mut y = 0;
    for row in rows {
        match row {
            AllAppsRow::Header(current) if *current == group => return y,
            AllAppsRow::Header(_) => y += 28,
            AllAppsRow::App(_) => y += 40,
        }
    }
    0
}

fn start_click_target(target: HitTarget) {
    match target {
        HitTarget::AllApps => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.all_apps = true;
                state.jump_open = false;
                state.jump_closing = false;
                state.jump_anim_ms = 150;
                state.start_scroll = 0;
                state.start_scroll_target = 0;
                state.start_focus = StartFocus::Item(0);
                refresh_start_visible(&mut state);
            });
            resize_start_popup();
            STATE.with(|state| {
                let start = state.borrow().start;
                if start != 0 {
                    invalidate(HWND(start as *mut _));
                }
            });
        }
        HitTarget::Back => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.all_apps = false;
                state.jump_open = false;
                state.jump_closing = false;
                state.jump_anim_ms = 150;
                state.start_scroll = 0;
                state.start_scroll_target = 0;
                state.start_focus = StartFocus::AllApps;
                refresh_start_visible(&mut state);
            });
            resize_start_popup();
            STATE.with(|state| {
                let start = state.borrow().start;
                if start != 0 {
                    invalidate(HWND(start as *mut _));
                }
            });
        }
        HitTarget::LogOff => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_LOGOFF, SHUTDOWN_REASON(0));
            }
        }
        HitTarget::Restart => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_REBOOT, SHUTDOWN_REASON(0));
            }
        }
        HitTarget::ShutDown => {
            close_start();
            unsafe {
                let _ = ExitWindowsEx(EWX_SHUTDOWN, SHUTDOWN_REASON(0));
            }
        }
        HitTarget::LaunchExplorer => {
            close_start();
            let explorer = PathBuf::from(r"C:\Windows\explorer.exe");
            let _ = spawn_quiet(explorer);
        }
        _ => {}
    }
}

fn arrange_browse_visible(state: &mut AppState) {
    let pinned = state
        .start_visible
        .len()
        .min(rust_shell_core::START_PINNED_COUNT);
    let pinned_set: std::collections::HashSet<usize> =
        state.start_visible.iter().copied().take(pinned).collect();
    let mut recommended = Vec::new();
    for path in &state.recent_apps {
        if let Some(index) = state
            .start_items
            .iter()
            .position(|item| item.path.to_string_lossy() == path.as_str())
        {
            if state.start_visible.contains(&index) && !pinned_set.contains(&index) {
                recommended.push(index);
            }
        }
        if recommended.len() == rust_shell_core::START_RECOMMENDED_COUNT {
            break;
        }
    }
    let mut next = state.start_visible[..pinned].to_vec();
    next.extend(recommended.iter().copied());
    for index in state.start_visible.iter().copied().skip(pinned) {
        if !recommended.contains(&index) {
            next.push(index);
        }
    }
    state.start_visible = next;
    state.recommended_count = recommended.len();
}

fn recent_recommended_count(items: &[StartItem], visible: &[usize], pinned: usize) -> usize {
    let recent = load_recent_apps();
    let pinned_set: std::collections::HashSet<usize> =
        visible.iter().copied().take(pinned).collect();
    let mut count = 0usize;
    for path in recent {
        if let Some(index) = items
            .iter()
            .position(|item| item.path.to_string_lossy() == path.as_str())
        {
            if visible.contains(&index) && !pinned_set.contains(&index) {
                count += 1;
            }
        }
        if count == rust_shell_core::START_RECOMMENDED_COUNT {
            break;
        }
    }
    count
}

fn recent_apps_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|root| rust_shell_core::paths::recent_apps_path(PathBuf::from(root)))
}

fn load_recent_apps() -> Vec<String> {
    let Some(path) = recent_apps_file() else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .map(|text| rust_shell_core::parse_recent_apps(&text))
        .unwrap_or_default()
}

fn record_launch(path: &std::path::Path) {
    let Some(file) = recent_apps_file() else {
        return;
    };
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let current = load_recent_apps();
    let next = rust_shell_core::record_recent_app(&current, &path.to_string_lossy());
    let _ = std::fs::write(file, rust_shell_core::format_recent_apps(&next));
}

fn request_start_icons(state: &mut AppState) {
    let hwnd = state.start;
    let paths: Vec<_> = state
        .start_visible
        .iter()
        .filter_map(|index| state.start_items.get(*index).map(|item| item.path.clone()))
        .collect();
    for path in paths {
        state.icons.request(path, hwnd);
    }
}

fn start_hover(hwnd: HWND, x: i32, y: i32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let next = state
            .start_hits
            .iter()
            .find(|(rect, _)| hit(*rect, x, y))
            .map(|(_, target)| target.clone());
        if next != state.start_hover {
            let over_bar = matches!(next, Some(HitTarget::Scrollbar));
            state.start_hover = next;
            if over_bar {
                state.scrollbar_visible = true;
            } else if state.scrollbar_visible {
                unsafe {
                    let _ =
                        windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), 3, 800, None);
                }
            }
            invalidate(hwnd);
        }
    });
}

fn start_press(hwnd: HWND, x: i32, y: i32) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.start_pressed = state
            .start_hits
            .iter()
            .find(|(rect, _)| hit(*rect, x, y))
            .map(|(_, target)| target.clone());
        invalidate(hwnd);
    });
}

fn hit(rect: RECT, x: i32, y: i32) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

fn clock_text() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    rust_shell_core::format_taskbar_time(now.wHour, now.wMinute)
}

fn date_text() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    rust_shell_core::format_taskbar_date(now.wYear, now.wMonth, now.wDay)
}

fn request_taskbar_icons(state: &mut AppState) {
    let hwnd = state.taskbar;
    let paths: Vec<_> = state
        .windows
        .iter()
        .map(|window| window.exe.clone())
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    for path in paths {
        state.icons.request_sized(path, hwnd, false);
    }
}
