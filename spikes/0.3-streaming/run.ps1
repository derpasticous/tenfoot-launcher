# Spike 0.3: streaming services (plan §8.1).
# Opens each service full screen in its own browser profile, records the
# browser's memory and CPU every 30 seconds while you watch, then asks how it
# played. Pass: 15 minutes at 1080p without dropped frames; Stremio shows its
# service as online.
param(
    [string]$Browser = '',          # edge, chrome or brave; default: first installed
    [int]$Minutes = 15,
    [string[]]$Services = @('roku', 'youtube', 'stremio')
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.3'
Write-Title 'Spike 0.3: streaming services'
Show-SystemSummary | Out-Null
Test-VideoDriver | Out-Null
Test-MediaFoundation | Out-Null
$browsers = Get-ChromiumBrowsers
if ($browsers.Count -eq 0) { exit 1 }
$b = $browsers[0]
if ($Browser) {
    $b = $browsers | Where-Object { $_.Name -eq $Browser } | Select-Object -First 1
    if (-not $b) { Write-Missing $Browser (Get-InstallHint $Browser); exit 1 }
}
Write-Host "Using $($b.Name). Pass -Browser to choose another."

$catalogue = @{
    'roku'    = @{ Name = 'The Roku Channel'; Url = 'https://therokuchannel.roku.com' }
    'youtube' = @{ Name = 'YouTube'; Url = 'https://www.youtube.com' }
    'stremio' = @{ Name = 'Stremio Web'; Url = 'https://web.stremio.com' }
}
$results = Get-ResultsDir $PSScriptRoot $spike
$samplesCsv = Join-Path $results 'spike-0.3-samples.csv'
$summaryCsv = Join-Path $results 'spike-0.3-summary.csv'

function Start-StremioService {
    $candidates = @(
        "$env:LOCALAPPDATA\Programs\StremioService\stremio-service.exe",
        "$env:LOCALAPPDATA\Programs\stremio-service\stremio-service.exe",
        "$env:ProgramFiles\Stremio Service\stremio-service.exe",
        "${env:ProgramFiles(x86)}\Stremio Service\stremio-service.exe"
    )
    $exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $exe) {
        $exe = Get-ChildItem -Path $env:LOCALAPPDATA, $env:ProgramFiles -Filter 'stremio-service.exe' -Recurse -Depth 3 -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $exe) { Write-Missing 'Stremio Service' (Get-InstallHint 'stremio'); return $false }
    if (-not (Get-Process -Name 'stremio-service' -ErrorAction SilentlyContinue)) {
        Start-Process -FilePath $exe | Out-Null
        Start-Sleep -Seconds 5
    }
    Write-Ok "Stremio Service running ($exe)"
    return $true
}

foreach ($key in $Services) {
    if (-not $catalogue.ContainsKey($key)) { Write-Warn "Unknown service $key"; continue }
    $svc = $catalogue[$key]
    Write-Title $svc.Name
    if ($key -eq 'stremio') { Start-StremioService | Out-Null }
    $profileDir = Get-ProfileDir $spike "$key-$($b.Name)"
    Write-Host "Sign in if needed, start a film or video at 1080p, and let it play. Close the window (Alt+F4) after $Minutes minutes or when you are done."
    $started = Start-BrowserApp $b $svc.Url $profileDir 'fullscreen' ''
    $peakMB = 0
    $end = (Get-Date).AddMinutes($Minutes + 30)
    $previous = $null
    while ((Get-Date) -lt $end) {
        Start-Sleep -Seconds 30
        $ids = Get-ProcessesMatching $profileDir
        if ($ids.Count -eq 0) { $ids = Get-ProcessTree $started.Process.Id }
        $snap = Get-UsageSnapshot $ids
        if ($snap.Alive -eq 0) { break }
        $cpu = if ($previous) { Get-CpuPercent $previous $snap } else { '' }
        $previous = $snap
        if ($snap.PrivateMB -gt $peakMB) { $peakMB = $snap.PrivateMB }
        Write-Host ("  {0:HH:mm:ss}  memory {1} MB private, {2} MB working set, CPU {3} %" -f $snap.Time, $snap.PrivateMB, $snap.WorkingSetMB, $cpu)
        Add-ResultRow $samplesCsv ([ordered]@{ service = $key; browser = $b.Name; private_mb = $snap.PrivateMB; working_set_mb = $snap.WorkingSetMB; cpu_percent = $cpu; processes = $snap.Alive })
        # Stop when the window is gone (the browser may linger in the background).
        $started.Process.Refresh()
        if ($started.Process.HasExited -or $started.Process.MainWindowHandle -eq [IntPtr]::Zero) { break }
    }
    Stop-ProcessesUsing $profileDir
    $played = Read-YesNo "Did $($svc.Name) play for $Minutes minutes without stutter or dropped frames?"
    $resolution = Read-Note 'Resolution shown (e.g. 1080p, 720p)'
    $online = ''
    if ($key -eq 'stremio') { $online = Read-YesNo 'Did Stremio Web show the streaming service as online?' }
    $note = Read-Note 'Notes (errors, DRM messages, quality)'
    Add-ResultRow $summaryCsv ([ordered]@{ service = $key; browser = $b.Name; played_ok = $played; resolution = $resolution; stremio_online = $online; peak_private_mb = $peakMB; note = $note; command_line = $started.CommandLine })
}
Write-Host "Saved: $samplesCsv and $summaryCsv"
Write-Host 'Run cleanup.cmd afterwards to delete the test profiles (they hold your logins).'
