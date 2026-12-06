# Spike 0.7: USB drives (plan §8.1, §4.11).
# Watches for USB sticks, lists their media files, reads one, and makes the
# stick safe to remove on request. Run it once normally and once inside the
# launcher's own shell session (spike 0.10), where Explorer is not running.
# Pass: files open; after "safe to remove" the stick unplugs without a warning.
param(
    [switch]$TestWrite,       # try to write a test file to see whether writes are refused
    [switch]$SetDenyWrite,    # administrator: switch on "deny write access to removable disks"
    [switch]$ClearDenyWrite,  # administrator: switch it off again
    [string]$ShellEject = ''  # drive letter: also try ejecting through the shell (needs Explorer's COM objects)
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.7'
Write-Title 'Spike 0.7: USB drives'
Show-SystemSummary | Out-Null
$exe = Find-SpikeExe $PSScriptRoot 'spike-usb.exe'
if (-not $exe) { exit 1 }
$results = Get-ResultsDir $PSScriptRoot $spike

$explorer = Get-Process -Name explorer -ErrorAction SilentlyContinue
if ($explorer) { Write-Host 'Explorer is running (normal desktop).' } else { Write-Host 'Explorer is NOT running (launcher shell session). This is the case that matters.' }

$key = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\RemovableStorageDevices\{53f5630d-b6bf-11d0-94f2-00a0c91efb8b}'
if ($SetDenyWrite -or $ClearDenyWrite) {
    try {
        New-Item -Path $key -Force -ErrorAction Stop | Out-Null
        $value = if ($SetDenyWrite) { 1 } else { 0 }
        Set-ItemProperty -Path $key -Name 'Deny_Write' -Value $value -Type DWord -ErrorAction Stop
        Write-Ok "Deny_Write set to $value. Unplug and replug the stick for it to apply."
    } catch {
        Write-Missing 'administrator rights' 'Right-click run.cmd and choose "Run as administrator" to change this setting.'
    }
}

if ($ShellEject) {
    try {
        $shell = New-Object -ComObject Shell.Application
        $item = $shell.Namespace(17).ParseName("$($ShellEject.TrimEnd(':')):")
        if ($item) { $item.InvokeVerb('Eject'); Write-Ok "Shell eject requested for $ShellEject" }
        else { Write-Warn "The shell does not see drive $ShellEject" }
    } catch {
        Write-Warn "Shell eject is not available here: $($_.Exception.Message)"
    }
}

# The call operator quotes arguments with spaces itself (unlike Start-Process).
$arguments = @('--results', $results)
if ($TestWrite) { $arguments += '--test-write' }
& $exe @arguments
Write-Host "Saved: $(Join-Path $results 'spike-0.7-usb.csv')"
$warning = Read-YesNo 'After "safe to remove", could you unplug the stick without any Windows warning?'
$explorerState = if ($explorer) { 'running' } else { 'not running' }
Add-ResultRow (Join-Path $results 'spike-0.7-answers.csv') ([ordered]@{ explorer = $explorerState; unplug_without_warning = $warning; note = (Read-Note 'Notes') })
