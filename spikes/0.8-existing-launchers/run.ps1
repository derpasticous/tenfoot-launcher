# Spike 0.8: existing launchers (plan §8.1, §5.7). A desk study, done on the
# laptop rather than the Wyse: fill in the checklist next to this script.
Import-Module (Join-Path $PSScriptRoot '..\common\Phase0.psm1') -Force
Write-Title 'Spike 0.8: existing launchers'
$checklist = Join-Path $PSScriptRoot 'checklist.md'
Write-Host 'This spike is a written comparison, not a program.'
Write-Host "Open and fill in: $checklist"
Write-Host 'Read only the projects'' README, documentation and licence; do not open the source code of GPL projects (plan §6.5).'
