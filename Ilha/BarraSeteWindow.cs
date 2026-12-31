using System.Diagnostics;
using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Threading;
using Ilha.Shell;

namespace Ilha;

/// <summary>
/// Barra de tarefas no jeito do Windows 7 (estilo "Windows 7"), feita no próprio sistema:
/// botão Iniciar redondo, apps fixados e abertos só com o ícone (um botão por app),
/// relógio com data e a faixa "mostrar área de trabalho" no canto.
/// Sem transparência de verdade nem animações: o "vidro" é um degradê, para ficar leve.
/// </summary>
public sealed class BarraSeteWindow : Window
{
    // Cada variante (Sete, XP, Dez) escolhe as suas cores e medidas no construtor
    private readonly string _variante;
    private readonly double Altura;
    private readonly Brush Vidro, BordaClara, BotaoAberto, BotaoAtivo, BotaoSobre;
    private readonly Thickness _bordaDoBotao;
    private readonly bool _comReflexo;
    private readonly double _icone;
    private static readonly Brush Brilho = Solido("#55FFFFFF");
    private static readonly FontFamily Fonte = new("Segoe UI");
    private static readonly FontFamily Icones = new("Segoe Fluent Icons, Segoe MDL2 Assets");

    private readonly AppBar _barra;
    private readonly Func<Config> _config;
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly StackPanel _botoes = new() { Orientation = Orientation.Horizontal };
    private readonly TextBlock _hora = Texto(12);
    private readonly TextBlock _data = Texto(11);
    private readonly CultureInfo _ptBr = new("pt-BR");
    private string _assinatura = "";

    internal BarraSeteWindow(Func<int> monitor, Func<Config> config, string variante = "Sete")
    {
        _config = config;
        _variante = variante;
        switch (variante)
        {
            case "XP": // barra azul do Windows XP
                Altura = 32;
                _icone = 22;
                Vidro = Degrade("#FF3F8CF3", "#FF245EDC", "#FF1941A5");
                BordaClara = Solido("#553F8CF3");
                BotaoAberto = Degrade("#FF4A90F0", "#FF3C81E8", "#FF2F6FD8");
                BotaoAtivo = Degrade("#FF1B49A8", "#FF1E52C1", "#FF1B49A8");
                BotaoSobre = Degrade("#FF6AA8FF", "#FF5596F5", "#FF4486EA");
                _bordaDoBotao = new Thickness(1);
                break;
            case "Dez": // barra escura e reta do Windows 10
                Altura = 40;
                _icone = 24;
                Vidro = Solido("#FF1F1F1F");
                BordaClara = Solido("#FF76B9ED"); // a linha embaixo dos apps abertos
                BotaoAberto = Brushes.Transparent;
                BotaoAtivo = Solido("#33FFFFFF");
                BotaoSobre = Solido("#22FFFFFF");
                _bordaDoBotao = new Thickness(0, 0, 0, 2);
                break;
            case "Oito": // barra lisa e colorida do Windows 8
                Altura = 40;
                _icone = 26;
                Vidro = Solido("#FF2B1464");
                BordaClara = Solido("#33FFFFFF");
                BotaoAberto = Solido("#2AFFFFFF");
                BotaoAtivo = Solido("#66FFFFFF");
                BotaoSobre = Solido("#44FFFFFF");
                _bordaDoBotao = new Thickness(0);
                break;
            default: // vidro azul do Windows 7
                Altura = 40;
                _icone = 28;
                Vidro = Degrade("#FF4F7FB5", "#FF24476F", "#FF16304F");
                BordaClara = Solido("#66FFFFFF");
                BotaoAberto = Degrade("#40FFFFFF", "#18FFFFFF", "#28FFFFFF");
                BotaoAtivo = Degrade("#80FFFFFF", "#38FFFFFF", "#55FFFFFF");
                BotaoSobre = Degrade("#60BFE4FF", "#2890CCFF", "#4090CCFF");
                _bordaDoBotao = new Thickness(1);
                _comReflexo = true;
                break;
        }
        Title = "Barra de tarefas";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        Background = Vidro;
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

    /// <summary>Refaz os botões (chamado quando a configuração muda).</summary>
    public void Recarregar() => Atualizar(true);

    // ------------------------------------------------------------------
    // Montagem
    // ------------------------------------------------------------------

    private UIElement Montar()
    {
        var tudo = new Border { BorderBrush = BordaClara, BorderThickness = new Thickness(0, 1, 0, 0) };
        var linha = new DockPanel { LastChildFill = true };

        // Botão Iniciar, no formato de cada variante
        var iniciar = BotaoIniciar();
        iniciar.ToolTip = "Iniciar";
        iniciar.MouseLeftButtonUp += (_, _) => Teclado.AbrirIniciar();
        DockPanel.SetDock(iniciar, Dock.Left);
        linha.Children.Add(iniciar);

        // Faixa "mostrar área de trabalho"
        var mostrar = new Border
        {
            Width = 12, Background = Solido("#22FFFFFF"), BorderBrush = BordaClara, BorderThickness = new Thickness(1, 0, 0, 0),
            Cursor = Cursors.Hand, ToolTip = "Mostrar área de trabalho",
        };
        mostrar.MouseEnter += (_, _) => mostrar.Background = Solido("#66FFFFFF");
        mostrar.MouseLeave += (_, _) => mostrar.Background = Solido("#22FFFFFF");
        mostrar.MouseLeftButtonUp += (_, _) => Teclado.WinMais('D');
        DockPanel.SetDock(mostrar, Dock.Right);
        linha.Children.Add(mostrar);

        // Relógio com data (clique: notificações e calendário)
        var relogio = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(10, 0, 10, 0), Cursor = Cursors.Hand, Background = Brushes.Transparent };
        relogio.Children.Add(_hora);
        if (Altura >= 40) relogio.Children.Add(_data); // na barra baixa (XP) só cabe a hora
        relogio.MouseLeftButtonUp += (_, _) => Teclado.WinMais('N');
        DockPanel.SetDock(relogio, Dock.Right);
        linha.Children.Add(relogio);

        // Volume e ajustes rápidos
        var bandeja = new TextBlock
        {
            Text = "", FontFamily = Icones, FontSize = 14, Foreground = Brushes.White, Cursor = Cursors.Hand,
            VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 2, 0), ToolTip = "Volume, rede e ajustes rápidos",
        };
        bandeja.MouseLeftButtonUp += (_, _) => Teclado.WinMais('A');
        DockPanel.SetDock(bandeja, Dock.Right);
        linha.Children.Add(bandeja);

        // Jogos e desempenho (painel com chaves de ligar/desligar)
        var jogos = new TextBlock
        {
            Text = "\uE7FC", FontFamily = Icones, FontSize = 15, Foreground = Brushes.White, Cursor = Cursors.Hand,
            VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 2, 0), ToolTip = "Jogos e desempenho",
        };
        jogos.MouseLeftButtonUp += (_, e) => { Atalhos.PainelDeJogos(); e.Handled = true; };
        DockPanel.SetDock(jogos, Dock.Right);
        linha.Children.Add(jogos);

        linha.Children.Add(_botoes);

        // Brilho na metade de cima, o reflexo do "vidro"
        var reflexo = new Border
        {
            Height = Altura / 2, VerticalAlignment = VerticalAlignment.Top, IsHitTestVisible = false,
            Background = _comReflexo ? Degrade("#38FFFFFF", "#10FFFFFF", "#08FFFFFF") : Brushes.Transparent,
        };
        tudo.Child = new Grid { Children = { reflexo, linha } };
        tudo.Background = Brushes.Transparent;
        tudo.ContextMenu = Atalhos.MenuPadrao();
        return tudo;
    }

    private FrameworkElement BotaoIniciar()
    {
        if (_variante == "XP")
        {
            // Botão verde com "Iniciar" em itálico
            var conteudo = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 14, 0) };
            conteudo.Children.Add(Logo(Brushes.White, 13));
            conteudo.Children.Add(new TextBlock
            {
                Text = "Iniciar", FontFamily = new FontFamily("Franklin Gothic Medium, Segoe UI"), FontSize = 16, FontStyle = FontStyles.Italic,
                FontWeight = FontWeights.Bold, Foreground = Brushes.White, Margin = new Thickness(7, 0, 0, 1), VerticalAlignment = VerticalAlignment.Center,
            });
            var normal = Degrade("#FF5CB85C", "#FF3C9A3C", "#FF2E7D2E");
            var sobre = Degrade("#FF74CC74", "#FF4CAE4C", "#FF388E38");
            var verde = new Border { Background = normal, CornerRadius = new CornerRadius(0, 12, 12, 0), Child = conteudo, Cursor = Cursors.Hand, Margin = new Thickness(0, 0, 8, 0) };
            verde.MouseEnter += (_, _) => verde.Background = sobre;
            verde.MouseLeave += (_, _) => verde.Background = normal;
            return verde;
        }

        if (_variante is "Dez" or "Oito")
        {
            // Quadrado reto com o logotipo
            var quadrado = new Border { Width = 48, Background = Brushes.Transparent, Cursor = Cursors.Hand, Child = Logo(Brushes.White, 16) };
            quadrado.MouseEnter += (_, _) => quadrado.Background = BotaoSobre;
            quadrado.MouseLeave += (_, _) => quadrado.Background = Brushes.Transparent;
            return quadrado;
        }

        // Windows 7: a "bolinha"
        var orbe = new Grid { Width = 54, Height = Altura, Cursor = Cursors.Hand, Background = Brushes.Transparent };
        var bola = new Ellipse
        {
            Width = 34, Height = 34,
            Fill = new RadialGradientBrush(
                new GradientStopCollection
                {
                    new(Cor("#FFBDE6FF"), 0), new(Cor("#FF3D8FD6"), 0.55), new(Cor("#FF123E73"), 1),
                })
            { GradientOrigin = new Point(0.5, 0.25), Center = new Point(0.5, 0.45), RadiusX = 0.65, RadiusY = 0.65 },
            Stroke = Solido("#CCFFFFFF"), StrokeThickness = 1,
        };
        orbe.Children.Add(bola);
        orbe.Children.Add(Logo(Brushes.White, 15));
        orbe.MouseEnter += (_, _) => bola.Stroke = Brushes.White;
        orbe.MouseLeave += (_, _) => bola.Stroke = Solido("#CCFFFFFF");
        return orbe;
    }

    /// <summary>Logotipo de quatro quadros, desenhado (não depende de fonte).</summary>
    private static FrameworkElement Logo(Brush cor, double lado)
    {
        double quadro = (lado - 1) / 2;
        var logo = new Canvas { Width = lado, Height = lado, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, IsHitTestVisible = false };
        for (int i = 0; i < 4; i++)
        {
            var peca = new Rectangle { Width = quadro, Height = quadro, Fill = cor, RadiusX = 1, RadiusY = 1 };
            Canvas.SetLeft(peca, i % 2 * (quadro + 1));
            Canvas.SetTop(peca, i / 2 * (quadro + 1));
            logo.Children.Add(peca);
        }
        return logo;
    }

    // ------------------------------------------------------------------
    // Botões: fixados primeiro, depois os outros apps abertos (um botão por app)
    // ------------------------------------------------------------------

    private void Atualizar(bool forcar)
    {
        var agora = DateTime.Now;
        _hora.Text = agora.ToString("HH:mm", _ptBr);
        _data.Text = agora.ToString("dd/MM/yyyy", _ptBr);

        var janelas = JanelasAbertas.Listar();
        var fixados = _config().DockFixados.Where(f => f.Glifo.Length == 0 && f.Caminho.Length > 0).ToList();
        var frente = NativeMethods.GetForegroundWindow();
        string assinatura = string.Join("|", janelas.Select(j => j.Hwnd + j.Caminho)) + "#" + frente + "#" + string.Join("|", fixados.Select(f => f.Caminho));
        if (!forcar && assinatura == _assinatura) return;
        _assinatura = assinatura;

        _botoes.Children.Clear();
        var feitos = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var fixado in fixados)
        {
            if (!feitos.Add(fixado.Caminho)) continue;
            var dele = janelas.Where(j => Igual(j.Caminho, fixado.Caminho)).ToList();
            _botoes.Children.Add(CriarBotao(fixado.Caminho, fixado.Argumentos, fixado.Nome, dele, frente, fixado: true));
        }
        foreach (var grupo in janelas.GroupBy(j => j.Caminho, StringComparer.OrdinalIgnoreCase))
        {
            if (!feitos.Add(grupo.Key)) continue;
            _botoes.Children.Add(CriarBotao(grupo.Key, "", JanelasAbertas.NomeDoApp(grupo.Key), grupo.ToList(), frente, fixado: false));
        }
    }

    private FrameworkElement CriarBotao(string caminho, string argumentos, string nome, List<JanelaAberta> janelas, IntPtr frente, bool fixado)
    {
        bool aberto = janelas.Count > 0;
        bool ativo = janelas.Any(j => j.Hwnd == frente);
        Brush normal = ativo ? BotaoAtivo : aberto ? BotaoAberto : Brushes.Transparent;

        var botao = new Border
        {
            Width = _variante == "Dez" ? 48 : 58, Height = Altura - 3, Margin = new Thickness(0, 1, 2, 0), CornerRadius = new CornerRadius(_variante == "Dez" ? 0 : 3),
            Background = normal, Cursor = Cursors.Hand,
            BorderBrush = aberto ? BordaClara : Brushes.Transparent, BorderThickness = _bordaDoBotao,
            ToolTip = janelas.Count == 1 && janelas[0].Titulo.Length > 0 ? janelas[0].Titulo : nome,
        };
        var dentro = new Grid();
        // Várias janelas: a "pilha" do Windows 7, uma segunda borda aparecendo à direita
        if (janelas.Count > 1)
            dentro.Children.Add(new Border { Width = 3, HorizontalAlignment = HorizontalAlignment.Right, Background = Brilho, CornerRadius = new CornerRadius(0, 2, 2, 0) });
        if (JanelasAbertas.Icone(caminho, 48) is { } icone)
            dentro.Children.Add(new Image { Source = icone, Width = _icone, Height = _icone, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center });
        botao.Child = dentro;

        botao.MouseEnter += (_, _) => botao.Background = BotaoSobre;
        botao.MouseLeave += (_, _) => botao.Background = normal;
        botao.MouseLeftButtonUp += (_, _) => Clicar(botao, caminho, argumentos, janelas);

        // Botão direito: a "lista de atalhos"
        var menu = new ContextMenu();
        var nova = new MenuItem { Header = aberto ? "Abrir nova janela" : "Abrir" };
        nova.Click += (_, _) => Abrir(caminho, argumentos);
        menu.Items.Add(nova);
        var fixar = new MenuItem { Header = fixado ? "Desafixar da barra" : "Fixar na barra" };
        fixar.Click += (_, _) => Fixar(caminho, nome, !fixado);
        menu.Items.Add(fixar);
        if (aberto)
        {
            menu.Items.Add(new Separator());
            var fechar = new MenuItem { Header = janelas.Count > 1 ? "Fechar todas as janelas" : "Fechar janela" };
            fechar.Click += (_, _) => { foreach (var j in janelas) JanelasAbertas.Fechar(j.Hwnd); };
            menu.Items.Add(fechar);
        }
        botao.ContextMenu = menu;
        return botao;
    }

    private void Clicar(FrameworkElement botao, string caminho, string argumentos, List<JanelaAberta> janelas)
    {
        if (janelas.Count == 0) { Abrir(caminho, argumentos); return; }
        if (janelas.Count == 1)
        {
            var hwnd = janelas[0].Hwnd;
            if (NativeMethods.GetForegroundWindow() == hwnd) JanelasAbertas.Minimizar(hwnd);
            else JanelasAbertas.Ativar(hwnd);
            Atualizar(true);
            return;
        }

        // Várias janelas do mesmo app: lista para escolher, em cima do botão
        var lista = new ContextMenu { PlacementTarget = botao, Placement = System.Windows.Controls.Primitives.PlacementMode.Top };
        foreach (var janela in janelas)
        {
            var hwnd = janela.Hwnd;
            string titulo = string.IsNullOrWhiteSpace(janela.Titulo) ? "(sem título)" : janela.Titulo;
            if (titulo.Length > 60) titulo = titulo[..57] + "...";
            var opcao = new MenuItem { Header = titulo.Replace("_", "__") };
            opcao.Click += (_, _) => JanelasAbertas.Ativar(hwnd);
            lista.Items.Add(opcao);
        }
        lista.IsOpen = true;
    }

    /// <summary>Fixa ou desafixa um app (a mesma lista de fixados do dock).</summary>
    private void Fixar(string caminho, string nome, bool fixar)
    {
        try
        {
            var cfg = Config.Carregar();
            cfg.DockFixados.RemoveAll(f => Igual(f.Caminho, caminho));
            if (fixar) cfg.DockFixados.Add(new ItemDock { Nome = nome, Caminho = caminho });
            cfg.Salvar(); // a ilha percebe o arquivo e manda recarregar
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static void Abrir(string caminho, string argumentos)
    {
        try
        {
            Process.Start(new ProcessStartInfo(caminho, argumentos) { UseShellExecute = true });
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static bool Igual(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

    private static TextBlock Texto(double tamanho) => new()
    {
        FontFamily = Fonte, FontSize = tamanho, Foreground = Brushes.White, HorizontalAlignment = HorizontalAlignment.Center,
    };

    private static Color Cor(string hex) => (Color)ColorConverter.ConvertFromString(hex);

    private static Brush Solido(string hex)
    {
        var pincel = new SolidColorBrush(Cor(hex));
        pincel.Freeze();
        return pincel;
    }

    private static Brush Degrade(string cima, string meio, string baixo)
    {
        var pincel = new LinearGradientBrush(
            new GradientStopCollection { new(Cor(cima), 0), new(Cor(meio), 0.5), new(Cor(baixo), 1) },
            new Point(0, 0), new Point(0, 1));
        pincel.Freeze();
        return pincel;
    }
}
