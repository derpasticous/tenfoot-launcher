@echo off
rem Spike 0.10 test shell, started by Windows instead of Explorer.
rem If PowerShell is missing, put Explorer back so the user is never stuck.
where powershell >nul 2>nul
if errorlevel 1 (
  reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f >nul 2>nul
  start explorer.exe
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0shell-session.ps1"
