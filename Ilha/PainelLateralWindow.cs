using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Servicos;
using Ilha.Shell;

namespace Ilha;

/// <summary>
/// Painel lateral (estilo Painel): relógio, calendário, uso do PC e um bloco de notas,
/// sempre à vista na direita da tela. Reserva o espaço dele, como uma barra do sistema.
/// Atualiza uma vez por segundo (relógio) e a cada 3 segundos (uso do PC).
/// </summary>
public sealed class PainelLateralWindow : Window
{
    private const double Largura = 270;

    private readonly AppBar _barra;
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly DesempenhoService _desempenho = new();
    private readonly CultureInfo _ptBr = new("pt-BR");
    private readonly TextBlock _hora = new() { FontSize = 46, FontWeight = FontWeights.SemiBold };
    private readonly TextBlock _data = new() { FontSize = 14, Opacity = 0.75, Margin = new Thickness(2, 0, 0, 0) };
    private readonly TextBlock _mes = new() { FontSize = 14, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 0, 0, 8) };
    private readonly UniformGrid _dias = new() { Columns = 7 };
    private readonly Border _barraCpu = new() { Height = 6, CornerRadius = new CornerRadius(3), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly Border _barraRam = new() { Height = 6, CornerRadius = new CornerRadius(3), HorizontalAlignment = HorizontalAlignment.Left };
    private readonly TextBlock _txtCpu = new() { FontSize = 12, Opacity = 0.8 };
    private readonly TextBlock _txtRam = new() { FontSize = 12, Opacity = 0.8 };
    private readonly TextBox _notas = new();
    private readonly Border _fundo = new() { CornerRadius = new CornerRadius(18), Margin = new Thickness(6, 8, 8, 8), Padding = new Thickness(18) };
    private readonly List<Border> _cartoes = new();
    private Brush _acento = new SolidColorBrush(Color.FromRgb(0x0A, 0x84, 0xFF));
    private DateTime _diaMostrado;
    private int _ciclos;

    private static string ArquivoDeNotas => Path.Combine(Config.Pasta, "notas.txt");

    public PainelLateralWindow(Func<int> monitor)
    {
        Title = "Painel";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        Width = Largura;
        Height = 600;
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI");
        UseLayoutRounding = true;

        Content = Montar();
        AplicarTema(false, Color.FromRgb(0x0A, 0x84, 0xFF), null);
        _barra = new AppBar(this, AppBar.BordaDireita, Largura, 0, monitor);

        SourceInitialized += (_, _) =>
        {
            // Fora do Alt+Tab (mas pode receber o teclado, para as notas)
            var hwnd = new WindowInteropHelper(this).Handle;
            long estilo = NativeMethods.GetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
            NativeMethods.SetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE, new IntPtr(estilo | NativeMethods.WS_EX_TOOLWINDOW));
            _barra.Registrar();
        };
        Loaded += (_, _) =>
        {
            try { if (File.Exists(ArquivoDeNotas)) _notas.Text = File.ReadAllText(ArquivoDeNotas); }
            catch (Exception ex) { Registro.Erro(ex); }
            Atualizar();
            _relogio.Start();
        };
        _relogio.Tick += (_, _) => Atualizar();
        _notas.LostKeyboardFocus += (_, _) => SalvarNotas();
        Closed += (_, _) =>
        {
            _relogio.Stop();
            SalvarNotas();
            _desempenho.Dispose();
            _barra.Dispose();
        };
    }

    public void Reposicionar() => _barra.Posicionar();

    public void AplicarTema(bool claro, Color acento, Paleta? paleta)
    {
        Color fundo = paleta != null ? SistemaVisual.ParaCor(paleta.Fundo) : claro ? Color.FromRgb(0xF5, 0xF5, 0xF7) : Color.FromRgb(0x16, 0x16, 0x18);
        Color texto = paleta != null ? SistemaVisual.ParaCor(paleta.Texto) : claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White;
        _fundo.Background = new SolidColorBrush(Color.FromArgb(0xE6, fundo.R, fundo.G, fundo.B));
        Foreground = new SolidColorBrush(texto);
        _acento = new SolidColorBrush(acento);
        _barraCpu.Background = _acento;
        _barraRam.Background = _acento;
        var cartao = new SolidColorBrush(Color.FromArgb(0x1A, texto.R, texto.G, texto.B));
        foreach (var c in _cartoes) c.Background = cartao;
        _notas.Foreground = Foreground;
        _notas.CaretBrush = Foreground;
        foreach (var t in new[] { _hora, _data, _mes, _txtCpu, _txtRam }) t.Foreground = Foreground;
        _diaMostrado = default; // refaz o calendário com as cores novas
        if (IsLoaded) Atualizar();
    }

    // ------------------------------------------------------------------

    private UIElement Montar()
    {
        var pilha = new DockPanel { LastChildFill = true };

        var topo = new StackPanel { Margin = new Thickness(0, 0, 0, 14) };
        topo.Children.Add(_hora);
        topo.Children.Add(_data);
        DockPanel.SetDock(topo, Dock.Top);
        pilha.Children.Add(topo);

        // Calendário
        var calendario = new StackPanel();
        calendario.Children.Add(_mes);
        var semana = new UniformGrid { Columns = 7, Margin = new Thickness(0, 0, 0, 4) };
        foreach (var letra in new[] { "S", "T", "Q", "Q", "S", "S", "D" })
            semana.Children.Add(new TextBlock { Text = letra, FontSize = 11, Opacity = 0.55, TextAlignment = TextAlignment.Center });
        calendario.Children.Add(semana);
        calendario.Children.Add(_dias);
        var cartaoCalendario = Cartao(calendario);
        DockPanel.SetDock(cartaoCalendario, Dock.Top);
        pilha.Children.Add(cartaoCalendario);

        // Uso do PC
        var sistema = new StackPanel();
        sistema.Children.Add(_txtCpu);
        sistema.Children.Add(Trilha(_barraCpu));
        sistema.Children.Add(_txtRam);
        sistema.Children.Add(Trilha(_barraRam));
        var cartaoSistema = Cartao(sistema);
        DockPanel.SetDock(cartaoSistema, Dock.Top);
        pilha.Children.Add(cartaoSistema);

        // Notas (ocupa o resto)
        _notas.AcceptsReturn = true;
        _notas.TextWrapping = TextWrapping.Wrap;
        _notas.Background = Brushes.Transparent;
        _notas.BorderThickness = new Thickness(0);
        _notas.FontSize = 13;
        _notas.VerticalScrollBarVisibility = ScrollBarVisibility.Auto;
        _notas.ToolTip = "Suas notas (salvas sozinhas)";
        var notas = new DockPanel();
        var titulo = new TextBlock { Text = "Notas", FontSize = 12, Opacity = 0.6, Margin = new Thickness(0, 0, 0, 6) };
        DockPanel.SetDock(titulo, Dock.Top);
        notas.Children.Add(titulo);
        notas.Children.Add(_notas);
        pilha.Children.Add(Cartao(notas, ultimo: true));

        _fundo.Child = pilha;
        _fundo.ContextMenu = Atalhos.MenuPadrao();
        return _fundo;
    }

    private Border Cartao(UIElement conteudo, bool ultimo = false)
    {
        var cartao = new Border
        {
            CornerRadius = new CornerRadius(12),
            Padding = new Thickness(12),
            Margin = new Thickness(0, 0, 0, ultimo ? 0 : 10),
            Child = conteudo,
        };
        _cartoes.Add(cartao);
        return cartao;
    }

    private static Border Trilha(Border barra) => new()
    {
        Height = 6,
        CornerRadius = new CornerRadius(3),
        Background = new SolidColorBrush(Color.FromArgb(0x26, 0x80, 0x80, 0x80)),
        Margin = new Thickness(0, 5, 0, 10),
        Child = barra,
    };

    private void Atualizar()
    {
        var agora = DateTime.Now;
        _hora.Text = agora.ToString("HH:mm");

        if (agora.Date != _diaMostrado)
        {
            _diaMostrado = agora.Date;
            string data = agora.ToString("dddd, d 'de' MMMM", _ptBr);
            _data.Text = char.ToUpper(data[0]) + data[1..];
            MontarCalendario(agora);
        }

        // O uso do PC muda devagar: a cada 3 segundos basta
        if (_ciclos++ % 3 == 0)
        {
            double cpu = Math.Clamp(_desempenho.Processador(), 0, 100), ram = Math.Clamp(_desempenho.Memoria(), 0, 100);
            double largura = Math.Max(0, Largura - 14 - 36 - 24); // margens do painel e do cartão
            _txtCpu.Text = $"Processador  {cpu:0}%";
            _txtRam.Text = $"Memória  {ram:0}%";
            _barraCpu.Width = largura * cpu / 100;
            _barraRam.Width = largura * ram / 100;
        }
    }

    private void MontarCalendario(DateTime hoje)
    {
        string mes = hoje.ToString("MMMM 'de' yyyy", _ptBr);
        _mes.Text = char.ToUpper(mes[0]) + mes[1..];

        _dias.Children.Clear();
        var primeiro = new DateTime(hoje.Year, hoje.Month, 1);
        int vazios = ((int)primeiro.DayOfWeek + 6) % 7; // semana começa na segunda
        for (int i = 0; i < vazios; i++) _dias.Children.Add(new Border());

        int total = DateTime.DaysInMonth(hoje.Year, hoje.Month);
        for (int dia = 1; dia <= total; dia++)
        {
            bool ehHoje = dia == hoje.Day;
            _dias.Children.Add(new Border
            {
                Width = 26,
                Height = 26,
                CornerRadius = new CornerRadius(13),
                Background = ehHoje ? _acento : Brushes.Transparent,
                Child = new TextBlock
                {
                    Text = dia.ToString(),
                    FontSize = 12,
                    FontWeight = ehHoje ? FontWeights.SemiBold : FontWeights.Normal,
                    Foreground = ehHoje ? Brushes.White : Foreground,
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center,
                },
            });
        }
    }

    private void SalvarNotas()
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            File.WriteAllText(ArquivoDeNotas, _notas.Text);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }
}
