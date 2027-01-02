# Windows personalizado + Ilha — o que foi feito e como

Documento do projeto até 5 de dezembro de 2026. Explica o que existe, como cada parte foi construída e o que ainda não foi testado.

---

## 1. O que é o projeto

Um Windows 11 próprio: leve, limpo, com várias opções de personalização e uma ilha dinâmica no topo da tela. São duas peças:

- **IlhaNativa.exe** (Rust): fica aberto e mostra a ilha, o dock, as barras, o menu Iniciar, os widgets, os painéis e as animações.
- **Ilha.exe** (C#): a Central de Personalização, a troca de estilos e as ferramentas de otimização e drivers. Abre quando é pedido. Também tem a versão antiga das peças, de reserva.
- **Construtor de ISO**: um script que pega o ISO oficial do Windows 11 e gera um ISO já limpo, com a Ilha instalada.

Regra seguida desde o começo ("caminho 2"): tudo é feito por nós e roda nativo, sem baixar programas de terceiros. A única exceção opcional é o Windhawk, usado para o tema de dentro das janelas.

---

## 2. Os arquivos da pasta

| Arquivo | Para que serve |
|---|---|
| `0-preparar-rust.bat` | Instala o Rust e as ferramentas de C++ da Microsoft. Uma vez só, no PC onde se compila. |
| `1-testar-ilha.bat` | Roda a ilha direto do código, para testar. |
| `1-testar-central.bat` | Abre a Central direto do código. |
| `2-compilar.bat` | Gera o `publicar\Ilha.exe` (não precisa de .NET instalado) e o `publicar\IlhaNativa.exe` (tudo o que fica à mostra, em Rust). |
| `3-instalar.bat` | Instala a Ilha no Windows atual (pede administrador). |
| `4-desinstalar.bat` | Remove a Ilha. |
| `5-construir-iso.bat` | Gera o ISO personalizado a partir do ISO oficial. |
| `6-capturar-windhawk.bat` | Guarda a configuração do Windhawk deste Windows para entrar na ISO. |
| `Ilha\` | O código em C#. |
| `IlhaRust\` | O código em Rust (tudo o que fica à mostra). |
| `scripts\` | Os scripts de PowerShell usados pelos .bat. |
| `scripts\drivers-extras\` | Drivers de outros PCs que você quer dentro da ISO. |

Ordem normal de trabalho: **2-compilar** (sem erro) → **3-instalar** numa máquina de teste → **5-construir-iso**.

---

## 3. Como o trabalho foi feito

- O código foi escrito pelo Claude num ambiente na nuvem e gravado direto na pasta `Downloads\IlhaWindows\IlhaWindows` do PC.
- **O Claude não consegue compilar nem rodar o programa.** O único teste real é o `2-compilar` e o uso na máquina virtual. Por isso cada entrega veio marcada como "sem compilar nem testar".
- Antes de gravar, o Claude conferia só o básico: chaves e parênteses balanceados e se os arquivos de tela (XAML) eram XML válido.
- Quando algo dava errado, a regra passou a ser: o programa grava um diagnóstico em arquivo (`%AppData%\Ilha\registro.log`, `erros.log`, `dock.txt`) em vez de pedir testes manuais repetidos.

Tecnologia: C# com WPF, .NET 10 para Windows (`net10.0-windows10.0.22621.0`), publicado em vários arquivos na pasta `publicar`. Bibliotecas externas: NAudio (volume por app) e a libmsstyle do msstyleEditor (licença MIT, copiada em `Ilha\Terceiros\libmsstyle`).

---

## 4. Organização do código

```
Ilha\
  App.xaml.cs              Ponto de entrada. Decide o modo pelo argumento:
                           (nada) ilha · --config Central · --otimizar · --drivers
                           --recursos · --rede · --limpar
  Config.cs                Todas as opções, gravadas em %AppData%\Ilha\config.json
  IslandWindow             A ilha e o "maestro" que liga e desliga as outras peças
  CentralWindow*           A Central de Personalização (4 arquivos, um por assunto)
  DockWindow*              O dock e os widgets dele
  BarraSuperiorWindow      Barra do topo (Mac, Ubuntu, Minimal...)
  BarraClassicaWindow      Barra cinza do estilo Retrô
  BarraSeteWindow          Barra dos estilos Windows 7, XP, 8 e 10
  IniciarWindow            Menu Iniciar próprio
  LancadorWindow           Grade de apps em tela cheia (ChromeOS, Console, Windows 8)
  PainelLateralWindow      Painel do estilo Painel
  PainelRapidoWindow       Painelzinho "Jogos e desempenho"
  MixerWindow              Volume por app
  OtimizadorWindow         Otimizar o PC
  DriversWindow            Drivers pelo Windows Update
  Personalizacao\          Estilos, paletas, temas, cores, sons, cursores, tema de janelas
  Otimizacao\              Limpeza, recursos do Windows, inicialização, drivers
  Servicos\                Mídia, volume, bateria, desempenho, microfone/câmera
  Shell\                   Tudo que conversa com o Windows por baixo (janelas, teclas, bandeja)
  Widgets\                 Os widgets do dock e o balão que eles abrem
scripts\
  construir-iso.ps1        O construtor da ISO
  instalar.ps1 / desinstalar.ps1
  capturar-windhawk.ps1
```

Como as peças conversam: toda mudança de opção grava o `config.json`. A ilha vigia esse arquivo; quando ele muda, ela recarrega e manda dock, barras e painéis se ajustarem. Por isso um clique num menu ou num widget vale na hora, sem a Central aberta.

---

## 5. O que existe e como foi feito

### 5.1 Ilha dinâmica

**O que faz:** pílula no topo que mostra música (capa, equalizador, controles), volume, carregador, timer, microfone/câmera em uso, hora e bateria. Acompanha o tema e some em tela cheia.

**Versão em Rust (`IlhaNativa.exe`)** — a que é usada quando o arquivo está ao lado do `Ilha.exe`:
- Quem desenha o vidro, a sombra e as animações é o compositor do Windows. O programa só acorda quando algo acontece (música, volume, mouse, configuração).
- O `Ilha.exe` abre a ilha nativa e a reabre se ela cair. Depois de 4 quedas seguidas, a ilha antiga assume, e isso fica escrito no `registro.log`.
- As opções são as mesmas do `config.json`; mudar na Central vale na hora.
- Código: `nucleo` (regras, com testes), `ilha` (janela, desenho, música, som), `crates` (vidro e animação do projeto Smooth, sem alterações).

**Barra de cima em Rust** (Mac, Ubuntu, Minimal, Terminal, Produtividade): faz parte do `IlhaNativa.exe`.
- Reserva o espaço dela no topo, como a barra de tarefas, e devolve ao fechar.
- Não fica conferindo nada: o relógio acorda uma vez por minuto; programa em uso, rede e bateria só quando o Windows avisa.
- Os botões pedem ao `Ilha.exe` que já está aberto (mensagem `Ilha.Comando`), por isso os painéis abrem na hora.
- A barra antiga (`BarraSuperiorWindow`) ficou de reserva, como a ilha antiga.

**Dock em Rust** (Mac, Ubuntu, ChromeOS e os estilos com dock que se esconde): também faz parte do `IlhaNativa.exe`.
- Mesmos apps, widgets e posição de antes, no mesmo `config.json`. Só os campos do dock são regravados.
- Vidro com desfoque de verdade no fundo; nome do app aparece em cima do ícone; ícone pula ao abrir. As peças deslizam quando algo entra, sai ou muda de lugar.
- Botão do meio abre uma janela nova. Quando um programa está chamando, o ponto dele fica âmbar.
- Não fica conferindo janelas: o Windows avisa quando uma abre, fecha ou vem para a frente. Cada widget é lido no ritmo dele e, com o dock escondido, só o tempo de tela e o pomodoro continuam.
- A barra de tarefas do Windows volta quando o dock fecha, mesmo por erro. Se os dois programas forem encerrados à força, ela volta na próxima abertura do `Ilha.exe`.
- Código: regras em `nucleo\src\dock.rs` e `widgets.rs`; o resto em `ilha\src` (`dock`, `ladrilho`, `leitor`, `abertas`, `icones`, `soltar`, `reserva`).
- O dock antigo (`DockWindow`) ficou de reserva.

**Ideias trazidas do Smooth para a ilha** (código nosso):
- **Captura de tela:** a imagem recém-gravada na pasta de capturas aparece na ilha por 7 segundos. Dá para arrastar para outro programa, abrir, ver na pasta ou mandar para a Lixeira. Liga e desliga em Central > Ilha.
- **Andamento da música:** barra com o tempo; clicar muda o ponto. Só é lido com a ilha aberta.

- **Copiados e guardados (Ctrl+Alt+V, menu da ilha ou o botão com a ilha aberta):** os últimos 30 textos, links, cores, arquivos copiados e capturas. Clicar cola onde a pessoa estava escrevendo; arquivos também se arrastam para fora, e soltar um arquivo na ilha guarda ele ali. Fica só na memória; o que gerenciadores de senha copiam não entra. Liga e desliga em Central > Ilha.
- **Prévia das janelas no dock:** parar o mouse num app aberto mostra as janelas dele ao vivo. Clique abre, "x" ou botão do meio fecha.

**Memória: o `Ilha.exe` sai quando não tem trabalho**
- Ele é o programa que mais pesa (.NET). Tudo o que fica à mostra agora é do `IlhaNativa.exe`; o `Ilha.exe` só abre para a Central, o otimizador e trocar de estilo, e sai sozinho em seguida (`Shell\Principal.cs`).
- As peças em C# continuam no código como reserva: só entram se o `IlhaNativa.exe` não existir ou não ficar aberto.
- No login quem abre é o `IlhaNativa.exe`; ele chama o `Ilha.exe` só se o `config.json` disser (`PrecisaDoPrincipal`).
- O modo automático claro/escuro e o modo jogo passaram para o `IlhaNativa.exe`.
- O `Ilha.exe` não é mais compactado: ocupa mais disco e menos memória.
- O uso de memória dos dois é anotado no `registro.log` meio minuto depois de abrir.

**Peças dos estilos em Rust** (regras e cores em `nucleo\src`: `estilo`, `tarefas`, `iniciar`, `mosaico`, `rastro`)
- **Barras Retrô, 7, XP, 8 e 10** (`tarefas.rs`): botões por janela no Retrô e por app nas outras, com fixar, fechar, escolher janela, jogos, volume, relógio e a faixa que mostra a área de trabalho. Apps da Loja têm o ícone deles.
- **Menu Iniciar** (`iniciar.rs`) e **tela de programas** (`lancador.rs`): a lista de apps vem do Windows (`apps.rs`), com os jogos da Steam e da Epic no Console. A busca ignora acentos. Setas, Enter, Esc e controle de videogame.
- **Tecla Windows** (`tecla.rs`): usa o mesmo gancho das teclas de volume; descansa em tela cheia.
- **Molduras** (`molduras.rs`), **mosaico** (`mosaico.rs`), **painel lateral** (`lateral.rs`) e **relógio na tela** (`relogio.rs`).
- **Rastro do mouse** (`rastro.rs`): uma thread que dorme com o mouse parado e desenha no ritmo do monitor quando ele mexe. Em tela cheia desliga por completo.
- As janelas novas nascem todas de `quadro.rs`.

**Animação das janelas por estilo** (`animar.rs`, `voo.rs`; a escolha de cada estilo está em `nucleo\src\estilo.rs`, função `movimento`)

| Estilo | Ao abrir | Ao minimizar |
|---|---|---|
| Mac, Ubuntu, Ilha total | Um brilho se abre em volta | Afina e entra no ícone (na Ilha total, entra na ilha) |
| ChromeOS, Painel | Um brilho se abre em volta | Encolhe até o ícone |
| Retrô | Contornos saem do botão e crescem | Contornos voltam para o botão |
| XP | Contornos azuis | Encolhe até o botão |
| Windows 7 | Um reflexo de vidro atravessa | Encolhe até o botão |
| Windows 8 | Uma folha roxa se recolhe | Encolhe até o botão |
| Windows 10, Produtividade | A borda se desenha em volta | Encolhe até o botão |
| Terminal | Uma linha de luz desce | Fecha como uma TV antiga desligando |
| Gamer | Uma mira fecha na janela | Fecha como uma TV antiga desligando |
| Console | Uma mira fecha na janela | Encolhe |
| Minimal | A borda se desenha em volta | Só some, encolhendo um pouco |
| Zen | Um véu claro que se dissolve | Só some, encolhendo um pouco |
| Padrão | A do Windows | A do Windows |

- O programa que abre não espera: o efeito passa por cima da janela já pronta, e dura de 0,18 a 0,4 segundo.
- A animação de minimizar do Windows fica desligada enquanto a nossa existe, sem gravar nada: volta ao sair do estilo, ao fechar o programa ou ao reiniciar o PC. Com ela, maximizar também fica sem a animação do Windows e ganha o efeito do estilo.
- Ao fechar uma janela vale a animação do Windows.
- Liga e desliga em "Jogos e desempenho" ou em Central > Desempenho. Não aparece em tela cheia, no modo leve.
- As três primeiras aberturas e minimizações de cada vez vão para o `registro.log`, para saber se rodaram.
- **Janelas de administrador** (Gerenciador de Tarefas): o Windows não deixa um programa comum mexer nelas. Fechar pela miniatura usa o `taskkill`, sem forçar, e o Windows pede permissão; para trazer de volta, tenta-se `SwitchToThisWindow` e, no Gerenciador, abrir de novo, que mostra a janela existente.
- **Central:** as listas de cada página só são montadas na primeira visita, e a memória usada para montar a tela é devolvida um segundo depois de abrir ou de ir para outra janela.

**Ilha num monitor, barra em outro** (`monitores.rs`; `Monitor` e `MonitorBarra` no `config.json`)
- Com mais de um monitor, o botão direito na ilha tem "Monitor da ilha" e "Monitor da barra e do dock". O segundo também está no botão direito da barra e do dock, e na Central > Barra e dock.
- Junto com a barra vão o dock, o menu Iniciar, o painel lateral e o mosaico. O relógio na tela fica com a ilha.
- Um jogo em tela cheia só esconde o que está no mesmo monitor que ele.
- Nos estilos com a barra do Windows (Padrão, Gamer, Painel), o Windows só põe a barra completa no monitor principal. Escolher outro para ela torna aquele o principal, como nas Configurações do Windows, e desliga a repetição da barra em todos os monitores. A ilha continua onde estava.
- `MonitorBarra` -1 quer dizer "no mesmo da ilha".

**Jogos** (`fps.rs`, `medidor.rs`, `temperatura.rs`; regras em `nucleo\src\jogos.rs`)
- **Medidor por cima do jogo:** FPS, uso e temperatura da placa de vídeo e uso do processador, uma vez por segundo, à esquerda, no meio ou à direita. É uma janela comum por onde os cliques passam: nada entra no jogo. Não aparece em jogos em tela cheia exclusiva.
- **FPS:** contado pelo registro de eventos do Windows (ETW), como a Barra de Jogo faz. O usuário precisa estar no grupo "Usuários de log de desempenho" (S-1-5-32-559): o painel de jogos tem um botão que pede a permissão uma vez, e vale depois de sair e entrar na conta. Na ISO isso já vem feito a partir do segundo login.
- **Temperatura:** da placa de vídeo, pelo mesmo caminho do Gerenciador de Tarefas. A do processador só existe para quem instala um driver, então não aparece.
- **Perfil de cada jogo:** `%AppData%\Ilha\jogos.json`. Todo programa em tela cheia que não seja navegador ou tocador entra na lista; com o perfil próprio ligado, alto desempenho, prioridade e medidor valem só para ele, e tudo volta ao sair.

**Programas minimizados** (`recepcao.rs`, `minimizados.rs`; regras em `nucleo\src\minimizados.rs`)
- Com a barra do Windows escondida, o dock e as barras 7, XP, 8, 10 e Retrô têm um botão com os ícones que ficariam perto do relógio, mais "remover com segurança" e "Bluetooth e dispositivos".
- Os programas mandam o ícone para a janela chamada `Shell_TrayWnd`. Criamos uma com esse nome, que anota e repassa tudo para a verdadeira.
- Clique abre; se nada aparecer em meio segundo, o segundo clique vai sozinho (a Steam pede dois). O botão direito abre um menu nosso: Abrir, Menu do programa, Mostrar no dock, Mostrar na ilha e Fechar o programa.
- **Fechar o programa** (`recepcao::encerrar`): pede para as janelas fecharem; se alguma continua aberta (perguntando se é para salvar), para por aí. Se o programa ficou só no ícone, é encerrado. Os de administrador passam pela permissão do Windows.
- **No dock e na ilha:** o ícone é guardado como `app:programa|qual ícone`, em `DockWidgets` e em `IlhaApps`. Mostram a imagem ao vivo e o que o programa escreve na dica; porcentagens (bateria do mouse, do fone) viram um medidor (`nucleo::minimizados::cargas`). Só mudanças desses programas são avisadas, no máximo 5 vezes por segundo. Na ilha cabem até 3; saem pelo botão direito dela, em Programas na ilha.
- Alguns programas só mandam o ícone uma vez, quando abrem. Esses são achados por `HKCU\Control Panel\NotifyIconSettings` cruzado com o que está rodando sem janela (só quando o painel abre, em outra thread). O clique abre o programa de novo, e ele mostra a janela que já tem. O `registro.log` diz quantos vieram de cada jeito.

**Ícones de programas da Loja** (WhatsApp e parecidos): o arquivo deles não deixa ler o ícone, então são identificados pelo endereço `shell:AppsFolder\...`, que também não muda nas atualizações. Quem não tem ícone no arquivo usa o da própria janela (`icones::pedir_com_janela`).

**Abrir programas** (`util::abrir`): sempre numa thread à parte, porque o Windows e o antivírus podem segurar a abertura por segundos, e isso travava o dock. Pastas são abertas pelo Explorador, sem carregar os complementos dele dentro da ilha; o modo de erro do processo evita avisos sobre DLLs estragadas de outros programas. Só há uma Central: se já está aberta, vem para a frente e muda de página (`WM_COPYDATA`). O `registro.log` diz quanto ela levou para abrir.

**Abertura da Central:** o `Ilha.exe` era um arquivo só, de 222 MB, e o Windows levava 6,3 dos 6,9 s medidos só para liberar a abertura (o antivírus examina o arquivo inteiro). Agora são vários arquivos pequenos na pasta `publicar`, e o `2-compilar.bat` só troca os que mudaram. 12 s depois de ligar, uma vez e fora de jogos, a ilha chama `Ilha.exe --aquecer` na menor prioridade: ele monta a Central sem mostrar e sai.

**Levar uma janela para a tela** (`levar.rs`; contas em `nucleo\src\levar.rs`): puxar a miniatura da prévia do dock, um app para longe do dock ou um botão para fora das barras 7, XP, 8, 10 e Retrô. A janela de verdade volta no tamanho normal, presa ao mouse, e anda numa thread própria no ritmo da tela (`DwmFlush`), que só existe durante o gesto. No topo maximiza, nos lados ocupa metade, Esc devolve como estava. O mosaico e as animações esperam. Ao pegar, a imagem viva da janela cresce da miniatura até o tamanho dela com uma mola (`levar::Imagem`, no mesmo `voo::Palco` da animação de minimizar), no tempo do estilo; a janela de verdade volta embaixo e a imagem some. Segue a opção de animar as janelas e o modo leve. Janelas de administrador não deixam ser movidas: só voltam no lugar delas.

**Bateria de aparelhos** (`recepcao::aparelho`): com a barra do Windows escondida, o ícone do BatteryHub é só o número. O tipo (mouse, fone, teclado, controle) vem do `%LOCALAPPDATA%\WirelessBattery\status.json` dele; o número do ícone é o FNV-1a do campo `key`. Em outros programas, um palpite pelo nome. O dock mostra o desenho dentro do anel de carga, com a porcentagem ao lado (embaixo, no tamanho pequeno); a ilha, o desenho e a porcentagem.

**Avisos nos ícones do dock** (`avisos.rs`; regras em `nucleo\src\avisos.rs`), nesta ordem:
1. O desenho que o programa manda pôr em cima do botão dele na barra (`ITaskbarList3::SetOverlayIcon`; Discord, Teams). Os programas acham a lista de botões pela propriedade `TaskbandHWND` da janela `Shell_TrayWnd`; a nossa aponta para uma janela nossa, que anota a mensagem `WM_USER+79` e repassa todas para a verdadeira. Quem abriu antes da ilha já guardou o endereço antigo: só vale depois de o programa ser aberto de novo.
2. O número no começo do título, como `(3) WhatsApp` (menos nos navegadores).
3. O selo que os apps da Loja registram em `wpndatabase.db`, a central de notificações, lido com o `winsqlite3.dll` do Windows.
4. Quantas notificações chegaram, no mesmo banco, desde a última vez que o programa esteve na frente.
Só se lê de quem é e quando chegou, nunca o texto. A cada 1,5 s uma pergunta (`PRAGMA data_version`) diz se algo mudou. Desliga no botão direito do dock (`DockSemAvisos`).

**Tela cheia** (`janelas::tela_cheia_em`): vale por monitor e continua valendo quando a pessoa clica em algo no outro. Um jogo em janela maximizada comum também conta, se estiver numa pasta de jogos ou na lista do Windows (`GameConfigStore`). Programas conhecidos que não são jogos, como o Discord, contam como maximizados mesmo sem moldura (`nucleo::jogos::so_maximizada`). Antes de um dock escondido aparecer, ele confere na hora; e a ilha revê a janela em uso 1,5, 6,5, 11,5 e 16,5 s depois de cada troca, porque muitos jogos mudam de tamanho sem avisar.

**Organizar a área de trabalho** (`organizar.rs`; gêneros e regras em `nucleo\src\organizar.rs`), no botão direito da ilha: atalhos vão para pastas pelo gênero (nome, programa e lista de jogos do Windows) e arquivos pelo tipo. Pastas da pessoa, atalhos de pastas e arquivos escondidos ficam. Quem move é o `IFileOperation`, sem escrever por cima de nada; ele pede a permissão para os atalhos da área de trabalho pública. As últimas 10 vezes ficam em `%AppData%\Ilha\area-de-trabalho.json`, para desfazer.

**Vigia** (`vigia.rs`): uma segunda cópia do `IlhaNativa.exe`, aberta com `--vigia <processo>` quando a ilha vai mexer em algo do Windows. Dorme esperando a ilha fechar. Se ela saiu por bem (código 0 ou 10), o vigia só sai. Se foi encerrada à força, devolve a barra de tarefas, o espaço reservado, a animação de minimizar e as cores das janelas. Não abre a ilha de novo. "Finalizar árvore de processos" encerra os dois; nesse caso, basta abrir a ilha.

**Arrumações de janelas** (`arrumacoes.rs`, `nucleo::arrumacao`): botão direito na ilha. "Guardar como está agora" anota onde está cada janela, em todos os monitores, em `%AppData%\Ilha\arrumacoes.json` (até 12). O nome sai dos programas à vista; guardar de novo com os mesmos programas substitui. Ao usar uma, as janelas abertas voltam ao lugar e os programas fechados são abertos e colocados no lugar quando a janela aparecer (espera até 40 s). Pastas do Explorador e jogos da Riot só são reposicionados, não abertos. Se o monitor não existe mais, a janela vai para o principal.

**Recentes e tarefas** (`recentes.rs`, `nucleo::recentes`): no botão direito de um programa, no dock e na barra. Os arquivos vêm de `IApplicationDocumentLists`; as tarefas ("Nova janela anônima"), do arquivo `CustomDestinations` do programa. Lido só quando o menu abre, em outra thread, com no máximo 350 ms de espera.

**Busca do Iniciar** (`arquivos.rs`, `nucleo::{contas, arquivos}`): além dos programas, faz contas (`12*3,5`, `20% de 240`; Enter copia o resultado) e acha arquivos e pastas pelo nome em todos os discos do PC, pendrives e HDs externos (menos os de rede). As pastas da pessoa (Área de Trabalho, Documentos, Downloads, Imagens, Vídeos e Músicas) respondem primeiro; cada disco é lido em uma thread de prioridade mais baixa e os resultados vão entrando, com a letra do disco no nome quando não é o do Windows. Ficam de fora as pastas do Windows e `AppData`. Dentro das pastas de programas e jogos (Arquivos de Programas, Steam, Epic, Xbox) só entram os executáveis, lidos por último, até 6 pastas de fundo; eles também são achados pelo nome da pasta do jogo. Desinstaladores, instaladores e avisos de erro não aparecem. Limites por disco: 150 mil itens, 30 s e 12 pastas de fundo, sempre começando pelas de cima. A lista de arquivos é lida quando se começa a digitar e apagada quando o menu fecha. Entre programas que combinam igual, vem primeiro o mais usado, pela contagem do próprio Windows (`UserAssist`).

**Painel da ilha** (`rapido.rs`, `paineis.rs`, `nucleo::ceu`): abre ao clicar na hora da ilha, na ilha fechada ou pelo botão direito. Em cima, o céu desta hora: o sol anda do nascer ao pôr e à noite é a lua; com uma cidade escolhida, os horários e o tempo vêm do Open-Meteo, sem cidade vale das 6h às 18h e nada sai do PC. Embaixo: Wi-Fi e Bluetooth (`Windows.Devices.Radios`), modo escuro, brilho de cada monitor (DDC/CI, que precisa estar ligado no menu do próprio monitor; no notebook, `\\.\LCD`), volume e saída de som (`IPolicyConfig`, que não é documentado). O brilho e as redes têm uma thread cada, que só existe com o painel aberto. O que o PC não tem não aparece.

**Copiar texto e pegar cor** (`recorte.rs`): Ctrl+Alt+T e Ctrl+Alt+C, o botão direito da ilha ou o painel. O texto é lido pelo reconhecedor do Windows (`Windows.Media.Ocr`), sem internet; o resultado vai para a área de transferência e para a gaveta. Esc ou o botão direito desistem.

**Alt+Tab da ilha** (`alternador.rs`, `nucleo::alternador`): janelas ao vivo com as cores e a letra do estilo. Quem segura o Tab é o gancho de teclado que já cuidava do volume. Num toque rápido a janela troca na hora e o painel fica à mostra até completar 0,3 s (`VISTO`). Setas, Shift, roda e clique escolhem; Esc desiste. Só passar o mouse não escolhe, porque ele se mexe durante um jogo. Em tela cheia, com Ctrl ou com uma janela de administrador na frente, é o do Windows: com o LoL na frente ele recusa a troca feita pela ilha (tentado e desfeito em 28/12). Liga e desliga em `AltTabProprio` (botão direito da ilha ou Central).

**Menus do botão direito** (`opcoes.rs`, `nucleo::opcoes`): são nossos, e não os do Windows. `janelas::menu` continua com o mesmo jeito de usar: recebe os itens, espera e devolve o número escolhido. Vidro, desenho em cada opção, realce que desliza, chaves (`Item::Chave`), atalhos no canto e grupos que abrem ao lado. As cores vêm de `vestir_menus` (o mesmo `Visual` do Iniciar; no Retrô, relevo e azul-marinho, sem animação). Setas, Enter e Esc funcionam. Se o nosso não abrir, aparece o do Windows (`menu_do_windows`). A janela que chamou vem para a frente antes de o menu ser criado: na ordem contrária, ela taparia o menu.

**Efeitos da Central** (`CentralWindow.Efeitos.cs`): caixas com poucas opções viram `Pilulas` (botões lado a lado; a `ComboBox` continua por trás e guarda o valor), a marca da navegação desliza, os cartões entram um depois do outro e acendem na cor de destaque acompanhando o mouse. No alto da página Ilha há uma prévia com o que está escolhido. Nada anima parado, e o Modo Leve desliga os movimentos.

**Notificações na ilha** (`avisos.rs`, `nucleo::avisos::textos`): o mesmo vigia que conta os avisos para o dock lê o texto do mais novo no banco de notificações do Windows e o mostra por uns segundos; clicar abre o programa. O texto não é gravado nem anotado. Não aparece em tela cheia, quando o Windows diz que a pessoa está ocupada, nem se o programa já está na frente. O aviso do Windows continua aparecendo no canto. Liga e desliga em `MostrarNotificacoes`.

**Mais na busca do Iniciar** (`nucleo::comandos`): `timer 10`, `timer 1h30`, `yt nome do vídeo`, páginas das Configurações do Windows e, por último, procurar na internet.

**Movimento**: painéis e menu Iniciar somem aos poucos (`despedir`, solto pelo alarme `DESPEDIR`); chaves e escolhas dos painéis deslizam; o clique acende uma luz a partir do ponto (`play::bloom`); no dock, as vizinhas do ícone crescem junto, o nome desliza, o ícone cede sob o clique e os que saem encolhem. Com música, a ilha usa as cores da capa (`midia::ambiente`). No Alt+Tab a marca desliza, os números de 1 a 9 vão direto e Delete fecha a janela. Tudo é do compositor, só roda quando algo acontece, e o Modo Leve corta quase tudo.

**Quanto a ilha gasta** (`util::anotar_gasto`): 30 segundos depois de abrir e a cada meia hora, o `registro.log` recebe a memória e o processador usados desde a última medida. É o número para comparar versões. O que mantém baixo: o arquivo e o nome de cada janela ficam guardados enquanto ela existe (`abertas::sabida`); a cada segundo o dock só confere os widgets; avisos repetidos de janela se movendo viram um só; os alarmes longos são agrupados pelo Windows (`janelas::alarme`); em tela cheia a central de notificações é lida a cada 5 s. A thread do gancho de teclado tem prioridade máxima, porque toda tecla passa por ela antes de chegar ao jogo.

**Abrir ao ligar o Windows** (`ligar.rs`), chave no botão direito da ilha. Aberta de uma pasta qualquer (como a `publicar`), a ilha grava uma linha em `HKCU\...\Run`; desligar apaga. Instalada em `C:\Windows\Ilha`, quem abre é a tarefa `IlhaAoLigar` do instalador ou a linha em `HKLM\...\Run` da ISO, sempre com `--ao-ligar`: se a pessoa desligou (`AbrirAoLigar` no `config.json`), a ilha sai na hora. A tarefa `Ilha`, sem horário, serve só para abrir como usuário normal.

**Abrir antes da área de trabalho** (v108, `ligar.rs`): o Windows só chega ao `Run` depois de montar a área de trabalho (2 a 3 s no teste, e mais num PC com muitos programas). Por isso a ilha cria também uma tarefa da própria pessoa, `Ilha ao entrar (nome)`, com gatilho de logon só dela: assim o Windows não pede administrador (conferido com um usuário comum). Prioridade 4, porque a comum das tarefas é 7, abaixo de todos. O `Run` fica de reserva: a segunda ilha sai na hora. Com `--ao-ligar`, ela roda em prioridade alta nos primeiros 12 s. Som e música tentam de novo se o serviço ainda não está de pé. O `registro.log` diz "antes da área de trabalho" quando deu certo.
Cuidado que custou caro: a janela de `recepcao.rs` tem o mesmo nome da barra do Windows. Se ela existe enquanto o Explorador abre, ele pega a nossa no lugar da dele e cai em `CTaskBand::_DelayedInit`, sem parar. Ela só é criada quando o Explorador já tem 8 s, e é desfeita quando ele reinicia.
O Windows continua reservando o espaço da barra dele mesmo escondida (48 pixels). `reserva::posicionar` conta esse espaço como nosso: o dock fica na borda e reserva só o que falta além dele.

**Widgets soltos na tela** (`solto.rs`, `dock.rs`, `nucleo::dock::{Grupo, encaixar}`): cada widget pode sair do dock e ficar em qualquer lugar da tela, em qualquer monitor, sempre à mostra, mesmo com o dock escondido (some só no monitor que está em tela cheia). Perto de uma borda, do dock ou de outro widget solto ele se encaixa sozinho. Cada um tem a própria janela; quem lê os dados e responde aos cliques continua sendo o dock. No `config.json`: `Lado` = `Solto`, com `X` e `Y` em pixels da tela. Muda arrastando para fora do dock (e de volta), no botão direito ("Sempre à mostra, fora do dock") ou em Central > Widgets. Com o dock escondido, só os soltos continuam sendo lidos, além dos que contam tempo.

**Ícone da internet** (`nucleo::rede`, `vigias::rede`): widget `internet` no dock, ícone na barra de cima e nas barras de tarefas dos estilos. Mostra cabo, Wi-Fi com a força do sinal ou rede móvel, com aviso quando há rede mas não internet, e o globo riscado sem conexão. O Windows avisa cada mudança (`NetworkStatusChanged`); só a força do Wi-Fi é perguntada, de 30 em 30 s no dock e de minuto em minuto nas barras. Clicar abre as redes por perto ou, com cabo, a página da rede. Entra sozinho no dock uma vez (`DockInternetIniciado`); quem tirar não o vê voltar.

**Relógio e calendário** (`horario.rs`, `nucleo::horario`): clicar no relógio do dock (digital ou de ponteiros, preso ou solto na tela) abre, junto dele, um painel com a hora grande, os segundos, a data e o calendário do mês. As setas ou a roda do mouse mudam o mês; o nome do mês volta para hoje. Fecha com um clique fora ou outro no relógio.

**Memória** (`util::enxugar`, alarme `ENXUGAR`): depois de fechar um painel, de entrar ou sair de tela cheia e a cada 10 minutos, a ilha solta o que o Direct2D guardou e pede ao Windows que recolha as sobras das áreas de memória (`HeapOptimizeResources`). O Direct2D guarda no máximo 1 MB de desenhos (`KEEP`, em `crates/compose/src/gfx.rs`; nos crates do Smooth também são nossos `Thumbs::fade`, a lista `uploads` e o WARP sem threads próprias). A lista de programas do Windows, usada no menu do botão direito, é percorrida por outra cópia da ilha (`--programas`), que grava `programas-do-windows.json` e fecha. O Alt+Tab não pinta mais uma imagem do tamanho do painel: o fundo é desenhado pelo compositor (menos no Retrô) e cada janela tem só a faixa do nome. O `registro.log` mostra, em "memória:", o reservado antes e depois de enxugar, o número do Gerenciador de Tarefas e quais arquivos de outros programas estão carregados dentro da ilha. Cada vez que a memória sobe 3 MB ou mais, ele anota também o que acabou de acontecer (`util::Subidas`, com os nomes de `Evento::nome`).

**Fixados do Iniciar**: o menu Iniciar tem a própria lista (`IniciarFixados` no `config.json`), separada da do dock (`DockFixados`). Ela nasce uma vez como cópia da do dock (`IniciarSeparado`). No botão direito de um app do menu há uma chave para cada lugar e "Mover para o começo"; o menu continua aberto depois de mudar. Arquivos e pastas achados na busca também podem ser fixados nele.

**Alt+Tab sem trancos** (v80): o painel fica pronto entre um uso e outro, em vez de criar janela e imagens a cada vez, e é solto depois de uns 20 s parado (`Alternador::esquecido`, no alarme `ENXUGAR`). As imagens das janelas entram e saem junto com o painel (`Thumbs::fade`), e ele some aos poucos (`SUMIR`, `SUMIU`). Quem reduz as imagens agora é o Windows, o que deixa o texto delas nítido, também nas miniaturas do dock. O registro diz em quantos ms o painel ficou pronto.

**Memória da pesquisa** (v80): o índice de arquivos (`nucleo::arquivos::Indice`) guarda os nomes em blocos de 1 MB, que voltam inteiros para o Windows quando o menu fecha. Arquivos do mesmo tipo dividem um ícone só (`apps::tipo_do_icone`), nenhum ícone de arquivo ou app passa do tamanho pedido, e a cada letra digitada os pedidos de ícone antigos são cancelados (`icones::desistir`).

**Memória, com o que o Lumbak ensina** (v81): o manifesto pede ao Windows o tipo novo de área de memória (`SegmentHeap`), que devolve melhor o que foi solto; os ícones são lidos direto do arquivo (`icone_direto.rs`), porque o Windows guarda cada imagem que ele mesmo monta, e só os apps da Loja continuam vindo dele; a thread dos ícones termina depois de 10 s sem pedidos; o desenho (WARP) não cria uma thread por núcleo; e `Gfx::trim` solta as cópias das imagens que estavam no Direct2D. O registro mostra quanto das áreas comuns está mesmo em uso.

**Pesquisa instantânea** (v82, `arquivos.rs`): a lista de arquivos fica em `%AppData%\Ilha\lista`, um arquivo de texto para as pastas da pessoa e um por disco (`>pasta` e, embaixo, os nomes). Quem procura abre o arquivo mapeado, sem copiar para a memória. As pastas da pessoa são relidas a cada vez que ela pesquisa; os discos, quando a lista tem mais de 10 minutos, em segundo plano. Um arquivo que foi apagado não aparece, mesmo que ainda esteja na lista. Substitui o `Indice` em blocos da v80.

**O que mudou, pelo diário do disco** (v107, `diario.rs`, `arquivos.rs`): cada lista guarda até onde já leu o diário do NTFS (`C-diario.txt`). Na pesquisa seguinte, `FSCTL_READ_UNPRIVILEGED_USN_JOURNAL` (não precisa de administrador) diz em que pastas algo entrou, saiu ou mudou de nome; só elas são relidas, e a lista é copiada sem os blocos velhos. Medido no Windows do GitHub, com 382 mil itens: 247 s e 8,8 s de processador para ler tudo; 0,4 s de processador para corrigir, com abrir o menu e digitar. O resultado é idêntico ao de ler tudo. Refaz do zero a cada 7 dias, se o diário já não alcança a marca, se uma pasta da pessoa mudou de lugar ou se mudaram mais de 5000 pastas. Disco sem diário (exFAT) segue a regra antiga, pelo tamanho.

**Um relógio para tudo o que se mexe sem parar** (v107, `crates/compose/src/pulse.rs`): equalizador, capa girando e fundo da tela da música eram animações infinitas, e cada uma fazia o compositor do Windows redesenhar a cada atualização do monitor. Agora são expressões de um relógio só, que anda em 30 passos por segundo (o fundo, em 15) e para quando ninguém o usa. O gasto é do `dwm.exe`, não da ilha: no teste, 132 ms/s seguindo o monitor e 75 com 30 passos.

**Pastas no dock** (v82, `pasta.rs`, `Dados::juntar`): segurar um app 0,3 s em cima de outro e soltar. No `config.json` a pasta é um fixado de caminho `pasta:1` com a lista `Itens`. Com um app só, ela se desfaz.

**Volume na miniatura do dock** (v82, `mixer::SomDoApp`): aparece quando o programa está usando o som. O Windows separa o volume por programa, então vale para todas as janelas dele.

**Alt+Tab** (v82): quatro visuais (`AltTabVisual`: Janelas, Carrossel, Icones, Lista) e procura pelo nome ao digitar com o Alt apertado.

**Responder pela ilha** (v82, `responder.rs`): só nos avisos que já trazem um campo de resposta e de programas que registraram quem o recebe (`ToastActivatorCLSID` ou `CustomActivator`).

**Letra da música** (v82, `letra.rs`, `LetraDaMusica`: Nao, Aberta, Sempre): vem do lrclib.net, para onde vão o nome da música, o do artista e a duração. Fica guardada em `%AppData%\Ilha\letras` (até 300). Só funciona com tocadores que dizem em que ponto a música está.

**A ilha vira o painel** (v83, `Situacao.painel`, `Painel::mostrar`): Rapido, Mixer, Responder e Alarmes abrem no lugar da ilha, crescendo a partir do tamanho dela, e ela fica escondida até o painel encolher de volta. No painel Rapido, a música vem em cima (`Linha::Musica`), com a letra, o andamento e os botões.

**Letra que desliza e disco** (v83, `vivo.rs`): peças à parte por cima do desenho, animadas pelo compositor. `DiscoGirando` liga a capa redonda; no Modo Leve nada se mexe.

**Letra na hora certa** (v83, `nucleo::andamento`): a posição não conta o tempo pausado, respeita a velocidade e é relida quando o tocador avisa que mudou. O ajuste da pessoa fica na primeira linha do arquivo da letra (`[ilha:500]`, em milissegundos; positivo adianta).

**Andamento na mão** (v83): apertar e arrastar mostra o tempo; a música só pula ao soltar.

**Alarmes** (v83, `despertar.rs`, `nucleo::alarme`): `%AppData%\Ilha\alarmes.json`, em minutos desde 1970 na hora do PC. Só tocam com a ilha aberta; os que passaram com o PC desligado aparecem quando ela abre.

**Alt+Tab, carrossel com destaque** (v83, `Thumbs::stage`): cada miniatura nasce no tamanho cheio e o Windows a encolhe, então crescer não a refaz. Sem janela com o nome digitado, aparecem até 5 programas instalados.

**Rodinha** (v83): em cima da ilha, o volume do PC; em cima de um app do dock, só o dele.

**Desinstalar e abrir como administrador** (v83, `desinstalar.rs`): usa o desinstalador que o programa registrou no Windows. Na dúvida sobre qual é, abre a lista do Windows. Apps da Loja saem pelo `PackageManager`.

**Jogos grátis** (v83, widget `gratis`, `nucleo::gratis`): listas públicas da Epic e da Steam, de 6 em 6 horas e só com o widget no dock.

**Disco no dock** (v84, `vivo::DiscoBotao`, `Quadro.disco`): a capa gira no widget "Tocando agora", no dock ou solto na tela. Clicar nela toca ou pausa. Para de girar com o dock escondido.

**Menu da ilha** (v84, `Item::Botao`, `nucleo::opcoes`): oito botões com desenho em cima e seis linhas embaixo; o resto fica dentro de Timer, Música, Janelas e Ajustes. As setas do teclado andam pelas fileiras.

**Pasta do dock, apps abertos** (v84): um app que está numa pasta não aparece mais fora dela quando está aberto. A pasta mostra os pontos das janelas, o aviso por ler e a miniatura ao passar o mouse.

**Céu no clima do dock** (v84, `Quadro.ceu`, `ladrilho::ceu`): as cores da hora, com o sol ou a lua no caminho deles. O clique abre o céu grande e o campo da cidade.

**Memória** (v86): o que se repete pinta só a faixa que mudou (`Layer::repaint`): o andamento da música, as linhas do painel e o mouse em cima delas. Os ícones são pedidos no tamanho em que aparecem na tela (`icones::para`). Depois de qualquer subida de 3 MB a limpeza roda assim que tudo se acalma, no máximo a cada 12 s; ela agora também esvazia a fila do desenhista (`Flush`), sem o que as imagens soltas continuavam ocupando memória. Uma linha `mapa:` no registro diz de que a memória é feita.

**Foco** (`nucleo::foco`, `App::alternar_foco`): um timer em que os avisos da ilha esperam. Conta por programa o que chegou e mostra o resumo no fim. Para a música ao começar e só a devolve se foi ele que a parou (`FocoParaMusica`). Não silencia o aviso do próprio Windows, que não oferece esse controle a programas. Alarmes e códigos de login passam.

**Pasta de arquivos no dock** (`mostruario.rs`, `nucleo::mostruario`): clicar numa pasta de verdade fixada abre os arquivos em cima dela, do mais novo ao mais antigo. Só as miniaturas à mostra ficam na memória (`icones::MINIATURA`). Se o disco demora mais de 0,4 s, abre no Explorador.

**Chamada** (`microfone.rs`): enquanto um programa usa o microfone, a ilha aberta mostra quem é, quanto ele capta e um botão de mudo. Nenhum áudio é lido, só a altura que o Windows informa. O mudo vale em todos os microfones ligados, também por Ctrl+Alt+M, e é desfeito quando a chamada acaba ou a ilha fecha.

**Código de login** (`nucleo::avisos::codigo`): um código de uso único numa notificação do Windows aparece com o botão Copiar. Não vai para os copiados da ilha nem para o disco (`MostrarCodigos`).

**Tempo de uso** (`uso.rs`, `nucleo::uso`): conta de 15 em 15 segundos o programa da frente, se alguém mexeu no PC no último minuto ou há algo em tela cheia. Hoje fica em `tempo-de-tela.json` e os últimos 92 dias em `tempo-de-uso.json`. Desligado de fábrica (`TempoDeUso`). O widget do dock usa a mesma conta.

**Painel do jeito da pessoa** (`nucleo::blocos`): o lápis no fim do painel escolhe e ordena as partes e os atalhos. Ficam em `PainelBlocos` e `PainelAtalhos`; um `-` na frente quer dizer escondido, e o que for novo entra no fim.

**Central mais limpa:** as explicações saíram das linhas e ficam num "i", ao passar o mouse (`CentralWindow.Enxugar`). As páginas longas viraram abas. A cor de destaque ficou só para o que está ligado; a escolha entre opções é neutra.

**Economia de energia:** enquanto o Windows economiza energia, a ilha fica no Modo Leve (`vigias::economizando`). O Windows avisa quando muda; a escolha da pessoa no arquivo não é tocada.

**Progresso no ícone** (`avisos.rs`, `nucleo::avisos::Andamento`): os programas mandam à barra de tarefas quanto falta (`SetProgressValue` e `SetProgressState`). A mesma janela que já recebe os selos lê isso e o dock desenha a barrinha, de 2 em 2%. Amarela quer dizer pausa ou erro.

**Soltar um arquivo num app do dock** (`Dock::app_que_recebe`, `util::abrir_com`): no meio do ícone, um documento abre com aquele programa. Na beirada, entre dois ícones, ele é fixado como antes. Programas, atalhos e pastas são sempre fixados.

**Download pronto** (`baixados.rs`, `nucleo::baixados`): a thread dorme até o Windows avisar que um nome mudou na pasta Downloads. O download terminou quando o navegador tira o `.crdownload` ou o `.part` do nome (`MostrarDownloads`).

**Clique num aviso** (`nucleo::avisos::clique`, `responder::clicar`): o clique é contado ao programa, que abre a conversa certa. Os feitos com Electron, como o Discord, reconhecem o aviso pelo nome dele. Endereços só abrem se forem páginas (http ou https).

**Pen drive no painel** (`discos.rs`): aparece só quando há um ligado. Ejetar usa o mesmo comando do Explorador.

**Chaves fora dos copiados** (`nucleo::segredos`): um texto que contém uma chave de acesso não entra na lista da ilha. Continua na área de transferência do Windows.

**Silêncio ao compartilhar a tela** (`vigias::tela_compartilhada`): na hora de cada aviso, vê no registro se um programa está pegando a imagem da tela pelo Windows (`SilencioAoCompartilhar`). Quem pega direto da placa de vídeo não é percebido.

**Timer que sobrevive** (`timer.json`): a hora em que acaba fica no disco, e a ilha retoma ao abrir.

**QR code** (`nucleo::qr`): feito aqui, sem biblioteca nem internet, até 520 bytes. Conferido com um leitor de verdade em todos os tamanhos.

**Aparelho desligado (v90):** quando o ícone de um aparelho some (o fone desligado), o widget dele sai do dock e da ilha, em vez de repetir o do outro aparelho do mesmo programa (`nucleo::minimizados::qual_icone`, `recepcao::sumidos`). Ao ligar, volta com animação.

**Ajudante (v90):** ícones, miniaturas e a lista de programas são pedidos ao Windows por outra cópia do programa (`IlhaNativa.exe --ajudante`, `ajudante.rs`), que fecha depois de 10 s sem pedidos e leva com ela as bibliotecas que ficariam na memória da ilha. O `registro.log` anota "piso subiu" com o que entrou no processo quando a memória não volta.

**Ar-condicionado Gree (v92):** pela rede de casa, porta UDP 7000, sem conta nem internet (`nucleo::ar`: AES, GCM, busca, chave e comandos; `ilha/src/ar.rs`: quando falar). Painel próprio (`Comando::Ar`), atalho "Ar" no painel da ilha, widget `ar` no dock e busca "ar 23", "ar desligar", "ar frio". O aparelho achado fica em `ar.json`. O módulo Wi-Fi 2.12 em diante fecha esse acesso. "Mais opções" (v93): direção do ar, as funções de `EXTRAS` (só as que o aparelho responde), bipe e desligar sozinho, que é da ilha e precisa do PC ligado.

**Medidor do jogo (v91):** o uso da placa de vídeo vem do `D3DKMTQueryStatistics`, sem os contadores do Windows, que prendiam uns 6 MB. O pedido de permissão do FPS conta no fim se deu certo.

**Conversor de arquivos (v94):** arrastar um arquivo até a ilha mostra dois lados, Guardar (a gaveta) e Converter. O painel (`Comando::Converter`) oferece os formatos do tipo (`nucleo::converter`) e o trabalho é de outra cópia do programa (`IlhaNativa.exe --converter`, `ilha/src/converter.rs`), em prioridade baixa: vídeo e música pelo MediaTranscoder do Windows, imagens pelo WIC, PDF pelo Windows.Data.Pdf, documentos pelo Office ou LibreOffice instalado. Grava com o nome `~...` e só no fim troca pelo nome certo; nunca passa por cima de um arquivo.

**Barras por estilo (v95):** `nucleo::tarefas` ganhou Ilhas (estilo novo, vidro separado em cada ilha), ChromeOS (prateleira), Terminal (linha de texto em cima) e Console (fileira de jogos, com controle em `ilha/src/controle.rs`), dispostas por `dispor_nova`. O Windows 7 tem vidro e folhas empilhadas, o 8 usa a cor do papel de parede (`midia::olhar_papel`), o 10 tem botão de notificações. A barra de cima tem jeitos (`nucleo::barra::Jeito`): Produtividade com áreas de trabalho, processador e memória, Ubuntu com o relógio no meio, Minimal sem fundo. O dock do Ubuntu é colado (`Forma::colado`).

**Atualizações (v96):** o código fica em github.com/kaizenknt/Gili. Cada mudança em `main` é compilada pelo GitHub Actions e vira uma versão com `versao.json`, `gili-app.zip` (o nosso) e `gili-base.zip` (o .NET, que só é baixado quando muda). De hora em hora, e 3 minutos depois de abrir, a ilha chama uma cópia dela (`IlhaNativa.exe --atualizar`, `atualizar.rs`), que baixa por HTTPS, confere o SHA-256, espera sair da tela cheia e da Central, fecha a ilha, troca só os arquivos diferentes e a reabre. Se a versão nova não ficar aberta, a de antes volta e aquela não é tentada de novo sozinha. O andamento fica em `atualizacao.json` e aparece na Central, em Windows > Atualizações, onde também estão a chave `AtualizarSozinho` e o botão. Em `C:\\Windows\\Ilha` a troca precisa de administrador, então ela só avisa. O que foi compilado no PC conta como mais antigo que qualquer versão publicada: com a chave ligada, é trocado pela do GitHub.

**PC travado (v97):** `socorro.rs` tem uma linha de execução na maior prioridade que só espera Ctrl+Alt+Esc. Ao apertar, a ilha inteira passa para prioridade alta e abre o painel `Comando::Socorro`; ao fechar, volta ao normal. As regras (o que nunca se oferece para fechar, a ordem, as linhas que não trocam de lugar) estão em `nucleo::socorro`. A mesma linha confere a cada 4 s se alguma janela parou de responder (`IsHungAppWindow`) e mostra `Aviso::Travou`, nunca em tela cheia; a chave é `AvisarTravados`. A ideia de esperar pronto veio do PixelR; o código é nosso.

**Quem usa (v97):** `quem.rs` pergunta ao Gerenciador de Reinicialização do Windows quais programas têm o arquivo aberto. De uma pasta, olha até 2000 arquivos.

**Celular (v97):** `celular.rs` atende o navegador do telefone pela rede local; o entendimento dos pedidos e a página estão em `nucleo::celular`. O endereço tem uma chave sorteada de 128 bits e sai do ar após dez minutos sem uso. É HTTP comum, sem criptografia além da do Wi-Fi. O que chega vai para Downloads marcado como vindo da internet. Soltar na ilha mostra quatro cartões: Guardar, Converter, Celular e Quem usa (`nucleo::estado::ZONAS`).

**Ver com Espaço (v99):** `espiar.rs`. A tecla passa pelo gancho que já existia (`som.rs`, `tecla.rs`); só vale com o teclado na lista de arquivos do Explorador ou na área de trabalho, nunca ao mudar um nome nem em tela cheia. Quem mostra é outra cópia (`IlhaNativa.exe --espiar`), que some com a janela, então a ilha não guarda nada. Imagens pelo WIC (já giradas), PDF pelo Windows, página a página, texto até 1 MB, o índice de um zip sem extrair, e a miniatura do Windows para o resto. Arquivo que está só na nuvem não é baixado. As regras estão em `nucleo::espiar`; a chave é `VerComEspaco`.

**Medidas na busca (v99):** `nucleo::medidas`. Moedas ficam de fora porque dependem da cotação.

**Caps Lock e Num Lock (v99):** o mesmo gancho avisa ao soltar a tecla (`Evento::Trava`, `Aviso::Tecla`); a chave é `AvisarTeclas`.

**Cor da música em tudo (v100):** `MusicaTomaConta`. A cor da capa entra em `Sistema.musica`, e `nucleo::cores` faz dela um fundo bem escuro ou bem claro e um destaque que sempre se lê. `App::tomar_conta` recolore o que já existe (`Glass::recolor`), sem refazer janela. O tom no papel de parede é `tinta.rs`: uma janela por monitor só com uma cor, sem imagem. O relógio da tela, o rastro e as animações ficam na cor de sempre.

**Letra palavra por palavra (v100):** `nucleo::letra::ritmo` diz quando cada parte da linha é cantada; sem o tempo de cada palavra, é aproximado. Quem descobre a linha acesa é o compositor (`vivo::Camada`), sem alarme.

**Pilhas, aparência e fotos (v100):** em `DockWidgets`, `Outros` são os que dividem o lugar e `Visual` é a aparência (`nucleo::dock::VISUAIS`). Só o que está à mostra é lido, menos o tempo de tela e o pomodoro. Ícones de programas não entram em pilha. As fotos (`fotos.rs`) passam a cada 20 s, uma na memória por vez, de `FotosPasta` (vazio: Imagens) e de até três níveis de pastas dentro dela; as que estão só na nuvem são puladas.

**Tela da música (v101):** `palco.rs`. Uma janela comum, não fixa no topo, do tamanho do monitor; a ilha e o dock ficam por cima. O fundo são duas cópias da capa em 48 pontos, esticadas e girando pelo compositor. Só existem os versos à mostra, e a letra acesa só no atual e no seguinte. Enquanto está aberta a capa é lida em 640 pixels (`midia::capa_grande`); fechada, volta para 144. Fecha sozinha se um jogo ou uma janela maximizada cobre o monitor.

**Blocos grandes (v101):** `Tamanho` = `X` em `DockWidgets`, só para os de `nucleo::dock::tem_bloco` e só soltos; no dock viram `G`. O conteúdo é `nucleo::widgets::Bloco`, e o desenho, `ladrilho::bloco`. O medidor da placa de vídeo só nasce se o widget `sistema` existe.

**Ícones de vidro (v101):** `nucleo::vidro::desenho` tira a cor da placa do ícone e deixa o resto numa cor só. Um dos dois fica na memória, nunca os dois. Chave: `DockIconesDeVidro`.

**Cor do vidro (v101):** `CorDoVidro`. Entra pelo mesmo caminho da cor da música (`nucleo::cores::banho`), que tem preferência enquanto toca.

**Modos (v101):** `modos.rs`. Ao sair de um modo, o papel de parede e a cor ficam guardados em `Modos`; ao voltar, são postos de novo. Não mexem em mais nada.

**Papel de parede pela ilha (v101):** `papel.rs`, em outra cópia do programa (`--papel`). A imagem vai para `%AppData%\Ilha\papeis`, e as cópias que nenhum modo usa são apagadas.

**Imagem nítida (v102):** uma rede neural pequena, que roda num motor nosso em Rust (`nucleo::neural`), só no processador: convoluções de 3x3 com AVX2 quando o PC tem, em todos os núcleos menos um, e guardando só as três linhas que cada camada usa, para gastar pouca memória. Nada é baixado nem sai do PC. Os pesos vêm dentro do programa, um byte por peso (1,9 MB), em `IlhaRust/nucleo/redes`; `scripts/rede.py` refaz os arquivos. São as redes compactas do Real-ESRGAN: uma para desenho e outra para foto. Por cima, `nucleo::nitidez` faz o que é nosso: reduz a entrada para dois terços do tamanho final, devolve a cor que a rede muda e entrega na medida da tela com Lanczos. Imagem que já tem muito mais pontos que a tela não passa pela rede. Medido num PC de 2 núcleos, para Full HD: desenho de 640x360 em 3,4 s com 42 MB, de 1280x720 em 14 s com 48 MB, foto de 1280x720 em 29 s com 54 MB; para 4K, até 146 MB. Mais núcleos, menos tempo. Tudo no processo que fecha no fim; a ilha não carrega a rede.

**Ordens para o PC (v103):** `nucleo::pc::entender` lê o que se escreve no Iniciar; `App::ordenar` executa. Desligar na hora marcada e não deixar dormir ficam em `ilha/src/energia.rs`, só na memória: fechou a ilha, acabou. Se o PC estava suspenso na hora, não desliga ao voltar. O `shutdown` vai sem forçar, então um programa com algo por salvar ainda pergunta.

**Hertz e monitores (v103):** `telas.rs`. A taxa nova é experimentada por 12 s e volta sozinha sem resposta; só depois do "Manter" vai para o registro. Duplicar e estender é o mesmo do Win+P (`SetDisplayConfig`).

**Copiados fixados (v103):** os primeiros `fixos` itens da `Gaveta`. Ficam em `fixados.bin`, cifrados pelo Windows com a conta da pessoa (`CryptProtectData`). Os jeitos de colar estão em `nucleo::ajeitar`.

**Ninguém olhando (v103):** com a tela apagada ou o PC bloqueado (`Evento::Ausente`), a ilha, o dock, as barras e os widgets se comportam como em tela cheia: somem e param de ler. Medido no Windows do GitHub: de 0,4 a 0,8 ms de processador por segundo para zero.

**Avisos durante o jogo (v103):** em tela cheia, `App::no_jogo` só conta de quem são; 2 s depois de sair, a ilha mostra o resumo.

**Teste num Windows de verdade (v103):** um ramo `prova`, que não publica nada, compila a ilha no GitHub, abre, clica, digita e guarda fotos da tela.

**Anotar um print:** `IlhaNativa.exe --anotar [arquivo]`, uma cópia que só existe enquanto se anota (`anotar.rs`, com as contas em `nucleo/src/anotar.rs`). Sem arquivo, congela a tela e espera a escolha do pedaço. Ctrl+Alt+P, o comando "anotar" no Iniciar ou o botão no aviso de captura. O borrão troca os pixels de verdade: não há como desfazer na imagem salva. A janela de tela inteira é de `folha.rs`, a mesma da galeria.

**Quadros:** `IlhaNativa.exe --galeria` (`galeria.rs`). Lista, miniaturas e imagem vêm da API aberta do Cleveland Museum of Art, só obras CC0. Nada é enviado além do tema e da página. A escolhida passa pela mesma tela de papel de parede de sempre, com Imagem nítida.

**Código do visual:** `nucleo/src/visual.rs`. Só entra a lista fixa de 21 escolhas de aparência; nada de apps, pastas ou dados. Ao receber, cada valor é conferido. O estilo é trocado pela Central (`Ilha.exe --estilo Nome`) e o visual anterior fica em `visual-de-antes.txt`.

**Widgets que inclinam:** só os soltos, com o mouse em cima, pela composição do Windows (`Solto::olhar`). Parado não custa nada, e no modo leve fica desligado.

**Gili no celular (v106):** `pareado.rs`, com as rotas, os formulários e a página em `nucleo/src/pareado.rs`, `pareado.html` e `convite.html`. Desligado de fábrica. Ligado, ouve na porta 47820 só quem vem da rede de casa. O QR code leva um código de 128 bits que vale cinco minutos e uma vez; a página troca o código por uma chave do celular, e `celulares.json` guarda só o resumo SHA-256 dela. A página procura o PC pelo nome (`PC.local`), que não muda quando o roteador troca o endereço, e fica com o número se a rede não deixar. É HTTP comum, sem criptografia além da do Wi-Fi.
O celular faz uma pergunta que fica esperando até algo mudar, e a ilha só monta a resposta enquanto alguém olha: parado, é uma thread dormindo. A capa vai como o programa a deu, sem decodificar. Links só abrem se forem http ou https, e num jogo ficam copiados. Os copiados passam pelos mesmos filtros da gaveta. Atalhos: `link` (JSON com `url`), `mandar` (formulário ou arquivo puro) e `pegar`.

**Lista de arquivos do Iniciar:** a de cada disco vale de dez minutos a três horas, conforme o tamanho (`nucleo::arquivos::quanto_dura`). Uma busca sem resposta relê antes disso. Para medir gasto, use os ciclos do processador (`QueryProcessCycleTime`): o tempo do Gerenciador arredonda quem acorda junto com o relógio do Windows.

**Palco:** `elenco.rs`, com as contas em `nucleo/src/elenco.rs`; no config, `Palco`. Nenhuma janela é escondida nem minimizada. Uma cortina nossa, com o papel de parede, fica logo atrás da janela em uso e cobre as outras; se o programa fechar de repente, está tudo lá. As miniaturas são do próprio Windows (DWM), sem cópia de imagem na nossa memória. Na troca, a cortina vem para a frente só enquanto as duas imagens viajam. O Chrome e os apps feitos com ele param de desenhar quando outra janela os cobre por inteiro, então cada uma da lateral fica alguns pixels abaixo da outra; no modo leve não, e a miniatura deles congela. Vale no monitor do dock. Não entram as janelas minimizadas nem as que estão sempre no topo.

**Iniciar da Ilha:** em grade, com a busca em cima, atalhos e desligar embaixo. No automático abre em cima do botão Iniciar do dock, segue a barra do Windows ou, na Ilha total, sai da ilha. O lugar muda pelo botão direito no próprio menu ou na Central.

**Tamanho do dock:** Mini, Pequeno, Normal ou Grande, no botão direito do dock ou na Central (`DockTamanho`).

**Cores por estilo** (`Personalizacao\CoresDoEstilo.cs`): ao sair de um estilo, as cores, a paleta, o papel de parede e o fundo da ilha ficam guardados com ele e voltam junto. Em Central > Cores há o botão para as cores originais. O Padrão continua devolvendo o Windows como estava.

**Busca na Central** (`CentralWindow.Busca.cs`): lê as opções das próprias páginas. Ctrl+F leva até ela; Enter abre o primeiro resultado, que pisca na página.

**Quem grava a configuração:** a Central junta o que mudou nela com o que a ilha mudou no arquivo, campo a campo; uma não desfaz a outra.

**Claro ou escuro é da pessoa, não do estilo:** trocar de estilo, ou voltar ao Padrão, mantém o último modo escolhido. A chave "Modo escuro" está nos menus de botão direito da ilha, da barra de cima, do dock e do ícone da bandeja. Estilos claros têm um papel de parede noturno.

**Versão antiga, em C# (reserva):**
- Janela WPF transparente, sempre no topo, que não rouba o foco.
- Música: a API de controle de mídia do Windows (a mesma do painel de mídia do sistema).
- Volume: NAudio; a ilha intercepta as teclas de volume e esconde o pop-up do Windows.
- Tela cheia: um temporizador confere se a janela em uso cobre o monitor inteiro.
- **Sai da frente das janelas:** se a janela em uso ocupa o lugar da ilha (maximizada), a ilha se recolhe e volta ao encostar o mouse no topo, no meio. Opção na Central.
- Animações limitadas a 60 quadros por segundo; equalizador a 24. Medido pelo usuário: 0% de CPU parada, cerca de 58 MB de memória.

### 5.2 Central de Personalização

**Visual novo:** sete itens na lateral (Início, Aparência, Ilha, Barra e dock, Mouse e ícones, Desempenho, Windows), cada um com suas abas. Segue o claro/escuro e a cor de destaque do Windows. O Aplicar só aparece quando há mudança; os botões da página Início valem na hora. A parte visual está em `CentralWindow.Visual.cs`.

Uma janela com páginas: Estilos, Temas, Cores, Papel de parede, Barra e Iniciar, Cursor e sons, Área de trabalho, Ilha, Relógio na tela, Otimização, Jogos, Windows, Drivers, Widgets.

Na primeira vez ela lê como o Windows já está, então nada muda até você aplicar. Quase tudo é feito escrevendo no registro do Windows e avisando o sistema para recarregar.

### 5.3 Estilos (mudam o sistema inteiro com um clique)

17 estilos: Padrão, Mac, Produtividade, Retrô, Windows 7, Windows XP, Windows 10, Windows 8, Minimal, Terminal, Ilha total, Ubuntu, Zen, ChromeOS, Console, Painel, Gamer.

**Como:** cada estilo é uma entrada numa tabela (`Personalizacao\Estilos.cs`) que diz:
- quais **peças** ligar (dock, dock oculto, barra superior, barra clássica, barra tipo Windows 7, mosaico, lançador, painel lateral);
- o **visual**: cor de destaque, modo claro/escuro, cores do papel de parede gerado, formato do dock, fundo da ilha;
- a **moldura das janelas** (cor do título, borda, cantos);
- **sons** e **ponteiro** do mouse;
- um texto "Como usar".

A ilha lê o estilo ativo e cria ou fecha as janelas das peças. Trocar de estilo é só trocar essa entrada.

Peças:
- **Dock** (`DockWindow`): registra-se no Windows como barra de aplicativo, para as janelas maximizadas respeitarem o espaço. Fica embaixo, à esquerda ou à direita. Aceita arrastar apps para fixar (alvo de arrastar feito à mão, porque o do WPF não funcionava nesta janela), reordenar arrastando, até 3 pontinhos por app e lista de janelas quando há várias.
- **Mosaico** (`Shell\Mosaico.cs`): escuta os eventos de janela do Windows e reposiciona tudo em grade. Atalhos Alt+Shift+Enter, setas e F.
- **Barras Windows 7 / XP / 8 / 10** (`BarraSeteWindow`): uma barra só, com variantes de cor, altura e formato do botão Iniciar. O "vidro" é um degradê, sem transparência real, para ser leve.
- **Barra clássica** (Retrô): relevo desenhado com quatro bordas.

**Voltar para o Padrão:** ao sair do Padrão, o programa guarda como o Windows estava (claro/escuro, cores, papel de parede de cada monitor, sons, ponteiro, tela de bloqueio, barra, tema das janelas e plano de energia) em `%AppData%\Ilha\antes-do-estilo.json`. Voltar ao Padrão devolve tudo e apaga o arquivo. Código em `EstadoAnterior.cs`.

### 5.4 Menu Iniciar próprio

**O que faz:** abre no lugar do Iniciar do Windows, pelo botão da barra e pela tecla Windows sozinha. Tem apps fixados, "Todos os programas", busca, pastas e desligar. Cada estilo tem a sua cara (Windows 7, XP, 10, Retrô, Terminal, e o visual "Ilha" que segue o tema). No Windows 8, abre a tela de blocos coloridos.

**Como:**
- `Shell\TeclaWindows.cs`: um gancho de teclado que percebe a tecla Windows apertada sozinha. Para o Windows não abrir o Iniciar dele, o programa simula uma tecla "fantasma" no meio; os atalhos Win+D, Win+E etc. passam direto. Fica pausado em tela cheia, para não mexer com jogos.
- `Shell\AppsDoSistema.cs`: lê a pasta virtual "Aplicativos" do Windows, que inclui os apps da Microsoft Store.
- Os ícones carregam aos poucos, com o menu já na tela.

### 5.5 Moldura das janelas

**O que faz:** nos estilos Retrô, Windows 7, XP, 8, 10, Ubuntu e Terminal, muda a cor da barra de título (janela ativa e inativa), do texto, da borda, e deixa os cantos quadrados onde faz sentido.

**Como:** `Shell\Molduras.cs` usa o ajuste por janela do próprio Windows 11 (DWM). Só trabalha quando a janela em uso muda, e devolve tudo ao padrão ao sair do estilo. Não troca arquivos do sistema.

### 5.6 Temas, paletas e o tema de dentro das janelas

- **Temas prontos** e **pacotes de paleta** (Catppuccin, Tokyo Night, Nord, Dracula, Gruvbox, Rosé Pine, Kanagawa, Everforest): mudam cor, modo, papel de parede e as cores da ilha, dock e barras.
- **Cor automática:** tira a cor de destaque do papel de parede (acha o tom vivo dominante da imagem).
- **Tema de dentro das janelas** (botões, caixas, barras de rolagem): `Personalizacao\EstilosVisuais.cs` copia o tema original do Windows, recolore as cores e imagens pelo tom da paleta (com a libmsstyle) e aplica.
  - O arquivo gerado precisa se chamar `aero.msstyles`; com outro nome, vários programas caíam no visual clássico cinza. Isso foi um defeito de uma versão antiga, corrigido: a Ilha agora usa sempre o visual moderno nos próprios menus e conserta sozinha o nome antigo ao abrir.
  - O Windows só aceita tema não oficial com um liberador. Funcionou com o **Windhawk + mod "UXTheme hook"**. O SecureUxTheme não funcionou nesta versão do Windows.
- **Exportar/importar:** um arquivo `.ilha` leva a configuração inteira e as imagens de papel de parede dentro.

### 5.7 Sons, ponteiro e tela de bloqueio por estilo

- **Sons:** a Ilha gera os próprios bipes em arquivos WAV (onda quadrada para "Chip", notas redondas para "Suave"). Não traz áudio de terceiros.
- **Ponteiro:** troca entre o branco padrão e o conjunto preto que já vem no Windows.
- **Tela de bloqueio:** usa o papel de parede do estilo, pela função que o Windows oferece aos apps.

### 5.8 Widgets do dock

**O que faz:** ladrilhos ao lado dos apps, em três tamanhos (P, M, G), dos dois lados. 24 widgets:

| Grupo | Widgets |
|---|---|
| Relógios | digital, de ponteiros, data, mundial |
| Produtividade | pomodoro, cronômetro, tarefas, notas, calendário, tempo de tela |
| Sistema | processador, memória, rede, bateria, modo escuro, alto desempenho, modo leve |
| Apps e arquivos | pesquisar, downloads, capturas de tela, lixeira |
| Mídia e som | tocando agora, volume |
| Online | clima |

**Como:**
- `Widgets\Widget.cs`: uma classe base. Cada widget desenha o conteúdo e recebe um "tique" por segundo do relógio do dock; o que não muda a cada segundo conta os tiques (processador a cada 2 s, lixeira a cada 15 s, clima a cada 30 min).
- `Widgets\Balao.cs`: a janelinha que abre ao clicar (tarefas, notas, calendário, downloads).
- **Clima:** serviço aberto Open-Meteo, sem conta. Só o nome da cidade sai do PC.
- **Tempo de tela:** a cada 5 s anota qual app está na frente, se você mexeu no PC no último minuto. Fica em `%AppData%\Ilha\tempo-de-tela.json`.
- **Arrastar para reorganizar:** os vizinhos deslizam para abrir a vaga; passando do meio dos apps, o widget troca de lado e um risco mostra onde cai.
- A Central tem a página Widgets (catálogo e lista do que está no dock).

A ideia veio da lumabar (dock com widgets para Windows). O desenho e o código são nossos. Não foram feitos os widgets que exigem login em serviços (IA, Stripe, Gmail, GitHub).

### 5.9 Jogos

- **Página Jogos** e **painel "Jogos e desempenho"**: chaves para modo jogo automático, alto desempenho, modo leve e rastro do mouse. O painel abre por um ícone de controle nas barras, na bandeja do Windows (estilos com a barra normal) ou pelo botão direito.
- **Modo jogo automático:** troca o plano de energia quando algo entra em tela cheia.
- **Biblioteca:** lê os jogos da Steam e da Epic direto dos arquivos delas; a tela Console aceita controle (XInput).
- **Essenciais:** instala Steam, Epic, GOG, Discord, OBS e componentes pelo winget.
- Xbox, Game Bar e os serviços de jogos **não** são removidos da ISO.

### 5.10 Página "Windows": ligar e desligar o que a ISO desliga

**O que faz:** uma chave para cada recurso (Widgets, Copilot, Recall, sugestões, Bing na pesquisa, telemetria, localização, menu de botão direito completo, hibernação, serviços em segundo plano, pausar atualizações, limpeza semanal), a lista de programas que abrem com o Windows, botões para reinstalar apps removidos e "Voltar tudo ao padrão do Windows".

**Como:** `Otimizacao\RecursosDoWindows.cs` é só uma tabela: cada opção diz quais valores do registro mudam quando liga e quando desliga. As opções do PC inteiro são aplicadas por uma segunda execução do programa como administrador (uma permissão só para todas). Os programas de inicialização são ligados e desligados do mesmo jeito que o Gerenciador de Tarefas faz.

### 5.11 Drivers

- **Windows Update por tipo:** botões Tudo, Rede e Bluetooth, Som, Placa-mãe e chipset, Vídeo. A janela lista os drivers disponíveis agrupados e instala os marcados. Usa a interface oficial do Windows Update.
- **Placa de vídeo:** NVIDIA consulta a versão mais nova, baixa direto e abre o instalador, depois de conferir que o endereço é da NVIDIA e que o arquivo tem a assinatura digital dela. Intel instala o assistente oficial. AMD é pelo site (não há endereço direto).
- **Rede sempre guardada:** cópia dos drivers de rede em `C:\Drivers\Rede`, com botões de guardar e reinstalar sem internet. Antes de qualquer atualização de driver a cópia é feita sozinha.

### 5.12 Outros

- **Otimizar o PC:** limpa temporários, libera memória, alto desempenho, mostra o que está pesando.
- **Mixer:** volume por app.
- **Relógio na tela:** janela transparente por cima do papel de parede, que não recebe cliques.
- **Rastro do mouse** (Cometa, Faíscas, Bolhas): uma janelinha de 480 px em volta do cursor. O desenho é feito direto nos pixels e entregue ao Windows junto com a posição, numa chamada só.
- **Modo leve:** desliga rastro e animações contínuas.

---

## 6. O construtor da ISO

`scripts\construir-iso.ps1`, chamado pelo `5-construir-iso.bat`. Precisa do ISO oficial, do Windows ADK (Ferramentas de Implantação) e de 25 GB livres.

O que ele faz, em ordem:
1. Abre a imagem do Windows (DISM) numa pasta de trabalho.
2. Remove os apps que não fazem falta (Clima, Notícias, Mapas, Teams, Clipchamp, Copilot, Widgets etc.).
3. **Drivers:** por padrão, coloca os drivers de rede do PC onde você constrói; opção de todos os drivers ou nenhum. Inclui o que estiver em `scripts\drivers-extras`.
4. Aplica os ajustes de registro (sem propagandas, telemetria no mínimo, sem Copilot/Recall, ajustes de jogos).
5. Coloca a Ilha e a Central dentro do sistema.
6. **Windhawk (opcional):** baixa o instalador oficial e deixa para instalar no primeiro login; se existir a pasta `scripts\windhawk-pronto`, o mod já entra ligado.
7. Gera o arquivo de respostas (pula conta Microsoft e requisitos; a escolha do disco continua manual, de propósito).
8. Gera o ISO com arranque UEFI e BIOS.

Para instalar num PC real, o ISO vai para um pendrive (Rufus ou Ventoy).

---

## 7. O que foi tentado e abandonado

- **Papel de parede animado:** no Windows 11 26H2 (build 26300), nada colocado atrás dos ícones da área de trabalho é desenhado. Um autoteste confirmou em seis formas diferentes. A alternativa "por cima" funcionava mas matava o botão direito da área de trabalho. Decisão: fica só o relógio na tela; quem quiser papel animado usa o Wallpaper Engine.
- **SecureUxTheme** como liberador de temas: não funcionou nesta versão do Windows. Ficou o Windhawk.
- **Estilo "Vivo":** removido junto com o papel animado.

---

## 8. Estado de cada parte

**Testado e confirmado pelo usuário**
- Ilha em Rust: compilou, abriu no PC de verdade e está rápida (25 de dezembro).
- Ilha, Central, temas e paletas básicos.
- Arrastar apps para o dock.
- Tema de janelas gerado, aplicado com o Windhawk (visto no Painel de Controle).
- Consumo da ilha parada (0% de CPU, ~58 MB).
- A ISO anterior instalou e rodou na máquina virtual.

**Compilou, mas o comportamento não foi relatado**
- Menu Iniciar próprio, tecla Windows, molduras das janelas.
- Estilos novos (Windows 7, XP, 8, 10, Minimal, Terminal, Ilha total).
- Painel de jogos, ícone na bandeja, página Windows, drivers, sons/ponteiro/bloqueio.
- Widgets do dock (última compilação com sucesso: 26 de novembro, 00:03).

**Ainda não compilado**
- Padrão devolvendo o Windows como estava: compilou no PC; a ida ao Mac e a volta passaram num Windows simulado (Wine), menos tela de bloqueio, ponteiro e plano de energia, que ele não tem.
- Central nova: testada só no simulador.
- Barras de tarefas, menu Iniciar, tela de programas, tecla Windows, molduras, mosaico, painel lateral, relógio e rastro em Rust, e a animação das janelas por estilo: só passaram pela checagem de tipos e pelos testes das regras.
- Mixer, painel de jogos e balões em Rust, e o login pelo `IlhaNativa.exe`: só passaram pela checagem de tipos e pelos testes das regras.
- Prévia das janelas, copiados e guardados, ícone da bandeja em Rust e a saída do Ilha.exe da memória: só passaram pela checagem de tipos e pelos testes das regras. Manter o modo escuro ao trocar de estilo foi testado no simulador.
- Dock em Rust, captura na ilha e andamento da música: só passaram pela checagem de tipos e pelos testes das regras.
- Barra de cima em Rust: só passou pela checagem de tipos e pelos testes das regras.
- Arrastar para reorganizar os widgets (gravado na pasta em 5 de dezembro).
- Mudanças do construtor da ISO (drivers e Windhawk) nunca foram executadas.

**Pontos onde a certeza é menor** (dependem de detalhes do Windows não conferidos)
- Consulta de driver da NVIDIA (endereços de memória).
- Pausa das atualizações e troca da tela de bloqueio.
- Nomes dos arquivos do ponteiro preto.
- Códigos da Microsoft Store dos apps removidos.
- Captura e restauração da configuração do Windhawk.

---

## 9. Limitações conhecidas

- Programas com barra de título própria (Chrome, Discord) ignoram a cor da moldura.
- Jogos do Xbox/Game Pass não aparecem na biblioteca.
- O modo jogo automático reage a qualquer tela cheia, inclusive vídeo.
- O Windhawk se coloca dentro dos outros programas; algum anti-cheat pode reclamar.
- A máquina virtual não tem placa de som nem placa de vídeo real, então áudio, drivers e placa de vídeo só se testam no PC de verdade.
- O menu Iniciar próprio abre sempre no monitor principal.

## 10. Ideias ainda não feitas

- Monitor de FPS e temperatura na ilha.
- Perfis por jogo.
- Widgets de contas (IA, Stripe, Gmail, GitHub), conforme o que for usado.
- Zonas de janelas (arrastar com Shift) e áreas de trabalho com nome.
- Dock no topo.

---

## 11. Onde ficam os dados

| O quê | Onde |
|---|---|
| Configuração | `%AppData%\Ilha\config.json` |
| Como o Windows estava antes do estilo | `%AppData%\Ilha\antes-do-estilo.json` e pasta `AntesDoEstilo` |
| Erros com o programa rodando | `%AppData%\Ilha\erros.log` |
| Diagnósticos | `%AppData%\Ilha\registro.log` |
| Papéis de parede gerados | `%AppData%\Ilha\PapeisDeParede` |
| Sons gerados | `%AppData%\Ilha\Sons` |
| Tarefas, notas, tempo de tela | `%AppData%\Ilha\tarefas.json`, `notas.txt`, `tempo-de-tela.json` |
| Alarmes | `%AppData%\Ilha\alarmes.json` |
| Temas de janela gerados | `C:\Windows\Resources\Themes\Ilha` |
| Drivers de rede guardados | `C:\Drivers\Rede` |

## 12. Créditos

- **Smooth** (github.com/fursonek/smooth), partes `motion`, `shapes` e `compose`, licença MIT ou Apache 2.0: vidro e animação da ilha em Rust. As licenças estão em cada pasta de `IlhaRust\crates`. O programa principal dele é GPL e não foi usado.
- **Lumbak** (github.com/Joansitoh/lumbak), licença MIT: a leitura dos ícones (`IlhaRust\ilha\src\icone_direto.rs`, com a licença dentro), a entrega de respostas aos programas (`responder.rs`) e ideias para gastar menos memória.
- **Solis** (github.com/canraenn9/solis), GPL-3: só ideias (destaque no Alt+Tab, abrir programa por ele, rodinha, jogos grátis, alarme, disco). Nenhum código dele foi usado.
- **LRCLIB** (lrclib.net): as letras das músicas.
- **libmsstyle** (msstyleEditor), licença MIT: leitura e gravação do tema de janelas.
- **NAudio**: volume por aplicativo.
- **Open-Meteo**: dados do clima.
- **Windhawk** e o mod **UXTheme hook**: liberador de temas (opcional, não é nosso).
