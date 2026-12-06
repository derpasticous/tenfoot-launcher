# Spike 0.5: launch and return (plan §8.1).
# Runs spike-launch-return.exe against up to three apps (the built-in dummy app
# and installed browsers in app mode), ending each by close, crash, kill and
# "keep in background, then resume". Optionally adds a Store app and a shortcut,
# whose windows belong to a process the launcher did not start.
# Pass: home window in front within 2 seconds, every run.
param(
    [int]$Runs = 20,
    [string]$Endings = 'close,crash,kill,background',
    [switch]$IncludeStoreApp,
    [string]$StoreAppId = 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',
    [string]$Shortcut = '',         # path to a .lnk or .url file to include
    [switch]$DryRun                 # only show which apps would be tested, and how
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.5'
Write-Title 'Spike 0.5: launch and return'
Show-SystemSummary | Out-Null
$exe = Find-SpikeExe $PSScriptRoot 'spike-launch-return.exe'
if (-not $exe) { exit 1 }
$results = Get-ResultsDir $PSScriptRoot $spike

$apps = New-Object System.Collections.Generic.List[string]
$apps.Add("dummy=`"$exe`" --dummy-app")
foreach ($b in (Get-ChromiumBrowsers)) {
    if ($apps.Count -ge 3) { break }
    $profileDir = Get-ProfileDir $spike "app-$($b.Name)"
    $apps.Add("$($b.Name)=`"$($b.Path)`" --app=https://example.com --user-data-dir=`"$profileDir`" --no-first-run --no-default-browser-check")
}

if ($IncludeStoreApp) {
    $family = ($StoreAppId -split '!')[0]
    $package = $null
    try { $package = Get-AppxPackage | Where-Object { $_.PackageFamilyName -eq $family } | Select-Object -First 1 } catch { }
    if (-not $package) {
        Write-Missing "the Store app $StoreAppId" 'This Windows build may have no Store apps. Pass -StoreAppId with an app that is installed (Get-AppxPackage lists them), or leave out -IncludeStoreApp.'
    } else {
        $helper = Join-Path $PSScriptRoot 'launch-uwp.ps1'
        $apps.Add("store=powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$helper`" $StoreAppId")
    }
}

if ($Shortcut) {
    if (-not (Test-Path $Shortcut)) {
        Write-Missing "the shortcut $Shortcut" 'Pass the full path of a .lnk or .url file.'
    } elseif ($Shortcut -like '*.lnk') {
        try {
            $link = (New-Object -ComObject WScript.Shell).CreateShortcut((Resolve-Path $Shortcut).Path)
            $apps.Add("shortcut=`"$($link.TargetPath)`" $($link.Arguments)")
            Write-Ok "Shortcut points to $($link.TargetPath) $($link.Arguments)"
        } catch {
            Write-Missing 'the Windows Script Host (to read .lnk shortcuts)' 'This Windows build removed it; pass the program path instead of the shortcut.'
        }
    } else {
        $apps.Add("shortcut=cmd.exe /c start `"`" `"$((Resolve-Path $Shortcut).Path)`"")
    }
}

if ($DryRun) {
    $arguments = @('--dry-run')
    foreach ($a in $apps) { $arguments += @('--app', "`"$($a.Replace('"', '\"'))`"") }
    Start-Process -FilePath $exe -ArgumentList $arguments -NoNewWindow -Wait
    exit 0
}

$perRun = 9
$minutes = [math]::Ceiling($apps.Count * ($Endings -split ',').Count * $Runs * $perRun / 60)
Write-Host "Apps: $($apps.Count). This takes roughly $minutes minutes."
Write-Host 'Do NOT touch the keyboard or mouse while it runs: input changes which window Windows lets come to the front.'
Write-Host 'To stop early: Ctrl+C in this window.'
Read-Host 'Press Enter to start' | Out-Null

$arguments = @('--runs', $Runs, '--endings', $Endings, '--results', "`"$results`"")
foreach ($a in $apps) { $arguments += @('--app', "`"$($a.Replace('"', '\"'))`"") }
$p = Start-Process -FilePath $exe -ArgumentList $arguments -NoNewWindow -PassThru -Wait
Write-Host "Results: $(Join-Path $results 'spike-0.5-launch-return.csv')"
exit $p.ExitCode
