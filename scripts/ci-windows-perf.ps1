# Measure rust-shell --dev cold start, idle working set, and binary size.
# Does not replace the shell. Safe on windows-latest CI.

param(
    [string]$Exe = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}

if (-not (Test-Path -LiteralPath $Exe)) {
    throw "missing $Exe"
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Native {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
}
"@

function Write-ShellFailureDetail {
    $stderrPath = Join-Path $env:TEMP 'rust-shell-ci-stderr.txt'
    $stdoutPath = Join-Path $env:TEMP 'rust-shell-ci-stdout.txt'
    $logPath = Join-Path $env:LOCALAPPDATA 'rust-shell\logs\shell.log'
    foreach ($path in @($stderrPath, $stdoutPath, $logPath)) {
        if (Test-Path -LiteralPath $path) {
            Write-Host "---- $path ----"
            Get-Content -LiteralPath $path | ForEach-Object { Write-Host $_ }
        } else {
            Write-Host "missing $path"
        }
    }
}

$size = (Get-Item -LiteralPath $Exe).Length
$stdoutPath = Join-Path $env:TEMP 'rust-shell-ci-stdout.txt'
$stderrPath = Join-Path $env:TEMP 'rust-shell-ci-stderr.txt'
Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
$started = Get-Date
$proc = Start-Process -FilePath $Exe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
$deadline = (Get-Date).AddSeconds(8)
$visible = $false
while ((Get-Date) -lt $deadline) {
    $proc.Refresh()
    if ($proc.HasExited) {
        Write-ShellFailureDetail
        throw "rust-shell exited before the taskbar appeared, code=$($proc.ExitCode)"
    }
    if ([Native]::FindWindow('RustShellTaskbar', [NullString]::Value) -ne [IntPtr]::Zero) {
        $visible = $true
        break
    }
    Start-Sleep -Milliseconds 20
}
$elapsedMs = [int]((Get-Date) - $started).TotalMilliseconds
Start-Sleep -Seconds 2
$proc.Refresh()
if ($proc.HasExited) {
    Write-ShellFailureDetail
    throw "rust-shell exited during idle sample, code=$($proc.ExitCode)"
}
$workingSet = $proc.WorkingSet64
$private = $proc.PrivateMemorySize64
if (-not $proc.HasExited) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}

Write-Host "binary_bytes=$size"
Write-Host "cold_start_ms=$elapsedMs"
Write-Host "visible=$visible"
Write-Host "working_set_bytes=$workingSet"
Write-Host "private_bytes=$private"

if (-not $visible) { throw 'taskbar window did not appear' }
if ($elapsedMs -gt 1500) { throw "cold start $elapsedMs ms exceeds 1500 ms" }
if ($private -gt 30MB) { throw "private working set $private exceeds 30 MB" }
