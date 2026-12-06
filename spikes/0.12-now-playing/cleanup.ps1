# Cleanup for spike 0.12: removes the test browser profiles it made in
# %LOCALAPPDATA%\tv-launcher-spikes\spike-0.12. Results are kept.
# -RemoveSpike also deletes this spike's folder.
param([switch]$RemoveSpike)

# dist\spike-0.12\ has the shared script in ..\common\; the repository has it in ..\common\ps\.
$common = Join-Path $PSScriptRoot '..\common\cleanup.ps1'
if (-not (Test-Path $common)) { $common = Join-Path $PSScriptRoot '..\common\ps\cleanup.ps1' }
& $common -Spike 'spike-0.12' -SpikeFolder $PSScriptRoot -RemoveSpike:$RemoveSpike
