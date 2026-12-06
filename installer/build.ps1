# Builds the Tenfoot installer from a prepared stage folder (installer\README.md).
# Windows PowerShell 5.1 compatible. Builds on the Windows laptop, never on the Wyse.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File installer\build.ps1 [-Stage dist\tenfoot] [-Version 0.1.0] [-Out dist\Tenfoot-Setup-0.1.0.exe] [-DryRun]
#
# Signing happens only when a certificate is configured, through environment variables:
#   TENFOOT_SIGN_PFX        path to a .pfx code-signing certificate, with
#   TENFOOT_SIGN_PASSWORD   its password (read by signtool from the environment, never written to disk)
# or
#   TENFOOT_SIGN_THUMBPRINT the SHA-1 thumbprint of a certificate in the user's store
# and optionally
#   TENFOOT_SIGN_TIMESTAMP  RFC 3161 timestamp server (default http://timestamp.digicert.com)
# The launcher's own .exe files in the stage folder are signed first, then the
# uninstaller and the installer (NSIS !uninstfinalize / !finalize).
# Without a certificate the installer is built UNSIGNED and the script says so.
param(
    [string]$Stage = '',
    [string]$Version = '0.1.0',
    [string]$Out = '',
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$root = Split-Path $here -Parent
if (-not $Stage) { $Stage = Join-Path $root 'dist\tenfoot' }
if (-not $Out) { $Out = Join-Path $root ("dist\Tenfoot-Setup-{0}.exe" -f $Version) }

function Find-Makensis {
    $cmd = Get-Command makensis.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($p in @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe")) {
        if (Test-Path $p) { return $p }
    }
    return $null
}

function Find-Signtool {
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
    if (Test-Path $kits) {
        $hit = Get-ChildItem $kits -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    return $null
}

Write-Output "Tenfoot installer build ($Version)"
$makensis = Find-Makensis
if (-not $makensis) {
    Write-Output 'MISSING: NSIS (makensis.exe)  How to fix: install NSIS 3.08 or newer from https://nsis.sourceforge.io/Download (or: winget install NSIS.NSIS), then run this again.'
    if (-not $DryRun) { exit 1 }
}

$needed = @('tenfoot.exe', 'launcherd.exe', 'launcherctl.exe', 'setup\SetupCommon.psm1', 'setup\Install-WebView2.ps1')
$missing = @($needed | Where-Object { -not (Test-Path (Join-Path $Stage $_)) })
if ($missing.Count -gt 0) {
    Write-Output ("MISSING: {0} in the stage folder {1}  How to fix: prepare it with npm run dist (see installer\README.md)." -f ($missing -join ', '), $Stage)
    if (-not $DryRun) { exit 1 }
}

# ---- signing ----
$signArgs = $null
if ($env:TENFOOT_SIGN_PFX) {
    if (-not (Test-Path $env:TENFOOT_SIGN_PFX)) { Write-Output "MISSING: the certificate $env:TENFOOT_SIGN_PFX  How to fix: correct TENFOOT_SIGN_PFX."; exit 1 }
    $signArgs = '/f "{0}" /p "%TENFOOT_SIGN_PASSWORD%"' -f $env:TENFOOT_SIGN_PFX
} elseif ($env:TENFOOT_SIGN_THUMBPRINT) {
    $signArgs = '/sha1 {0}' -f $env:TENFOOT_SIGN_THUMBPRINT
}
$signScript = $null
if ($signArgs) {
    $signtool = Find-Signtool
    if (-not $signtool) { Write-Output 'MISSING: signtool.exe  How to fix: install the Windows SDK signing tools, or unset the TENFOOT_SIGN_* variables to build unsigned.'; exit 1 }
    $timestamp = $env:TENFOOT_SIGN_TIMESTAMP
    if (-not $timestamp) { $timestamp = 'http://timestamp.digicert.com' }
    # A tiny helper NSIS calls for the uninstaller and the installer. The password
    # stays in the environment (%TENFOOT_SIGN_PASSWORD%), not in this file.
    $signScript = Join-Path ([IO.Path]::GetTempPath()) ("tenfoot-sign-{0}.cmd" -f [guid]::NewGuid().ToString('N'))
    $cmd = "@echo off`r`n`"{0}`" sign /fd sha256 /td sha256 /tr {1} {2} %1`r`n" -f $signtool, $timestamp, $signArgs
    Set-Content -Path $signScript -Value $cmd -Encoding ASCII
    Write-Output "Signing: ON ($signtool)"
} else {
    Write-Output 'Signing: OFF. No certificate is configured (TENFOOT_SIGN_PFX or TENFOOT_SIGN_THUMBPRINT), so this installer is UNSIGNED.'
    Write-Output '         Windows SmartScreen will warn when it is run. Give the owner''s code-signing certificate to sign it.'
}

$defines = @("/DVERSION=$Version", "/DSTAGE=$Stage", "/DOUTFILE=$Out")
if ($signScript) { $defines += "/DSIGN_SCRIPT=$signScript" }

if ($DryRun) {
    Write-Output 'Dry run: nothing is signed or built.'
    Write-Output ("Would run: makensis {0} {1}" -f ($defines -join ' '), (Join-Path $here 'tenfoot.nsi'))
    if ($signScript) { Remove-Item -Force $signScript }
    exit 0
}

try {
    if ($signScript) {
        foreach ($exe in 'tenfoot.exe', 'launcherd.exe', 'launcherctl.exe') {
            & cmd.exe /c "`"$signScript`" `"$(Join-Path $Stage $exe)`""
            if ($LASTEXITCODE -ne 0) { throw "Signing $exe failed." }
        }
    }
    New-Item -ItemType Directory -Force -Path (Split-Path $Out -Parent) | Out-Null
    & $makensis @defines (Join-Path $here 'tenfoot.nsi')
    if ($LASTEXITCODE -ne 0) { throw "makensis failed (exit $LASTEXITCODE)." }
    $state = 'UNSIGNED'
    if ($signScript) { $state = 'signed: ' + (Get-AuthenticodeSignature $Out).Status }
    Write-Output ("Built {0} ({1})" -f $Out, $state)
} finally {
    if ($signScript -and (Test-Path $signScript)) { Remove-Item -Force $signScript }
}
