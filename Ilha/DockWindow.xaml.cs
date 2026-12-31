using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Shell;
using Elipse = System.Windows.Shapes.Ellipse;
using Retangulo = System.Windows.Shapes.Rectangle;

namespace Ilha;

/// <summary>
/// Dock nativo: apps fixados e abertos embaixo da tela, com ampliação ao passar o mouse.
/// Reserva o espaço dele (janelas maximizadas não ficam por baixo).
/// </summary>
public partial class DockWindow : Window
{
    private const double AlturaReservada = 76;  // espaço que o Windows deixa livre
    private const double AlturaExtra = 34;      // folga transparente para os ícones crescerem
    private const string HostDeAppsDaStore = "ApplicationFrameHost.exe";

    private readonly AppBar _barra;
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly string _exe = Environment.ProcessPath ?? "";
    private List<ItemDock> _fixados = new();
    private string _assinatura = "";

    private Brush _texto = Brushes.White;
    private Brush _ladrilho = new SolidColorBrush(Color.FromArgb(0x33, 0xFF, 0xFF, 0xFF));

    private readonly string _lado;      // Embaixo, Esquerda ou Direita
    private readonly bool _emPe;        // dock na lateral (itens um embaixo do outro)

    // O "eixo" do dock: horizontal embaixo, vertical nas laterais
    private double Eixo(Point p) => _emPe ? p.Y : p.X;
    private double Eixo(Vector v) => _emPe ? v.Y : v.X;
    private double Comprimento(FrameworkElement e) => _emPe ? e.ActualHeight : e.ActualWidth;
    private DependencyProperty EixoDoDeslize => _emPe ? TranslateTransform.YProperty : TranslateTransform.XProperty;
    private Point OrigemDaEscala => _lado switch { "Esquerda" => new Point(0, 0.5), "Direita" => new Point(1, 0.5), _ => new Point(0.5, 1) };
    private Thickness MargemDoItem => _emPe ? new Thickness(0, 3, 0, 3) : new Thickness(3, 0, 3, 0);

    private readonly bool _ocultar;                 // some sozinho; aparece ao encostar o mouse na borda
    private readonly Action? _abrirLancador;        // o botão Iniciar abre a grade de apps (estilos ChromeOS/Console)
    private readonly DispatcherTimer _vigiaBorda = new() { Interval = TimeSpan.FromMilliseconds(130) };
    private int _foraHa;

    public DockWindow(Func<int> monitor, string lado = "Embaixo", bool ocultar = false, Action? abrirLancador = null)
    {
        _ocultar = ocultar;
        _abrirLancador = abrirLancador;
        InitializeComponent();
        _lado = lado is "Esquerda" or "Direita" ? lado : "Embaixo";
        _emPe = _lado != "Embaixo";
        uint borda = _lado switch { "Esquerda" => AppBar.BordaEsquerda, "Direita" => AppBar.BordaDireita, _ => AppBar.BordaBaixo };
        _barra = new AppBar(this, borda, AlturaReservada, AlturaExtra, monitor) { Reservar = !ocultar };
        _vigiaBorda.Tick += (_, _) => VigiarBorda();

        if (_emPe)
        {
            Linha.Orientation = WidgetsAntes.Orientation = WidgetsDepois.Orientation = Orientation.Vertical;
            Linha.VerticalAlignment = VerticalAlignment.Center;
            WidgetsAntes.VerticalAlignment = WidgetsDepois.VerticalAlignment = VerticalAlignment.Center;
            WidgetsAntes.HorizontalAlignment = WidgetsDepois.HorizontalAlignment = HorizontalAlignment.Center;
            Itens.Orientation = Orientation.Vertical;
            Itens.VerticalAlignment = VerticalAlignment.Center;
            Itens.HorizontalAlignment = _lado == "Esquerda" ? HorizontalAlignment.Left : HorizontalAlignment.Right;
            Fundo.VerticalAlignment = VerticalAlignment.Center;
            Fundo.HorizontalAlignment = _lado == "Esquerda" ? HorizontalAlignment.Left : HorizontalAlignment.Right;
            Fundo.Margin = _lado == "Esquerda" ? new Thickness(6, 0, 0, 0) : new Thickness(0, 0, 6, 0);
            Fundo.Padding = _lado == "Esquerda" ? new Thickness(4, 10, 6, 10) : new Thickness(6, 10, 4, 10);
        }

        SourceInitialized += (_, _) =>
        {
            JanelasAbertas.ComoPecaDoSistema(this);
            _barra.Registrar();
        };
        Loaded += (_, _) =>
        {
            BarraDoWindows.Esconder(); // o dock substitui a barra de tarefas
            var menuDoFundo = Atalhos.MenuPadrao(); // botão direito no fundo do dock
            var widgets = new MenuItem { Header = "Widgets..." };
            widgets.Click += (_, _) => Atalhos.Central("widgets");
            menuDoFundo.Items.Insert(0, widgets);
            Fundo.ContextMenu = menuDoFundo;
            PrepararArrastar();
            RecarregarFixados();
            _relogio.Start();
            if (_ocultar)
            {
                Fundo.Visibility = Visibility.Hidden;
                _vigiaBorda.Start();
            }
        };
        _relogio.Tick += (_, _) =>
        {
            BarraDoWindows.Esconder(); // o Windows às vezes mostra a barra de novo
            Atualizar(false);
            TiqueDosWidgets();
        };
        Closed += (_, _) =>
        {
            _relogio.Stop();
            _vigiaBorda.Stop();
            FecharWidgets();
            _barra.Dispose();
            BarraDoWindows.Mostrar(); // devolve a barra ao trocar de estilo
            if (_alvo != null) AlvoDeSoltar.Remover(new WindowInteropHelper(this).Handle);
        };
    }

    public void Reposicionar() => _barra.Posicionar();

    /// <summary>Formato e cor próprios do estilo ativo (Ubuntu, ChromeOS...).</summary>
    internal VisualEstilo? Forma { get; set; }

    public void AplicarTema(bool claro, Color acento, Paleta? paleta = null)
    {
        _acentoDosWidgets = acento;
        if (Forma != null) Fundo.CornerRadius = new CornerRadius(Forma.DockRaio);

        // Sem paleta escolhida, o dock usa a cor do estilo
        if (paleta == null && Forma?.DockCor is { } corDoEstilo)
        {
            bool escuro = Forma.DockTextoEscuro;
            Fundo.Background = new SolidColorBrush(SistemaVisual.ParaCor(corDoEstilo));
            Fundo.BorderBrush = new SolidColorBrush(Color.FromArgb(0x55, acento.R, acento.G, acento.B));
            _texto = new SolidColorBrush(escuro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White);
            _ladrilho = new SolidColorBrush(escuro ? Color.FromArgb(0x14, 0, 0, 0) : Color.FromArgb(0x2E, 0xFF, 0xFF, 0xFF));
            Atualizar(true);
            return;
        }

        if (paleta != null)
        {
            var fundo = SistemaVisual.ParaCor(paleta.Fundo);
            var texto = SistemaVisual.ParaCor(paleta.Texto);
            Fundo.Background = new SolidColorBrush(Color.FromArgb(0xD9, fundo.R, fundo.G, fundo.B));
            Fundo.BorderBrush = new SolidColorBrush(Color.FromArgb(0x66, acento.R, acento.G, acento.B));
            _texto = new SolidColorBrush(texto);
            _ladrilho = new SolidColorBrush(Color.FromArgb(0x24, texto.R, texto.G, texto.B));
            Atualizar(true);
            return;
        }

        Fundo.Background = new SolidColorBrush(claro ? Color.FromArgb(0xCC, 0xF5, 0xF5, 0xF7) : Color.FromArgb(0xB3, 0x20, 0x20, 0x22));
        Fundo.BorderBrush = new SolidColorBrush(claro ? Color.FromArgb(0x22, 0, 0, 0) : Color.FromArgb(0x33, 0xFF, 0xFF, 0xFF));
        _texto = new SolidColorBrush(claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White);
        _ladrilho = new SolidColorBrush(claro ? Color.FromArgb(0x14, 0, 0, 0) : Color.FromArgb(0x33, 0xFF, 0xFF, 0xFF));
        Atualizar(true);
    }

    // ------------------------------------------------------------------
    // Apps fixados
    // ------------------------------------------------------------------

    public void RecarregarFixados()
    {
        var cfg = Config.Carregar();
        if (!cfg.DockIniciado)
        {
            cfg.DockFixados = FixadosPadrao();
            cfg.DockIniciado = true;
            try { cfg.Salvar(); } catch (Exception ex) { Registro.Erro(ex); }
        }
        _fixados = cfg.DockFixados;
        Atualizar(true);
    }

    private List<ItemDock> FixadosPadrao()
    {
        string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        var lista = new List<ItemDock>
        {
            new() { Nome = "Explorador de Arquivos", Caminho = Path.Combine(windows, "explorer.exe") },
        };
        string edge = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),
                                   "Microsoft", "Edge", "Application", "msedge.exe");
        if (File.Exists(edge)) lista.Add(new() { Nome = "Microsoft Edge", Caminho = edge });
        lista.Add(new() { Nome = "Configurações", Caminho = "ms-settings:", Glifo = "" });
        lista.Add(new() { Nome = "Central de Personalização", Caminho = _exe, Argumentos = "--config", Glifo = "" });
        return lista;
    }

    private void Fixar(string nome, string caminho)
    {
        var cfg = Config.Carregar();
        if (cfg.DockFixados.Any(f => Igual(f.Caminho, caminho))) return;
        cfg.DockFixados.Add(new ItemDock { Nome = nome, Caminho = caminho });
        cfg.DockIniciado = true;
        try { cfg.Salvar(); } catch (Exception ex) { Registro.Erro(ex); }
        _fixados = cfg.DockFixados;
        Atualizar(true);
    }

    private void Desafixar(ItemDock item)
    {
        var cfg = Config.Carregar();
        cfg.DockFixados.RemoveAll(f => Igual(f.Caminho, item.Caminho) && f.Argumentos == item.Argumentos);
        try { cfg.Salvar(); } catch (Exception ex) { Registro.Erro(ex); }
        _fixados = cfg.DockFixados;
        Atualizar(true);
    }

    // ------------------------------------------------------------------
    // Arrastar para o dock
    // ------------------------------------------------------------------

    private Brush? _bordaNormal;

    private void Dock_DragEnter(object sender, DragEventArgs e)
    {
        bool aceita = ItensDoShell.PodeSoltar(e.Data);
        // Usa um efeito que quem arrasta permite (o menu Iniciar, por exemplo, não aceita "mover")
        e.Effects = !aceita ? DragDropEffects.None
                  : e.AllowedEffects.HasFlag(DragDropEffects.Link) ? DragDropEffects.Link
                  : e.AllowedEffects.HasFlag(DragDropEffects.Copy) ? DragDropEffects.Copy
                  : e.AllowedEffects;
        if (_bordaNormal == null && !_registrouArrasto)
        {
            _registrouArrasto = true;
            Diagnostico($"arrastando: aceita={aceita} efeitos={e.AllowedEffects} formatos={string.Join(", ", e.Data.GetFormats())}");
        }
        if (aceita && _bordaNormal == null)
        {
            _bordaNormal = Fundo.BorderBrush;
            Fundo.BorderBrush = _texto;          // destaca o dock enquanto arrasta
        }
        e.Handled = true;
    }

    private void Dock_DragLeave(object sender, DragEventArgs e)
    {
        RestaurarBorda();
        _registrouArrasto = false;
    }

    private bool _registrouArrasto;
    private AlvoDeSoltar? _alvo; // guardado para o Windows poder chamar enquanto o dock existir

    private void RestaurarBorda()
    {
        if (_bordaNormal == null) return;
        Fundo.BorderBrush = _bordaNormal;
        _bordaNormal = null;
    }

    /// <summary>Fixa os apps, atalhos, pastas ou arquivos soltos no dock, na posição em que caíram.</summary>
    private void Dock_Drop(object sender, DragEventArgs e)
    {
        RestaurarBorda();
        _registrouArrasto = false;
        e.Handled = true;
        FixarArrastados(ItensDoShell.LerArrastados(e.Data), Eixo(e.GetPosition(Itens)));
    }

    /// <summary>Fixa os itens soltos no dock, a partir da posição x (dentro da lista de itens).</summary>
    private void FixarArrastados(List<(string Caminho, string Nome)> itens, double x)
    {
        Diagnostico($"soltou {itens.Count} item(ns): {string.Join(" | ", itens.Select(i => i.Caminho))}");
        if (itens.Count == 0) return;

        int posicao = PosicaoDeSoltar(x);
        var cfg = Config.Carregar();
        foreach (var (caminho, nomeDoShell) in itens)
        {
            var (alvo, argumentos, nome) = Resolver(caminho);
            if (!string.IsNullOrWhiteSpace(nomeDoShell)) nome = nomeDoShell;
            if (cfg.DockFixados.Any(f => Igual(f.Caminho, alvo) && f.Argumentos == argumentos)) continue;
            cfg.DockFixados.Insert(Math.Clamp(posicao, 0, cfg.DockFixados.Count),
                new ItemDock { Nome = nome, Caminho = alvo, Argumentos = argumentos });
            posicao++;
        }
        cfg.DockIniciado = true;
        try { cfg.Salvar(); } catch (Exception ex) { Registro.Erro(ex); }
        _fixados = cfg.DockFixados;
        Atualizar(true);
    }

    // ------------------------------------------------------------------
    // Arrastar mesmo com privilégios diferentes
    // ------------------------------------------------------------------

    /// <summary>
    /// Se a ilha estiver como administrador, o Windows bloqueia o arrastar "moderno" (OLE) vindo
    /// de programas normais. Nesse caso o dock usa o jeito antigo (WM_DROPFILES), liberado de propósito.
    /// </summary>
    private void PrepararArrastar()
    {
        try
        {
            var hwnd = new WindowInteropHelper(this).Handle;
            bool elevado = App.EhAdministrador();
            foreach (uint mensagem in new uint[] { WM_DROPFILES, WM_COPYDATA, WM_COPYGLOBALDATA })
                ChangeWindowMessageFilterEx(hwnd, mensagem, MSGFLT_ALLOW, IntPtr.Zero);
            HwndSource.FromHwnd(hwnd)?.AddHook(Mensagens);
            if (elevado)
            {
                RevokeDragDrop(hwnd);
                DragAcceptFiles(hwnd, true);
                Diagnostico("dock aberto: administrador=True (usando WM_DROPFILES)");
                return;
            }

            // Registro próprio no Windows (não depende do WPF), com arquivos, atalhos e apps do Iniciar
            _alvo = new AlvoDeSoltar(
                entrou: () =>
                {
                    Diagnostico("arrastando sobre o dock");
                    if (_bordaNormal == null)
                    {
                        _bordaNormal = Fundo.BorderBrush;
                        Fundo.BorderBrush = _texto;
                    }
                    return true;
                },
                saiu: RestaurarBorda,
                soltou: (itens, x, y) =>
                {
                    var ponto = PointFromScreen(new Point(x, y));
                    FixarArrastados(itens.ToList(), Eixo(TranslatePoint(ponto, Itens)));
                });
            int resultado = _alvo.Registrar(hwnd);
            if (resultado != 0) DragAcceptFiles(hwnd, true); // reserva: arquivos pelo jeito antigo
            Diagnostico($"dock aberto: administrador=False, registro OLE=0x{resultado:X8}");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private IntPtr Mensagens(IntPtr hwnd, int mensagem, IntPtr wParam, IntPtr lParam, ref bool tratada)
    {
        if (mensagem != WM_DROPFILES) return IntPtr.Zero;
        tratada = true;
        try
        {
            var itens = new List<(string, string)>();
            uint quantidade = DragQueryFile(wParam, 0xFFFFFFFF, null, 0);
            for (uint i = 0; i < quantidade; i++)
            {
                var texto = new StringBuilder((int)DragQueryFile(wParam, i, null, 0) + 1);
                DragQueryFile(wParam, i, texto, (uint)texto.Capacity);
                string caminho = texto.ToString();
                itens.Add((caminho, Path.GetFileNameWithoutExtension(caminho)));
            }
            DragQueryPoint(wParam, out var ponto);
            var dip = PresentationSource.FromVisual(this)?.CompositionTarget?.TransformFromDevice.Transform(new Point(ponto.X, ponto.Y))
                      ?? new Point(ponto.X, ponto.Y);
            FixarArrastados(itens, Eixo(TranslatePoint(dip, Itens)));
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        finally
        {
            DragFinish(wParam);
        }
        return IntPtr.Zero;
    }

    private static void Diagnostico(string texto)
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            File.AppendAllText(Path.Combine(Config.Pasta, "dock.txt"), $"{DateTime.Now:HH:mm:ss}  {texto}{Environment.NewLine}");
        }
        catch
        {
            // diagnóstico não pode atrapalhar
        }
    }

    private const uint WM_DROPFILES = 0x0233, WM_COPYDATA = 0x004A, WM_COPYGLOBALDATA = 0x0049, MSGFLT_ALLOW = 1;

    [StructLayout(LayoutKind.Sequential)]
    private struct PONTO
    {
        public int X, Y;
    }

    [DllImport("user32.dll")]
    private static extern bool ChangeWindowMessageFilterEx(IntPtr hwnd, uint mensagem, uint acao, IntPtr info);

    [DllImport("ole32.dll")]
    private static extern int RevokeDragDrop(IntPtr hwnd);

    [DllImport("shell32.dll")]
    private static extern void DragAcceptFiles(IntPtr hwnd, bool aceitar);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern uint DragQueryFile(IntPtr soltura, uint indice, StringBuilder? arquivo, uint tamanho);

    [DllImport("shell32.dll")]
    private static extern bool DragQueryPoint(IntPtr soltura, out PONTO ponto);

    [DllImport("shell32.dll")]
    private static extern void DragFinish(IntPtr soltura);

    /// <summary>Em que posição entre os fixados o item caiu (pela posição do mouse).</summary>
    private int PosicaoDeSoltar(double x, FrameworkElement? ignorar = null)
    {
        // Itens[0] = Iniciar, Itens[1] = separador, depois os fixados na ordem.
        // "ignorar": o item sendo arrastado (a posição devolvida é na lista sem ele).
        int indice = 0;
        int total = _fixados.Count - (ignorar != null ? 1 : 0);
        for (int i = 2; i < Itens.Children.Count && indice < total; i++)
        {
            if (Itens.Children[i] is not FrameworkElement item) continue;
            if (item == ignorar) continue;
            // Posição "de layout" (sem contar os deslizes da animação), para não ficar tremendo
            double centro = Eixo(VisualTreeHelper.GetOffset(item)) + Comprimento(item) / 2;
            if (x < centro) return indice;
            indice++;
        }
        return total;
    }

    /// <summary>Atalhos (.lnk) viram o programa de verdade; o resto é fixado como está.</summary>
    private static (string Alvo, string Argumentos, string Nome) Resolver(string caminho)
    {
        string nome = Path.GetFileNameWithoutExtension(caminho);
        if (caminho.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase))
        {
            try
            {
                var tipo = Type.GetTypeFromProgID("WScript.Shell");
                if (tipo != null)
                {
                    dynamic shell = Activator.CreateInstance(tipo)!;
                    dynamic atalho = shell.CreateShortcut(caminho);
                    string alvo = atalho.TargetPath;
                    string argumentos = atalho.Arguments;
                    if (!string.IsNullOrWhiteSpace(alvo) && File.Exists(alvo))
                        return (alvo, argumentos ?? "", nome);
                }
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
            return (caminho, "", nome); // atalhos de apps da Store: abre o próprio atalho
        }

        if (caminho.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
            nome = JanelasAbertas.NomeDoApp(caminho);
        return (caminho, "", nome);
    }

    // ------------------------------------------------------------------
    // Montagem
    // ------------------------------------------------------------------

    private void Atualizar(bool forcar)
    {
        if (!IsLoaded) return;
        if (_reordenando) return; // não remonta no meio de um arrasto
        if (forcar) MontarWidgets(); // só refaz de verdade se a lista ou as cores mudaram

        var janelas = JanelasAbertas.Listar();
        var porCaminho = janelas
            .Where(j => j.Caminho.Length > 0 && !j.Caminho.EndsWith(HostDeAppsDaStore, StringComparison.OrdinalIgnoreCase))
            .GroupBy(j => j.Caminho, StringComparer.OrdinalIgnoreCase)
            .ToDictionary(g => g.Key, g => g.ToList(), StringComparer.OrdinalIgnoreCase);
        var appsDaStore = janelas.Where(j => j.Caminho.EndsWith(HostDeAppsDaStore, StringComparison.OrdinalIgnoreCase)).ToList();
        var abertosNaoFixados = porCaminho.Keys.Where(c => !_fixados.Any(f => Igual(f.Caminho, c))).ToList();

        // Só remonta quando algo mudou (não atrapalha a animação do mouse)
        string assinatura = string.Join("|", _fixados.Select(f => f.Caminho + f.Argumentos + (porCaminho.TryGetValue(f.Caminho, out var lista) ? "*" + lista.Count : "")))
                          + "#" + string.Join("|", abertosNaoFixados.Select(c => c + porCaminho[c].Count))
                          + "#" + string.Join("|", appsDaStore.Select(j => j.Hwnd.ToString() + j.Titulo));
        if (!forcar && assinatura == _assinatura) return;
        _assinatura = assinatura;

        Itens.Children.Clear();
        _elementosFixados.Clear();
        Itens.Children.Add(CriarBotaoIniciar());
        Itens.Children.Add(Separador());

        foreach (var fixado in _fixados)
        {
            bool aberto = porCaminho.ContainsKey(fixado.Caminho);
            var item = fixado;
            var elemento = CriarItem(
                fixado.Nome,
                string.IsNullOrEmpty(fixado.Glifo) ? JanelasAbertas.Icone(fixado.Caminho) : null,
                string.IsNullOrEmpty(fixado.Glifo) ? "" : fixado.Glifo,
                aberto,
                () => Clicar(item.Caminho, item.Argumentos),
                MenuDoItem(item.Nome, item.Caminho, item.Argumentos, aberto, fixadoComo: item),
                aberto ? porCaminho[fixado.Caminho].Count : 1);
            PermitirReordenar(elemento, item);
            _elementosFixados.Add(elemento);
            Itens.Children.Add(elemento);
        }

        if (abertosNaoFixados.Count > 0 || appsDaStore.Count > 0) Itens.Children.Add(Separador());

        foreach (var caminho in abertosNaoFixados)
        {
            string nome = JanelasAbertas.NomeDoApp(caminho);
            string c = caminho;
            Itens.Children.Add(CriarItem(nome, JanelasAbertas.Icone(c), "", true,
                () => Clicar(c, ""), MenuDoItem(nome, c, "", true, fixadoComo: null), porCaminho[c].Count));
        }

        foreach (var janela in appsDaStore)
        {
            var hwnd = janela.Hwnd;
            var menu = new ContextMenu();
            var fechar = new MenuItem { Header = "Fechar janela" };
            fechar.Click += (_, _) => JanelasAbertas.Fechar(hwnd);
            menu.Items.Add(fechar);
            Itens.Children.Add(CriarItem(janela.Titulo, null, "", true, () => AlternarJanela(hwnd), menu));
        }
    }

    private FrameworkElement CriarItem(string nome, ImageSource? icone, string glifo, bool aberto, Action clique, ContextMenu menu, int quantas = 1)
    {
        FrameworkElement conteudo = icone != null
            ? new Image { Source = icone, Width = 44, Height = 44 }
            : new Border
            {
                Width = 44,
                Height = 44,
                CornerRadius = new CornerRadius(11),
                Background = _ladrilho,
                Child = new TextBlock
                {
                    Text = glifo,
                    FontFamily = (FontFamily)FindResource("Icones"),
                    FontSize = 22,
                    Foreground = _texto,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center,
                },
            };

        var escala = new ScaleTransform(1, 1);
        var caixa = new Border
        {
            Width = 48,
            Height = 48,
            Child = conteudo,
            RenderTransform = escala,
            RenderTransformOrigin = OrigemDaEscala,
        };
        // Um pontinho por janela aberta (até 3), do lado da borda da tela
        var ponto = new StackPanel
        {
            Orientation = _emPe ? Orientation.Vertical : Orientation.Horizontal,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = _lado switch { "Esquerda" => new Thickness(0, 0, 3, 0), "Direita" => new Thickness(3, 0, 0, 0), _ => new Thickness(0, 3, 0, 0) },
            Visibility = aberto ? Visibility.Visible : Visibility.Hidden,
        };
        for (int i = 0; i < Math.Clamp(quantas, 1, 3); i++)
            ponto.Children.Add(new Elipse { Width = 4, Height = 4, Fill = _texto, Margin = new Thickness(1) });

        var item = new StackPanel
        {
            Orientation = _emPe ? Orientation.Horizontal : Orientation.Vertical,
            Margin = MargemDoItem,
            Background = Brushes.Transparent,
            Cursor = Cursors.Hand,
            ToolTip = quantas > 1 ? $"{nome} ({quantas} janelas)" : nome,
            ContextMenu = menu,
        };
        // O pontinho de "aberto" fica do lado da borda da tela
        if (_lado == "Esquerda") { item.Children.Add(ponto); item.Children.Add(caixa); }
        else { item.Children.Add(caixa); item.Children.Add(ponto); }

        item.MouseEnter += (_, _) => Ampliar(escala, 1.32);
        item.MouseLeave += (_, _) => Ampliar(escala, 1.0);
        item.MouseLeftButtonUp += (_, _) =>
        {
            Pulo(escala);
            clique();
        };
        return item;
    }

    // ------------------------------------------------------------------
    // Reordenar: arrastar um app fixado para o lado troca a posição
    // ------------------------------------------------------------------

    private readonly List<FrameworkElement> _elementosFixados = new();
    private FrameworkElement? _elementoArrastado;
    private Point _inicioArrasto;
    private bool _reordenando;
    private int _destinoAtual = -1;

    private void PermitirReordenar(FrameworkElement elemento, ItemDock item)
    {
        elemento.RenderTransform = new TranslateTransform();

        elemento.PreviewMouseLeftButtonDown += (_, e) =>
        {
            _elementoArrastado = elemento;
            _inicioArrasto = e.GetPosition(Itens);
            _reordenando = false;
            _destinoAtual = -1;
        };

        elemento.PreviewMouseMove += (_, e) =>
        {
            if (_elementoArrastado != elemento || e.LeftButton != MouseButtonState.Pressed) return;
            double x = Eixo(e.GetPosition(Itens));
            double deslocamento = x - Eixo(_inicioArrasto);

            if (!_reordenando)
            {
                if (Math.Abs(deslocamento) < 8) return; // ainda é um clique
                _reordenando = true;
                elemento.CaptureMouse();
                Panel.SetZIndex(elemento, 10);
                elemento.Opacity = 0.9;
            }

            // O app arrastado segue o mouse na hora (sem animação)
            if (elemento.RenderTransform is not TranslateTransform mover)
                elemento.RenderTransform = mover = new TranslateTransform();
            mover.BeginAnimation(EixoDoDeslize, null);
            if (_emPe) mover.Y = deslocamento; else mover.X = deslocamento;

            // Os outros deslizam para abrir espaço onde ele vai cair
            int destino = PosicaoDeSoltar(x, elemento);
            if (destino != _destinoAtual)
            {
                _destinoAtual = destino;
                AbrirEspaco(elemento, destino);
            }
        };

        elemento.PreviewMouseLeftButtonUp += (_, e) =>
        {
            if (_elementoArrastado != elemento) return;
            bool moveu = _reordenando;
            double x = Eixo(e.GetPosition(Itens));
            _elementoArrastado = null;
            if (!moveu) return; // foi um clique normal

            e.Handled = true; // não abre o app ao soltar
            _reordenando = false;
            elemento.ReleaseMouseCapture();

            // Desliza até a vaga nova e só então salva e remonta o dock
            int destino = PosicaoDeSoltar(x, elemento);
            int origem = _elementosFixados.IndexOf(elemento);
            double vaga = Largura(elemento);
            var animacao = Animacao((destino - origem) * vaga, 160);
            animacao.Completed += (_, _) => MoverFixado(item, destino);
            if (elemento.RenderTransform is TranslateTransform deslize) deslize.BeginAnimation(EixoDoDeslize, animacao);
            else MoverFixado(item, destino);
            elemento.Opacity = 1;
        };

        elemento.LostMouseCapture += (_, _) =>
        {
            if (!_reordenando || _elementoArrastado != elemento) return;
            _reordenando = false;
            _elementoArrastado = null;
            Atualizar(true); // arrasto cancelado: volta como estava
        };
    }

    /// <summary>Empurra os vizinhos para a esquerda ou direita, deixando a vaga do "destino" livre.</summary>
    private void AbrirEspaco(FrameworkElement arrastado, int destino)
    {
        int origem = _elementosFixados.IndexOf(arrastado);
        double vaga = Largura(arrastado);
        for (int i = 0; i < _elementosFixados.Count; i++)
        {
            var vizinho = _elementosFixados[i];
            if (vizinho == arrastado) continue;
            double alvo = 0;
            if (i < origem && i >= destino) alvo = vaga;        // estava antes: vai para a direita
            else if (i > origem && i <= destino) alvo = -vaga;  // estava depois: vai para a esquerda
            if (vizinho.RenderTransform is TranslateTransform mover)
                mover.BeginAnimation(EixoDoDeslize, Animacao(alvo, 180));
        }
    }

    private double Largura(FrameworkElement elemento) => _emPe
        ? elemento.ActualHeight + elemento.Margin.Top + elemento.Margin.Bottom
        : elemento.ActualWidth + elemento.Margin.Left + elemento.Margin.Right;

    private static DoubleAnimation Animacao(double alvo, int milissegundos)
    {
        var animacao = new DoubleAnimation(alvo, TimeSpan.FromMilliseconds(milissegundos))
        {
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut },
        };
        Timeline.SetDesiredFrameRate(animacao, 60);
        return animacao;
    }

    // ------------------------------------------------------------------
    // Dock escondido: aparece ao encostar o mouse na borda da tela
    // ------------------------------------------------------------------

    private void VigiarBorda()
    {
        if (!GetCursorPos(out var c)) return;
        var hwnd = new WindowInteropHelper(this).Handle;
        if (!NativeMethods.GetWindowRect(hwnd, out var r)) return;

        bool naFaixa = _emPe ? c.Y >= r.Top && c.Y <= r.Bottom : c.X >= r.Left && c.X <= r.Right;
        bool naBorda = naFaixa && _lado switch
        {
            "Esquerda" => c.X <= r.Left + 1,
            "Direita" => c.X >= r.Right - 2,
            _ => c.Y >= r.Bottom - 2,
        };
        bool dentro = c.X >= r.Left && c.X <= r.Right && c.Y >= r.Top && c.Y <= r.Bottom;
        bool visivel = Fundo.Visibility == Visibility.Visible;

        if (naBorda && !visivel)
        {
            _foraHa = 0;
            Fundo.Visibility = Visibility.Visible;
            var aparecer = new DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(140));
            Timeline.SetDesiredFrameRate(aparecer, 60);
            Fundo.BeginAnimation(OpacityProperty, aparecer);
        }
        else if (visivel)
        {
            if (dentro || _reordenando) _foraHa = 0;
            else if (++_foraHa >= 5) Fundo.Visibility = Visibility.Hidden; // ~0,6 s fora
        }
    }

    [DllImport("user32.dll")]
    private static extern bool GetCursorPos(out PONTO ponto);

    private void MoverFixado(ItemDock item, int destino)
    {
        var cfg = Config.Carregar();
        int origem = cfg.DockFixados.FindIndex(f => Igual(f.Caminho, item.Caminho) && f.Argumentos == item.Argumentos);
        if (origem >= 0)
        {
            var movido = cfg.DockFixados[origem];
            cfg.DockFixados.RemoveAt(origem);
            cfg.DockFixados.Insert(Math.Clamp(destino, 0, cfg.DockFixados.Count), movido);
            try { cfg.Salvar(); } catch (Exception ex) { Registro.Erro(ex); }
            _fixados = cfg.DockFixados;
        }
        Atualizar(true);
    }

    private FrameworkElement CriarBotaoIniciar()
    {
        var grade = new Grid { Width = 20, Height = 20, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        grade.ColumnDefinitions.Add(new ColumnDefinition());
        grade.ColumnDefinitions.Add(new ColumnDefinition());
        grade.RowDefinitions.Add(new RowDefinition());
        grade.RowDefinitions.Add(new RowDefinition());
        for (int i = 0; i < 4; i++)
        {
            var quadrado = new Retangulo { RadiusX = 2, RadiusY = 2, Fill = _texto, Margin = new Thickness(1.5) };
            Grid.SetRow(quadrado, i / 2);
            Grid.SetColumn(quadrado, i % 2);
            grade.Children.Add(quadrado);
        }

        var escala = new ScaleTransform(1, 1);
        var caixa = new Border
        {
            Width = 48,
            Height = 48,
            CornerRadius = new CornerRadius(12),
            Background = _ladrilho,
            Child = grade,
            RenderTransform = escala,
            RenderTransformOrigin = OrigemDaEscala,
        };
        var item = new StackPanel
        {
            Orientation = _emPe ? Orientation.Horizontal : Orientation.Vertical,
            Margin = MargemDoItem, Background = Brushes.Transparent, Cursor = Cursors.Hand, ToolTip = "Iniciar",
        };
        var folga = new Border { Width = _emPe ? 7 : 0, Height = _emPe ? 0 : 7 }; // lugar do pontinho
        if (_lado == "Esquerda") { item.Children.Add(folga); item.Children.Add(caixa); }
        else { item.Children.Add(caixa); item.Children.Add(folga); }
        item.MouseEnter += (_, _) => Ampliar(escala, 1.32);
        item.MouseLeave += (_, _) => Ampliar(escala, 1.0);
        item.MouseLeftButtonUp += (_, _) => (_abrirLancador ?? Teclado.AbrirIniciar)();
        return item;
    }

    private FrameworkElement Separador() => new Border
    {
        Width = _emPe ? 40 : 1,
        Height = _emPe ? 1 : 40,
        Margin = _emPe ? new Thickness(4, 6, 4, 6) : new Thickness(6, 0, 6, 10),
        Background = _texto,
        Opacity = 0.25,
        VerticalAlignment = VerticalAlignment.Center,
        HorizontalAlignment = HorizontalAlignment.Center,
    };

    private ContextMenu MenuDoItem(string nome, string caminho, string argumentos, bool aberto, ItemDock? fixadoComo)
    {
        var menu = new ContextMenu();

        var abrir = new MenuItem { Header = "Abrir nova janela" };
        abrir.Click += (_, _) => Abrir(caminho, argumentos);
        menu.Items.Add(abrir);

        if (fixadoComo != null)
        {
            var desafixar = new MenuItem { Header = "Desafixar do dock" };
            desafixar.Click += (_, _) => Desafixar(fixadoComo);
            menu.Items.Add(desafixar);
        }
        else if (caminho.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
        {
            var fixar = new MenuItem { Header = "Fixar no dock" };
            fixar.Click += (_, _) => Fixar(nome, caminho);
            menu.Items.Add(fixar);
        }

        if (aberto)
        {
            menu.Items.Add(new Separator());
            var fechar = new MenuItem { Header = "Fechar" };
            fechar.Click += (_, _) =>
            {
                foreach (var j in JanelasAbertas.Listar().Where(j => Igual(j.Caminho, caminho)))
                    JanelasAbertas.Fechar(j.Hwnd);
            };
            menu.Items.Add(fechar);
        }
        return menu;
    }

    // ------------------------------------------------------------------
    // Ações
    // ------------------------------------------------------------------

    /// <summary>Abre o app, ou alterna/minimiza a janela dele se já estiver aberto.</summary>
    private void Clicar(string caminho, string argumentos)
    {
        var abertas = JanelasAbertas.Listar().Where(j => Igual(j.Caminho, caminho)).ToList();
        if (abertas.Count == 0)
        {
            Abrir(caminho, argumentos);
            return;
        }

        var frente = NativeMethods.GetForegroundWindow();
        if (abertas.Count == 1)
        {
            if (abertas[0].Hwnd == frente) JanelasAbertas.Minimizar(abertas[0].Hwnd);
            else JanelasAbertas.Ativar(abertas[0].Hwnd);
            return;
        }

        // Várias janelas do mesmo app: mostra a lista para escolher
        var lista = new ContextMenu { Placement = System.Windows.Controls.Primitives.PlacementMode.MousePoint };
        foreach (var janela in abertas)
        {
            var hwnd = janela.Hwnd;
            string titulo = string.IsNullOrWhiteSpace(janela.Titulo) ? "(sem título)" : janela.Titulo;
            if (titulo.Length > 60) titulo = titulo[..57] + "...";
            var opcao = new MenuItem
            {
                Header = titulo.Replace("_", "__"), // "_" sozinho vira atalho de teclado no menu
                FontWeight = hwnd == frente ? FontWeights.SemiBold : FontWeights.Normal,
            };
            opcao.Click += (_, _) => JanelasAbertas.Ativar(hwnd);
            lista.Items.Add(opcao);
        }
        lista.Items.Add(new Separator());
        var nova = new MenuItem { Header = "Abrir nova janela" };
        nova.Click += (_, _) => Abrir(caminho, argumentos);
        lista.Items.Add(nova);
        lista.IsOpen = true;
    }

    private static void AlternarJanela(IntPtr hwnd)
    {
        if (NativeMethods.GetForegroundWindow() == hwnd) JanelasAbertas.Minimizar(hwnd);
        else JanelasAbertas.Ativar(hwnd);
    }

    private static void Abrir(string caminho, string argumentos)
    {
        try
        {
            Process.Start(new ProcessStartInfo(caminho, argumentos) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private static bool Igual(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

    private static void Ampliar(ScaleTransform escala, double alvo)
    {
        var animacao = new DoubleAnimation(alvo, TimeSpan.FromMilliseconds(170))
        {
            EasingFunction = new QuadraticEase { EasingMode = EasingMode.EaseOut },
        };
        Timeline.SetDesiredFrameRate(animacao, 60);
        escala.BeginAnimation(ScaleTransform.ScaleXProperty, animacao);
        escala.BeginAnimation(ScaleTransform.ScaleYProperty, animacao);
    }

    /// <summary>Pulinho ao clicar.</summary>
    private static void Pulo(ScaleTransform escala)
    {
        var animacao = new DoubleAnimation(1.32, 1.15, TimeSpan.FromMilliseconds(120)) { AutoReverse = true };
        escala.BeginAnimation(ScaleTransform.ScaleYProperty, animacao);
    }
}
