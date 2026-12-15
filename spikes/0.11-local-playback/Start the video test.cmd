@echo off
rem Plays every clip on this stick, one after the other, and saves how each one went.
rem Nothing is installed and no setting is changed. README.md, "From a USB stick".
title Video test
cd /d "%~dp0"
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmm"') do set WHEN=%%t
set RESULTS=%~dp0results-%COMPUTERNAME%-%WHEN%
echo.
echo  The clips play by themselves, about 25 minutes in all. You can leave the room.
echo  To stop early, close this window. What has played so far is already saved.
echo.
powershell -NoProfile -Command "Get-CimInstance Win32_ComputerSystem | Format-List Manufacturer,Model,TotalPhysicalMemory; Get-CimInstance Win32_Processor | Format-List Name; Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate; Get-CimInstance Win32_OperatingSystem | Format-List Caption,Version" > "%RESULTS%.txt"
for %%d in (made clips) do powershell -NoProfile -ExecutionPolicy Bypass -File stress.ps1 -Mpv players\mpv\mpv.exe -Media %%d -Results "%RESULTS%.csv" %*
echo.
echo  Done. Please send back the two files on this stick that start with "results-".
pause
