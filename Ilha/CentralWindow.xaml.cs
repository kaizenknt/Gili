using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Ilha.Personalizacao;
using Ilha.Shell;
using Microsoft.Win32;
using Elipse = System.Windows.Shapes.Ellipse;

namespace Ilha;

/// <summary>A Central de Personalização: temas, visual do Windows e a ilha.</summary>
public partial class CentralWindow : Window
{
    // ---------- Opções das caixas de seleção (texto mostrado, valor salvo) ----------
    private static readonly (string, string)[] OpcoesAlinhamento = { ("Centralizados", "Centro"), ("À esquerda", "Esquerda") };
    private static readonly (string, string)[] OpcoesPesquisa = { ("Oculta", "Oculta"), ("Só o ícone", "Icone"), ("Caixa de pesquisa", "Caixa") };
    private static readonly (string, string)[] OpcoesLayout = { ("Padrão", "Padrao"), ("Mais fixados", "MaisFixados"), ("Mais recomendações", "MaisRecomendacoes") };
    private static readonly (string, string)[] OpcoesCursor = { ("Normal", "32"), ("Grande", "48"), ("Muito grande", "64"), ("Enorme", "96") };
    private static readonly (string, string)[] OpcoesSons = { ("Padrão do Windows", "Padrao"), ("Silencioso", "Silencioso"), ("Chip (bipes de 8 bits)", "Chip"), ("Suave", "Suave") };

    private static readonly (string, string)[] OpcoesEstiloIlha = { ("Seguir o Windows", "Sistema"), ("Sempre escura", "Escuro"), ("Sempre clara", "Claro") };
    private static readonly (string, string)[] OpcoesCorIlha =
        { ("Azul", "#0A84FF"), ("Verde", "#30D158"), ("Roxo", "#BF5AF2"), ("Laranja", "#FF9F0A"), ("Rosa", "#FF375F"), ("Branco", "#FFFFFF") };
    private static readonly (string, string)[] OpcoesTamanho = { ("Pequena", "Pequena"), ("Normal", "Normal"), ("Grande", "Grande") };
    private static readonly (string, string)[] OpcoesFundo = { ("Sólido", "Preto"), ("Suave", "Grafite"), ("Vidro (translúcido)", "Vidro") };
    private static readonly (string, string)[] OpcoesAnimacao = { ("Mola (com quique)", "Mola"), ("Suave", "Suave"), ("Rápida", "Rapida") };
    private static readonly (string, string)[] OpcoesRelogio =
        { ("Nenhum", "Nenhum"), ("Grande", "Grande"), ("Fino", "Fino"), ("Neon", "Neon"), ("Analógico", "Analogico") };
    private static readonly (string, string)[] OpcoesPosicaoRelogio =
        { ("Centro", "Centro"), ("Canto superior esquerdo", "SuperiorEsquerdo"), ("Canto superior direito", "SuperiorDireito"),
          ("Canto inferior esquerdo", "InferiorEsquerdo"), ("Canto inferior direito", "InferiorDireito") };
    private static readonly (string, string)[] OpcoesFps = { ("Econômico (30 quadros)", "30"), ("Fluido (60 quadros)", "60") };
    private static readonly (string, string)[] OpcoesDistancia = { ("Colada no topo", "0"), ("Normal", "6"), ("Um pouco abaixo", "14"), ("Mais abaixo", "24") };

    private static readonly string[] Paleta =
    {
        "#0A84FF", "#5E5CE6", "#BF5AF2", "#FF375F", "#FF453A", "#FF9F0A",
        "#FFD60A", "#30D158", "#00C7BE", "#64D2FF", "#AC8E68", "#8E8E93",
    };

    private readonly Config _cfg = Config.Carregar();
    private readonly Dictionary<string, FrameworkElement> _paginas;
    private string _corAtual = "#0A84FF";

    public CentralWindow(string? pagina = null)
    {
        InitializeComponent();

        _paginas = new Dictionary<string, FrameworkElement>
        {
            ["Inicio"] = PaginaInicio,
            ["Estilos"] = PaginaEstilos,
            ["Otimizacao"] = PaginaOtimizacao,
            ["Temas"] = PaginaTemas,
            ["Cores"] = PaginaCores,
            ["Papel"] = PaginaPapel,
            ["PapelVivo"] = PaginaPapelVivo,
            ["Jogos"] = PaginaJogos,
            ["Windows"] = PaginaWindows,
            ["Drivers"] = PaginaDrivers,
            ["Widgets"] = PaginaWidgets,
            ["Barra"] = PaginaBarra,
            ["CursorSons"] = PaginaCursorSons,
            ["AreaTrabalho"] = PaginaAreaTrabalho,
            ["Ilha"] = PaginaIlha,
            ["IlhaConteudo"] = PaginaIlhaConteudo,
            ["IlhaUso"] = PaginaIlhaUso,
            ["Iniciar"] = PaginaIniciar,
            ["Janelas"] = PaginaJanelas,
            ["MeusTemas"] = PaginaMeusTemas,
            ["Instalar"] = PaginaInstalar,
            ["AoLigar"] = PaginaAoLigar,
            ["AppsRemovidos"] = PaginaAppsRemovidos,
            ["Atualizacoes"] = PaginaAtualizacoes,
        };

        // Na primeira vez, começa do jeito que o Windows já está (nada muda sem você pedir).
        if (!_cfg.Aparencia.Inicializada)
        {
            SistemaVisual.LerEstadoAtual(_cfg.Aparencia);
            try { SalvarConfig(); } catch (Exception ex) { Registro.Erro(ex); }
        }

        AplicarCores();
        foreach (var p in _paginas.Values) Enxugar(p);
        PrepararJanela();
        PreencherCaixas();
        MontarAmostras();
        MostrarNaTela();
        MontarEstilos(); // as listas de cada página são montadas na primeira visita (IrPara)
        VigiarMudancas();
        PrepararEfeitos();
        ContentRendered += (_, _) => AliviarMemoria();
        Deactivated += (_, _) => AliviarMemoria();
        Activated += (_, _) => AoVoltarParaCa();

        // "--config jogos" abre direto naquela página
        IrPara(_paginas.Keys.FirstOrDefault(p => p.Equals(pagina, StringComparison.OrdinalIgnoreCase)) ?? "Inicio");
    }

    // =====================================================================
    // Caixas de seleção
    // =====================================================================

    private void PreencherCaixas()
    {
        Preencher(CmbAlinhamento, OpcoesAlinhamento);
        Preencher(CmbPesquisa, OpcoesPesquisa);
        Preencher(CmbIniciarLayout, OpcoesLayout);
        Preencher(CmbCursor, OpcoesCursor);
        Preencher(CmbSons, OpcoesSons);
        Preencher(CmbEstiloIlha, OpcoesEstiloIlha);
        Preencher(CmbCor, OpcoesCorIlha);
        Preencher(CmbTamanho, OpcoesTamanho);
        Preencher(CmbFundo, OpcoesFundo);
        Preencher(CmbAnimacao, OpcoesAnimacao);
        Preencher(CmbDistancia, OpcoesDistancia);
        Preencher(CmbRelogio, OpcoesRelogio);
        Preencher(CmbPosicaoRelogio, OpcoesPosicaoRelogio);
        Preencher(CmbFps, OpcoesFps);
        Preencher(CmbRastro, new[] { ("Nenhum", "Nenhum"), ("Cometa", "Cometa"), ("Faíscas", "Faiscas"), ("Bolhas", "Bolhas") });
        Preencher(CmbDockPosicao, new[] { ("Embaixo", "Embaixo"), ("À esquerda", "Esquerda"), ("À direita", "Direita") });

        Preencher(CmbDockTamanho, new[] { ("Mini", "Mini"), ("Pequeno", "Pequeno"), ("Normal", "Normal"), ("Grande", "Grande") });
        Preencher(CmbMedidorJogo, new[] { ("Não mostrar", "Nenhum"), ("À esquerda", "Esquerda"), ("No meio, em cima", "Ilha"), ("À direita", "Direita") });
        Preencher(CmbAltTabVisual, new[] { ("Janelas ao vivo", "Janelas"), ("Carrossel", "Carrossel"), ("Só os ícones", "Icones"), ("Lista", "Lista") });
        Preencher(CmbLetraDaMusica, new[] { ("Não mostrar", "Nao"), ("Com a ilha aberta", "Aberta"), ("Sempre à mostra", "Sempre") });
        Preencher(CmbIniciarPosicao, new[] { ("Automático", "Automatico"), ("No meio da tela", "Centro"), ("Embaixo, no meio", "Embaixo"), ("Embaixo, à esquerda", "Esquerda"), ("Embaixo da ilha", "Ilha") });
        PreencherMonitores();
        Microsoft.Win32.SystemEvents.DisplaySettingsChanged += MonitoresMudaram;
        Closed += (_, _) => Microsoft.Win32.SystemEvents.DisplaySettingsChanged -= MonitoresMudaram;
    }

    private void PreencherMonitores()
    {
        var telas = Telas.Listar();
        var monitores = telas.Select((_, i) => (i == 0 ? "Principal" : $"Monitor {i + 1}", i.ToString())).ToArray();
        if (monitores.Length == 0) monitores = new[] { ("Principal", "0") };
        Preencher(CmbMonitor, monitores);
        Preencher(CmbMonitorBarra, monitores.Prepend(("No mesmo da ilha", "-1")).ToArray());
        CartaoMonitorBarra.Visibility = telas.Count > 1 ? Visibility.Visible : Visibility.Collapsed;
    }

    /// <summary>Ligaram outro monitor, ou a barra do Windows mudou de monitor: os números podem ser outros.</summary>
    private void MonitoresMudaram(object? sender, EventArgs e) => Dispatcher.InvokeAsync(async () =>
    {
        await Task.Delay(700); // a ilha ainda vai anotar os números novos
        try { JuntarComODisco(); }
        catch (Exception ex) { Registro.Erro(ex); }
        bool antes = _mostrando;
        _mostrando = true;
        try
        {
            PreencherMonitores();
            Selecionar(CmbMonitor, _cfg.Monitor.ToString());
            Selecionar(CmbMonitorBarra, _cfg.MonitorBarra.ToString());
        }
        finally { _mostrando = antes; }
    });

    private void Preencher(ComboBox caixa, (string Rotulo, string Valor)[] itens)
    {
        caixa.Items.Clear();
        foreach (var item in itens)
            caixa.Items.Add(new ComboBoxItem { Content = item.Rotulo, Tag = item.Valor });
        Embelezar(caixa);
    }

    private static void Selecionar(ComboBox caixa, string valor)
    {
        for (int i = 0; i < caixa.Items.Count; i++)
        {
            if (caixa.Items[i] is ComboBoxItem { Tag: string v } && v.Equals(valor, StringComparison.OrdinalIgnoreCase))
            {
                caixa.SelectedIndex = i;
                return;
            }
        }
        caixa.SelectedIndex = 0;
    }

    private static string Valor(ComboBox caixa) => (caixa.SelectedItem as ComboBoxItem)?.Tag as string ?? "";

    // =====================================================================
    // Tela <-> configuração
    // =====================================================================

    private void MostrarNaTela()
    {
        _mostrando = true;
        try { PreencherTela(); }
        finally { _mostrando = false; }
        AtualizarAtalhos();
    }

    private void PreencherTela()
    {
        var a = _cfg.Aparencia;

        // Cores
        RbClaro.IsChecked = a.Modo == "Claro";
        RbEscuro.IsChecked = a.Modo == "Escuro";
        RbAuto.IsChecked = a.Modo == "Automatico";
        PainelHorarios.Visibility = a.Modo == "Automatico" ? Visibility.Visible : Visibility.Collapsed;
        TxtHoraClaro.Text = a.HoraClaro;
        TxtHoraEscuro.Text = a.HoraEscuro;
        SelecionarCor(a.CorDestaque);
        ChkCorAutomatica.IsChecked = a.CorAutomatica;
        ChkTransparencia.IsChecked = a.Transparencia;
        ChkCorNaBarra.IsChecked = a.CorNaBarra;
        ChkCorNasJanelas.IsChecked = a.CorNasJanelas;

        // Papel de parede
        MostrarPapel(PreviaPapelClaro, TxtPapelClaro, a.PapelClaro);
        MostrarPapel(PreviaPapelEscuro, TxtPapelEscuro, a.PapelEscuro);

        // Barra e Iniciar
        Selecionar(CmbAlinhamento, a.BarraAlinhamento);
        Selecionar(CmbPesquisa, a.Pesquisa);
        ChkVisaoTarefas.IsChecked = a.VisaoDeTarefas;
        ChkWidgets.IsChecked = a.Widgets && !SistemaVisual.WidgetsRemovidos;
        ChkWidgets.IsEnabled = !SistemaVisual.WidgetsRemovidos;
        ChkWidgets.Content = SistemaVisual.WidgetsRemovidos ? "Botão Widgets (removidos deste Windows)" : "Botão Widgets";
        ChkOcultarBarra.IsChecked = a.OcultarBarra;
        Selecionar(CmbIniciarLayout, a.IniciarLayout);
        ChkIniciarRecentes.IsChecked = a.IniciarRecentes;

        // Cursor e sons
        Selecionar(CmbCursor, a.CursorTamanho.ToString());
        Selecionar(CmbSons, a.Sons);

        // Área de trabalho
        ChkIconeComputador.IsChecked = a.IconeComputador;
        ChkIconeLixeira.IsChecked = a.IconeLixeira;
        ChkIconeUsuario.IsChecked = a.IconeUsuario;
        ChkIconeRede.IsChecked = a.IconeRede;
        ChkExtensoes.IsChecked = a.MostrarExtensoes;

        // Ilha
        ChkAtivada.IsChecked = _cfg.Ativada;
        ChkMidia.IsChecked = _cfg.MostrarMidia;
        ChkVolume.IsChecked = _cfg.MostrarVolume;
        ChkSubstituirVolume.IsChecked = _cfg.SubstituirPopupVolume;
        ChkSubstituirVolume.IsEnabled = _cfg.MostrarVolume;
        ChkBateria.IsChecked = _cfg.MostrarBateria;
        ChkMicCamera.IsChecked = _cfg.MostrarMicCamera;
        ChkCapturas.IsChecked = _cfg.MostrarCapturas;
        ChkCopiados.IsChecked = _cfg.GuardarCopiados;
        ChkExpandir.IsChecked = _cfg.ExpandirAoPassarMouse;
        ChkTelaCheia.IsChecked = _cfg.EsconderEmTelaCheia;
        ChkRecolher.IsChecked = _cfg.RecolherSobJanelas;
        Selecionar(CmbEstiloIlha, _cfg.EstiloIlha);
        ChkCorDoWindows.IsChecked = _cfg.UsarCorDoWindows;
        ChkCorDoWindows_Mudou(this, new RoutedEventArgs());
        Selecionar(CmbCor, _cfg.CorDeDestaque);
        Selecionar(CmbTamanho, _cfg.Tamanho);
        Selecionar(CmbFundo, _cfg.Fundo);
        Selecionar(CmbAnimacao, _cfg.Animacao);
        Selecionar(CmbDistancia, _cfg.DistanciaTopo.ToString());
        Selecionar(CmbMonitor, _cfg.Monitor.ToString());
        Selecionar(CmbMonitorBarra, _cfg.MonitorBarra.ToString());

        // Papel vivo
        Selecionar(CmbRelogio, _cfg.RelogioEstilo);
        Selecionar(CmbPosicaoRelogio, _cfg.RelogioPosicao);
        ChkDataNaTela.IsChecked = _cfg.RelogioData;
        TxtFraseNaTela.Text = _cfg.TextoNaTela;
        ChkPausarMaximizado.IsChecked = _cfg.PapelVivoPausar;
        Selecionar(CmbFps, _cfg.PapelVivoFps.ToString());

        // Otimização
        ChkOtimizarLixeira.IsChecked = _cfg.OtimizarLixeira;
        ChkOtimizarProfundo.IsChecked = _cfg.OtimizarProfundo;
        ChkModoLeve.IsChecked = _cfg.ModoLeve;
        ChkAnimarJanelas.IsChecked = _cfg.AnimarJanelas;
        ChkAltTab.IsChecked = _cfg.AltTabProprio;
        ChkNotificacoes.IsChecked = _cfg.MostrarNotificacoes;
        ChkDisco.IsChecked = _cfg.DiscoGirando;
        ChkTomaConta.IsChecked = _cfg.MusicaTomaConta;
        ChkPalavra.IsChecked = _cfg.LetraPorPalavra;
        ChkCodigos.IsChecked = _cfg.MostrarCodigos;
        ChkTravados.IsChecked = _cfg.AvisarTravados;
        ChkTeclas.IsChecked = _cfg.AvisarTeclas;
        ChkEspaco.IsChecked = _cfg.VerComEspaco;
        ChkDownloads.IsChecked = _cfg.MostrarDownloads;
        ChkSilencio.IsChecked = _cfg.SilencioAoCompartilhar;
        ChkFocoMusica.IsChecked = _cfg.FocoParaMusica;
        ChkTempoDeUso.IsChecked = _cfg.TempoDeUso;
        ChkAtualizarSozinho.IsChecked = _cfg.AtualizarSozinho;
        Selecionar(CmbDockTamanho, _cfg.DockTamanho.Length > 0 ? _cfg.DockTamanho : "Normal");
        Selecionar(CmbMedidorJogo, _cfg.MedidorJogo);
        Selecionar(CmbAltTabVisual, _cfg.AltTabVisual);
        Selecionar(CmbLetraDaMusica, _cfg.LetraDaMusica);
        Selecionar(CmbIniciarPosicao, _cfg.IniciarPosicao);
        BtnCoresDoEstilo.Visibility = _cfg.EstiloAtivo == "Padrao" ? Visibility.Collapsed : Visibility.Visible;
        ChkModoJogoAuto.IsChecked = _cfg.ModoJogoAuto;
        ChkIniciarProprio.IsChecked = _cfg.IniciarProprio;
        ChkBloqueioEstilo.IsChecked = _cfg.Aparencia.BloqueioSegueEstilo;
        ChkJanelasEstilo.IsChecked = _cfg.Aparencia.JanelasPorEstilo;
        Selecionar(CmbRastro, _cfg.RastroMouse);
        Selecionar(CmbDockPosicao, _cfg.DockPosicao);
    }

    private void LerDaTela()
    {
        var a = _cfg.Aparencia;

        a.Modo = RbClaro.IsChecked == true ? "Claro" : RbAuto.IsChecked == true ? "Automatico" : "Escuro";
        a.HoraClaro = HoraValida(TxtHoraClaro.Text, "07:00");
        a.HoraEscuro = HoraValida(TxtHoraEscuro.Text, "19:00");
        a.CorDestaque = _corAtual;
        a.CorAutomatica = ChkCorAutomatica.IsChecked == true;
        a.Transparencia = ChkTransparencia.IsChecked == true;
        a.CorNaBarra = ChkCorNaBarra.IsChecked == true;
        a.CorNasJanelas = ChkCorNasJanelas.IsChecked == true;

        a.BarraAlinhamento = Valor(CmbAlinhamento);
        a.Pesquisa = Valor(CmbPesquisa);
        a.VisaoDeTarefas = ChkVisaoTarefas.IsChecked == true;
        a.Widgets = ChkWidgets.IsChecked == true;
        a.OcultarBarra = ChkOcultarBarra.IsChecked == true;
        a.IniciarLayout = Valor(CmbIniciarLayout);
        a.IniciarRecentes = ChkIniciarRecentes.IsChecked == true;

        a.CursorTamanho = int.TryParse(Valor(CmbCursor), out int cursor) ? cursor : 32;
        a.Sons = Valor(CmbSons);

        a.IconeComputador = ChkIconeComputador.IsChecked == true;
        a.IconeLixeira = ChkIconeLixeira.IsChecked == true;
        a.IconeUsuario = ChkIconeUsuario.IsChecked == true;
        a.IconeRede = ChkIconeRede.IsChecked == true;
        a.MostrarExtensoes = ChkExtensoes.IsChecked == true;

        _cfg.Ativada = ChkAtivada.IsChecked == true;
        _cfg.MostrarMidia = ChkMidia.IsChecked == true;
        _cfg.MostrarVolume = ChkVolume.IsChecked == true;
        _cfg.SubstituirPopupVolume = ChkSubstituirVolume.IsChecked == true;
        _cfg.MostrarBateria = ChkBateria.IsChecked == true;
        _cfg.MostrarMicCamera = ChkMicCamera.IsChecked == true;
        _cfg.MostrarCapturas = ChkCapturas.IsChecked == true;
        _cfg.GuardarCopiados = ChkCopiados.IsChecked == true;
        _cfg.ExpandirAoPassarMouse = ChkExpandir.IsChecked == true;
        _cfg.EsconderEmTelaCheia = ChkTelaCheia.IsChecked == true;
        _cfg.RecolherSobJanelas = ChkRecolher.IsChecked == true;
        _cfg.EstiloIlha = Valor(CmbEstiloIlha);
        _cfg.UsarCorDoWindows = ChkCorDoWindows.IsChecked == true;
        _cfg.CorDeDestaque = Valor(CmbCor);
        _cfg.Tamanho = Valor(CmbTamanho);
        _cfg.Fundo = Valor(CmbFundo);
        _cfg.Animacao = Valor(CmbAnimacao);
        _cfg.DistanciaTopo = int.TryParse(Valor(CmbDistancia), out int distancia) ? distancia : 6;
        _cfg.Monitor = int.TryParse(Valor(CmbMonitor), out int monitor) ? monitor : 0;
        _cfg.MonitorBarra = int.TryParse(Valor(CmbMonitorBarra), out int daBarra) ? daBarra : -1;
        _cfg.RelogioEstilo = Valor(CmbRelogio);
        _cfg.RelogioPosicao = Valor(CmbPosicaoRelogio);
        _cfg.RelogioData = ChkDataNaTela.IsChecked == true;
        _cfg.TextoNaTela = TxtFraseNaTela.Text.Trim();
        _cfg.PapelVivoPausar = ChkPausarMaximizado.IsChecked == true;
        _cfg.PapelVivoFps = int.TryParse(Valor(CmbFps), out int fps) ? fps : 30;
        _cfg.OtimizarLixeira = ChkOtimizarLixeira.IsChecked == true;
        _cfg.OtimizarProfundo = ChkOtimizarProfundo.IsChecked == true;
        _cfg.ModoLeve = ChkModoLeve.IsChecked == true;
        _cfg.AnimarJanelas = ChkAnimarJanelas.IsChecked == true;
        _cfg.AltTabProprio = ChkAltTab.IsChecked == true;
        _cfg.MostrarNotificacoes = ChkNotificacoes.IsChecked == true;
        _cfg.DiscoGirando = ChkDisco.IsChecked == true;
        _cfg.MusicaTomaConta = ChkTomaConta.IsChecked == true;
        _cfg.LetraPorPalavra = ChkPalavra.IsChecked == true;
        _cfg.MostrarCodigos = ChkCodigos.IsChecked == true;
        _cfg.AvisarTravados = ChkTravados.IsChecked == true;
        _cfg.AvisarTeclas = ChkTeclas.IsChecked == true;
        _cfg.VerComEspaco = ChkEspaco.IsChecked == true;
        _cfg.MostrarDownloads = ChkDownloads.IsChecked == true;
        _cfg.SilencioAoCompartilhar = ChkSilencio.IsChecked == true;
        _cfg.FocoParaMusica = ChkFocoMusica.IsChecked == true;
        _cfg.TempoDeUso = ChkTempoDeUso.IsChecked == true;
        _cfg.AtualizarSozinho = ChkAtualizarSozinho.IsChecked == true;
        _cfg.DockTamanho = Valor(CmbDockTamanho) is { Length: > 0 } tamanho ? tamanho : "Normal";
        _cfg.MedidorJogo = Valor(CmbMedidorJogo) is { Length: > 0 } medidor ? medidor : "Nenhum";
        _cfg.AltTabVisual = Valor(CmbAltTabVisual) is { Length: > 0 } visual ? visual : "Janelas";
        _cfg.LetraDaMusica = Valor(CmbLetraDaMusica) is { Length: > 0 } letra ? letra : "Aberta";
        _cfg.IniciarPosicao = Valor(CmbIniciarPosicao) is { Length: > 0 } posicao ? posicao : "Automatico";
        _cfg.ModoJogoAuto = ChkModoJogoAuto.IsChecked == true;
        _cfg.IniciarProprio = ChkIniciarProprio.IsChecked == true;
        _cfg.Aparencia.BloqueioSegueEstilo = ChkBloqueioEstilo.IsChecked == true;
        _cfg.Aparencia.JanelasPorEstilo = ChkJanelasEstilo.IsChecked == true;
        _cfg.RastroMouse = Valor(CmbRastro) is { Length: > 0 } rastro ? rastro : "Nenhum";
        _cfg.CenaAtiva = ""; // as cenas animadas saíram; fica só o relógio
        _cfg.DockPosicao = Valor(CmbDockPosicao) is { Length: > 0 } lado ? lado : "Embaixo";

        // Mexeu no visual depois de escolher um tema? Então virou "Personalizado".
        var tema = TodosOsTemas().FirstOrDefault(t => t.Nome == a.Tema);
        if (tema != null && MudouDoTema(tema, a)) a.Tema = "Personalizado";

        // O mesmo para os pacotes de paleta
        if (Paletas.Obter(_cfg.PaletaAtiva) is { } paleta
            && (paleta.Modo != a.Modo || !paleta.Acento.Equals(a.CorDestaque, StringComparison.OrdinalIgnoreCase)))
        {
            _cfg.PaletaAtiva = "";
            if (a.Tema.StartsWith("Paleta: ", StringComparison.Ordinal)) a.Tema = "Personalizado";
        }
    }

    private static bool MudouDoTema(Tema t, AparenciaConfig a) =>
        t.Modo != a.Modo
        || !t.CorDestaque.Equals(a.CorDestaque, StringComparison.OrdinalIgnoreCase)
        || t.Transparencia != a.Transparencia
        || t.CorNaBarra != a.CorNaBarra
        || t.CorNasJanelas != a.CorNasJanelas
        || t.Sons != a.Sons;

    private static string HoraValida(string texto, string padrao) =>
        TimeSpan.TryParse(texto.Trim(), out var hora) && hora >= TimeSpan.Zero && hora < TimeSpan.FromDays(1)
            ? hora.ToString(@"hh\:mm")
            : padrao;

    // =====================================================================
    // Cores
    // =====================================================================

    private void MontarAmostras()
    {
        Amostras.Children.Clear();
        foreach (var hex in Paleta)
        {
            var amostra = new Border
            {
                Width = 34,
                Height = 34,
                CornerRadius = new CornerRadius(17),
                Margin = new Thickness(0, 0, 10, 10),
                Background = new SolidColorBrush(SistemaVisual.ParaCor(hex)),
                BorderThickness = new Thickness(3),
                BorderBrush = Brushes.Transparent,
                Cursor = Cursors.Hand,
                Tag = hex,
                ToolTip = hex,
            };
            amostra.MouseLeftButtonUp += (_, _) => { SelecionarCor(hex); Mudou(); };
            Amostras.Children.Add(amostra);
        }
    }

    private void SelecionarCor(string hex)
    {
        var cor = SistemaVisual.ParaCor(hex);
        _corAtual = SistemaVisual.ParaHex(cor);
        PreviaCor.Background = new SolidColorBrush(cor);
        TxtCorHex.Text = _corAtual;

        foreach (var filho in Amostras.Children)
        {
            if (filho is Border { Tag: string h } amostra)
                amostra.BorderBrush = h.Equals(_corAtual, StringComparison.OrdinalIgnoreCase) ? Cor("Texto") : Brushes.Transparent;
        }
    }

    /// <summary>Esquece as cores que a pessoa deixou neste estilo e põe as que vêm com ele.</summary>
    private async void CoresDoEstilo_Click(object sender, RoutedEventArgs e)
    {
        _cfg.CoresPorEstilo.Remove(_cfg.EstiloAtivo);
        await AtivarEstiloAsync(Estilos.Obter(_cfg.EstiloAtivo));
    }

    private void UsarCorHex_Click(object sender, RoutedEventArgs e)
    {
        string texto = TxtCorHex.Text.Trim();
        if (!texto.StartsWith('#')) texto = "#" + texto;
        try
        {
            var cor = (Color)ColorConverter.ConvertFromString(texto);
            SelecionarCor(SistemaVisual.ParaHex(cor));
            Mudou();
        }
        catch
        {
            Status("Cor inválida. Use o formato #RRGGBB, por exemplo #FF9F0A.");
        }
    }

    private void Modo_Checked(object sender, RoutedEventArgs e)
    {
        PainelHorarios.Visibility = RbAuto.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
    }

    // =====================================================================
    // Papel de parede
    // =====================================================================

    private static readonly SolidColorBrush Cinza = new(Color.FromRgb(0x33, 0x33, 0x33));

    private static ImageBrush? PincelDeImagem(string caminho)
    {
        if (string.IsNullOrWhiteSpace(caminho) || !File.Exists(caminho)) return null;
        try
        {
            var imagem = new BitmapImage();
            imagem.BeginInit();
            imagem.CacheOption = BitmapCacheOption.OnLoad; // não trava o arquivo
            imagem.DecodePixelWidth = 480;
            imagem.UriSource = new Uri(caminho);
            imagem.EndInit();
            imagem.Freeze();
            var pincel = new ImageBrush(imagem) { Stretch = Stretch.UniformToFill };
            pincel.Freeze();
            return pincel;
        }
        catch
        {
            return null;
        }
    }

    private static void MostrarPapel(Border previa, TextBlock texto, string caminho)
    {
        var pincel = PincelDeImagem(caminho);
        previa.Background = (Brush?)pincel ?? Cinza;
        texto.Text = pincel != null ? Path.GetFileName(caminho) : "Nenhuma imagem escolhida";
    }

    private void EscolherPapel_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: string modo }) return;

        var dialogo = new OpenFileDialog
        {
            Title = "Escolha o papel de parede",
            Filter = "Imagens|*.jpg;*.jpeg;*.png;*.bmp;*.webp|Todos os arquivos|*.*",
        };
        if (dialogo.ShowDialog(this) != true) return;

        try
        {
            // Guarda uma cópia, para continuar funcionando se o original for apagado.
            Directory.CreateDirectory(GeradorDePapel.Pasta);
            string destino = Path.Combine(GeradorDePapel.Pasta,
                $"escolhido-{modo}-{DateTime.Now:yyyyMMddHHmmss}{Path.GetExtension(dialogo.FileName)}");
            File.Copy(dialogo.FileName, destino, true);

            if (modo == "claro") _cfg.Aparencia.PapelClaro = destino;
            else _cfg.Aparencia.PapelEscuro = destino;
            _cfg.Aparencia.Tema = "Personalizado";

            MostrarPapel(PreviaPapelClaro, TxtPapelClaro, _cfg.Aparencia.PapelClaro);
            MostrarPapel(PreviaPapelEscuro, TxtPapelEscuro, _cfg.Aparencia.PapelEscuro);
            MontarTemas();
            Mudou();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui usar essa imagem: " + ex.Message);
        }
    }

    // =====================================================================
    // Temas
    // =====================================================================

    private IEnumerable<Tema> TodosOsTemas() => TemasProntos.Todos.Concat(_cfg.TemasPersonalizados);

    private void MontarTemas()
    {
        if (!_visitadas.Contains("Temas") && !_visitadas.Contains("MeusTemas")) return;
        ListaTemasProntos.Children.Clear();
        foreach (var tema in TemasProntos.Todos)
            ListaTemasProntos.Children.Add(CriarCartao(tema, pronto: true));

        ListaTemasSeus.Children.Clear();
        foreach (var tema in _cfg.TemasPersonalizados)
            ListaTemasSeus.Children.Add(CriarCartao(tema, pronto: false));

        TxtSemTemas.Visibility = _cfg.TemasPersonalizados.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private FrameworkElement CriarCartao(Tema tema, bool pronto)
    {
        bool claro = tema.Modo == "Claro";
        var acento = new SolidColorBrush(SistemaVisual.ParaCor(tema.CorDestaque));

        Brush previa = pronto
            ? GeradorDePapel.Pincel(claro ? tema.GradienteClaro : tema.GradienteEscuro)
            : (Brush?)PincelDeImagem(claro ? tema.PapelClaro : tema.PapelEscuro) ?? Cinza;

        // Miniatura: papel de parede, a ilha em cima e uma barra de tarefas embaixo
        var desenho = new Grid();
        desenho.Children.Add(new Border
        {
            Width = 46,
            Height = 12,
            CornerRadius = new CornerRadius(6),
            Background = claro ? Brushes.White : Brushes.Black,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(0, 8, 0, 0),
        });
        desenho.Children.Add(new Border
        {
            Height = 16,
            VerticalAlignment = VerticalAlignment.Bottom,
            Background = new SolidColorBrush(claro ? Color.FromArgb(0xD0, 0xF3, 0xF3, 0xF3) : Color.FromArgb(0xD0, 0x1E, 0x1E, 0x1E)),
            Child = new Elipse { Width = 7, Height = 7, Fill = acento },
        });
        var miniatura = new Border
        {
            Height = 128,
            CornerRadius = new CornerRadius(14, 14, 0, 0),
            Background = previa,
            Child = desenho,
            ClipToBounds = true,
        };

        var rodape = new DockPanel { Margin = new Thickness(12, 9, 12, 11) };
        var ponto = new Elipse { Width = 10, Height = 10, Fill = acento, Margin = new Thickness(0, 0, 8, 0), VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(ponto, Dock.Left);
        rodape.Children.Add(ponto);
        var modo = new TextBlock
        {
            Text = tema.Modo switch { "Claro" => "Claro", "Automatico" => "Automático", _ => "Escuro" },
            Foreground = Cor("Sutil"),
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(8, 0, 0, 0),
        };
        DockPanel.SetDock(modo, Dock.Right);
        rodape.Children.Add(modo);
        rodape.Children.Add(new TextBlock
        {
            Text = tema.Nome,
            FontWeight = FontWeights.SemiBold,
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
        });

        var conteudo = new StackPanel();
        conteudo.Children.Add(miniatura);
        conteudo.Children.Add(rodape);

        bool ativo = _cfg.Aparencia.Tema == tema.Nome;
        var cartao = new Border
        {
            Width = LarguraDoCartao,
            Margin = new Thickness(0, 0, 14, 14),
            CornerRadius = new CornerRadius(16),
            Background = Cor("FundoCartao"),
            BorderThickness = new Thickness(2),
            BorderBrush = ativo ? acento : Brushes.Transparent,
            Child = conteudo,
            Cursor = Cursors.Hand,
                    };
        cartao.MouseLeftButtonUp += async (_, _) => await AplicarTemaAsync(tema);

        if (!pronto)
        {
            var excluir = new MenuItem { Header = "Excluir tema" };
            excluir.Click += (_, _) => ExcluirTema(tema);
            var menu = new ContextMenu();
            menu.Items.Add(excluir);
            cartao.ContextMenu = menu;
        }
        return cartao;
    }

    private async Task AplicarTemaAsync(Tema tema)
    {
        Status($"Aplicando o tema {tema.Nome}...");
        try
        {
            LerDaTela(); // guarda o que já estava na tela (barra, ilha...) antes de trocar o visual
            TemasProntos.CopiarPara(tema, _cfg.Aparencia);
            _cfg.PaletaAtiva = "";
            if (_cfg.CenaAtiva.StartsWith(Paletas.PrefixoCena, StringComparison.Ordinal)) _cfg.CenaAtiva = "";
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui preparar o tema: " + ex.Message);
            return;
        }
        MostrarNaTela();
        MontarTemas();
        await SalvarEAplicarAsync(lerTela: false);
    }

    private void SalvarTema_Click(object sender, RoutedEventArgs e)
    {
        string nome = TxtNomeTema.Text.Trim();
        if (nome.Length == 0)
        {
            Status("Dê um nome para o tema.");
            return;
        }
        if (TemasProntos.Todos.Any(t => t.Nome.Equals(nome, StringComparison.OrdinalIgnoreCase)))
        {
            Status("Já existe um tema pronto com esse nome. Escolha outro.");
            return;
        }

        LerDaTela();
        _cfg.TemasPersonalizados.RemoveAll(t => t.Nome.Equals(nome, StringComparison.OrdinalIgnoreCase));
        _cfg.TemasPersonalizados.Add(TemasProntos.DoAtual(nome, _cfg.Aparencia));
        _cfg.Aparencia.Tema = nome;

        try
        {
            SalvarConfig();
            TxtNomeTema.Text = "";
            MontarTemas();
            Status($"Tema \"{nome}\" salvo.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui salvar: " + ex.Message);
        }
    }

    private void ExcluirTema(Tema tema)
    {
        _cfg.TemasPersonalizados.Remove(tema);
        if (_cfg.Aparencia.Tema == tema.Nome) _cfg.Aparencia.Tema = "Personalizado";
        try { SalvarConfig(); } catch (Exception ex) { Registro.Erro(ex); }
        MontarTemas();
        Status($"Tema \"{tema.Nome}\" excluído.");
    }

    // =====================================================================
    // Estilos
    // =====================================================================

    private void MontarEstilos()
    {
        if (_visitadas.Contains("Estilos"))
        {
            ListaEstilos.Children.Clear();
            foreach (var estilo in Estilos.Todos)
                ListaEstilos.Children.Add(CriarCartaoEstilo(estilo));
        }

        var ativo = Estilos.Obter(_cfg.EstiloAtivo);
        MontarInicio(ativo);
    }

    private FrameworkElement CriarCartaoEstilo(Estilo estilo)
    {
        bool ativo = _cfg.EstiloAtivo == estilo.Id;
        bool limpar = ativo && estilo.Id == "Padrao" && EstadoAnterior.TemRestos(_cfg); // sobrou algo de outro estilo

        var botao = new Button
        {
            Content = limpar ? "Restaurar" : ativo ? "Em uso" : "Ativar",
            Style = (Style)FindResource("Botao"),
            Margin = new Thickness(8, 0, 0, 0),
            Padding = new Thickness(13, 5, 13, 6),
            FontSize = 13,
            IsEnabled = !ativo || limpar,
        };
        botao.Click += async (_, _) => await AtivarEstiloAsync(estilo);

        var cabecalho = new DockPanel { Margin = new Thickness(14, 10, 10, 10) };
        DockPanel.SetDock(botao, Dock.Right);
        cabecalho.Children.Add(botao);
        // O que ele muda e como usar (atalhos, onde clicar...) ficam no "i"
        string dica = estilo.Id == "Padrao" ? "" : estilo.Dica;
        var nome = new StackPanel
        {
            Orientation = Orientation.Horizontal, Background = Brushes.Transparent, HorizontalAlignment = HorizontalAlignment.Left,
            ToolTip = string.IsNullOrWhiteSpace(dica) ? estilo.Descricao : estilo.Descricao + "\n\n" + dica,
        };
        ToolTipService.SetInitialShowDelay(nome, 250);
        ToolTipService.SetShowDuration(nome, 60000);
        nome.Children.Add(new TextBlock { Text = estilo.Nome, FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center });
        nome.Children.Add(new TextBlock { Text = "\uE946", FontFamily = (FontFamily)FindResource("Icones"), FontSize = 12, Foreground = Cor("Sutil"), Opacity = 0.75, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 1, 0, 0) });
        cabecalho.Children.Add(nome);

        return CartaoDeImagem(Miniatura(estilo, 128, new CornerRadius(14, 14, 0, 0)), cabecalho, ativo);
    }

    internal async Task AtivarEstiloAsync(Estilo estilo)
    {
        LerDaTela();
        DefinirBotoesDeEstilo(false);
        BtnAplicar.IsEnabled = false;
        try
        {
            var avisos = await EstilosService.AtivarAsync(estilo, _cfg, new Progress<string>(Status));
            SalvarConfig(); // a ilha percebe e se ajusta (ex.: painel de desempenho no Gamer)
            MostrarNaTela();
            if (estilo.Visual != null)
            {
                // Aplica as cores e o papel de parede do estilo no Windows
                var aparencia = _cfg.Aparencia;
                avisos.AddRange(await Task.Run(() => SistemaVisual.AplicarTudo(aparencia)));
                MontarTemas();
                MontarPaletas();
                MontarCenas();

                // Por dentro das janelas (botões, caixas, barras de rolagem) nas cores do estilo
                if (aparencia.JanelasPorEstilo)
                {
                    Status($"Gerando o tema de janelas do estilo {estilo.Nome}... (a primeira vez leva alguns segundos)");
                    try
                    {
                        var visual = estilo.Visual;
                        bool claro = SistemaVisual.ModoClaroAtivo;
                        string fundo = visual.JanelaFundo ?? (claro ? "#F3F3F3" : "#1E1E1E");
                        var paleta = new Paleta("estilo-" + estilo.Id, estilo.Nome, "", claro, fundo,
                                                claro ? "#FFFFFF" : "#2A2A2A", claro ? "#1C1C1E" : "#FFFFFF", visual.Acento, visual.Papel);
                        await Task.Run(() => EstilosVisuais.Aplicar(EstilosVisuais.Gerar(paleta)));
                    }
                    catch (Exception ex)
                    {
                        Registro.Erro(ex);
                        avisos.Add("O tema de dentro das janelas não foi aplicado: " + ex.Message);
                    }
                }
            }
            else
            {
                MontarTemas();
                MontarPaletas();
                MontarCenas();
            }
            Status(avisos.Count == 0
                ? $"Estilo {estilo.Nome} ativado!"
                : $"Estilo {estilo.Nome} ativado, com avisos: " + string.Join(" ", avisos));
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui ativar o estilo: " + ex.Message);
        }
        finally
        {
            _haMudancas = false; // o estilo já aplicou tudo
            MostrarAviso();
            AtualizarVisual();
            BtnAplicar.IsEnabled = true;
        }
    }

    private void DefinirBotoesDeEstilo(bool habilitar)
    {
        foreach (var filho in ListaEstilos.Children)
        {
            if (filho is Border { Child: StackPanel conteudo }
                && conteudo.Children.Count > 1
                && conteudo.Children[1] is StackPanel corpo
                && corpo.Children[0] is DockPanel cabecalho
                && cabecalho.Children[0] is Button botao)
            {
                botao.IsEnabled = habilitar;
            }
        }
    }

    // =====================================================================
    // Pacotes de paleta
    // =====================================================================

    private void MontarPaletas()
    {
        if (!_visitadas.Contains("Temas")) return;
        ListaPaletas.Children.Clear();
        foreach (var paleta in Paletas.Todas)
            ListaPaletas.Children.Add(CriarCartaoPaleta(paleta));
    }

    private FrameworkElement CriarCartaoPaleta(Paleta paleta)
    {
        bool ativa = _cfg.PaletaAtiva == paleta.Id;
        var acento = new SolidColorBrush(SistemaVisual.ParaCor(paleta.Acento));
        var fundo = SistemaVisual.ParaCor(paleta.Fundo);

        ImageSource? quadro = null;
        try { quadro = Cenas.Quadro(paleta.Cena, 424, 224, 4.0, DateTime.Now); }
        catch (Exception ex) { Registro.Erro(ex); }

        // Miniatura: o papel de parede, a ilha e um dock com as cores da paleta
        var desenho = new Grid();
        desenho.Children.Add(new Border
        {
            Width = 46,
            Height = 12,
            CornerRadius = new CornerRadius(6),
            Background = new SolidColorBrush(fundo),
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Top,
            Margin = new Thickness(0, 8, 0, 0),
        });
        var pontos = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        foreach (var hex in paleta.Cores.Take(5))
            pontos.Children.Add(new Border
            {
                Width = 9,
                Height = 9,
                CornerRadius = new CornerRadius(3),
                Margin = new Thickness(2, 0, 2, 0),
                Background = new SolidColorBrush(SistemaVisual.ParaCor(hex)),
            });
        desenho.Children.Add(new Border
        {
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Bottom,
            Margin = new Thickness(0, 0, 0, 6),
            Padding = new Thickness(6, 4, 6, 4),
            CornerRadius = new CornerRadius(7),
            Background = new SolidColorBrush(Color.FromArgb(0xD9, fundo.R, fundo.G, fundo.B)),
            Child = pontos,
        });
        var miniatura = new Border
        {
            Height = 128,
            CornerRadius = new CornerRadius(14, 14, 0, 0),
            Background = quadro != null ? (Brush)new ImageBrush(quadro) { Stretch = Stretch.UniformToFill } : new SolidColorBrush(fundo),
            Child = desenho,
            ClipToBounds = true,
        };

        var rodape = new DockPanel { Margin = new Thickness(12, 9, 12, 11) };
        var ponto = new Elipse { Width = 10, Height = 10, Fill = acento, Margin = new Thickness(0, 0, 8, 0), VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(ponto, Dock.Left);
        rodape.Children.Add(ponto);
        var modo = new TextBlock
        {
            Text = paleta.Claro ? "Claro" : "Escuro",
            Foreground = Cor("Sutil"),
            FontSize = 12,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(8, 0, 0, 0),
        };
        DockPanel.SetDock(modo, Dock.Right);
        rodape.Children.Add(modo);
        rodape.Children.Add(new TextBlock
        {
            Text = paleta.Nome,
            FontWeight = FontWeights.SemiBold,
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
        });

        var conteudo = new StackPanel();
        conteudo.Children.Add(miniatura);
        conteudo.Children.Add(rodape);

        var cartao = new Border
        {
            Width = LarguraDoCartao,
            Margin = new Thickness(0, 0, 14, 14),
            CornerRadius = new CornerRadius(16),
            Background = Cor("FundoCartao"),
            BorderThickness = new Thickness(2),
            BorderBrush = ativa ? acento : Brushes.Transparent,
            Child = conteudo,
            Cursor = Cursors.Hand,
            ToolTip = paleta.Descricao,
        };
        cartao.MouseLeftButtonUp += async (_, _) => await AplicarPaletaAsync(paleta);
        return cartao;
    }

    /// <summary>Muda tudo para a paleta: modo, cor, papel de parede (vivo ou não), ilha, dock e barra.</summary>
    private async Task AplicarPaletaAsync(Paleta paleta)
    {
        LerDaTela();
        Status($"Aplicando a paleta {paleta.Nome}...");
        try
        {
            var a = _cfg.Aparencia;
            a.Modo = paleta.Modo;
            a.CorDestaque = paleta.Acento;
            a.CorAutomatica = false;

            // Um quadro da cena vira o papel de parede normal (tela de bloqueio e quando a cena pausa)
            string papel = Cenas.SalvarComoPapel(paleta.Cena, DateTime.Now, "fixo");
            a.PapelClaro = papel;
            a.PapelEscuro = papel;
            a.Tema = "Paleta: " + paleta.Nome;

            _cfg.PaletaAtiva = paleta.Id;
            _cfg.CenaAtiva = ChkPaletaViva.IsChecked == true ? paleta.Cena.Id : "";
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui preparar a paleta: " + ex.Message);
            return;
        }

        MostrarNaTela();
        MontarTemas();
        MontarPaletas();
        MontarCenas();
        await SalvarEAplicarAsync(lerTela: false);

        if (ChkEstiloJanelas.IsChecked == true)
            await AplicarEstiloJanelasAsync(paleta);
    }

    /// <summary>Gera (na primeira vez) e aplica o estilo visual completo da paleta.</summary>
    private async Task AplicarEstiloJanelasAsync(Paleta paleta)
    {
        Status($"Gerando o estilo das janelas {paleta.Nome}... (a primeira vez leva alguns segundos)");
        try
        {
            await Task.Run(() =>
            {
                string estilo = EstilosVisuais.Gerar(paleta);
                EstilosVisuais.Aplicar(estilo);
            });
            Status($"Pronto! Paleta {paleta.Nome} aplicada, com o estilo das janelas. Abra o Painel de Controle para ver.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status(ex.Message);
        }
    }

    private async void RestaurarEstiloJanelas_Click(object sender, RoutedEventArgs e)
    {
        Status("Voltando as janelas para o estilo do Windows...");
        try
        {
            await Task.Run(EstilosVisuais.Restaurar);
            Status("Pronto! Janelas no estilo padrão do Windows.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status(ex.Message);
        }
    }

    // =====================================================================
    // Cor automática
    // =====================================================================

    private void CorAutomatica_Mudou(object sender, RoutedEventArgs e)
    {
        Amostras.IsEnabled = ChkCorAutomatica.IsChecked != true;
        Amostras.Opacity = Amostras.IsEnabled ? 1 : 0.4;
    }

    private async void CorDoPapel_Click(object sender, RoutedEventArgs e)
    {
        LerDaTela();
        Status("Olhando as cores do papel de parede...");
        var aparencia = _cfg.Aparencia;
        bool claro = aparencia.ClaroAgora(DateTime.Now);
        var cor = await Task.Run(() => ExtratorDeCor.DoPapel(aparencia, claro));
        if (cor is { } achada)
        {
            SelecionarCor(SistemaVisual.ParaHex(achada));
            Mudou();
        }
        else
        {
            Status("O papel de parede tem pouca cor (é quase só preto, branco ou cinza). A cor continua a mesma.");
        }
    }

    // =====================================================================
    // Jogos: instalar o essencial
    // =====================================================================

    private static readonly (string Nome, string Id, string Descricao)[] Essenciais =
    {
        ("Steam", "Valve.Steam", "A maior loja e biblioteca de jogos."),
        ("Epic Games", "EpicGames.EpicGamesLauncher", "Fortnite, jogos grátis da semana e mais."),
        ("GOG Galaxy", "GOG.Galaxy", "Jogos sem DRM e biblioteca unificada."),
        ("Discord", "Discord.Discord", "Voz e chat com os amigos."),
        ("OBS Studio", "OBSProject.OBSStudio", "Gravar e transmitir as partidas."),
        ("Visual C++ (x64)", "Microsoft.VCRedist.2015+.x64", "Componente que muitos jogos pedem para abrir."),
        ("DirectX", "Microsoft.DirectX", "Bibliotecas gráficas usadas por jogos mais antigos."),
    };

    private void MontarEssenciais()
    {
        ListaEssenciais.Children.Clear();
        foreach (var (nome, id, descricao) in Essenciais)
        {
            var botao = new Button
            {
                Content = "Instalar",
                Style = (Style)FindResource("Botao"),
                Padding = new Thickness(12, 5, 12, 5),
            };
            botao.Click += (_, _) =>
            {
                try
                {
                    // Abre uma janela do terminal mostrando o andamento do winget
                    Process.Start(new ProcessStartInfo("cmd.exe",
                        $"/c title Instalando {nome} & winget install --id {id} -e --accept-package-agreements --accept-source-agreements & echo. & pause")
                    { UseShellExecute = true });
                    Status($"Instalando {nome}... acompanhe na janela que abriu.");
                }
                catch (Exception ex)
                {
                    Registro.Erro(ex);
                    Status("Não consegui abrir o instalador: " + ex.Message);
                }
            };

            var corpo = new DockPanel { Margin = new Thickness(16, 12, 12, 12) };
            DockPanel.SetDock(botao, Dock.Right);
            corpo.Children.Add(botao);
            corpo.Children.Add(new TextBlock { Text = nome, FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center });
            ListaEssenciais.Children.Add(new Border
            {
                Width = LarguraDoCartao,
                ToolTip = descricao,
                Margin = new Thickness(0, 0, 14, 12),
                CornerRadius = new CornerRadius(14),
                Background = Cor("FundoCartao"),
                Child = corpo,
            });
        }
    }

    // =====================================================================
    // Papel de parede vivo
    // =====================================================================

    private void MontarCenas()
    {
        if (ListaCenas.Visibility != Visibility.Visible) return; // as cenas animadas saíram da Central
        ListaCenas.Children.Clear();
        foreach (var info in Cenas.Todas)
            ListaCenas.Children.Add(CriarCartaoCena(info));
    }

    private FrameworkElement CriarCartaoCena(InfoCena info)
    {
        bool ativa = _cfg.CenaAtiva == info.Id;
        var acento = new SolidColorBrush(SistemaVisual.ParaCor(info.Acento));

        ImageSource? miniatura = null;
        try { miniatura = Cenas.Quadro(info, 424, 238, 4.0, DateTime.Now); }
        catch (Exception ex) { Registro.Erro(ex); }

        var imagem = new Border
        {
            Height = 119,
            CornerRadius = new CornerRadius(14, 14, 0, 0),
            Background = miniatura != null ? (Brush)new ImageBrush(miniatura) { Stretch = Stretch.UniformToFill } : Cinza,
        };

        var botao = new Button
        {
            Content = ativa ? "Ativa" : "Usar",
            Style = (Style)FindResource("Botao"),
            Margin = new Thickness(0),
            Padding = new Thickness(14, 5, 14, 5),
            IsEnabled = !ativa,
        };
        if (ativa) botao.Background = acento;
        botao.Click += async (_, _) => await UsarCenaAsync(info);

        var cabecalho = new DockPanel();
        DockPanel.SetDock(botao, Dock.Right);
        cabecalho.Children.Add(botao);
        cabecalho.Children.Add(new TextBlock { Text = info.Nome, FontSize = 15, FontWeight = FontWeights.SemiBold, VerticalAlignment = VerticalAlignment.Center });

        var corpo = new StackPanel { Margin = new Thickness(14, 12, 14, 14) };
        corpo.Children.Add(cabecalho);
        corpo.Children.Add(new TextBlock
        {
            Text = info.Descricao,
            FontSize = 12,
            Foreground = Cor("Sutil"),
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 8, 0, 0),
        });

        var conteudo = new StackPanel();
        conteudo.Children.Add(imagem);
        conteudo.Children.Add(corpo);
        return new Border
        {
            Width = LarguraDoCartao,
            Margin = new Thickness(0, 0, 14, 14),
            CornerRadius = new CornerRadius(16),
            Background = Cor("FundoCartao"),
            BorderThickness = new Thickness(2),
            BorderBrush = ativa ? acento : Brushes.Transparent,
            Child = conteudo,
        };
    }

    /// <summary>Liga a cena e muda o tema do Windows inteiro para combinar com ela.</summary>
    private async Task UsarCenaAsync(InfoCena info)
    {
        LerDaTela();
        Status($"Preparando a cena {info.Nome}...");
        try
        {
            var a = _cfg.Aparencia;
            a.CorDestaque = info.Acento;
            a.Modo = info.Modo;
            if (info.Modo == "Automatico")
            {
                a.HoraClaro = "06:30";
                a.HoraEscuro = "18:30";
            }

            // Um quadro da cena vira o papel de parede normal (tela de bloqueio e quando a cena pausa)
            var hoje = DateTime.Today;
            a.PapelClaro = Cenas.SalvarComoPapel(info, hoje.AddHours(12), "claro");
            a.PapelEscuro = info.Modo == "Automatico"
                ? Cenas.SalvarComoPapel(info, hoje.AddHours(22), "escuro")
                : a.PapelClaro;
            a.Tema = "Cena: " + info.Nome;
            a.CorAutomatica = false;
            _cfg.CenaAtiva = info.Id;
            _cfg.PaletaAtiva = "";
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui preparar a cena: " + ex.Message);
            return;
        }

        MostrarNaTela();
        MontarCenas();
        MontarTemas();
        await SalvarEAplicarAsync(lerTela: false);
    }

    private void DesligarPapelVivo_Click(object sender, RoutedEventArgs e)
    {
        LerDaTela();
        _cfg.CenaAtiva = "";
        try { SalvarConfig(); } catch (Exception ex) { Registro.Erro(ex); }
        MontarCenas();
        Status("Papel vivo desligado. O papel de parede normal continua.");
    }

    // =====================================================================
    // Otimização e mixer
    // =====================================================================

    private void Otimizar_Click(object sender, RoutedEventArgs e)
    {
        LerDaTela();
        try { SalvarConfig(); } catch (Exception ex) { Registro.Erro(ex); }
        try
        {
            if (Environment.ProcessPath is { } exe)
                Process.Start(new ProcessStartInfo(exe, "--otimizar") { UseShellExecute = true, Verb = "runas" });
        }
        catch (System.ComponentModel.Win32Exception)
        {
            Status("A otimização precisa da permissão de administrador.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui abrir o otimizador: " + ex.Message);
        }
    }

    private void AbrirMixer_Click(object sender, RoutedEventArgs e) => new MixerWindow().Show();

    // =====================================================================
    // Ilha
    // =====================================================================

    private void ChkVolume_Mudou(object sender, RoutedEventArgs e)
        => ChkSubstituirVolume.IsEnabled = ChkVolume.IsChecked == true;

    private void ChkCorDoWindows_Mudou(object sender, RoutedEventArgs e)
    {
        CmbCor.IsEnabled = ChkCorDoWindows.IsChecked != true;
        LinhaCorPropria.Visibility = CmbCor.IsEnabled ? Visibility.Visible : Visibility.Collapsed; // só aparece quando serve
    }

    // =====================================================================
    // Aplicar
    // =====================================================================

    private async void Aplicar_Click(object sender, RoutedEventArgs e)
    {
        bool visual = _haMudancas;
        if (_haMudancasDeRecursos) await AplicarRecursosAsync();
        if (visual) await SalvarEAplicarAsync();
    }

    private async Task SalvarEAplicarAsync(bool lerTela = true)
    {
        if (lerTela) LerDaTela();
        BtnAplicar.IsEnabled = false;
        Status("Aplicando...");
        try
        {
            SalvarConfig(); // a ilha percebe e se atualiza sozinha
            var aparencia = _cfg.Aparencia;
            var avisos = await Task.Run(() => SistemaVisual.AplicarTudo(aparencia));
            if (aparencia.CorAutomatica)
            {
                // A cor veio do papel de parede: mostra e guarda
                SelecionarCor(aparencia.CorDestaque);
                SalvarConfig();
            }
            _haMudancas = false;
            Status(avisos.Count == 0 ? "Pronto, aplicado!" : "Aplicado, com avisos: " + string.Join(" ", avisos));
            AtualizarVisual();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Erro ao aplicar: " + ex.Message);
        }
        finally
        {
            BtnAplicar.IsEnabled = true;
        }
    }

    private async void ReiniciarExplorer_Click(object sender, RoutedEventArgs e)
    {
        await SalvarEAplicarAsync();
        Status("Reiniciando o Explorer...");
        await Task.Run(SistemaVisual.ReiniciarExplorer);
        Status("Pronto! Explorer reiniciado.");
    }

}
