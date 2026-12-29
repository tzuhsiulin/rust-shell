# Measure rust-shell --dev cold start, idle working set, and binary size.
# Does not replace the shell. Safe on windows-latest CI.

param(
    [string]$Exe = '',
    [int]$Runs = 5,
    [string]$Label = 'current'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Exe)) {
    $Exe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}

if (-not (Test-Path -LiteralPath $Exe)) {
    throw "missing $Exe"
}

if ($Runs -lt 1) {
    throw "Runs must be at least 1"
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

function Get-Median([int[]]$Values) {
    $sorted = @($Values | Sort-Object)
    $mid = [int][math]::Floor(($sorted.Count - 1) / 2)
    if (($sorted.Count % 2) -eq 1) {
        return $sorted[$mid]
    }
    return [int][math]::Round(($sorted[$mid] + $sorted[$mid + 1]) / 2)
}

function Measure-ShellOnce([string]$Path) {
    $stdoutPath = Join-Path $env:TEMP 'rust-shell-ci-stdout.txt'
    $stderrPath = Join-Path $env:TEMP 'rust-shell-ci-stderr.txt'
    Remove-Item -LiteralPath $stdoutPath, $stderrPath -ErrorAction SilentlyContinue
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $Path -ArgumentList '--dev' -PassThru -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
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
    $elapsedMs = [int]$clock.ElapsedMilliseconds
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
        $proc.WaitForExit(5000) | Out-Null
    }
    if (-not $visible) { throw 'taskbar window did not appear' }
    return [pscustomobject]@{
        ColdStartMs = $elapsedMs
        WorkingSet = $workingSet
        PrivateBytes = $private
    }
}

$size = (Get-Item -LiteralPath $Exe).Length
$cold = New-Object System.Collections.Generic.List[int]
$working = New-Object System.Collections.Generic.List[long]
$private = New-Object System.Collections.Generic.List[long]

for ($run = 1; $run -le $Runs; $run++) {
    $sample = Measure-ShellOnce $Exe
    $cold.Add($sample.ColdStartMs)
    $working.Add($sample.WorkingSet)
    $private.Add($sample.PrivateBytes)
    Write-Host ("label={0} run={1} cold_start_ms={2} working_set_bytes={3} private_bytes={4}" -f $Label, $run, $sample.ColdStartMs, $sample.WorkingSet, $sample.PrivateBytes)
    Start-Sleep -Milliseconds 400
}

$coldMedian = Get-Median $cold.ToArray()
$coldMin = ($cold | Measure-Object -Minimum).Minimum
$coldMax = ($cold | Measure-Object -Maximum).Maximum
$coldSpread = $coldMax - $coldMin
$workingMedian = Get-Median ($working | ForEach-Object { [int]$_ })
$privateMedian = Get-Median ($private | ForEach-Object { [int]$_ })

Write-Host "label=$Label"
Write-Host "binary_bytes=$size"
Write-Host "cold_start_ms=$coldMedian"
Write-Host "cold_start_median_ms=$coldMedian"
Write-Host "cold_start_min_ms=$coldMin"
Write-Host "cold_start_max_ms=$coldMax"
Write-Host "cold_start_spread_ms=$coldSpread"
Write-Host "working_set_bytes=$workingMedian"
Write-Host "private_bytes=$privateMedian"
Write-Host "visible=True"

if ($coldMedian -gt 1500) { throw "cold start median $coldMedian ms exceeds 1500 ms" }
if ($privateMedian -gt 30MB) { throw "private working set $privateMedian exceeds 30 MB" }
