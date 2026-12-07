# Turns the SSH server off again and removes the laptop's key.
$ErrorActionPreference = 'Continue'
$key = (Get-Content (Join-Path $PSScriptRoot 'tenfoot-laptop-key.pub') -Raw).Trim()
foreach ($file in @((Join-Path $env:ProgramData 'ssh\administrators_authorized_keys'), (Join-Path $env:USERPROFILE '.ssh\authorized_keys'))) {
    if (Test-Path $file) { (Get-Content $file) | Where-Object { $_ -ne $key } | Set-Content $file -Encoding ascii }
}
Stop-Service sshd -ErrorAction SilentlyContinue
Set-Service sshd -StartupType Disabled -ErrorAction SilentlyContinue
Remove-WindowsCapability -Online -Name (Get-WindowsCapability -Online -Name "OpenSSH.Server*").Name | Out-Null
netsh advfirewall firewall delete rule name="OpenSSH Server (sshd)" | Out-Null
Write-Host 'SSH is off and the laptop key is removed.'
