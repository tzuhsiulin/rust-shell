use rust_shell_core::{active_pip, taskbar_scene, Palette, TaskbarLayout, TraySpec};

fn main() {
    let mut args = std::env::args().skip(1);
    let width: i32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(1280);
    let dpi: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(96);
    let windows: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(3);
    let dark = args.next().as_deref() == Some("dark");
    let titles_owned = [
        "記事本",
        "設定",
        "檔案總管",
        "終端機",
        "相片",
        "時鐘",
        "郵件",
        "行事曆",
    ];
    let titles: Vec<&str> = titles_owned.iter().copied().take(windows).collect();
    let layout = TaskbarLayout::for_dpi(dpi);
    let scene = taskbar_scene(width, layout.height, dpi, &titles, TraySpec::preview());
    let palette = Palette::current(dark);
    println!("{{");
    println!("  \"width\": {width},");
    println!("  \"height\": {},", layout.height);
    println!("  \"dpi\": {dpi},");
    println!("  \"dark\": {dark},");
    println!("  \"background\": {},", palette.background);
    println!("  \"foreground\": {},", palette.foreground);
    println!("  \"accent\": {},", palette.accent);
    println!("  \"muted\": {},", palette.muted);
    println!("  \"hover\": {},", palette.hover);
    println!("  \"subtle\": {},", palette.subtle);
    print_rect("start", scene.start);
    print_rect("search", scene.search);
    print_rect("task_view", scene.task_view);
    print_rect("clock", scene.clock);
    print_rect("show_desktop", scene.show_desktop);
    println!("  \"windows\": [");
    for (index, rect) in scene.windows.iter().enumerate() {
        let comma = if index + 1 == scene.windows.len() {
            ""
        } else {
            ","
        };
        println!(
            "    {{\"left\": {}, \"top\": {}, \"right\": {}, \"bottom\": {}}}{comma}",
            rect.left, rect.top, rect.right, rect.bottom
        );
    }
    println!("  ],");
    println!("  \"tray\": [");
    for (index, rect) in scene.tray.iter().enumerate() {
        let comma = if index + 1 == scene.tray.len() {
            ""
        } else {
            ","
        };
        println!(
            "    {{\"left\": {}, \"top\": {}, \"right\": {}, \"bottom\": {}, \"kind\": \"app\"}}{comma}",
            rect.left, rect.top, rect.right, rect.bottom
        );
    }
    println!("  ],");
    if scene.system_pill.width() > 0 {
        print_rect("system_pill", scene.system_pill);
    } else {
        println!("  \"system_pill\": null,");
    }
    println!("  \"system_icons\": [");
    let kinds = ["network", "volume", "battery"];
    for (index, rect) in scene.system_icons.iter().enumerate() {
        let comma = if index + 1 == scene.system_icons.len() {
            ""
        } else {
            ","
        };
        let kind = kinds.get(index).copied().unwrap_or("system");
        println!(
            "    {{\"left\": {}, \"top\": {}, \"right\": {}, \"bottom\": {}, \"kind\": \"{kind}\"}}{comma}",
            rect.left, rect.top, rect.right, rect.bottom
        );
    }
    println!("  ],");
    if scene.tray_overflow.width() > 0 {
        print_rect("tray_overflow", scene.tray_overflow);
    } else {
        println!("  \"tray_overflow\": null,");
    }
    if let Some(first) = scene.windows.first() {
        print_rect_last("pip", active_pip(*first, dpi));
    } else {
        println!("  \"pip\": null");
    }
    println!("}}");
}

fn print_rect(name: &str, rect: rust_shell_core::Rect) {
    println!(
        "  \"{name}\": {{\"left\": {}, \"top\": {}, \"right\": {}, \"bottom\": {}}},",
        rect.left, rect.top, rect.right, rect.bottom
    );
}

fn print_rect_last(name: &str, rect: rust_shell_core::Rect) {
    println!(
        "  \"{name}\": {{\"left\": {}, \"top\": {}, \"right\": {}, \"bottom\": {}}}",
        rect.left, rect.top, rect.right, rect.bottom
    );
}
