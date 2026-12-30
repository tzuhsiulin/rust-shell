---
name: verify-rust-shell
description: Drive rust-shell inside Hyper-V VM RustShellTest. Use when verifying shell launch, taskbar, IME, DPI, work area, or crash fallback. Never target the physical PC.
---

# Verify rust-shell

This skill drives the Windows shell in VM `RustShellTest` only. If the target is not that VM, stop.

Cloud agents cannot run Hyper-V. On a cloud VM, stop after host unit tests and record that VM proof is pending.

## Launch

On the Hyper-V host, after `clean-baseline` exists:

```powershell
cargo build --workspace --release --locked
.\scripts\vm\Invoke-RustShellVmTest.ps1 -VmName RustShellTest
```

Ready means PowerShell Direct can run as `shelltest`, `rust-shell-guard` and `rust-shell` are processes, and `test-results/<timestamp>/report.txt` exists.

Teardown is `Restore-VMCheckpoint -VMName RustShellTest -Name clean-baseline`. The orchestrator does this unless `-SkipRestore` is set.

## Doctor

```powershell
.\scripts\vm\Assert-RustShellTestTarget.ps1
Get-VM -Name RustShellTest
Get-VMCheckpoint -VMName RustShellTest -Name clean-baseline
```

Refuse to continue if the VM name is not `RustShellTest`, the checkpoint is missing, the guest computer name is unverified, or the guest computer name is not `RustShellTest`. Protected physical host names come from gitignored `scripts/vm/local.protected-hosts.txt` or env `RUSTSHELL_PROTECTED_HOSTS`. If neither is set, still refuse shell replacement unless the Hyper-V guest is verified.

## Drive

Use the feature files under `features/`. The harness is PowerShell Direct plus the VM console screenshot script.

Do not set Winlogon Shell on the physical PC. Do not print the credential.

## Evidence

Write proof under `test-results/<timestamp>/`:

- `report.txt` with process, mutex, Explorer, Search, and event checks
- `guard.log`
- `console.png` from `GetVirtualSystemThumbnailImage`

A green CI run is not VM proof. IME proof needs a screenshot after typing with Zhuyin and with Microsoft Pinyin.

## Cleanup

Restore `clean-baseline`. Keep `test-results/<timestamp>/`. Do not delete evidence.

## Helpers

- `scripts/vm/Invoke-RustShellVmTest.ps1`
- `scripts/vm/Copy-BuildToGuest.ps1`
- `scripts/vm/Set-ShellTestUserShell.ps1`
- `scripts/vm/Get-VmScreenshot.ps1`
- `scripts/vm/Assert-RustShellTestTarget.ps1`
