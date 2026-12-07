@echo off
rem Collects Tenfoot logs and Windows crash records into a folder next to this file. Changes nothing.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Collect-Tenfoot-Logs.ps1"
pause
