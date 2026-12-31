using System.Diagnostics;
using System.Text;

namespace Ilha.Personalizacao;

/// <summary>Um app de terceiros usado por algum estilo.</summary>
/// <param name="Nome">Nome mostrado na Central.</param>
/// <param name="WingetId">Identificador no winget (instalador de apps do Windows).</param>
/// <param name="NomeNoIniciar">Como o app aparece no menu Iniciar (para abrir).</param>
/// <param name="Processos">Começo do nome dos processos (para fechar ao trocar de estilo).</param>
/// <param name="FecharAoTrocar">Falso para apps que precisam continuar rodando (ex.: Windhawk).</param>
internal sealed record AppDeEstilo(string Nome, string WingetId, string NomeNoIniciar, string[] Processos, bool FecharAoTrocar = true);

/// <summary>Um estilo: muda o jeito do sistema inteiro.</summary>
internal sealed record Estilo(
    string Id,
    string Nome,
    string Descricao,
    string Dica,
    string[] Gradiente,
    AppDeEstilo[] Apps,
    string[] Componentes,          // peças nativas do sistema: "Dock", "BarraSuperior"
    Action<AparenciaConfig> AjustesNativos)
{
    /// <summary>Visual próprio do estilo (null = não mexe nas cores nem no papel de parede).</summary>
    public VisualEstilo? Visual { get; init; }
}

/// <summary>A "cara" de um estilo: cores do Windows, papel de parede e formato das peças.</summary>
/// <param name="Papel">Cores do papel de parede gerado para o estilo.</param>
/// <param name="DockRaio">Arredondamento do dock (0 = quadrado, 30 = pílula).</param>
/// <param name="DockCor">Cor do dock (#AARRGGBB), ou null para seguir o tema.</param>
/// <param name="BarraCor">Cor da barra superior (#AARRGGBB), ou null para seguir o tema.</param>
/// <param name="IlhaFundo">Fundo da ilha: Preto, Grafite ou Vidro.</param>
internal sealed record VisualEstilo(string Acento, string Modo, string[] Papel, double DockRaio = 20,
                                    string? DockCor = null, bool DockTextoEscuro = false,
                                    string? BarraCor = null, string IlhaFundo = "Preto")
{
    /// <summary>Sons do sistema no estilo: Padrao, Chip (bipes de 8 bits) ou Suave.</summary>
    public string Sons { get; init; } = "Padrao";
    /// <summary>Ponteiro do mouse: Padrao (branco) ou Preto.</summary>
    public string Cursor { get; init; } = "Padrao";
    /// <summary>Fundo de dentro das janelas no tema gerado ("#RRGGBB"); null = pelo modo claro/escuro.</summary>
    public string? JanelaFundo { get; init; }
    /// <summary>Cor da barra de título da janela em uso ("#RRGGBB"); null = não mexe nas janelas.</summary>
    public string? JanelaTitulo { get; init; }
    public string? JanelaTituloInativo { get; init; }
    public string JanelaTexto { get; init; } = "#FFFFFF";
    public string? JanelaTextoInativo { get; init; }
    public string? JanelaBorda { get; init; }
    /// <summary>Cantos quadrados, como nas janelas antigas.</summary>
    public bool JanelaQuadrada { get; init; }
}

internal static class Estilos
{
    // ---------------- Apps usados pelos estilos ----------------
    public static readonly AppDeEstilo Seelen = new("Seelen UI", "Seelen.SeelenUI", "Seelen UI", new[] { "seelen", "slu-" });
    public static readonly AppDeEstilo Flow = new("Flow Launcher", "Flow-Launcher.Flow-Launcher", "Flow Launcher", new[] { "Flow.Launcher" });
    public static readonly AppDeEstilo Lively = new("Lively Wallpaper", "rocksdanister.LivelyWallpaper", "Lively Wallpaper", new[] { "Lively" });
    public static readonly AppDeEstilo Rainmeter = new("Rainmeter", "Rainmeter.Rainmeter", "Rainmeter", new[] { "Rainmeter" });
    public static readonly AppDeEstilo GlazeWM = new("GlazeWM", "glzr-io.glazewm", "GlazeWM", new[] { "glazewm" });
    public static readonly AppDeEstilo Yasb = new("YASB", "AmN.yasb", "YASB", new[] { "yasb" });
    public static readonly AppDeEstilo Windhawk = new("Windhawk", "RamenSoftware.Windhawk", "Windhawk", new[] { "windhawk" }, FecharAoTrocar: false);

    public static readonly AppDeEstilo[] TodosOsApps = { Seelen, Flow, Lively, Rainmeter, GlazeWM, Yasb, Windhawk };

    // ---------------- Os estilos ----------------
    public static readonly List<Estilo> Todos = new()
    {
        new Estilo("Padrao", "Padrão",
            "O seu Windows como estava antes do estilo: cores, papel de parede, sons, ponteiro e barra.",
            "Nenhum app extra rodando: o mais leve de todos.",
            new[] { "#2A2A2E", "#3A3A40", "#1C1C1E" },
            Array.Empty<AppDeEstilo>(),
            Array.Empty<string>(),
            a => { a.OcultarBarra = false; }),

        new Estilo("Mac", "Mac",
            "Dock embaixo e barra de menus em cima.",
            "Como usar:\n" +
            "• Arraste apps do Iniciar, da área de trabalho ou do Explorador para o dock para fixar.\n" +
            "• Segure um app do dock e arraste para o lado para mudar a ordem.\n" +
            "• Clique direito num app do dock para fixar, desafixar ou fechar.\n" +
            "• O menu à esquerda da barra superior tem Central, mixer e desligar.",
            new[] { "#1B2A6B", "#5E5CE6", "#BF5AF2" },
            Array.Empty<AppDeEstilo>(),
            new[] { "Dock", "BarraSuperior" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#0A84FF", "Claro", new[] { "#C9D6FF", "#E2E2F8", "#9DB8FF" }, DockRaio: 22) { Cursor = "Preto", Sons = "Suave" } },

        new Estilo("Ilhas", "Ilhas",
            "Barra feita de ilhas de vidro soltas embaixo: o PC, o tempo, seus apps, a música e o relógio, cada um na sua.",
            "Como usar:\n" +
            "• A tecla Windows ou os quadradinhos abrem o menu Iniciar da Ilha.\n" +
            "• Clique na música para tocar ou pausar, no tempo para ver a previsão e no relógio para abrir o calendário.\n" +
            "• Clique direito num app para fixar na barra, abrir outra janela ou fechar.",
            new[] { "#04342C", "#0F6E56", "#5DCAA5" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#1D9E75", "Escuro", new[] { "#04342C", "#0F6E56", "#1D9E75" }, IlhaFundo: "Vidro") { Sons = "Suave" } },

        new Estilo("Produtividade", "Produtividade",
            "Abra seus programas e eles se encaixam sozinhos: o primeiro à esquerda, os outros empilhados à direita. Barra de status no topo.",
            "Como usar:\n" +
            "• A barra mostra a janela em uso, o processador e a memória. Com mais de uma área de trabalho (Win+Ctrl+D cria), aparecem os números delas: clique para ir.\n" +
            "• Abra os apps pela tecla Windows; eles se organizam sozinhos.\n" +
            "• Alt+Shift+Enter: a janela atual vira a principal.\n" +
            "• Alt+Shift+← / →: muda a janela de lugar.\n" +
            "• Alt+Shift+↑ / ↓: troca o foco entre as janelas.\n" +
            "• Alt+Shift+F: pausa o mosaico (aperte de novo para voltar).\n" +
            "Janelas maximizadas ou de tamanho fixo ficam de fora.",
            new[] { "#11111B", "#1E1E2E", "#313244" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSuperior", "Mosaico" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#89B4FA", "Escuro", new[] { "#11111B", "#1E1E2E", "#181825" }, BarraCor: "#F211111B", IlhaFundo: "Grafite") },

        new Estilo("Retro", "Retrô",
            "Barra de tarefas clássica, cinza e com relevo, como nos anos 90.",
            "Como usar:\n" +
            "• Iniciar ou a tecla Windows abre o menu cinza clássico, com busca e \"Todos os programas\".\n" +
            "• Clique num botão da barra para ir até a janela; clique de novo para minimizar.\n" +
            "• Clique direito num botão para fechar a janela.\n" +
            "• Clique no relógio para ver notificações e calendário.",
            new[] { "#008080", "#C0C0C0", "#000080" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraClassica" },
            a => { a.OcultarBarra = true; a.Sons = "Padrao"; })
        {
            Visual = new("#008080", "Claro", new[] { "#008080", "#008080", "#008080" })
            {
                JanelaTitulo = "#000080", JanelaTituloInativo = "#808080", JanelaTexto = "#FFFFFF", JanelaTextoInativo = "#C0C0C0",
                JanelaBorda = "#C0C0C0", JanelaQuadrada = true, Sons = "Chip", JanelaFundo = "#C0C0C0",
            },
        },

        new Estilo("Sete", "Windows 7",
            "Barra de vidro azul com o botão Iniciar redondo, apps só com o ícone e relógio com data, como no Windows 7.",
            "Como usar:\n" +
            "• A bolinha ou a tecla Windows abre o menu Iniciar de duas colunas, com busca e \"Todos os programas\".\n" +
            "• Cada app tem um botão só; se tiver várias janelas, o clique mostra a lista.\n" +
            "• Clique direito num app para fixar na barra, abrir outra janela ou fechar.\n" +
            "• A faixa no canto direito mostra a área de trabalho; o relógio abre o calendário.",
            new[] { "#0B4F9E", "#2A8AD4", "#7FC6F2" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#3A8DDE", "Claro", new[] { "#0B4F9E", "#2A8AD4", "#7FC6F2" }, IlhaFundo: "Vidro")
            {
                JanelaTitulo = "#8DBCE8", JanelaTituloInativo = "#C9DDF0", JanelaTexto = "#000000", JanelaTextoInativo = "#4A4A4A",
                JanelaBorda = "#5B8FC4",
            },
        },

        new Estilo("XP", "Windows XP",
            "Barra azul com o botão Iniciar verde, janelas de título azul e o campo verde ao fundo, como no Windows XP.",
            "Como usar:\n" +
            "• O botão verde ou a tecla Windows abre o menu Iniciar azul de duas colunas.\n" +
            "• Cada app tem um botão só; se tiver várias janelas, o clique mostra a lista.\n" +
            "• Clique direito num app para fixar na barra, abrir outra janela ou fechar.",
            new[] { "#245EDC", "#3C9A3C", "#7FB2F0" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#245EDC", "Claro", new[] { "#5A9BE8", "#8CC6F5", "#5BAA3C" })
            {
                JanelaTitulo = "#0A5FDC", JanelaTituloInativo = "#7A96DF", JanelaTexto = "#FFFFFF", JanelaTextoInativo = "#D8E4F8",
                JanelaBorda = "#0A3FB5",
            },
        },

        new Estilo("Dez", "Windows 10",
            "Barra escura e reta com botão de notificações, Iniciar quadrado e janelas de cantos retos, como no Windows 10.",
            "Como usar:\n" +
            "• O botão do canto ou a tecla Windows abre o menu Iniciar escuro.\n" +
            "• A linha azul embaixo do ícone mostra os apps abertos.\n" +
            "• Clique direito num app para fixar na barra, abrir outra janela ou fechar.",
            new[] { "#1F1F1F", "#0078D7", "#004E8C" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#0078D7", "Escuro", new[] { "#0A2A4F", "#0078D7", "#001B33" }, IlhaFundo: "Grafite")
            {
                JanelaTitulo = "#0078D7", JanelaTituloInativo = "#2B2B2B", JanelaTexto = "#FFFFFF", JanelaTextoInativo = "#9A9A9A",
                JanelaBorda = "#0078D7", JanelaQuadrada = true,
            },
        },

        new Estilo("Minimal", "Minimal",
            "O app atual, o relógio e os ícones direto no papel de parede, sem fundo nenhum. Sem barra de tarefas, sem dock à vista, cores neutras.",
            "Como usar:\n" +
            "• A tecla Windows abre o menu Iniciar.\n" +
            "• Encoste o mouse na borda de baixo para o dock aparecer; ele some sozinho.\n" +
            "• O menu à esquerda da barra tem Central, mixer e desligar.",
            new[] { "#EDEDED", "#CFCFCF", "#8A8A8A" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSuperior", "DockOculto" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#6E6E73", "Claro", new[] { "#F2F2F2", "#E4E4E6", "#D6D6DA" }, DockRaio: 14, DockCor: "#E6FFFFFF", DockTextoEscuro: true,
                         BarraCor: "#F21C1C1E", IlhaFundo: "Preto") { Cursor = "Preto", Sons = "Suave" },
        },

        new Estilo("Terminal", "Terminal",
            "Preto e verde, janelas em mosaico de cantos retos e uma linha de texto no topo com tudo: programas, processador e hora.",
            "Como usar:\n" +
            "• As janelas se encaixam sozinhas (Alt+Shift+Enter, setas e F, como no Produtividade).\n" +
            "• Na linha de cima, clique no nome de um programa para ir até ele. O que está em uso fica aceso.\n" +
            "• Seu nome no canto ou a tecla Windows abre o menu Iniciar em letra de terminal.\n" +
            "• Encoste o mouse embaixo para o dock aparecer.",
            new[] { "#000000", "#003B1A", "#00FF66" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSuperior", "Mosaico", "DockOculto" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#00C853", "Escuro", new[] { "#000000", "#001A0B", "#000000" }, DockRaio: 0, DockCor: "#F2000000",
                         BarraCor: "#FF000000", IlhaFundo: "Preto")
            {
                JanelaTitulo = "#000000", JanelaTituloInativo = "#0A0A0A", JanelaTexto = "#00FF66", JanelaTextoInativo = "#0A7A3A",
                JanelaBorda = "#00C853", JanelaQuadrada = true, Sons = "Chip", JanelaFundo = "#0A0A0A",
            },
        },

        new Estilo("Oito", "Windows 8",
            "Tela Iniciar inteira de blocos coloridos, barra na cor do papel de parede e janelas retas de título colorido, como no Windows 8.",
            "Como usar:\n" +
            "• O botão do canto ou a tecla Windows abre a tela Iniciar de blocos.\n" +
            "• Digite para procurar e aperte Enter; Esc fecha.\n" +
            "• Clique direito num app da barra para fixar, abrir outra janela ou fechar.",
            new[] { "#180052", "#4617B4", "#00ABA9" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete" },
            a => { a.OcultarBarra = true; })
        {
            Visual = new("#4617B4", "Claro", new[] { "#180052", "#4617B4", "#2D89EF" })
            {
                JanelaTitulo = "#4617B4", JanelaTituloInativo = "#EBEBEB", JanelaTexto = "#FFFFFF", JanelaTextoInativo = "#6A6A6A",
                JanelaBorda = "#4617B4", JanelaQuadrada = true,
            },
        },

        new Estilo("IlhaTotal", "Ilha total",
            "Sem barra nenhuma: só a ilha no topo. O Iniciar da Ilha e o dock aparecem quando você chama.",
            "Como usar:\n" +
            "• A tecla Windows abre o menu Iniciar da Ilha, no meio da tela.\n" +
            "• Encoste o mouse embaixo para o dock aparecer; ele some sozinho.\n" +
            "• Clique direito na ilha: jogos e desempenho, mixer, timer e Central.",
            new[] { "#0B0B10", "#1B1B2A", "#5E5CE6" },
            Array.Empty<AppDeEstilo>(),
            new[] { "DockOculto" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#5E5CE6", "Escuro", new[] { "#0B0B10", "#1B1B2A", "#14142A" }, DockRaio: 24, DockCor: "#B814141C", IlhaFundo: "Vidro") { Sons = "Suave" } },

        new Estilo("Ubuntu", "Ubuntu",
            "Dock em pé colado na esquerda, de cima a baixo, e barra fina no topo com o relógio no meio, como no Ubuntu.",
            "Como usar:\n" +
            "• Arraste apps para o dock da esquerda para fixar; arraste para cima ou para baixo para reordenar.\n" +
            "• A barra do topo mostra o app atual, rede, volume e relógio.",
            new[] { "#2C001E", "#77216F", "#E95420" },
            Array.Empty<AppDeEstilo>(),
            new[] { "DockEsquerda", "BarraSuperior" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#E95420", "Escuro", new[] { "#2C001E", "#77216F", "#E95420" }, DockRaio: 10, DockCor: "#E62C001E", BarraCor: "#F21D1D1D", IlhaFundo: "Grafite")
            { JanelaTitulo = "#2C2C2C", JanelaTituloInativo = "#3A3A3A", JanelaTexto = "#FFFFFF", JanelaTextoInativo = "#A0A0A0", JanelaBorda = "#1D1D1D" } },

        new Estilo("Zen", "Zen",
            "Tela vazia: só a ilha. O dock aparece quando você encosta o mouse embaixo.",
            "Como usar:\n" +
            "• Encoste o mouse na borda de baixo da tela para o dock aparecer.\n" +
            "• Tire o mouse e ele some sozinho. As janelas usam a tela inteira.",
            new[] { "#101014", "#1C1C22", "#2A2A33" },
            Array.Empty<AppDeEstilo>(),
            new[] { "DockOculto" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#8E8E93", "Escuro", new[] { "#0E0E11", "#1A1A20", "#101014" }, DockRaio: 16, DockCor: "#99101014", IlhaFundo: "Vidro") },

        new Estilo("ChromeOS", "ChromeOS",
            "Prateleira de ponta a ponta com os apps no meio, e uma grade com todos os apps em tela cheia.",
            "Como usar:\n" +
            "• O círculo no canto (ou Ctrl+Alt+Espaço) abre a grade de apps.\n" +
            "• Clique direito num app para fixar na prateleira, abrir outra janela ou fechar.\n" +
            "• Digite para procurar e aperte Enter; Esc fecha.",
            new[] { "#1A73E8", "#34A853", "#FBBC04" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete", "Lancador" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#1A73E8", "Claro", new[] { "#E8F0FE", "#D2E3FC", "#FEF7E0" }, DockRaio: 30, DockCor: "#F2FFFFFF", DockTextoEscuro: true) },

        new Estilo("Console", "Console",
            "Uma fileira com os seus jogos embaixo e a tela inicial de cartões grandes, para usar pelo controle ou pelo teclado.",
            "Como usar:\n" +
            "• Ctrl+Alt+Espaço abre a tela de cartões.\n" +
            "• Setas escolhem, Enter abre, Esc fecha. Digite para procurar.\n" +
            "• Na área de trabalho, o controle anda pela fileira: A abre, Y abre os cartões, B fecha.",
            new[] { "#0B132B", "#1C2541", "#5BC0BE" },
            Array.Empty<AppDeEstilo>(),
            new[] { "BarraSete", "Cartoes" },
            a => { a.OcultarBarra = true; })
        { Visual = new("#5BC0BE", "Escuro", new[] { "#0B132B", "#1C2541", "#3A506B" }, DockRaio: 8, DockCor: "#E60B132B", IlhaFundo: "Grafite") },

        new Estilo("Painel", "Painel",
            "Painel na direita com relógio, calendário, uso do PC e notas, sempre à vista.",
            "Como usar:\n" +
            "• A barra de tarefas do Windows continua normal.\n" +
            "• Clique em Notas e escreva; salva sozinho.",
            new[] { "#14213D", "#22335C", "#FCA311" },
            Array.Empty<AppDeEstilo>(),
            new[] { "PainelLateral" },
            a => { a.OcultarBarra = false; })
        { Visual = new("#FCA311", "Escuro", new[] { "#14213D", "#22335C", "#0B1220" }) },

        new Estilo("Gamer", "Gamer",
            "Tudo desligado, barra escondida e desempenho na ilha.",
            "Passe o mouse na ilha para ver processador, memória e placa de vídeo. O plano de energia fica em alto desempenho.",
            new[] { "#07070B", "#3A0E0E", "#7A1F1F" },
            Array.Empty<AppDeEstilo>(),
            Array.Empty<string>(),
            a => { a.OcultarBarra = true; })
        { Visual = new("#FF453A", "Escuro", new[] { "#07070B", "#3A0E0E", "#120406" }) },
    };

    public static Estilo Obter(string id) => Todos.FirstOrDefault(e => e.Id == id) ?? Todos[0];
}

/// <summary>Instala, liga e desliga os apps de cada estilo.</summary>
internal static class EstilosService
{
    private const string PlanoAltoDesempenho = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
    private const string PlanoEquilibrado = "381b4222-f693-41f8-9e2b-6f3c8a2a5fd5";

    /// <summary>Ativa um estilo. "progresso" recebe mensagens para mostrar na tela.</summary>
    public static async Task<List<string>> AtivarAsync(Estilo estilo, Config cfg, IProgress<string> progresso)
    {
        var avisos = new List<string>();
        string anterior = cfg.EstiloAtivo;

        // 1. Instala o que falta
        foreach (var app in estilo.Apps)
        {
            progresso.Report($"Verificando {app.Nome}...");
            if (await EstaInstaladoAsync(app)) continue;

            progresso.Report($"Baixando e instalando {app.Nome} (pode levar alguns minutos)...");
            if (!await InstalarAsync(app))
                avisos.Add($"Não consegui instalar o {app.Nome}. Confira a internet e se o \"Instalador de Aplicativo\" (winget) está atualizado na Microsoft Store.");
        }

        // 2. Fecha os apps dos outros estilos
        progresso.Report("Fechando os apps do estilo anterior...");
        FecharAppsQueNaoSaoDe(estilo);

        // As cores deste estilo ficam anotadas para quando a pessoa voltar a ele
        if (anterior != estilo.Id) CoresDoEstilo.Guardar(cfg, anterior);

        // Voltar para o Padrão é devolver o Windows exatamente como estava antes do estilo
        if (estilo.Id == "Padrao")
        {
            progresso.Report("Devolvendo o Windows como estava...");
            // Sem o estado guardado não dá para saber o plano de energia de antes: volta ao equilibrado
            if (anterior == "Gamer" && !EstadoAnterior.Existe) await RodarAsync("powercfg", $"/setactive {PlanoEquilibrado}");
            avisos.AddRange(await EstadoAnterior.VoltarAsync(cfg));
            cfg.EstiloAtivo = estilo.Id;
            return avisos;
        }
        try
        {
            await EstadoAnterior.GuardarAsync(cfg);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            avisos.Add("Não consegui guardar como o Windows estava; ao voltar para o Padrão, algo pode ficar diferente.");
        }

        // 3. Ajustes do próprio Windows
        progresso.Report("Ajustando o Windows...");
        estilo.AjustesNativos(cfg.Aparencia);

        // Cada estilo tem a sua cara: cor do Windows, modo, papel de parede e fundo da ilha
        if (estilo.Visual is { } visual)
        {
            var a = cfg.Aparencia;
            a.CorDestaque = visual.Acento;
            // Claro ou escuro é escolha da pessoa: o estilo não mexe nisso
            if (a.Modo != "Automatico") a.Modo = SistemaVisual.ModoClaroAtivo ? "Claro" : "Escuro";
            a.CorAutomatica = false;
            string papel = GeradorDePapel.Obter("estilo-" + estilo.Id, visual.Papel);
            a.PapelClaro = papel;
            // Estilos claros têm uma versão noturna do papel de parede, com as mesmas cores
            a.PapelEscuro = visual.Modo == "Claro" ? GeradorDePapel.Obter("estilo-" + estilo.Id + "-noite", GeradorDePapel.Escurecer(visual.Papel)) : papel;
            if (!a.ClaroAgora(DateTime.Now)) papel = a.PapelEscuro;
            a.Tema = "Estilo: " + estilo.Nome;
            cfg.PaletaAtiva = "";
            cfg.CenaAtiva = "";
            cfg.Fundo = visual.IlhaFundo;
            cfg.EstiloIlha = "Sistema";
            cfg.UsarCorDoWindows = true;
            if (CoresDoEstilo.Devolver(cfg, estilo.Id)) papel = a.ClaroAgora(DateTime.Now) ? a.PapelClaro : a.PapelEscuro;

            // Sons e ponteiro do estilo (quem escolheu "Silencioso" continua em silêncio)
            if (a.Sons != "Silencioso") a.Sons = visual.Sons;
            a.Cursores = visual.Cursor;

            // A tela de bloqueio acompanha o papel de parede do estilo
            if (a.BloqueioSegueEstilo)
            {
                try { await SistemaVisual.DefinirTelaDeBloqueioAsync(papel); }
                catch (Exception ex)
                {
                    Registro.Erro(ex);
                    avisos.Add("Não consegui trocar a tela de bloqueio.");
                }
            }
        }
        avisos.AddRange(await Task.Run(() => SistemaVisual.DefinirBarraEIniciar(cfg.Aparencia)));

        if (estilo.Id == "Gamer")
            await RodarAsync("powercfg", $"/setactive {PlanoAltoDesempenho}");
        else if (anterior == "Gamer")
            await RodarAsync("powercfg", $"/setactive {PlanoEquilibrado}");

        // 4. Abre os apps do novo estilo
        foreach (var app in estilo.Apps)
        {
            progresso.Report($"Abrindo {app.Nome}...");
            if (!await AbrirAsync(app))
                avisos.Add($"Não achei o {app.Nome} no menu Iniciar para abrir. Abra ele uma vez pelo Iniciar.");
        }

        cfg.EstiloAtivo = estilo.Id;
        return avisos;
    }

    /// <summary>
    /// Chamado pela ilha depois do login: fecha apps de outros estilos e
    /// abre os do estilo ativo que não estiverem rodando (sem instalar nada).
    /// </summary>
    public static async Task GarantirAsync(Config cfg)
    {
        try
        {
            var estilo = Estilos.Obter(cfg.EstiloAtivo);
            FecharAppsQueNaoSaoDe(estilo);
            foreach (var app in estilo.Apps)
            {
                if (!EstaRodando(app)) await AbrirAsync(app);
            }
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    // ------------------------------------------------------------------

    private static void FecharAppsQueNaoSaoDe(Estilo estilo)
    {
        foreach (var app in Estilos.TodosOsApps)
        {
            if (!app.FecharAoTrocar || estilo.Apps.Contains(app)) continue;
            foreach (var processo in ProcessosDe(app))
            {
                try { processo.Kill(entireProcessTree: true); }
                catch { /* sem permissão ou já fechou */ }
                finally { processo.Dispose(); }
            }
        }
    }

    private static bool EstaRodando(AppDeEstilo app)
    {
        var lista = ProcessosDe(app);
        bool rodando = lista.Count > 0;
        foreach (var p in lista) p.Dispose();
        return rodando;
    }

    private static List<Process> ProcessosDe(AppDeEstilo app)
    {
        var resultado = new List<Process>();
        foreach (var p in Process.GetProcesses())
        {
            if (app.Processos.Any(prefixo => p.ProcessName.StartsWith(prefixo, StringComparison.OrdinalIgnoreCase)))
                resultado.Add(p);
            else
                p.Dispose();
        }
        return resultado;
    }

    private static async Task<bool> EstaInstaladoAsync(AppDeEstilo app)
    {
        var (codigo, saida) = await RodarAsync("winget",
            $"list --id {app.WingetId} -e --accept-source-agreements --disable-interactivity");
        return codigo == 0 && saida.Contains(app.WingetId, StringComparison.OrdinalIgnoreCase);
    }

    private static async Task<bool> InstalarAsync(AppDeEstilo app)
    {
        var (codigo, _) = await RodarAsync("winget",
            $"install --id {app.WingetId} -e --silent --accept-package-agreements --accept-source-agreements --disable-interactivity");
        return codigo == 0 || await EstaInstaladoAsync(app);
    }

    /// <summary>Abre o app pelo atalho do menu Iniciar (funciona com apps comuns e da Store).</summary>
    private static async Task<bool> AbrirAsync(AppDeEstilo app)
    {
        string comando = $"(Get-StartApps | Where-Object {{ $_.Name -like '{app.NomeNoIniciar}*' }} | Select-Object -First 1).AppID";
        var (_, saida) = await RodarAsync("powershell", $"-NoProfile -NonInteractive -Command \"{comando}\"");
        string appId = saida.Trim();
        if (appId.Length == 0) return false;

        try
        {
            Process.Start(new ProcessStartInfo("explorer.exe", $"shell:AppsFolder\\{appId}") { UseShellExecute = true });
            return true;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return false;
        }
    }

    public static async Task<(int Codigo, string Saida)> RodarAsync(string programa, string argumentos)
    {
        try
        {
            var info = new ProcessStartInfo(programa, argumentos)
            {
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8,
            };
            using var processo = Process.Start(info);
            if (processo == null) return (-1, "");
            var leitura = processo.StandardOutput.ReadToEndAsync();
            _ = processo.StandardError.ReadToEndAsync();
            await processo.WaitForExitAsync();
            return (processo.ExitCode, await leitura);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return (-1, "");
        }
    }
}
