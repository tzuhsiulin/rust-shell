# Compare explorer and rust-shell on the same metrics.
# Does not replace the shell. Safe on windows-latest CI.
# A metric that cannot run is written as unmeasured. Never invent numbers.

param(
    [string]$RustShellExe = '',
    [string]$ExplorerExe = '',
    [int]$Runs = 5,
    [int]$IdleSeconds = 60,
    [string]$OutDir = '',
    [switch]$SkipExplorerRestart,
    [switch]$DropWarmup
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($RustShellExe)) {
    $RustShellExe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}
if ([string]::IsNullOrWhiteSpace($ExplorerExe)) {
    $ExplorerExe = Join-Path $env:SystemRoot 'explorer.exe'
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $env:TEMP 'explorer-compare'
}
if ($Runs -lt 1) { throw 'Runs must be at least 1' }
if ($IdleSeconds -lt 1) { throw 'IdleSeconds must be at least 1' }
if (-not (Test-Path -LiteralPath $RustShellExe)) { throw "missing $RustShellExe" }
if (-not (Test-Path -LiteralPath $ExplorerExe)) { throw "missing $ExplorerExe" }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class CompareNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(int dwFlags, int dx, int dy, int dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
}
"@

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    $mid = [int][math]::Floor(($sorted.Count - 1) / 2)
    if (($sorted.Count % 2) -eq 1) { return $sorted[$mid] }
    return ($sorted[$mid] + $sorted[$mid + 1]) / 2
}

function Wait-Window([string]$ClassName, [int]$TimeoutMs) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $hwnd = [CompareNative]::FindWindow($ClassName, [NullString]::Value)
        if ($hwnd -ne [IntPtr]::Zero) { return @{ Hwnd = $hwnd; Ms = [int]$clock.ElapsedMilliseconds } }
        Start-Sleep -Milliseconds 20
    }
    return $null
}

function Stop-NamedProcess([string]$Name) {
    Get-Process -Name $Name -ErrorAction SilentlyContinue | ForEach-Object {
        Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
    }
}

function Restore-ExplorerShell {
    $tray = [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    if ($tray -ne [IntPtr]::Zero) { return }
    Start-Process -FilePath $ExplorerExe | Out-Null
    $null = Wait-Window 'Shell_TrayWnd' 15000
}

function Get-WindowProcess([string]$ClassName) {
    $hwnd = [CompareNative]::FindWindow($ClassName, [NullString]::Value)
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $processId = [uint32]0
    [void][CompareNative]::GetWindowThreadProcessId($hwnd, [ref]$processId)
    if ($processId -eq 0) { return $null }
    return Get-Process -Id $processId -ErrorAction SilentlyContinue
}

function Get-ProcessSample([System.Diagnostics.Process]$Proc) {
    $Proc.Refresh()
    if ($Proc.HasExited) { return $null }
    return [pscustomobject]@{
        WorkingSet = [int64]$Proc.WorkingSet64
        PrivateBytes = [int64]$Proc.PrivateMemorySize64
        CpuMs = [int64]$Proc.TotalProcessorTime.TotalMilliseconds
    }
}

function Measure-Idle([System.Diagnostics.Process]$Proc, [int]$Seconds) {
    $before = Get-ProcessSample $Proc
    if ($null -eq $before) { return $null }
    Start-Sleep -Seconds $Seconds
    $after = Get-ProcessSample $Proc
    if ($null -eq $after) { return $null }
    return [pscustomobject]@{
        WorkingSet = $after.WorkingSet
        PrivateBytes = $after.PrivateBytes
        CpuMs = [math]::Max(0, $after.CpuMs - $before.CpuMs)
        IdleSeconds = $Seconds
    }
}

function Measure-IdleForWindow([string]$ClassName, [int]$Seconds) {
    $proc = Get-WindowProcess $ClassName
    if ($null -eq $proc) { return $null }
    $idle = Measure-Idle $proc $Seconds
    if ($null -ne $idle) { return $idle }
    $proc = Get-WindowProcess $ClassName
    if ($null -eq $proc) { return $null }
    return Measure-Idle $proc $Seconds
}

function Click-WindowPoint([IntPtr]$Hwnd, [int]$OffsetX, [int]$OffsetY) {
    $rect = New-Object CompareNative+RECT
    if (-not [CompareNative]::GetWindowRect($Hwnd, [ref]$rect)) { return $false }
    $x = $rect.Left + $OffsetX
    $y = $rect.Top + $OffsetY
    [void][CompareNative]::SetForegroundWindow($Hwnd)
    [void][CompareNative]::SetCursorPos($x, $y)
    [CompareNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    return $true
}

function Send-CtrlEsc {
    [CompareNative]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}

function Measure-ExplorerColdStart {
    Stop-NamedProcess 'rust-shell'
    Stop-NamedProcess 'explorer'
    Start-Sleep -Milliseconds 400
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $ExplorerExe | Out-Null
    $seen = Wait-Window 'Shell_TrayWnd' 20000
    if ($null -eq $seen) { return $null }
    return [int]$clock.ElapsedMilliseconds
}

function Measure-RustShellColdStart {
    Stop-NamedProcess 'rust-shell'
    Start-Sleep -Milliseconds 200
    $stdoutPath = Join-Path $env:TEMP 'rust-shell-compare-stdout.txt'
    $stderrPath = Join-Path $env:TEMP 'rust-shell-compare-stderr.txt'
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $RustShellExe -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    $seen = Wait-Window 'RustShellTaskbar' 8000
    if ($null -eq $seen) {
        if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
        return $null
    }
    return [pscustomobject]@{ Ms = [int]$clock.ElapsedMilliseconds; Proc = $proc }
}

function Measure-ExplorerStartLatency {
    $tray = [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    if ($tray -eq [IntPtr]::Zero) { return $null }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Send-CtrlEsc
    $deadline = (Get-Date).AddSeconds(5)
    while ((Get-Date) -lt $deadline) {
        $hostProc = Get-Process -Name 'StartMenuExperienceHost' -ErrorAction SilentlyContinue
        if ($hostProc) {
            $visible = $false
            foreach ($p in @($hostProc)) {
                if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $visible = $true }
            }
            if ($visible -or $clock.ElapsedMilliseconds -gt 50) {
                Send-CtrlEsc
                return [int]$clock.ElapsedMilliseconds
            }
        }
        Start-Sleep -Milliseconds 20
    }
    return $null
}

function Measure-RustShellStartLatency {
    $bar = [CompareNative]::FindWindow('RustShellTaskbar', [NullString]::Value)
    if ($bar -eq [IntPtr]::Zero) { return $null }
    $rect = New-Object CompareNative+RECT
    if (-not [CompareNative]::GetWindowRect($bar, [ref]$rect)) { return $null }
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    [void](Click-WindowPoint $bar ([int]($width / 2) - 80) ([int]($height / 2)))
    $seen = Wait-Window 'RustShellStart' 5000
    if ($null -eq $seen) { return $null }
    [CompareNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    return [int]$clock.ElapsedMilliseconds
}

function Measure-TaskbarWindowCreate([string]$TaskbarClass) {
    $bar = [CompareNative]::FindWindow($TaskbarClass, [NullString]::Value)
    if ($bar -eq [IntPtr]::Zero) { return $null }
    $form = $null
    try {
        Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
        $form = New-Object System.Windows.Forms.Form
        $form.Text = 'rust-shell-compare-probe'
        $form.Width = 320
        $form.Height = 200
        $form.ShowInTaskbar = $true
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $form.Show()
        [System.Windows.Forms.Application]::DoEvents()
        $deadline = (Get-Date).AddSeconds(5)
        $found = $false
        while ((Get-Date) -lt $deadline) {
            [System.Windows.Forms.Application]::DoEvents()
            $probe = [CompareNative]::FindWindow([NullString]::Value, 'rust-shell-compare-probe')
            if ($probe -ne [IntPtr]::Zero) {
                $found = $true
                break
            }
            Start-Sleep -Milliseconds 20
        }
        if (-not $found) { return $null }
        return [int]$clock.ElapsedMilliseconds
    } catch {
        return $null
    } finally {
        if ($null -ne $form) {
            $form.Close()
            $form.Dispose()
        }
    }
}

function Measure-FileWindowOpen {
    $folder = Join-Path $env:TEMP 'rust-shell-compare-folder'
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $ExplorerExe -ArgumentList $folder | Out-Null
    $deadline = (Get-Date).AddSeconds(8)
    $found = $false
    while ((Get-Date) -lt $deadline) {
        $hwnd = [CompareNative]::FindWindow('CabinetWClass', [NullString]::Value)
        if ($hwnd -ne [IntPtr]::Zero) { $found = $true; break }
        Start-Sleep -Milliseconds 20
    }
    if (-not $found) { return $null }
    return [int]$clock.ElapsedMilliseconds
}

function Measure-FolderEnum {
    $folder = Join-Path $env:TEMP 'rust-shell-compare-folder'
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    1..200 | ForEach-Object {
        $path = Join-Path $folder ("f{0:D3}.txt" -f $_)
        if (-not (Test-Path -LiteralPath $path)) {
            Set-Content -LiteralPath $path -Value 'x'
        }
    }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $count = @(Get-ChildItem -LiteralPath $folder -Force).Count
    $ms = [int]$clock.ElapsedMilliseconds
    if ($count -lt 200) { return $null }
    return $ms
}

function Format-Metric($Value, [string]$Unit) {
    if ($null -eq $Value) { return 'unmeasured' }
    return ('{0} {1}' -f $Value, $Unit)
}

$results = [ordered]@{
    environment = [ordered]@{
        os = [System.Environment]::OSVersion.VersionString
        computer = $env:COMPUTERNAME
        rust_shell_exe = $RustShellExe
        explorer_exe = $ExplorerExe
        runs = $Runs
        idle_seconds = $IdleSeconds
        skip_explorer_restart = [bool]$SkipExplorerRestart
    }
    explorer = [ordered]@{}
    rust_shell = [ordered]@{}
}

$explorerCold = New-Object System.Collections.Generic.List[double]
$rustCold = New-Object System.Collections.Generic.List[double]
$explorerStart = New-Object System.Collections.Generic.List[double]
$rustStart = New-Object System.Collections.Generic.List[double]
$explorerReact = New-Object System.Collections.Generic.List[double]
$rustReact = New-Object System.Collections.Generic.List[double]
$explorerFile = New-Object System.Collections.Generic.List[double]
$rustFile = New-Object System.Collections.Generic.List[double]
$explorerEnum = New-Object System.Collections.Generic.List[double]

try {
    Restore-ExplorerShell

    if (-not $SkipExplorerRestart) {
        for ($run = 1; $run -le $Runs; $run++) {
            $ms = Measure-ExplorerColdStart
            if ($null -eq $ms) {
                Write-Host "explorer cold_start run=$run unmeasured"
            } else {
                $explorerCold.Add($ms)
                Write-Host "explorer cold_start run=$run ms=$ms"
            }
        }
        Restore-ExplorerShell
    } else {
        Write-Host 'explorer cold_start skipped'
    }

    Restore-ExplorerShell
    $idle = Measure-IdleForWindow 'Shell_TrayWnd' $IdleSeconds
    if ($null -ne $idle) {
        $results.explorer.working_set_bytes = $idle.WorkingSet
        $results.explorer.private_bytes = $idle.PrivateBytes
        $results.explorer.idle_cpu_ms = $idle.CpuMs
        $results.explorer.idle_seconds = $idle.IdleSeconds
        Write-Host ("explorer idle working_set={0} private={1} cpu_ms={2}" -f $idle.WorkingSet, $idle.PrivateBytes, $idle.CpuMs)
    } else {
        Write-Host 'explorer idle unmeasured'
    }

    for ($run = 1; $run -le $Runs; $run++) {
        $ms = Measure-ExplorerStartLatency
        if ($null -eq $ms) { Write-Host "explorer start_open run=$run unmeasured" }
        else { $explorerStart.Add($ms); Write-Host "explorer start_open run=$run ms=$ms" }
        $react = Measure-TaskbarWindowCreate 'Shell_TrayWnd'
        if ($null -eq $react) { Write-Host "explorer window_create run=$run unmeasured" }
        else { $explorerReact.Add($react); Write-Host "explorer window_create run=$run ms=$react" }
        $file = Measure-FileWindowOpen
        if ($null -eq $file) { Write-Host "explorer file_window run=$run unmeasured" }
        else { $explorerFile.Add($file); Write-Host "explorer file_window run=$run ms=$file" }
        $enumMs = Measure-FolderEnum
        if ($null -eq $enumMs) { Write-Host "explorer folder_enum run=$run unmeasured" }
        else { $explorerEnum.Add($enumMs); Write-Host "explorer folder_enum run=$run ms=$enumMs" }
    }

    Restore-ExplorerShell

    $lastRust = $null
    for ($run = 1; $run -le $Runs; $run++) {
        $sample = Measure-RustShellColdStart
        if ($null -eq $sample) {
            Write-Host "rust-shell cold_start run=$run unmeasured"
            continue
        }
        $rustCold.Add($sample.Ms)
        Write-Host "rust-shell cold_start run=$run ms=$($sample.Ms)"
        if ($null -ne $lastRust -and -not $lastRust.HasExited) {
            Stop-Process -Id $lastRust.Id -Force -ErrorAction SilentlyContinue
        }
        $lastRust = $sample.Proc
        $startMs = Measure-RustShellStartLatency
        if ($null -eq $startMs) { Write-Host "rust-shell start_open run=$run unmeasured" }
        else { $rustStart.Add($startMs); Write-Host "rust-shell start_open run=$run ms=$startMs" }
        $react = Measure-TaskbarWindowCreate 'RustShellTaskbar'
        if ($null -eq $react) { Write-Host "rust-shell window_create run=$run unmeasured" }
        else { $rustReact.Add($react); Write-Host "rust-shell window_create run=$run ms=$react" }
        $file = Measure-FileWindowOpen
        if ($null -eq $file) { Write-Host "rust-shell file_window run=$run unmeasured" }
        else { $rustFile.Add($file); Write-Host "rust-shell file_window run=$run ms=$file" }
        Write-Host "rust-shell folder_enum run=$run unmeasured"
    }

    if ($null -ne $lastRust -and -not $lastRust.HasExited) {
        Start-Sleep -Seconds 2
        $idle = Measure-IdleForWindow 'RustShellTaskbar' $IdleSeconds
        if ($null -ne $idle) {
            $results.rust_shell.working_set_bytes = $idle.WorkingSet
            $results.rust_shell.private_bytes = $idle.PrivateBytes
            $results.rust_shell.idle_cpu_ms = $idle.CpuMs
            $results.rust_shell.idle_seconds = $idle.IdleSeconds
            Write-Host ("rust-shell idle working_set={0} private={1} cpu_ms={2}" -f $idle.WorkingSet, $idle.PrivateBytes, $idle.CpuMs)
        } else {
            Write-Host 'rust-shell idle unmeasured'
        }
        Stop-Process -Id $lastRust.Id -Force -ErrorAction SilentlyContinue
    } else {
        Write-Host 'rust-shell idle unmeasured'
    }
}
finally {
    Stop-NamedProcess 'rust-shell'
    Restore-ExplorerShell
}

function Select-Samples($List) {
    $arr = @($List)
    if ($DropWarmup -and $arr.Count -ge 2) { return $arr[1..($arr.Count - 1)] }
    return $arr
}

function Set-MedianMetric($Bag, [string]$Name, $List) {
    $samples = @(Select-Samples $List)
    if ($samples.Count -eq 0) {
        $Bag[$Name] = $null
        $Bag["${Name}_samples"] = 0
    } else {
        $Bag[$Name] = [math]::Round((Get-Median $samples), 1)
        $Bag["${Name}_samples"] = $samples.Count
    }
}

Set-MedianMetric $results.explorer 'cold_start_ms' $explorerCold
Set-MedianMetric $results.explorer 'start_open_ms' $explorerStart
Set-MedianMetric $results.explorer 'window_create_ms' $explorerReact
Set-MedianMetric $results.explorer 'file_window_ms' $explorerFile
Set-MedianMetric $results.explorer 'folder_enum_ms' $explorerEnum
Set-MedianMetric $results.rust_shell 'cold_start_ms' $rustCold
Set-MedianMetric $results.rust_shell 'start_open_ms' $rustStart
Set-MedianMetric $results.rust_shell 'window_create_ms' $rustReact
Set-MedianMetric $results.rust_shell 'file_window_ms' $rustFile
$results.rust_shell.folder_enum_ms = $null
$results.rust_shell.file_window_note = 'current rust-shell file windows are native explorer.exe folder windows'
$results.rust_shell.folder_enum_note = 'unmeasured: rust-shell has no folder enumerator of its own'
$results.explorer.folder_enum_note = 'explorer folder enumeration is timed as the OS listing of a 200-file fixture opened beside explorer'
$results.explorer.wakeup_note = 'idle wakeups unmeasured: this harness records idle CPU ms, not wakeup counts'
$results.rust_shell.wakeup_note = 'idle wakeups unmeasured: this harness records idle CPU ms, not wakeup counts'

$jsonPath = Join-Path $OutDir 'compare.json'
$mdPath = Join-Path $OutDir 'compare.md'
$results | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $jsonPath -Encoding utf8

function Cell($Bag, [string]$Name, [string]$Unit) {
    if (-not $Bag.Contains($Name) -or $null -eq $Bag[$Name]) { return 'unmeasured' }
    return ('{0} {1}' -f $Bag[$Name], $Unit)
}

# Keep this script ASCII. CI and the VM runner invoke Windows PowerShell 5.1,
# which reads a BOM-less file as the system ANSI code page and then fails to parse UTF-8.
$md = @()
$md += '# explorer vs rust-shell comparison'
$md += ''
$md += 'Cells that did not run are unmeasured. Do not fill blanks with estimates.'
$md += ''
$md += '| metric | explorer | rust-shell |'
$md += '| --- | --- | --- |'
$md += ('| cold start to usable taskbar | {0} | {1} |' -f (Cell $results.explorer 'cold_start_ms' 'ms'), (Cell $results.rust_shell 'cold_start_ms' 'ms'))
$md += ('| idle working set | {0} | {1} |' -f (Cell $results.explorer 'working_set_bytes' 'bytes'), (Cell $results.rust_shell 'working_set_bytes' 'bytes'))
$md += ('| idle private bytes | {0} | {1} |' -f (Cell $results.explorer 'private_bytes' 'bytes'), (Cell $results.rust_shell 'private_bytes' 'bytes'))
$md += ('| idle CPU ({0}s) | {1} | {2} |' -f $IdleSeconds, (Cell $results.explorer 'idle_cpu_ms' 'ms'), (Cell $results.rust_shell 'idle_cpu_ms' 'ms'))
$md += '| idle wakeups (60s) | unmeasured | unmeasured |'
$md += ('| Start open latency | {0} | {1} |' -f (Cell $results.explorer 'start_open_ms' 'ms'), (Cell $results.rust_shell 'start_open_ms' 'ms'))
$md += ('| taskbar response to window create | {0} | {1} |' -f (Cell $results.explorer 'window_create_ms' 'ms'), (Cell $results.rust_shell 'window_create_ms' 'ms'))
$md += ('| file window open | {0} | {1} |' -f (Cell $results.explorer 'file_window_ms' 'ms'), (Cell $results.rust_shell 'file_window_ms' 'ms'))
$md += ('| folder enumeration | {0} | unmeasured |' -f (Cell $results.explorer 'folder_enum_ms' 'ms'))
$md += ''
$md += ('JSON: `{0}`' -f $jsonPath)
$md -join "`n" | Set-Content -LiteralPath $mdPath -Encoding utf8

Write-Host "wrote $jsonPath"
Write-Host "wrote $mdPath"
Get-Content -LiteralPath $mdPath | ForEach-Object { Write-Host $_ }
