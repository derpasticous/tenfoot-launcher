# Spike 0.2: browser matrix (plan §8.1, §4.3).
# For each installed Chromium browser: opens the app, fullscreen and kiosk
# window modes with one profile folder per app and asks how each looks; then
# checks that a login survives ten close-and-reopen cycles. Every command line
# is written to the results. A missing Edge is reported and skipped.
param(
    [string]$Url = 'https://www.youtube.com',
    [int]$Reopens = 10,
    [string[]]$Only = @()   # e.g. -Only brave,chrome
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.2'
Write-Title 'Spike 0.2: browser matrix'
Show-SystemSummary | Out-Null
$browsers = Get-ChromiumBrowsers
if ($Only.Count -gt 0) { $browsers = @($browsers | Where-Object { $Only -contains $_.Name }) }
if ($browsers.Count -eq 0) { exit 1 }

$results = Get-ResultsDir $PSScriptRoot $spike
$modesCsv = Join-Path $results 'spike-0.2-modes.csv'
$loginCsv = Join-Path $results 'spike-0.2-logins.csv'

foreach ($b in $browsers) {
    Write-Title "Window modes in $($b.Name)"
    foreach ($mode in 'app', 'fullscreen', 'kiosk') {
        $profileDir = Get-ProfileDir $spike "modes-$($b.Name)"
        Write-Host "Opening $mode mode. Look at it, then close it with Alt+F4."
        if ($mode -eq 'kiosk' -and $b.Name -eq 'edge') { Write-Warn 'Edge kiosk mode is always InPrivate (plan §4.3): it forgets logins by design.' }
        $started = Start-BrowserApp $b $Url $profileDir $mode ''
        Wait-BrowserClosed $started.Process
        Stop-ProcessesUsing $profileDir
        $fills = Read-YesNo 'Did it fill the screen with no border or title bar?'
        $controls = Read-YesNo 'Were browser controls (address bar, tabs) hidden?'
        $note = Read-Note 'Anything else you noticed?'
        Add-ResultRow $modesCsv ([ordered]@{ browser = $b.Name; mode = $mode; fills_screen = $fills; controls_hidden = $controls; note = $note; command_line = $started.CommandLine })
    }

    Write-Title "Staying signed in with $($b.Name)"
    $profileDir = Get-ProfileDir $spike "login-$($b.Name)"
    Write-Host "Sign in on the page that opens ($Url), then close the window with Alt+F4."
    $started = Start-BrowserApp $b $Url $profileDir 'fullscreen' ''
    Wait-BrowserClosed $started.Process
    Stop-ProcessesUsing $profileDir
    $kept = 0
    for ($i = 1; $i -le $Reopens; $i++) {
        Write-Host "Reopen $i of $Reopens. Check whether you are still signed in, then press Alt+F4."
        $started = Start-BrowserApp $b $Url $profileDir 'fullscreen' ''
        Wait-BrowserClosed $started.Process
        Stop-ProcessesUsing $profileDir
        $signedIn = Read-YesNo 'Were you still signed in?'
        if ($signedIn -eq 'yes') { $kept++ }
        Add-ResultRow $loginCsv ([ordered]@{ browser = $b.Name; reopen = $i; signed_in = $signedIn; command_line = $started.CommandLine })
    }
    $verdict = if ($kept -eq $Reopens) { 'PASS' } else { 'FAIL' }
    Write-Host "$($b.Name): signed in $kept of $Reopens times ($verdict)."
}
Write-Host "Saved: $modesCsv and $loginCsv"
Write-Host 'Run cleanup.cmd afterwards to delete the test profiles (they hold your login).'
