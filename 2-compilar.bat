@echo off
rem Gera o Ilha.exe (Central, barras) e o IlhaNativa.exe (a ilha e o dock, em Rust) na pasta "publicar".
cd /d "%~dp0"

echo [1/2] Ilha nativa, em Rust...
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 (
  echo.
  echo O Rust nao esta instalado neste PC. Rode primeiro o 0-preparar-rust.bat.
  goto fim
)
pushd IlhaRust
rem Embute a biblioteca de C++ da Microsoft: um Windows recem-instalado nao tem o vcruntime140.dll
set "RUSTFLAGS=-C target-feature=+crt-static"
set "CARGO_TARGET_DIR=%CD%\target"
cargo build --release --locked
if errorlevel 1 (
  popd
  echo.
  echo Deu erro na parte em Rust. Veja as mensagens acima.
  goto fim
)
popd

echo.
echo [2/2] Central, dock e barras...
rem Em varios arquivos, e nao num so de 200 MB: o antivirus examina o arquivo inteiro antes de deixar abrir,
rem e isso atrasava a Central em segundos. A ilha continua aberta enquanto compila.
set "NOVO=Ilha\obj\publicar"
dotnet publish Ilha\Ilha.csproj -c Release -r win-x64 --self-contained true ^
  -p:PublishSingleFile=false -p:PublishReadyToRun=true -o "%NOVO%"
if errorlevel 1 (
  echo.
  echo Deu erro na compilacao. Veja as mensagens acima.
  goto fim
)
copy /y IlhaRust\target\release\IlhaNativa.exe "%NOVO%\IlhaNativa.exe" >nul
if errorlevel 1 (
  echo.
  echo Compilou, mas nao achei o IlhaNativa.exe. Rode de novo.
  goto fim
)
rem O construir-iso.ps1 olha a data deste arquivo para saber se falta compilar
> "%NOVO%\compilado.txt" echo %DATE% %TIME%

rem Aberta, a ilha segura os arquivos: fecha agora e abre de novo no final
rem (o Ilha.exe sai da memoria quando nao precisa dele; entao pode estar aberto so o IlhaNativa.exe)
set "REABRIR="
tasklist 2>nul | find /i "Ilha" >nul
if not errorlevel 1 (
  set "REABRIR=1"
  taskkill /im Ilha.exe >nul 2>nul
  call :esperar
  taskkill /im IlhaNativa.exe >nul 2>nul
  call :esperar
)
tasklist /fi "imagename eq Ilha.exe" 2>nul | find /i "Ilha.exe" >nul
if not errorlevel 1 (
  rem Nao fechou por bem: encerra
  taskkill /f /im Ilha.exe >nul 2>nul
  call :esperar
)
taskkill /f /im IlhaNativa.exe >nul 2>nul
tasklist /fi "imagename eq Ilha.exe" 2>nul | find /i "Ilha.exe" >nul
if not errorlevel 1 (
  echo.
  echo A ilha esta aberta como administrador e nao consegui fechar.
  echo Feche o Otimizador ou reinicie o PC, e rode de novo.
  goto fim
)
rem So troca o que mudou: o que ja foi examinado pelo antivirus continua no lugar
robocopy "%NOVO%" publicar /MIR /R:5 /W:1 /NFL /NDL /NJH /NJS /NP >nul
if errorlevel 8 (
  echo.
  echo Compilou, mas nao consegui trocar os arquivos da pasta "publicar". Feche o que estiver usando ela e rode de novo.
  goto reabrir
)
echo.
echo Pronto! Para abrir: publicar\IlhaNativa.exe

:reabrir
if defined REABRIR start "" "%~dp0publicar\IlhaNativa.exe"

:fim
pause
exit /b

rem Espera ate 5 segundos a ilha (e a parte em Rust, que fecha logo depois) sair
:esperar
for /l %%i in (1,1,5) do (
  ping -n 2 127.0.0.1 >nul
  tasklist 2>nul | find /i "Ilha" >nul
  if errorlevel 1 exit /b
)
exit /b
