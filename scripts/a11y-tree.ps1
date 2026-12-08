<#
.SYNOPSIS
  Accessibility-tree check: reads the running Tenfoot window's UI Automation
  tree, as Narrator and NVDA would, on every view of every screen
  (docs/testing.md, "Accessibility tree"). A first pass before the manual
  screen-reader gate, not a replacement for it.

.DESCRIPTION
  Starts tenfoot.exe offline (--sample: sample data, no daemon) in a window
  (TV_LAUNCHER_WINDOWED=1) with a temporary config folder, and --tour, so
  Tenfoot itself shows every view in turn; TENFOOT_TEST_STATE tells which view
  is up and which item the window has focused. For each view it reads the tree
  of Tenfoot's window and checks:

    - every focusable item (an element with an AutomationId: each Focusable
      carries its focus id as its accessible id) has a non-empty Name;
    - every element UI Automation calls keyboard-focusable has a Name;
    - the focused item is reported: exactly one element with HasKeyboardFocus,
      the item the window has focused. Windows reports keyboard focus only for
      the window in front: when Tenfoot is not in front the check says so and
      is not counted (on the Wyse Tenfoot is the only window).

  It only reads: no Invoke, no SetFocus, no input of any kind. Results go to a
  file after every view. At the end it stops the tenfoot.exe it started and
  deletes the temporary folder.

.PARAMETER NoBuild
  Use target\release\tenfoot.exe as it is.
.PARAMETER Exe
  Another tenfoot.exe (on the Wyse: the installed one).
.PARAMETER Every
  Milliseconds each view stays up (default 4000).
.PARAMETER Results
  The results file (default: tenfoot-a11y-tree.txt in the temp folder).
#>
param(
    [switch]$NoBuild,
    [string]$Exe = "",
    [int]$Every = 4000,
    [string]$Results = (Join-Path $env:TEMP "tenfoot-a11y-tree.txt")
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $repo "target\release\tenfoot.exe" }
$temp = Join-Path $env:TEMP ("tenfoot-a11y-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$stateFile = Join-Path $temp "tenfoot-state.json"
$utf8 = New-Object System.Text.UTF8Encoding $false
$failed = 0
$process = $null

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TenfootFront {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    public static uint Pid() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); return pid; }
}
"@
$A = [System.Windows.Automation.AutomationElement]

function Write-Result([string]$line) {
    Write-Host $line
    [System.IO.File]::AppendAllText($Results, "$line`r`n", $utf8)
}

function Get-UiState {
    if (-not (Test-Path $stateFile)) { return $null }
    try { return [System.IO.File]::ReadAllText($stateFile) | ConvertFrom-Json } catch { return $null }
}

# Tenfoot's top-level window in the UI Automation tree.
function Get-Window([int]$uiPid) {
    $condition = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $uiPid)
    return $A::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $condition)
}

# One view: (focusable count, problems, focus line, focus counted).
function Test-View($window, $state) {
    $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $problems = @()
    $focusable = 0
    $focusedIds = @()
    foreach ($e in $all) {
        $c = $e.Current
        $id = $c.AutomationId
        $name = $c.Name
        if ($id) {
            $focusable++
            if (-not $name -or -not $name.Trim()) { $problems += "no name: $id ($($c.ControlType.ProgrammaticName))" }
        } elseif ($c.IsKeyboardFocusable -and (-not $name -or -not $name.Trim())) {
            $problems += "keyboard-focusable element without a name or id ($($c.ControlType.ProgrammaticName))"
        }
        if ($c.HasKeyboardFocus) { $focusedIds += $(if ($id) { $id } else { "(no id: $name)" }) }
    }
    $inFront = ([int][TenfootFront]::Pid()) -eq [int]$state.pid
    if ($inFront) {
        if ($focusedIds.Count -ne 1 -or $focusedIds[0] -ne $state.focused) {
            $problems += "focus: UI Automation reports [$($focusedIds -join ', ')], the window has $($state.focused) focused"
        }
        $focus = "focus reported on $($focusedIds -join ', ')"
    } else {
        $focus = "focus not checked (Tenfoot is not in front; UI Automation reports [$($focusedIds -join ', ')], the window has $($state.focused))"
    }
    return @($focusable, $problems, $focus, $inFront)
}

[System.IO.File]::WriteAllText($Results, "", $utf8)
Write-Result "Tenfoot accessibility tree, $(Get-Date -Format 'yyyy-MM-dd HH:mm') (read only)"

try {
    if (Get-Process -Name tenfoot -ErrorAction SilentlyContinue) { throw "tenfoot.exe is already running. Close it first." }
    if (-not $NoBuild -and $Exe -eq (Join-Path $repo "target\release\tenfoot.exe")) {
        Write-Result "building tenfoot.exe (release)"
        Push-Location $repo
        try {
            if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = "3" }
            $cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
            if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe" }
            if (-not (Test-Path $cargo)) { throw "MISSING: cargo  How to fix: install Rust from https://rustup.rs" }
            $ErrorActionPreference = "Continue"
            & $cargo build --release -p tenfoot-ui --bin tenfoot 2>&1 | ForEach-Object { "$_" } | Write-Host
            if ($LASTEXITCODE -ne 0) { throw "the build failed" }
        } finally { $ErrorActionPreference = "Stop"; Pop-Location }
    }
    if (-not (Test-Path $Exe)) { throw "MISSING: $Exe  How to fix: build it (cargo build --release -p tenfoot-ui) or pass -Exe" }

    New-Item -ItemType Directory -Force -Path $temp | Out-Null
    $env:TV_LAUNCHER_WINDOWED = "1"
    $env:TV_LAUNCHER_CONFIG = $temp
    $env:TENFOOT_TEST_STATE = $stateFile
    $process = Start-Process -FilePath $Exe -ArgumentList "--sample", "--tour", "$Every" -PassThru
    Write-Result "tenfoot.exe started (process $($process.Id)), offline, a view every $Every ms"

    $deadline = (Get-Date).AddSeconds(30)
    $window = $null
    do {
        Start-Sleep -Milliseconds 300
        if ($process.HasExited) { throw "tenfoot.exe ended (exit code $($process.ExitCode))" }
        $window = Get-Window $process.Id
    } while ($null -eq $window -and (Get-Date) -lt $deadline)
    if ($null -eq $window) { throw "Tenfoot's window is not in the UI Automation tree after 30 s" }
    Write-Result "window: `"$($window.Current.Name)`""

    $views = 0
    $notInFront = 0
    $seen = ""
    $deadline = (Get-Date).AddMinutes(15)
    while ((Get-Date) -lt $deadline) {
        $state = Get-UiState
        if ($null -eq $state -or -not $state.view -or $state.view -eq $seen) {
            if ($process.HasExited) { throw "tenfoot.exe ended (exit code $($process.ExitCode))" }
            Start-Sleep -Milliseconds 100
            continue
        }
        if ($state.view -eq "done") { break }
        $seen = $state.view
        # Let the view settle (moves, the focus ring, the tree update).
        Start-Sleep -Milliseconds ([math]::Min(1200, [int]($Every / 3)))
        $state = Get-UiState
        if ($state.view -ne $seen) { Write-Result "SKIP  $seen (the next view came before it was read; try a larger -Every)"; $failed++; continue }
        $started = Get-Date
        $r = Test-View $window $state
        $after = Get-UiState
        $views++
        if (-not $r[3]) { $notInFront++ }
        $ms = [int]((Get-Date) - $started).TotalMilliseconds
        if ($after.view -ne $seen) { Write-Result "WARN  $seen was read while the next view came ($ms ms); its result may mix two views" }
        if ($r[1].Count -eq 0) {
            Write-Result ("PASS  {0}: {1} focusable, all named; {2} ({3} ms)" -f $seen, $r[0], $r[2], $ms)
        } else {
            $failed++
            Write-Result ("FAIL  {0}: {1} focusable, {2} problem(s); {3}" -f $seen, $r[0], $r[1].Count, $r[2])
            foreach ($p in $r[1]) { Write-Result "        $p" }
        }
    }
    Write-Result "$views views read; focus checked on $($views - $notInFront) (Tenfoot in front), not on $notInFront"
}
catch {
    Write-Result "ERROR $($_.Exception.Message)"
    $failed++
}
finally {
    if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item -Recurse -Force $temp -ErrorAction SilentlyContinue
    foreach ($v in "TV_LAUNCHER_WINDOWED", "TV_LAUNCHER_CONFIG", "TENFOOT_TEST_STATE") { Remove-Item "Env:$v" -ErrorAction SilentlyContinue }
    Write-Result ("RESULT: {0}" -f $(if ($failed -eq 0) { "no problems" } else { "$failed view(s) with problems" }))
}
exit $failed
