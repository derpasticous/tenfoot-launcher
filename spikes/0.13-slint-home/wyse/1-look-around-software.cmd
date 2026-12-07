@echo off
rem Opens the Slint home screen full screen (software drawing). Close it with Alt+F4.
rem Keys: arrows, Enter, Home. F5 next look, F7 Living Room / Big & Clear, F8 Lite on/off.
cd /d "%~dp0"
tenfoot-slint-software.exe --fullscreen --skin launcher\ui\src\shells\living-room\skin.json --skin spikes\0.13-slint-home\skins\daylight\skin.json --skin spikes\0.13-slint-home\skins\plum-night.code.txt --skin spikes\0.13-slint-home\packs\ocean\skin.json
