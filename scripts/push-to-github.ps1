# Pushes this repository to GitHub (the owner is fine with the repository being public).
#
# Run it from the project folder (the "app" folder, where package.json is):
#   cd app
#   npm run push
#
# Needs git, and access to the GitHub repository (the GitHub CLI "gh auth login" sets that up).
param([string]$Repo = 'derpasticous/tenfoot-launcher')

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

if (Get-Command gh -ErrorAction SilentlyContinue) {
    $info = gh repo view $Repo --json visibility | ConvertFrom-Json
    Write-Host "GitHub repository $Repo is $($info.visibility.ToLower())."
}

if (-not (git remote | Select-String -SimpleMatch 'origin')) {
    git remote add origin "https://github.com/$Repo.git"
}
git push -u origin main
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Pushed. Open https://github.com/$Repo to see it."
