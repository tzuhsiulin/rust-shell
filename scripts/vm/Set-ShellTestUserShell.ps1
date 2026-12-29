param(
    [string]$VmName = 'RustShellTest'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

Assert-RustShellTestTarget -VmName $VmName | Out-Null
$cred = Get-ShellTestCredential

Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
    param($Account, $GuardPath, $PhysicalPc)
    $guest = $env:COMPUTERNAME
    if ($guest -eq $PhysicalPc) {
        throw "Refusing to set Winlogon Shell on physical PC $PhysicalPc."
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
} -ArgumentList $script:ShellTestAccount, (Join-Path $script:GuestInstallDir 'rust-shell-guard.exe'), $script:PhysicalPcName

Write-Host "Set per-user shell for shelltest on VM $VmName."
