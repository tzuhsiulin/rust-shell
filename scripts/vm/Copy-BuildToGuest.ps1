param(
    [string]$VmName = 'RustShellTest',
    [string]$BuildDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

Assert-RustShellTestTarget -VmName $VmName | Out-Null
$cred = Get-ShellTestCredential

if ([string]::IsNullOrWhiteSpace($BuildDir)) {
    $BuildDir = Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'target\release'
}

$guard = Join-Path $BuildDir 'rust-shell-guard.exe'
$shell = Join-Path $BuildDir 'rust-shell.exe'
if (-not (Test-Path -LiteralPath $guard) -or -not (Test-Path -LiteralPath $shell)) {
    throw "Build output is missing under $BuildDir. Run cargo build --release first."
}

Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
    param($InstallDir)
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
} -ArgumentList $script:GuestInstallDir

Copy-VMFile -Name $VmName -SourcePath $guard -DestinationPath (Join-Path $script:GuestInstallDir 'rust-shell-guard.exe') -FileSource Host -Force -ErrorAction SilentlyContinue

$session = New-PSSession -VMName $VmName -Credential $cred
try {
    Copy-Item -ToSession $session -Path $guard -Destination (Join-Path $script:GuestInstallDir 'rust-shell-guard.exe') -Force
    Copy-Item -ToSession $session -Path $shell -Destination (Join-Path $script:GuestInstallDir 'rust-shell.exe') -Force
}
finally {
    Remove-PSSession $session
}

Write-Host "Copied rust-shell binaries into $($script:GuestInstallDir) on VM $VmName."
