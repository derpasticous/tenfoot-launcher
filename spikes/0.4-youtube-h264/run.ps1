# Spike 0.4: YouTube on a weak processor (plan §8.1, kickoff fix 1).
# h264ify (Manifest V2) no longer loads in Chrome or Edge, so this spike tries
# the ways that might still force H.264 in late 2026, plus a baseline:
#   firefox   Firefox profile with VP9, AV1 and WebM switched off in user.js
#   brave     Brave with an MV3 port of h264ify, if one exists in the web store
#   tv        YouTube's TV interface in a Chromium app window with a TV user agent
#   vacuumtube  VacuumTube (github.com/shy1132/VacuumTube), an Electron app that
#             shows YouTube's TV interface with ad blocking; skipped if not installed
#   baseline  the default Chromium browser with nothing changed
# For each: play a 1080p video, read the codec from "Stats for nerds", and the
# script records CPU use. Pass: avc1 (H.264) at 1080p with low CPU use.
param(
    [string[]]$Candidates = @('baseline', 'firefox', 'brave', 'tv', 'vacuumtube'),
    # Where VacuumTube.exe is; the default is a guess (per-user install), needs device test.
    [string]$VacuumTubePath = (Join-Path $env:LOCALAPPDATA 'Programs\VacuumTube\VacuumTube.exe'),
    [int]$SampleSeconds = 60,
    [string]$TvUserAgent = 'Mozilla/5.0 (SMART-TV; Linux; Tizen 6.0) AppleWebKit/537.36 (KHTML, like Gecko) Version/6.0 TV Safari/537.36'
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.4'
Write-Title 'Spike 0.4: forcing H.264 on YouTube'
Show-SystemSummary | Out-Null
Test-VideoDriver | Out-Null
$results = Get-ResultsDir $PSScriptRoot $spike
$csv = Join-Path $results 'spike-0.4.csv'
$chromium = Get-ChromiumBrowsers -Quiet

function Measure-Playback([string]$Candidate, [string]$ProfileDir, $Process, [string]$CommandLine) {
    Write-Host 'Start a 1080p video now. Right-click the video > "Stats for nerds" to see the codec.'
    Read-Host 'Press Enter once the video is playing' | Out-Null
    Write-Host "Measuring CPU for $SampleSeconds seconds..."
    $ids = Get-ProcessesMatching $ProfileDir
    if ($ids.Count -eq 0) { $ids = Get-ProcessTree $Process.Id }
    $a = Get-UsageSnapshot $ids
    $machineBefore = Get-MachineCpuPercent
    Start-Sleep -Seconds $SampleSeconds
    $b = Get-UsageSnapshot (Get-ProcessesMatching $ProfileDir)
    $browserCpu = Get-CpuPercent $a $b
    $machine = Get-MachineCpuPercent
    Write-Host "  Browser CPU: $browserCpu %   Whole machine now: $machine % (before: $machineBefore %)"
    $codec = Read-Note 'Codec shown in Stats for nerds (avc1 = H.264, vp09 = VP9, av01 = AV1)'
    $resolution = Read-Note 'Current / optimal resolution shown (e.g. 1920x1080@30)'
    $dropped = Read-Note 'Dropped frames shown (e.g. 12 / 3400)'
    $smooth = Read-YesNo 'Did it look smooth?'
    $note = Read-Note 'Notes'
    Add-ResultRow $csv ([ordered]@{ candidate = $Candidate; codec = $codec; resolution = $resolution; dropped_frames = $dropped; smooth = $smooth; browser_cpu_percent = $browserCpu; machine_cpu_percent = $machine; note = $note; command_line = $CommandLine })
    Stop-ProcessesUsing $ProfileDir
    try { Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue } catch { }
}

foreach ($c in $Candidates) {
    switch ($c) {
        'baseline' {
            Write-Title 'Baseline: default browser, nothing forced'
            if ($chromium.Count -eq 0) { Write-Missing 'a Chromium browser' (Get-InstallHint 'brave'); continue }
            $profileDir = Get-ProfileDir $spike "baseline-$($chromium[0].Name)"
            $s = Start-BrowserApp $chromium[0] 'https://www.youtube.com' $profileDir 'fullscreen' ''
            Measure-Playback 'baseline' $profileDir $s.Process $s.CommandLine
        }
        'firefox' {
            Write-Title 'Firefox with VP9 and AV1 switched off'
            $ff = Find-Browser 'firefox'
            if (-not $ff) { Write-Missing 'Firefox' (Get-InstallHint 'firefox'); continue }
            $profileDir = Get-ProfileDir $spike 'firefox-h264'
            $prefs = @(
                'user_pref("media.mediasource.vp9.enabled", false);',
                'user_pref("media.av1.enabled", false);',
                'user_pref("media.mediasource.webm.enabled", false);',
                'user_pref("browser.shell.checkDefaultBrowser", false);',
                'user_pref("browser.aboutwelcome.enabled", false);'
            )
            Set-Content -Path (Join-Path $profileDir 'user.js') -Value $prefs -Encoding ASCII
            $arguments = @('-profile', "`"$profileDir`"", '-new-instance', 'https://www.youtube.com')
            $p = Start-Process -FilePath $ff -ArgumentList $arguments -PassThru
            Measure-Playback 'firefox' $profileDir $p ("`"$ff`" " + ($arguments -join ' '))
        }
        'brave' {
            Write-Title 'Brave with an MV3 port of h264ify'
            $brave = $chromium | Where-Object { $_.Name -eq 'brave' } | Select-Object -First 1
            if (-not $brave) { Write-Missing 'Brave' (Get-InstallHint 'brave'); continue }
            $profileDir = Get-ProfileDir $spike 'brave-h264ify'
            Write-Host 'A normal Brave window opens on the web store search for h264ify.'
            Write-Host 'Install a port only if it says Manifest V3 / works in current Chrome, and check its publisher and reviews.'
            Write-Host 'If there is no trustworthy MV3 port, close the window and answer "none" below.'
            $p = Start-Process -FilePath $brave.Path -ArgumentList @("--user-data-dir=`"$profileDir`"", '--no-first-run', 'https://chromewebstore.google.com/search/h264ify') -PassThru
            Wait-BrowserClosed $p
            Stop-ProcessesUsing $profileDir
            $installed = Read-Note 'Name of the extension you installed (or "none")'
            if ($installed -eq '' -or $installed -eq 'none') {
                Add-ResultRow $csv ([ordered]@{ candidate = 'brave'; codec = ''; resolution = ''; dropped_frames = ''; smooth = ''; browser_cpu_percent = ''; machine_cpu_percent = ''; note = 'no trustworthy MV3 port of h264ify found'; command_line = '' })
                continue
            }
            $s = Start-BrowserApp $brave 'https://www.youtube.com' $profileDir 'fullscreen' ''
            Measure-Playback "brave + $installed" $profileDir $s.Process $s.CommandLine
        }
        'tv' {
            Write-Title "YouTube's TV interface"
            if ($chromium.Count -eq 0) { Write-Missing 'a Chromium browser' (Get-InstallHint 'brave'); continue }
            $profileDir = Get-ProfileDir $spike "tv-$($chromium[0].Name)"
            Write-Host 'The TV interface is driven with the arrow keys and Enter. Stats for nerds may not exist there:'
            Write-Host 'if not, judge smoothness by eye and note the CPU figure.'
            $s = Start-BrowserApp $chromium[0] 'https://www.youtube.com/tv' $profileDir 'fullscreen' $TvUserAgent
            Measure-Playback 'tv' $profileDir $s.Process $s.CommandLine
        }
        'vacuumtube' {
            Write-Title 'VacuumTube (YouTube TV interface in its own Electron app)'
            if (-not (Test-Path $VacuumTubePath)) {
                Write-Missing 'VacuumTube' 'Install it from https://github.com/shy1132/VacuumTube/releases or pass -VacuumTubePath <path to VacuumTube.exe>.'
                continue
            }
            Write-Host 'Drive it with the arrow keys and Enter. If Stats for nerds is missing, judge smoothness by eye.'
            # Electron's helper processes start from the same folder, so the folder finds the whole app.
            $folder = Split-Path $VacuumTubePath -Parent
            $p = Start-Process -FilePath $VacuumTubePath -PassThru
            Measure-Playback 'vacuumtube' $folder $p ("`"$VacuumTubePath`"")
        }
        default { Write-Warn "Unknown candidate $c" }
    }
}
Write-Host "Saved: $csv"
Write-Host 'Tip: in Edge or Chrome, the page edge://gpu or chrome://gpu shows whether video decoding is hardware accelerated.'
