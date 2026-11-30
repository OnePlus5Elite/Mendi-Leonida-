@echo off
title Leonida - Play
rem Double-click to open the launcher; the prebuilt exe is installed automatically.
rem Drag your own game folder onto this file to skip the launcher and start the game.
setlocal
cd /d "%~dp0"

set "SRC=%~dp0leonida-x86_64.exe"
set "DST=%~dp0d3d12\target\release\leonida.exe"

if exist "%SRC%" (
  if not exist "%~dp0d3d12\target\release" mkdir "%~dp0d3d12\target\release" >nul 2>nul
  copy /Y "%SRC%" "%DST%" >nul
  echo Leonida runtime installed: %DST%
) else (
  if not exist "%DST%" (
    echo leonida-x86_64.exe is missing. Download it from:
    echo https://github.com/OnePlus5Elite/Mendi-Leonida-/releases/tag/v0.3.2
    echo and leave it next to Play.bat, then run Play.bat again.
    pause
    exit /b 1
  )
  echo Using the runtime already at %DST%
)

if not "%~1"=="" (
  echo Starting with game folder: %~1
  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\play-d3d12.ps1" -Game "%~1"
  exit /b %ERRORLEVEL%
)

call "%~dp0Launcher.bat"
exit /b %ERRORLEVEL%
