# Run the explorer vs rust-shell comparison inside VM RustShellTest.
# Never targets the physical PC. Does not replace the shell by itself.

param(
    [string]$VmName = 'RustShellTest',
    [string]$BuildDir = '',
    [int]$Runs = 10,
    [int]$IdleSeconds = 60
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

Assert-RustShellTestTarget -VmName $VmName | Out-Null

$repoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if ([string]::IsNullOrWhiteSpace($BuildDir)) {
    $BuildDir = Join-Path $repoRoot 'target\release'
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$reportDir = Join-Path $repoRoot "test-results\compare-$stamp"
New-Item -ItemType Directory -Force -Path $reportDir | Out-Null

& "$PSScriptRoot\Copy-BuildToGuest.ps1" -VmName $VmName -BuildDir $BuildDir

$cred = Get-ShellTestCredential
$hostScript = Join-Path (Split-Path $PSScriptRoot -Parent) 'ci-windows-explorer-compare.ps1'
if (-not (Test-Path -LiteralPath $hostScript)) {
    throw "missing $hostScript"
}

$session = New-PSSession -VMName $VmName -Credential $cred
try {
    Invoke-Command -Session $session -ScriptBlock {
        New-Item -ItemType Directory -Force -Path 'C:\Program Files\rust-shell' | Out-Null
    }
    Copy-Item -ToSession $session -Path $hostScript -Destination 'C:\Program Files\rust-shell\ci-windows-explorer-compare.ps1' -Force
}
finally {
    Remove-PSSession $session
}

$guestOut = Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
    param($Runs, $IdleSeconds)
    if ($env:COMPUTERNAME -ne 'RustShellTest') {
        throw "Guest computer name must be RustShellTest, got $($env:COMPUTERNAME)"
    }
    $exe = 'C:\Program Files\rust-shell\rust-shell.exe'
    $script = 'C:\Program Files\rust-shell\ci-windows-explorer-compare.ps1'
    $outDir = Join-Path $env:TEMP 'explorer-compare'
    if (-not (Test-Path -LiteralPath $exe)) { throw "missing $exe" }
    if (-not (Test-Path -LiteralPath $script)) { throw "missing $script" }
    powershell -File $script -RustShellExe $exe -Runs $Runs -IdleSeconds $IdleSeconds -OutDir $outDir
    [pscustomobject]@{
        ComputerName = $env:COMPUTERNAME
        Json = if (Test-Path (Join-Path $outDir 'compare.json')) { Get-Content (Join-Path $outDir 'compare.json') -Raw } else { '' }
        Markdown = if (Test-Path (Join-Path $outDir 'compare.md')) { Get-Content (Join-Path $outDir 'compare.md') -Raw } else { '' }
    }
} -ArgumentList $Runs, $IdleSeconds

Assert-GuestIsNotPhysicalPc -GuestComputerName $guestOut.ComputerName
Set-Content -LiteralPath (Join-Path $reportDir 'compare.json') -Value $guestOut.Json
Set-Content -LiteralPath (Join-Path $reportDir 'compare.md') -Value $guestOut.Markdown
Write-Host "wrote $reportDir"
if ([string]::IsNullOrWhiteSpace($guestOut.Markdown)) {
    throw 'guest comparison produced no markdown'
}
Write-Host $guestOut.Markdown
