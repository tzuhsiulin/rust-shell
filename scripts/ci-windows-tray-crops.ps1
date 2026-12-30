# Crop the system tray from rest taskbar shots and write 4x nearest-neighbor zooms.
# Does not replace the shell.

param(
    [string]$ProofDir = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($ProofDir)) {
    $ProofDir = Join-Path $env:RUNNER_TEMP 'taskbar-desktop-shots'
}

Add-Type -AssemblyName System.Drawing

function Scale-Px([int]$Px, [int]$Dpi) {
    if ($Dpi -eq 0) { $Dpi = 96 }
    return [int](($Px * $Dpi + 48) / 96)
}

function Get-TrayCropBox([System.Drawing.Bitmap]$Bmp, [int]$Dpi) {
    $width = $Bmp.Width
    $height = $Bmp.Height
    $show = Scale-Px 8 $Dpi
    $clockPad = Scale-Px 12 $Dpi
    $clockWidth = Scale-Px 96 $Dpi
    $clockLeft = $width - $show - $clockPad - $clockWidth
    $icon = Scale-Px 16 $Dpi
    $pad = Scale-Px 8 $Dpi
    $gap = Scale-Px 8 $Dpi
    $pillW = $pad * 2 + 3 * $icon + 2 * $gap
    $pillLeft = $clockLeft - (Scale-Px 8 $Dpi) - $pillW
    $overflow = Scale-Px 24 $Dpi
    $left = [Math]::Max(0, $pillLeft - (Scale-Px 4 $Dpi) - $overflow - 4)
    $right = [Math]::Min($width, $clockLeft + 8)
    return New-Object System.Drawing.Rectangle $left, 0, ($right - $left), $height
}

function Save-TrayCrop([string]$Path, [int]$Dpi, [string]$Theme, [switch]$AssertGaps) {
    $bmp = New-Object System.Drawing.Bitmap $Path
    try {
        $box = Get-TrayCropBox $bmp $Dpi
        $crop = $bmp.Clone($box, $bmp.PixelFormat)
        $zoomW = $crop.Width * 4
        $zoomH = $crop.Height * 4
        $zoom = New-Object System.Drawing.Bitmap $zoomW, $zoomH
        $graphics = [System.Drawing.Graphics]::FromImage($zoom)
        $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
        $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
        $graphics.DrawImage($crop, 0, 0, $zoomW, $zoomH)
        $graphics.Dispose()
        $out = $Path -replace '-taskbar\.png$', '-tray-4x.png'
        $zoom.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
        Write-Host ("tray_crop={0} size={1}x{2}" -f $out, $zoomW, $zoomH)
        if ($AssertGaps) {
            Assert-WifiGaps $bmp $Dpi $Theme $Path
            Assert-BatteryOutline $bmp $Dpi $Theme $Path
        }
        $zoom.Dispose()
        $crop.Dispose()
    }
    finally {
        $bmp.Dispose()
    }
}

function Test-Ink([System.Drawing.Color]$Pixel, [string]$Theme) {
    if ($Theme -eq 'dark') {
        return ($Pixel.R -ge 160 -and $Pixel.G -ge 160 -and $Pixel.B -ge 160)
    }
    return ($Pixel.R -le 90 -and $Pixel.G -le 90 -and $Pixel.B -le 90)
}

function Test-Blank([System.Drawing.Color]$Pixel, [string]$Theme) {
    if ($Theme -eq 'dark') {
        return ($Pixel.R -le 56 -and $Pixel.G -le 56 -and $Pixel.B -le 56)
    }
    return ($Pixel.R -ge 220 -and $Pixel.G -ge 220 -and $Pixel.B -ge 220)
}

function Assert-WifiGaps([System.Drawing.Bitmap]$Bmp, [int]$Dpi, [string]$Theme, [string]$Path) {
    $width = $Bmp.Width
    $show = Scale-Px 8 $Dpi
    $clockPad = Scale-Px 12 $Dpi
    $clockWidth = Scale-Px 96 $Dpi
    $clockLeft = $width - $show - $clockPad - $clockWidth
    $icon = Scale-Px 16 $Dpi
    $pad = Scale-Px 8 $Dpi
    $gap = Scale-Px 8 $Dpi
    $pillW = $pad * 2 + 3 * $icon + 2 * $gap
    $pillLeft = $clockLeft - (Scale-Px 8 $Dpi) - $pillW
    $button = Scale-Px 40 $Dpi
    $y = [int](($Bmp.Height - $button) / 2)
    $pillH = Scale-Px 32 $Dpi
    $pillTop = $y + [int](($button - $pillH) / 2)
    $iconTop = $pillTop + [int](($pillH - $icon) / 2)
    $iconLeft = $pillLeft + $pad
    $cx = $iconLeft + [int]($icon / 2)
    $bands = 0
    $inBand = $false
    $gapPx = 0
    $sawGap = $false
    $minGap = if ($Dpi -ge 144) { 1 } else { 1 }
    for ($row = $iconTop; $row -lt ($iconTop + $icon); $row++) {
        $ink = Test-Ink ($Bmp.GetPixel($cx, $row)) $Theme
        if ($ink) {
            if (-not $inBand) {
                if ($sawGap -and $gapPx -lt $minGap) {
                    throw "wifi gap under ${minGap}px in $Path"
                }
                $bands++
                $inBand = $true
                $gapPx = 0
            }
        } else {
            if ($inBand) {
                $inBand = $false
                $sawGap = $true
                $gapPx = 1
            } elseif ($sawGap) {
                $gapPx++
            }
        }
    }
    Write-Host ("wifi_bands={0} path={1}" -f $bands, $Path)
    if ($bands -lt 4) {
        throw "wifi glyph in $Path does not show a dot plus three arcs"
    }
    if ($gapPx -gt 0 -and $gapPx -lt $minGap) {
        throw "wifi gap under ${minGap}px in $Path"
    }
    $dotRow = $iconTop + $icon - 1
    while ($dotRow -ge $iconTop -and -not (Test-Ink ($Bmp.GetPixel($cx, $dotRow)) $Theme)) {
        $dotRow--
    }
    if ($dotRow -lt $iconTop) {
        throw "wifi dot missing in $Path"
    }
    $dotWidth = 0
    for ($x = $iconLeft; $x -lt ($iconLeft + $icon); $x++) {
        if (Test-Ink ($Bmp.GetPixel($x, $dotRow)) $Theme) { $dotWidth++ }
    }
    Write-Host ("wifi_dot_width={0} path={1}" -f $dotWidth, $Path)
    if ($dotWidth -lt 1 -or $dotWidth -gt [Math]::Max(5, [int]($icon / 3))) {
        throw "wifi dot in $Path is missing or merged into a baseline"
    }
}

function Assert-BatteryOutline([System.Drawing.Bitmap]$Bmp, [int]$Dpi, [string]$Theme, [string]$Path) {
    $width = $Bmp.Width
    $show = Scale-Px 8 $Dpi
    $clockPad = Scale-Px 12 $Dpi
    $clockWidth = Scale-Px 96 $Dpi
    $clockLeft = $width - $show - $clockPad - $clockWidth
    $icon = Scale-Px 16 $Dpi
    $pad = Scale-Px 8 $Dpi
    $gap = Scale-Px 8 $Dpi
    $pillW = $pad * 2 + 3 * $icon + 2 * $gap
    $pillLeft = $clockLeft - (Scale-Px 8 $Dpi) - $pillW
    $button = Scale-Px 40 $Dpi
    $y = [int](($Bmp.Height - $button) / 2)
    $pillH = Scale-Px 32 $Dpi
    $pillTop = $y + [int](($button - $pillH) / 2)
    $iconTop = $pillTop + [int](($pillH - $icon) / 2)
    $iconLeft = $pillLeft + $pad + 2 * ($icon + $gap)
    $cx = $iconLeft + [int]($icon / 2) - 1
    $bands = 0
    $gaps = 0
    $blankGaps = 0
    $inBand = $false
    $sawGap = $false
    $sawBlank = $false
    for ($row = $iconTop; $row -lt ($iconTop + $icon); $row++) {
        $pixel = $Bmp.GetPixel($cx, $row)
        $ink = Test-Ink $pixel $Theme
        if ($ink) {
            if (-not $inBand) {
                $bands++
                $inBand = $true
            }
            $sawBlank = $false
        } elseif ($inBand) {
            $inBand = $false
            $sawGap = $true
            $gaps++
            if (Test-Blank $pixel $Theme) {
                $sawBlank = $true
                $blankGaps++
            }
        } elseif ($sawGap -and -not $sawBlank -and (Test-Blank $pixel $Theme)) {
            $sawBlank = $true
            $blankGaps++
        }
    }
    Write-Host ("battery_bands={0} gaps={1} blank_gaps={2} path={3}" -f $bands, $gaps, $blankGaps, $Path)
    if ($bands -lt 2 -or -not $sawGap) {
        throw "battery glyph in $Path is a filled blob without an outline gap"
    }
    if ($blankGaps -lt 2) {
        throw "battery glyph in $Path lacks a 1px blank gap between outline and fill"
    }
}

Get-ChildItem -LiteralPath $ProofDir -Filter '*-taskbar.png' | ForEach-Object {
    $name = $_.Name
    if ($name -notmatch '^(before|after)-(light|dark)-(100|150)-taskbar\.png$') {
        return
    }
    $dpi = if ($Matches[3] -eq '150') { 144 } else { 96 }
    $assert = $Matches[1] -eq 'after'
    Save-TrayCrop $_.FullName $dpi $Matches[2] -AssertGaps:$assert
}
