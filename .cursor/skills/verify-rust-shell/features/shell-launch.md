# Shell launch

After `shelltest` signs in, the registered shell is `rust-shell-guard.exe`. The guard starts `rust-shell.exe`. Explorer is not the shell.

## Sub-features

- `launch-guard` starts the guard as the per-user shell.
- `launch-shell` starts `rust-shell.exe`.
- `launch-liveness` treats a live process and mutex as alive even before a window exists.
- `launch-fallback` starts `C:\Windows\explorer.exe` after repeated crashes or the recovery hotkey.

## How to get to it (user POV)

- Sign in as `shelltest` on VM `RustShellTest`.

## Driving it with PowerShell Direct

Preconditions:

- Checkpoint `clean-baseline` exists.
- `Invoke-RustShellVmTest.ps1` copied the Program Files build and set the `shelltest` shell.

- **Run smoke test.** Run `.\scripts\vm\Invoke-RustShellVmTest.ps1 -VmName RustShellTest`. `report.txt` shows `rust-shell=True`, `rust-shell-guard=True`, and `explorer=False`.
- **Read guard log.** Open `test-results/<timestamp>/guard.log`. The log contains `guard start` and a launch line for `rust-shell.exe`.
- **Confirm Search stayed on.** `report.txt` does not contain `FAIL Windows Search is stopped`.

## Gotchas

- A missing taskbar window is not proof the shell died. Check the process and `Local\rust-shell-single`.
- Cloud agents cannot run this journey.
