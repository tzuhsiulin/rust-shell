# Taskbar and Start

The bottom AppBar shows Start, window buttons, and a clock. Start lists shortcuts from the user and machine Start Menu folders.

## Sub-features

- `taskbar-visible` shows the bottom bar after sign-in.
- `start-shortcuts` opens the Start popup and lists `.lnk` names.
- `start-explorer` opens a native folder window without making Explorer the shell.

## How to get to it (user POV)

- Sign in as `shelltest`.
- Click **開始** on the taskbar.
- Click **開啟檔案總管**.

## Driving it with PowerShell Direct

Preconditions:

- Shell launch smoke test passed, or `-SkipRestore` kept the session for a manual pass.

- **Capture desktop.** Run `.\scripts\vm\Get-VmScreenshot.ps1 -VmName RustShellTest -OutPath test-results\manual\taskbar.png`. The screenshot shows a bottom bar.
- **Open Start.** In the VM console, click **開始**. Capture another screenshot. Shortcut names are visible.
- **Open folders.** Click **開啟檔案總管**. A native Explorer folder window appears. `Get-Process explorer` may now exist, but the shell process remains `rust-shell-guard`.

## Gotchas

- `--dev` is not this journey. This journey replaces the `shelltest` shell.
- MVP Start lists names first. Missing icons are not a failure yet.
