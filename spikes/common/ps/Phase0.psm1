# Shared helpers for the Phase 0 run scripts on the Wyse 5020.
#
# Written for Windows PowerShell 5.1, which Tiny10 and Windows 10 ship, so no
# PowerShell 7 syntax (no ternary, no ??). Everything that might be missing on a
# stripped-down Windows build is checked, and a missing piece is reported with
# what to install, never as a crash.

Set-StrictMode -Version 2.0

$script:SpikeDataRoot = Join-Path $env:LOCALAPPDATA 'tv-launcher-spikes'

$script:InstallHints = @{
    'webview2' = 'Install the Microsoft Edge WebView2 Runtime (Evergreen Standalone Installer, x64) from https://developer.microsoft.com/microsoft-edge/webview2/ . Copy the installer by USB if the Wyse has no browser.'
    'edge'     = 'Install Microsoft Edge from https://www.microsoft.com/edge/download , or let Brave or Chrome stand in (the spike does this by itself).'
    'brave'    = 'Install Brave from https://brave.com/download/ (the offline installer works without a browser on the Wyse).'
    'chrome'   = 'Install Google Chrome from https://www.google.com/chrome/ (use the "alternate installer" for offline setup).'
    'firefox'  = 'Install Firefox from https://www.mozilla.org/firefox/new/ (the full installer works offline).'
    'mpv'      = 'Download an mpv build for Windows (see https://mpv.io/installation/), unzip it and put mpv.exe in this spike folder under tools\mpv\ , or pass -Mpv <path>.'
    'stremio'  = 'Install Stremio Service from https://www.stremio.com/downloads (choose "Stremio Service").'
    'mediafoundation' = 'Windows Media Foundation is missing (stripped from this Windows build). Protected video in Edge needs it: add the Media Feature Pack in Settings > Apps > Optional features, or use a Windows build that keeps it.'
    'videodriver' = 'Windows is using the Microsoft Basic Display Adapter, so there is no hardware video decoding. Install the AMD graphics driver for the Radeon HD 8330E (AMD legacy driver for Radeon HD 8000 series APUs) and run the spike again.'
}

function Write-Title([string]$Text) {
    Write-Host ''
    Write-Host ('=' * 70)
    Write-Host $Text
    Write-Host ('=' * 70)
}

function Write-Missing([string]$What, [string]$HowToFix) {
    Write-Host ''
    Write-Host "MISSING: $What" -ForegroundColor Yellow
    Write-Host "  How to fix: $HowToFix" -ForegroundColor Yellow
    Write-Host ''
}

function Write-Ok([string]$Text) {
    Write-Host "  ok   $Text" -ForegroundColor Green
}

function Write-Warn([string]$Text) {
    Write-Host "  warn $Text" -ForegroundColor Yellow
}

function Get-InstallHint([string]$Name) {
    if ($script:InstallHints.ContainsKey($Name)) { return $script:InstallHints[$Name] }
    return "Install $Name and run the spike again."
}

# --- System facts -----------------------------------------------------------

function Get-SystemSummary {
    $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction SilentlyContinue
    $product = ''; $edition = ''; $display = ''; $build = ''
    if ($cv) {
        if ($cv.PSObject.Properties['ProductName']) { $product = $cv.ProductName }
        if ($cv.PSObject.Properties['EditionID']) { $edition = $cv.EditionID }
        if ($cv.PSObject.Properties['DisplayVersion']) { $display = $cv.DisplayVersion }
        if ($cv.PSObject.Properties['CurrentBuild']) { $build = $cv.CurrentBuild }
    }
    $ramGB = ''
    try {
        $cs = Get-CimInstance Win32_ComputerSystem -ErrorAction Stop
        $ramGB = [math]::Round($cs.TotalPhysicalMemory / 1GB, 1)
    } catch { $ramGB = 'unknown (WMI unavailable)' }
    $freeGB = ''
    try {
        $drive = Get-PSDrive -Name C -ErrorAction Stop
        $freeGB = [math]::Round($drive.Free / 1GB, 1)
    } catch { $freeGB = 'unknown' }
    [pscustomobject]@{
        Product = $product; Edition = $edition; Version = $display; Build = $build
        RamGB = $ramGB; FreeDiskGB = $freeGB; PowerShell = $PSVersionTable.PSVersion.ToString()
    }
}

function Show-SystemSummary {
    $s = Get-SystemSummary
    Write-Host "Windows: $($s.Product) ($($s.Edition)) $($s.Version) build $($s.Build)"
    Write-Host "Memory: $($s.RamGB) GB   Free on C: $($s.FreeDiskGB) GB   PowerShell $($s.PowerShell)"
    return $s
}

function Test-FreeSpace([int]$NeededMB) {
    try {
        $free = (Get-PSDrive -Name C -ErrorAction Stop).Free / 1MB
        if ($free -lt $NeededMB) {
            Write-Missing "free space on C: (about $NeededMB MB needed, $([int]$free) MB free)" 'Run cleanup.cmd in the spike folders you have finished with, then try again.'
            return $false
        }
    } catch { }
    return $true
}

function Get-WebView2Version {
    $guid = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    $keys = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$guid",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$guid",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$guid"
    )
    foreach ($key in $keys) {
        $item = Get-ItemProperty $key -ErrorAction SilentlyContinue
        if ($item -and $item.PSObject.Properties['pv'] -and $item.pv -and $item.pv -ne '0.0.0.0') { return $item.pv }
    }
    return $null
}

function Test-WebView2 {
    $v = Get-WebView2Version
    if ($v) { Write-Ok "WebView2 Runtime $v"; return $true }
    Write-Missing 'Microsoft Edge WebView2 Runtime (the launcher screen draws with it)' (Get-InstallHint 'webview2')
    return $false
}

function Test-MediaFoundation {
    if (Test-Path (Join-Path $env:WINDIR 'System32\mfplat.dll')) { Write-Ok 'Media Foundation present'; return $true }
    Write-Missing 'Windows Media Foundation (mfplat.dll)' (Get-InstallHint 'mediafoundation')
    return $false
}

function Get-VideoAdapterName {
    try {
        return ((Get-CimInstance Win32_VideoController -ErrorAction Stop | Select-Object -ExpandProperty Name) -join '; ')
    } catch {
        try { return ((Get-WmiObject Win32_VideoController -ErrorAction Stop | Select-Object -ExpandProperty Name) -join '; ') }
        catch { return 'unknown (WMI unavailable)' }
    }
}

function Test-VideoDriver {
    $name = Get-VideoAdapterName
    if ($name -match 'Basic Display|Basic Render') {
        Write-Missing "a real graphics driver (found: $name)" (Get-InstallHint 'videodriver')
        return $name
    }
    Write-Ok "Graphics: $name"
    return $name
}

# --- Browsers -----------------------------------------------------------------

function Find-Program([string[]]$Candidates, [string]$AppPathsName) {
    foreach ($c in $Candidates) {
        if ($c -and (Test-Path $c)) { return $c }
    }
    if ($AppPathsName) {
        foreach ($hive in 'HKLM:', 'HKCU:') {
            $key = "$hive\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\$AppPathsName"
            $item = Get-ItemProperty $key -ErrorAction SilentlyContinue
            if ($item -and $item.PSObject.Properties['(default)'] -and (Test-Path $item.'(default)')) { return $item.'(default)' }
        }
    }
    return $null
}

function Find-Browser([string]$Name) {
    $pf = $env:ProgramFiles
    $pf86 = ${env:ProgramFiles(x86)}
    $local = $env:LOCALAPPDATA
    switch ($Name) {
        'edge' { return Find-Program @("$pf86\Microsoft\Edge\Application\msedge.exe", "$pf\Microsoft\Edge\Application\msedge.exe") 'msedge.exe' }
        'brave' { return Find-Program @("$pf\BraveSoftware\Brave-Browser\Application\brave.exe", "$pf86\BraveSoftware\Brave-Browser\Application\brave.exe", "$local\BraveSoftware\Brave-Browser\Application\brave.exe") 'brave.exe' }
        'chrome' { return Find-Program @("$pf\Google\Chrome\Application\chrome.exe", "$pf86\Google\Chrome\Application\chrome.exe", "$local\Google\Chrome\Application\chrome.exe") 'chrome.exe' }
        'firefox' { return Find-Program @("$pf\Mozilla Firefox\firefox.exe", "$pf86\Mozilla Firefox\firefox.exe") 'firefox.exe' }
    }
    return $null
}

# Chromium-based browsers that are installed, in the plan's order of preference.
# A missing Edge is reported, not treated as a failure: Brave or Chrome stand in.
function Get-ChromiumBrowsers([switch]$Quiet) {
    $found = @()
    foreach ($name in 'edge', 'chrome', 'brave') {
        $path = Find-Browser $name
        if ($path) {
            $found += [pscustomobject]@{ Name = $name; Path = $path }
            if (-not $Quiet) { Write-Ok "$name : $path" }
        } elseif (-not $Quiet) {
            Write-Warn "$name not installed. $(Get-InstallHint $name)"
        }
    }
    if ($found.Count -eq 0) {
        Write-Missing 'a Chromium-based browser (Edge, Chrome or Brave)' (Get-InstallHint 'brave')
    }
    return ,$found
}

function Get-SpikeDataDir([string]$Spike) {
    $dir = Join-Path $script:SpikeDataRoot $Spike
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    return $dir
}

function Get-ProfileDir([string]$Spike, [string]$App) {
    $dir = Join-Path (Get-SpikeDataDir $Spike) "profiles\$App"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    return $dir
}

# Builds the browser command line of plan §4.3. Mode: app, fullscreen or kiosk.
function Get-BrowserArguments([string]$Browser, [string]$Url, [string]$ProfileDir, [string]$Mode, [string]$UserAgent) {
    $a = @("--user-data-dir=`"$ProfileDir`"", '--no-first-run', '--no-default-browser-check', '--window-size=1920,1080')
    switch ($Mode) {
        'kiosk' {
            $a += '--kiosk'
            if ($Browser -eq 'edge') { $a += '--edge-kiosk-type=fullscreen' }
            $a += $Url
        }
        'fullscreen' { $a += "--app=$Url"; $a += '--start-fullscreen' }
        default { $a += "--app=$Url" }
    }
    if ($UserAgent) { $a += "--user-agent=`"$UserAgent`"" }
    return ,$a
}

function Start-BrowserApp($Browser, [string]$Url, [string]$ProfileDir, [string]$Mode, [string]$UserAgent) {
    $arguments = Get-BrowserArguments $Browser.Name $Url $ProfileDir $Mode $UserAgent
    $commandLine = "`"$($Browser.Path)`" " + ($arguments -join ' ')
    $process = Start-Process -FilePath $Browser.Path -ArgumentList $arguments -PassThru
    return [pscustomobject]@{ Process = $process; CommandLine = $commandLine }
}

# Waits until the browser's window has been closed (the browser process may
# stay alive in the background, so a missing window counts as closed).
function Wait-BrowserClosed($Process, [int]$TimeoutSeconds = 3600) {
    $seenWindow = $false
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        try { $Process.Refresh() } catch { return }
        if ($Process.HasExited) { return }
        if ($Process.MainWindowHandle -ne [IntPtr]::Zero) { $seenWindow = $true }
        elseif ($seenWindow) { return }
    }
}

# Ends every process whose command line mentions the folder (a browser profile).
function Stop-ProcessesUsing([string]$Folder) {
    try {
        Get-CimInstance Win32_Process -ErrorAction Stop |
            Where-Object { $_.CommandLine -and $_.CommandLine.Contains($Folder) } |
            ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    } catch { }
}

# --- Measurements -----------------------------------------------------------

# Process ids of a process and all its descendants (needs WMI; falls back to the
# process alone).
function Get-ProcessTree([int]$RootId) {
    try {
        $all = Get-CimInstance Win32_Process -ErrorAction Stop | Select-Object ProcessId, ParentProcessId
    } catch { return @($RootId) }
    $ids = New-Object System.Collections.Generic.List[int]
    $ids.Add($RootId)
    $added = $true
    while ($added) {
        $added = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and -not $ids.Contains([int]$p.ProcessId)) {
                $ids.Add([int]$p.ProcessId); $added = $true
            }
        }
    }
    return $ids.ToArray()
}

# Process ids whose command line mentions the given text (needs WMI).
function Get-ProcessesMatching([string]$Text) {
    try {
        return @(Get-CimInstance Win32_Process -ErrorAction Stop |
            Where-Object { $_.CommandLine -and $_.CommandLine.Contains($Text) } |
            ForEach-Object { [int]$_.ProcessId })
    } catch { return @() }
}

# A snapshot of total CPU time and memory of a set of processes.
function Get-UsageSnapshot([int[]]$Ids) {
    $cpu = 0.0; $ws = 0; $private = 0; $alive = 0
    foreach ($id in $Ids) {
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) {
            $alive++
            try { $cpu += $p.TotalProcessorTime.TotalSeconds } catch { }
            $ws += $p.WorkingSet64
            $private += $p.PrivateMemorySize64
        }
    }
    [pscustomobject]@{ Time = Get-Date; CpuSeconds = $cpu; WorkingSetMB = [math]::Round($ws / 1MB, 1); PrivateMB = [math]::Round($private / 1MB, 1); Alive = $alive }
}

# CPU use in percent of the whole machine between two snapshots.
function Get-CpuPercent($Before, $After) {
    $wall = ($After.Time - $Before.Time).TotalSeconds
    if ($wall -le 0) { return 0 }
    $cores = [Environment]::ProcessorCount
    return [math]::Round(100 * ($After.CpuSeconds - $Before.CpuSeconds) / ($wall * $cores), 1)
}

# Whole-machine CPU use over a short interval, from performance counters if the
# build still has them.
function Get-MachineCpuPercent {
    try {
        $sample = Get-Counter '\Processor(_Total)\% Processor Time' -SampleInterval 1 -MaxSamples 1 -ErrorAction Stop
        return [math]::Round($sample.CounterSamples[0].CookedValue, 1)
    } catch {
        try { return [math]::Round((Get-CimInstance Win32_Processor -ErrorAction Stop | Measure-Object LoadPercentage -Average).Average, 1) }
        catch { return $null }
    }
}

# --- Results ------------------------------------------------------------------

function Get-ResultsDir([string]$SpikeFolder, [string]$Spike) {
    $dist = Split-Path $SpikeFolder -Parent
    $dir = Join-Path $dist "results\$Spike"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    return $dir
}

function Add-ResultRow([string]$CsvPath, [System.Collections.IDictionary]$Row) {
    $Row['time'] = (Get-Date).ToString('s')
    [pscustomobject]$Row | Export-Csv -Path $CsvPath -Append -NoTypeInformation -Encoding UTF8 -Force
}

function Read-YesNo([string]$Question) {
    while ($true) {
        $answer = (Read-Host "$Question (y/n)").Trim().ToLower()
        if ($answer -eq 'y' -or $answer -eq 'yes') { return 'yes' }
        if ($answer -eq 'n' -or $answer -eq 'no') { return 'no' }
    }
}

function Read-Note([string]$Question) {
    return (Read-Host "$Question (press Enter to skip)").Trim()
}

function Find-SpikeExe([string]$SpikeFolder, [string]$ExeName) {
    $here = Join-Path $SpikeFolder $ExeName
    if (Test-Path $here) { return $here }
    # Running from the repository instead of dist\: use the release build.
    $repo = Split-Path (Split-Path $SpikeFolder -Parent) -Parent
    $built = Join-Path $repo "target\release\$ExeName"
    if (Test-Path $built) { return $built }
    Write-Missing $ExeName 'Build it on the laptop with "npm run dist" and copy the whole dist folder to the Wyse.'
    return $null
}

# Removes a spike's data (profiles, generated files). Results are kept.
function Remove-SpikeData([string]$Spike) {
    $dir = Join-Path $script:SpikeDataRoot $Spike
    if (Test-Path $dir) {
        Stop-ProcessesUsing $dir
        Start-Sleep -Seconds 1
        Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
        if (Test-Path $dir) { Write-Warn "Some files in $dir are still in use; close the browsers and run cleanup again." }
        else { Write-Ok "Removed $dir" }
    } else {
        Write-Ok "Nothing to remove in $dir"
    }
}

Export-ModuleMember -Function *
