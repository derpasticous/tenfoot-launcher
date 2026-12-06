@echo off
rem One command to run this spike. Options are passed on, for example: run.cmd -CheckOnly
where powershell >nul 2>nul
if errorlevel 1 (
  echo MISSING: Windows PowerShell ^(powershell.exe^)
  echo   How to fix: this Windows build removed it. The spikes need Windows PowerShell 5.1.
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run.ps1" %*
