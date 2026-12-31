@echo off
rem Gera um ISO do Windows 11 personalizado a partir do ISO oficial (pede permissao de administrador).
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile -ExecutionPolicy Bypass -STA -File \"%~dp0scripts\construir-iso.ps1\"'"
