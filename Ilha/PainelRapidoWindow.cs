using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Shell;

namespace Ilha;

/// <summary>
/// Painelzinho de jogos e desempenho: abre ao clicar no ícone de controle das barras
/// (ou em "Jogos" nos menus) e tem chaves de ligar/desligar, sem precisar abrir a Central.
/// Só existe enquanto está aberto.
/// </summary>
internal sealed class PainelRapidoWindow : Window
{
    private const string PlanoAlto = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
    private const string PlanoEquilibrado = "381b4222-f693-41f8-9e2b-6f3c8a2a5fd5";
    private const double Largura = 300;

    private static PainelRapidoWindow? _aberto;
    private static DateTime _fechouEm;

    private readonly Brush _texto, _sutil, _acento, _trilho, _cartao;
    private readonly DispatcherTimer _vigia = new() { Interval = TimeSpan.FromMilliseconds(100) };
    private readonly List<(Border Botao, string Valor)> _rastros = new();
    private bool _fechando;

    /// <summary>Abre o painel perto do mouse; se já estiver aberto, fecha.</summary>
    public static void Alternar()
    {
        if (_aberto != null) { _aberto.FecharUmaVez(); return; }
        if ((DateTime.UtcNow - _fechouEm).TotalMilliseconds < 250) return; // o clique que acabou de fechar
        try
        {
            _aberto = new PainelRapidoWindow();
            _aberto.Closed += (_, _) =>
            {
                _aberto = null;
                _fechouEm = DateTime.UtcNow;
            };
            _aberto.Show();
        }
        catch (Exception ex)
        {
            _aberto = null;
            Registro.Erro(ex);
        }
    }

    private PainelRapidoWindow()
    {
        var cfg = Config.Carregar();
        var paleta = cfg.EstiloIlha == "Sistema" ? Paletas.Obter(cfg.PaletaAtiva) : null;
        bool claro = paleta?.Claro ?? SistemaVisual.ModoClaroAtivo;
        Color fundo = paleta != null ? SistemaVisual.ParaCor(paleta.Fundo) : claro ? Color.FromRgb(0xF5, 0xF5, 0xF7) : Color.FromRgb(0x1E, 0x1E, 0x21);
        Color texto = paleta != null ? SistemaVisual.ParaCor(paleta.Texto) : claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White;
        Color acento = paleta != null ? SistemaVisual.ParaCor(paleta.Acento) : SistemaVisual.LerCorDestaque() ?? SystemParameters.WindowGlassColor;
        acento.A = 0xFF;
        _texto = Pincel(texto);
        _sutil = Pincel(Color.FromArgb(0x99, texto.R, texto.G, texto.B));
        _acento = Pincel(acento);
        _trilho = Pincel(Color.FromArgb(0x40, texto.R, texto.G, texto.B));
        _cartao = Pincel(Color.FromArgb(0x14, texto.R, texto.G, texto.B));

        Title = "Jogos e desempenho";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        Topmost = true;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI");
        FontSize = 13;
        Foreground = _texto;
        Width = Largura;
        SizeToContent = SizeToContent.Height;
        UseLayoutRounding = true;

        Content = new Border
        {
            Background = Pincel(Color.FromArgb(0xF7, fundo.R, fundo.G, fundo.B)),
            BorderBrush = Pincel(Color.FromArgb(0x30, texto.R, texto.G, texto.B)), BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(14), Padding = new Thickness(14),
            Child = Montar(cfg),
        };

        Loaded += (_, _) => Posicionar();
        ContentRendered += (_, _) => Activate();
        Deactivated += (_, _) => FecharUmaVez();
        Closing += (_, _) => _fechando = true;
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape) FecharUmaVez();
        };

        // Clique fora fecha, mesmo se o Windows não tiver dado o foco ao painel
        bool soltou = false;
        _vigia.Tick += (_, _) =>
        {
            bool apertado = (GetAsyncKeyState(0x01) & 0x8000) != 0 || (GetAsyncKeyState(0x02) & 0x8000) != 0;
            if (!apertado) { soltou = true; return; }
            if (!soltou || !Janelas.GetCursorPos(out var p)) return;
            if (WindowFromPoint(p) != new WindowInteropHelper(this).Handle) FecharUmaVez();
        };
        _vigia.Start();
        Closed += (_, _) => _vigia.Stop();
    }

    private void FecharUmaVez()
    {
        if (_fechando) return;
        _fechando = true;
        Close();
    }

    /// <summary>Perto do mouse: embaixo dele se o clique foi no topo da tela, em cima se foi embaixo.</summary>
    private void Posicionar()
    {
        double escala = VisualTreeHelper.GetDpi(this).DpiScaleX;
        if (escala <= 0) escala = 1;
        Janelas.GetCursorPos(out var mouse);
        double x = mouse.X / escala, y = mouse.Y / escala;
        var area = SystemParameters.WorkArea;
        Left = Math.Clamp(x - Largura / 2, area.Left + 8, Math.Max(area.Left + 8, area.Right - Largura - 8));
        double topo = y < area.Top + area.Height / 2 ? y + 16 : y - ActualHeight - 16;
        Top = Math.Clamp(topo, area.Top + 8, Math.Max(area.Top + 8, area.Bottom - ActualHeight - 8));
    }

    // ------------------------------------------------------------------
    // Montagem
    // ------------------------------------------------------------------

    private UIElement Montar(Config cfg)
    {
        var tudo = new StackPanel();
        tudo.Children.Add(new TextBlock { Text = "Jogos e desempenho", FontWeight = FontWeights.SemiBold, FontSize = 15, Margin = new Thickness(2, 0, 0, 10) });

        tudo.Children.Add(Chave("Modo jogo automático", "Alto desempenho sozinho em tela cheia", cfg.ModoJogoAuto,
            ligado => Mudar(c => c.ModoJogoAuto = ligado)));

        var alto = Chave("Alto desempenho agora", "Plano de energia no máximo", false,
            ligado => Rodar("powercfg", "/setactive " + (ligado ? PlanoAlto : PlanoEquilibrado)), out var marcarAlto);
        tudo.Children.Add(alto);
        _ = LerPlanoAsync(marcarAlto);

        tudo.Children.Add(Chave("Modo leve", "Sem rastro nem animações contínuas", cfg.ModoLeve,
            ligado => Mudar(c => c.ModoLeve = ligado)));

        // Rastro do mouse: quatro botões, um marcado
        tudo.Children.Add(new TextBlock { Text = "Rastro do mouse", Margin = new Thickness(2, 10, 0, 6) });
        var rastros = new Grid();
        int coluna = 0;
        foreach (var (valor, nome) in new[] { ("Nenhum", "Não"), ("Cometa", "Cometa"), ("Faiscas", "Faíscas"), ("Bolhas", "Bolhas") })
        {
            rastros.ColumnDefinitions.Add(new ColumnDefinition());
            var botao = new Border
            {
                CornerRadius = new CornerRadius(8), Padding = new Thickness(0, 7, 0, 7), Margin = new Thickness(2, 0, 2, 0), Cursor = Cursors.Hand,
                Child = new TextBlock { Text = nome, HorizontalAlignment = HorizontalAlignment.Center, FontSize = 12 },
            };
            botao.MouseLeftButtonUp += (_, _) =>
            {
                Mudar(c => c.RastroMouse = valor);
                MarcarRastro(valor);
            };
            Grid.SetColumn(botao, coluna++);
            rastros.Children.Add(botao);
            _rastros.Add((botao, valor));
        }
        MarcarRastro(cfg.RastroMouse);
        tudo.Children.Add(rastros);

        // Atalhos
        var atalhos = new Grid { Margin = new Thickness(0, 12, 0, 0) };
        atalhos.ColumnDefinitions.Add(new ColumnDefinition());
        atalhos.ColumnDefinitions.Add(new ColumnDefinition());
        var tarefas = Botao("", "Gerenciador de Tarefas", () => { FecharUmaVez(); Atalhos.GerenciadorDeTarefas(); });
        var mais = Botao("", "Mais opções", () => { FecharUmaVez(); Atalhos.Central("jogos"); });
        Grid.SetColumn(mais, 1);
        atalhos.Children.Add(tarefas);
        atalhos.Children.Add(mais);
        tudo.Children.Add(atalhos);
        return tudo;
    }

    private void MarcarRastro(string valor)
    {
        foreach (var (botao, dele) in _rastros)
        {
            bool marcado = dele == valor;
            botao.Background = marcado ? _acento : _cartao;
            if (botao.Child is TextBlock t) t.Foreground = marcado ? Brushes.White : _texto;
        }
    }

    private FrameworkElement Chave(string titulo, string detalhe, bool ligado, Action<bool> aoMudar) =>
        Chave(titulo, detalhe, ligado, aoMudar, out _);

    /// <summary>Uma linha com texto e uma chave de ligar/desligar. "marcar" muda a chave sem disparar a ação.</summary>
    private FrameworkElement Chave(string titulo, string detalhe, bool ligado, Action<bool> aoMudar, out Action<bool> marcar)
    {
        var bolinha = new Border { Width = 16, Height = 16, CornerRadius = new CornerRadius(8), Background = Brushes.White, VerticalAlignment = VerticalAlignment.Center };
        var trilho = new Border { Width = 40, Height = 22, CornerRadius = new CornerRadius(11), Child = bolinha, VerticalAlignment = VerticalAlignment.Center };
        bool estado = ligado;
        void Pintar()
        {
            trilho.Background = estado ? _acento : _trilho;
            bolinha.HorizontalAlignment = estado ? HorizontalAlignment.Right : HorizontalAlignment.Left;
            bolinha.Margin = new Thickness(3, 0, 3, 0);
        }
        Pintar();
        marcar = valor => { estado = valor; Pintar(); };

        var textos = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        textos.Children.Add(new TextBlock { Text = titulo });
        textos.Children.Add(new TextBlock { Text = detalhe, FontSize = 11, Foreground = _sutil, TextTrimming = TextTrimming.CharacterEllipsis });

        var linha = new DockPanel { LastChildFill = true };
        DockPanel.SetDock(trilho, Dock.Right);
        linha.Children.Add(trilho);
        linha.Children.Add(textos);

        var cartao = new Border
        {
            Background = _cartao, CornerRadius = new CornerRadius(10), Padding = new Thickness(12, 8, 10, 8),
            Margin = new Thickness(0, 0, 0, 6), Child = linha, Cursor = Cursors.Hand,
        };
        cartao.MouseLeftButtonUp += (_, _) =>
        {
            estado = !estado;
            Pintar();
            aoMudar(estado);
        };
        return cartao;
    }

    private FrameworkElement Botao(string glifo, string texto, Action acao)
    {
        var conteudo = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        conteudo.Children.Add(new TextBlock { Text = glifo, FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = 13, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 6, 0) });
        conteudo.Children.Add(new TextBlock { Text = texto, FontSize = 12, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
        var botao = new Border
        {
            Background = _cartao, CornerRadius = new CornerRadius(8), Padding = new Thickness(6, 8, 6, 8), Margin = new Thickness(2, 0, 2, 0),
            Child = conteudo, Cursor = Cursors.Hand, ToolTip = texto,
        };
        botao.MouseEnter += (_, _) => botao.Background = _trilho;
        botao.MouseLeave += (_, _) => botao.Background = _cartao;
        botao.MouseLeftButtonUp += (_, _) => acao();
        return botao;
    }

    // ------------------------------------------------------------------
    // Ações
    // ------------------------------------------------------------------

    /// <summary>Lê a configuração do disco, muda e grava; a ilha percebe o arquivo e se atualiza.</summary>
    private static void Mudar(Action<Config> mudanca)
    {
        try
        {
            var cfg = Config.Carregar();
            mudanca(cfg);
            cfg.Salvar();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static async Task LerPlanoAsync(Action<bool> marcar)
    {
        try
        {
            string saida = await Task.Run(() =>
            {
                using var p = Process.Start(new ProcessStartInfo("powercfg", "/getactivescheme")
                { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true });
                if (p == null) return "";
                string texto = p.StandardOutput.ReadToEnd();
                p.WaitForExit(2000);
                return texto;
            });
            marcar(saida.Contains(PlanoAlto, StringComparison.OrdinalIgnoreCase));
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static void Rodar(string programa, string argumentos)
    {
        try
        {
            Process.Start(new ProcessStartInfo(programa, argumentos) { UseShellExecute = false, CreateNoWindow = true })?.Dispose();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static Brush Pincel(Color cor)
    {
        var pincel = new SolidColorBrush(cor);
        pincel.Freeze();
        return pincel;
    }

    [DllImport("user32.dll")] private static extern short GetAsyncKeyState(int tecla);
    [DllImport("user32.dll")] private static extern IntPtr WindowFromPoint(Janelas.PONTO ponto);
}
