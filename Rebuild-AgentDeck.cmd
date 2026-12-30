@echo off
pwsh.exe -NoProfile -File "%~dp0src-tauri\rebuild-and-start.ps1"
if errorlevel 1 (
    pause
    exit /b 1
)
