# Spike 0.9: typing without a keyboard (plan §8.1, §4.6).
# Opens a service's sign-in page in a browser window and starts each on-screen
# keyboard Windows offers, then asks whether text could be typed with it.
# Pass: at least one working method written down.
param([string]$Url = 'https://therokuchannel.roku.com')

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.9'
Write-Title 'Spike 0.9: typing without a keyboard'
Show-SystemSummary | Out-Null
$results = Get-ResultsDir $PSScriptRoot $spike
$csv = Join-Path $results 'spike-0.9.csv'

$keyboards = @(
    @{ Name = 'On-Screen Keyboard (osk.exe)'; Path = (Join-Path $env:WINDIR 'System32\osk.exe') },
    @{ Name = 'Touch keyboard (TabTip.exe)'; Path = "$env:CommonProgramFiles\microsoft shared\ink\TabTip.exe" }
)
$browsers = Get-ChromiumBrowsers
if ($browsers.Count -eq 0) { exit 1 }

foreach ($k in $keyboards) {
    Write-Title $k.Name
    if (-not (Test-Path $k.Path)) {
        Write-Missing $k.Name 'This Windows build removed it. Note it in the checklist; a phone-typing page served by the launcher is the planned fallback (Phase 3).'
        Add-ResultRow $csv ([ordered]@{ keyboard = $k.Name; present = 'no'; typed_ok = ''; stayed_on_top = ''; note = '' })
        continue
    }
    $profileDir = Get-ProfileDir $spike "typing-$($browsers[0].Name)"
    $started = Start-BrowserApp $browsers[0] $Url $profileDir 'fullscreen' ''
    Start-Sleep -Seconds 4
    try { Start-Process -FilePath $k.Path | Out-Null } catch { Write-Warn "Could not start: $($_.Exception.Message)" }
    Write-Host 'Try to type an e-mail address and a password into the sign-in form with the on-screen keyboard,'
    Write-Host 'using the remote or gamepad if it can move the mouse, otherwise the mouse. Then close the browser (Alt+F4).'
    Wait-BrowserClosed $started.Process
    Stop-ProcessesUsing $profileDir
    $ok = Read-YesNo "Could you type into the sign-in page with the $($k.Name)?"
    $stayed = Read-YesNo 'Did the keyboard stay on top of the full-screen browser?'
    $note = Read-Note 'Notes'
    Add-ResultRow $csv ([ordered]@{ keyboard = $k.Name; present = 'yes'; typed_ok = $ok; stayed_on_top = $stayed; note = $note })
}
Write-Host "Saved: $csv. Also fill in checklist.md in this folder."
