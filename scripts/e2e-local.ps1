<#
.SYNOPSIS
  End-to-end run of the real launcherd, launcherctl and tenfoot.exe on this PC
  (docs/testing.md). A baseline only: nothing counts until it ran on the Wyse.

.DESCRIPTION
  Builds the three programs (release), starts launcherd ONLY in laptop-test mode
  (TV_LAUNCHER_LAPTOP_TEST=1: it never minimizes or closes a window it did not
  start and never hides the taskbar; TV_LAUNCHER_WINDOWED=1: a 1280x720 window)
  with a fresh temporary TV_LAUNCHER_CONFIG holding one test app, Character Map
  (charmap.exe; classic Notepad is a Store stub on Windows 11), with its
  fullscreen takeover off so it stays a normal window. It is driven only through
  the daemon's control pipe (launcherctl launch / inject / status), never with
  synthetic desktop input. Steps:

    1. home after start          4. kill tenfoot.exe -> restarted, home again
    2. launch -> launching -> app 5. launch, kill the app -> home
    3. inject home -> home, the app closed, the UI shown

  Results go to a file after every step. At the end (also on failure) it stops
  every process it started and deletes the temporary folder.

.PARAMETER NoBuild
  Use the programs already in target\release.
.PARAMETER Results
  The results file (default: tenfoot-e2e-results.txt in the temp folder).
#>
param(
    [switch]$NoBuild,
    [string]$Results = (Join-Path $env:TEMP "tenfoot-e2e-results.txt")
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $repo "target\release"
$daemonExe = Join-Path $bin "launcherd.exe"
$ctlExe = Join-Path $bin "launcherctl.exe"
$uiExe = Join-Path $bin "tenfoot.exe"
$charmap = Join-Path $env:WINDIR "System32\charmap.exe"
$temp = Join-Path $env:TEMP ("tenfoot-e2e-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$started = @()
$failed = 0

function Write-Result([string]$line) {
    $stamp = (Get-Date).ToString("HH:mm:ss")
    Write-Host "$stamp  $line"
    # Plain UTF-8: Tee-Object in Windows PowerShell 5.1 writes UTF-16.
    [System.IO.File]::AppendAllText($Results, "$stamp  $line`r`n", (New-Object System.Text.UTF8Encoding $false))
}

function Get-Status {
    $json = & $ctlExe status 2>$null
    if ($LASTEXITCODE -ne 0) { return $null }
    try { return ($json -join "`n") | ConvertFrom-Json } catch { return $null }
}

function Get-StateName($status) {
    if ($null -eq $status) { return "(no answer)" }
    return $status.state.name
}

# Waits until the daemon's state is $want (or $seconds pass); returns the status.
function Wait-State([string]$want, [int]$seconds = 30) {
    $deadline = (Get-Date).AddSeconds($seconds)
    do {
        $s = Get-Status
        if ((Get-StateName $s) -eq $want) { return $s }
        Start-Sleep -Milliseconds 250
    } while ((Get-Date) -lt $deadline)
    return $s
}

function Test-Step([string]$name, [bool]$ok, [string]$detail) {
    if ($ok) { Write-Result "PASS  $name  $detail" }
    else { Write-Result "FAIL  $name  $detail"; $script:failed++ }
}

# Processes of one program started from our build or our test app.
function Get-Ours([string]$path) {
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and ($_.Path -ieq $path) }
}

# UTF-8 without a byte-order mark (Windows PowerShell 5.1 writes one with -Encoding UTF8).
function Write-Json($value, [string]$path) {
    $text = $value | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText($path, $text, (New-Object System.Text.UTF8Encoding $false))
}

[System.IO.File]::WriteAllText($Results, "")
Write-Result "Tenfoot end-to-end (laptop baseline)"

try {
    # ----- Safety checks before anything starts -----
    if (Get-Process -Name launcherd -ErrorAction SilentlyContinue) {
        throw "launcherd is already running (another test?). Stop it first; this script starts its own."
    }
    if (Get-Process -Name tenfoot -ErrorAction SilentlyContinue) {
        throw "tenfoot.exe is already running. Close it first."
    }
    if (Get-Process -Name charmap -ErrorAction SilentlyContinue) {
        throw "Character Map is already open. Close it first (this test closes the copy it starts)."
    }
    if (-not (Test-Path $charmap)) {
        throw "MISSING: Character Map ($charmap)  How to fix: use a Windows edition that has it"
    }

    # ----- Build -----
    if (-not $NoBuild) {
        Write-Result "building launcherd, launcherctl and tenfoot.exe (release)"
        Push-Location $repo
        try {
            $env:CARGO_BUILD_JOBS = "3"
            $cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
            if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe" }
            if (-not (Test-Path $cargo)) { throw "MISSING: cargo  How to fix: install Rust from https://rustup.rs" }
            # cargo reports progress on stderr, which "Stop" would turn into an error.
            $ErrorActionPreference = "Continue"
            & $cargo build --release -p launcherd -p tenfoot-ui --bin launcherd --bin launcherctl --bin tenfoot 2>&1 |
                ForEach-Object { "$_" } | Write-Host
            if ($LASTEXITCODE -ne 0) { throw "the build failed" }
        } finally { $ErrorActionPreference = "Stop"; Pop-Location }
    }
    foreach ($exe in $daemonExe, $ctlExe, $uiExe) {
        if (-not (Test-Path $exe)) { throw "MISSING: $exe  How to fix: run without -NoBuild" }
    }

    # ----- A fresh config folder with one test app -----
    New-Item -ItemType Directory -Force -Path (Join-Path $temp "apps") | Out-Null
    $app = [ordered]@{
        schema     = 1
        id         = "charmap"
        name       = "Character Map"
        launch     = [ordered]@{ kind = "program"; command = $charmap; args = @() }
        fullscreen = "off"
    }
    Write-Json $app (Join-Path $temp "apps\charmap.json")
    $rows = [ordered]@{ schema = 1; rows = @([ordered]@{ id = "watch"; title = "Watch"; apps = @("charmap") }) }
    Write-Json $rows (Join-Path $temp "rows.json")

    # ----- Start the daemon, laptop-test mode only -----
    $env:TV_LAUNCHER_LAPTOP_TEST = "1"
    $env:TV_LAUNCHER_WINDOWED = "1"
    $env:TV_LAUNCHER_CONFIG = $temp
    $env:TV_LAUNCHER_UI = $uiExe
    if ($env:TV_LAUNCHER_LAPTOP_TEST -ne "1" -or $env:TV_LAUNCHER_WINDOWED -ne "1" -or $env:TV_LAUNCHER_CONFIG -ne $temp) {
        throw "laptop-test mode is not set; not starting the daemon"
    }
    $log = Join-Path $temp "launcherd.log"
    $daemon = Start-Process -FilePath $daemonExe -PassThru -WindowStyle Hidden `
        -RedirectStandardError $log -RedirectStandardOutput (Join-Path $temp "launcherd.out")
    $started += $daemon
    Write-Result "launcherd started (process $($daemon.Id)), config $temp"

    # 1. Home after start.
    $s = Wait-State "home" 40
    Test-Step "1 home after start" ((Get-StateName $s) -eq "home") "state $(Get-StateName $s), ui restarts $($s.uiFailures)"
    $ui = @(Get-Ours $uiExe)
    Test-Step "1 one launcher window" ($ui.Count -eq 1) "$($ui.Count) tenfoot.exe"
    Get-Content $log -ErrorAction SilentlyContinue | Select-String "laptop test mode" | Select-Object -First 1 |
        ForEach-Object { Write-Result "      daemon: $($_.Line)" }

    # 2. Launch -> launching -> app.
    & $ctlExe launch charmap | Out-Null
    $s = Get-Status
    Write-Result "      right after launch: $(Get-StateName $s)"
    $s = Wait-State "app" 25
    $apps = @(Get-Ours $charmap)
    Test-Step "2 launch -> app" ((Get-StateName $s) -eq "app") "state $(Get-StateName $s), running [$($s.running -join ', ')], charmap processes $($apps.Count)"

    # 3. Home inside the app -> returning -> home, the app closed, the UI back.
    & $ctlExe inject home | Out-Null
    $s = Wait-State "home" 15
    Start-Sleep -Milliseconds 800
    $apps = @(Get-Ours $charmap)
    $s = Get-Status
    Test-Step "3 home -> home" ((Get-StateName $s) -eq "home") "state $(Get-StateName $s), foreground $($s.foreground)"
    Test-Step "3 the app closed" ($apps.Count -eq 0 -and $s.running.Count -eq 0) "charmap processes $($apps.Count), running [$($s.running -join ', ')]"
    $ui = @(Get-Ours $uiExe)
    Test-Step "3 the UI is back" ($ui.Count -eq 1 -and $ui[0].MainWindowHandle -ne 0) "$($ui.Count) tenfoot.exe, window $($ui[0].MainWindowHandle)"

    # 4. Kill tenfoot.exe: the daemon starts it again and goes home.
    $old = $ui[0].Id
    Stop-Process -Id $old -Force
    Write-Result "      killed tenfoot.exe (process $old)"
    $deadline = (Get-Date).AddSeconds(30)
    do {
        Start-Sleep -Milliseconds 500
        $ui = @(Get-Ours $uiExe | Where-Object { $_.Id -ne $old })
    } while ($ui.Count -eq 0 -and (Get-Date) -lt $deadline)
    $s = Wait-State "home" 30
    Test-Step "4 UI restarted" ($ui.Count -eq 1) "new tenfoot.exe $($ui | ForEach-Object Id), state $(Get-StateName $s), ui restarts $($s.uiFailures)"

    # 5. Launch again, kill the app: home comes back.
    & $ctlExe launch charmap | Out-Null
    $s = Wait-State "app" 25
    $apps = @(Get-Ours $charmap)
    Write-Result "      launched again: state $(Get-StateName $s), charmap processes $($apps.Count)"
    $apps | Stop-Process -Force
    $s = Wait-State "home" 15
    $ui = @(Get-Ours $uiExe)
    Test-Step "5 app killed -> home" ((Get-StateName $s) -eq "home") "state $(Get-StateName $s), running [$($s.running -join ', ')], tenfoot.exe $($ui.Count)"
}
catch {
    Write-Result "ERROR $($_.Exception.Message)"
    $failed++
}
finally {
    # Stop only what this script started: the daemon, our tenfoot.exe and our Character Map.
    foreach ($p in $started) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 500
    Get-Ours $uiExe | Stop-Process -Force -ErrorAction SilentlyContinue
    Get-Ours $charmap | Stop-Process -Force -ErrorAction SilentlyContinue
    if (Test-Path (Join-Path $temp "launcherd.log")) {
        Copy-Item (Join-Path $temp "launcherd.log") ($Results -replace '\.txt$', '-launcherd.log') -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force $temp -ErrorAction SilentlyContinue
    foreach ($v in "TV_LAUNCHER_LAPTOP_TEST", "TV_LAUNCHER_WINDOWED", "TV_LAUNCHER_CONFIG", "TV_LAUNCHER_UI") {
        Remove-Item "Env:$v" -ErrorAction SilentlyContinue
    }
    $left = @(Get-Process -Name launcherd, tenfoot -ErrorAction SilentlyContinue)
    Write-Result ("cleaned up: temp folder removed, {0} launcher processes left" -f $left.Count)
    Write-Result ("RESULT: {0}" -f $(if ($failed -eq 0) { "all steps passed" } else { "$failed step(s) failed" }))
}
exit $failed
