# Lets the Tenfoot build laptop connect to this computer over SSH, with a key
# (no password is sent or stored), and shows the address to connect to.
# Saves the details to wyse-ssh-info.txt next to this script.
# To undo: run Disable-SSH.cmd.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$info = Join-Path $here 'wyse-ssh-info.txt'
try {
    Write-Host 'Turning on the SSH server (this can take a few minutes the first time)...'
    $cap = Get-WindowsCapability -Online -Name 'OpenSSH.Server*'
    if ($cap.State -ne 'Installed') { Add-WindowsCapability -Online -Name $cap.Name | Out-Null }
    Start-Service sshd
    Set-Service sshd -StartupType Automatic
    if (-not (Get-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -ErrorAction SilentlyContinue)) {
        New-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -DisplayName 'OpenSSH Server (sshd)' -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 | Out-Null
    }

    # The laptop's public key. Administrators use the shared key file; others their own.
    $key = (Get-Content (Join-Path $here 'tenfoot-laptop-key.pub') -Raw).Trim()
    $user = $env:USERNAME
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $adminKeys = Join-Path $env:ProgramData 'ssh\administrators_authorized_keys'
    $userKeysDir = Join-Path $env:USERPROFILE '.ssh'
    New-Item -ItemType Directory -Force -Path $userKeysDir | Out-Null
    $userKeys = Join-Path $userKeysDir 'authorized_keys'
    foreach ($file in @($adminKeys, $userKeys)) {
        $existing = if (Test-Path $file) { Get-Content $file } else { @() }
        if ($existing -notcontains $key) { Add-Content -Path $file -Value $key -Encoding ascii }
    }
    # sshd ignores the admin key file unless only Administrators and SYSTEM can read it.
    icacls $adminKeys /inheritance:r /grant 'Administrators:F' /grant 'SYSTEM:F' | Out-Null

    $ips = Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } |
        ForEach-Object { "$($_.IPAddress) ($($_.InterfaceAlias))" }
    $lines = @(
        "SSH is on. Give these to the laptop:",
        "  Computer: $env:COMPUTERNAME",
        "  Account:  $user (administrator: $isAdmin)",
        "  Address:  $($ips -join ', ')",
        "  Saved:    $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
    )
    $lines | Set-Content $info
    Write-Host ''
    $lines | ForEach-Object { Write-Host $_ -ForegroundColor Green }
    Write-Host ''
    Write-Host "Also saved in $info"
} catch {
    Write-Host "Something went wrong: $($_.Exception.Message)" -ForegroundColor Red
    "FAILED: $($_.Exception.Message)" | Set-Content $info
}
