@echo off
rem Instala o que falta para compilar a parte em Rust. So precisa rodar uma vez, no PC onde voce compila.
echo Isto instala o Rust e as ferramentas de C++ da Microsoft (o Rust usa o "ligador" delas).
echo Sao alguns GB. O Windows vai pedir permissao de administrador.
echo.
pause

echo.
echo [1/2] Ferramentas de C++ da Microsoft...
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621"

echo.
echo [2/2] Rust...
winget install --id Rustlang.Rustup -e --accept-package-agreements --accept-source-agreements
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rustup default stable-x86_64-pc-windows-msvc
if errorlevel 1 (
  echo.
  echo Nao consegui preparar o Rust. Feche esta janela, abra de novo e rode outra vez.
  goto fim
)
rustup update stable
echo.
echo Pronto! Agora rode o 2-compilar.bat.

:fim
pause
