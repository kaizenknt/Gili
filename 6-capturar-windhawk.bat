@echo off
rem Guarda a configuracao do Windhawk deste Windows para entrar na ISO (pede permissao de administrador).
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"%~dp0scripts\capturar-windhawk.ps1\"'"
