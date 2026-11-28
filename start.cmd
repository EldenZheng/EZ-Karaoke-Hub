@echo off
cd /d "%~dp0"
if not exist "target\release\ez-karaoke-hub.exe" (
  echo Build first using build.ps1, then run this file again.
  pause
  exit /b 1
)
start "" "target\release\ez-karaoke-hub.exe" %*
