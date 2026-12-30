@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if "%~1"=="" goto simulate
if /I "%~1"=="simulate" goto simulate
if /I "%~1"=="verify" goto verify
if /I "%~1"=="history" goto history
echo Usage: reserve.cmd [simulate^|verify^|history]
exit /b 2

:simulate
wsl.exe -d Ubuntu --exec bash -lc "bash run.sh simulate"
exit /b %errorlevel%
:verify
wsl.exe -d Ubuntu --exec bash -lc "bash run.sh verify"
exit /b %errorlevel%
:history
wsl.exe -d Ubuntu --exec bash -lc "bash run.sh history"
exit /b %errorlevel%
