# Installs Brave or Google Chrome, for the streaming websites (a missing Edge is
# never a failure: either stands in). Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-Browser.ps1 -Browser Brave|Chrome [-DryRun] [-Source Auto|Official|Winget] [-Force]
#
# Brave:  https://laptop-updates.brave.com/latest/winx64 (Brave's own download link,
#         redirects within brave.com), signer "Brave Software, Inc.". Fallback winget Brave.Brave.
# Chrome: https://dl.google.com/chrome/install/latest/chrome_installer.exe,
#         signer "Google LLC". Fallback winget Google.Chrome.
# Both are Omaha-style online installers run with /silent /install; without admin
# rights they install for this user only. Output contract: SetupCommon.psm1.
param(
    [Parameter(Mandatory = $true)][ValidateSet('Brave', 'Chrome')][string]$Browser,
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official', 'Winget')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$known = @{
    Brave  = @{ Url = 'https://laptop-updates.brave.com/latest/winx64'; Domains = @('brave.com'); Publisher = 'Brave Software, Inc.'; File = 'BraveBrowserSetup.exe'; Winget = 'Brave.Brave'; Page = 'https://brave.com/download/' }
    Chrome = @{ Url = 'https://dl.google.com/chrome/install/latest/chrome_installer.exe'; Domains = @('dl.google.com'); Publisher = 'Google LLC'; File = 'ChromeSetup.exe'; Winget = 'Google.Chrome'; Page = 'https://www.google.com/chrome/' }
}
$b = $known[$Browser]

Invoke-ComponentSetup -Component ($Browser.ToLowerInvariant()) -Name $Browser `
    -Detect { Find-BrowserExe $Browser } `
    -WingetId $b.Winget -WingetUserScope `
    -Plan @("Download: $($b.Url)", "Check: Authenticode signer '$($b.Publisher)'", "Run: $($b.File) /silent /install") `
    -HowToFixByHand ("On another computer, download {0} from {1} and run it from a USB stick." -f $Browser, $b.Page) `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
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
exit (Get-SetupExitCode)
