using System.Diagnostics;
using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Shell;

namespace Ilha;

/// <summary>
/// Barra de tarefas clássica (estilo Retrô), feita no próprio sistema: botão Iniciar,
/// um botão por janela aberta e o relógio afundado no canto, com o relevo cinza dos anos 90.
/// Substitui a barra do Windows enquanto o estilo está ativo.
/// </summary>
public sealed class BarraClassicaWindow : Window
{
    private const double Altura = 30;

    private static readonly Brush Cinza = Congelar(new SolidColorBrush(Color.FromRgb(0xC0, 0xC0, 0xC0)));
    private static readonly Brush Branco = Congelar(new SolidColorBrush(Colors.White));
    private static readonly Brush Sombra = Congelar(new SolidColorBrush(Color.FromRgb(0x80, 0x80, 0x80)));
    private static readonly Brush Escuro = Congelar(new SolidColorBrush(Color.FromRgb(0x0A, 0x0A, 0x0A)));
    private static readonly Brush Pontilhado = CriarPontilhado();
    private static readonly FontFamily Fonte = new("Tahoma, Segoe UI");

    private readonly AppBar _barra;
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly StackPanel _botoes = new() { Orientation = Orientation.Horizontal };
    private readonly TextBlock _hora = new() { FontFamily = Fonte, FontSize = 11, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 8, 0) };
    private readonly CultureInfo _ptBr = new("pt-BR");
    private string _assinatura = "";

    public BarraClassicaWindow(Func<int> monitor)
    {
        Title = "Barra clássica";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        Background = Cinza;
        Height = Altura;
        Width = 800;
        UseLayoutRounding = true;
        SnapsToDevicePixels = true;

        Content = Montar();
        _barra = new AppBar(this, AppBar.BordaBaixo, Altura, 0, monitor);

        SourceInitialized += (_, _) =>
        {
            JanelasAbertas.ComoPecaDoSistema(this);
            _barra.Registrar();
        };
        Loaded += (_, _) =>
        {
            BarraDoWindows.Esconder();
            Atualizar(true);
            _relogio.Start();
        };
        _relogio.Tick += (_, _) =>
        {
            BarraDoWindows.Esconder();
            Atualizar(false);
        };
        Closed += (_, _) =>
        {
            _relogio.Stop();
            _barra.Dispose();
            BarraDoWindows.Mostrar();
        };
    }

    public void Reposicionar() => _barra.Posicionar();

    // ------------------------------------------------------------------
    // Montagem
    // ------------------------------------------------------------------

    private UIElement Montar()
    {
        // Linha branca no topo, como nas barras clássicas
        var tudo = new Border { BorderBrush = Branco, BorderThickness = new Thickness(0, 1, 0, 0), Background = Cinza };
        var linha = new DockPanel { Margin = new Thickness(2, 2, 2, 2), LastChildFill = true };

        // Botão Iniciar
        var iniciar = Botao(Conteudo("", "Iniciar", negrito: true), elevado: true);
        iniciar.Margin = new Thickness(0, 0, 4, 0);
        iniciar.MouseLeftButtonUp += (_, _) => Teclado.AbrirIniciar();
        DockPanel.SetDock(iniciar, Dock.Left);
        linha.Children.Add(iniciar);

        // Bandeja com o relógio (afundada)
        var bandeja = Relevo(new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Children =
            {
                new TextBlock
                {
                    Text = "", FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = 12,
                    VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(6, 0, 0, 0), Cursor = Cursors.Hand,
                    ToolTip = "Volume",
                },
                _hora,
            },
        }, elevado: false);
        bandeja.MouseLeftButtonUp += (_, _) => Teclado.WinMais('N'); // notificações e calendário
        DockPanel.SetDock(bandeja, Dock.Right);
        linha.Children.Add(bandeja);

        // Jogos e desempenho (painel com chaves de ligar/desligar)
        var jogos = Botao(new TextBlock
        {
            Text = "\uE7FC", FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = 13,
            Foreground = Brushes.Black, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(6, 0, 6, 0),
        }, elevado: true);
        jogos.Margin = new Thickness(0, 0, 4, 0);
        jogos.ToolTip = "Jogos e desempenho";
        jogos.MouseLeftButtonUp += (_, _) => Atalhos.PainelDeJogos();
        DockPanel.SetDock(jogos, Dock.Right);
        linha.Children.Add(jogos);

        linha.Children.Add(_botoes);
        tudo.Child = linha;
        tudo.ContextMenu = Atalhos.MenuPadrao(); // botão direito na barra, como na barra clássica de verdade
        return tudo;
    }

    private void Atualizar(bool forcar)
    {
        var agora = DateTime.Now;
        _hora.Text = agora.ToString("HH:mm", _ptBr);
        _hora.ToolTip = agora.ToString("dddd, d 'de' MMMM 'de' yyyy", _ptBr);

        var janelas = JanelasAbertas.Listar();
        var frente = NativeMethods.GetForegroundWindow();
        string assinatura = string.Join("|", janelas.Select(j => j.Hwnd + j.Titulo)) + "#" + frente;
        if (!forcar && assinatura == _assinatura) return;
        _assinatura = assinatura;

        _botoes.Children.Clear();
        double largura = janelas.Count == 0 ? 160 : Math.Clamp((ActualWidth - 220) / janelas.Count - 3, 40, 160);
        foreach (var janela in janelas)
        {
            bool ativa = janela.Hwnd == frente;
            var botao = Botao(ConteudoJanela(janela), elevado: !ativa);
            botao.Width = largura;
            botao.Margin = new Thickness(0, 0, 3, 0);
            botao.ToolTip = janela.Titulo;
            if (ativa && Miolo(botao) is { } miolo) miolo.Background = Pontilhado;

            var hwnd = janela.Hwnd;
            botao.MouseLeftButtonUp += (_, _) =>
            {
                if (NativeMethods.GetForegroundWindow() == hwnd) JanelasAbertas.Minimizar(hwnd);
                else JanelasAbertas.Ativar(hwnd);
                Atualizar(true);
            };
            var fechar = new MenuItem { Header = "Fechar" };
            fechar.Click += (_, _) => JanelasAbertas.Fechar(hwnd);
            botao.ContextMenu = new ContextMenu { Items = { fechar } };
            _botoes.Children.Add(botao);
        }
    }

    private static FrameworkElement Conteudo(string glifo, string texto, bool negrito)
    {
        return new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Margin = new Thickness(4, 0, 6, 0),
            Children =
            {
                new TextBlock
                {
                    Text = glifo, FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = 13,
                    VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 5, 0),
                },
                new TextBlock
                {
                    Text = texto, FontFamily = Fonte, FontSize = 11, VerticalAlignment = VerticalAlignment.Center,
                    FontWeight = negrito ? FontWeights.Bold : FontWeights.Normal, Foreground = Brushes.Black,
                },
            },
        };
    }

    private static FrameworkElement ConteudoJanela(JanelaAberta janela)
    {
        var painel = new DockPanel { Margin = new Thickness(4, 0, 4, 0), LastChildFill = true };
        var icone = JanelasAbertas.Icone(janela.Caminho, 32);
        if (icone != null)
        {
            var imagem = new Image { Source = icone, Width = 16, Height = 16, Margin = new Thickness(0, 0, 5, 0), VerticalAlignment = VerticalAlignment.Center };
            DockPanel.SetDock(imagem, Dock.Left);
            painel.Children.Add(imagem);
        }
        painel.Children.Add(new TextBlock
        {
            Text = janela.Titulo,
            FontFamily = Fonte,
            FontSize = 11,
            Foreground = Brushes.Black,
            TextTrimming = TextTrimming.CharacterEllipsis,
            VerticalAlignment = VerticalAlignment.Center,
        });
        return painel;
    }

    // ------------------------------------------------------------------
    // Relevo clássico: borda clara em cima/esquerda e escura embaixo/direita (ou o contrário, afundado)
    // ------------------------------------------------------------------

    private static Border Botao(FrameworkElement conteudo, bool elevado)
    {
        var botao = Relevo(conteudo, elevado);
        botao.Cursor = Cursors.Hand;
        botao.Height = 24;
        // Afunda enquanto o botão do mouse está pressionado
        botao.MouseLeftButtonDown += (_, _) => AplicarRelevo(botao, false);
        botao.MouseLeave += (_, _) => AplicarRelevo(botao, elevado);
        botao.MouseLeftButtonUp += (_, _) => AplicarRelevo(botao, elevado);
        return botao;
    }

    private static Border Relevo(FrameworkElement conteudo, bool elevado)
    {
        // Quatro bordas de 1 px: duas de fora (claro/escuro) e duas de dentro (cinza/sombra)
        var miolo = new Border { Background = Cinza, Child = conteudo };
        var dentroBaixo = new Border { BorderThickness = new Thickness(0, 0, 1, 1), Child = miolo };
        var dentroCima = new Border { BorderThickness = new Thickness(1, 1, 0, 0), Child = dentroBaixo };
        var foraBaixo = new Border { BorderThickness = new Thickness(0, 0, 1, 1), Child = dentroCima };
        var foraCima = new Border { BorderThickness = new Thickness(1, 1, 0, 0), Child = foraBaixo };
        AplicarRelevo(foraCima, elevado);
        return foraCima;
    }

    private static void AplicarRelevo(Border foraCima, bool elevado)
    {
        if (foraCima.Child is not Border foraBaixo || foraBaixo.Child is not Border dentroCima
            || dentroCima.Child is not Border dentroBaixo) return;
        foraCima.BorderBrush = elevado ? Branco : Escuro;
        foraBaixo.BorderBrush = elevado ? Escuro : Branco;
        dentroCima.BorderBrush = elevado ? Cinza : Sombra;
        dentroBaixo.BorderBrush = elevado ? Sombra : Cinza;
    }

    /// <summary>A parte de dentro do botão (onde fica o fundo).</summary>
    private static Border? Miolo(Border foraCima) =>
        (((foraCima.Child as Border)?.Child as Border)?.Child as Border)?.Child as Border;

    private static Brush CriarPontilhado()
    {
        // Xadrez branco e cinza do botão da janela ativa
        var desenho = new DrawingGroup();
        desenho.Children.Add(new GeometryDrawing(Branco, null, new RectangleGeometry(new Rect(0, 0, 2, 2))));
        desenho.Children.Add(new GeometryDrawing(Cinza, null, new RectangleGeometry(new Rect(0, 0, 1, 1))));
        desenho.Children.Add(new GeometryDrawing(Cinza, null, new RectangleGeometry(new Rect(1, 1, 1, 1))));
        var pincel = new DrawingBrush(desenho)
        {
            TileMode = TileMode.Tile,
            Viewport = new Rect(0, 0, 2, 2),
            ViewportUnits = BrushMappingMode.Absolute,
        };
        pincel.Freeze();
        return pincel;
    }

    private static T Congelar<T>(T objeto) where T : Freezable
    {
        objeto.Freeze();
        return objeto;
    }
}
