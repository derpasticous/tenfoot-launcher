# Spike 0.11, unattended: plays every clip in a folder with mpv and writes down
# how well each one played. Nobody has to answer anything, and the results file
# is written after every clip, so a crash or a power cut loses one clip.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File stress.ps1 -Mpv C:\kit\mpv\mpv.exe -Media C:\kit\clips
#
# -Match '1080p AVC'  only clips whose name contains this text
# -Software           decode on the processor only, to compare with the graphics chip
# -VideoOut null      no window (checks the script; says nothing about smoothness)
# -Options '--profile=fast'  more mpv options, separated by spaces
# -First 3           the number on the first clip (otherwise it goes on from the results file)
# -Name 'mpv B'      shown after the clip's number, to tell settings apart
# -Sound             plays the sound too (muted otherwise)
# Needs: stress.lua beside this file. Installs nothing and changes no setting.
param(
    [Parameter(Mandatory = $true)][string]$Mpv,
    [Parameter(Mandatory = $true)][string[]]$Media,
    [string]$Match = '',
    [int]$Seconds = 20,
    [switch]$Software,
    [string]$VideoOut = '',
    [string]$Options = '',
    [int]$First = 0,
    [string]$Name = 'mpv',
    [switch]$Sound,
    [string]$Results = ''
)
$ErrorActionPreference = 'Stop'
$lua = Join-Path $PSScriptRoot 'stress.lua'
foreach ($need in @($Mpv, $lua) + $Media) {
    if (-not (Test-Path -LiteralPath $need)) { Write-Host "MISSING: $need  How to fix: copy the whole test kit, or correct the path."; exit 1 }
}
$clips = @(Get-ChildItem -LiteralPath $Media -Filter *.mp4 -File | Where-Object { $_.Name.IndexOf($Match, [StringComparison]::OrdinalIgnoreCase) -ge 0 } | Sort-Object Name)
if ($clips.Count -eq 0) { Write-Host "MISSING: clips matching '$Match'  How to fix: check -Media and -Match."; exit 1 }
$mode = if ($Software) { 'processor' } else { 'graphics' }
if (-not $Results) { $Results = Join-Path $PSScriptRoot ("stress-{0}-{1}-{2}.csv" -f $env:COMPUTERNAME, $mode, (Get-Date -Format 'yyyyMMdd-HHmm')) }
$live = [IO.Path]::ChangeExtension([IO.Path]::GetFullPath($Results), 'log')   # one line a second while a clip plays
$hwdec = if ($Software) { 'no' } else { 'auto-safe' }
$out = Join-Path ([IO.Path]::GetTempPath()) ("tenfoot-stress-{0}.json" -f $PID)
$cores = [Environment]::ProcessorCount
$number = 0
# Clip numbers go on across runs into the same results file.
$before = if ($First) { $First - 1 } elseif (Test-Path -LiteralPath $Results) { @(Import-Csv -LiteralPath $Results).Count } else { 0 }
foreach ($clip in $clips) {
    $number++
    Remove-Item -LiteralPath $out -ErrorAction SilentlyContinue
    $arguments = @('--no-config', '--fullscreen', $(if ($Sound) { '--audio=auto' } else { '--no-audio' }), '--ytdl=no', '--idle=no', '--keep-open=no', "--length=$Seconds", "--hwdec=$hwdec",
        "--script=`"$lua`"", "--script-opts=`"stress-out=$out,stress-log=$live,stress-number=$($before + $number),stress-name=$Name`"")
    if ($VideoOut) { $arguments += "--vo=$VideoOut" }
    if ($Options) { $arguments += $Options.Split(' ') }
    $arguments += "`"$($clip.FullName)`""
    $p = Start-Process -FilePath $Mpv -ArgumentList $arguments -PassThru
    $null = $p.Handle      # keeps the processor time readable after it ends
    $peak = 0
    $deadline = (Get-Date).AddSeconds($Seconds * 3 + 20)
    while (-not $p.WaitForExit(500)) {
        try { $p.Refresh(); $peak = [math]::Max($peak, $p.WorkingSet64) } catch { $null = $_ }
        if ((Get-Date) -gt $deadline) { $p.Kill(); $p.WaitForExit(); break }
    }
    $ran = ($p.ExitTime - $p.StartTime).TotalSeconds
    $cpu = [math]::Round(100 * $p.TotalProcessorTime.TotalSeconds / $ran / $cores, 1)
    $m = $null
    if (Test-Path -LiteralPath $out) { $text = Get-Content -LiteralPath $out -Raw; if ($text) { $m = $text | ConvertFrom-Json } }
    $row = [ordered]@{ number = $before + $number; clip = $clip.Name; verdict = 'DID NOT PLAY'; droppedPercent = ''; speedPercent = ''; hwdec = ''; cpuPercent = $cpu; memoryMB = [math]::Round($peak / 1MB)
        codec = ''; pixel = ''; width = ''; height = ''; fps = ''; screenHz = ''; late = ''; decoder = ''; exitCode = $p.ExitCode; options = $Options }
    if ($m -and $m.seconds -gt 0 -and $m.wall -gt 0) {
        $frames = $m.seconds * $m.fps
        $dropped = [math]::Round(100 * ($m.late + $m.decoder) / $frames, 2)
        $speed = [math]::Round(100 * $m.seconds / $m.wall, 1)
        $row.droppedPercent = $dropped; $row.speedPercent = $speed
        foreach ($k in 'hwdec', 'codec', 'pixel', 'width', 'height', 'fps', 'screenHz', 'late', 'decoder') { $row[$k] = $m.$k }
        $row.verdict = if ($dropped -le 0.5 -and $speed -ge 98) { 'SMOOTH' } elseif ($dropped -le 3 -and $speed -ge 95) { 'SMALL STUTTERS' } else { 'NOT WATCHABLE' }
    }
    [pscustomobject]$row | Export-Csv -LiteralPath $Results -Append -NoTypeInformation -Encoding UTF8
    Write-Host ("clip {0} of {1}  {2,-15} {3,6}% dropped  {4,5}% processor  {5,-12} {6}" -f ($before + $number), ($before + $clips.Count), $row.verdict, $row.droppedPercent, $cpu, $row.hwdec, $clip.Name)
}
Remove-Item -LiteralPath $out -ErrorAction SilentlyContinue
Write-Host "Saved: $Results and $live"
