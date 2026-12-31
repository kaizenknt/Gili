@echo off
rem Roda a ilha direto do código, para testar (feche pelo clique direito na ilha).
cd /d "%~dp0"
dotnet run --project Ilha\Ilha.csproj -c Debug
if errorlevel 1 pause
