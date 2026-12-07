# Lets the Tenfoot build laptop connect to this computer over SSH, with a key
# (no password is sent or stored), and shows the address to connect to.
# Each step reports OK or FAILED on its own. Uses netsh and .NET only (no WMI
# classes, which some trimmed Windows builds lack: "Invalid class").
# Saves wyse-ssh-info.txt next to this script. To undo: run Disable-SSH.cmd.
$here = $PSScriptRoot
$info = Join-Path $here 'wyse-ssh-info.txt'
$report = New-Object System.Collections.Generic.List[string]
function Step([string]$name, [scriptblock]$block) {
    try { & $block; $report.Add("OK      $name"); Write-Host "OK      $name" -ForegroundColor Green }
    catch { $report.Add("FAILED  $name : $($_.Exception.Message)"); Write-Host "FAILED  $name : $($_.Exception.Message)" -ForegroundColor Red }
}

Step 'SSH server installed' {
    $cap = Get-WindowsCapability -Online -Name 'OpenSSH.Server*' -ErrorAction Stop
    if ($cap.State -ne 'Installed') { Add-WindowsCapability -Online -Name $cap.Name -ErrorAction Stop | Out-Null }
}
Step 'SSH server started, starts with Windows' {
    Set-Service sshd -StartupType Automatic -ErrorAction Stop
    Start-Service sshd -ErrorAction Stop
}
Step 'Firewall allows SSH (port 22)' {
    $rule = netsh advfirewall firewall show rule name="OpenSSH Server (sshd)" 2>$null
    if ($LASTEXITCODE -ne 0 -or -not ($rule -match 'OpenSSH')) {
        netsh advfirewall firewall add rule name="OpenSSH Server (sshd)" dir=in action=allow protocol=TCP localport=22 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "netsh could not add the rule" }
    }
}
Step 'Laptop key added' {
    $key = (Get-Content (Join-Path $here 'tenfoot-laptop-key.pub') -Raw -ErrorAction Stop).Trim()
    $sshDir = Join-Path $env:ProgramData 'ssh'
    New-Item -ItemType Directory -Force -Path $sshDir | Out-Null
    $adminKeys = Join-Path $sshDir 'administrators_authorized_keys'
    $userDir = Join-Path $env:USERPROFILE '.ssh'
    New-Item -ItemType Directory -Force -Path $userDir | Out-Null
    foreach ($file in @($adminKeys, (Join-Path $userDir 'authorized_keys'))) {
        $existing = if (Test-Path $file) { @(Get-Content $file) } else { @() }
        if ($existing -notcontains $key) { Add-Content -Path $file -Value $key -Encoding ascii -ErrorAction Stop }
    }
    # sshd ignores the admin key file unless only Administrators and SYSTEM can read it
    # (SIDs, so it works in any Windows language).
    icacls $adminKeys /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F' | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "icacls could not set the key file's permissions" }
}

$ips = [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() |
    Where-Object { $_.OperationalStatus -eq 'Up' } |
    ForEach-Object {
        $n = $_
        $n.GetIPProperties().UnicastAddresses |
            Where-Object { $_.Address.AddressFamily -eq 'InterNetwork' -and -not $_.Address.ToString().StartsWith('127.') -and -not $_.Address.ToString().StartsWith('169.254.') } |
            ForEach-Object { "$($_.Address) ($($n.Name))" }
    }
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$sshd = Get-Service sshd -ErrorAction SilentlyContinue
$lines = @(
    "Computer: $env:COMPUTERNAME",
    "Account:  $env:USERNAME (administrator: $isAdmin)",
    "Address:  $(if ($ips) { $ips -join ', ' } else { 'not found' })",
    "SSH:      $(if ($sshd) { $sshd.Status } else { 'not installed' })",
    "Saved:    $(Get-Date -Format 'yyyy-MM-dd HH:mm')",
    ""
) + $report
$lines | Set-Content $info
Write-Host ''
$lines | ForEach-Object { Write-Host $_ }
Write-Host ''
Write-Host "Saved in $info. Send the Address line, or plug the stick back into the laptop."
