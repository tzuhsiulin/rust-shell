param(
    [string]$VmName = 'RustShellTest',
    [string]$BuildDir = '',
    [switch]$SkipRestore
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

Assert-RustShellTestTarget -VmName $VmName | Out-Null

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$repoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$reportDir = Join-Path $repoRoot "test-results\$stamp"
New-Item -ItemType Directory -Force -Path $reportDir | Out-Null
$report = Join-Path $reportDir 'report.txt'

function Write-Report([string]$Line) {
    Add-Content -LiteralPath $report -Value $Line
    Write-Host $Line
}

Write-Report "VM=$VmName"
Write-Report "Account=$($script:ShellTestAccount)"
Write-Report "Physical PC shell is never changed."

try {
    & "$PSScriptRoot\Copy-BuildToGuest.ps1" -VmName $VmName -BuildDir $BuildDir
    & "$PSScriptRoot\Set-ShellTestUserShell.ps1" -VmName $VmName

    Restart-VM -Name $VmName -Force
    $deadline = (Get-Date).AddMinutes(8)
    do {
        Start-Sleep -Seconds 5
        $vm = Get-VM -Name $VmName
    } while ($vm.State -ne 'Running' -and (Get-Date) -lt $deadline)

    $cred = Get-ShellTestCredential
    $readyDeadline = (Get-Date).AddMinutes(6)
    $guest = $null
    do {
        try {
            $guest = Invoke-Command -VMName $VmName -Credential $cred -ScriptBlock {
                param($ExpectedGuestName)
                if ([string]::IsNullOrWhiteSpace($env:COMPUTERNAME)) {
                    throw "Guest computer name is unverified."
                }
                if ($env:COMPUTERNAME -ne $ExpectedGuestName) {
                    throw "Guest computer name must be $ExpectedGuestName, got $($env:COMPUTERNAME)"
                }
                $shell = Get-Process -Name 'rust-shell' -ErrorAction SilentlyContinue
                $guard = Get-Process -Name 'rust-shell-guard' -ErrorAction SilentlyContinue
                $explorer = Get-Process -Name 'explorer' -ErrorAction SilentlyContinue
                $mutex = $false
                try {
                    $handle = [System.Threading.Mutex]::OpenExisting('Local\rust-shell-single')
                    $mutex = $true
                    $handle.Dispose()
                } catch {
                    $mutex = $false
                }
                $log = Join-Path $env:LOCALAPPDATA 'rust-shell\logs\guard.log'
                $events = Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1001 } -MaxEvents 20 -ErrorAction SilentlyContinue
                [pscustomobject]@{
                    ComputerName   = $env:COMPUTERNAME
                    RustShell      = [bool]$shell
                    Guard          = [bool]$guard
                    Explorer       = [bool]$explorer
                    MutexHeld      = $mutex
                    GuardLogExists = Test-Path -LiteralPath $log
                    GuardLog       = if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Raw } else { '' }
                    CrashEvents    = @($events | ForEach-Object { "$($_.Id) $($_.TimeCreated) $($_.ProviderName)" })
                    SearchService  = (Get-Service -Name WSearch -ErrorAction SilentlyContinue).Status
                }
            } -ArgumentList $script:RustShellTestVmName
        } catch {
            $message = [string]$_.Exception.Message
            if ($message -match 'Guest computer name|unverified|protected physical PC|Refusing to') {
                throw
            }
            $guest = $null
            Start-Sleep -Seconds 5
        }
    } while ($null -eq $guest -and (Get-Date) -lt $readyDeadline)

    if ($null -eq $guest) {
        throw "PowerShell Direct did not become ready."
    }

    Assert-GuestSafeToReplaceShell -GuestComputerName $guest.ComputerName
    Write-Report "guest=$($guest.ComputerName)"
    Write-Report "rust-shell=$($guest.RustShell)"
    Write-Report "rust-shell-guard=$($guest.Guard)"
    Write-Report "explorer=$($guest.Explorer)"
    Write-Report "mutex=$($guest.MutexHeld)"
    Write-Report "guard-log=$($guest.GuardLogExists)"
    Write-Report "WSearch=$($guest.SearchService)"
    Write-Report "events=$($guest.CrashEvents -join '; ')"
    Set-Content -LiteralPath (Join-Path $reportDir 'guard.log') -Value $guest.GuardLog

    $shot = Join-Path $reportDir 'console.png'
    & "$PSScriptRoot\Get-VmScreenshot.ps1" -VmName $VmName -OutPath $shot

    $pass = $guest.RustShell -and $guest.Guard -and -not $guest.Explorer -and $guest.GuardLogExists
    if ($guest.CrashEvents.Count -gt 0) {
        Write-Report "WARN Event 1000/1001 present"
    }
    if ($guest.SearchService -eq 'Stopped') {
        Write-Report "FAIL Windows Search is stopped"
        $pass = $false
    }
    Write-Report "IME Zhuyin and Microsoft Pinyin candidate windows need a manual VM pass. See docs/winrust-lessons.md #1120."
    Write-Report "RESULT=$(if ($pass) { 'PASS' } else { 'FAIL' })"
    if (-not $pass) { exit 1 }
}
finally {
    if (-not $SkipRestore) {
        Restore-VMCheckpoint -VMName $VmName -Name $script:CheckpointName -Confirm:$false
        Write-Report "Restored checkpoint $($script:CheckpointName)"
    }
}
