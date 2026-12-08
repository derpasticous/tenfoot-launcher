# Fetches NSIS (the installer compiler) into the repository's .tools\ folder
# (gitignored), checks it against a pinned SHA-256 and unpacks it. Nothing is
# installed system-wide and no admin rights are needed; installer\build.ps1
# finds it there. Windows PowerShell 5.1 compatible.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File installer\get-nsis.ps1
#
# NSIS 3.13, the portable zip from SourceForge (zlib licence). The SHA-1 the
# Scoop "extras" bucket publishes for this file (db14f8af...) was checked
# against the download on 7 December 2026; the SHA-256 below is that file's.
param([string]$Tools = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (-not $Tools) { $Tools = Join-Path $root '.tools' }

$version = '3.13'
$url = "https://downloads.sourceforge.net/project/nsis/NSIS%203/$version/nsis-$version.zip"
$sha256 = 'ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8'
$target = Join-Path $Tools "nsis-$version"
$makensis = Join-Path $target 'makensis.exe'

if (Test-Path $makensis) {
    Write-Output "NSIS $version is already in $target"
    exit 0
}

New-Item -ItemType Directory -Force -Path (Join-Path $Tools 'download') | Out-Null
$zip = Join-Path $Tools "download\nsis-$version.zip"
if (-not (Test-Path $zip)) {
    Write-Output "Downloading NSIS $version ..."
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
    } catch {
        Write-Output "MISSING: NSIS $version (the download failed: $($_.Exception.Message))  How to fix: check the internet connection and run installer\get-nsis.ps1 again, or put nsis-$version.zip in $Tools\download yourself."
        exit 1
    }
}

$hash = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLowerInvariant()
if ($hash -ne $sha256) {
    Remove-Item -Force $zip
    Write-Output "MISSING: a genuine NSIS $version zip (its SHA-256 was $hash, expected $sha256; the file was deleted)  How to fix: run installer\get-nsis.ps1 again; if it fails again, do not use that download."
    exit 1
}
Write-Output "SHA-256 checked: $hash"

Expand-Archive -Path $zip -DestinationPath $Tools -Force
if (-not (Test-Path $makensis)) {
    Write-Output "MISSING: $makensis after unpacking  How to fix: delete $target and run installer\get-nsis.ps1 again."
    exit 1
}
Write-Output "NSIS $version is ready: $makensis"
