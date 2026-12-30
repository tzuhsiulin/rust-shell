# Minimal DWM Acrylic window from rust-shell: same backdrop as Start, cleared client.
# Does not replace the shell.

param(
    [string]$Exe = '',
    [string]$ProofDir = ''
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

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class BackdropReproShotNative {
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
}
"@

function Save-HwndPng([IntPtr]$Hwnd, [string]$Path, [int]$Pad) {
    $rect = New-Object 'BackdropReproShotNative+RECT'
    if (-not [BackdropReproShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $left = [Math]::Max(0, $rect.Left - $Pad)
    $top = [Math]::Max(0, $rect.Top - $Pad)
    $width = [Math]::Max(1, ($rect.Right - $rect.Left) + ($Pad * 2))
    $height = [Math]::Max(1, ($rect.Bottom - $rect.Top) + ($Pad * 2))
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($left, $top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $center = $bmp.GetPixel([int]($width / 2), [int]($height / 2))
    Write-Host ("repro_center path={0} rgb={1},{2},{3}" -f $Path, $center.R, $center.G, $center.B)
    $bmp.Dispose()
    return (Test-Path -LiteralPath $Path)
}

function Capture-BackdropRepro([string]$Theme, [int]$Dpi, [string]$Scale) {
    if (-not (Test-Path -LiteralPath $Exe)) {
        throw "missing exe $Exe"
    }
    $stdoutPath = Join-Path $env:TEMP "rust-shell-repro-$Theme-$Scale-stdout.txt"
    $stderrPath = Join-Path $env:TEMP "rust-shell-repro-$Theme-$Scale-stderr.txt"
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
    $env:RUST_SHELL_THEME = $Theme
    $env:RUST_SHELL_DPI = "$Dpi"
    $proc = Start-Process -FilePath $Exe -ArgumentList '--dev','--backdrop-repro' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    try {
        $deadline = (Get-Date).AddSeconds(8)
        $hwnd = [IntPtr]::Zero
        while ((Get-Date) -lt $deadline) {
            $proc.Refresh()
            if ($proc.HasExited) { throw "repro exited before window for $Theme $Scale" }
            $hwnd = [BackdropReproShotNative]::FindWindow('RustShellBackdropRepro', [NullString]::Value)
            if ($hwnd -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 50
        }
        if ($hwnd -eq [IntPtr]::Zero) { throw "no repro window for $Theme $Scale" }
        Start-Sleep -Seconds 2
        $stem = "repro-cleared-$Theme-$Scale"
        $path = Join-Path $ProofDir "$stem.png"
        $desktopPath = Join-Path $ProofDir "$stem-desktop.png"
        if (-not (Save-HwndPng $hwnd $path 0)) { throw "repro capture failed for $stem" }
        if (-not (Save-HwndPng $hwnd $desktopPath 24)) { throw "repro desktop capture failed for $stem" }
        Write-Host "screenshot=$path"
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
    }
}

foreach ($theme in @('light', 'dark')) {
    Capture-BackdropRepro $theme 96 '100'
    Capture-BackdropRepro $theme 144 '150'
}
