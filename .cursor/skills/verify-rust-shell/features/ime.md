# IME

Zhuyin and Microsoft Pinyin candidate windows must appear while rust-shell is the shell.

## Sub-features

- `ime-zhuyin` shows candidate windows for Zhuyin.
- `ime-pinyin` shows candidate windows for Microsoft Pinyin.

## How to get to it (user POV)

- Sign in as `shelltest`.
- Open Notepad.
- Switch to Zhuyin, type, and look for the candidate window.
- Switch to Microsoft Pinyin, type, and look for the candidate window.

## Driving it with PowerShell Direct

Preconditions:

- Zhuyin and Microsoft Pinyin are installed in the VM.
- rust-shell is the shell.

- **Type Zhuyin.** Focus Notepad, switch to Zhuyin, type a syllable. Capture `console.png`. The candidate window is visible.
- **Type Pinyin.** Switch to Microsoft Pinyin, type a syllable. Capture `console.png`. The candidate window is visible.

## Gotchas

- This check is manual in the current skeleton. The smoke script records that IME still needs this pass.
- Do not mark IME verified from CI.
