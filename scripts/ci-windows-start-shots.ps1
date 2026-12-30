# Capture Start flyout screenshots on windows-latest.
# Does not replace the shell. Light and dark are selected with RUST_SHELL_THEME.

param(
    [string]$Exe = '',
    [string]$ProofDir = '',
    [string]$Prefix = 'after'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($ProofDir)) {
    $ProofDir = Join-Path $env:RUNNER_TEMP 'start-flyout-shots'
}
if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}

New-Item -ItemType Directory -Force -Path $ProofDir | Out-Null
. (Join-Path $PSScriptRoot 'ci-windows-backdrop-proof.ps1')
Set-BackdropProofScene
Enable-ClientAreaAnimation

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class StartShotNative {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, ref RECT lpRect);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
}
"@

function Save-WindowPng([IntPtr]$Hwnd, [string]$Path) {
    $rect = New-Object 'StartShotNative+RECT'
    if (-not [StartShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return (Test-Path -LiteralPath $Path)
}

function Copy-PaddedStartBitmap([IntPtr]$Hwnd) {
    $rect = New-Object 'StartShotNative+RECT'
    if (-not [StartShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $null }
    $pad = 24
    $left = [Math]::Max(0, $rect.Left - $pad)
    $top = [Math]::Max(0, $rect.Top - $pad)
    $width = [Math]::Max(1, ($rect.Right - $rect.Left) + ($pad * 2))
    $height = [Math]::Max(1, ($rect.Bottom - $rect.Top) + ($pad * 2))
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($left, $top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    return $bmp
}

function Save-PaddedStartPng([IntPtr]$Hwnd, [string]$Path) {
    $bmp = Copy-PaddedStartBitmap $Hwnd
    if ($null -eq $bmp) { return $false }
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return (Test-Path -LiteralPath $Path)
}

function Set-AppsTheme([string]$Theme) {
    $light = if ($Theme -eq 'dark') { 0 } else { 1 }
    New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Force | Out-Null
    Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'AppsUseLightTheme' -Value $light -Type DWord
}

function Capture-Start([string]$Theme, [int]$Dpi, [string]$Scale, [string]$Path) {
    if (-not (Test-Path -LiteralPath $Exe)) {
        throw "missing exe $Exe"
    }
    Set-AppsTheme $Theme
    $stdoutPath = Join-Path $env:TEMP "rust-shell-start-$Theme-$Scale-stdout.txt"
    $stderrPath = Join-Path $env:TEMP "rust-shell-start-$Theme-$Scale-stderr.txt"
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
    $env:RUST_SHELL_THEME = $Theme
    $env:RUST_SHELL_DPI = "$Dpi"
    $env:RUST_SHELL_CAPTURE_DESKTOP = '1'
    $proc = Start-Process -FilePath $Exe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    try {
        $deadline = (Get-Date).AddSeconds(8)
        $taskbar = [IntPtr]::Zero
        while ((Get-Date) -lt $deadline) {
            $proc.Refresh()
            if ($proc.HasExited) { throw "shell exited before taskbar for $Theme" }
            $taskbar = [StartShotNative]::FindWindow('RustShellTaskbar', [NullString]::Value)
            if ($taskbar -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 50
        }
        if ($taskbar -eq [IntPtr]::Zero) { throw "no taskbar for $Theme" }
        [void][StartShotNative]::PostMessage($taskbar, 0x0100, [IntPtr]0x0D, [IntPtr]::Zero)
        $startDeadline = (Get-Date).AddSeconds(5)
        $start = [IntPtr]::Zero
        while ((Get-Date) -lt $startDeadline) {
            $candidate = [StartShotNative]::FindWindow('RustShellStart', [NullString]::Value)
            if ($candidate -ne [IntPtr]::Zero -and [StartShotNative]::IsWindowVisible($candidate)) {
                $start = $candidate
                break
            }
            Start-Sleep -Milliseconds 15
        }
        if ($start -eq [IntPtr]::Zero) { throw "no Start window for $Theme" }
        $motion = New-Object 'StartShotNative+RECT'
        $tops = New-Object System.Collections.Generic.List[int]
        $watch = [System.Diagnostics.Stopwatch]::StartNew()
        $midBmp = $null
        foreach ($sample in @(0, 40, 80, 160, 240)) {
            $remain = $sample - [int]$watch.ElapsedMilliseconds
            if ($remain -gt 0) {
                Start-Sleep -Milliseconds $remain
            }
            if ([StartShotNative]::GetWindowRect($start, [ref]$motion)) {
                $tops.Add($motion.Top)
                Write-Host ("start_motion_sample theme={0} scale={1} t_ms={2} elapsed_ms={3} top={4}" -f $Theme, $Scale, $sample, [int]$watch.ElapsedMilliseconds, $motion.Top)
                if ($sample -eq 0) {
                    $midBmp = Copy-PaddedStartBitmap $start
                }
            }
        }
        if ($null -ne $midBmp) {
            $midPath = $Path -replace '\.png$', '-mid-desktop.png'
            $midBmp.Save($midPath, [System.Drawing.Imaging.ImageFormat]::Png)
            $midBmp.Dispose()
            if (-not (Test-Path -LiteralPath $midPath)) { throw "mid capture failed for $Theme" }
            Write-Host "screenshot=$midPath"
        }
        if ($Prefix -eq 'after') {
            $doneDeadline = (Get-Date).AddSeconds(2)
            $log = ''
            while ((Get-Date) -lt $doneDeadline) {
                if (Test-Path -LiteralPath $stderrPath) {
                    $raw = Get-Content -LiteralPath $stderrPath -Raw
                    $log = if ($null -eq $raw) { '' } else { $raw }
                    if ($log -match 'start_motion done opening=true') { break }
                }
                Start-Sleep -Milliseconds 25
            }
            if ([StartShotNative]::GetWindowRect($start, [ref]$motion)) {
                $tops.Add($motion.Top)
            }
            if ($log -notmatch 'start_motion path=slide opening=true') {
                throw "Start slide did not run for $Theme $Scale"
            }
            if ($log -notmatch 'start_motion done opening=true') {
                throw "Start slide did not finish for $Theme $Scale"
            }
            if ($tops.Count -lt 2 -or $tops[0] -le $tops[$tops.Count - 1]) {
                throw "Start slide did not move up for $Theme $Scale tops=$($tops -join ',')"
            }
        }
        Start-Sleep -Seconds 3
        if (-not (Save-WindowPng $start $Path)) { throw "capture failed for $Theme" }
        $desktopPath = $Path -replace '\.png$', '-desktop.png'
        if (-not (Save-PaddedStartPng $start $desktopPath)) { throw "desktop capture failed for $Theme" }
        Write-Host "screenshot=$Path"
        Write-Host "screenshot=$desktopPath"
    }
    finally {
        if ($proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            $proc.WaitForExit(5000) | Out-Null
        }
        Write-ShellBackdropLog $stdoutPath $stderrPath
        Remove-Item Env:RUST_SHELL_THEME -ErrorAction SilentlyContinue
        Remove-Item Env:RUST_SHELL_DPI -ErrorAction SilentlyContinue
        Remove-Item Env:RUST_SHELL_CAPTURE_DESKTOP -ErrorAction SilentlyContinue
    }
}

foreach ($theme in @('light', 'dark')) {
    Capture-Start $theme 96 '100' (Join-Path $ProofDir "$Prefix-start-$theme.png")
    Capture-Start $theme 144 '150' (Join-Path $ProofDir "$Prefix-start-$theme-150.png")
}
