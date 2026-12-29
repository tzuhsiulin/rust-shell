# rust-shell verification map

Drive only VM `RustShellTest`. Read this index, then the feature file for the journey.

## Baseline

- Build with `cargo build --workspace --release --locked`.
- Run `.\scripts\vm\Invoke-RustShellVmTest.ps1 -VmName RustShellTest`.
- Keep evidence in `test-results/<timestamp>/`.
- Restore checkpoint `clean-baseline` after the run.

## Features

- [Shell launch](./shell-launch.md) covers guard start, process liveness, and Explorer fallback.
- [Taskbar and Start](./taskbar-start.md) covers the AppBar, Start shortcuts, and native folder windows.
- [IME](./ime.md) covers Zhuyin and Microsoft Pinyin candidate windows.
- [Desktop and work area](./desktop-workarea.md) covers the bottom desktop, maximized windows, and Win+Tab.
