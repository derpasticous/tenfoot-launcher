# Graphics driver for the Wyse 5020's AMD Radeon HD 8330E: check only, then
# instructions. Run by launcherd for the setup wizard ("Show me how"), or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Get-GraphicsDriverHelp.ps1 [-Open] [-DryRun]
#
# Why no installer: AMD's driver for this GPU generation (GCN 2 "Kabini", legacy
# support) comes as an interactive AMD Software package that needs admin rights and
# has no documented, supported silent install for this chip on Windows 10; a broken
# display driver on a TV with no keyboard is hard to recover from. Windows Update
# offers a WHQL-signed AMD driver for this chip as an optional update, which is the
# safe route. So this script only reports and explains; -Open opens the Windows
# Update optional-updates page (and AMD's support page in the default browser).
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

$how = 'Open Settings > Windows Update > Advanced options > Optional updates > Driver updates, tick the AMD display driver and install it, then restart. If none is offered, get the Windows 10 driver for the AMD Radeon HD 8330E from https://www.amd.com/en/support on another computer and install it with a keyboard and mouse.'
Write-Info ("Display adapter: {0}. Windows is using its basic driver, so video may stutter." -f $gpu.Name)
Write-Missing 'AMD graphics driver' $how
if ($Open -and -not $DryRun) {
    Start-Process 'ms-settings:windowsupdate-optionalupdates'
    Start-Process 'https://www.amd.com/en/support'
    Write-Info 'Opened Windows Update and AMD support.'
} elseif ($Open) {
    Write-Info 'Dry run: would open ms-settings:windowsupdate-optionalupdates and https://www.amd.com/en/support.'
}
Write-Result 'graphicsDriver' $false 'The graphics driver is missing. Tenfoot cannot install it by itself; see How to fix.' '' ([bool]$DryRun)
exit $ExitFailed
