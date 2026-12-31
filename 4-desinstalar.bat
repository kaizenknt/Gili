@echo off
rem Remove a ilha do sistema (pede permissao de administrador).
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"%~dp0scripts\desinstalar.ps1\"'"
