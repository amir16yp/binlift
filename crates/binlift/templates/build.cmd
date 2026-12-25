@echo off
rem Recompiles this program; see build.ps1 for the options.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
