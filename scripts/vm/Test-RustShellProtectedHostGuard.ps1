# Host-side checks for the fail-closed VM guard. Does not call Hyper-V.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

$failures = New-Object 'System.Collections.Generic.List[string]'

function Assert-Throws {
    param(
        [Parameter(Mandatory = $true)]
        [scriptblock]$Script,
        [Parameter(Mandatory = $true)]
        [string]$Name
    )
    try {
        & $Script
        $failures.Add("$Name did not throw")
    }
    catch {
        Write-Host "PASS throw: $Name"
    }
}

function Assert-DoesNotThrow {
    param(
        [Parameter(Mandatory = $true)]
        [scriptblock]$Script,
        [Parameter(Mandatory = $true)]
        [string]$Name
    )
    try {
        & $Script
        Write-Host "PASS allow: $Name"
    }
    catch {
        $failures.Add("$Name threw: $($_.Exception.Message)")
    }
}

$localFile = Get-RustShellProtectedHostsFilePath
$hadLocalFile = Test-Path -LiteralPath $localFile
$backup = $null
if ($hadLocalFile) {
    $backup = Get-Content -LiteralPath $localFile -Raw
    Remove-Item -LiteralPath $localFile -Force
}

$previousEnv = $env:RUSTSHELL_PROTECTED_HOSTS
try {
    Remove-Item Env:RUSTSHELL_PROTECTED_HOSTS -ErrorAction SilentlyContinue

    if (Test-RustShellProtectedHostsConfigured) {
        $failures.Add('protected hosts should be unset at start of this test')
    }

    Assert-Throws -Name 'empty guest name' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName '' }
    Assert-Throws -Name 'unverified other guest' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'SOME-OTHER-PC' }
    Assert-DoesNotThrow -Name 'verified guest with no protected list' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'RustShellTest' }

    $env:RUSTSHELL_PROTECTED_HOSTS = 'LAB-HOST,OTHER-HOST'
    if (-not (Test-RustShellProtectedHostName -ComputerName 'LAB-HOST')) {
        $failures.Add('env var host LAB-HOST was not loaded')
    }
    Assert-Throws -Name 'protected env host' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'LAB-HOST' }
    Assert-DoesNotThrow -Name 'verified guest with env hosts' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'RustShellTest' }

    Remove-Item Env:RUSTSHELL_PROTECTED_HOSTS -ErrorAction SilentlyContinue
    Set-Content -LiteralPath $localFile -Value @('# comment', 'FILE-HOST')
    if (-not (Test-RustShellProtectedHostName -ComputerName 'FILE-HOST')) {
        $failures.Add('local file host FILE-HOST was not loaded')
    }
    Assert-Throws -Name 'protected file host' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'FILE-HOST' }
    Assert-DoesNotThrow -Name 'verified guest with file hosts' -Script { Assert-GuestSafeToReplaceShell -GuestComputerName 'RustShellTest' }

    if ($script:CredentialPath -notlike "*$($env:USERPROFILE)*") {
        $failures.Add("credential path did not expand USERPROFILE: $($script:CredentialPath)")
    }
    if ($script:CredentialPath -like '*%USERPROFILE%*') {
        $failures.Add('credential path still contains literal %USERPROFILE%')
    }
}
finally {
    if ($null -eq $previousEnv) {
        Remove-Item Env:RUSTSHELL_PROTECTED_HOSTS -ErrorAction SilentlyContinue
    }
    else {
        $env:RUSTSHELL_PROTECTED_HOSTS = $previousEnv
    }

    if (Test-Path -LiteralPath $localFile) {
        Remove-Item -LiteralPath $localFile -Force
    }
    if ($hadLocalFile) {
        Set-Content -LiteralPath $localFile -Value $backup
    }
}

if ($failures.Count -gt 0) {
    $failures | ForEach-Object { Write-Host "FAIL $_" }
    exit 1
}

Write-Host 'All protected-host guard checks passed.'
