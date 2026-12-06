# Spike 0.11: local playback with mpv (plan §8.1, §4.11b).
# Plays each test file full screen with --hwdec=auto-safe, asks mpv through its
# control pipe which decoder it uses and how many frames it dropped, and
# records CPU use. Pass: both results written down (H.264 smooth with hardware
# decoding; whether VP9 or HEVC is still watchable on the processor).
param(
    [string[]]$Files = @(),     # video files; default: everything in .\media
    [int]$Seconds = 60,
    [string]$Mpv = ''
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.11'
Write-Title 'Spike 0.11: local playback with mpv'
Show-SystemSummary | Out-Null
Test-VideoDriver | Out-Null

if (-not $Mpv) {
    $Mpv = Find-Program @((Join-Path $PSScriptRoot 'tools\mpv\mpv.exe'), (Join-Path $PSScriptRoot 'tools\mpv.exe')) 'mpv.exe'
    if (-not $Mpv) { $cmd = Get-Command mpv.exe -ErrorAction SilentlyContinue; if ($cmd) { $Mpv = $cmd.Source } }
}
if (-not $Mpv -or -not (Test-Path $Mpv)) { Write-Missing 'mpv' (Get-InstallHint 'mpv'); exit 1 }
Write-Ok "mpv: $Mpv"

if ($Files.Count -eq 0) {
    $media = Join-Path $PSScriptRoot 'media'
    if (Test-Path $media) { $Files = @(Get-ChildItem $media -File | Select-Object -ExpandProperty FullName) }
}
if ($Files.Count -eq 0) {
    Write-Missing 'test videos' 'Put a 1080p H.264 file and a 1080p VP9 or HEVC file in the media folder next to this script (or pass -Files). "npm run dist -- -TestMedia" on the laptop makes them with ffmpeg.'
    exit 1
}

$results = Get-ResultsDir $PSScriptRoot $spike
$csv = Join-Path $results 'spike-0.11.csv'
$pipeName = 'phase0-mpv'

function Get-MpvProperty([string]$Name) {
    $client = New-Object System.IO.Pipes.NamedPipeClientStream('.', $pipeName, [System.IO.Pipes.PipeDirection]::InOut)
    try {
        $client.Connect(2000)
        $writer = New-Object System.IO.StreamWriter($client)
        $reader = New-Object System.IO.StreamReader($client)
        $writer.AutoFlush = $true
        $writer.WriteLine((@{ command = @('get_property', $Name); request_id = 1 } | ConvertTo-Json -Compress))
        for ($i = 0; $i -lt 20; $i++) {
            $line = $reader.ReadLine()
            if (-not $line) { break }
            $msg = $line | ConvertFrom-Json
            if ($msg.PSObject.Properties['request_id'] -and $msg.request_id -eq 1) {
                if ($msg.error -eq 'success') { return $msg.data } else { return "($($msg.error))" }
            }
        }
    } catch { return '(no answer)' } finally { $client.Dispose() }
    return '(no answer)'
}

foreach ($file in $Files) {
    Write-Title (Split-Path $file -Leaf)
    $arguments = @('--fullscreen', '--hwdec=auto-safe', "--input-ipc-server=\\.\pipe\$pipeName", "--length=$Seconds", '--force-window=yes', "`"$file`"")
    $p = Start-Process -FilePath $Mpv -ArgumentList $arguments -PassThru
    Start-Sleep -Seconds 5
    $a = Get-UsageSnapshot @($p.Id)
    Start-Sleep -Seconds ([math]::Max(5, $Seconds - 15))
    $b = Get-UsageSnapshot @($p.Id)
    $row = [ordered]@{
        file = Split-Path $file -Leaf
        codec = Get-MpvProperty 'video-codec'
        width = Get-MpvProperty 'width'
        height = Get-MpvProperty 'height'
        hwdec_current = Get-MpvProperty 'hwdec-current'
        frame_drop_count = Get-MpvProperty 'frame-drop-count'
        decoder_frame_drop_count = Get-MpvProperty 'decoder-frame-drop-count'
        mpv_cpu_percent = Get-CpuPercent $a $b
    }
    $p.WaitForExit(30000) | Out-Null
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    foreach ($k in $row.Keys) { Write-Host ("  {0,-26} {1}" -f $k, $row[$k]) }
    $row['watchable'] = Read-YesNo 'Was it watchable (smooth enough to enjoy)?'
    $row['note'] = Read-Note 'Notes'
    Add-ResultRow $csv $row
}
Write-Host "Saved: $csv"
Write-Host 'hwdec_current shows "no" when the processor decodes; d3d11va or dxva2 means the graphics chip does.'
