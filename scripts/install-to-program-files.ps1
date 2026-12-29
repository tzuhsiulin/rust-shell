# Copy a release build into Program Files. This script never changes Winlogon Shell.
# Runtime shell tests belong only in VM RustShellTest.

param(
    [string]$BuildDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($env:COMPUTERNAME -eq 'HOST-PC') {
    Write-Host "This installer copies files only. It will not replace the shell on HOST-PC."
}

if ([string]::IsNullOrWhiteSpace($BuildDir)) {
    $BuildDir = Join-Path $PSScriptRoot '..\target\release'
}

$shell = Join-Path $BuildDir 'rust-shell.exe'
$guard = Join-Path $BuildDir 'rust-shell-guard.exe'
foreach ($path in @($shell, $guard)) {
    if (-not (Test-Path -LiteralPath $path)) {
        throw "missing $path"
    }
}

$dest = Join-Path ${env:ProgramFiles} 'rust-shell'
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Copy-Item -LiteralPath $shell -Destination (Join-Path $dest 'rust-shell.exe') -Force
Copy-Item -LiteralPath $guard -Destination (Join-Path $dest 'rust-shell-guard.exe') -Force
Write-Host "Installed binaries to $dest"
Write-Host "Do not set Winlogon Shell on the physical PC. Use scripts/vm inside RustShellTest."
if ($env:COMPUTERNAME -eq 'HOST-PC') {
    Write-Host "HOST-PC stays on Explorer. This script only copied files."
}
