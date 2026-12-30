function Get-EnableTransparencyValue {
    $path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    if (-not (Test-Path -LiteralPath $path)) {
        return 'missing'
    }
    $value = Get-ItemProperty -Path $path -Name 'EnableTransparency' -ErrorAction SilentlyContinue
    if ($null -eq $value) {
        return 'missing'
    }
    return [string]$value.EnableTransparency
}

function Set-BackdropProofScene {
    $before = Get-EnableTransparencyValue
    Write-Host "enable_transparency_before=$before"
    New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Force | Out-Null
    Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'EnableTransparency' -Value 1 -Type DWord
    Write-Host "enable_transparency_after=$(Get-EnableTransparencyValue)"

    Add-Type -AssemblyName System.Drawing
    $wallpaper = Join-Path $env:TEMP 'rust-shell-backdrop-proof.bmp'
    $bmp = New-Object System.Drawing.Bitmap 1920, 1080
    $graphics = [System.Drawing.Graphics]::FromImage($bmp)
    $graphics.Clear([System.Drawing.Color]::FromArgb(255, 0, 92, 255))
    $graphics.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 255, 0, 128))), 0, 0, 640, 1080)
    $graphics.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 255, 214, 0))), 640, 0, 640, 1080)
    $graphics.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 0, 200, 83))), 1280, 0, 640, 1080)
    $graphics.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 255, 255, 255))), 240, 180, 1440, 720)
    $graphics.Dispose()
    $bmp.Save($wallpaper, [System.Drawing.Imaging.ImageFormat]::Bmp)
    $bmp.Dispose()

    if (-not ('BackdropProofNative' -as [type])) {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class BackdropProofNative {
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, string pvParam, uint fWinIni);
}
"@
    }
    $set = [BackdropProofNative]::SystemParametersInfo(20, 0, $wallpaper, 3)
    Write-Host "wallpaper_set=$set path=$wallpaper"
}

function Write-ShellBackdropLog([string]$StdoutPath, [string]$StderrPath) {
    foreach ($path in @($StdoutPath, $StderrPath)) {
        if (Test-Path -LiteralPath $path) {
            Get-Content -LiteralPath $path | ForEach-Object { Write-Host $_ }
        }
    }
}
