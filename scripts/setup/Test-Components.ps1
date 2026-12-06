# The wizard's system check (step 2): what is installed, as one JSON array the
# daemon passes on as the systemCheck answer (launcher/ui/src/setup/protocol.ts,
# ComponentStatus). Reads only; installs and starts nothing.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Test-Components.ps1 [-Pretty]
#
# Also prints a MISSING: line per missing component to stderr for people running it
# by hand (the JSON on stdout stays clean for the daemon).
param([switch]$Pretty)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

function New-Status([string]$Id, $Found, [string]$Detail, [string[]]$Installers, [int]$DownloadMb = 0) {
    $o = [ordered]@{ id = $Id; present = [bool]$Found; installers = @($Installers) }
    if ($Detail) { $o.detail = $Detail }
    if ($Found -and ($Found -is [string]) -and (Test-Path $Found -ErrorAction SilentlyContinue)) { $o.path = $Found }
    if ($DownloadMb -gt 0) { $o.downloadMb = $DownloadMb }
    return New-Object psobject -Property $o
}

$items = @()

$wv2 = Get-WebView2Version
$detail = ''
if ($wv2) { $detail = "WebView2 $wv2" }
$items += New-Status 'webview2' $wv2 $detail @('webview2')

$browser = $null
$browserName = ''
foreach ($name in 'Edge', 'Brave', 'Chrome') {
    $exe = Find-BrowserExe $name
    if ($exe) { $browser = $exe; $browserName = $name; break }
}
$items += New-Status 'browser' $browser $browserName @('brave', 'chrome')

$items += New-Status 'stremioService' (Find-StremioService) '' @('stremioService')
$items += New-Status 'mpv' (Find-Mpv) '' @('mpv')
# Size of VacuumTube-Setup.exe v2.1.1; the installer script reads the real size.
$items += New-Status 'vacuumTube' (Find-VacuumTube) '' @('vacuumTube') 241
# Size of BackWhenTV-Setup-1.1.0.exe.
$items += New-Status 'backWhenTv' (Find-BackWhenTV) '' @('backWhenTv') 74

$gpu = Get-GraphicsStatus
$items += New-Status 'graphicsDriver' $gpu.Present $gpu.Name @()

foreach ($i in $items) {
    if (-not $i.present) { [Console]::Error.WriteLine(("MISSING: {0}  How to fix: run the matching Install-*.ps1 in this folder, or the setup wizard's step 2." -f $i.id)) }
}
if ($Pretty) { ConvertTo-Json -InputObject $items -Depth 4 } else { ConvertTo-Json -InputObject $items -Depth 4 -Compress }
