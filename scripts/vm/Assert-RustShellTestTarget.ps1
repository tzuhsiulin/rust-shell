# Refuse any Hyper-V target other than VM RustShellTest.
# Dot-source this file. Never point these scripts at the physical PC shell.

Set-StrictMode -Version Latest

$script:RustShellTestVmName = 'RustShellTest'
$script:ShellTestAccount = 'shelltest'
$script:CheckpointName = 'clean-baseline'
$script:GuestInstallDir = 'C:\Program Files\rust-shell'
$script:ProtectedHostsFileName = 'local.protected-hosts.txt'

if ([string]::IsNullOrWhiteSpace($env:USERPROFILE)) {
    throw "USERPROFILE is not set. Cannot resolve the credential path."
}
$script:CredentialPath = Join-Path $env:USERPROFILE (Join-Path 'HyperV' (Join-Path 'RustShellTest' 'shelltest.cred.xml'))

function Get-RustShellProtectedHostsFilePath {
    return Join-Path $PSScriptRoot $script:ProtectedHostsFileName
}

function Add-RustShellProtectedHostName {
    param(
        [Parameter(Mandatory = $true)]
        [AllowEmptyCollection()]
        [System.Collections.Generic.List[string]]$Names,
        [Parameter(Mandatory = $true)]
        [hashtable]$Seen,
        [AllowNull()]
        [string]$Raw
    )

    if ($null -eq $Raw) {
        return
    }
    $name = $Raw.Trim()
    if ([string]::IsNullOrWhiteSpace($name)) {
        return
    }
    if ($name.StartsWith('#')) {
        return
    }
    $key = $name.ToUpperInvariant()
    if (-not $Seen.ContainsKey($key)) {
        $Seen[$key] = $true
        $Names.Add($name)
    }
}

function Get-RustShellProtectedHostNames {
    $names = New-Object 'System.Collections.Generic.List[string]'
    $seen = @{}

    if (-not [string]::IsNullOrWhiteSpace($env:RUSTSHELL_PROTECTED_HOSTS)) {
        foreach ($token in ($env:RUSTSHELL_PROTECTED_HOSTS -split '[,;\r\n]+')) {
            Add-RustShellProtectedHostName -Names $names -Seen $seen -Raw $token
        }
    }

    $localFile = Get-RustShellProtectedHostsFilePath
    if (Test-Path -LiteralPath $localFile) {
        foreach ($line in Get-Content -LiteralPath $localFile) {
            Add-RustShellProtectedHostName -Names $names -Seen $seen -Raw $line
        }
    }

    return @($names)
}

function Test-RustShellProtectedHostsConfigured {
    return (@(Get-RustShellProtectedHostNames).Count -gt 0)
}

function Test-RustShellProtectedHostName {
    param(
        [AllowNull()]
        [string]$ComputerName
    )

    if ([string]::IsNullOrWhiteSpace($ComputerName)) {
        return $false
    }
    foreach ($hostName in @(Get-RustShellProtectedHostNames)) {
        if ($ComputerName.Trim() -eq $hostName) {
            return $true
        }
    }
    return $false
}

function Assert-RustShellTestTarget {
    param(
        [Parameter(Mandatory = $true)]
        [string]$VmName
    )

    if ($VmName -ne $script:RustShellTestVmName) {
        throw "Refusing to run. Target VM must be '$($script:RustShellTestVmName)', got '$VmName'."
    }

    if (Test-RustShellProtectedHostName -ComputerName $env:COMPUTERNAME) {
        # Host automation on a protected physical PC is allowed. Replacing that PC's shell is not.
        Write-Verbose "Running on a protected host. Guest checks stay inside VM $($script:RustShellTestVmName)."
    }
    elseif (-not (Test-RustShellProtectedHostsConfigured)) {
        Write-Verbose "No protected host names are configured. Shell replacement still requires a verified Hyper-V guest named $($script:RustShellTestVmName)."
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

function Assert-GuestSafeToReplaceShell {
    param(
        [AllowNull()]
        [AllowEmptyString()]
        [string]$GuestComputerName
    )

    if ([string]::IsNullOrWhiteSpace($GuestComputerName)) {
        throw "Refusing to replace the shell. Guest computer name is unverified."
    }

    $guest = $GuestComputerName.Trim()
    if (Test-RustShellProtectedHostName -ComputerName $guest) {
        throw "Refusing to change the shell on a protected physical PC."
    }

    if ($guest -ne $script:RustShellTestVmName) {
        throw "Refusing to replace the shell. Guest computer name must be '$($script:RustShellTestVmName)', got '$guest'."
    }
}

function Assert-GuestIsNotPhysicalPc {
    param(
        [Parameter(Mandatory = $true)]
        [string]$GuestComputerName
    )
    Assert-GuestSafeToReplaceShell -GuestComputerName $GuestComputerName
}
