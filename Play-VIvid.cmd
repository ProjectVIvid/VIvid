@echo off
rem Starts the game the way the VIvid launcher does on this PC, without it (Windows Defender quarantined the launcher on
rem 2026-12-07 as Behavior:Win32/DefenseEvasion.A!ml): VICTORY_HOME and the game folder from the launcher's settings,
rem then scripts\play-nvidia.ps1 with -SeriesS -Preload, whose AMD profile sets everything else. ASCII only.
setlocal
rem The data folder and the game sit beside this repository (..\VIctoryData, ..\game).
set "VICTORY_HOME=%~dp0..\VIctoryData"
set "GAME=%~dp0..\game\game_scarlett_master.exe"
cd /d "%~dp0"
if not exist "%GAME%" (
  echo Not found: %GAME%
  pause
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\play-nvidia.ps1" -Exe "%GAME%" -SeriesS -Preload -PreloadAll
echo.
echo The game has closed. The log is in %VICTORY_HOME%\logs.
pause
