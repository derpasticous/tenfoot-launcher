# Installs the Microsoft Edge WebView2 Runtime (Evergreen), which draws the
# Tenfoot screen. Run by launcherd for the setup wizard, or by hand:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Install-WebView2.ps1 [-DryRun] [-Source Auto|Official|Winget] [-Force]
#
# Source: Microsoft's Evergreen bootstrapper (go.microsoft.com/fwlink/p/?LinkId=2124703,
# served from *.microsoft.com), Authenticode signer "Microsoft Corporation", run with
# /silent /install. Without admin rights it installs for this user only.
# Fallback: winget Microsoft.EdgeWebView2Runtime. Output contract: SetupCommon.psm1.
param(
    [switch]$DryRun,
    [ValidateSet('Auto', 'Official', 'Winget')][string]$Source = 'Auto',
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SetupCommon.psm1') -Force

$url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'
$publisher = 'Microsoft Corporation'

Invoke-ComponentSetup -Component 'webview2' -Name 'Microsoft Edge WebView2 Runtime' `
    -Detect { Get-WebView2Version } `
    -WingetId 'Microsoft.EdgeWebView2Runtime' `
    -Plan @("Download: $url", "Check: Authenticode signer '$publisher'", 'Run: MicrosoftEdgeWebview2Setup.exe /silent /install') `
    -HowToFixByHand 'On another computer, download the Evergreen Standalone Installer (x64) from https://developer.microsoft.com/microsoft-edge/webview2/ and run it from a USB stick.' `
    -DryRun:$DryRun -Source $Source -Force:$Force `
    -Official {
        param($dir)
        Assert-FreeSpace $env:TEMP 600
        $file = Join-Path $dir 'MicrosoftEdgeWebview2Setup.exe'
        Write-Stage downloading $url
        Save-Download $url $file @('microsoft.com')
        Write-Stage checking
        Assert-Publisher $file $publisher
        Write-Stage installing
        $code = Invoke-Installer $file @('/silent', '/install')
        if ($code -ne 0) { throw ("The WebView2 installer stopped with code {0}." -f $code) }
    }
exit (Get-SetupExitCode)
