# The test shell for spike 0.10. Windows starts this instead of Explorer after
# "run.cmd shell-on". It keeps running (a shell must not exit), offers a timed
# "Keep these changes?" confirmation, and gives a small menu for the tests.
Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
$winlogonUser = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$dist = Split-Path $PSScriptRoot -Parent

function Restore-Explorer {
    Remove-ItemProperty -Path $winlogonUser -Name 'Shell' -ErrorAction SilentlyContinue
    Start-Process explorer.exe
}

Write-Title 'Spike 0.10 test shell (Explorer is not running)'
Write-Host 'Keep these changes? Press Y within 30 seconds, or Explorer comes back by itself.'
$confirmed = $false
$deadline = (Get-Date).AddSeconds(30)
while ((Get-Date) -lt $deadline) {
    if ([Console]::KeyAvailable) {
        $key = [Console]::ReadKey($true)
        if ($key.KeyChar -eq 'y' -or $key.KeyChar -eq 'Y') { $confirmed = $true; break }
    }
    $left = [int]($deadline - (Get-Date)).TotalSeconds
    Write-Host -NoNewline "`r  $left seconds left...  "
    Start-Sleep -Milliseconds 250
}
Write-Host ''
if (-not $confirmed) {
    Write-Host 'No answer: restoring Explorer.'
    Restore-Explorer
    exit 0
}

& (Join-Path $PSScriptRoot 'run.ps1') -Action check
while ($true) {
    Write-Host ''
    Write-Host '  1  Run the session check again'
    Write-Host '  2  Run spike 0.7 (USB) here'
    Write-Host '  3  Run spike 0.5 (launch and return) here'
    Write-Host '  4  Test an Open-file dialog'
    Write-Host '  5  Open a command prompt'
    Write-Host '  6  Restore Explorer and sign out'
    $choice = Read-Host 'Choose'
    switch ($choice) {
        '1' { & (Join-Path $PSScriptRoot 'run.ps1') -Action check }
        '2' { & (Join-Path $dist 'spike-0.7\run.ps1') }
        '3' { & (Join-Path $dist 'spike-0.5\run.ps1') }
        '4' { & (Join-Path $PSScriptRoot 'run.ps1') -Action check -DialogTest }
        '5' { Start-Process cmd.exe }
        '6' { Remove-ItemProperty -Path $winlogonUser -Name 'Shell' -ErrorAction SilentlyContinue; shutdown.exe /l; exit 0 }
        default { }
    }
}
