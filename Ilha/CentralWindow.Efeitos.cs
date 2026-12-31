using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Elipse = System.Windows.Shapes.Ellipse;

namespace Ilha;

/// <summary>O movimento e a luz da Central. Nada aqui roda parado: só anima quando a pessoa mexe em algo.</summary>
public partial class CentralWindow
{
    private bool Parado => _cfg.ModoLeve;

    private static readonly IEasingFunction Macio = Fixa(new CubicEase { EasingMode = EasingMode.EaseOut });
    private static readonly IEasingFunction Quique = Fixa(new BackEase { EasingMode = EasingMode.EaseOut, Amplitude = 0.35 });

    private static T Fixa<T>(T f) where T : Freezable { f.Freeze(); return f; }

    internal static void Levar(DependencyObject o, DependencyProperty p, double ate, int ms, IEasingFunction? curva = null)
    {
        var a = new DoubleAnimation(ate, TimeSpan.FromMilliseconds(ms)) { EasingFunction = curva ?? Macio };
        if (o is Animatable an) an.BeginAnimation(p, a);
        else ((UIElement)o).BeginAnimation(p, a);
    }

    private void PrepararEfeitos()
    {
        MarcaLateral.RenderTransform = new TranslateTransform();
        MarcaAba.RenderTransform = new TranslateTransform();
        Paginas.MouseMove += (_, e) => Iluminar(e.OriginalSource as DependencyObject, e);
        Paginas.MouseLeave += (_, _) => Apagar();
        SizeChanged += (_, _) => Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () => Marcar(false));
        PrepararPrevia();
    }

    // =====================================================================
    // Navegação: a marca desliza até o item, e a página entra de baixo
    // =====================================================================

    private string _paginaAtual = "";

    private void Entrou(string pagina, bool outroGrupo)
    {
        bool primeira = _paginaAtual.Length == 0;
        if (_paginaAtual == pagina) return;
        _paginaAtual = pagina;
        // As abas acabaram de aparecer: só depois de medidas dá para saber onde estão
        Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () => Marcar(!primeira, outroGrupo));
        if (Parado || primeira) return;
        if (outroGrupo) Surgir(TxtTitulo, 0, 8);
        if (_paginas[pagina] is not Panel lista) return;
        int n = 0;
        foreach (var filho in lista.Children.OfType<UIElement>())
        {
            if (n > 8) break;
            if (filho.Visibility != Visibility.Visible) continue;
            if (filho is WrapPanel cartoes)
                foreach (var c in cartoes.Children.OfType<UIElement>().Take(9)) Surgir(c, n++ * 26, 18);
            else Surgir(filho, n++ * 32, 16);
        }
    }

    private static void Surgir(UIElement e, int espera, double de)
    {
        var quando = TimeSpan.FromMilliseconds(espera);
        var lugar = new TranslateTransform();
        e.RenderTransform = lugar;
        // Sem "até": termina no valor que o elemento tem de verdade, e a animação sai de cena
        e.BeginAnimation(OpacityProperty, Entrada(0, 1, quando, 200));
        var subir = Entrada(de, 0, quando, 340);
        subir.Completed += (_, _) => { if (e.RenderTransform == lugar) e.ClearValue(RenderTransformProperty); };
        lugar.BeginAnimation(TranslateTransform.YProperty, subir);
    }
    private static DoubleAnimationUsingKeyFrames Entrada(double de, double ate, TimeSpan espera, int ms) => new()
    {
        FillBehavior = FillBehavior.Stop,
        KeyFrames =
        {
            new DiscreteDoubleKeyFrame(de, TimeSpan.Zero),
            new DiscreteDoubleKeyFrame(de, espera),
            new EasingDoubleKeyFrame(ate, espera + TimeSpan.FromMilliseconds(ms), Macio),
        },
    };

    private void Marcar(bool animar, bool outroGrupo = false)
    {
        var item = ListaLateral.Children.OfType<RadioButton>().FirstOrDefault(r => r.IsChecked == true);
        if (item is { ActualHeight: > 0 })
        {
            MarcaLateral.Visibility = Visibility.Visible;
            Mover(MarcaLateral, null, item.TranslatePoint(new Point(), ListaLateral).Y, null, item.ActualHeight, animar);
        }
        var abas = Abas.Children.OfType<Panel>().FirstOrDefault(p => p.Visibility == Visibility.Visible);
        var aba = abas?.Children.OfType<RadioButton>().FirstOrDefault(r => r.IsChecked == true);
        MarcaAba.Visibility = aba == null ? Visibility.Collapsed : Visibility.Visible;
        if (aba is { ActualWidth: > 0 })
            Mover(MarcaAba, aba.TranslatePoint(new Point(), Abas).X, null, aba.ActualWidth, aba.ActualHeight, animar && !outroGrupo);
    }

    private void Mover(Border marca, double? x, double? y, double? w, double h, bool animar)
    {
        var lugar = (TranslateTransform)marca.RenderTransform;
        int ms = animar && !Parado ? 280 : 1;
        if (x is { } px) Levar(lugar, TranslateTransform.XProperty, px, ms, Quique);
        if (y is { } py) Levar(lugar, TranslateTransform.YProperty, py, ms, Quique);
        if (w is { } pw) Levar(marca, WidthProperty, pw, ms);
        marca.Height = h;
    }

    // =====================================================================
    // Uma luz na cor de destaque acompanha o mouse por cima dos cartões
    // =====================================================================

    private Border? _aceso;
    private RadialGradientBrush? _luzBorda, _luzFundo;

    private void Iluminar(DependencyObject? onde, MouseEventArgs e)
    {
        var estilo = FindResource("Cartao");
        Border? cartao = null;
        for (var p = onde; p != null && p != Paginas; p = p is Visual ? VisualTreeHelper.GetParent(p) : LogicalTreeHelper.GetParent(p))
            if (p is Border b && (b.Style == estilo || Equals(b.Tag, "Luz"))) { cartao = b; break; }
        if (cartao != _aceso)
        {
            Apagar();
            if (cartao == null) return;
            _aceso = cartao;
            var acento = ((SolidColorBrush)Cor("Acento")).Color;
            var fundo = ((SolidColorBrush)Cor("FundoCartao")).Color;
            var linha = ((SolidColorBrush)Cor("Contorno")).Color;
            _luzBorda = Luz(Misturar(linha, acento, 0.55), linha, 200);
            _luzFundo = Luz(Misturar(fundo, acento, 0.045), fundo, 260);
            cartao.BorderBrush = _luzBorda;
            cartao.Background = _luzFundo;
            if (!Parado && Equals(cartao.Tag, "Luz")) Erguer(cartao, -3);
        }
        if (_aceso == null) return;
        var ponto = e.GetPosition(_aceso);
        _luzBorda!.Center = _luzBorda.GradientOrigin = _luzFundo!.Center = _luzFundo.GradientOrigin = ponto;
    }

    private static RadialGradientBrush Luz(Color centro, Color borda, double raio) => new(centro, borda)
    {
        MappingMode = BrushMappingMode.Absolute,
        RadiusX = raio,
        RadiusY = raio,
    };

    private static Color Misturar(Color a, Color b, double quanto)
    {
        byte M(byte x, byte y) => (byte)Math.Round(x + (y - x) * quanto);
        return Color.FromRgb(M(a.R, b.R), M(a.G, b.G), M(a.B, b.B));
    }

    private void Apagar()
    {
        if (_aceso is not { } c) return;
        _aceso = null;
        if (Equals(c.Tag, "Luz"))
        {
            c.BorderBrush = Brushes.Transparent;
            c.Background = Cor("FundoCartao");
            Erguer(c, 0);
        }
        else
        {
            c.ClearValue(Border.BorderBrushProperty);
            c.ClearValue(Border.BackgroundProperty);
        }
    }

    private static void Erguer(Border c, double ate)
    {
        if (c.RenderTransform is not TranslateTransform { IsFrozen: false } t)
        {
            if (ate == 0) return;
            c.RenderTransform = t = new TranslateTransform();
        }
        Levar(t, TranslateTransform.YProperty, ate, 180);
    }

    // =====================================================================
    // As caixas com poucas opções viram botões lado a lado
    // =====================================================================

    private readonly Dictionary<ComboBox, Pilulas> _pilulas = new();

    private void Embelezar(ComboBox caixa)
    {
        if (caixa.Parent is not DockPanel linha) return;
        if (_pilulas.Remove(caixa, out var velha)) linha.Children.Remove(velha);
        var nomes = caixa.Items.OfType<ComboBoxItem>().Select(i => (string)i.Content).ToArray();
        bool cor = caixa == CmbCor;
        bool cabe = nomes.Length is > 1 and < 7 && nomes.Sum(n => Pilulas.Curto(n).Length) <= 48;
        caixa.Visibility = cabe ? Visibility.Collapsed : Visibility.Visible;
        if (!cabe) return;
        var nova = new Pilulas(caixa, cor, (Style)FindResource("Pilula"), () => Parado);
        DockPanel.SetDock(nova, Dock.Right);
        linha.Children.Insert(linha.Children.IndexOf(caixa) + 1, nova);
        _pilulas[caixa] = nova;
    }

    // =====================================================================
    // A ilha de mentira no alto da página dela, com o que está escolhido
    // =====================================================================

    private readonly TranslateTransform _lugarDaPrevia = new();

    private void PrepararPrevia()
    {
        PreviaIlha.RenderTransform = _lugarDaPrevia;
        foreach (var c in new[] { CmbFundo, CmbTamanho, CmbAnimacao, CmbDistancia, CmbEstiloIlha, CmbCor })
            c.SelectionChanged += (_, _) => MostrarPrevia(PalcoIlha.IsMouseOver);
        ChkCorDoWindows.Click += (_, _) => MostrarPrevia(PalcoIlha.IsMouseOver);
        ChkAtivada.Click += (_, _) => MostrarPrevia(PalcoIlha.IsMouseOver);
        PalcoIlha.MouseEnter += (_, _) => MostrarPrevia(true);
        PalcoIlha.MouseLeave += (_, _) => MostrarPrevia(false);
        MostrarPrevia(false);
    }

    private void MostrarPrevia(bool aberta)
    {
        bool clara = Valor(CmbEstiloIlha) switch { "Claro" => true, "Escuro" => false, _ => SistemaVisual.ModoClaroAtivo };
        var cor = (Valor(CmbFundo), clara) switch
        {
            ("Grafite", true) => Color.FromRgb(0xF2, 0xF2, 0xF7),
            ("Grafite", false) => Color.FromRgb(0x1C, 0x1C, 0x1E),
            ("Vidro", true) => Color.FromArgb(0x9E, 0xFF, 0xFF, 0xFF),
            ("Vidro", false) => Color.FromArgb(0x85, 0x10, 0x10, 0x14),
            (_, true) => Colors.White,
            _ => Colors.Black,
        };
        var acento = ChkCorDoWindows.IsChecked == true ? ((SolidColorBrush)Cor("Acento")).Color : SistemaVisual.ParaCor(Valor(CmbCor));
        double k = Valor(CmbTamanho) switch { "Pequena" => 0.85, "Grande" => 1.2, _ => 1.0 };
        double topo = double.TryParse(Valor(CmbDistancia), out var d) ? d : 6;
        var (ms, curva) = Valor(CmbAnimacao) switch { "Rapida" => (150, Macio), "Suave" => (420, Macio), _ => (460, (IEasingFunction)MolaDaPrevia) };
        if (Parado) ms = 1;

        PreviaIlha.Background = new SolidColorBrush(cor);
        PreviaIlha.BorderBrush = new SolidColorBrush(clara ? Color.FromArgb(0x22, 0, 0, 0) : Color.FromArgb(0x30, 255, 255, 255));
        PreviaHora.Foreground = clara ? Brushes.Black : Brushes.White;
        PreviaData.Foreground = clara ? Brushes.DimGray : Brushes.LightGray;
        PreviaPonto.Fill = new SolidColorBrush(acento);
        PreviaHora.Text = DateTime.Now.ToString("HH:mm");
        PreviaIlha.CornerRadius = new CornerRadius((aberta ? 24 : 17) * k);
        Levar(PreviaIlha, WidthProperty, (aberta ? 250 : 120) * k, ms, curva);
        Levar(PreviaIlha, HeightProperty, (aberta ? 78 : 34) * k, ms, curva);
        Levar(PreviaHora, TextBlock.FontSizeProperty, (aberta ? 25 : 14) * k, ms, curva);
        Levar(PreviaData, OpacityProperty, aberta ? 1 : 0, aberta ? ms : 80);
        Levar(PreviaIlha, OpacityProperty, ChkAtivada.IsChecked == true ? 1 : 0.25, 160);
        Levar(_lugarDaPrevia, TranslateTransform.YProperty, topo, ms, curva);
    }
    private static readonly IEasingFunction MolaDaPrevia = Fixa(new BackEase { EasingMode = EasingMode.EaseOut, Amplitude = 0.55 });
}

/// <summary>Opções lado a lado, com a marca que desliza até a escolhida. Por trás continua a caixa de seleção de sempre.</summary>
internal sealed class Pilulas : Border
{
    private static int _grupo;
    private readonly ComboBox _caixa;
    private readonly List<RadioButton> _opcoes = new();
    private readonly StackPanel _linha = new() { Orientation = Orientation.Horizontal };
    private readonly Border _marca = new() { HorizontalAlignment = HorizontalAlignment.Left, CornerRadius = new CornerRadius(9), Width = 0 };
    private readonly TranslateTransform _lugar = new();
    private readonly Func<bool> _parado;

    /// <summary>"Mola (com quique)" vira "Mola"; o resto fica na dica.</summary>
    public static string Curto(string nome) => nome.Split(" (")[0];

    public Pilulas(ComboBox caixa, bool cores, Style estilo, Func<bool> parado)
    {
        (_caixa, _parado) = (caixa, parado);
        CornerRadius = new CornerRadius(12);
        Padding = new Thickness(3);
        VerticalAlignment = VerticalAlignment.Center;
        SetResourceReference(BackgroundProperty, "Campo");
        _marca.SetResourceReference(BackgroundProperty, "Realce");
        _marca.RenderTransform = _lugar;
        string grupo = "Pilulas" + _grupo++;
        foreach (var item in caixa.Items.OfType<ComboBoxItem>())
        {
            string nome = (string)item.Content, curto = Curto(nome);
            object conteudo = curto;
            if (cores) conteudo = new Elipse { Width = 18, Height = 18, Fill = new SolidColorBrush(SistemaVisual.ParaCor((string)item.Tag)), Margin = new Thickness(-4, 1, -4, 1) };
            var opcao = new RadioButton { Content = conteudo, GroupName = grupo, Style = estilo };
            if (cores || curto != nome) opcao.ToolTip = nome;
            opcao.Click += (_, _) => _caixa.SelectedItem = item;
            _opcoes.Add(opcao);
            _linha.Children.Add(opcao);
        }
        Child = new Grid { Children = { _marca, _linha } };
        _linha.SizeChanged += (_, _) => Marcar(false);
        SelectionChangedEventHandler trocou = (_, _) => Marcar(true);
        caixa.SelectionChanged += trocou;
        Unloaded += (_, _) => { if (Parent == null) caixa.SelectionChanged -= trocou; };
        SetBinding(IsEnabledProperty, new System.Windows.Data.Binding(nameof(IsEnabled)) { Source = caixa });
        Marcar(false);
    }

    private void Marcar(bool animar)
    {
        int i = _caixa.SelectedIndex;
        if (i < 0 || i >= _opcoes.Count) return;
        _opcoes[i].IsChecked = true;
        if (_opcoes[i].ActualWidth <= 0) return; // a página ainda não apareceu
        int ms = animar && !_parado() ? 260 : 1;
        CentralWindow.Levar(_lugar, TranslateTransform.XProperty, _opcoes[i].TranslatePoint(new Point(), _linha).X, ms, new BackEase { EasingMode = EasingMode.EaseOut, Amplitude = 0.3 });
        CentralWindow.Levar(_marca, WidthProperty, _opcoes[i].ActualWidth, ms);
    }
}
