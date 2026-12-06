# Cleanup step shared by every spike: removes the spike's browser profiles and
# generated files from %LOCALAPPDATA%\tv-launcher-spikes\<spike>. Results in
# dist\results\ are always kept. With -RemoveSpike the spike's own folder
# (program and scripts) is deleted too, to free flash space after the spike.
param(
    [Parameter(Mandatory = $true)][string]$Spike,
    [Parameter(Mandatory = $true)][string]$SpikeFolder,
    [switch]$RemoveSpike
)

Import-Module (Join-Path $PSScriptRoot 'Phase0.psm1') -Force
$SpikeFolder = (Resolve-Path $SpikeFolder).Path.TrimEnd('\')

Write-Title "Cleanup for $Spike"
Remove-SpikeData $Spike

if ($Spike -eq 'spike-0.10') {
    # Never leave the test shell in place: put Explorer back if it points at this spike.
    $key = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
    $item = Get-ItemProperty $key -ErrorAction SilentlyContinue
    if ($item -and $item.PSObject.Properties['Shell'] -and $item.Shell -like '*shell-session*') {
        Remove-ItemProperty -Path $key -Name 'Shell' -ErrorAction SilentlyContinue
        Write-Ok 'Explorer is this user''s shell again.'
    }
}

if ($RemoveSpike) {
    $results = Join-Path (Split-Path $SpikeFolder -Parent) "results\$Spike"
    Write-Host "Results stay in $results"
    $answer = Read-YesNo "Delete the spike folder $SpikeFolder (program and scripts)?"
    if ($answer -eq 'yes') {
        # Deleting the folder that holds this running script's caller: hand it to cmd after we exit.
        Start-Process -FilePath 'cmd.exe' -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$SpikeFolder`"" -WindowStyle Hidden
        Write-Ok "The spike folder will be removed in a moment."
    }
} else {
    Write-Host "Run  cleanup.cmd -RemoveSpike  to delete this spike's program as well (results are kept)."
}
