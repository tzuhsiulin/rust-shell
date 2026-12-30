//! Shared, platform-neutral policy for rust-shell.
//!
//! Win32 calls stay in the `rust-shell` and `rust-shell-guard` binaries so this
//! crate can be unit-tested on any host, including CI.

pub mod acrylic;
pub mod all_apps;
pub mod clock;
pub mod crash;
pub mod effects;
pub mod history;
pub mod layout;
pub mod liveness;
pub mod monitors;
pub mod paths;
pub mod perf;
pub mod recent;
pub mod scene;
pub mod shell_events;
pub mod start_menu;
pub mod start_motion;
pub mod tokens;
pub mod tray_glyphs;
pub mod tray_notify;
pub mod window_filter;

pub use acrylic::{
    apply_start_acrylic_alpha, apply_taskbar_mica_alpha, client_alpha_counts,
    make_search_tile_opaque,
};
pub use all_apps::{
    all_apps_group, all_apps_groups, all_apps_rows, jump_key_enabled, jump_keys,
    next_enabled_jump_key, sort_all_apps_indices, AllAppsGroup, AllAppsRow, JUMP_EMPTY_ALPHA,
    JUMP_ENABLED_ALPHA, JUMP_LATIN_BLOCK, JUMP_LATIN_COUNT, ZHUYIN_JUMP,
};
pub use clock::{format_taskbar_date, format_taskbar_time};
pub use crash::{CrashDecision, CrashPolicy, CrashTracker};
pub use effects::{EffectSettings, EffectsLayer, MaterialSurface, NullEffects};
pub use history::{
    format_start_history, history_exceeds_budget, parse_start_history, prune_start_history,
};
pub use layout::{glyph_stroke_px, scale_px, TaskbarLayout};
pub use liveness::{judge_liveness, Liveness, LivenessSample};
pub use monitors::{place_all, place_bottom_taskbar, MonitorGeom, TaskbarPlacement};
pub use paths::{guard_log_dir, install_dir, DISABLE_MARKER_NAME};
pub use perf::{COLD_START_BUDGET_MS, FILTER_10K_BUDGET_US, IDLE_WORKING_SET_BUDGET};
pub use recent::{format_recent_apps, parse_recent_apps, record_recent_app, RECENT_APP_LIMIT};
pub use scene::{
    active_pip, pinned_icon_left, recommended_icon_left, running_pip, start_popup_height,
    start_popup_left, start_scene, taskbar_button_width, taskbar_scene, tray_overflow_panel, Rect,
    StartScene, StartView, TaskbarScene, TraySpec, TRAY_SYSTEM_ICON, TRAY_SYSTEM_ICONS,
    TRAY_VISIBLE_APPS,
};
pub use shell_events::{shell_hook_needs_window_refresh, win_event_needs_window_refresh};
pub use start_menu::{
    filter_start_indices, is_shortcut_file, shortcut_display_name, sort_start_indices,
    split_start_browse, start_item_matches, wrap_tile_label, StartFocus, StartMenuRoot,
};
pub use start_motion::{
    start_motion_offset, start_motion_progress, START_MOTION_MS, START_MOTION_OFFSET_PX,
};
pub use tokens::contrast_ratio;
pub use tokens::{
    Palette, JUMP_KEY_HEIGHT, RADIUS_CONTROL, RADIUS_OVERLAY, START_GLYPH_STROKE, START_HEIGHT,
    START_PINNED_COUNT, START_RECOMMENDED_COUNT, START_TILE_HEIGHT, START_TILE_ICON, START_WIDTH,
    TASKBAR_GLYPH_STROKE, TASKBAR_ICON, TASKBAR_SHOW_DESKTOP, TASKBAR_START_MARK, TYPE_BODY,
    TYPE_CAPTION, TYPE_JUMP, TYPE_SUBTITLE,
};
pub use tray_glyphs::{
    battery_fill_ratio, battery_glyph, volume_glyph, volume_wave_count, wifi_glyph, BatteryGlyph,
    VolumeGlyph, WifiGlyph,
};
pub use tray_notify::{
    parse_tray_copydata, TrayNotify, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY,
};
pub use window_filter::{is_taskbar_window, WindowSnapshot};
