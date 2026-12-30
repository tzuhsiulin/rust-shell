param(
    [string]$VmName = 'RustShellTest'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

Assert-RustShellTestTarget -VmName $VmName | Out-Null
$cred = Get-ShellTestCredential

$guestName = Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
    $env:COMPUTERNAME
}
Assert-GuestSafeToReplaceShell -GuestComputerName $guestName

Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
    param($Account, $GuardPath, $ExpectedGuestName)
    $guest = $env:COMPUTERNAME
    if ([string]::IsNullOrWhiteSpace($guest)) {
        throw "Refusing to set Winlogon Shell. Guest computer name is unverified."
    }
    if ($guest -ne $ExpectedGuestName) {
        throw "Refusing to set Winlogon Shell. Guest computer name must be '$ExpectedGuestName', got '$guest'."
    }
    if ($Account -ne 'shelltest') {
        throw "Refusing to set the shell for any account other than shelltest."
    }

    $sid = (New-Object System.Security.Principal.NTAccount($Account)).Translate([System.Security.Principal.SecurityIdentifier]).Value
    $winlogon = "Registry::HKEY_USERS\$sid\Software\Microsoft\Windows NT\CurrentVersion\Winlogon"
    if (-not (Test-Path $winlogon)) {
        throw "shelltest hive is not loaded. Sign in once as shelltest, then rerun."
    }
    New-ItemProperty -Path $winlogon -Name Shell -Value $GuardPath -PropertyType String -Force | Out-Null
} -ArgumentList $script:ShellTestAccount, (Join-Path $script:GuestInstallDir 'rust-shell-guard.exe'), $script:RustShellTestVmName

Write-Host "Set per-user shell for shelltest on VM $VmName."
