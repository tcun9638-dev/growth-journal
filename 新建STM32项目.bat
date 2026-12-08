@echo off
chcp 65001 >nul
powershell -NoProfile -ExecutionPolicy Bypass -File "E:\Rust\new-stm32.ps1" -Parent "%~dp0."
pause
