@echo off
rem The same with OpenGL drawing on the graphics card. Close it with Alt+F4.
rem If the screen stays black or the picture is broken, close it: that is a result too.
cd /d "%~dp0"
tenfoot-slint-femtovg.exe --fullscreen --skin launcher\ui\src\shells\living-room\skin.json --skin spikes\0.13-slint-home\skins\daylight\skin.json --skin spikes\0.13-slint-home\skins\plum-night.code.txt --skin spikes\0.13-slint-home\packs\ocean\skin.json
