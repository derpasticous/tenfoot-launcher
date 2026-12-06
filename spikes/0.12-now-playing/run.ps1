# Spike 0.12: now playing (plan-amendments "Now playing", section 5).
# Lists the media sessions Windows reports (System Media Transport Controls,
# GlobalSystemMediaTransportControlsSessionManager) while the tester plays
# something in each source, one at a time, and tries play/pause on it.
# Pass: a written list of what each source reports on this Windows build,
# including "Tiny10 has no media session interface" if that is the finding.
#
#   run.cmd                 the whole spike (prompts for each source)
#   run.cmd -CheckOnly      only the prerequisite check, no media needed
#   run.cmd -Sources mpv    only some sources (brave, edge, stremio, spotify, mpv)
#   run.cmd -MpvFile <path> the video or music file mpv plays
param(
    [switch]$CheckOnly,
    [string[]]$Sources = @('brave', 'edge', 'stremio', 'spotify', 'mpv'),
    [string]$MpvFile = '',
    [string]$VideoUrl = 'https://www.youtube.com/watch?v=aqz-KE-bpKQ',
    [string]$StremioUrl = 'https://web.stremio.com/'
)

# dist\spike-0.12\ has the module in ..\common\; the repository has it in ..\common\ps\.
$module = Join-Path $PSScriptRoot '..\common\Phase0.psm1'
if (-not (Test-Path $module)) { $module = Join-Path $PSScriptRoot '..\common\ps\Phase0.psm1' }
Import-Module $module -Force
# run.cmd passes "-Sources spotify,mpv" as one string (powershell -File does not split it).
$Sources = @($Sources | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim().ToLower() } | Where-Object { $_ })
$spike = 'spike-0.12'
Write-Title 'Spike 0.12: now playing (Windows media sessions)'
$system = Show-SystemSummary

# --- Prerequisites ------------------------------------------------------------

$script:AsTaskMethod = $null
$script:ManagerType = $null
$script:PropertiesType = $null

# Returns '' when the media session interface can be used, otherwise what is missing.
function Test-MediaSessionApi {
    if ($PSVersionTable.PSEdition -eq 'Core') {
        Write-Missing 'Windows PowerShell 5.1 (PowerShell 7 cannot call the Windows media session interface)' 'Start the spike with run.cmd, which uses powershell.exe.'
        return 'powershell-core'
    }
    $build = 0
    [void][int]::TryParse([string]$system.Build, [ref]$build)
    if ($build -gt 0 -and $build -lt 17763) {
        Write-Missing "Windows 10 version 1809 or later (this is build $build; media sessions arrived in 17763)" 'Use a newer Tiny10 or Windows 10 IoT Enterprise LTSC image.'
        return 'windows-too-old'
    }
    try {
        Add-Type -AssemblyName System.Runtime.WindowsRuntime -ErrorAction Stop
        $script:AsTaskMethod = [System.WindowsRuntimeSystemExtensions].GetMethods() |
            Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } |
            Select-Object -First 1
        if (-not $script:AsTaskMethod) { throw 'AsTask not found' }
    } catch {
        Write-Missing '.NET Framework WinRT support (System.Runtime.WindowsRuntime)' 'Turn on .NET Framework 4.8 in "Turn Windows features on or off", or use an image that keeps it.'
        return 'dotnet-winrt'
    }
    $metadata = Join-Path $env:WINDIR 'System32\WinMetadata\Windows.Media.winmd'
    if (-not (Test-Path $metadata)) {
        Write-Missing "the Windows.Media metadata ($metadata)" 'This Windows build removed the media interfaces. Note it: now playing on Windows would need a per-service integration instead.'
        return 'winmd-missing'
    }
    try {
        $script:ManagerType = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
        $script:PropertiesType = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media.Control, ContentType = WindowsRuntime]
    } catch {
        Write-Missing 'the GlobalSystemMediaTransportControlsSessionManager type' 'This Windows build removed it. Note it: now playing on Windows would need a per-service integration instead.'
        return 'type-missing'
    }
    try {
        $manager = Wait-WinRt ($script:ManagerType::RequestAsync()) $script:ManagerType
        if (-not $manager) { throw 'no manager' }
        $count = @($manager.GetSessions()).Count
        Write-Ok "Media session interface works ($count session(s) right now)"
    } catch {
        Write-Missing "a working media session manager ($($_.Exception.Message))" 'The type exists but Windows refused the request. Note the message; check that the "Windows Audio" service runs and that this is a normal signed-in desktop session.'
        return 'request-failed'
    }
    return ''
}

# Waits for a WinRT IAsyncOperation and returns its result (PowerShell 5.1 has no await).
function Wait-WinRt($Operation, [Type]$ResultType, [int]$TimeoutMs = 5000) {
    $task = $script:AsTaskMethod.MakeGenericMethod($ResultType).Invoke($null, @($Operation))
    if (-not $task.Wait($TimeoutMs)) { throw 'timed out' }
    return $task.Result
}

function Get-MediaManager {
    return Wait-WinRt ($script:ManagerType::RequestAsync()) $script:ManagerType
}

# One object per session Windows reports, in its order.
function Get-MediaSessions($Manager) {
    $current = $null
    try { $current = $Manager.GetCurrentSession() } catch { }
    $list = @()
    $n = 0
    foreach ($s in @($Manager.GetSessions())) {
        $n++
        $title = ''; $artist = ''; $album = ''; $artwork = 'no'; $status = ''; $canToggle = ''
        try {
            $p = Wait-WinRt ($s.TryGetMediaPropertiesAsync()) $script:PropertiesType
            if ($p) {
                $title = $p.Title; $artist = $p.Artist; $album = $p.AlbumTitle
                if ($p.Thumbnail) { $artwork = 'yes' }
            }
        } catch { $title = "(error: $($_.Exception.Message))" }
        try {
            $info = $s.GetPlaybackInfo()
            $status = [string]$info.PlaybackStatus
            $canToggle = if ($info.Controls.IsPlayPauseToggleEnabled) { 'yes' } else { 'no' }
        } catch { $status = 'unknown' }
        $isCurrent = 'no'
        if ($current -and $current.SourceAppUserModelId -eq $s.SourceAppUserModelId) { $isCurrent = 'yes' }
        $list += [pscustomobject]@{
            No = $n; Session = $s; AppId = $s.SourceAppUserModelId; Title = $title; Artist = $artist
            Album = $album; Artwork = $artwork; Status = $status; Current = $isCurrent; CanToggle = $canToggle
        }
    }
    return ,$list
}

function Show-MediaSessions($List) {
    if ($List.Count -eq 0) { Write-Warn 'Windows reports no media session.'; return }
    foreach ($x in $List) {
        Write-Host ("  [{0}] {1}" -f $x.No, $x.AppId)
        Write-Host ("      title: {0}   artist: {1}   album: {2}" -f $x.Title, $x.Artist, $x.Album)
        Write-Host ("      artwork: {0}   status: {1}   current: {2}   play/pause offered: {3}" -f $x.Artwork, $x.Status, $x.Current, $x.CanToggle)
    }
}

$problem = Test-MediaSessionApi
if ($CheckOnly) {
    if ($problem) { Write-Host "Check only: the media session interface is NOT usable ($problem)." }
    else { Write-Host 'Check only: the media session interface is usable. Run without -CheckOnly to test the sources.' }
    if ($problem) { exit 1 } else { exit 0 }
}

$results = Get-ResultsDir $PSScriptRoot $spike
$csv = Join-Path $results 'spike-0.12.csv'
function Add-Row([string]$Source, $Session, [System.Collections.IDictionary]$Extra) {
    $row = [ordered]@{
        windows_build = $system.Build; source = $Source; session_no = ''; app_id = ''; title = ''; artist = ''
        album = ''; artwork = ''; status = ''; is_current = ''; play_pause_offered = ''; toggle_api = ''
        status_after_toggle = ''; paused_seen = ''; resumed_seen = ''; details_right = ''; note = ''
    }
    if ($Session) {
        $row.session_no = $Session.No; $row.app_id = $Session.AppId; $row.title = $Session.Title
        $row.artist = $Session.Artist; $row.album = $Session.Album; $row.artwork = $Session.Artwork
        $row.status = $Session.Status; $row.is_current = $Session.Current; $row.play_pause_offered = $Session.CanToggle
    }
    if ($Extra) { foreach ($k in $Extra.Keys) { $row[$k] = $Extra[$k] } }
    Add-ResultRow $csv $row
}

if ($problem) {
    Add-Row '(media session interface)' $null ([ordered]@{ note = "not usable: $problem" })
    Write-Host "Saved: $csv. This is the spike's answer: write it in checklist.md and RESULTS-TEMPLATE.md."
    exit 1
}
Add-Row '(media session interface)' $null ([ordered]@{ note = 'usable' })

# --- Sources --------------------------------------------------------------------

function Find-Spotify {
    $exe = Find-Program @("$env:APPDATA\Spotify\Spotify.exe", "$env:LOCALAPPDATA\Microsoft\WindowsApps\Spotify.exe") 'Spotify.exe'
    if ($exe) { return $exe }
    try { if (Get-AppxPackage -Name '*Spotify*' -ErrorAction Stop) { return 'Store app' } } catch { }
    return $null
}

function Find-Mpv {
    $exe = Find-Program @((Join-Path $PSScriptRoot 'tools\mpv\mpv.exe'), (Join-Path $PSScriptRoot '..\spike-0.11\tools\mpv\mpv.exe')) 'mpv.exe'
    if (-not $exe) { $cmd = Get-Command mpv.exe -ErrorAction SilentlyContinue; if ($cmd) { $exe = $cmd.Source } }
    return $exe
}

$chromium = Get-ChromiumBrowsers -Quiet
$spotify = Find-Spotify
$mpv = Find-Mpv
if (-not $spotify) { Write-Warn 'Spotify app not found. Install it from https://www.spotify.com/download/ to test it, or skip it.' }
if (-not $mpv) { Write-Warn "mpv not found. $(Get-InstallHint 'mpv')" }
if (-not $MpvFile) {
    $media = Join-Path $PSScriptRoot '..\spike-0.11\media'
    if (Test-Path $media) { $first = Get-ChildItem $media -File | Select-Object -First 1; if ($first) { $MpvFile = $first.FullName } }
}

# What each source is, how to start it, and a hint to spot its session's app id.
$plan = @(
    @{ Key = 'brave'; Name = 'Brave (YouTube video)'; Hint = 'brave'; Browser = 'brave'; Url = $VideoUrl },
    @{ Key = 'edge'; Name = 'Edge (YouTube video)'; Hint = 'edge'; Browser = 'edge'; Url = $VideoUrl },
    @{ Key = 'stremio'; Name = 'Stremio Web in a browser'; Hint = 'brave|edge|chrome'; Browser = ''; Url = $StremioUrl },
    @{ Key = 'spotify'; Name = 'Spotify app'; Hint = 'spotify'; Browser = $null; Url = '' },
    @{ Key = 'mpv'; Name = 'mpv'; Hint = 'mpv'; Browser = $null; Url = '' }
)

foreach ($src in $plan) {
    if ($Sources -notcontains $src.Key) { continue }
    Write-Title $src.Name
    $started = $null
    $profileDir = $null
    if ($null -ne $src.Browser) {
        $browser = $null
        if ($src.Browser) { $browser = $chromium | Where-Object { $_.Name -eq $src.Browser } | Select-Object -First 1 }
        else { $browser = $chromium | Select-Object -First 1 }
        if (-not $browser) {
            Write-Missing "$($src.Name): the browser is not installed" (Get-InstallHint $(if ($src.Browser) { $src.Browser } else { 'brave' }))
            Add-Row $src.Key $null ([ordered]@{ note = 'not installed' })
            continue
        }
        if ((Read-YesNo "Open $($browser.Name) with a test profile at $($src.Url)? (n = use your own window)") -eq 'yes') {
            $profileDir = Get-ProfileDir $spike "$($src.Key)-$($browser.Name)"
            $started = Start-BrowserApp $browser $src.Url $profileDir 'app' ''
        }
        Write-Host 'Play a video (or a film in Stremio Web) and leave it playing in a normal window.'
    } elseif ($src.Key -eq 'spotify') {
        if (-not $spotify) { Add-Row $src.Key $null ([ordered]@{ note = 'not installed' }); continue }
        Write-Host 'Start the Spotify app, sign in if needed and play a song.'
    } else {
        if (-not $mpv) { Add-Row $src.Key $null ([ordered]@{ note = 'not installed' }); continue }
        if ($MpvFile -and (Test-Path $MpvFile)) {
            $started = [pscustomobject]@{ Process = (Start-Process -FilePath $mpv -ArgumentList @('--force-window', '--loop-file=inf', "`"$MpvFile`"") -PassThru) }
            Write-Host "mpv is playing $MpvFile."
        } else {
            Write-Host "Start mpv on any video or music file (no -MpvFile given): $mpv"
        }
    }
    $go = (Read-Host 'Press Enter when it is playing, or type s to skip this source').Trim().ToLower()
    if ($go -eq 's') { Add-Row $src.Key $null ([ordered]@{ note = 'skipped by tester' }); continue }
    Start-Sleep -Seconds 2

    $manager = Get-MediaManager
    $sessions = Get-MediaSessions $manager
    Show-MediaSessions $sessions
    if ($sessions.Count -eq 0) {
        $note = Read-Note 'No session was reported. Notes'
        Add-Row $src.Key $null ([ordered]@{ note = "no session reported. $note" })
    } else {
        # The session to try play/pause on: the one whose app id fits, else ask.
        $target = @($sessions | Where-Object { $_.AppId -match $src.Hint })
        $pick = $null
        if ($target.Count -eq 1) { $pick = $target[0] }
        else {
            $answer = (Read-Host "Which number is $($src.Name)? (Enter = none of them)").Trim()
            $pick = $sessions | Where-Object { [string]$_.No -eq $answer } | Select-Object -First 1
        }
        foreach ($x in $sessions) {
            if ($pick -and $x.No -eq $pick.No) { continue }
            Add-Row $src.Key $x ([ordered]@{ note = 'other session listed at the same time' })
        }
        if (-not $pick) {
            $note = Read-Note "$($src.Name) is not in the list. Notes"
            Add-Row $src.Key $null ([ordered]@{ note = "source not in the list. $note" })
        } else {
            $right = Read-YesNo "Are the title and artist shown for [$($pick.No)] right for what is playing?"
            $api = ''; $after = ''; $paused = ''; $resumed = ''
            try {
                $ok = Wait-WinRt ($pick.Session.TryTogglePlayPauseAsync()) ([bool])
                $api = if ($ok) { 'accepted' } else { 'refused' }
                Start-Sleep -Seconds 2
                $after = [string]$pick.Session.GetPlaybackInfo().PlaybackStatus
                Write-Host "  The spike sent play/pause: Windows $api it; status is now $after."
                $paused = Read-YesNo 'Did it pause?'
                [void](Wait-WinRt ($pick.Session.TryTogglePlayPauseAsync()) ([bool]))
                Start-Sleep -Seconds 2
                $resumed = Read-YesNo 'The spike sent play/pause again. Did it play again?'
            } catch { $api = "error: $($_.Exception.Message)" }
            $note = Read-Note 'Notes'
            Add-Row $src.Key $pick ([ordered]@{
                toggle_api = $api; status_after_toggle = $after; paused_seen = $paused; resumed_seen = $resumed
                details_right = $right; note = $note
            })
        }
    }

    if ($started) {
        Write-Host 'Closing what the spike opened.'
        try { Stop-Process -Id $started.Process.Id -Force -ErrorAction SilentlyContinue } catch { }
        if ($profileDir) { Stop-ProcessesUsing $profileDir }
    } else {
        Write-Host "Stop or close $($src.Name) before the next source."
        [void](Read-Host 'Press Enter to go on')
    }
}
Write-Host "Saved: $csv. Also fill in checklist.md in this folder, then run cleanup.cmd."
