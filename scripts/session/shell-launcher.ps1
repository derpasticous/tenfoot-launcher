# Shell Launcher for launcherd's SessionControl (feature D), only on editions
# that have it (Enterprise, Education, IoT Enterprise). launcherd embeds this
# file and runs it with Windows PowerShell 5.1; it can also be run by hand:
#
#   powershell -NoProfile -File shell-launcher.ps1 -Action get
#   powershell -NoProfile -File shell-launcher.ps1 -Action set -Shell '"C:\TV\launcherd.exe" --shell'
#   powershell -NoProfile -File shell-launcher.ps1 -Action remove
#
# Needs administrator rights. Prints one line: SHELL=<value>, OK, or ERROR=<why>.
param(
    [ValidateSet('get', 'set', 'remove')][string]$Action = 'get',
    [string]$Shell = '',
    # The account whose shell changes; defaults to the account running this.
    [string]$Sid = ''
)

$ErrorActionPreference = 'Stop'
# Progress records would reach launcherd's output as CLIXML noise.
$ProgressPreference = 'SilentlyContinue'
try {
    if (-not $Sid) { $Sid = ([System.Security.Principal.WindowsIdentity]::GetCurrent()).User.Value }
    $ns = 'root\standardcimv2\embedded'
    $class = Get-CimClass -Namespace $ns -ClassName 'WESL_UserSetting'
    switch ($Action) {
        'get' {
            $setting = Get-CimInstance -Namespace $ns -ClassName 'WESL_UserSetting' | Where-Object { $_.Sid -eq $Sid } | Select-Object -First 1
            if ($setting) { Write-Output ('SHELL=' + $setting.Shell) } else { Write-Output 'SHELL=' }
        }
        'set' {
            # DefaultAction 0: restart the shell when it exits (a second safety net
            # behind launcherd's own watchdog, plan section 4.13b).
            $arguments = @{ Sid = $Sid; Shell = $Shell; CustomReturnCodes = $null; CustomReturnCodesAction = $null; DefaultAction = 0 }
            Invoke-CimMethod -CimClass $class -MethodName 'SetCustomShell' -Arguments $arguments | Out-Null
            Invoke-CimMethod -CimClass $class -MethodName 'SetEnabled' -Arguments @{ Enabled = $true } | Out-Null
            Write-Output 'OK'
        }
        'remove' {
            Invoke-CimMethod -CimClass $class -MethodName 'RemoveCustomShell' -Arguments @{ Sid = $Sid } | Out-Null
            Write-Output 'OK'
        }
    }
    exit 0
} catch {
    Write-Output ('ERROR=' + $_.Exception.Message)
    exit 1
}
