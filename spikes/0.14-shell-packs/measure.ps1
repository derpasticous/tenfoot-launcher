# Spike 0.14: memory and start of tenfoot.exe with a shell pack against the
# built-in shell. Offline (--sample), windowed 1280x720, software renderer.
# Each run: start, time until the window exists, wait 10 s, read the working
# set and private bytes, close it. Results are appended to results/memory.txt
# after every run. Optional -Weak: 2 cores by affinity at below-normal
# priority (a rough weak-device stand-in; NOT the Wyse).
#
#   powershell -File spikes\0.14-shell-packs\measure.ps1 -Exe target\release\tenfoot.exe [-Weak] [-Runs 3]

param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [switch]$Weak,
    [int]$Runs = 3
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here 'results\memory.txt'
New-Item -ItemType Directory -Force (Join-Path $here 'results') | Out-Null
$exePath = (Resolve-Path $Exe).Path
$env:TV_LAUNCHER_WINDOWED = '1'
$env:TV_LAUNCHER_CONFIG = Join-Path $env:TEMP 'tenfoot-spike-0.14-config'

$cases = @(
    @{ Name = 'built-in living-room'; Args = @('--sample') },
    @{ Name = 'pack living-room'; Args = @('--sample', '--shell-pack', (Join-Path $here 'packs\living-room')) },
    @{ Name = 'pack tall-list'; Args = @('--sample', '--shell-pack', (Join-Path $here 'packs\tall-list')) }
)
$label = if ($Weak) { '2 cores (affinity 0x3), below-normal priority: NOT the Wyse' } else { 'all cores, normal priority' }
Add-Content $out ("`n## {0} - {1} - {2}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm'), (Split-Path $exePath -Leaf), $label)

foreach ($case in $cases) {
    for ($i = 1; $i -le $Runs; $i++) {
        $log = Join-Path $env:TEMP ("tenfoot-0.14-{0}.txt" -f [guid]::NewGuid())
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Process -FilePath $exePath -ArgumentList $case.Args -PassThru -RedirectStandardOutput $log
        if ($Weak) {
            $p.ProcessorAffinity = [IntPtr]3
            $p.PriorityClass = 'BelowNormal'
        }
        $shown = $null
        while ($watch.ElapsedMilliseconds -lt 15000) {
            $p.Refresh()
            if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $shown = $watch.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 10
        }
        Start-Sleep -Seconds 10
        $p.Refresh()
        $ws = [math]::Round($p.WorkingSet64 / 1MB, 1)
        $priv = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        Stop-Process -Id $p.Id -Force
        $p.WaitForExit()
        $timing = (Get-Content $log -ErrorAction SilentlyContinue | Where-Object { $_ -like 'TIMING*' }) -join ' '
        Remove-Item $log -ErrorAction SilentlyContinue
        $line = "{0}, run {1}: window after {2} ms, working set {3} MB, private {4} MB {5}" -f $case.Name, $i, $shown, $ws, $priv, $timing
        Add-Content $out $line
        Write-Output $line
    }
}
