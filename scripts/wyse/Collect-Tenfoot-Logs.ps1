# Collects what is needed to find out why Tenfoot closed. Reads only; changes nothing.
# Output: a folder tenfoot-logs-<date-time> next to this script. Bring that folder back.
$ErrorActionPreference = 'Continue'
$out = Join-Path $PSScriptRoot ("tenfoot-logs-" + (Get-Date -Format 'yyyyMMdd-HHmm'))
New-Item -ItemType Directory -Force -Path $out | Out-Null
$cfg = Join-Path $env:APPDATA 'tv-launcher'

# Tenfoot's own logs and setup progress (the settings code is left out).
if (Test-Path "$cfg\logs") { Copy-Item "$cfg\logs\*" $out -ErrorAction SilentlyContinue }
if (Test-Path "$cfg\setup.json") { Copy-Item "$cfg\setup.json" $out }
if (Test-Path "$cfg\config.json") {
    (Get-Content "$cfg\config.json" -Raw) -replace '"adminCodeHash"\s*:\s*"[^"]*"', '"adminCodeHash": "(removed)"' |
        Set-Content (Join-Path $out 'config.json')
}

# Windows' own crash records for Tenfoot, its daemon, WebView2 and PowerShell (last 3 days).
$names = 'tenfoot|launcherd|launcherctl|msedgewebview2|powershell|Tenfoot'
$since = (Get-Date).AddDays(-3)
$events = Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = $since } -ErrorAction SilentlyContinue |
    Where-Object { $_.Id -in 1000, 1001, 1002, 1026 -and $_.Message -match $names }
$events | Select-Object TimeCreated, Id, ProviderName, Message | Format-List | Out-String -Width 300 |
    Set-Content (Join-Path $out 'windows-crash-records.txt')

# The computer.
$info = @()
$os = Get-CimInstance Win32_OperatingSystem
$info += "Windows: $($os.Caption) $($os.Version) build $($os.BuildNumber)"
$info += "RAM: $([math]::Round($os.TotalVisibleMemorySize/1MB,1)) GB, free $([math]::Round($os.FreePhysicalMemory/1MB,1)) GB"
$info += "CPU: $((Get-CimInstance Win32_Processor).Name)"
Get-CimInstance Win32_VideoController | ForEach-Object { $info += "GPU: $($_.Name), driver $($_.DriverVersion) ($($_.DriverDate))" }
$wv = @('HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
        'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') |
    ForEach-Object { (Get-ItemProperty $_ -ErrorAction SilentlyContinue).pv } | Where-Object { $_ }
$info += "WebView2 runtime: $(if ($wv) { $wv -join ', ' } else { 'NOT FOUND' })"
$vc = Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes' -ErrorAction SilentlyContinue | ForEach-Object { (Get-ItemProperty $_.PSPath).Version }
$info += "Visual C++ runtime: $(if ($vc) { $vc -join ', ' } else { 'not installed' })"
$inst = Join-Path $env:LOCALAPPDATA 'Programs\Tenfoot'
$info += "Tenfoot installed: $(Test-Path $inst)"
if (Test-Path $inst) { Get-ChildItem $inst -Filter *.exe | ForEach-Object { $info += "  $($_.Name) $($_.Length) bytes, $($_.LastWriteTime)" } }
$info += "Running now: $((Get-Process launcherd, tenfoot -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) ($($_.Id))" }) -join ', ')"
$info | Set-Content (Join-Path $out 'computer.txt')

Write-Host "Saved in $out. Bring that folder back."
Start-Process explorer.exe -ArgumentList "/select,`"$out`""  # shows exactly where it is
