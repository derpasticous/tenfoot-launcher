# Installs the BackWhenTV Windows app (free classic TV channels) for the
# "BackWhenTV" tile. Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-BackWhenTV.ps1 [-DryRun] [-Force]
#
# Source: the project's GitHub releases only (github.com/michaelrobgrove/backwhentv;
# downloads only, closed source, no licence; no winget package). That repository also
# has non-Windows releases, so the newest release whose tag starts with "windows-v" is
# used (not releases/latest), file BackWhenTV-Setup-<version>.exe (about 74 MB for
# 1.1.0). Downloads only from github.com / *.githubusercontent.com over HTTPS.
#
# Signature: BackWhenTV-Setup is NOT Authenticode-signed (checked 6 Dec 2026, 1.1.0;
# its release notes warn about SmartScreen). The ONLY check is that its SHA-256 equals
# the digest GitHub publishes for the release file; the owner accepted this. An
# invalid signature on a later release is refused.
#
# Install: Electron app, NSIS installer. "BackWhenTV-Setup-1.1.0.exe /S /currentuser"
# exits 0 after about 20 s, installs per user without admin and does not start the
# app (verified on the laptop 6 Dec 2026). Result:
#   %LOCALAPPDATA%\Programs\backwhentv-windows\BackWhenTV.exe  (about 300 MB)
#   HKCU\...\Uninstall\<guid>, DisplayName "BackWhenTV 1.1.0" (no InstallLocation),
#   QuietUninstallString "...\backwhentv-windows\Uninstall BackWhenTV.exe" /currentuser /S
# Its data goes to %APPDATA%\BackWhenTV. The installer is deleted afterwards.
param(
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$repo = 'michaelrobgrove/backwhentv'

Invoke-ComponentSetup -Component 'backWhenTv' -Name 'BackWhenTV' `
    -Detect { Find-BackWhenTV } `
    -Plan @("Find: newest github.com/$repo release tagged windows-v*, file BackWhenTV-Setup-*.exe (about 74 MB)", 'Check: SHA-256 against the digest GitHub publishes. BackWhenTV is NOT Authenticode-signed; this is the only check.', 'Run: BackWhenTV-Setup-*.exe /S /currentuser (per user, no admin)', 'Then: delete the installer') `
    -HowToFixByHand 'Use the BackWhenTV website tile instead (https://www.backwhentv.com/tv/), or download BackWhenTV-Setup from https://github.com/michaelrobgrove/backwhentv/releases on another computer.' `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
        param($dir)
        $asset = Get-GitHubAsset $repo '^BackWhenTV-Setup-.*\.exe$' '^windows-v'
        # Download plus the installed copy (about four times the installer).
        Assert-FreeSpace $env:TEMP ($asset.SizeMB * 5 + 100)
        $file = Join-Path $dir $asset.Name
        Write-Stage downloading ("{0} {1} ({2} MB)" -f $asset.Name, $asset.Tag, $asset.SizeMB)
        Save-Download $asset.Url $file $GitHubDomains
        Write-Stage checking
        Assert-Sha256 $file $asset.Digest
        $sig = Test-Publisher $file ''
        if ($sig.Status -eq 'NotSigned') {
            Write-Info 'NO AUTHENTICODE SIGNATURE: BackWhenTV is not signed by its author. The SHA-256 published by GitHub is the only check.'
        } elseif ($sig.Status -eq 'Valid') {
            Write-Info ("Signed by: {0}" -f $sig.Subject)
        } else {
            throw ("Refused: the installer carries a signature that is not valid (status {0})." -f $sig.Status)
        }
        Write-Stage installing ("{0} /S /currentuser" -f $asset.Name)
        $code = Invoke-Installer $file @('/S', '/currentuser')
        if ($code -ne 0) { throw ("The BackWhenTV installer stopped with code {0}." -f $code) }
    }
exit (Get-SetupExitCode)
