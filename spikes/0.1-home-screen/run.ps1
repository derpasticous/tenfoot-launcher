# Spike 0.1: home screen in WebView2 (plan §8.1).
# Starts the spike window full screen, lets it tour every tile in full mode and
# in Lite mode, then measures idle CPU and memory of the window and its webview
# processes. Pass: focus moves under 300 ms without stutter, idle CPU under 5 %,
# memory under 150 MB.
param(
    [int]$IdleSeconds = 60,
    [switch]$Interactive,  # open the window without the automatic tour
    [ValidateSet('calm', 'console', 'desktop', 'sunset')][string]$Theme = 'calm'
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.1'
Write-Title 'Spike 0.1: home screen in WebView2'
Show-SystemSummary | Out-Null

$ok = Test-WebView2
Test-VideoDriver | Out-Null
$exe = Find-SpikeExe $PSScriptRoot 'spike-home-screen.exe'
if (-not $ok -or -not $exe) { exit 1 }

$results = Get-ResultsDir $PSScriptRoot $spike
$log = Join-Path $results 'spike-0.1.jsonl'
$csv = Join-Path $results 'spike-0.1-usage.csv'
$env:SPIKE_LOG = $log
$env:SPIKE_THEME = $Theme
Write-Host "Theme: $Theme (pass -Theme console, desktop or sunset to measure another; H switches themes in the window)."
if ($Interactive) {
    Remove-Item Env:SPIKE_AUTOTOUR -ErrorAction SilentlyContinue
    Write-Host 'Interactive mode: arrow keys, L Lite mode, G layout, H theme, T tour, Alt+F4 to close.'
    $p = Start-Process -FilePath $exe -PassThru
    $p.WaitForExit()
    exit 0
}
$env:SPIKE_AUTOTOUR = '1'

$before = if (Test-Path $log) { (Get-Content $log).Count } else { 0 }
Write-Host 'Starting the spike window. It tours every tile four times (grid and rows layout, each full then Lite). Do not touch anything.'
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 3

$deadline = (Get-Date).AddMinutes(5)
$done = $false
while ((Get-Date) -lt $deadline -and -not $p.HasExited) {
    Start-Sleep -Seconds 2
    if (Test-Path $log) {
        $new = Get-Content $log | Select-Object -Skip $before
        if ($new -match 'tour-complete') { $done = $true; break }
    }
}
if (-not $done) {
    Write-Warn 'The tour did not finish within 5 minutes (or the window closed). Results so far are in the log.'
}

Write-Host "Measuring idle use for $IdleSeconds seconds..."
$ids = Get-ProcessTree $p.Id
$start = Get-UsageSnapshot $ids
$peakMB = $start.PrivateMB
for ($i = 0; $i -lt $IdleSeconds; $i += 5) {
    Start-Sleep -Seconds 5
    $snap = Get-UsageSnapshot (Get-ProcessTree $p.Id)
    if ($snap.PrivateMB -gt $peakMB) { $peakMB = $snap.PrivateMB }
}
$end = Get-UsageSnapshot (Get-ProcessTree $p.Id)
$idleCpu = Get-CpuPercent $start $end
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue

$tours = @()
if (Test-Path $log) {
    $tours = Get-Content $log | Select-Object -Skip $before | Where-Object { $_ -match '"type":"tour"' } | ForEach-Object { $_ | ConvertFrom-Json }
}
Write-Title 'Spike 0.1 results'
foreach ($t in $tours) {
    $verdict = if ($t.max -lt 300) { 'under 300 ms' } else { 'OVER 300 ms' }
    Write-Host ("{0,-5} {1,-5} moves {2}  p50 {3:N0} ms  p95 {4:N0} ms  max {5:N0} ms ({6})  worst frame {7:N0} ms  dropped frames {8}" -f $t.layout, $t.mode, $t.moves, $t.p50, $t.p95, $t.max, $verdict, $t.worstFrame, $t.dropped)
}
$cpuVerdict = if ($idleCpu -lt 5) { 'pass' } else { 'FAIL' }
$memVerdict = if ($end.PrivateMB -lt 150) { 'pass' } else { 'FAIL' }
Write-Host "Idle CPU: $idleCpu % ($cpuVerdict, limit 5 %)"
Write-Host "Memory (private, window + webview): $($end.PrivateMB) MB, peak $peakMB MB ($memVerdict, limit 150 MB); working set $($end.WorkingSetMB) MB"
Write-Host 'Also write down: did you see any stutter with your own eyes, in full mode and in Lite mode?'

Add-ResultRow $csv ([ordered]@{
    idle_cpu_percent = $idleCpu; private_mb = $end.PrivateMB; peak_private_mb = $peakMB; working_set_mb = $end.WorkingSetMB
    processes = $end.Alive; tour_finished = $done; graphics = (Get-VideoAdapterName); webview2 = (Get-WebView2Version)
})
Write-Host "Saved: $log and $csv"
