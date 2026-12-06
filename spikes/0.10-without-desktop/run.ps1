# Spike 0.10: life without the desktop (plan §8.1, §4.13b).
#
#   run.cmd check            Report what works in the current session (default).
#   run.cmd shell-on         Make a test shell replace Explorer for THIS user at
#                            next sign-in (per-user registry Shell value). The test
#                            shell asks "Keep these changes?" for 30 seconds and
#                            restores Explorer if nobody answers.
#   run.cmd shell-off        Restore Explorer as this user's shell.
#   run.cmd shell-launcher   Report whether this edition has Shell Launcher, and
#                            (as administrator, with -Enable) use it instead of
#                            the registry value.
#
# Way out at any time: Ctrl+Alt+Del > Task Manager > File > Run new task >
# explorer.exe, then run  run.cmd shell-off .
param(
    [ValidateSet('check', 'shell-on', 'shell-off', 'shell-launcher')][string]$Action = 'check',
    [switch]$DialogTest,   # with check: open an Open-file dialog to see whether it works
    [switch]$Enable,       # with shell-launcher: configure Shell Launcher for this user
    [switch]$Disable       # with shell-launcher: remove this user's Shell Launcher entry
)

Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$spike = 'spike-0.10'
$results = Get-ResultsDir $PSScriptRoot $spike
$winlogonUser = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$winlogonMachine = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'

function Get-RegValue([string]$Key, [string]$Name) {
    $item = Get-ItemProperty $Key -ErrorAction SilentlyContinue
    if ($item -and $item.PSObject.Properties[$Name]) { return [string]$item.$Name }
    return ''
}

function Get-ServiceState([string]$Name) {
    $s = Get-Service -Name $Name -ErrorAction SilentlyContinue
    if ($s) { return "$($s.Status) ($($s.StartType))" }
    return 'missing'
}

function Test-ShellLauncherAvailable {
    $hostExe = Test-Path (Join-Path $env:WINDIR 'System32\CustomShellHost.exe')
    $feature = 'unknown (run as administrator to check)'
    try {
        $f = Get-WindowsOptionalFeature -Online -FeatureName 'Client-EmbeddedShellLauncher' -ErrorAction Stop
        $feature = if ($f) { [string]$f.State } else { 'not in this edition' }
    } catch { }
    [pscustomobject]@{ CustomShellHost = $hostExe; Feature = $feature }
}

function Invoke-Check {
    Write-Title 'Spike 0.10: what works in this session'
    $sys = Show-SystemSummary
    $report = [ordered]@{}
    $report['windows'] = "$($sys.Product) ($($sys.Edition)) $($sys.Version) build $($sys.Build)"
    $report['explorer_running'] = [bool](Get-Process -Name explorer -ErrorAction SilentlyContinue)
    $report['shell_user'] = Get-RegValue $winlogonUser 'Shell'
    $report['shell_machine'] = Get-RegValue $winlogonMachine 'Shell'
    $sl = Test-ShellLauncherAvailable
    $report['shell_launcher_host_exe'] = $sl.CustomShellHost
    $report['shell_launcher_feature'] = $sl.Feature
    $report['autologon'] = Get-RegValue $winlogonMachine 'AutoAdminLogon'
    $report['webview2'] = Get-WebView2Version
    $report['edge'] = Find-Browser 'edge'
    $report['brave'] = Find-Browser 'brave'
    $report['chrome'] = Find-Browser 'chrome'
    $report['graphics'] = Get-VideoAdapterName
    $report['media_foundation'] = Test-Path (Join-Path $env:WINDIR 'System32\mfplat.dll')
    $store = $null
    try { $store = Get-AppxPackage -Name 'Microsoft.WindowsStore' -ErrorAction Stop } catch { }
    $report['store_app'] = [bool]$store
    try { $report['store_apps_installed'] = @(Get-AppxPackage -ErrorAction Stop | Where-Object { -not $_.IsFramework }).Count } catch { $report['store_apps_installed'] = 'unknown' }
    foreach ($svc in 'wuauserv', 'UsoSvc', 'ShellHWDetection', 'StorSvc', 'Audiosrv', 'Winmgmt', 'WSearch', 'TabletInputService') {
        $report["service_$svc"] = Get-ServiceState $svc
    }
    $pending = @()
    if (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending') { $pending += 'component servicing' }
    if (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired') { $pending += 'Windows Update' }
    if (Get-RegValue 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager' 'PendingFileRenameOperations') { $pending += 'file renames' }
    $report['restart_pending'] = if ($pending.Count) { $pending -join ', ' } else { 'no' }
    $report['osk'] = Test-Path (Join-Path $env:WINDIR 'System32\osk.exe')
    $report['wscript_shell'] = $true
    try { New-Object -ComObject WScript.Shell | Out-Null } catch { $report['wscript_shell'] = $false }

    if ($DialogTest) {
        try {
            Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
            $dialog = New-Object System.Windows.Forms.OpenFileDialog
            $dialog.Title = 'Spike 0.10: does this dialog work? Pick any file or cancel.'
            $answer = $dialog.ShowDialog()
            $report['open_dialog'] = "opened ($answer)"
        } catch { $report['open_dialog'] = "failed: $($_.Exception.Message)" }
    } else { $report['open_dialog'] = 'not tested (use -DialogTest)' }

    foreach ($k in $report.Keys) { Write-Host ("  {0,-28} {1}" -f $k, $report[$k]) }
    Add-ResultRow (Join-Path $results 'spike-0.10-check.csv') $report
    Write-Host "Saved to $(Join-Path $results 'spike-0.10-check.csv'). Run this once on the normal desktop and once in the test shell."
    if (-not $report['explorer_running']) {
        Write-Host 'Explorer is not running: now also run spike 0.7 (USB) and spike 0.5 from here.'
    }
}

switch ($Action) {
    'check' { Invoke-Check }
    'shell-on' {
        Write-Title 'Replacing Explorer with the test shell for this user'
        $previous = Get-RegValue $winlogonUser 'Shell'
        Set-Content -Path (Join-Path $results 'previous-user-shell.txt') -Value $previous
        $session = Join-Path $PSScriptRoot 'shell-session.cmd'
        New-ItemProperty -Path $winlogonUser -Name 'Shell' -Value "`"$session`"" -PropertyType String -Force | Out-Null
        Write-Ok "This user's shell is now: $session"
        Write-Host 'Sign out and sign in again. The test shell asks "Keep these changes?" for 30 seconds;'
        Write-Host 'if you do not press Y, it restores Explorer by itself.'
        Write-Host 'Way out at any time: Ctrl+Alt+Del > Task Manager > Run new task > explorer.exe, then run.cmd shell-off'
    }
    'shell-off' {
        Remove-ItemProperty -Path $winlogonUser -Name 'Shell' -ErrorAction SilentlyContinue
        Write-Ok 'Explorer is this user''s shell again (from the next sign-in).'
    }
    'shell-launcher' {
        $sl = Test-ShellLauncherAvailable
        Write-Host "CustomShellHost.exe present: $($sl.CustomShellHost)   Shell Launcher feature: $($sl.Feature)"
        if (-not ($Enable -or $Disable)) { return }
        if ($sl.Feature -ne 'Enabled') {
            Write-Missing 'Shell Launcher (enabled)' 'This edition does not have it, or it is switched off. Use run.cmd shell-on (the registry value) instead; Tiny10 most likely needs that.'
            return
        }
        try {
            $sid = ([System.Security.Principal.WindowsIdentity]::GetCurrent()).User.Value
            $wesl = Get-CimClass -Namespace 'root\standardcimv2\embedded' -ClassName 'WESL_UserSetting' -ErrorAction Stop
            if ($Enable) {
                $session = Join-Path $PSScriptRoot 'shell-session.cmd'
                # Default action 0 = restart the shell if it exits.
                Invoke-CimMethod -CimClass $wesl -MethodName 'SetCustomShell' -Arguments @{ Sid = $sid; Shell = "`"$session`""; CustomReturnCodes = $null; CustomReturnCodesAction = $null; DefaultAction = 0 } -ErrorAction Stop | Out-Null
                Invoke-CimMethod -CimClass $wesl -MethodName 'SetEnabled' -Arguments @{ Enabled = $true } -ErrorAction Stop | Out-Null
                Write-Ok 'Shell Launcher now starts the test shell for this user. Sign out and in to try it.'
            } else {
                Invoke-CimMethod -CimClass $wesl -MethodName 'RemoveCustomShell' -Arguments @{ Sid = $sid } -ErrorAction Stop | Out-Null
                Write-Ok 'Removed this user''s Shell Launcher entry.'
            }
        } catch {
            Write-Missing 'administrator rights or the Shell Launcher WMI provider' "Run run.cmd as administrator. Error: $($_.Exception.Message)"
        }
    }
}
