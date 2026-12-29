# Prove Start icon extraction on windows-latest.
# Does not replace the shell. Screenshot capture is best-effort.

param(
    [string]$Exe = '',
    [string]$ProofDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($ProofDir)) {
    $ProofDir = Join-Path $env:RUNNER_TEMP 'start-icon-proof'
}
if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}

New-Item -ItemType Directory -Force -Path $ProofDir | Out-Null
$env:RUST_SHELL_ICON_PROOF = $ProofDir

Write-Host "icon_proof_dir=$ProofDir"
cargo test -p rust-shell --locked known_shortcut_extracts_nonempty_bitmap -- --nocapture
if ($LASTEXITCODE -ne 0) { throw "known shortcut icon extraction failed" }
cargo test -p rust-shell --locked start_menu_shortcut_extracts_nonempty_bitmap -- --nocapture
if ($LASTEXITCODE -ne 0) { throw "Start Menu shortcut icon extraction failed" }

Add-Type -AssemblyName System.Drawing
Get-ChildItem -LiteralPath $ProofDir -Filter '*.bmp' | ForEach-Object {
    Write-Host ("icon_bitmap={0} bytes={1}" -f $_.Name, $_.Length)
    if ($_.Length -lt 100) { throw "$($_.Name) is too small to be a real icon bitmap" }
    $image = [System.Drawing.Bitmap]::FromFile($_.FullName)
    $png = [System.IO.Path]::ChangeExtension($_.FullName, '.png')
    $image.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
    $image.Dispose()
    Write-Host ("icon_png={0}" -f [System.IO.Path]::GetFileName($png))
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Native {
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
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
}
"@

function Save-WindowPng([IntPtr]$Hwnd, [string]$Path) {
    $rect = New-Object 'Native+RECT'
    if (-not [Native]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $graphics.GetHdc()
    $printed = [Native]::PrintWindow($Hwnd, $hdc, 2)
    $graphics.ReleaseHdc($hdc)
    if (-not $printed) {
        $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    }
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return (Test-Path -LiteralPath $Path)
}

if (-not (Test-Path -LiteralPath $Exe)) {
    Write-Host "screenshot_skipped=missing_exe"
    exit 0
}

$stdoutPath = Join-Path $env:TEMP 'rust-shell-icon-stdout.txt'
$stderrPath = Join-Path $env:TEMP 'rust-shell-icon-stderr.txt'
Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
$proc = $null
try {
    $proc = Start-Process -FilePath $Exe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    $deadline = (Get-Date).AddSeconds(8)
    $taskbar = [IntPtr]::Zero
    while ((Get-Date) -lt $deadline) {
        $proc.Refresh()
        if ($proc.HasExited) {
            Write-Host "screenshot_skipped=shell_exited"
            return
        }
        $taskbar = [Native]::FindWindow('RustShellTaskbar', [NullString]::Value)
        if ($taskbar -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 50
    }
    if ($taskbar -eq [IntPtr]::Zero) {
        Write-Host "screenshot_skipped=no_taskbar"
        return
    }
    [void][Native]::PostMessage($taskbar, 0x0100, [IntPtr]0x0D, [IntPtr]::Zero)
    $startDeadline = (Get-Date).AddSeconds(5)
    $start = [IntPtr]::Zero
    while ((Get-Date) -lt $startDeadline) {
        $start = [Native]::FindWindow('RustShellStart', [NullString]::Value)
        if ($start -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 50
    }
    if ($start -eq [IntPtr]::Zero) {
        Write-Host "screenshot_skipped=no_start"
        return
    }
    Start-Sleep -Seconds 3
    $shot = Join-Path $ProofDir 'start-windows.png'
    if (Save-WindowPng $start $shot) {
        Write-Host "screenshot=$shot"
    } else {
        Write-Host "screenshot_skipped=capture_failed"
    }
}
catch {
    Write-Host ("screenshot_skipped={0}" -f $_.Exception.Message)
}
finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        $proc.WaitForExit(5000) | Out-Null
    }
}
