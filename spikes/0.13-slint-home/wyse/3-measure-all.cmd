@echo off
rem Measures focus movement, start-up and memory for both drawing methods, full and Lite.
rem Do not touch the remote while it runs (about 2 minutes). Results go to results-wyse.txt.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0measure.ps1"
echo.
echo Done. Bring results-wyse.txt back (it is in this folder).
pause
