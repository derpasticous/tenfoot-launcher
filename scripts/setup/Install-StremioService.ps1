# Installs Stremio Service, which the Stremio web app needs to play films.
# Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-StremioService.ps1 [-DryRun] [-Source Auto|Official|Winget] [-Force]
#
# Source: Stremio's own GitHub releases (github.com/Stremio/stremio-service, the
# project stremio.com links to), file stremio-service-windows.zip, a portable zip.
# The winget package Stremio.StremioService installs the very same zip.
#
# Signature: stremio-service.exe and stremio-runtime.exe are NOT Authenticode-signed
# (checked 6 Dec 2026, v0.1.22); only the bundled ffmpeg.exe/ffprobe.exe are, by
# "Smart Code OOD" (Stremio's publisher). So the checks are: the zip's SHA-256 must
# equal the digest GitHub publishes for the release file, and the bundled ffmpeg.exe
# must carry a valid "Smart Code OOD" signature. The output says this plainly.
# Installed to %LOCALAPPDATA%\Programs\StremioService (per user, no admin).
# Starting it at sign-in is the daemon's job, not this script's.
param(
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official', 'Winget')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$repo = 'Stremio/stremio-service'
$publisher = 'Smart Code OOD'
$target = Join-Path $env:LOCALAPPDATA 'Programs\StremioService'

Invoke-ComponentSetup -Component 'stremioService' -Name 'Stremio Service' `
    -Detect { Find-StremioService } `
    -WingetId 'Stremio.StremioService' -WingetUserScope `
    -Plan @("Find: latest release of github.com/$repo, file stremio-service-windows.zip", 'Check: SHA-256 against the digest GitHub publishes (stremio-service.exe has no Authenticode signature)', "Check: bundled ffmpeg.exe signed by '$publisher'", "Install: unzip to $target") `
    -HowToFixByHand 'On another computer, download Stremio Service from https://www.stremio.com/downloads and copy it here by USB stick.' `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
        param($dir)
        $asset = Get-GitHubAsset $repo '^stremio-service-windows\.zip$'
        Assert-FreeSpace $env:LOCALAPPDATA ($asset.SizeMB * 3 + 100)
        $zip = Join-Path $dir $asset.Name
        Write-Stage downloading ("{0} {1} ({2} MB)" -f $asset.Name, $asset.Tag, $asset.SizeMB)
        Save-Download $asset.Url $zip $GitHubDomains
        Write-Stage checking 'NO AUTHENTICODE SIGNATURE on stremio-service.exe: checking the SHA-256 GitHub published, and the signed ffmpeg.exe inside.'
        Assert-Sha256 $zip $asset.Digest
        $peek = Join-Path $dir 'peek'
        Expand-Archive -Path $zip -DestinationPath $peek -Force
        $ffmpeg = Get-ChildItem -Path $peek -Recurse -Filter 'ffmpeg.exe' | Select-Object -First 1
        if (-not $ffmpeg) { throw 'Refused: the archive does not look like Stremio Service (no ffmpeg.exe).' }
        Assert-Publisher $ffmpeg.FullName $publisher
        Write-Stage installing $target
        Get-Process -Name 'stremio-service', 'stremio-runtime' -ErrorAction SilentlyContinue | Stop-Process -Force
        Install-ZipToFolder $zip $target
    }
exit (Get-SetupExitCode)
