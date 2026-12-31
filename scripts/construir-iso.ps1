# =====================================================================
#  Construtor do Windows personalizado
#  Pega o ISO oficial, tira os apps e as propagandas que o Windows
#  coloca, desliga telemetria/Copilot/Recall/sugestões, deixa o sistema
#  mais leve, coloca a Ilha e a Central de Personalização, deixa só a
#  edição escolhida, comprime e gera um ISO novo.
#  Nada é instalado no seu PC: tudo acontece numa cópia.
# =====================================================================
#Requires -RunAsAdministrator
param(
    [string]$Iso = '',
    [string]$Edicao = 'Pro',
    [string]$Trabalho = 'C:\IsoTrabalho'
)

# ---------------------------------------------------------------------
#  APPS QUE SAEM (edite à vontade: é só apagar ou acrescentar linhas)
#  Os nomes aceitam * no fim. Ficam: Loja, Fotos, Calculadora, Bloco
#  de Notas, Paint, Terminal, Relógio, Gravador, Media Player, Xbox,
#  Ferramenta de Captura, Câmera, Edge e o que não estiver aqui.
# ---------------------------------------------------------------------
$AppsParaRemover = @(
    'Clipchamp.Clipchamp*'                        # editor de vídeo
    'Microsoft.BingNews*'                         # Notícias
    'Microsoft.BingWeather*'                      # Clima
    'Microsoft.BingSearch*'                       # Pesquisa Bing
    'Microsoft.Copilot*'                           # Copilot
    'Microsoft.Windows.Ai.Copilot.Provider*'
    'Microsoft.GetHelp*'                          # Obter Ajuda
    'Microsoft.Getstarted*'                       # Dicas
    'Microsoft.MicrosoftOfficeHub*'               # Microsoft 365 (propaganda do Office)
    'Microsoft.MicrosoftSolitaireCollection*'     # Paciência
    'Microsoft.MicrosoftJournal*'
    'Microsoft.People*'
    'Microsoft.PowerAutomateDesktop*'
    'Microsoft.Todos*'                            # Microsoft To Do
    'Microsoft.WindowsFeedbackHub*'               # Hub de Comentários
    'Microsoft.WindowsMaps*'                      # Mapas
    'Microsoft.ZuneVideo*'                        # Filmes e TV
    'Microsoft.YourPhone*'                        # Vincular ao Celular
    'Microsoft.OutlookForWindows*'                # Outlook novo
    'Microsoft.windowscommunicationsapps*'        # Email e Calendário antigos
    'Microsoft.549981C3F5F10*'                    # Cortana
    'Microsoft.Windows.DevHome*'                  # Dev Home
    'Microsoft.MixedReality.Portal*'
    'Microsoft.StartExperiencesApp*'              # Microsoft Start
    'MicrosoftWindows.Client.WebExperience*'      # Widgets
    'MicrosoftCorporationII.QuickAssist*'         # Assistência Rápida
    'MicrosoftCorporationII.MicrosoftFamily*'     # Family Safety
    'MicrosoftTeams*'
    'MSTeams*'
)

# Recursos opcionais antigos que quase ninguém usa
$RecursosParaRemover = @(
    'App.StepsRecorder*'             # Gravador de Passos
    'MathRecognizer*'                # Reconhecedor de matemática
    'Browser.InternetExplorer*'      # Internet Explorer
    'Microsoft.Windows.WordPad*'
)

# =====================================================================
$ErrorActionPreference = 'Stop'
$Montagem  = Join-Path $Trabalho 'montagem'
$PastaIso  = Join-Path $Trabalho 'iso'
$Log       = Join-Path $Trabalho 'construtor.log'
$Oscdimg   = "${env:ProgramFiles(x86)}\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg\oscdimg.exe"
$colmeiasCarregadas = @()

function Passo($texto) { Write-Host ''; Write-Host "==> $texto" -ForegroundColor Cyan }
function Info($texto)  { Write-Host "    $texto" }
function Reg([string[]]$argumentos) { & reg.exe @argumentos | Out-Null }

function CarregarColmeia($nome, $arquivo) {
    Reg @('load', "HKLM\$nome", $arquivo)
    $script:colmeiasCarregadas += $nome
}
function DescarregarColmeias {
    [gc]::Collect(); [gc]::WaitForPendingFinalizers()
    foreach ($nome in $script:colmeiasCarregadas) { & reg.exe unload "HKLM\$nome" | Out-Null }
    $script:colmeiasCarregadas = @()
}
function Dword($chave, $nome, $valor) {
    Reg @('add', $chave, '/v', $nome, '/t', 'REG_DWORD', '/d', "$valor", '/f')
}
function Texto($chave, $nome, $valor) {
    if ($nome) { Reg @('add', $chave, '/v', $nome, '/t', 'REG_SZ', '/d', $valor, '/f') }
    else       { Reg @('add', $chave, '/ve', '/t', 'REG_SZ', '/d', $valor, '/f') }
}

try {
    New-Item -ItemType Directory -Force -Path $Trabalho | Out-Null
    Start-Transcript -Path $Log -Force | Out-Null

    # -------------------------------------------------- Verificações
    Passo 'Verificando o que é preciso'
    if (-not (Test-Path $Oscdimg)) {
        Write-Host ''
        Write-Host 'Falta o "oscdimg", a ferramenta da Microsoft que monta o ISO.' -ForegroundColor Yellow
        Write-Host 'Instale o "Windows ADK" e marque SÓ "Ferramentas de Implantação" (Deployment Tools).' -ForegroundColor Yellow
        Write-Host 'Vou abrir a página de download. Depois é só rodar este construtor de novo.' -ForegroundColor Yellow
        Start-Process 'https://learn.microsoft.com/windows-hardware/get-started/adk-install'
        throw 'oscdimg não encontrado.'
    }

    if (-not $Iso) {
        Add-Type -AssemblyName System.Windows.Forms
        $dialogo = New-Object System.Windows.Forms.OpenFileDialog
        $dialogo.Title = 'Escolha o ISO oficial do Windows 11'
        $dialogo.Filter = 'Imagem ISO (*.iso)|*.iso'
        if ($dialogo.ShowDialog() -ne 'OK') { throw 'Nenhum ISO escolhido.' }
        $Iso = $dialogo.FileName
    }
    if (-not (Test-Path $Iso)) { throw "ISO não encontrado: $Iso" }
    $Saida = Join-Path (Split-Path $Iso) 'Windows11-Personalizado.iso'

    $unidade = (Split-Path $Trabalho -Qualifier).TrimEnd(':')
    $livreGB = [math]::Round((Get-PSDrive $unidade).Free / 1GB, 1)
    Info "Espaço livre em ${unidade}: $livreGB GB"
    if ($livreGB -lt 25) { throw "Preciso de pelo menos 25 GB livres em ${unidade}: (tem $livreGB GB). Libere espaço ou use -Trabalho em outro disco." }

    $PastaIlha = Join-Path (Split-Path $PSScriptRoot -Parent) 'publicar'
    $incluirIlha = $false
    if (Test-Path (Join-Path $PastaIlha 'Ilha.exe')) {
        # As duas partes precisam ir juntas: sem o IlhaNativa.exe, volta a versão antiga, que pesa mais
        if (-not (Test-Path (Join-Path $PastaIlha 'IlhaNativa.exe'))) {
            throw 'Falta o IlhaNativa.exe na pasta "publicar". Rode o 2-compilar.bat e tente de novo.'
        }
        # O 2-compilar.bat deixa este arquivo no fim; antes dele, vale a data do Ilha.exe
        $marca = Join-Path $PastaIlha 'compilado.txt'
        if (-not (Test-Path $marca)) { $marca = Join-Path $PastaIlha 'Ilha.exe' }
        $compilado = (Get-Item $marca).LastWriteTime
        $raiz = Split-Path $PSScriptRoot -Parent
        $codigo = Get-ChildItem (Join-Path $raiz 'IlhaRust\ilha\src'), (Join-Path $raiz 'IlhaRust\nucleo\src'), (Join-Path $raiz 'Ilha') -Recurse -File -Include *.rs, *.cs, *.xaml -ErrorAction SilentlyContinue |
                  Where-Object { $_.FullName -notmatch '\\(obj|bin)\\' } | Sort-Object LastWriteTime | Select-Object -Last 1
        if ($codigo -and $codigo.LastWriteTime -gt $compilado) {
            Write-Host '    O código mudou depois da última compilação: a ISO sairia com uma versão antiga da ilha.' -ForegroundColor Yellow
            if ((Read-Host '    Continuar mesmo assim? (s/n)') -notmatch '^[sS]') { throw 'Rode o 2-compilar.bat e tente de novo.' }
        }
        $incluirIlha = (Read-Host 'Colocar a Ilha e a Central de Personalização dentro do Windows? (s/n)') -match '^[sS]'
    } else {
        Info 'Ilha.exe não encontrada em "publicar" (rode o 2-compilar.bat antes se quiser a ilha no ISO).'
    }
    $removerOneDrive   = (Read-Host 'Impedir a instalação automática do OneDrive? (s/n)') -match '^[sS]'
    Write-Host ''
    Write-Host 'Conta do Windows (local, sem conta Microsoft):' -ForegroundColor Cyan
    $nomeUsuario = (Read-Host 'Nome do usuário (Enter = Usuario)').Trim()
    $nomeUsuario = ($nomeUsuario -replace '[\\/\[\]:;|=,+*?<>"@]', '')
    if ($nomeUsuario.Length -eq 0) { $nomeUsuario = 'Usuario' }
    if ($nomeUsuario.Length -gt 20) { $nomeUsuario = $nomeUsuario.Substring(0, 20) }
    Write-Host '    A senha fica gravada em texto no pendrive. Se preferir, deixe em branco e crie depois' -ForegroundColor DarkGray
    Write-Host '    em Configurações > Contas > Opções de entrada.' -ForegroundColor DarkGray
    $senhaUsuario = Read-Host 'Senha (Enter = sem senha)'

    $ignorarRequisitos = (Read-Host 'Pular a verificação de TPM/processador/Secure Boot (para PCs antigos)? (s/n)') -match '^[sS]'
    Write-Host ''
    Write-Host 'Drivers dentro da ISO: assim o Windows novo já sobe com rede (e o resto) funcionando, sem precisar de internet.'
    Write-Host '  1 = só os drivers de REDE deste PC (cabo, Wi-Fi e Bluetooth)   [recomendado]'
    Write-Host '  2 = TODOS os drivers deste PC (use se a ISO for para este mesmo PC; deixa a ISO maior)'
    Write-Host '  3 = nenhum'
    $driversNaIso = (Read-Host 'Escolha (Enter = 1)').Trim()
    if ($driversNaIso -notin '1','2','3') { $driversNaIso = '1' }
    $incluirWindhawk = (Read-Host 'Incluir o Windhawk (necessário para o tema de dentro das janelas: botões e barras de rolagem por estilo)? (s/n)') -match '^[sS]'
    $ajustesDeJogos = (Read-Host 'Aplicar os ajustes para jogos (Modo de Jogo, mouse sem aceleração, sem atalho das Teclas de Aderência)? (s/n)') -match '^[sS]'

    # -------------------------------------------------- Copiar o ISO
    Passo 'Copiando os arquivos do ISO'
    if (Test-Path $PastaIso) { Remove-Item $PastaIso -Recurse -Force }
    $montado = Mount-DiskImage -ImagePath $Iso -PassThru
    $letra = ($montado | Get-Volume).DriveLetter
    & robocopy.exe "${letra}:\" $PastaIso /E /NFL /NDL /NJH /NJS /NP | Out-Null
    Dismount-DiskImage -ImagePath $Iso | Out-Null
    Get-ChildItem $PastaIso -Recurse -File | ForEach-Object { $_.IsReadOnly = $false }

    # -------------------------------------------------- Escolher a edição
    Passo "Separando só a edição Windows 11 $Edicao"
    $origem = Join-Path $PastaIso 'sources\install.wim'
    if (-not (Test-Path $origem)) { $origem = Join-Path $PastaIso 'sources\install.esd' }
    $imagens = Get-WindowsImage -ImagePath $origem
    $alvo = $imagens | Where-Object { $_.ImageName -eq "Windows 11 $Edicao" } | Select-Object -First 1
    if (-not $alvo) {
        $imagens | ForEach-Object { Info "$($_.ImageIndex) - $($_.ImageName)" }
        $indice = [int](Read-Host 'Não achei a edição. Digite o número da edição que você quer')
        $alvo = $imagens | Where-Object { $_.ImageIndex -eq $indice }
    }
    Info "Edição: $($alvo.ImageName)"
    $wim = Join-Path $Trabalho 'install.wim'
    if (Test-Path $wim) { Remove-Item $wim -Force }
    Export-WindowsImage -SourceImagePath $origem -SourceIndex $alvo.ImageIndex -DestinationImagePath $wim -CompressionType max | Out-Null
    Remove-Item $origem -Force

    # -------------------------------------------------- Abrir a imagem
    Passo 'Abrindo a imagem do Windows (demora alguns minutos)'
    if (Test-Path $Montagem) { Remove-Item $Montagem -Recurse -Force }
    New-Item -ItemType Directory -Path $Montagem | Out-Null
    Mount-WindowsImage -ImagePath $wim -Index 1 -Path $Montagem | Out-Null

    # -------------------------------------------------- Remover apps
    Passo 'Removendo apps que vêm de fábrica'
    $instalados = Get-AppxProvisionedPackage -Path $Montagem
    foreach ($app in $instalados) {
        if ($AppsParaRemover | Where-Object { $app.DisplayName -like $_ }) {
            Info "- $($app.DisplayName)"
            try { Remove-AppxProvisionedPackage -Path $Montagem -PackageName $app.PackageName | Out-Null }
            catch { Info "  (não deu para remover: $($_.Exception.Message))" }
        }
    }

    Passo 'Removendo recursos antigos'
    foreach ($recurso in (Get-WindowsCapability -Path $Montagem | Where-Object State -eq 'Installed')) {
        if ($RecursosParaRemover | Where-Object { $recurso.Name -like $_ }) {
            Info "- $($recurso.Name)"
            try { Remove-WindowsCapability -Path $Montagem -Name $recurso.Name | Out-Null }
            catch { Info "  (não deu para remover: $($_.Exception.Message))" }
        }
    }

    # -------------------------------------------------- Drivers
    # Rede sempre que possível: sem driver de rede o Windows novo não baixa mais nada.
    $pastaDrivers = Join-Path $Trabalho 'drivers'
    if (Test-Path $pastaDrivers) { Remove-Item $pastaDrivers -Recurse -Force }
    New-Item -ItemType Directory -Path $pastaDrivers | Out-Null
    if ($driversNaIso -ne '3') {
        Passo 'Copiando drivers deste PC para dentro da ISO'
        try {
            $classesDeRede = 'Net','Bluetooth','NetTrans','NetClient','NetService'
            foreach ($driver in (Get-WindowsDriver -Online)) {
                if ($driversNaIso -eq '1' -and $driver.ClassName -notin $classesDeRede) { continue }
                $destino = Join-Path $pastaDrivers ($driver.Driver -replace '\.inf$','')
                New-Item -ItemType Directory -Force -Path $destino | Out-Null
                & pnputil.exe /export-driver $driver.Driver $destino | Out-Null
                Info "- $($driver.ClassName): $($driver.ProviderName) ($($driver.OriginalFileName | Split-Path -Leaf))"
            }
        } catch { Info "  (não consegui copiar os drivers deste PC: $($_.Exception.Message))" }
    }
    # Drivers de outros PCs: é só colocar as pastas (com os arquivos .inf) em "drivers-extras", ao lado deste script
    $extras = Join-Path $PSScriptRoot 'drivers-extras'
    if ((Test-Path $extras) -and (Get-ChildItem $extras -Recurse -Filter *.inf -ErrorAction SilentlyContinue)) {
        Info 'Incluindo também o que está na pasta drivers-extras'
        Copy-Item $extras (Join-Path $pastaDrivers 'extras') -Recurse -Force
    }
    if (Get-ChildItem $pastaDrivers -Recurse -Filter *.inf -ErrorAction SilentlyContinue) {
        Passo 'Colocando os drivers dentro do Windows da ISO'
        try { Add-WindowsDriver -Path $Montagem -Driver $pastaDrivers -Recurse | Out-Null }
        catch { Info "  (algum driver não entrou: $($_.Exception.Message))" }
        # Uma cópia fica em C:\Drivers\Rede do Windows novo, para a Central reinstalar se um dia a rede sumir
        $copia = Join-Path $Montagem 'Drivers\Rede'
        New-Item -ItemType Directory -Force -Path $copia | Out-Null
        Copy-Item (Join-Path $pastaDrivers '*') $copia -Recurse -Force
    } else {
        Info 'Nenhum driver para incluir.'
    }

    # -------------------------------------------------- Ajustes de registro
    Passo 'Desligando propagandas, sugestões, telemetria e Copilot'
    CarregarColmeia 'zSOFTWARE' "$Montagem\Windows\System32\config\SOFTWARE"
    CarregarColmeia 'zSYSTEM'   "$Montagem\Windows\System32\config\SYSTEM"
    CarregarColmeia 'zUSUARIO'  "$Montagem\Users\Default\ntuser.dat"

    $pol = 'HKLM\zSOFTWARE\Policies\Microsoft\Windows'
    Dword "$pol\DataCollection" 'AllowTelemetry' 0                     # telemetria no mínimo
    Dword "$pol\CloudContent" 'DisableWindowsConsumerFeatures' 1       # não instala jogos/apps sozinho
    Dword "$pol\CloudContent" 'DisableConsumerAccountStateContent' 1
    Dword "$pol\CloudContent" 'DisableCloudOptimizedContent' 1
    Dword "$pol\Windows Chat" 'ChatIcon' 3                             # sem ícone do Teams/Chat
    Dword 'HKLM\zSOFTWARE\Policies\Microsoft\Dsh' 'AllowNewsAndInterests' 0   # sem Widgets
    Dword "$pol\WindowsCopilot" 'TurnOffWindowsCopilot' 1
    Dword 'HKLM\zSOFTWARE\Microsoft\Windows\CurrentVersion\OOBE' 'BypassNRO' 1  # permite instalar sem internet

    # Impede que o Windows Update reinstale o Outlook novo e o Dev Home
    Reg @('delete', 'HKLM\zSOFTWARE\Microsoft\WindowsUpdate\Orchestrator\UScheduler_Oobe\OutlookUpdate', '/f')
    Reg @('delete', 'HKLM\zSOFTWARE\Microsoft\WindowsUpdate\Orchestrator\UScheduler_Oobe\DevHomeUpdate', '/f')

    # Para cada usuário novo
    $usu = 'HKLM\zUSUARIO\Software'
    Dword "$usu\Policies\Microsoft\Windows\WindowsCopilot" 'TurnOffWindowsCopilot' 1
    Dword "$usu\Policies\Microsoft\Windows\Explorer" 'DisableSearchBoxSuggestions' 1   # pesquisa sem Bing
    Dword "$usu\Microsoft\Windows\CurrentVersion\AdvertisingInfo" 'Enabled' 0
    Dword "$usu\Microsoft\Windows\CurrentVersion\Explorer\Advanced" 'Start_IrisRecommendations' 0
    Dword "$usu\Microsoft\Windows\CurrentVersion\Explorer\Advanced" 'TaskbarMn' 0
    $cdm = "$usu\Microsoft\Windows\CurrentVersion\ContentDeliveryManager"
    foreach ($nome in 'ContentDeliveryAllowed','FeatureManagementEnabled','OemPreInstalledAppsEnabled',
                      'PreInstalledAppsEnabled','PreInstalledAppsEverEnabled','SilentInstalledAppsEnabled',
                      'SoftLandingEnabled','SubscribedContentEnabled','SystemPaneSuggestionsEnabled',
                      'SubscribedContent-310093Enabled','SubscribedContent-338388Enabled',
                      'SubscribedContent-338389Enabled','SubscribedContent-338393Enabled',
                      'SubscribedContent-353694Enabled','SubscribedContent-353696Enabled') {
        Dword $cdm $nome 0
    }

    if ($removerOneDrive) {
        Info '- OneDrive não vai se instalar sozinho'
        Reg @('delete', "$usu\Microsoft\Windows\CurrentVersion\Run", '/v', 'OneDriveSetup', '/f')
    }

    if ($ignorarRequisitos) {
        Info '- Verificação de TPM/processador desligada'
        foreach ($nome in 'BypassTPMCheck','BypassSecureBootCheck','BypassRAMCheck','BypassCPUCheck','BypassStorageCheck') {
            Dword 'HKLM\zSYSTEM\Setup\LabConfig' $nome 1
        }
        Dword 'HKLM\zSYSTEM\Setup\MoSetup' 'AllowUpgradesWithUnsupportedTPMOrCPU' 1
    }

    # -------------------------------------------------- Mais leve
    Passo 'Deixando o sistema mais leve'
    Dword 'HKLM\zSOFTWARE\Microsoft\Windows\CurrentVersion\ReserveManager' 'ShippedWithReserves' 0   # devolve ~7 GB de "armazenamento reservado"
    Dword "$pol\DeliveryOptimization" 'DODownloadMode' 0           # não usa sua internet para enviar atualizações a outros PCs
    Dword "$pol\WindowsAI" 'DisableAIDataAnalysis' 1               # sem Recall (capturas de tela constantes)
    Dword "$pol\WindowsAI" 'AllowRecallEnablement' 0
    Dword 'HKLM\zSOFTWARE\Policies\Microsoft\Edge' 'StartupBoostEnabled' 0   # Edge não fica aberto escondido
    Dword 'HKLM\zSOFTWARE\Policies\Microsoft\Edge' 'BackgroundModeEnabled' 0
    Dword "$usu\Microsoft\Windows\CurrentVersion\GameDVR" 'AppCaptureEnabled' 0   # sem gravação de fundo do Xbox Game Bar
    Dword 'HKLM\zUSUARIO\System\GameConfigStore' 'GameDVR_Enabled' 0
    Dword "$usu\Microsoft\Windows\CurrentVersion\Explorer\Advanced" 'ShowCopilotButton' 0

    # -------------------------------------------------- Jogos
    # Só ajustes conhecidos e fáceis de desfazer nas Configurações. Nada que mexa com anti-cheat.
    # Os apps do Xbox, a Game Bar e os Serviços de Jogos NÃO são removidos (o Game Pass precisa deles).
    if ($ajustesDeJogos) {
        Passo 'Aplicando os ajustes para jogos'
        Dword "$usu\Microsoft\GameBar" 'AutoGameModeEnabled' 1          # Modo de Jogo ligado
        Dword "$usu\Microsoft\GameBar" 'AllowAutoGameMode' 1
        Dword 'HKLM\zSYSTEM\ControlSet001\Control\GraphicsDrivers' 'HwSchMode' 2   # agendamento de GPU acelerado por hardware (se a placa suportar)
        Texto "$usu\Microsoft\DirectX\UserGpuPreferences" 'DirectXUserGlobalSettings' 'SwapEffectUpgradeEnable=1;'   # otimizações para jogos em janela
        Texto 'HKLM\zUSUARIO\Control Panel\Mouse' 'MouseSpeed' '0'        # mouse sem aceleração ("precisão do ponteiro" desligada)
        Texto 'HKLM\zUSUARIO\Control Panel\Mouse' 'MouseThreshold1' '0'
        Texto 'HKLM\zUSUARIO\Control Panel\Mouse' 'MouseThreshold2' '0'
        Texto 'HKLM\zUSUARIO\Control Panel\Accessibility\StickyKeys' 'Flags' '506'       # Shift 5x não abre mais as Teclas de Aderência
        Texto 'HKLM\zUSUARIO\Control Panel\Accessibility\Keyboard Response' 'Flags' '122' # nem as Teclas de Filtragem
        Texto 'HKLM\zUSUARIO\Control Panel\Accessibility\ToggleKeys' 'Flags' '58'
        Dword 'HKLM\zSOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile' 'SystemResponsiveness' 10   # menos CPU reservada para tarefas de fundo
    }

    # -------------------------------------------------- Ilha e Central
    if ($incluirIlha) {
        Passo 'Colocando a Ilha e a Central de Personalização no sistema'
        $destino = Join-Path $Montagem 'Windows\Ilha'
        New-Item -ItemType Directory -Force -Path $destino | Out-Null
        Copy-Item -Path (Join-Path $PastaIlha '*') -Destination $destino -Recurse -Force -Exclude *.pdb, .novo, .velho
        # Pasta onde a Central grava os estilos visuais gerados (usuários comuns podem escrever)
        $estilos = Join-Path $Montagem 'Windows\Resources\Themes\Ilha'
        New-Item -ItemType Directory -Force -Path $estilos | Out-Null
        icacls $estilos /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
        $exe = 'C:\Windows\Ilha\Ilha.exe'

        # Abre sozinha em todo login, para qualquer usuário
        Texto 'HKLM\zSOFTWARE\Microsoft\Windows\CurrentVersion\Run' 'Ilha' 'C:\Windows\Ilha\IlhaNativa.exe --ao-ligar'

        # "Central de Personalização" no clique direito da área de trabalho
        $menu = 'HKLM\zSOFTWARE\Classes\DesktopBackground\Shell\CentralPersonalizacao'
        Texto $menu 'MUIVerb' 'Central de Personalização'
        Texto $menu 'Icon' "$exe,0"
        Texto $menu 'Position' 'Bottom'
        Texto "$menu\command" '' "`"$exe`" --config"

        # Atalhos no menu Iniciar (como apps do próprio sistema)
        $programas = Join-Path $Montagem 'ProgramData\Microsoft\Windows\Start Menu\Programs'
        New-Item -ItemType Directory -Force -Path $programas | Out-Null
        $shell = New-Object -ComObject WScript.Shell
        foreach ($item in @(
            @('Central de Personalização', '--config', 'Temas, estilos, cores e a ilha'),
            @('Otimizar o PC', '--otimizar', 'Limpa o disco, libera memória e acelera o processador'),
            @('Mixer de volume', '--mixer', 'Volume de cada app')
        )) {
            $atalho = $shell.CreateShortcut((Join-Path $programas ($item[0] + '.lnk')))
            $atalho.TargetPath = $exe
            $atalho.Arguments = $item[1]
            $atalho.Description = $item[2]
            $atalho.IconLocation = "$exe,0"
            $atalho.Save()
        }
    }

    # -------------------------------------------------- Primeiro login
    # Roda uma vez, no primeiro login, como administrador. Cada parte acrescenta as linhas dela.
    $temPrimeiroUso = $false
    $extras = Join-Path $Montagem 'Windows\Ilha\Extras'
    $primeiroUso = @'
@echo off
rem Primeiro uso do Windows personalizado.
set "E=%~dp0"

'@
    if ($incluirIlha) {
        # O Windows so deixa contar o FPS dos jogos quem esta neste grupo ("Usuarios de log de desempenho").
        # Vale a partir do segundo login.
        $primeiroUso += @'
powershell -NoProfile -Command "Add-LocalGroupMember -SID 'S-1-5-32-559' -Member $env:USERNAME -ErrorAction SilentlyContinue"

'@
        $temPrimeiroUso = $true
    }

    # -------------------------------------------------- Windhawk (tema de dentro das janelas)
    if ($incluirWindhawk) {
        Passo 'Baixando o Windhawk do site oficial (GitHub do projeto)'
        New-Item -ItemType Directory -Force -Path $extras | Out-Null
        try {
            $ProgressPreference = 'SilentlyContinue'
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/ramensoftware/windhawk/releases/latest/download/windhawk_setup.exe' -OutFile (Join-Path $extras 'windhawk_setup.exe')

            # Configuração pronta (com o mod "UXTheme hook" já ligado), capturada pelo 6-capturar-windhawk.bat
            $pronto = Join-Path $PSScriptRoot 'windhawk-pronto'
            if (Test-Path (Join-Path $pronto 'windhawk.reg')) {
                Copy-Item $pronto (Join-Path $extras 'windhawk-pronto') -Recurse -Force
                Info '- Windhawk entra já configurado (pasta windhawk-pronto encontrada).'
            } else {
                Info '- Windhawk entra instalado, mas sem o mod ligado: no Windows novo, abra o Windhawk e instale o mod "UXTheme hook" uma vez.'
                Info '  (Para ele já vir ligado, rode o 6-capturar-windhawk.bat num Windows onde o mod funciona e refaça a ISO.)'
            }

            $primeiroUso += @'
if exist "%E%windhawk_setup.exe" start "" /wait "%E%windhawk_setup.exe" /S /STANDARD
if exist "%E%windhawk-pronto\windhawk.reg" (
  net stop Windhawk >nul 2>&1
  taskkill /f /im windhawk.exe >nul 2>&1
  robocopy "%E%windhawk-pronto\ProgramData" "%ProgramData%\Windhawk" /E /NFL /NDL /NJH /NJS >nul
  reg import "%E%windhawk-pronto\windhawk.reg" >nul 2>&1
  net start Windhawk >nul 2>&1
)

'@
            $temPrimeiroUso = $true
        } catch {
            Info "  (não consegui baixar o Windhawk: $($_.Exception.Message). A ISO segue sem ele.)"
        }
    }

    if ($temPrimeiroUso) {
        New-Item -ItemType Directory -Force -Path $extras | Out-Null
        $texto = ($primeiroUso + "exit /b 0`r`n") -replace "`r?`n", "`r`n"
        [System.IO.File]::WriteAllText((Join-Path $extras 'primeiro-uso.cmd'), $texto, [System.Text.Encoding]::ASCII)
    }

    DescarregarColmeias

    # -------------------------------------------------- Limpar
    Passo 'Limpando restos de atualizações (pode demorar bastante)'
    & dism.exe /Image:$Montagem /Cleanup-Image /StartComponentCleanup /ResetBase | Out-Null

    Passo 'Fechando a imagem e salvando'
    Dismount-WindowsImage -Path $Montagem -Save | Out-Null

    # O instalador também precisa pular a verificação, se você pediu
    if ($ignorarRequisitos) {
        Passo 'Ajustando o instalador para PCs sem TPM'
        $boot = Join-Path $PastaIso 'sources\boot.wim'
        Mount-WindowsImage -ImagePath $boot -Index 2 -Path $Montagem | Out-Null
        CarregarColmeia 'zSYSTEM' "$Montagem\Windows\System32\config\SYSTEM"
        foreach ($nome in 'BypassTPMCheck','BypassSecureBootCheck','BypassRAMCheck','BypassCPUCheck','BypassStorageCheck') {
            Dword 'HKLM\zSYSTEM\Setup\LabConfig' $nome 1
        }
        DescarregarColmeias
        Dismount-WindowsImage -Path $Montagem -Save | Out-Null
    }

    # -------------------------------------------------- Comprimir
    Passo 'Comprimindo ao máximo (a parte mais demorada: 20 a 60 minutos)'
    $esd = Join-Path $PastaIso 'sources\install.esd'
    & dism.exe /Export-Image /SourceImageFile:$wim /SourceIndex:1 /DestinationImageFile:$esd /Compress:recovery /CheckIntegrity
    if ($LASTEXITCODE -ne 0) { throw 'A compressão falhou (veja o log).' }
    Remove-Item $wim -Force

    # -------------------------------------------------- Instalação sem conta Microsoft
    Passo "Criando a instalação com conta local ($nomeUsuario)"
    $chaveGenerica = switch ($Edicao) {
        'Pro'  { 'VK7JG-NPHTM-C97JM-9MPGT-3V66T' }   # chave genérica de instalação da Microsoft (não ativa o Windows)
        'Home' { 'YTMG3-N6DKC-DKB77-7M9GH-8HVX7' }
        default { '' }
    }
    $blocoChave = if ($chaveGenerica) {
        "<ProductKey><Key>$chaveGenerica</Key><WillShowUI>OnError</WillShowUI></ProductKey>"
    } else { '' }
    $nomeXml  = [System.Security.SecurityElement]::Escape($nomeUsuario)
    $senhaXml = [System.Security.SecurityElement]::Escape($senhaUsuario)
    $blocoPrimeiroUso = if ($temPrimeiroUso) {
        '<FirstLogonCommands><SynchronousCommand wcm:action="add"><Order>1</Order><Description>Primeiro uso</Description>' +
        '<CommandLine>cmd /c C:\Windows\Ilha\Extras\primeiro-uso.cmd</CommandLine></SynchronousCommand></FirstLogonCommands>'
    } else { '' }
    $comp = 'processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"'

    $respostas = @"
<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
  <settings pass="windowsPE">
    <component name="Microsoft-Windows-International-Core-WinPE" $comp>
      <SetupUILanguage><UILanguage>pt-BR</UILanguage></SetupUILanguage>
      <InputLocale>0416:00010416</InputLocale>
      <SystemLocale>pt-BR</SystemLocale>
      <UILanguage>pt-BR</UILanguage>
      <UserLocale>pt-BR</UserLocale>
    </component>
    <component name="Microsoft-Windows-Setup" $comp>
      <UserData>
        <AcceptEula>true</AcceptEula>
        $blocoChave
      </UserData>
    </component>
  </settings>
  <settings pass="oobeSystem">
    <component name="Microsoft-Windows-International-Core" $comp>
      <InputLocale>0416:00010416</InputLocale>
      <SystemLocale>pt-BR</SystemLocale>
      <UILanguage>pt-BR</UILanguage>
      <UserLocale>pt-BR</UserLocale>
    </component>
    <component name="Microsoft-Windows-Shell-Setup" $comp>
      <TimeZone>E. South America Standard Time</TimeZone>
      <OOBE>
        <HideEULAPage>true</HideEULAPage>
        <HideOEMRegistrationScreen>true</HideOEMRegistrationScreen>
        <HideOnlineAccountScreens>true</HideOnlineAccountScreens>
        <HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE>
        <ProtectYourPC>3</ProtectYourPC>
      </OOBE>
      <UserAccounts>
        <LocalAccounts>
          <LocalAccount wcm:action="add">
            <Name>$nomeXml</Name>
            <DisplayName>$nomeXml</DisplayName>
            <Group>Administrators</Group>
            <Password>
              <Value>$senhaXml</Value>
              <PlainText>true</PlainText>
            </Password>
          </LocalAccount>
        </LocalAccounts>
      </UserAccounts>
      $blocoPrimeiroUso
    </component>
  </settings>
</unattend>
"@
    [System.IO.File]::WriteAllText((Join-Path $PastaIso 'autounattend.xml'), $respostas, (New-Object System.Text.UTF8Encoding($false)))
    Info 'Sem conta Microsoft, sem telas de privacidade, idioma e teclado ABNT2 já escolhidos.'
    Info 'A escolha do disco continua manual (por segurança, nada é formatado sozinho).'

    # -------------------------------------------------- Gerar o ISO
    Passo 'Gerando o ISO'
    $etfs = Join-Path $PastaIso 'boot\etfsboot.com'
    $efi  = Join-Path $PastaIso 'efi\microsoft\boot\efisys.bin'
    & $Oscdimg -m -o -u2 -udfver102 -lWIN11_PERSONALIZADO "-bootdata:2#p0,e,b$etfs#pEF,e,b$efi" $PastaIso $Saida
    if ($LASTEXITCODE -ne 0) { throw 'O oscdimg falhou (veja o log).' }
    # Deixa o Hyper-V ler o ISO (senão a máquina virtual dá "Acesso negado")
    & icacls.exe $Saida /grant '*S-1-5-83-0:(R)' | Out-Null

    $antes  = [math]::Round((Get-Item $Iso).Length / 1GB, 2)
    $depois = [math]::Round((Get-Item $Saida).Length / 1GB, 2)
    Write-Host ''
    Write-Host "Pronto! ISO original: $antes GB  ->  personalizado: $depois GB" -ForegroundColor Green
    Write-Host "Arquivo: $Saida" -ForegroundColor Green
    Write-Host 'Teste primeiro na máquina virtual antes de usar num PC de verdade.' -ForegroundColor Yellow

    if ((Read-Host "Apagar a pasta de trabalho $Trabalho para liberar espaço? (s/n)") -match '^[sS]') {
        Stop-Transcript | Out-Null
        Remove-Item $Trabalho -Recurse -Force
    }
}
catch {
    Write-Host ''
    Write-Host "Erro: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host 'Desfazendo o que ficou aberto...'
    DescarregarColmeias
    if (Test-Path $Montagem) {
        try { Dismount-WindowsImage -Path $Montagem -Discard -ErrorAction SilentlyContinue | Out-Null } catch { }
    }
    if ($Iso) { try { Dismount-DiskImage -ImagePath $Iso -ErrorAction SilentlyContinue | Out-Null } catch { } }
    Write-Host "Detalhes em: $Log"
}
finally {
    try { Stop-Transcript | Out-Null } catch { }
}

Read-Host 'Aperte Enter para fechar'
