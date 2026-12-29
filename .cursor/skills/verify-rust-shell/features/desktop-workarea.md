# Desktop and work area

The desktop stays at the bottom. Maximized windows stop above the taskbar. Win+Tab still opens Task View.

## Sub-features

- `desktop-single` shows one desktop, not a double desktop.
- `workarea-maximize` keeps a maximized window above the bar.
- `wintab` opens Task View.

## How to get to it (user POV)

- Sign in as `shelltest`.
- Open Notepad and maximize it.
- Press Win+Tab.

## Driving it with PowerShell Direct

Preconditions:

- rust-shell is the shell.

- **Check one desktop.** Capture `console.png`. There is one desktop and one taskbar.
- **Maximize.** Maximize Notepad. Capture `console.png`. The window bottom sits above the taskbar.
- **Win+Tab.** Press Win+Tab. Capture `console.png`. Task View appears.

## Gotchas

- Mixed-DPI needs a second monitor. A single-screen VM cannot close #4605 by itself.
