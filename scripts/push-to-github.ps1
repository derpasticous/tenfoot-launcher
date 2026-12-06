# Pushes this repository to GitHub, making sure the GitHub repository is private first.
#
#   npm run push
#
# Needs the GitHub CLI (gh) signed in to the owner's account.
param([string]$Repo = 'qfertig/tenfoot-launcher')

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    Write-Host 'MISSING: the GitHub CLI (gh). Install it from https://cli.github.com/ and run "gh auth login".' -ForegroundColor Yellow
    exit 1
}

$info = gh repo view $Repo --json visibility,isEmpty | ConvertFrom-Json
Write-Host "GitHub repository $Repo is $($info.visibility.ToLower())."
if ($info.visibility -ne 'PRIVATE') {
    $answer = Read-Host 'Make it private before pushing? (y/n)'
    if ($answer -match '^(y|yes)$') {
        gh repo edit $Repo --visibility private --accept-visibility-change-consequences
        Write-Host 'It is private now.'
    } else {
        $sure = Read-Host 'Push while it is PUBLIC, so everyone can see the code? (y/n)'
        if ($sure -notmatch '^(y|yes)$') { Write-Host 'Nothing pushed.'; exit 0 }
    }
}

if (-not (git remote | Select-String -SimpleMatch 'origin')) {
    git remote add origin "https://github.com/$Repo.git"
}
git push -u origin main
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Pushed. Open https://github.com/$Repo to see it."
