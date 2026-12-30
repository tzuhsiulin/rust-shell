# Capture taskbar and desktop screenshots on windows-latest.
# Does not replace the shell. Light/dark and 100%/150% DPI are selected with env vars.

param(
    [string]$Exe = '',
    [string]$ProofDir = '',
    [string]$Prefix = 'after'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($ProofDir)) {
    $ProofDir = Join-Path $env:RUNNER_TEMP 'taskbar-desktop-shots'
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
public static class TaskbarShotNative {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT {
        public int X;
        public int Y;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, ref RECT lpRect);
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, ref RECT lpRect);
    [DllImport("user32.dll")]
    public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool UpdateWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool InvalidateRect(IntPtr hWnd, IntPtr lpRect, bool bErase);
    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
}
"@

function Save-WindowPng([IntPtr]$Hwnd, [string]$Path) {
    if ($Hwnd -eq [IntPtr]::Zero -or -not [TaskbarShotNative]::IsWindow($Hwnd)) { return $false }
    $rect = New-Object 'TaskbarShotNative+RECT'
    if (-not [TaskbarShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $graphics.GetHdc()
    $printed = [TaskbarShotNative]::PrintWindow($Hwnd, $hdc, 2)
    $graphics.ReleaseHdc($hdc)
    if (-not $printed) {
        $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    }
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host ("screenshot={0} size={1}x{2}" -f $Path, $width, $height)
    return (Test-Path -LiteralPath $Path)
}

function Save-StartPng([IntPtr]$Hwnd, [string]$Path) {
    if ($Hwnd -eq [IntPtr]::Zero -or -not [TaskbarShotNative]::IsWindow($Hwnd)) { return $false }
    $rect = New-Object 'TaskbarShotNative+RECT'
    if (-not [TaskbarShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host ("screenshot={0} size={1}x{2}" -f $Path, $width, $height)
    return (Test-Path -LiteralPath $Path)
}

function Save-PaddedStartPng([IntPtr]$Hwnd, [string]$Path) {
    if ($Hwnd -eq [IntPtr]::Zero -or -not [TaskbarShotNative]::IsWindow($Hwnd)) { return $false }
    $rect = New-Object 'TaskbarShotNative+RECT'
    if (-not [TaskbarShotNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $pad = 24
    $left = [Math]::Max(0, $rect.Left - $pad)
    $top = [Math]::Max(0, $rect.Top - $pad)
    $width = [Math]::Max(1, ($rect.Right - $rect.Left) + ($pad * 2))
    $height = [Math]::Max(1, ($rect.Bottom - $rect.Top) + ($pad * 2))
    $bmp = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($left, $top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host ("screenshot={0} size={1}x{2}" -f $Path, $width, $height)
    return (Test-Path -LiteralPath $Path)
}

function Save-ScreenPng([string]$Path) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.CopyFromScreen($bounds.Left, $bounds.Top, 0, 0, $bmp.Size)
    $graphics.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host ("screenshot={0} size={1}x{2}" -f $Path, $bounds.Width, $bounds.Height)
}

function Set-AppsTheme([string]$Theme) {
    $light = if ($Theme -eq 'dark') { 0 } else { 1 }
    New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Force | Out-Null
    Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'AppsUseLightTheme' -Value $light -Type DWord
}

function Close-TaskView() {
    [TaskbarShotNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [TaskbarShotNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
}

function Get-NotepadHwnd([System.Diagnostics.Process]$Notepad) {
    $deadline = (Get-Date).AddSeconds(5)
    while ((Get-Date) -lt $deadline) {
        $Notepad.Refresh()
        if ($Notepad.MainWindowHandle -ne [IntPtr]::Zero) {
            return $Notepad.MainWindowHandle
        }
        Start-Sleep -Milliseconds 50
    }
    return [IntPtr]::Zero
}

function Set-NotepadForeground([System.Diagnostics.Process]$Notepad) {
    Close-TaskView
    $hwnd = Get-NotepadHwnd $Notepad
    if ($hwnd -eq [IntPtr]::Zero) { throw 'notepad has no window' }
    $deadline = (Get-Date).AddSeconds(4)
    while ((Get-Date) -lt $deadline) {
        [void][TaskbarShotNative]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 80
        if ([TaskbarShotNative]::GetForegroundWindow() -eq $hwnd) {
            return
        }
    }
    throw 'notepad did not become foreground'
}

function Assert-ActivePip([string]$Path, [string]$Theme) {
    $bmp = New-Object System.Drawing.Bitmap $Path
    try {
        $accent = if ($Theme -eq 'dark') {
            [System.Drawing.Color]::FromArgb(96, 165, 250)
        } else {
            [System.Drawing.Color]::FromArgb(0, 95, 184)
        }
        $hits = 0
        for ($y = [Math]::Max(0, $bmp.Height - 12); $y -lt $bmp.Height; $y++) {
            for ($x = 0; $x -lt $bmp.Width; $x++) {
                $pixel = $bmp.GetPixel($x, $y)
                if ([Math]::Abs([int]$pixel.R - [int]$accent.R) -le 12 -and
                    [Math]::Abs([int]$pixel.G - [int]$accent.G) -le 12 -and
                    [Math]::Abs([int]$pixel.B - [int]$accent.B) -le 18) {
                    $hits++
                }
            }
        }
        Write-Host ("active_pip={0} hits={1}" -f $Path, $hits)
        if ($hits -lt 12) {
            throw "rest shot $Path has no active accent pip"
        }
    }
    finally {
        $bmp.Dispose()
    }
}

function Wait-Window([string]$ClassName, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $hwnd = [TaskbarShotNative]::FindWindow($ClassName, [NullString]::Value)
        if ($hwnd -ne [IntPtr]::Zero) { return $hwnd }
        Start-Sleep -Milliseconds 50
    }
    return [IntPtr]::Zero
}

function Wait-TaskbarPlaced([IntPtr]$Hwnd, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $rect = New-Object 'TaskbarShotNative+RECT'
        if ([TaskbarShotNative]::GetWindowRect($Hwnd, [ref]$rect)) {
            $width = $rect.Right - $rect.Left
            if ($width -ge 200) { return $true }
        }
        Start-Sleep -Milliseconds 50
    }
    return $false
}

function Capture-TaskbarDesktop([string]$Theme, [int]$Dpi, [string]$Scale) {
    if (-not (Test-Path -LiteralPath $Exe)) {
        throw "missing exe $Exe"
    }
    Set-AppsTheme $Theme
    $env:RUST_SHELL_THEME = $Theme
    $env:RUST_SHELL_DPI = "$Dpi"
    $env:RUST_SHELL_CAPTURE_DESKTOP = '1'
    $env:RUST_SHELL_PREVIEW_TRAY = '1'
    $stdoutPath = Join-Path $env:TEMP "rust-shell-taskbar-$Theme-$Scale-stdout.txt"
    $stderrPath = Join-Path $env:TEMP "rust-shell-taskbar-$Theme-$Scale-stderr.txt"
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
    $notepad = Start-Process -FilePath "$env:WINDIR\System32\notepad.exe" -PassThru
    $proc = Start-Process -FilePath $Exe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    try {
        $taskbar = Wait-Window 'RustShellTaskbar' 8
        if ($taskbar -eq [IntPtr]::Zero) { throw "no taskbar for $Theme $Scale" }
        if (-not (Wait-TaskbarPlaced $taskbar 8)) { throw "taskbar stayed at create size for $Theme $Scale" }
        $desktop = Wait-Window 'RustShellDesktop' 5
        Start-Sleep -Seconds 2
        Set-NotepadForeground $notepad
        [void][TaskbarShotNative]::InvalidateRect($taskbar, [IntPtr]::Zero, $true)
        [void][TaskbarShotNative]::UpdateWindow($taskbar)
        Start-Sleep -Milliseconds 200
        [void][TaskbarShotNative]::SetCursorPos(8, 8)
        Start-Sleep -Milliseconds 160
        $stem = "$Prefix-$Theme-$Scale"
        $restPath = Join-Path $ProofDir "$stem-taskbar.png"
        if (-not (Save-WindowPng $taskbar $restPath)) {
            throw "taskbar capture failed for $Theme $Scale"
        }
        Assert-ActivePip $restPath $Theme
        $desktopPath = Join-Path $ProofDir "$stem-desktop.png"
        if ($desktop -ne [IntPtr]::Zero) {
            if (-not (Save-WindowPng $desktop $desktopPath)) {
                throw "desktop capture failed for $Theme $Scale"
            }
        } else {
            Write-Host "desktop_fallback_screen=$Theme-$Scale"
            Save-ScreenPng $desktopPath
        }
        Save-ScreenPng (Join-Path $ProofDir "$stem-screen.png")

        $client = New-Object 'TaskbarShotNative+RECT'
        [void][TaskbarShotNative]::GetClientRect($taskbar, [ref]$client)
        $hoverX = if ($Prefix -eq 'after') {
            $layoutDpi = $Dpi
            if ($layoutDpi -eq 0) { $layoutDpi = 96 }
            $button = [int][Math]::Round(40 * $layoutDpi / 96.0)
            $gap = [int][Math]::Round(8 * $layoutDpi / 96.0)
            $width = $client.Right - $client.Left
            $windows = 0
            foreach ($procWindow in @(Get-Process | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero -and $_.MainWindowTitle })) {
                if ($procWindow.ProcessName -notin @('rust-shell', 'powershell', 'pwsh')) { $windows++ }
            }
            $group = $button + $gap + $button + $gap + $button
            for ($i = 0; $i -lt $windows; $i++) { $group += $gap + $button }
            $startLeft = [Math]::Max(12, [int](($width - $group) / 2))
            $searchX = $startLeft + $button + $gap + [int]($button / 2)
            Write-Host ("hover_search dpi={0} windows={1} x={2}" -f $layoutDpi, $windows, $searchX)
            $searchX
        } else {
            [Math]::Min(160, [Math]::Max(96, [int](($client.Right - $client.Left) / 5)))
        }
        $hoverY = [Math]::Max(1, [int](($client.Bottom - $client.Top) / 2))
        $lparam = [IntPtr](($hoverY -shl 16) -bor ($hoverX -band 0xFFFF))
        $screen = New-Object 'TaskbarShotNative+POINT'
        $screen.X = $hoverX
        $screen.Y = $hoverY
        [void][TaskbarShotNative]::ClientToScreen($taskbar, [ref]$screen)
        [void][TaskbarShotNative]::SetCursorPos($screen.X, $screen.Y)
        Start-Sleep -Milliseconds 80
        [void][TaskbarShotNative]::SendMessage($taskbar, 0x0200, [IntPtr]::Zero, $lparam)
        [void][TaskbarShotNative]::InvalidateRect($taskbar, [IntPtr]::Zero, $true)
        [void][TaskbarShotNative]::UpdateWindow($taskbar)
        [void][TaskbarShotNative]::SendMessage($taskbar, 0x000F, [IntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 80
        if (-not (Save-WindowPng $taskbar (Join-Path $ProofDir "$stem-taskbar-hover.png"))) {
            throw "hover capture failed for $Theme $Scale"
        }
        [void][TaskbarShotNative]::SendMessage($taskbar, 0x0201, [IntPtr]1, $lparam)
        Start-Sleep -Milliseconds 120
        if (-not (Save-WindowPng $taskbar (Join-Path $ProofDir "$stem-taskbar-pressed.png"))) {
            throw "pressed capture failed for $Theme $Scale"
        }
        [void][TaskbarShotNative]::SendMessage($taskbar, 0x0202, [IntPtr]::Zero, $lparam)
        Start-Sleep -Milliseconds 80
        Close-TaskView
        $openedByClick = [TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value)
        if ($openedByClick -ne [IntPtr]::Zero) {
            [void][TaskbarShotNative]::PostMessage($openedByClick, 0x0100, [IntPtr]0x1B, [IntPtr]::Zero)
            $clickCloseDeadline = (Get-Date).AddSeconds(3)
            while ((Get-Date) -lt $clickCloseDeadline) {
                if ([TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value) -eq [IntPtr]::Zero) {
                    break
                }
                Start-Sleep -Milliseconds 25
            }
            if ([TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value) -ne [IntPtr]::Zero) {
                throw "Start opened by search click did not close for $Theme $Scale"
            }
        }

        [void][TaskbarShotNative]::PostMessage($taskbar, 0x0100, [IntPtr]0x0D, [IntPtr]::Zero)
        $start = Wait-Window 'RustShellStart' 5
        if ($start -eq [IntPtr]::Zero) { throw "no Start window for $Theme $Scale" }
        Start-Sleep -Milliseconds 400
        $openPath = Join-Path $ProofDir "$stem-start-open.png"
        if (-not (Save-StartPng $start $openPath)) {
            throw "start open capture failed for $Theme $Scale"
        }
        $desktopPath = Join-Path $ProofDir "$stem-start-open-desktop.png"
        if (-not (Save-PaddedStartPng $start $desktopPath)) {
            throw "start desktop capture failed for $Theme $Scale"
        }
        Start-Sleep -Milliseconds 220
        $startLate = [TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value)
        $latePath = Join-Path $ProofDir "$stem-start-open-late.png"
        if ($startLate -ne [IntPtr]::Zero -and (Save-StartPng $startLate $latePath)) {
            Write-Host "start_late=$latePath"
        } elseif (Test-Path -LiteralPath $openPath) {
            Copy-Item -LiteralPath $openPath -Destination $latePath -Force
            Write-Host "start_late_best_effort=$latePath"
        } else {
            throw "start late capture failed for $Theme $Scale"
        }
        $startClose = [TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value)
        if ($startClose -eq [IntPtr]::Zero) { throw "Start closed before escape for $Theme $Scale" }
        [void][TaskbarShotNative]::PostMessage($startClose, 0x0100, [IntPtr]0x1B, [IntPtr]::Zero)
        $closeDeadline = (Get-Date).AddSeconds(3)
        $closed = $false
        while ((Get-Date) -lt $closeDeadline) {
            if ([TaskbarShotNative]::FindWindow('RustShellStart', [NullString]::Value) -eq [IntPtr]::Zero) {
                $closed = $true
                break
            }
            Start-Sleep -Milliseconds 50
        }
        Write-Host ("start_closed={0}" -f $closed)
        if (-not $closed) { throw "Start did not close for $Theme $Scale" }
        if (-not (Save-WindowPng $taskbar (Join-Path $ProofDir "$stem-taskbar-after-close.png"))) {
            throw "after-close capture failed for $Theme $Scale"
        }
        [void][TaskbarShotNative]::SetCursorPos(8, 8)
    }
    finally {
        if ($proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            $proc.WaitForExit(5000) | Out-Null
        }
        if ($notepad -and -not $notepad.HasExited) {
            Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue
        }
        Write-ShellBackdropLog $stdoutPath $stderrPath
        Remove-Item Env:RUST_SHELL_THEME -ErrorAction SilentlyContinue
        Remove-Item Env:RUST_SHELL_DPI -ErrorAction SilentlyContinue
        Remove-Item Env:RUST_SHELL_CAPTURE_DESKTOP -ErrorAction SilentlyContinue
        Remove-Item Env:RUST_SHELL_PREVIEW_TRAY -ErrorAction SilentlyContinue
    }
}

Add-Type -AssemblyName System.Windows.Forms
foreach ($theme in @('light', 'dark')) {
    Capture-TaskbarDesktop $theme 96 '100'
    Capture-TaskbarDesktop $theme 144 '150'
}
