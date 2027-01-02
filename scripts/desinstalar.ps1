# Remove a Ilha do sistema.
#Requires -RunAsAdministrator
$ErrorActionPreference = 'Continue'
$Destino = Join-Path $env:SystemRoot 'Ilha'

Write-Host '> Fechando a ilha...'
Get-Process -Name 'Ilha' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800   # a ilha nativa fecha sozinha e devolve o espaço da barra de cima
cmd /c "taskkill /im IlhaNativa.exe >nul 2>nul"   # por bem primeiro: ela pode estar aberta sozinha
Start-Sleep -Milliseconds 700
Get-Process -Name 'IlhaNativa' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500

Write-Host '> Removendo a inicialização automática...'
Unregister-ScheduledTask -TaskName 'Ilha', 'IlhaAoLigar' -TaskPath '\Personalizacao\' -Confirm:$false -ErrorAction SilentlyContinue

Get-ScheduledTask -TaskName 'Ilha ao entrar*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue

Write-Host '> Removendo do clique direito...'
Remove-Item -Path 'Registry::HKEY_CLASSES_ROOT\DesktopBackground\Shell\Ilha' -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path 'Registry::HKEY_CLASSES_ROOT\DesktopBackground\Shell\CentralPersonalizacao' -Recurse -Force -ErrorAction SilentlyContinue

Write-Host '> Removendo atalhos do menu Iniciar...'
$programas = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'
foreach ($nome in 'Central de Personalização', 'Otimizar o PC', 'Mixer de volume') {
    Remove-Item -Path (Join-Path $programas "$nome.lnk") -Force -ErrorAction SilentlyContinue
}

Write-Host "> Apagando $Destino..."
Remove-Item -Path $Destino -Recurse -Force -ErrorAction SilentlyContinue

$resp = Read-Host 'Quer voltar o menu de clique direito padrão do Windows 11? (s/n)'
if ($resp -match '^[sS]') {
    Remove-Item -Path 'HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}' -Recurse -Force -ErrorAction SilentlyContinue
    Stop-Process -Name explorer -Force
    Start-Sleep -Seconds 2
    if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
}

Write-Host ''
Write-Host 'Ilha removida. Suas preferências continuam em %AppData%\Ilha (pode apagar se quiser).' -ForegroundColor Green
Read-Host 'Aperte Enter para fechar'
