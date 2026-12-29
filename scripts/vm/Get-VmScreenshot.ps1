param(
    [string]$VmName = 'RustShellTest',
    [Parameter(Mandatory = $true)]
    [string]$OutPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\Assert-RustShellTestTarget.ps1"

$vm = Assert-RustShellTestTarget -VmName $VmName

$vmMs = Get-CimInstance -Namespace root\virtualization\v2 -ClassName Msvm_ComputerSystem |
    Where-Object { $_.ElementName -eq $vm.Name }
if (-not $vmMs) {
    throw "Msvm_ComputerSystem for $VmName was not found."
}

$svc = Get-CimInstance -Namespace root\virtualization\v2 -ClassName Msvm_VirtualSystemManagementService
$setting = Get-CimAssociatedInstance -InputObject $vmMs -ResultClassName Msvm_VirtualSystemSettingData |
    Where-Object { $_.VirtualSystemType -eq 'Microsoft:Hyper-V:System:Realized' }

$width = 1024
$height = 768
$result = Invoke-CimMethod -InputObject $svc -MethodName GetVirtualSystemThumbnailImage -Arguments @{
    TargetSystem = $vmMs
    WidthPixels  = [uint16]$width
    HeightPixels = [uint16]$height
}

if ($result.ReturnValue -ne 0 -or -not $result.ImageData) {
    throw "GetVirtualSystemThumbnailImage failed with $($result.ReturnValue)."
}

Add-Type -AssemblyName System.Drawing
$bitmap = New-Object System.Drawing.Bitmap $width, $height, ([System.Drawing.Imaging.PixelFormat]::Format16bppRgb565)
$rect = New-Object System.Drawing.Rectangle 0, 0, $width, $height
$bits = $bitmap.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::WriteOnly, $bitmap.PixelFormat)
[Runtime.InteropServices.Marshal]::Copy($result.ImageData, 0, $bits.Scan0, $result.ImageData.Length)
$bitmap.UnlockBits($bits)
$dir = Split-Path -Parent $OutPath
if ($dir) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
$bitmap.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
Write-Host "Wrote VM screenshot to $OutPath"
