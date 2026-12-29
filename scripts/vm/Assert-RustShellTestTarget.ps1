# Refuse any Hyper-V target other than VM RustShellTest.
# Dot-source this file. Never point these scripts at the physical PC shell.

Set-StrictMode -Version Latest

$script:RustShellTestVmName = 'RustShellTest'
$script:PhysicalPcName = 'HOST-PC'
$script:ShellTestAccount = 'shelltest'
$script:CredentialPath = '%USERPROFILE%\HyperV\RustShellTest\shelltest.cred.xml'
$script:CheckpointName = 'clean-baseline'
$script:GuestInstallDir = 'C:\Program Files\rust-shell'

function Assert-RustShellTestTarget {
    param(
        [Parameter(Mandatory = $true)]
        [string]$VmName
    )

    if ($VmName -ne $script:RustShellTestVmName) {
        throw "Refusing to run. Target VM must be '$($script:RustShellTestVmName)', got '$VmName'."
    }

    if ($env:COMPUTERNAME -eq $script:PhysicalPcName) {
        # Host automation on HOST-PC is allowed. Replacing the HOST-PC shell is not.
        Write-Verbose "Running on host $($script:PhysicalPcName). Guest checks stay inside VM $($script:RustShellTestVmName)."
    }

    $vm = Get-VM -Name $script:RustShellTestVmName -ErrorAction Stop
    if ($vm.Name -ne $script:RustShellTestVmName) {
        throw "Refusing to run. Get-VM returned '$($vm.Name)'."
    }
    return $vm
}

function Get-ShellTestCredential {
    if (Test-Path -LiteralPath $script:CredentialPath) {
        $cred = Import-Clixml -LiteralPath $script:CredentialPath
        if ($null -eq $cred -or $cred -isnot [pscredential]) {
            throw "Import-Clixml did not return a credential. The password is not printed."
        }
        return $cred
    }

    Write-Host "Credential file is absent. Get-Credential will prompt. The password is not stored in plain text."
    return Get-Credential -UserName $script:ShellTestAccount -Message "RustShellTest guest account shelltest"
}

function Assert-GuestIsNotPhysicalPc {
    param(
        [Parameter(Mandatory = $true)]
        [string]$GuestComputerName
    )
    if ($GuestComputerName -eq $script:PhysicalPcName) {
        throw "Refusing to change the shell on physical PC $($script:PhysicalPcName)."
    }
}
