@echo off
rem Abre a Central de Personalizacao direto do codigo, para testar.
cd /d "%~dp0"
dotnet run --project Ilha\Ilha.csproj -c Debug -- --config
if errorlevel 1 pause
