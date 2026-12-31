using System.Diagnostics;
using System.Globalization;
using System.Media;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Servicos;
using Ilha.Shell;
using Microsoft.Win32;
using Retangulo = System.Windows.Shapes.Rectangle;

namespace Ilha;

public partial class IslandWindow : Window
{
    private enum Modo { Compacto, Expandido, Aviso }

    // Tamanhos de cada estado (antes do ajuste de "Tamanho" da Personalização)
    private const double CompactoLargura = 120, CompactoComPontoLargura = 140, CompactoComMidiaLargura = 210;
    private const double CompactoAltura = 34;
    private const double ExpMidiaLargura = 380, ExpMidiaAltura = 150;
    private const double ExpTimerLargura = 340, ExpTimerAltura = 100;
    private const double ExpRelogioLargura = 300, ExpRelogioAltura = 96;
    private const double ExpDesempenhoLargura = 380, ExpDesempenhoAltura = 96;
    private const double AvisoLargura = 320, AvisoAltura = 44;

    private readonly MediaService _midia = new();
    private readonly VolumeService _volume = new();
    private readonly BatteryService _bateria = new();
    private readonly TeclasDeVolume _teclas;
    private readonly DesempenhoService _desempenho = new();
    private MixerWindow? _mixer;
    private IlhaNativa? _nativa; // a ilha em Rust; quando existe, esta janela só cuida das outras peças
    private DockWindow? _dock;
    private string _dockLado = "Embaixo";
    private BarraSuperiorWindow? _barraSuperior;
    private RelogioNaTela? _relogioTela;
    private RastroDoMouse? _rastro;
    private string _rastroChave = "";
    private bool _planoDeJogo;
    private Mosaico? _mosaico;
    private Molduras? _molduras;
    private IconeDaBandeja? _bandeja;
    private string _moldurasChave = "";
    private BarraClassicaWindow? _barraClassica;
    private BarraSeteWindow? _barraSete;
    private string _barraSeteVariante = "";
    private IniciarWindow? _iniciar;
    private TeclaWindows? _teclaWin;
    private string _visualIniciar = "";
    private DateTime _iniciarFechouEm;

    /// <summary>Abre o menu Iniciar próprio; se já estiver aberto, fecha.</summary>
    private void AlternarIniciar()
    {
        if (_visualIniciar == "Oito") { AbrirLancador(false, blocos: true); return; } // Windows 8: a tela Iniciar de blocos
        if (_iniciar != null) { _iniciar.Fechar(); return; }
        if (_visualIniciar == "" || (DateTime.UtcNow - _iniciarFechouEm).TotalMilliseconds < 250) return; // clique que acabou de fechar
        try
        {
            var menu = new IniciarWindow(IniciarWindow.VisualPara(_visualIniciar, _claroAtual, _acentoAtual, _paletaAtual), _cfg);
            menu.Closed += (_, _) =>
            {
                _iniciar = null;
                _iniciarFechouEm = DateTime.UtcNow;
            };
            _iniciar = menu;
            menu.Show();
        }
        catch (Exception ex)
        {
            _iniciar = null;
            Registro.Erro(ex);
        }
    }
    private PainelLateralWindow? _painel;
    private LancadorWindow? _lancador;
    private AtalhoGlobal? _atalhoLancador;
    private string _modoLancador = "";

    private void AbrirLancador(bool cartoes, bool blocos = false)
    {
        if (_lancador != null) { _lancador.Close(); return; } // apertou de novo: fecha
        _lancador = new LancadorWindow(cartoes, _acentoAtual, blocos);
        _lancador.Closed += (_, _) => _lancador = null;
        _lancador.Show();
    }
    private string _papelVivoChave = "";
    private bool _iconesConferidos;
    private bool _claroAtual;
    private Color _acentoAtual = Color.FromRgb(0x0A, 0x84, 0xFF);
    private Paleta? _paletaAtual;

    private readonly DispatcherTimer _timerEntrada = new() { Interval = TimeSpan.FromMilliseconds(180) };
    private readonly DispatcherTimer _timerSaida = new() { Interval = TimeSpan.FromMilliseconds(350) };
    private readonly DispatcherTimer _timerAviso = new();
    private readonly DispatcherTimer _timerRelogio = new() { Interval = TimeSpan.FromSeconds(10) };
    private readonly DispatcherTimer _timerContagem = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly DispatcherTimer _timerPrivacidade = new() { Interval = TimeSpan.FromMilliseconds(1500) };
    private readonly DispatcherTimer _timerTelaCheia = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly DispatcherTimer _timerModo = new() { Interval = TimeSpan.FromSeconds(30) };
    private readonly DispatcherTimer _timerDesempenho = new() { Interval = TimeSpan.FromSeconds(1) };

    private readonly Retangulo[] _barras;
    private readonly CultureInfo _ptBr = new("pt-BR");

    private IntPtr _hwnd;
    private FileSystemWatcher? _observador;
    private Config _cfg = Config.Carregar();
    private MediaInfo? _info;
    private Modo _modo = Modo.Compacto;
    private bool _mouseDentro;
    private bool _equalizadorLigado;
    private bool _micEmUso, _cameraEmUso, _telaCheia, _coberta, _espiando;
    private DateTime? _fimTimer;
    private string _estadoAtual = "";

    // Estilo da animação (vem da Personalização)
    private TimeSpan _duracao = TimeSpan.FromMilliseconds(420);
    private IEasingFunction _suavizacao = new BackEase { Amplitude = 0.3, EasingMode = EasingMode.EaseOut };

    public IslandWindow()
    {
        InitializeComponent();
        Atalhos.PreencherJogos(MenuJogos); // liga/desliga direto no menu
        _barras = new[] { Barra1, Barra2, Barra3, Barra4 };
        _teclas = new TeclasDeVolume(vk => Dispatcher.InvokeAsync(() => AoTeclaVolume(vk)));

        // Pequeno atraso para não abrir sem querer quando o mouse passa pelo topo da tela.
        _timerEntrada.Tick += (_, _) =>
        {
            _timerEntrada.Stop();
            _mouseDentro = true;
            if (_modo == Modo.Aviso)
            {
                _timerAviso.Stop();
                _modo = Modo.Compacto;
            }
            Atualizar();
        };
        _timerSaida.Tick += (_, _) =>
        {
            _timerSaida.Stop();
            _mouseDentro = false;
            Atualizar();
        };
        _timerAviso.Tick += (_, _) =>
        {
            _timerAviso.Stop();
            _modo = Modo.Compacto;
            Atualizar();
        };
        _timerRelogio.Tick += (_, _) => AtualizarRelogio();
        _timerContagem.Tick += (_, _) => AoContarTimer();
        _timerPrivacidade.Tick += (_, _) => VerificarPrivacidade();
        _timerTelaCheia.Tick += (_, _) => VerificarTelaCheia();
        _timerModo.Tick += (_, _) => VerificarModoAutomatico();
        _timerDescanso.Tick += (_, _) => VerificarDescanso();
        _timerDesempenho.Tick += (_, _) => AtualizarDesempenho();

        SourceInitialized += (_, _) => EsconderDoAltTab();
        Loaded += async (_, _) => await IniciarAsync();
        Closed += (_, _) => Encerrar();
        SystemEvents.DisplaySettingsChanged += AoMudarTela;
        SystemEvents.UserPreferenceChanged += AoMudarPreferencia; // tema/cor do Windows mudou
    }

    // ------------------------------------------------------------------
    // Início e configuração
    // ------------------------------------------------------------------

    private async Task IniciarAsync()
    {
        AplicarVisual();
        Posicionar();
        if (IlhaNativa.Existe)
        {
            _nativa = new IlhaNativa(_hwnd,
                fechada: () => Dispatcher.InvokeAsync(Close),
                desistiu: () => Dispatcher.InvokeAsync(async () =>
                {
                    if (_nativa == null) return;
                    _nativa = null;
                    Registro.Info("A ilha nativa não ficou aberta; a ilha, a barra e o dock antigos assumiram.");
                    BarraDoWindows.Mostrar(); // ela pode ter caído com a barra de tarefas escondida
                    GerenciarPecas(); // voltam a barra de cima e o dock antigos, se o estilo tiver
                    _estadoAtual = "";
                    await IniciarIlhaAntigaAsync();
                    Atualizar();
                }));
            HwndSource.FromHwnd(_hwnd)?.AddHook(AoReceberComando);
        }
        Atualizar();
        ObservarConfig();
        if (!IlhaNativa.Aberta) BarraDoWindows.Mostrar(); // se da última vez tudo foi encerrado à força, ela ficou escondida; o dock a esconde de novo
        GerenciarPecas();
        _timerTelaCheia.Start();
        VerificarModoAutomatico();
        _timerModo.Start();

        // Depois do login, garante que só os apps do estilo ativo estejam rodando
        var cfgInicial = _cfg;
        _ = Task.Run(async () =>
        {
            await Task.Delay(TimeSpan.FromSeconds(8));
            await EstilosService.GarantirAsync(cfgInicial);
            await Dispatcher.InvokeAsync(() => _timerDescanso.Start());
        });

        if (_nativa != null) _nativa.Abrir();
        else await IniciarIlhaAntigaAsync();
    }

    private readonly DispatcherTimer _timerDescanso = new() { Interval = TimeSpan.FromSeconds(4) };
    private int _semServico;

    /// <summary>
    /// Sem nenhuma peça daqui ligada, e sem nenhum painel aberto, este programa não tem por que ocupar memória:
    /// deixa a ilha nativa sozinha e sai. Ela o chama de volta quando precisar.
    /// </summary>
    private void VerificarDescanso()
    {
        bool painelAberto = Application.Current.Windows.OfType<Window>().Any(w => w != this && w.IsVisible);
        if (_nativa == null || painelAberto || Principal.Precisa(_cfg)) { _semServico = 0; return; }
        if (_cfg.PrecisaDoPrincipal)
        {
            // Primeira vez, ou gravado por uma versão antiga: deixa anotado para o próximo login
            try
            {
                var cfg = Config.Carregar();
                cfg.Salvar();
                _cfg = cfg;
            }
            catch (Exception ex) { Registro.Erro(ex); }
        }
        if (++_semServico < 3) return;
        _semServico = 0;
        if (!_nativa.Despedir()) return;
        Registro.Info("Ilha.exe saiu da memória: nada do estilo atual precisa dele.");
        Close();
        Application.Current.Shutdown();
    }

    private static readonly uint ComandoDaNativa = RegisterWindowMessage("Ilha.Comando");

    [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, EntryPoint = "RegisterWindowMessageW")]
    private static extern uint RegisterWindowMessage(string nome);

    /// <summary>Botões e menus da ilha e da barra nativas. Os números são os de Comando, em IlhaRust\ilha\src\util.rs.</summary>
    private IntPtr AoReceberComando(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if ((uint)msg != ComandoDaNativa || ComandoDaNativa == 0) return IntPtr.Zero;
        handled = true;
        int comando = wParam.ToInt32();
        Dispatcher.InvokeAsync(() =>
        {
            switch (comando)
            {
                case 1: AbrirMixer(); break;
                case 2: AbrirOtimizador(); break;
                case 3: Atalhos.PainelDeJogos(); break;
                case 4: AbrirCentral(); break;
                case 5: AbrirCentral("ilha"); break;
                case 6: AbrirIniciarDoDock(); break;
                case 7: AbrirCentral("widgets"); break;
                case 8: Task.Run(SistemaVisual.AplicarModoEscolhido); break;
                case 9: Teclado.AbrirIniciar(); break;
                case 10: Widgets.CatalogoDeWidgets.AbrirBalao("tarefas"); break;
                case 11: Widgets.CatalogoDeWidgets.AbrirBalao("notas"); break;
                case 12: Widgets.CatalogoDeWidgets.AbrirBalao("calendario"); break;
                case 13: Widgets.CatalogoDeWidgets.AbrirBalao("tempo"); break;
                case 14: Widgets.CatalogoDeWidgets.AbrirBalao("downloads"); break;
                case 15: Widgets.CatalogoDeWidgets.AbrirBalao("capturas"); break;
                case 16: Widgets.CatalogoDeWidgets.AbrirBalao("clima"); break;
            }
        });
        return IntPtr.Zero;
    }

    /// <summary>O botão Iniciar do dock: o lançador nos estilos que têm um, senão o menu Iniciar.</summary>
    private void AbrirIniciarDoDock()
    {
        var componentes = Estilos.Obter(_cfg.EstiloAtivo).Componentes;
        if (componentes.Contains("Cartoes")) AbrirLancador(true);
        else if (componentes.Contains("Lancador")) AbrirLancador(false);
        else Teclado.AbrirIniciar();
    }

    /// <summary>Música, volume, bateria e privacidade desta janela (só sem a ilha nativa).</summary>
    private async Task IniciarIlhaAntigaAsync()
    {
        try
        {
            _volume.Mudou += (v, mudo) => Dispatcher.InvokeAsync(() => MostrarVolume(v, mudo));
            _volume.Iniciar();
        }
        catch (Exception ex) { Registro.Erro(ex); }
        AtualizarTeclasDeVolume();

        try
        {
            _bateria.CarregadorMudou += (pct, conectado) => Dispatcher.InvokeAsync(() => MostrarCarregador(pct, conectado));
            _bateria.Iniciar();
        }
        catch (Exception ex) { Registro.Erro(ex); }

        VerificarPrivacidade();
        _timerPrivacidade.Start();

        try
        {
            _midia.Mudou += info => Dispatcher.InvokeAsync(() => AoMudarMidia(info));
            await _midia.IniciarAsync();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void EsconderDoAltTab()
    {
        _hwnd = new WindowInteropHelper(this).Handle;
        long estilo = NativeMethods.GetWindowLongPtr(_hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
        estilo |= NativeMethods.WS_EX_TOOLWINDOW | NativeMethods.WS_EX_NOACTIVATE;
        NativeMethods.SetWindowLongPtr(_hwnd, NativeMethods.GWL_EXSTYLE, new IntPtr(estilo));
    }

    private void ObservarConfig()
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            _observador = new FileSystemWatcher(Config.Pasta, "config.json")
            {
                NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.FileName | NotifyFilters.Size,
                EnableRaisingEvents = true
            };
            FileSystemEventHandler recarregar = (_, _) => Dispatcher.InvokeAsync(async () =>
            {
                await Task.Delay(200); // espera a gravação terminar
                _cfg = Config.Carregar();
                _estadoAtual = "";
                AplicarVisual();
                Posicionar();
                GerenciarPecas();
                _dock?.RecarregarFixados();
                _dock?.Reposicionar();
                _barraSuperior?.Reposicionar();
                _barraClassica?.Reposicionar();
                _barraSete?.Reposicionar();
                _barraSete?.Recarregar();
                _painel?.Reposicionar();
                AtualizarTeclasDeVolume();
                VerificarPrivacidade();
                VerificarTelaCheia();
                VerificarModoAutomatico();
                Atualizar();
            });
            _observador.Changed += recarregar;
            _observador.Created += recarregar;
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void AtualizarTeclasDeVolume()
    {
        // Só segura as teclas se a ilha for mostrar o volume no lugar do Windows.
        bool assumir = _nativa == null && _cfg.Ativada && _cfg.MostrarVolume && _cfg.SubstituirPopupVolume && _volume.Disponivel;
        if (assumir) _teclas.Ativar();
        else _teclas.Desativar();
    }

    private static SolidColorBrush Pincel(byte a, byte r, byte g, byte b)
    {
        var pincel = new SolidColorBrush(Color.FromArgb(a, r, g, b));
        pincel.Freeze();
        return pincel;
    }

    /// <summary>Altura da barra superior (estilo Mac): a ilha fica logo abaixo dela.</summary>
    private const double AlturaDaBarraSuperior = 30;

    private void AtualizarDistanciaDoTopo()
    {
        double topo = Math.Clamp(_cfg.DistanciaTopo, 0, 40);
        if (_barraSuperior != null) topo += AlturaDaBarraSuperior + 4;
        Pilula.Margin = new Thickness(0, topo, 0, 0);
    }

    private void AplicarVisual()
    {
        // Claro ou escuro: segue o Windows, a não ser que a Personalização diga outra coisa.
        bool claro = _cfg.EstiloIlha switch
        {
            "Claro" => true,
            "Escuro" => false,
            _ => SistemaVisual.ModoClaroAtivo
        };

        // Pacote de paleta aplicado: a ilha, o dock e a barra usam as cores dele
        var paleta = _cfg.EstiloIlha == "Sistema" ? Paletas.Obter(_cfg.PaletaAtiva) : null;
        if (paleta != null) claro = paleta.Claro;

        Resources["IlhaTexto"] = claro ? Pincel(0xFF, 0x1C, 0x1C, 0x1E) : Pincel(0xFF, 0xFF, 0xFF, 0xFF);
        Resources["IlhaTextoSecundario"] = claro ? Pincel(0xFF, 0x6E, 0x6E, 0x73) : Pincel(0xFF, 0x9A, 0x9A, 0x9A);
        Resources["IlhaSobreposicao"] = claro ? Pincel(0x14, 0, 0, 0) : Pincel(0x26, 0xFF, 0xFF, 0xFF);
        Resources["IlhaSobreposicaoForte"] = claro ? Pincel(0x26, 0, 0, 0) : Pincel(0x40, 0xFF, 0xFF, 0xFF);
        Resources["IlhaTrilha"] = claro ? Pincel(0x1F, 0, 0, 0) : Pincel(0x33, 0xFF, 0xFF, 0xFF);
        Resources["IlhaCapaVazia"] = claro ? Pincel(0xFF, 0xE5, 0xE5, 0xEA) : Pincel(0xFF, 0x33, 0x33, 0x33);
        Resources["IlhaCapaIcone"] = claro ? Pincel(0xFF, 0x8E, 0x8E, 0x93) : Pincel(0xFF, 0x88, 0x88, 0x88);

        if (paleta != null)
        {
            var texto = SistemaVisual.ParaCor(paleta.Texto);
            var sutil = paleta.TextoSutil;
            var superficie = SistemaVisual.ParaCor(paleta.Superficie);
            Resources["IlhaTexto"] = Pincel(0xFF, texto.R, texto.G, texto.B);
            Resources["IlhaTextoSecundario"] = Pincel(0xFF, sutil.R, sutil.G, sutil.B);
            Resources["IlhaCapaVazia"] = Pincel(0xFF, superficie.R, superficie.G, superficie.B);
            Resources["IlhaCapaIcone"] = Pincel(0xFF, sutil.R, sutil.G, sutil.B);
        }

        // Contorno discreto para a pílula clara não sumir em fundos claros
        Pilula.BorderBrush = Pincel(0x22, 0, 0, 0);
        Pilula.BorderThickness = new Thickness(claro ? 1 : 0);

        // Cor de destaque: a do Windows ou a escolhida para a ilha
        Color corDestaque = _cfg.UsarCorDoWindows && SistemaVisual.LerCorDestaque() is { } doWindows
            ? doWindows
            : SistemaVisual.ParaCor(_cfg.CorDeDestaque);
        var cor = Pincel(0xFF, corDestaque.R, corDestaque.G, corDestaque.B);
        _claroAtual = claro;
        _acentoAtual = corDestaque;
        _paletaAtual = paleta;
        _painel?.AplicarTema(claro, corDestaque, paleta);
        _dock?.AplicarTema(claro, corDestaque, paleta);
        _barraSuperior?.AplicarTema(claro, corDestaque, paleta);
        foreach (var barra in _barras) barra.Fill = cor;
        BarraVolume.Background = cor;
        TxtTimerMini.Foreground = cor;
        IconeTimerMini.Foreground = cor;
        TxtTimerExpMidia.Foreground = cor;
        IconeAvisoTimer.Foreground = cor;

        // Fundo
        Pilula.Background = (_cfg.Fundo, claro) switch
        {
            ("Grafite", false) => Pincel(0xFF, 0x1C, 0x1C, 0x1E),
            ("Vidro", false) => Pincel(0xB8, 0x10, 0x10, 0x10),
            (_, false) => Pincel(0xFF, 0x00, 0x00, 0x00),
            ("Grafite", true) => Pincel(0xFF, 0xF2, 0xF2, 0xF7),
            ("Vidro", true) => Pincel(0xC8, 0xFF, 0xFF, 0xFF),
            (_, true) => Pincel(0xFF, 0xFF, 0xFF, 0xFF),
        };
        if (paleta != null)
        {
            var fundo = SistemaVisual.ParaCor(_cfg.Fundo == "Grafite" ? paleta.Superficie : paleta.Fundo);
            Pilula.Background = Pincel(_cfg.Fundo == "Vidro" ? (byte)0xC8 : (byte)0xFF, fundo.R, fundo.G, fundo.B);
        }

        // Tamanho
        double fator = _cfg.Tamanho switch
        {
            "Pequena" => 0.85,
            "Grande" => 1.15,
            _ => 1.0
        };
        Pilula.LayoutTransform = new ScaleTransform(fator, fator);

        // Distância do topo
        AtualizarDistanciaDoTopo();

        // Animação
        _duracao = TimeSpan.FromMilliseconds(_cfg.Animacao switch
        {
            "Suave" => 320,
            "Rapida" => 180,
            _ => 420
        });
        _suavizacao = _cfg.Animacao switch
        {
            "Suave" => new CubicEase { EasingMode = EasingMode.EaseInOut },
            "Rapida" => new QuadraticEase { EasingMode = EasingMode.EaseOut },
            _ => new BackEase { Amplitude = 0.3, EasingMode = EasingMode.EaseOut } // "quique" de mola
        };
    }

    // ------------------------------------------------------------------
    // Posição, monitores e tela cheia
    // ------------------------------------------------------------------

    private void Posicionar()
    {
        try
        {
            var telas = Telas.Listar();
            if (telas.Count == 0) throw new InvalidOperationException("Nenhum monitor encontrado.");
            var tela = telas[Math.Clamp(_cfg.Monitor, 0, telas.Count - 1)];

            // O Windows informa em pixels; a janela usa unidades WPF.
            double escala = VisualTreeHelper.GetDpi(this).DpiScaleX;
            if (escala <= 0) escala = 1;

            Left = tela.Area.Left / escala + (tela.Area.Largura / escala - Width) / 2;
            Top = tela.Area.Top / escala;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Left = (SystemParameters.PrimaryScreenWidth - Width) / 2;
            Top = 0;
        }
    }

    private void AoMudarTela(object? sender, EventArgs e) => Dispatcher.InvokeAsync(Posicionar);

    private void VerificarTelaCheia()
    {
        VerificarCobertura();
        bool cheia = _cfg.EsconderEmTelaCheia && JanelaAtivaEmTelaCheia();
        if (cheia == _telaCheia) return;

        _telaCheia = cheia;
        if (cheia)
        {
            _timerEntrada.Stop();
            _mouseDentro = false;
        }
        var visibilidade = cheia ? Visibility.Hidden : Visibility.Visible;
        if (_dock != null) _dock.Visibility = visibilidade;
        if (_barraSuperior != null) _barraSuperior.Visibility = visibilidade;
        if (_barraClassica != null) _barraClassica.Visibility = visibilidade;
        if (_barraSete != null) _barraSete.Visibility = visibilidade;
        if (_painel != null) _painel.Visibility = visibilidade;
        _relogioTela?.Ocultar(cheia);
        _rastro?.Ocultar(cheia);
        _teclaWin?.Pausar(cheia); // em jogo, a tecla Windows volta a ser a do Windows

        // Modo Jogo automático: tela cheia = alto desempenho; saiu = volta ao equilibrado
        if (_nativa == null && _cfg.ModoJogoAuto && _cfg.EstiloAtivo != "Gamer" && cheia != _planoDeJogo)
        {
            _planoDeJogo = cheia;
            string plano = cheia ? "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" : "381b4222-f693-41f8-9e2b-6f3c8a2a5fd5";
            try
            {
                Process.Start(new ProcessStartInfo("powercfg", "/setactive " + plano) { UseShellExecute = false, CreateNoWindow = true });
            }
            catch (Exception ex) { Registro.Erro(ex); }
        }
        _estadoAtual = "";
        Atualizar();
    }

    /// <summary>
    /// Quando a janela em uso ocupa o lugar da ilha (maximizada, por exemplo), a ilha sai da frente.
    /// Ela volta ao encostar o mouse no topo da tela, no meio, e para mostrar avisos (volume, música).
    /// </summary>
    private void VerificarCobertura()
    {
        if (_nativa != null) return; // a ilha nativa cuida disso sozinha
        bool coberta = false, espiando = false;
        if (_cfg.RecolherSobJanelas)
        {
            try
            {
                var janela = NativeMethods.GetForegroundWindow();
                var classe = new StringBuilder(64);
                if (janela != IntPtr.Zero) NativeMethods.GetClassName(janela, classe, classe.Capacity);
                string nome = classe.ToString();
                var monitor = NativeMethods.MonitorFromWindow(_hwnd, NativeMethods.MONITOR_DEFAULTTONEAREST);
                var info = new NativeMethods.MONITORINFO { cbSize = System.Runtime.InteropServices.Marshal.SizeOf<NativeMethods.MONITORINFO>() };
                if (janela != IntPtr.Zero && janela != _hwnd
                    && nome is not ("Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd")
                    && NativeMethods.GetMonitorInfo(monitor, ref info)
                    && NativeMethods.GetWindowRect(janela, out var r))
                {
                    double escala = VisualTreeHelper.GetDpi(this).DpiScaleX;
                    if (escala <= 0) escala = 1;
                    var m = info.rcMonitor;
                    int meioX = (m.Left + m.Right) / 2;
                    int topoDaIlha = m.Top + (int)(Pilula.Margin.Top * escala);
                    int meioY = topoDaIlha + (int)(14 * escala);

                    // A janela passa por baixo de onde a ilha fica?
                    coberta = r.Top <= meioY && r.Bottom > meioY && r.Left < meioX - 60 * escala && r.Right > meioX + 60 * escala;

                    if (coberta && Janelas.GetCursorPos(out var mouse))
                        espiando = _mouseDentro || (mouse.Y <= topoDaIlha + 3 && mouse.Y >= m.Top && Math.Abs(mouse.X - meioX) < 150 * escala);
                }
            }
            catch
            {
                coberta = false;
            }
        }

        // Enquanto está escondida, confere mais vezes para voltar rápido quando o mouse encosta
        var intervalo = TimeSpan.FromMilliseconds(coberta ? 200 : 1000);
        if (_timerTelaCheia.Interval != intervalo) _timerTelaCheia.Interval = intervalo;

        if (coberta == _coberta && espiando == _espiando) return;
        _coberta = coberta;
        _espiando = espiando;
        _estadoAtual = "";
        Atualizar();
    }

    private bool JanelaAtivaEmTelaCheia()
    {
        try
        {
            var janela = NativeMethods.GetForegroundWindow();
            if (janela == IntPtr.Zero || janela == _hwnd) return false;

            // Área de trabalho e barra de tarefas não contam.
            var classe = new StringBuilder(64);
            NativeMethods.GetClassName(janela, classe, classe.Capacity);
            string nome = classe.ToString();
            if (nome is "Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd") return false;

            // Só importa se estiver no mesmo monitor da ilha.
            var monitor = NativeMethods.MonitorFromWindow(janela, NativeMethods.MONITOR_DEFAULTTONEAREST);
            if (monitor != NativeMethods.MonitorFromWindow(_hwnd, NativeMethods.MONITOR_DEFAULTTONEAREST)) return false;

            var info = new NativeMethods.MONITORINFO { cbSize = System.Runtime.InteropServices.Marshal.SizeOf<NativeMethods.MONITORINFO>() };
            if (!NativeMethods.GetMonitorInfo(monitor, ref info)) return false;
            if (!NativeMethods.GetWindowRect(janela, out var r)) return false;

            var m = info.rcMonitor;
            return r.Left <= m.Left && r.Top <= m.Top && r.Right >= m.Right && r.Bottom >= m.Bottom;
        }
        catch
        {
            return false;
        }
    }

    private void AoMudarPreferencia(object? sender, UserPreferenceChangedEventArgs e)
        => Dispatcher.InvokeAsync(AplicarVisual);

    /// <summary>No modo automático, troca o Windows entre claro e escuro na hora marcada.</summary>
    private void VerificarModoAutomatico()
    {
        var aparencia = _cfg.Aparencia;
        if (aparencia.Modo != "Automatico" || _nativa != null) return; // a nativa cuida disso

        bool claro = aparencia.ClaroAgora(DateTime.Now);
        if (claro == SistemaVisual.ModoClaroAtivo) return;

        Task.Run(() =>
        {
            try { SistemaVisual.AplicarModo(aparencia, claro); }
            catch (Exception ex) { Registro.Erro(ex); }
        });
    }

    // ------------------------------------------------------------------
    // Estados da ilha
    // ------------------------------------------------------------------

    private void Atualizar()
    {
        if (!_cfg.Ativada || _nativa != null)
        {
            Pilula.Visibility = Visibility.Collapsed;
            LigarEqualizador(false);
            return;
        }

        if (_modo == Modo.Aviso) // o aviso volta sozinho quando o tempo acaba
        {
            Pilula.Visibility = Visibility.Visible;
            return;
        }

        if (_telaCheia) // em tela cheia só aparecem os avisos
        {
            _modo = Modo.Compacto;
            Pilula.Visibility = Visibility.Collapsed;
            LigarEqualizador(false);
            return;
        }

        if (_coberta && !_espiando) // uma janela está no lugar da ilha: sai da frente (os avisos ainda aparecem)
        {
            _modo = Modo.Compacto;
            Pilula.Visibility = Visibility.Collapsed;
            LigarEqualizador(false);
            return;
        }

        Pilula.Visibility = Visibility.Visible;

        bool temMidia = _cfg.MostrarMidia && _info != null;
        bool tocando = temMidia && _info!.Tocando;
        bool timer = _fimTimer != null;
        bool mic = _cfg.MostrarMicCamera && _micEmUso;
        bool camera = _cfg.MostrarMicCamera && _cameraEmUso;

        if (_mouseDentro && _cfg.ExpandirAoPassarMouse)
        {
            _modo = Modo.Expandido;
            string tipo = temMidia ? "midia"
                        : timer ? "timer"
                        : _cfg.EstiloAtivo == "Gamer" ? "desempenho"
                        : "relogio";

            ExpMidia.Visibility = tipo == "midia" ? Visibility.Visible : Visibility.Collapsed;
            ExpTimer.Visibility = tipo == "timer" ? Visibility.Visible : Visibility.Collapsed;
            ExpRelogio.Visibility = tipo == "relogio" ? Visibility.Visible : Visibility.Collapsed;
            ExpDesempenho.Visibility = tipo == "desempenho" ? Visibility.Visible : Visibility.Collapsed;
            if (tipo == "desempenho" && !_timerDesempenho.IsEnabled)
            {
                AtualizarDesempenho();
                _timerDesempenho.Start();
            }
            else if (tipo != "desempenho")
            {
                _timerDesempenho.Stop();
            }
            TxtTimerExpMidia.Visibility = temMidia && timer ? Visibility.Visible : Visibility.Collapsed;

            if (tipo == "relogio") AtualizarRelogio();
            _timerRelogio.IsEnabled = tipo == "relogio";

            var (largura, altura) = tipo switch
            {
                "midia" => (ExpMidiaLargura, ExpMidiaAltura),
                "timer" => (ExpTimerLargura, ExpTimerAltura),
                "desempenho" => (ExpDesempenhoLargura, ExpDesempenhoAltura),
                _ => (ExpRelogioLargura, ExpRelogioAltura)
            };
            Ir($"expandido-{tipo}", largura, altura, 30, PainelExpandido);
            LigarEqualizador(false);
        }
        else
        {
            _modo = Modo.Compacto;
            _timerRelogio.Stop();
            _timerDesempenho.Stop();

            CapaMini.Visibility = tocando ? Visibility.Visible : Visibility.Collapsed;
            IconeTimerMini.Visibility = !tocando && timer ? Visibility.Visible : Visibility.Collapsed;
            TxtTimerMini.Visibility = timer ? Visibility.Visible : Visibility.Collapsed;
            Equalizador.Visibility = tocando && !timer ? Visibility.Visible : Visibility.Collapsed;
            PontoMic.Visibility = mic ? Visibility.Visible : Visibility.Collapsed;
            PontoCamera.Visibility = camera ? Visibility.Visible : Visibility.Collapsed;

            double largura = tocando || timer ? CompactoComMidiaLargura
                           : mic || camera ? CompactoComPontoLargura
                           : CompactoLargura;
            Ir($"compacto-{tocando}-{timer}-{mic}-{camera}", largura, CompactoAltura, CompactoAltura / 2, PainelCompacto);
            LigarEqualizador(tocando && !timer);
        }
    }

    /// <summary>Anima a pílula até o tamanho do estado e mostra o painel certo.</summary>
    private void Ir(string estado, double largura, double altura, double raio, Grid painel)
    {
        if (estado == _estadoAtual) return;
        _estadoAtual = estado;

        // Largura e altura juntas, no mesmo ritmo (60 quadros bastam e poupam a janela transparente)
        var animarLargura = new DoubleAnimation(largura, _duracao) { EasingFunction = _suavizacao };
        var animarAltura = new DoubleAnimation(altura, _duracao) { EasingFunction = _suavizacao };
        Timeline.SetDesiredFrameRate(animarLargura, 60);
        Timeline.SetDesiredFrameRate(animarAltura, 60);
        Pilula.BeginAnimation(WidthProperty, animarLargura);
        Pilula.BeginAnimation(HeightProperty, animarAltura);
        Pilula.CornerRadius = new CornerRadius(raio);

        foreach (var p in new[] { PainelCompacto, PainelExpandido, PainelAviso })
        {
            if (p == painel)
            {
                if (p.Visibility != Visibility.Visible)
                {
                    p.BeginAnimation(OpacityProperty, null);
                    p.Opacity = 0;
                    p.Visibility = Visibility.Visible;
                    var aparecer = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(200))
                    {
                        BeginTime = TimeSpan.FromMilliseconds(_duracao.TotalMilliseconds / 3),
                        EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut },
                    };
                    Timeline.SetDesiredFrameRate(aparecer, 60);
                    p.BeginAnimation(OpacityProperty, aparecer);
                }
            }
            else
            {
                p.BeginAnimation(OpacityProperty, null);
                p.Opacity = 0;
                p.Visibility = Visibility.Collapsed;
            }
        }
    }

    private void MostrarAviso(Grid conteudo, int milissegundos)
    {
        if (!_cfg.Ativada || _nativa != null || _modo == Modo.Expandido) return;

        AvisoVolume.Visibility = conteudo == AvisoVolume ? Visibility.Visible : Visibility.Collapsed;
        AvisoBateria.Visibility = conteudo == AvisoBateria ? Visibility.Visible : Visibility.Collapsed;
        AvisoTimer.Visibility = conteudo == AvisoTimer ? Visibility.Visible : Visibility.Collapsed;

        _modo = Modo.Aviso;
        Pilula.Visibility = Visibility.Visible;
        LigarEqualizador(false);
        Ir($"aviso-{conteudo.Name}", AvisoLargura, AvisoAltura, AvisoAltura / 2, PainelAviso);

        _timerAviso.Stop();
        _timerAviso.Interval = TimeSpan.FromMilliseconds(milissegundos);
        _timerAviso.Start();
    }

    // ------------------------------------------------------------------
    // Música
    // ------------------------------------------------------------------

    private void AoMudarMidia(MediaInfo? info)
    {
        _info = info;

        if (info != null)
        {
            TxtTitulo.Text = info.Titulo;
            TxtArtista.Text = info.Artista;
            BtnPlay.Content = info.Tocando ? "" : ""; // pausar : tocar

            if (info.Capa != null)
            {
                var capa = new ImageBrush(info.Capa) { Stretch = Stretch.UniformToFill };
                capa.Freeze();
                CapaGrande.Background = capa;
                CapaMini.Background = capa;
                CapaGrandeIcone.Visibility = Visibility.Collapsed;
            }
            else
            {
                CapaGrande.SetResourceReference(Border.BackgroundProperty, "IlhaCapaVazia");
                CapaMini.SetResourceReference(Border.BackgroundProperty, "IlhaCapaVazia");
                CapaGrandeIcone.Visibility = Visibility.Visible;
            }
        }

        Atualizar();
    }

    private void LigarEqualizador(bool ligar)
    {
        if (_cfg.ModoLeve) ligar = false; // Modo Leve: barrinhas paradas
        if (ligar == _equalizadorLigado) return;
        _equalizadorLigado = ligar;

        int[] duracoes = { 420, 310, 520, 370 };
        for (int i = 0; i < _barras.Length; i++)
        {
            var escala = (ScaleTransform)_barras[i].RenderTransform;
            if (ligar)
            {
                var pulso = new DoubleAnimation(0.25, 1, TimeSpan.FromMilliseconds(duracoes[i]))
                {
                    AutoReverse = true,
                    RepeatBehavior = RepeatBehavior.Forever,
                    EasingFunction = new SineEase()
                };
                // O equalizador roda enquanto toca música: 24 quadros já parecem fluidos e gastam bem menos
                Timeline.SetDesiredFrameRate(pulso, 24);
                escala.BeginAnimation(ScaleTransform.ScaleYProperty, pulso);
            }
            else
            {
                escala.BeginAnimation(ScaleTransform.ScaleYProperty, null);
                escala.ScaleY = 0.3;
            }
        }
    }

    // ------------------------------------------------------------------
    // Volume
    // ------------------------------------------------------------------

    private void AoTeclaVolume(int tecla)
    {
        if (tecla == TeclasDeVolume.Aumentar) _volume.Mudar(+0.02f);
        else if (tecla == TeclasDeVolume.Diminuir) _volume.Mudar(-0.02f);
        else _volume.AlternarMudo();

        // Mostra mesmo quando o volume não muda (ex.: já está em 100%).
        MostrarVolume(_volume.Nivel, _volume.EstaMudo);
    }

    private void MostrarVolume(float volume, bool mudo)
    {
        if (!_cfg.MostrarVolume) return;

        int pct = (int)Math.Round(volume * 100);
        IconeVolume.Text = mudo || pct == 0 ? "" : ""; // mudo : volume
        TxtVolume.Text = mudo ? "Mudo" : $"{pct}%";
        EscalaVolume.BeginAnimation(ScaleTransform.ScaleXProperty,
            new DoubleAnimation(mudo ? 0 : volume, TimeSpan.FromMilliseconds(120)));

        MostrarAviso(AvisoVolume, 1600);
    }

    // ------------------------------------------------------------------
    // Bateria e relógio
    // ------------------------------------------------------------------

    private void MostrarCarregador(int pct, bool conectado)
    {
        if (!_cfg.MostrarBateria) return;

        var verde = Pincel(0xFF, 0x30, 0xD1, 0x58);
        IconeBateria.Text = conectado ? "" : ""; // raio : bateria
        if (conectado) IconeBateria.Foreground = verde;
        else IconeBateria.SetResourceReference(TextBlock.ForegroundProperty, "IlhaTexto");
        TxtBateriaStatus.Text = conectado ? "Carregando" : "Na bateria";
        TxtBateriaPct.Text = $"{pct}%";
        if (conectado) TxtBateriaPct.Foreground = verde;
        else TxtBateriaPct.SetResourceReference(TextBlock.ForegroundProperty, "IlhaTexto");

        MostrarAviso(AvisoBateria, 2500);
    }

    private void AtualizarRelogio()
    {
        var agora = DateTime.Now;
        TxtHora.Text = agora.ToString("HH:mm");
        string data = agora.ToString("dddd, d 'de' MMMM", _ptBr);
        TxtData.Text = char.ToUpper(data[0]) + data[1..];

        try
        {
            if (_cfg.MostrarBateria && _bateria.TemBateria)
            {
                InfoBateria.Visibility = Visibility.Visible;
                IconeBateriaExp.Text = _bateria.Conectado ? "" : "";
                TxtBateriaExp.Text = $"{_bateria.Porcentagem}%";
            }
            else
            {
                InfoBateria.Visibility = Visibility.Collapsed;
            }
        }
        catch
        {
            InfoBateria.Visibility = Visibility.Collapsed;
        }
    }

    // ------------------------------------------------------------------
    // Microfone e câmera
    // ------------------------------------------------------------------

    private void VerificarPrivacidade()
    {
        bool mic = false, camera = false;
        if (_cfg.Ativada && _cfg.MostrarMicCamera && _nativa == null)
        {
            mic = PrivacidadeService.MicrofoneEmUso();
            camera = PrivacidadeService.CameraEmUso();
        }

        if (mic == _micEmUso && camera == _cameraEmUso) return;
        _micEmUso = mic;
        _cameraEmUso = camera;
        Atualizar();
    }

    // ------------------------------------------------------------------
    // Timer
    // ------------------------------------------------------------------

    private void IniciarTimer(int minutos)
    {
        _fimTimer = DateTime.Now.AddMinutes(minutos);
        MenuCancelarTimer.IsEnabled = true;
        _timerContagem.Start();
        AoContarTimer();
        Atualizar();
    }

    private void AoContarTimer()
    {
        if (_fimTimer is not { } fim)
        {
            _timerContagem.Stop();
            return;
        }

        var resta = fim - DateTime.Now;
        if (resta <= TimeSpan.Zero)
        {
            TerminarTimer();
            return;
        }

        resta = TimeSpan.FromSeconds(Math.Ceiling(resta.TotalSeconds));
        string texto = resta.TotalHours >= 1 ? resta.ToString(@"h\:mm\:ss") : resta.ToString(@"mm\:ss");
        TxtTimerMini.Text = texto;
        TxtTimerGrande.Text = texto;
        TxtTimerExpMidia.Text = "Timer · " + texto;
    }

    private void TerminarTimer()
    {
        PararTimer();
        try { SystemSounds.Exclamation.Play(); } catch { }

        if (_modo == Modo.Expandido) _modo = Modo.Compacto;
        MostrarAviso(AvisoTimer, 5000);
        if (_modo != Modo.Aviso) Atualizar();
    }

    private void PararTimer()
    {
        _fimTimer = null;
        _timerContagem.Stop();
        MenuCancelarTimer.IsEnabled = false;
    }

    // ------------------------------------------------------------------
    // Mouse, botões e menu
    // ------------------------------------------------------------------

    private void Pilula_MouseEnter(object sender, MouseEventArgs e)
    {
        _timerSaida.Stop();
        if (!_mouseDentro) _timerEntrada.Start();
    }

    private void Pilula_MouseLeave(object sender, MouseEventArgs e)
    {
        _timerEntrada.Stop();
        if (_mouseDentro) _timerSaida.Start();
    }

    private void BtnPlay_Click(object sender, RoutedEventArgs e) => _midia.TocarPausar();
    private void BtnProxima_Click(object sender, RoutedEventArgs e) => _midia.Proxima();
    private void BtnAnterior_Click(object sender, RoutedEventArgs e) => _midia.Anterior();

    private void MenuTimer_Click(object sender, RoutedEventArgs e)
    {
        if (sender is MenuItem { Tag: string valor } && int.TryParse(valor, out int minutos))
            IniciarTimer(minutos);
    }

    private void MaisUmMinuto_Click(object sender, RoutedEventArgs e)
    {
        if (_fimTimer is { } fim)
        {
            _fimTimer = fim.AddMinutes(1);
            AoContarTimer();
        }
    }

    private void CancelarTimer_Click(object sender, RoutedEventArgs e)
    {
        PararTimer();
        Atualizar();
    }

    private void MenuPersonalizar_Click(object sender, RoutedEventArgs e) => AbrirCentral("ilha");

    private static void AbrirCentral(string secao = "")
    {
        try
        {
            if (Environment.ProcessPath is { } exe)
                Process.Start(new ProcessStartInfo(exe, ("--config " + secao).Trim()) { UseShellExecute = true });
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void MenuFechar_Click(object sender, RoutedEventArgs e) => Close();

    // ------------------------------------------------------------------
    // Mixer, otimizador e desempenho
    // ------------------------------------------------------------------

    private void AbrirMixer()
    {
        if (_mixer != null)
        {
            _mixer.Close();
            return;
        }
        _mixer = new MixerWindow();
        _mixer.Closed += (_, _) => _mixer = null;
        _mixer.Show();
    }

    private void BtnMixer_Click(object sender, RoutedEventArgs e) => AbrirMixer();
    private void MenuMixer_Click(object sender, RoutedEventArgs e) => AbrirMixer();

    private void PainelAviso_Click(object sender, MouseButtonEventArgs e)
    {
        if (AvisoVolume.Visibility == Visibility.Visible) AbrirMixer();
    }

    private void MenuOtimizar_Click(object sender, RoutedEventArgs e) => AbrirOtimizador();
    private void MenuTarefas_Click(object sender, RoutedEventArgs e) => Atalhos.GerenciadorDeTarefas();

    private static void AbrirOtimizador()
    {
        try
        {
            if (Environment.ProcessPath is { } exe)
                Process.Start(new ProcessStartInfo(exe, "--otimizar") { UseShellExecute = true, Verb = "runas" });
        }
        catch (System.ComponentModel.Win32Exception)
        {
            // a pessoa cancelou o pedido de permissão
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    // ------------------------------------------------------------------
    // Peças nativas do sistema (dock, barra superior...)
    // ------------------------------------------------------------------

    /// <summary>Liga e desliga as peças conforme o estilo ativo.</summary>
    private void GerenciarPecas()
    {
        var estilo = Estilos.Obter(_cfg.EstiloAtivo);
        bool dockOculto = estilo.Componentes.Contains("DockOculto");
        bool dockEsquerda = estilo.Componentes.Contains("DockEsquerda");
        // Com a ilha nativa aberta, todas as peças são dela; as daqui ficam de reserva
        bool daqui = _nativa == null;
        bool querLancador = daqui && estilo.Componentes.Contains("Lancador");
        bool querCartoes = daqui && estilo.Componentes.Contains("Cartoes");
        bool temDock = estilo.Componentes.Contains("Dock") || dockOculto || dockEsquerda;
        bool querDock = temDock && _nativa == null; // a nativa tem o dela
        string ladoDoDock = (dockEsquerda ? "Esquerda" : _cfg.DockPosicao) + (dockOculto ? "|oculto" : "")
                            + (querLancador ? "|lancador" : "") + (querCartoes ? "|cartoes" : "") + "|" + estilo.Id;
        bool querBarra = estilo.Componentes.Contains("BarraSuperior") && _nativa == null; // a nativa tem a dela
        bool mudou = false;

        if (querBarra && _barraSuperior == null)
        {
            _barraSuperior = new BarraSuperiorWindow(() => _cfg.OndeFicaABarra, AbrirMixer, AbrirOtimizador, () => AbrirCentral());
            _barraSuperior.Show();
            mudou = true;
        }
        else if (!querBarra && _barraSuperior != null)
        {
            _barraSuperior.Close();
            _barraSuperior = null;
        }

        // Mudou o lado do dock? Fecha para recriar no lugar novo
        if (_dock != null && _dockLado != ladoDoDock)
        {
            _dock.Close();
            _dock = null;
        }

        if (querDock && _dock == null)
        {
            _dockLado = ladoDoDock;
            _dock = new DockWindow(() => _cfg.OndeFicaABarra, dockEsquerda ? "Esquerda" : _cfg.DockPosicao, dockOculto,
                                   querLancador || querCartoes ? () => AbrirLancador(querCartoes) : null)
            {
                Forma = estilo.Visual,
            };
            _dock.Show();
            mudou = true;
        }
        else if (!querDock && _dock != null)
        {
            _dock.Close();
            _dock = null;
        }

        // A barra superior ganha a cor do estilo (Ubuntu, Produtividade...)
        if (_barraSuperior != null && _barraSuperior.CorFixa != estilo.Visual?.BarraCor)
        {
            _barraSuperior.CorFixa = estilo.Visual?.BarraCor;
            mudou = true;
        }

        // Painel lateral (relógio, calendário, sistema, notas)
        bool querPainel = daqui && estilo.Componentes.Contains("PainelLateral");
        if (querPainel && _painel == null)
        {
            _painel = new PainelLateralWindow(() => _cfg.OndeFicaABarra);
            _painel.Show();
            mudou = true;
        }
        else if (!querPainel && _painel != null)
        {
            _painel.Close();
            _painel = null;
        }

        // Grade de apps: Ctrl+Alt+Espaço abre (estilos ChromeOS e Console)
        string modoLancador = querCartoes ? "cartoes" : querLancador ? "grade" : "";
        if (modoLancador != _modoLancador)
        {
            bool estreia = _modoLancador == "" && modoLancador == "cartoes";
            _modoLancador = modoLancador;
            _atalhoLancador?.Dispose();
            _atalhoLancador = null;
            if (modoLancador != "")
            {
                try { _atalhoLancador = new AtalhoGlobal(AtalhoGlobal.Ctrl | AtalhoGlobal.Alt, 0x20, () => AbrirLancador(_modoLancador == "cartoes")); }
                catch (Exception ex) { Registro.Erro(ex); }
            }
            if (estreia) Dispatcher.InvokeAsync(() => AbrirLancador(true)); // o Console já abre na tela de cartões
        }

        // Ícone na bandeja do Windows, nos estilos que mantêm a barra de tarefas normal (Padrão, Painel)
        bool querBandeja = _nativa == null && !_cfg.Aparencia.OcultarBarra && _barraClassica == null && _barraSete == null && !temDock;
        if (querBandeja && _bandeja == null)
        {
            try { _bandeja = new IconeDaBandeja("Ilha: jogos e desempenho", Atalhos.PainelDeJogos); }
            catch (Exception ex) { Registro.Erro(ex); }
        }
        else if (!querBandeja && _bandeja != null)
        {
            _bandeja.Dispose();
            _bandeja = null;
        }

        // Moldura das janelas (barra de título, borda, cantos) no jeito do estilo
        string chaveMolduras = daqui && estilo.Visual?.JanelaTitulo != null ? estilo.Id : "";
        if (chaveMolduras != _moldurasChave)
        {
            _moldurasChave = chaveMolduras;
            _molduras?.Dispose();
            _molduras = null;
            if (chaveMolduras != "")
            {
                try { _molduras = new Molduras(estilo.Visual!); }
                catch (Exception ex) { Registro.Erro(ex); }
            }
        }

        // Menu Iniciar próprio: Windows 7 e Retrô têm o deles; nos outros estilos é opcional
        string visualIniciar = !daqui ? "" : estilo.Id is "Sete" or "Retro" or "XP" or "Dez" or "Terminal" or "Oito" ? estilo.Id
                             : estilo.Id == "IlhaTotal" || _cfg.IniciarProprio ? "Ilha" : "";
        if (visualIniciar != _visualIniciar)
        {
            _visualIniciar = visualIniciar;
            _iniciar?.Fechar();
            if (visualIniciar != "" && _teclaWin == null)
            {
                _teclaWin = new TeclaWindows(AlternarIniciar);
                _teclaWin.Pausar(_telaCheia);
                Teclado.IniciarProprio = AlternarIniciar;
            }
            else if (visualIniciar == "" && _teclaWin != null)
            {
                _teclaWin.Dispose();
                _teclaWin = null;
                Teclado.IniciarProprio = null;
            }
        }

        // Barra de tarefas clássica (estilo Retrô)
        bool querClassica = daqui && estilo.Componentes.Contains("BarraClassica");
        if (querClassica && _barraClassica == null)
        {
            _barraClassica = new BarraClassicaWindow(() => _cfg.OndeFicaABarra);
            _barraClassica.Show();
            mudou = true;
        }
        else if (!querClassica && _barraClassica != null)
        {
            _barraClassica.Close();
            _barraClassica = null;
        }

        // Barra de tarefas no jeito do Windows 7
        bool querSete = daqui && estilo.Componentes.Contains("BarraSete");
        if (querSete && _barraSete != null && _barraSeteVariante != estilo.Id)
        {
            _barraSete.Close(); // trocou entre Windows 7, XP e 10: refaz a barra na cara nova
            _barraSete = null;
        }
        if (querSete && _barraSete == null)
        {
            _barraSeteVariante = estilo.Id;
            _barraSete = new BarraSeteWindow(() => _cfg.OndeFicaABarra, () => _cfg, estilo.Id);
            _barraSete.Show();
            mudou = true;
        }
        else if (!querSete && _barraSete != null)
        {
            _barraSete.Close();
            _barraSete = null;
        }

        // Organizador de janelas em mosaico (estilo Produtividade)
        bool querMosaico = daqui && estilo.Componentes.Contains("Mosaico");
        if (querMosaico && _mosaico == null)
        {
            try { _mosaico = new Mosaico(() => _cfg.OndeFicaABarra); }
            catch (Exception ex) { Registro.Erro(ex); }
        }
        else if (!querMosaico && _mosaico != null)
        {
            _mosaico.Dispose();
            _mosaico = null;
        }

        // Relógio, data e frase na área de trabalho (por cima do papel de parede normal)
        bool querRelogio = daqui && (_cfg.RelogioEstilo != "Nenhum" || _cfg.RelogioData || !string.IsNullOrWhiteSpace(_cfg.TextoNaTela));
        string chaveRelogio = querRelogio ? $"relogio|{_cfg.Monitor}" : "";
        if (chaveRelogio != _papelVivoChave)
        {
            _papelVivoChave = chaveRelogio;
            _relogioTela?.Dispose();
            _relogioTela = null;
            if (querRelogio)
            {
                _relogioTela = new RelogioNaTela(() => _cfg, () => _cfg.Monitor);
                _relogioTela.Iniciar();
                _relogioTela.Ocultar(_telaCheia);
            }
        }
        if (!_iconesConferidos)
        {
            // Versões antigas escondiam os ícones com a cena animada: garante que estão à mostra
            _iconesConferidos = true;
            AreaDeTrabalho.MostrarIcones(true);
        }

        // Rastro do mouse (desligado no Modo Leve)
        string estiloRastro = !daqui || _cfg.ModoLeve ? "Nenhum" : _cfg.RastroMouse;
        string chaveRastro = estiloRastro == "Nenhum" ? "" : $"{estiloRastro}|{_acentoAtual}";
        if (chaveRastro != _rastroChave)
        {
            _rastroChave = chaveRastro;
            _rastro?.Dispose();
            _rastro = null;
            if (chaveRastro != "")
            {
                _rastro = new RastroDoMouse(estiloRastro, _acentoAtual);
                _rastro.Iniciar();
                _rastro.Ocultar(_telaCheia);
            }
        }

        AtualizarDistanciaDoTopo();

        if (mudou)
        {
            _dock?.AplicarTema(_claroAtual, _acentoAtual, _paletaAtual);
            _barraSuperior?.AplicarTema(_claroAtual, _acentoAtual, _paletaAtual);
            _painel?.AplicarTema(_claroAtual, _acentoAtual, _paletaAtual);
            // A ilha fica sempre por cima das outras peças
            Topmost = false;
            Topmost = true;
        }
    }

    private void AtualizarDesempenho()
    {
        TxtCpuIlha.Text = $"{_desempenho.Processador():0}%";
        TxtRamIlha.Text = $"{_desempenho.Memoria():0}%";
        double? gpu = _desempenho.PlacaDeVideo();
        TxtGpuIlha.Text = gpu is { } valor ? $"{valor:0}%" : "—";
    }

    private void Encerrar()
    {
        SystemEvents.DisplaySettingsChanged -= AoMudarTela;
        SystemEvents.UserPreferenceChanged -= AoMudarPreferencia;
        _nativa?.Dispose();
        _teclas.Dispose();
        _desempenho.Dispose();
        _mixer?.Close();
        _dock?.Close();
        _barraSuperior?.Close();
        _relogioTela?.Dispose();
        _rastro?.Dispose();
        _mosaico?.Dispose();
        _molduras?.Dispose();
        _bandeja?.Dispose();
        _barraClassica?.Close();
        _barraSete?.Close();
        _teclaWin?.Dispose();
        _iniciar?.Fechar();
        _painel?.Close();
        _lancador?.Close();
        _atalhoLancador?.Dispose();
        if (_dock != null || _barraClassica != null || _barraSete != null) BarraDoWindows.Mostrar();
        _observador?.Dispose();
        _volume.Dispose();
    }
}
