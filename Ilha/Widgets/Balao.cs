using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Shell;

namespace Ilha.Widgets;

/// <summary>
/// Janelinha que abre ao clicar num widget do dock (lista de tarefas, calendário, downloads...).
/// Aparece perto do mouse, usa as cores do tema e fecha com clique fora ou Esc.
/// Só existe enquanto está aberta.
/// </summary>
internal sealed class Balao : Window
{
    private static Balao? _aberto;
    private static string _chaveAberta = "";
    private static DateTime _fechouEm;
    private static string _chaveFechada = "";

    private readonly DispatcherTimer _vigia = new() { Interval = TimeSpan.FromMilliseconds(100) };
    private bool _fechando;

    public Brush Texto { get; }
    public Brush Sutil { get; }
    public Brush Acento { get; }
    public Brush Cartao { get; }

    /// <summary>Abre o balão; se o mesmo já estiver aberto, fecha.</summary>
    public static void Alternar(string chave, double largura, Func<Balao, FrameworkElement> conteudo)
    {
        if (_aberto != null)
        {
            bool mesmo = _chaveAberta == chave;
            _aberto.Fechar();
            if (mesmo) return;
        }
        else if (_chaveFechada == chave && (DateTime.UtcNow - _fechouEm).TotalMilliseconds < 250)
        {
            return; // o clique que acabou de fechar
        }

        try
        {
            var balao = new Balao(largura);
            ((Border)balao.Content).Child = conteudo(balao);
            balao.Closed += (_, _) =>
            {
                if (ReferenceEquals(_aberto, balao)) _aberto = null;
                _chaveFechada = chave;
                _fechouEm = DateTime.UtcNow;
            };
            _aberto = balao;
            _chaveAberta = chave;
            balao.Show();
        }
        catch (Exception ex)
        {
            _aberto = null;
            Registro.Erro(ex);
        }
    }

    private Balao(double largura)
    {
        var cfg = Config.Carregar();
        var paleta = cfg.EstiloIlha == "Sistema" ? Paletas.Obter(cfg.PaletaAtiva) : null;
        bool claro = paleta?.Claro ?? SistemaVisual.ModoClaroAtivo;
        Color fundo = paleta != null ? SistemaVisual.ParaCor(paleta.Fundo) : claro ? Color.FromRgb(0xF5, 0xF5, 0xF7) : Color.FromRgb(0x1E, 0x1E, 0x21);
        Color texto = paleta != null ? SistemaVisual.ParaCor(paleta.Texto) : claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White;
        Color acento = paleta != null ? SistemaVisual.ParaCor(paleta.Acento) : SistemaVisual.LerCorDestaque() ?? SystemParameters.WindowGlassColor;
        acento.A = 0xFF;
        Texto = Pincel(texto);
        Sutil = Pincel(Color.FromArgb(0x99, texto.R, texto.G, texto.B));
        Acento = Pincel(acento);
        Cartao = Pincel(Color.FromArgb(0x14, texto.R, texto.G, texto.B));

        Title = "Widget";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        Topmost = true;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI");
        FontSize = 13;
        Foreground = Texto;
        Width = largura;
        SizeToContent = SizeToContent.Height;
        UseLayoutRounding = true;

        Content = new Border
        {
            Background = Pincel(Color.FromArgb(0xF7, fundo.R, fundo.G, fundo.B)),
            BorderBrush = Pincel(Color.FromArgb(0x30, texto.R, texto.G, texto.B)), BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(14), Padding = new Thickness(14),
        };

        Loaded += (_, _) => Posicionar();
        ContentRendered += (_, _) =>
        {
            JanelasAbertas.TrazerParaFrente(new WindowInteropHelper(this).Handle); // para aceitar digitação
            Activate();
        };
        Deactivated += (_, _) => Fechar();
        Closing += (_, _) => _fechando = true;
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape) Fechar();
        };

        // Clique fora fecha, mesmo se o Windows não tiver dado o foco ao balão
        bool soltou = false;
        _vigia.Tick += (_, _) =>
        {
            bool apertado = (GetAsyncKeyState(0x01) & 0x8000) != 0 || (GetAsyncKeyState(0x02) & 0x8000) != 0;
            if (!apertado) { soltou = true; return; }
            if (!soltou || !Janelas.GetCursorPos(out var p)) return;
            IntPtr alvo = WindowFromPoint(p);
            if (alvo == new WindowInteropHelper(this).Handle) return;
            if (HwndSource.FromHwnd(alvo)?.RootVisual?.GetType().Name == "PopupRoot") return; // menus e listas do próprio balão
            Fechar();
        };
        _vigia.Start();
        Closed += (_, _) => _vigia.Stop();
    }

    public void Fechar()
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
        Left = Math.Clamp(x - Width / 2, area.Left + 8, Math.Max(area.Left + 8, area.Right - Width - 8));
        double topo = y < area.Top + area.Height / 2 ? y + 18 : y - ActualHeight - 18;
        Top = Math.Clamp(topo, area.Top + 8, Math.Max(area.Top + 8, area.Bottom - ActualHeight - 8));
    }

    // ---------------- peças prontas para o conteúdo ----------------

    public TextBlock Titulo(string texto) =>
        new() { Text = texto, FontWeight = FontWeights.SemiBold, FontSize = 15, Margin = new Thickness(2, 0, 0, 10) };

    /// <summary>Uma linha clicável com realce ao passar o mouse.</summary>
    public Border Linha(FrameworkElement conteudo, Action acao)
    {
        var linha = new Border
        {
            Child = conteudo, Padding = new Thickness(10, 7, 10, 7), CornerRadius = new CornerRadius(8),
            Background = Brushes.Transparent, Cursor = Cursors.Hand, Margin = new Thickness(0, 0, 0, 2),
        };
        linha.MouseEnter += (_, _) => linha.Background = Cartao;
        linha.MouseLeave += (_, _) => linha.Background = Brushes.Transparent;
        linha.MouseLeftButtonUp += (_, _) => acao();
        return linha;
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
