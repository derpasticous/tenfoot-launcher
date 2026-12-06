# Installs VacuumTube (github.com/shy1132/VacuumTube, MIT): YouTube's TV interface
# as a program, for the "YouTube for TV" tile. Run by launcherd for the setup wizard,
# or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-VacuumTube.ps1 [-DryRun] [-Force]
#
# Source: the project's GitHub releases only (no winget package exists), found through
# the GitHub API (releases/latest), file VacuumTube-Setup.exe (electron-builder NSIS,
# about 241 MB for v2.1.1; it holds x64 and arm64). Downloads only from github.com /
# *.githubusercontent.com over HTTPS.
#
# Signature: VacuumTube-Setup.exe is NOT Authenticode-signed (checked 6 Dec 2026,
# v2.1.1). The ONLY check is that its SHA-256 equals the digest GitHub publishes for
# the release file. The output says so plainly; whether that is enough is the
# owner's decision (see the setup report). If a later release is signed, the
# signature is shown, and an invalid signature is refused.
#
# Install: "VacuumTube-Setup.exe /S /currentuser" (silent, per user, no admin, does
# not start the app; verified 6 Dec 2026). Result:
#   %LOCALAPPDATA%\Programs\VacuumTube\VacuumTube.exe
#   HKCU\...\Uninstall entry, DisplayName "VacuumTube", QuietUninstallString
#   "...\Programs\VacuumTube\Uninstall VacuumTube.exe" /currentuser /S
# The installer is deleted afterwards (the Wyse's drive is small).
param(
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$repo = 'shy1132/VacuumTube'

Invoke-ComponentSetup -Component 'vacuumTube' -Name 'VacuumTube' `
    -Detect { Find-VacuumTube } `
    -Plan @("Find: latest release of github.com/$repo, file VacuumTube-Setup.exe (about 241 MB)", 'Check: SHA-256 against the digest GitHub publishes. VacuumTube is NOT Authenticode-signed; this is the only check.', 'Run: VacuumTube-Setup.exe /S /currentuser (per user, no admin)', 'Then: delete the installer') `
    -HowToFixByHand 'Choose "YouTube in the browser" instead, or download VacuumTube-Setup.exe from https://github.com/shy1132/VacuumTube/releases on another computer.' `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
        param($dir)
        $asset = Get-GitHubAsset $repo '^VacuumTube-Setup\.exe$'
        # Download plus the installed copy (Electron app, about twice the installer).
        Assert-FreeSpace $env:TEMP ($asset.SizeMB * 3 + 200)
        $file = Join-Path $dir $asset.Name
        Write-Stage downloading ("{0} {1} ({2} MB)" -f $asset.Name, $asset.Tag, $asset.SizeMB)
        Save-Download $asset.Url $file $GitHubDomains
        Write-Stage checking
        Assert-Sha256 $file $asset.Digest
        $sig = Test-Publisher $file ''
        if ($sig.Status -eq 'NotSigned') {
            Write-Info 'NO AUTHENTICODE SIGNATURE: VacuumTube is not signed by its author. The SHA-256 published by GitHub is the only check.'
        } elseif ($sig.Status -eq 'Valid') {
            Write-Info ("Signed by: {0}" -f $sig.Subject)
        } else {
            throw ("Refused: the installer carries a signature that is not valid (status {0})." -f $sig.Status)
        }
        Write-Stage installing 'VacuumTube-Setup.exe /S /currentuser'
        $code = Invoke-Installer $file @('/S', '/currentuser')
        if ($code -ne 0) { throw ("The VacuumTube installer stopped with code {0}." -f $code) }
    }
exit (Get-SetupExitCode)
