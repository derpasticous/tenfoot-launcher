# Installs mpv, which plays films and music from USB sticks (plan §4.11b).
# Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-Mpv.ps1 [-DryRun] [-Source Auto|Official|Winget] [-Force]
#
# Source choice: the mpv project's OWN GitHub releases (github.com/mpv-player/mpv),
# which have shipped official Windows builds since 2025, file
# mpv-v<version>-x86_64-pc-windows-msvc.zip. This is the same file the winget package
# mpv-player.mpv-CI.MSVC installs. It is preferred over the community builds that
# mpv.io used to recommend (shinchiro, zhongfly) because it comes from the project
# itself, is a .zip that Windows can unpack without 7-Zip, and is a baseline x86-64
# build (no AVX2, which the Wyse's Jaguar CPU lacks; the "-v3" community builds would
# not start there).
#
# Signature: mpv.exe is NOT Authenticode-signed (checked 6 Dec 2026, v0.42.0). The
# check is the SHA-256 GitHub publishes for the release file; when gpg is installed,
# the release's .asc PGP signature is verified too. The output says this plainly.
# Installed to %LOCALAPPDATA%\Programs\mpv (per user, no admin).
param(
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official', 'Winget')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$repo = 'mpv-player/mpv'
$pattern = '^mpv-v[\d.]+-x86_64-pc-windows-msvc\.zip$'
$target = Join-Path $env:LOCALAPPDATA 'Programs\mpv'

Invoke-ComponentSetup -Component 'mpv' -Name 'mpv player' `
    -Detect { Find-Mpv } `
    -WingetId 'mpv-player.mpv-CI.MSVC' -WingetUserScope `
    -Plan @("Find: latest release of github.com/$repo, file mpv-v*-x86_64-pc-windows-msvc.zip", 'Check: SHA-256 against the digest GitHub publishes (mpv.exe has no Authenticode signature); PGP .asc too if gpg is installed', "Install: unzip to $target") `
    -HowToFixByHand 'On another computer, download the Windows x86_64 msvc zip from https://github.com/mpv-player/mpv/releases and unzip it to %LOCALAPPDATA%\Programs\mpv.' `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
        param($dir)
        $asset = Get-GitHubAsset $repo $pattern
        Assert-FreeSpace $env:LOCALAPPDATA ($asset.SizeMB * 3 + 50)
        $zip = Join-Path $dir $asset.Name
        Write-Stage downloading ("{0} ({1} MB)" -f $asset.Name, $asset.SizeMB)
        Save-Download $asset.Url $zip $GitHubDomains
        Write-Stage checking 'NO AUTHENTICODE SIGNATURE on mpv.exe: checking the SHA-256 GitHub published.'
        Assert-Sha256 $zip $asset.Digest
        $gpg = Get-Command gpg.exe -ErrorAction SilentlyContinue
        if ($gpg) {
            $asc = $zip + '.asc'
            Save-Download ($asset.Url + '.asc') $asc $GitHubDomains
            & $gpg.Source --verify $asc $zip 2>&1 | ForEach-Object { Write-Info $_ }
            if ($LASTEXITCODE -ne 0) { throw 'Refused: the PGP signature (.asc) did not verify. Import the mpv release key, or remove gpg to rely on the SHA-256 alone.' }
        } else {
            Write-Info 'gpg is not installed, so the PGP signature (.asc) was not checked.'
        }
        Write-Stage installing $target
        Install-ZipToFolder $zip $target
    }
exit (Get-SetupExitCode)
