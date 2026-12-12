# Installs Helium, Brave or Google Chrome, for the streaming websites (a missing Edge is
# never a failure: either stands in). Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-Browser.ps1 -Browser Helium|Brave|Chrome [-DryRun] [-Source Auto|Official|Winget] [-Force]
#
# Helium: newest github.com/imputnet/helium-windows release, file helium_*_x64-installer.exe
#         (NSIS, "/S", per user), SHA-256 from GitHub, signer "imput LLC". Fallback winget ImputNet.Helium.
# Brave:  https://laptop-updates.brave.com/latest/winx64 (Brave's own download link,
#         redirects within brave.com), signer "Brave Software, Inc.". Fallback winget Brave.Brave.
# Chrome: https://dl.google.com/chrome/install/latest/chrome_installer.exe,
#         signer "Google LLC". Fallback winget Google.Chrome.
# Both are Omaha-style online installers run with /silent /install; without admin
# rights they install for this user only. Output contract: SetupCommon.psm1.
param(
    [Parameter(Mandatory = $true)][ValidateSet('Helium', 'Brave', 'Chrome')][string]$Browser,
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official', 'Winget')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$known = @{
    Helium = @{ Repo = 'imputnet/helium-windows'; Publisher = 'imput LLC'; File = 'helium_*_x64-installer.exe'; Winget = 'ImputNet.Helium'; Page = 'https://helium.computer/' }
    Brave  = @{ Url = 'https://laptop-updates.brave.com/latest/winx64'; Domains = @('brave.com'); Publisher = 'Brave Software, Inc.'; File = 'BraveBrowserSetup.exe'; Winget = 'Brave.Brave'; Page = 'https://brave.com/download/' }
    Chrome = @{ Url = 'https://dl.google.com/chrome/install/latest/chrome_installer.exe'; Domains = @('dl.google.com'); Publisher = 'Google LLC'; File = 'ChromeSetup.exe'; Winget = 'Google.Chrome'; Page = 'https://www.google.com/chrome/' }
}
$b = $known[$Browser]
$plan = @("Download: $($b.Url)", "Check: Authenticode signer '$($b.Publisher)'", "Run: $($b.File) /silent /install")
$official = {
    param($dir)
    Assert-FreeSpace $env:TEMP 900
    $file = Join-Path $dir $b.File
    Write-Stage downloading $b.Url
    Save-Download $b.Url $file $b.Domains
    Write-Stage checking
    Assert-Publisher $file $b.Publisher
    Write-Stage installing
    $code = Invoke-Installer $file @('/silent', '/install')
    if ($code -ne 0) { throw ("The {0} installer stopped with code {1}." -f $Browser, $code) }
}
if ($Browser -eq 'Helium') {
    $plan = @("Find: newest github.com/$($b.Repo) release, file $($b.File)", 'Check: SHA-256 against the digest GitHub publishes', "Check: Authenticode signer '$($b.Publisher)'", 'Run: the installer with /S (per user, no admin)', 'Then: delete the installer')
    $official = {
        param($dir)
        $asset = Get-GitHubAsset $b.Repo '^helium_.*_x64-installer\.exe$'
        Assert-FreeSpace $env:TEMP ($asset.SizeMB * 5 + 100)
        $file = Join-Path $dir $asset.Name
        Write-Stage downloading ("{0} {1} ({2} MB)" -f $asset.Name, $asset.Tag, $asset.SizeMB)
        Save-Download $asset.Url $file $GitHubDomains
        Write-Stage checking
        Assert-Sha256 $file $asset.Digest
        Assert-Publisher $file $b.Publisher
        Write-Stage installing ("{0} /S" -f $asset.Name)
        $code = Invoke-Installer $file @('/S')
        if ($code -ne 0) { throw ("The Helium installer stopped with code {0}." -f $code) }
    }
}

Invoke-ComponentSetup -Component ($Browser.ToLowerInvariant()) -Name $Browser `
    -Detect { Find-BrowserExe $Browser } `
    -WingetId $b.Winget -WingetUserScope `
    -Plan $plan `
    -HowToFixByHand ("On another computer, download {0} from {1} and run it from a USB stick." -f $Browser, $b.Page) `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official $official
exit (Get-SetupExitCode)
