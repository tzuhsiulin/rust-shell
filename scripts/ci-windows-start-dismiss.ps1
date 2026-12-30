# Probe Start dismiss paths on windows-latest.
# Does not replace the shell.
# Regression: the shell must stay alive after Start closes because focus moved
# to another window.

param(
    [string]$Exe = '',
    [string]$Label = 'current'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ci-windows-backdrop-proof.ps1')
Enable-ClientAreaAnimation

if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
    throw "missing exe $Exe"
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class StartDismissNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr hwndParent, IntPtr hwndChildAfter, string lpszClass, string lpszWindow);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern IntPtr GetFocus();
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, ref RECT lpRect);
    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }
    [DllImport("user32.dll")]
    public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")]
    public static extern uint GetCurrentThreadId();
}
"@

function Wait-Window([string]$ClassName, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        $hwnd = [StartDismissNative]::FindWindow($ClassName, [NullString]::Value)
        if ($hwnd -ne [IntPtr]::Zero) { return $hwnd }
        Start-Sleep -Milliseconds 50
    }
    return [IntPtr]::Zero
}

function Wait-StartClosed([int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if ([StartDismissNative]::FindWindow('RustShellStart', [NullString]::Value) -eq [IntPtr]::Zero) {
            return $true
        }
        Start-Sleep -Milliseconds 50
    }
    return $false
}

function Open-Start([IntPtr]$Taskbar) {
    $existing = [StartDismissNative]::FindWindow('RustShellStart', [NullString]::Value)
    if ($existing -ne [IntPtr]::Zero) {
        throw "Start already open before $Label open"
    }
    [void][StartDismissNative]::PostMessage($Taskbar, 0x0100, [IntPtr]0x0D, [IntPtr]::Zero)
    $start = Wait-Window 'RustShellStart' 5
    if ($start -eq [IntPtr]::Zero) { throw "Start did not open for $Label" }
    Focus-Window $start
    Start-Sleep -Milliseconds 250
    return $start
}

function Focus-Window([IntPtr]$Hwnd) {
    $otherPid = 0
    $other = [StartDismissNative]::GetWindowThreadProcessId($Hwnd, [ref]$otherPid)
    $self = [StartDismissNative]::GetCurrentThreadId()
    [void][StartDismissNative]::AttachThreadInput($self, $other, $true)
    [void][StartDismissNative]::SetForegroundWindow($Hwnd)
    [void][StartDismissNative]::AttachThreadInput($self, $other, $false)
}

$stdoutPath = Join-Path $env:TEMP "rust-shell-dismiss-$Label-stdout.txt"
$stderrPath = Join-Path $env:TEMP "rust-shell-dismiss-$Label-stderr.txt"
Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
$notepad = Start-Process -FilePath "$env:WINDIR\System32\notepad.exe" -PassThru
$proc = Start-Process -FilePath $Exe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
try {
    $taskbar = Wait-Window 'RustShellTaskbar' 8
    if ($taskbar -eq [IntPtr]::Zero) { throw "no taskbar for $Label" }
    Start-Sleep -Seconds 1

    $start = Open-Start $taskbar
    $edit = [StartDismissNative]::FindWindowEx($start, [IntPtr]::Zero, 'EDIT', [NullString]::Value)
    $proc.Refresh()
    Write-Host ("label={0} alive_before_esc={1} start={2} edit={3}" -f $Label, (-not $proc.HasExited), $start, $edit)
    $posted = [StartDismissNative]::PostMessage($start, 0x0100, [IntPtr]0x1B, [IntPtr]::Zero)
    $escStartClosed = Wait-StartClosed 3
    $proc.Refresh()
    Write-Host ("label={0} path=esc_start posted={1} closed={2} alive={3}" -f $Label, $posted, $escStartClosed, (-not $proc.HasExited))

    if (-not $escStartClosed -and -not $proc.HasExited) {
        $start = [StartDismissNative]::FindWindow('RustShellStart', [NullString]::Value)
        $edit = [StartDismissNative]::FindWindowEx($start, [IntPtr]::Zero, 'EDIT', [NullString]::Value)
        if ($edit -ne [IntPtr]::Zero) {
            [void][StartDismissNative]::PostMessage($edit, 0x0100, [IntPtr]0x1B, [IntPtr]::Zero)
            $escEditClosed = Wait-StartClosed 3
        } else {
            $escEditClosed = $false
        }
        $proc.Refresh()
        Write-Host ("label={0} path=esc_edit closed={1} alive={2}" -f $Label, $escEditClosed, (-not $proc.HasExited))
    } else {
        $escEditClosed = $escStartClosed
        Write-Host ("label={0} path=esc_edit closed={1} skipped_because_start_esc_worked=true" -f $Label, $escEditClosed)
    }

    if ($proc.HasExited) {
        Write-Host ("stdout={0}" -f ((Get-Content -LiteralPath $stdoutPath -ErrorAction SilentlyContinue) -join "`n"))
        Write-Host ("stderr={0}" -f ((Get-Content -LiteralPath $stderrPath -ErrorAction SilentlyContinue) -join "`n"))
        throw "shell exited during Esc probe for $Label"
    }
    if (-not $escStartClosed -and -not $escEditClosed) {
        throw "Esc did not close Start for $Label"
    }

    $start = Open-Start $taskbar
    $client = New-Object 'StartDismissNative+RECT'
    [void][StartDismissNative]::GetClientRect($taskbar, [ref]$client)
    $dpi = [StartDismissNative]::GetDpiForWindow($taskbar)
    if ($dpi -eq 0) { $dpi = 96 }
    $button = [int][Math]::Round(40 * $dpi / 96.0)
    $gap = [int][Math]::Round(8 * $dpi / 96.0)
    $width = $client.Right - $client.Left
    $height = $client.Bottom - $client.Top
    $windows = 0
    foreach ($procWindow in @(Get-Process | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero -and $_.MainWindowTitle })) {
        if ($procWindow.ProcessName -notin @('rust-shell', 'powershell', 'pwsh')) { $windows++ }
    }
    $group = $button + $gap + $button + $gap + $button
    for ($i = 0; $i -lt $windows; $i++) { $group += $gap + $button }
    $startLeft = [Math]::Max(12, [int](($width - $group) / 2))
    $clickX = $startLeft + [int]($button / 2)
    $clickY = [int]($height / 2)
    $lparam = [IntPtr](($clickY -shl 16) -bor $clickX)
    [void][StartDismissNative]::SendMessage($taskbar, 0x0201, [IntPtr]1, $lparam)
    [void][StartDismissNative]::SendMessage($taskbar, 0x0202, [IntPtr]::Zero, $lparam)
    $toggleClosed = Wait-StartClosed 3
    $proc.Refresh()
    Write-Host ("label={0} path=start_toggle closed={1} alive={2}" -f $Label, $toggleClosed, (-not $proc.HasExited))
    if ($proc.HasExited) { throw "shell exited during Start toggle probe for $Label" }
    if (-not $toggleClosed) { throw "Start-button toggle did not close Start for $Label" }

    $start = Open-Start $taskbar
    Focus-Window($notepad.MainWindowHandle)
    $focusClosed = Wait-StartClosed 3
    $proc.Refresh()
    $aliveAfterFocusLoss = -not $proc.HasExited
    Write-Host ("label={0} path=focus_loss closed={1} alive={2} exit={3}" -f $Label, $focusClosed, $aliveAfterFocusLoss, $(if ($aliveAfterFocusLoss) { 'running' } else { $proc.ExitCode }))
    if (-not $aliveAfterFocusLoss) {
        Write-Host ("stdout={0}" -f ((Get-Content -LiteralPath $stdoutPath -ErrorAction SilentlyContinue) -join "`n"))
        Write-Host ("stderr={0}" -f ((Get-Content -LiteralPath $stderrPath -ErrorAction SilentlyContinue) -join "`n"))
        $shellLog = Join-Path $env:LOCALAPPDATA 'rust-shell\logs\shell.log'
        if (Test-Path -LiteralPath $shellLog) {
            Write-Host ("shell.log={0}" -f ((Get-Content -LiteralPath $shellLog -ErrorAction SilentlyContinue) -join "`n"))
        }
        throw "shell exited during focus-loss probe for $Label"
    }
    if (-not $focusClosed) { throw "focus loss did not close Start for $Label" }

    $start = Open-Start $taskbar
    Focus-Window($notepad.MainWindowHandle)
    $focusClosedAgain = Wait-StartClosed 3
    $proc.Refresh()
    $aliveAfterSecondFocusLoss = -not $proc.HasExited
    Write-Host ("label={0} path=focus_loss_repeat closed={1} alive={2}" -f $Label, $focusClosedAgain, $aliveAfterSecondFocusLoss)
    if (-not $aliveAfterSecondFocusLoss) { throw "shell exited during repeated focus-loss probe for $Label" }
    if (-not $focusClosedAgain) { throw "repeated focus loss did not close Start for $Label" }

    $start = Open-Start $taskbar
    Focus-Window($notepad.MainWindowHandle)
    $clickX = 400
    $clickY = 300
    $clickParam = [IntPtr](($clickY -shl 16) -bor $clickX)
    [void][StartDismissNative]::PostMessage($notepad.MainWindowHandle, 0x0201, [IntPtr]1, $clickParam)
    [void][StartDismissNative]::PostMessage($notepad.MainWindowHandle, 0x0202, [IntPtr]::Zero, $clickParam)
    $outsideClosed = Wait-StartClosed 3
    $proc.Refresh()
    Write-Host ("label={0} path=click_outside closed={1} alive={2}" -f $Label, $outsideClosed, (-not $proc.HasExited))
    if ($proc.HasExited) { throw "shell exited during click-outside probe for $Label" }
    if (-not $outsideClosed) { throw "click outside did not close Start for $Label" }

    $motionLog = ''
    if (Test-Path -LiteralPath $stderrPath) { $motionLog = Get-Content -LiteralPath $stderrPath -Raw }
    if ($motionLog -notmatch 'start_motion path=slide opening=true') {
        throw "Start open slide did not run for $Label"
    }
    if ($motionLog -notmatch 'start_motion path=slide opening=false') {
        throw "Start close slide did not run for $Label"
    }
}
finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        $proc.WaitForExit(5000) | Out-Null
    }
    if ($notepad -and -not $notepad.HasExited) {
        Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue
    }
}
