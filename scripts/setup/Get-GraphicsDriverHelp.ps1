# The PC's graphics driver: check only, then instructions for its own maker
# (AMD, NVIDIA or Intel, from the hardware ID; otherwise Windows Update only). Run by launcherd for the setup wizard ("Show me how"), or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Get-GraphicsDriverHelp.ps1 [-Open] [-DryRun]
#
# Why no installer: graphics drivers come as interactive packages that need admin
# rights, many older chips have no supported silent install, and a broken display
# driver on a TV with no keyboard is hard to recover from. Windows Update offers a
# signed driver for most chips as an optional update, which is the safe route. So
# this script only reports and explains; -Open opens the Windows Update
# optional-updates page (and the maker's support page in the default browser).
param([switch]$Open, [switch]$DryRun)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force
Initialize-Setup

Write-Output 'Tenfoot setup: graphics driver'
$gpu = Get-GraphicsStatus
if ($gpu.Present) {
    Write-Info ("Display adapter: {0}, driver {1}" -f $gpu.Name, $gpu.Driver)
    Write-Stage done
    Write-Result 'graphicsDriver' $true ("{0} has a driver." -f $gpu.Name) '' ([bool]$DryRun)
    exit $ExitReady
}

$support = @{
    'AMD' = 'https://www.amd.com/en/support'
    'NVIDIA' = 'https://www.nvidia.com/en-us/drivers/'
    'Intel' = 'https://www.intel.com/content/www/us/en/support/detect.html'
}[$gpu.Vendor]
$maker = if ($gpu.Vendor) { "the $($gpu.Vendor) display driver" } else { 'the display driver' }
$how = "Open Settings > Windows Update > Advanced options > Optional updates > Driver updates, tick $maker and install it, then restart."
if ($support) {
    $how += " If none is offered, get the driver for this PC's $($gpu.Vendor) graphics from $support on another computer and install it with a keyboard and mouse."
} else {
    $how += ' If none is offered, get the graphics driver from the website of the company that made this PC.'
}
Write-Info ("Display adapter: {0}. Windows is using its basic driver, so video may stutter." -f $gpu.Name)
Write-Missing 'a graphics driver' $how
$pages = @('ms-settings:windowsupdate-optionalupdates') + @($support | Where-Object { $_ })
if ($Open -and -not $DryRun) {
    $pages | ForEach-Object { Start-Process $_ }
    Write-Info 'Opened Windows Update and the maker''s support page.'
} elseif ($Open) {
    Write-Info ("Dry run: would open {0}." -f ($pages -join ' and '))
}
Write-Result 'graphicsDriver' $false 'The graphics driver is missing. Tenfoot cannot install it by itself; see How to fix.' '' ([bool]$DryRun)
exit $ExitFailed
