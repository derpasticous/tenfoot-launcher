# Builds the Tenfoot installer from a prepared stage folder (installer\README.md).
# Windows PowerShell 5.1 compatible. Builds on the build PC, never on the Wyse.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File installer\build.ps1 [-Stage dist\tenfoot] [-Version x.y.z] [-Out <exe>] [-Release] [-TestBuild] [-DryRun]
#
# -Version   defaults to launcherd's version (crates\launcherd\Cargo.toml); any
#            other value is refused, because the updater compares the two.
# -Release   for publishing: refuses the placeholder release key (docs/releasing.md).
# -TestBuild an installer that writes no registry, makes no shortcut and stops or
#            starts no other program, for install/uninstall checks into a
#            temporary folder on a build PC. Never publish it.
#
# Next to the installer it writes tenfoot-update.json, the updater's manifest
# (version, file, size, SHA-256, and the notes from CHANGELOG.md), for the owner
# to sign offline:
#   minisign -Sm dist\tenfoot-update.json
#
# Signing the .exe files happens only when a code-signing certificate is set:
#   TENFOOT_SIGN_PFX + TENFOOT_SIGN_PASSWORD, or TENFOOT_SIGN_THUMBPRINT, and
#   optionally TENFOOT_SIGN_TIMESTAMP (default http://timestamp.digicert.com).
# Without a certificate the installer is built UNSIGNED and the script says so.
param(
    [string]$Stage = '',
    [string]$Version = '',
    [string]$Out = '',
    [switch]$Release,
    [switch]$TestBuild,
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$root = Split-Path $here -Parent
if (-not $Stage) { $Stage = Join-Path $root 'dist\tenfoot' }

function Write-Missing([string]$What, [string]$How) {
    Write-Output "MISSING: $What  How to fix: $How"
}

# ---- the version: launcherd's ----
$cargo = Get-Content (Join-Path $root 'crates\launcherd\Cargo.toml') -Raw
if ($cargo -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw 'No version in crates\launcherd\Cargo.toml.' }
$daemonVersion = $Matches[1]
if (-not $Version) { $Version = $daemonVersion }
if ($Version -ne $daemonVersion) {
    Write-Missing "an installer version that matches launcherd ($daemonVersion, asked: $Version)" 'set the version in crates\launcherd\Cargo.toml (and launcher\slint, crates\core) and build again; the updater compares the two.'
    exit 1
}
if (-not $Out) {
    if ($TestBuild) { $Out = Join-Path $root ("dist\tenfoot-testbuild-{0}.exe" -f $Version) }
    else { $Out = Join-Path $root ("dist\Tenfoot-Setup-{0}.exe" -f $Version) }
}

function Find-Makensis {
    foreach ($p in @((Join-Path $root '.tools\nsis-3.13\makensis.exe'))) {
        if (Test-Path $p) { return $p }
    }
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

$kind = 'release'
if ($TestBuild) { $kind = 'TEST BUILD (no registry, never publish)' }
Write-Output "Tenfoot installer build ($Version, $kind)"
$makensis = Find-Makensis
if (-not $makensis) {
    Write-Missing 'NSIS (makensis.exe)' 'run installer\get-nsis.ps1 (downloads NSIS 3.13 into .tools\, checks its SHA-256; no install, no admin rights).'
    if (-not $DryRun) { exit 1 }
}

if ($Release) {
    $key = Get-Content (Join-Path $root 'crates\launcherd\src\update\release-key.pub') -Raw
    if ($key -match 'PLACEHOLDER') {
        Write-Missing 'the release signing key (crates\launcherd\src\update\release-key.pub is the placeholder)' 'put the owner''s minisign.pub there and rebuild with npm run dist -- -Release (docs/releasing.md).'
        exit 1
    }
}

$needed = @('tenfoot.exe', 'launcherd.exe', 'launcherctl.exe', 'setup\Test-Components.ps1', 'setup\SetupCommon.psm1',
    'resources\catalog.json', 'themes\default\LICENSES.md', 'licenses')
$missing = @($needed | Where-Object { -not (Test-Path (Join-Path $Stage $_)) })
if ($missing.Count -gt 0) {
    Write-Missing ("{0} in the stage folder {1}" -f ($missing -join ', '), $Stage) 'prepare it with npm run dist -- -TenfootOnly (see installer\README.md).'
    if (-not $DryRun) { exit 1 }
}

# ---- signing ----
$signArgs = $null
if ($env:TENFOOT_SIGN_PFX) {
    if (-not (Test-Path $env:TENFOOT_SIGN_PFX)) { Write-Missing "the certificate $env:TENFOOT_SIGN_PFX" 'correct TENFOOT_SIGN_PFX.'; exit 1 }
    $signArgs = '/f "{0}" /p "%TENFOOT_SIGN_PASSWORD%"' -f $env:TENFOOT_SIGN_PFX
} elseif ($env:TENFOOT_SIGN_THUMBPRINT) {
    $signArgs = '/sha1 {0}' -f $env:TENFOOT_SIGN_THUMBPRINT
}
$signScript = $null
if ($signArgs -and -not $TestBuild) {
    $signtool = Find-Signtool
    if (-not $signtool) { Write-Missing 'signtool.exe' 'install the Windows SDK signing tools, or unset the TENFOOT_SIGN_* variables to build unsigned.'; exit 1 }
    $timestamp = $env:TENFOOT_SIGN_TIMESTAMP
    if (-not $timestamp) { $timestamp = 'http://timestamp.digicert.com' }
    # A tiny helper NSIS calls for the uninstaller and the installer. The password
    # stays in the environment (%TENFOOT_SIGN_PASSWORD%), not in this file.
    $signScript = Join-Path ([IO.Path]::GetTempPath()) ("tenfoot-sign-{0}.cmd" -f [guid]::NewGuid().ToString('N'))
    $cmd = "@echo off`r`n`"{0}`" sign /fd sha256 /td sha256 /tr {1} {2} %1`r`n" -f $signtool, $timestamp, $signArgs
    Set-Content -Path $signScript -Value $cmd -Encoding ASCII
    Write-Output "Signing: ON ($signtool)"
} else {
    Write-Output 'Signing: OFF. No code-signing certificate is configured (TENFOOT_SIGN_PFX or TENFOOT_SIGN_THUMBPRINT), so this installer is UNSIGNED.'
    Write-Output '         Windows SmartScreen will warn when it is run. (The updater''s own minisign signature is separate: docs/releasing.md.)'
}

$defines = @("/DVERSION=$Version", "/DSTAGE=$Stage", "/DOUTFILE=$Out")
if ($signScript) { $defines += "/DSIGN_SCRIPT=$signScript" }
if ($TestBuild) { $defines += '/DTESTBUILD' }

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
    & $makensis /V2 @defines (Join-Path $here 'tenfoot.nsi')
    if ($LASTEXITCODE -ne 0) { throw "makensis failed (exit $LASTEXITCODE)." }
    $state = 'UNSIGNED'
    if ($signScript) { $state = 'signed: ' + (Get-AuthenticodeSignature $Out).Status }
    $installer = Get-Item $Out
    $stageBytes = (Get-ChildItem $Stage -Recurse -File | Measure-Object Length -Sum).Sum
    Write-Output ("Built {0} ({1})" -f $Out, $state)
    Write-Output ("  installer: {0:N1} MB; installed: about {1:N1} MB of files plus {0:N1} MB for the kept installer (versions\)" -f ($installer.Length / 1MB), ($stageBytes / 1MB))
    if (-not $TestBuild) {
        $hash = (Get-FileHash -Algorithm SHA256 -Path $Out).Hash.ToLowerInvariant()
        # What's new: this version's section of CHANGELOG.md (## x.y.z ...),
        # signed with the rest; the updater shows it in Settings, Updates.
        $notesField = ''
        $changelog = Join-Path $root 'CHANGELOG.md'
        if (Test-Path $changelog) {
            $inSection = $false
            $notes = New-Object System.Collections.Generic.List[string]
            foreach ($line in [IO.File]::ReadAllLines($changelog)) {
                if ($line.StartsWith('## ')) {
                    if ($inSection) { break }
                    $first = ($line.Substring(3).Trim() -split '\s+')[0].Trim('[', ']')
                    $inSection = ($first -eq $Version)
                    continue
                }
                if ($inSection) { $notes.Add($line) }
            }
            $text = ($notes -join "`n").Trim()
            if ($text.Length -gt 4000) { $text = $text.Substring(0, 4000) }
            if ($text) { $notesField = ",`n  `"notes`": " + (ConvertTo-Json $text -Compress) }
            else { Write-Output "  CHANGELOG.md has no section for ${Version}: the update has no What's new notes" }
        }
        $manifest = "{{`n  `"schema`": 1,`n  `"version`": `"{0}`",`n  `"file`": `"{1}`",`n  `"size`": {2},`n  `"sha256`": `"{3}`"{4}`n}}`n" -f $Version, $installer.Name, $installer.Length, $hash, $notesField
        $manifestPath = Join-Path (Split-Path $Out -Parent) 'tenfoot-update.json'
        [IO.File]::WriteAllText($manifestPath, $manifest, (New-Object Text.UTF8Encoding $false))
        Write-Output "  manifest: $manifestPath (sign it offline: minisign -Sm `"$manifestPath`"; docs/releasing.md)"
    }
} finally {
    if ($signScript -and (Test-Path $signScript)) { Remove-Item -Force $signScript }
}
