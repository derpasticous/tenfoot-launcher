# Spike 0.6: background input (plan §8.1, §4.6).
# Starts the input listener, then opens a browser full screen in front of it.
# Press keyboard keys, remote buttons and gamepad buttons (and the Back+Start
# chord held half a second). Pass: Home is seen in every app, and ordinary keys
# still reach the app in front.
param(
    [int]$Seconds = 600,
    [string[]]$HomeKey = @(),       # extra virtual-key codes that count as Home, e.g. 0x24
    [string]$Url = 'https://www.youtube.com'
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.6'
Write-Title 'Spike 0.6: background input'
Show-SystemSummary | Out-Null
$exe = Find-SpikeExe $PSScriptRoot 'spike-background-input.exe'
if (-not $exe) { exit 1 }
if (-not (Test-Path (Join-Path $env:WINDIR 'System32\xinput1_4.dll'))) {
    Write-Missing 'XInput (xinput1_4.dll), needed for gamepads' 'This Windows build removed it. Keyboards and remotes still work; for gamepads use a Windows build that keeps XInput.'
}
$results = Get-ResultsDir $PSScriptRoot $spike

$arguments = @('--seconds', $Seconds, '--results', "`"$results`"")
foreach ($k in $HomeKey) { $arguments += @('--home-key', $k) }
$listener = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
Start-Sleep -Seconds 2

$browsers = Get-ChromiumBrowsers -Quiet
if ($browsers.Count -gt 0) {
    $profileDir = Get-ProfileDir $spike "input-$($browsers[0].Name)"
    Write-Host "Opening $($browsers[0].Name) full screen in front. The listener window stays behind it."
    $started = Start-BrowserApp $browsers[0] $Url $profileDir 'fullscreen' ''
} else {
    Write-Warn 'No browser found; bring any other program to the front instead.'
}
Write-Host 'Now press: arrow keys, Enter, the remote Home button, the gamepad Back+Start chord (hold half a second).'
Write-Host "Close the browser with Alt+F4 when done; the listener stops by itself after $Seconds seconds (or close its window)."
$listener.WaitForExit()
if ($browsers.Count -gt 0) { Stop-ProcessesUsing $profileDir }

$csv = Join-Path $results 'spike-0.6-answers.csv'
$homeSeen = Read-YesNo 'Did the listener show >>> HOME <<< for every Home button you pressed, while the browser was in front?'
$keysReached = Read-YesNo 'Did ordinary keys (arrows, Enter, letters) still work inside the browser?'
$devices = Read-Note 'Which remote / gamepad / keyboard did you use?'
$note = Read-Note 'Notes (keys that were not seen, Home buttons that did nothing)'
Add-ResultRow $csv ([ordered]@{ home_seen = $homeSeen; keys_reached_app = $keysReached; devices = $devices; note = $note })
Write-Host "Saved: $csv and $(Join-Path $results 'spike-0.6-background-input.csv')"
