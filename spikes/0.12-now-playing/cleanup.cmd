@echo off
rem Removes this spike's test browser profiles; results are kept.
rem cleanup.cmd -RemoveSpike also deletes this spike's folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0cleanup.ps1" %*
