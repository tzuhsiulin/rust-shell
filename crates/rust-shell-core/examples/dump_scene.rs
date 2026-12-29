use rust_shell_core::{active_pip, taskbar_scene, Palette, TaskbarLayout};

fn main() {
    let mut args = std::env::args().skip(1);
    let width: i32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(1280);
    let dpi: u32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(96);
    let windows: usize = args.next().and_then(|v| v.parse().ok()).unwrap_or(3);
    let dark = args.next().as_deref() == Some("dark");
    let layout = TaskbarLayout::for_dpi(dpi);
    let scene = taskbar_scene(width, layout.height, dpi, windows);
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
    print_rect("start", scene.start);
    print_rect("clock", scene.clock);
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
