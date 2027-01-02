# Instala a Ilha como componente do sistema:
#  - copia para C:\Windows\Ilha (sem entrada em "Aplicativos instalados", sem ícone no menu Iniciar)
#  - inicia sozinha no login de qualquer usuário
#  - adiciona "Central de Personalização" no clique direito da área de trabalho
#Requires -RunAsAdministrator
param(
    [string]$Origem = (Join-Path (Split-Path $PSScriptRoot -Parent) 'publicar')
)

$ErrorActionPreference = 'Stop'
$Destino = Join-Path $env:SystemRoot 'Ilha'
$Exe     = Join-Path $Destino 'Ilha.exe'

try {
    if (-not (Test-Path (Join-Path $Origem 'Ilha.exe'))) {
        throw "Não achei Ilha.exe em '$Origem'. Rode o 2-compilar.bat primeiro."
    }

    Write-Host '> Fechando a ilha, se estiver aberta...'
    Get-Process -Name 'Ilha' -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 800   # a ilha nativa fecha sozinha e devolve o espaço da barra de cima
    cmd /c "taskkill /im IlhaNativa.exe >nul 2>nul"   # por bem primeiro: ela pode estar aberta sozinha
    Start-Sleep -Milliseconds 700
    Get-Process -Name 'IlhaNativa' -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500

    Write-Host "> Copiando para $Destino..."
    New-Item -ItemType Directory -Force -Path $Destino | Out-Null
    Copy-Item -Path (Join-Path $Origem '*') -Destination $Destino -Recurse -Force -Exclude .novo, .velho

    Write-Host '> Preparando a pasta dos estilos visuais...'
    $estilos = Join-Path $env:SystemRoot 'Resources\Themes\Ilha'
    New-Item -ItemType Directory -Force -Path $estilos | Out-Null
    icacls $estilos /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null   # usuários comuns podem gravar os estilos gerados

    Write-Host '> Registrando para iniciar com o Windows...'
    $acao      = New-ScheduledTaskAction -Execute (Join-Path $Destino 'IlhaNativa.exe')   # ela chama o Ilha.exe se precisar
    $gatilho   = New-ScheduledTaskTrigger -AtLogOn
    $principal = New-ScheduledTaskPrincipal -GroupId 'S-1-5-32-545' -RunLevel Limited   # grupo "Usuários"
    $ajustes   = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
                    -ExecutionTimeLimit ([TimeSpan]::Zero) -Hidden -Priority 4   # a comum, 7, deixa a ilha por último
    Register-ScheduledTask -TaskName 'Ilha' -TaskPath '\Personalizacao\' -Action $acao `
        -Principal $principal -Settings $ajustes -Force | Out-Null
    # A do login é outra: quem desligou "Abrir ao ligar o Windows" no menu da ilha não quer que ela abra
    $acao = New-ScheduledTaskAction -Execute (Join-Path $Destino 'IlhaNativa.exe') -Argument '--ao-ligar'
    Register-ScheduledTask -TaskName 'IlhaAoLigar' -TaskPath '\Personalizacao\' -Action $acao -Trigger $gatilho `
        -Principal $principal -Settings $ajustes -Force | Out-Null
    # Se ela já abria pela pasta "publicar", agora é a instalada que abre
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Ilha' -ErrorAction SilentlyContinue

    Write-Host '> Adicionando "Central de Personalização" ao clique direito da área de trabalho...'
    Remove-Item -Path 'Registry::HKEY_CLASSES_ROOT\DesktopBackground\Shell\Ilha' -Recurse -Force -ErrorAction SilentlyContinue  # nome antigo
    $chave = 'Registry::HKEY_CLASSES_ROOT\DesktopBackground\Shell\CentralPersonalizacao'
    New-Item -Path $chave -Force | Out-Null
    Set-ItemProperty -Path $chave -Name 'MUIVerb'  -Value 'Central de Personalização'
    Set-ItemProperty -Path $chave -Name 'Icon'     -Value "$Exe,0"
    Set-ItemProperty -Path $chave -Name 'Position' -Value 'Bottom'
    New-Item -Path "$chave\command" -Value "`"$Exe`" --config" -Force | Out-Null

    Write-Host '> Criando atalhos no menu Iniciar...'
    $programas = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'
    $shell = New-Object -ComObject WScript.Shell
    foreach ($item in @(
        @('Central de Personalização', '--config', 'Temas, estilos, cores e a ilha'),
        @('Otimizar o PC', '--otimizar', 'Limpa o disco, libera memória e acelera o processador'),
        @('Mixer de volume', '--mixer', 'Volume de cada app')
    )) {
        $atalho = $shell.CreateShortcut((Join-Path $programas ($item[0] + '.lnk')))
        $atalho.TargetPath = $Exe
        $atalho.Arguments = $item[1]
        $atalho.Description = $item[2]
        $atalho.IconLocation = "$Exe,0"
        $atalho.Save()
    }

    Write-Host ''
    Write-Host 'No Windows 11, opções novas do clique direito ficam escondidas em "Mostrar mais opções".'
    $resp = Read-Host 'Quer voltar o menu de clique direito completo (estilo Windows 10)? (s/n)'
    if ($resp -match '^[sS]') {
        $clsid = 'HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32'
        New-Item -Path $clsid -Value '' -Force | Out-Null
        Write-Host '> Reiniciando o Explorer...'
        Stop-Process -Name explorer -Force
        Start-Sleep -Seconds 2
        if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
        Start-Sleep -Seconds 2
    }

    Write-Host '> Abrindo a ilha...'
    # Abre pela tarefa agendada: assim a ilha roda como usuário normal, nunca como administrador
    # (como administrador o Windows bloqueia arrastar coisas para o dock).
    try {
        Start-ScheduledTask -TaskPath '\Personalizacao\' -TaskName 'Ilha'
    } catch {
        Start-Process explorer.exe -ArgumentList "`"$(Join-Path $Destino 'IlhaNativa.exe')`""
    }

    Write-Host ''
    Write-Host 'Pronto! A ilha está instalada e vai abrir sozinha toda vez que você entrar no Windows.' -ForegroundColor Green
}
catch {
    Write-Host ''
    Write-Host "Erro: $($_.Exception.Message)" -ForegroundColor Red
}

Read-Host 'Aperte Enter para fechar'
