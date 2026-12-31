using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Shell;

namespace Ilha;

/// <summary>A "cara" do menu Iniciar próprio.</summary>
/// <param name="Lateral">Fundo da coluna da direita (atalhos e desligar).</param>
/// <param name="Realce">Fundo do item sob o mouse.</param>
/// <param name="Raio">Cantos arredondados (0 = quadrado, como no Retrô).</param>
/// <param name="DuasColunas">Falso = tudo numa coluna só (Retrô).</param>
internal sealed record VisualIniciar(string Id, Color Fundo, Color Lateral, Color Texto, Color TextoLateral,
                                     Color Realce, Color TextoRealce, Color Borda, double Raio, bool DuasColunas, string Fonte);

/// <summary>
/// Menu Iniciar próprio: apps fixados, "Todos os programas", busca, atalhos das pastas e desligar.
/// Muda de cara conforme o estilo (Windows 7, Retrô ou o visual da Ilha, que segue o tema).
/// Só existe enquanto está aberto: fechou, não gasta nada.
/// </summary>
internal sealed class IniciarWindow : Window
{
    private static readonly Dictionary<string, ImageSource?> Icones = new(StringComparer.OrdinalIgnoreCase);
    private static readonly FontFamily FonteDeIcones = new("Segoe Fluent Icons, Segoe MDL2 Assets");

    private readonly VisualIniciar _v;
    private readonly Config _cfg;
    private readonly Brush _texto, _textoLateral, _realce, _textoRealce;
    private readonly StackPanel _lista = new();
    private readonly TextBox _busca = new();
    private readonly TextBlock _todosTexto = new();
    private readonly Queue<(Image Imagem, string Caminho)> _fila = new();
    private readonly DispatcherTimer _vigia = new() { Interval = TimeSpan.FromMilliseconds(100) };
    private bool _todos, _fechando, _carregando;

    /// <summary>Escolhe as cores do menu para um estilo.</summary>
    public static VisualIniciar VisualPara(string id, bool claro, Color acento, Paleta? paleta)
    {
        if (id == "Sete")
            return new("Sete", Colors.White, Color.FromArgb(0xE6, 0x1B, 0x3F, 0x6E), Color.FromRgb(0x1A, 0x1A, 0x1A), Colors.White,
                       Color.FromRgb(0xCF, 0xE6, 0xFF), Colors.Black, Color.FromRgb(0x8F, 0xB8, 0xE3), 8, true, "Segoe UI");
        if (id == "Retro")
        {
            var cinza = Color.FromRgb(0xC0, 0xC0, 0xC0);
            return new("Retro", cinza, cinza, Colors.Black, Colors.Black,
                       Color.FromRgb(0x00, 0x00, 0x80), Colors.White, Colors.White, 0, false, "Tahoma, Segoe UI");
        }

        if (id == "XP")
            return new("XP", Colors.White, Color.FromRgb(0xD3, 0xE5, 0xFA), Color.FromRgb(0x1A, 0x1A, 0x1A), Color.FromRgb(0x1E, 0x3C, 0x7B),
                       Color.FromRgb(0x31, 0x6A, 0xC5), Colors.White, Color.FromRgb(0x0A, 0x5F, 0xDC), 6, true, "Tahoma, Segoe UI");
        if (id == "Dez")
            return new("Dez", Color.FromRgb(0x1F, 0x1F, 0x1F), Color.FromRgb(0x2B, 0x2B, 0x2B), Colors.White, Colors.White,
                       Color.FromRgb(0x00, 0x5A, 0x9E), Colors.White, Color.FromRgb(0x3A, 0x3A, 0x3A), 0, true, "Segoe UI");
        if (id == "Terminal")
        {
            var verde = Color.FromRgb(0x00, 0xFF, 0x66);
            return new("Terminal", Colors.Black, Color.FromRgb(0x05, 0x0F, 0x08), verde, verde,
                       verde, Colors.Black, Color.FromRgb(0x00, 0xC8, 0x53), 0, true, "Cascadia Mono, Consolas");
        }

        // Visual da Ilha: segue a paleta ou o modo claro/escuro
        Color fundo = paleta != null ? SistemaVisual.ParaCor(paleta.Fundo) : claro ? Color.FromRgb(0xF5, 0xF5, 0xF7) : Color.FromRgb(0x1C, 0x1C, 0x1E);
        Color texto = paleta != null ? SistemaVisual.ParaCor(paleta.Texto) : claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White;
        Color lateral = paleta != null ? SistemaVisual.ParaCor(paleta.Superficie) : claro ? Color.FromRgb(0xE9, 0xE9, 0xEE) : Color.FromRgb(0x26, 0x26, 0x2A);
        return new("Ilha", Color.FromArgb(0xF5, fundo.R, fundo.G, fundo.B), Color.FromArgb(0xF5, lateral.R, lateral.G, lateral.B), texto, texto,
                   Color.FromArgb(0x55, acento.R, acento.G, acento.B), texto, Color.FromArgb(0x30, texto.R, texto.G, texto.B), 14, true,
                   "Segoe UI Variable Text, Segoe UI");
    }

    public IniciarWindow(VisualIniciar visual, Config cfg)
    {
        _v = visual;
        _cfg = cfg;
        _texto = Pincel(visual.Texto);
        _textoLateral = Pincel(visual.TextoLateral);
        _realce = Pincel(visual.Realce);
        _textoRealce = Pincel(visual.TextoRealce);

        Title = "Iniciar";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        Topmost = true;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        FontFamily = new FontFamily(visual.Fonte);
        FontSize = visual.Id == "Retro" ? 11.5 : 13;
        UseLayoutRounding = true;
        SnapsToDevicePixels = true;

        var area = SystemParameters.WorkArea;
        Width = visual.DuasColunas ? 500 : 290;
        Height = Math.Min(visual.DuasColunas ? 540 : 470, area.Height - 16);
        if (visual.Id is "Ilha" or "Terminal")
        {
            Left = area.Left + (area.Width - Width) / 2;
            Top = area.Bottom - Height - 12;
        }
        else
        {
            Left = area.Left;
            Top = area.Bottom - Height;
        }

        Content = Montar();

        Loaded += (_, _) => Preencher();
        ContentRendered += (_, _) =>
        {
            TrazerParaFrente(); // com a janela já na tela
            Activate();
            _busca.Focus();
        };
        Deactivated += (_, _) => FecharUmaVez();

        // Clique fora fecha mesmo se o Windows não tiver dado o foco ao menu
        bool soltou = false;
        _vigia.Tick += (_, _) =>
        {
            bool apertado = (GetAsyncKeyState(0x01) & 0x8000) != 0 || (GetAsyncKeyState(0x02) & 0x8000) != 0;
            if (!apertado) { soltou = true; return; }
            if (!soltou || !GetCursorPos(out var p)) return;
            IntPtr eu = new WindowInteropHelper(this).Handle;
            IntPtr alvo = WindowFromPoint(p);
            if (alvo == eu || HwndSource.FromHwnd(alvo)?.RootVisual?.GetType().Name == "PopupRoot") return; // no menu ou num submenu dele
            FecharUmaVez();
        };
        _vigia.Start();
        Closed += (_, _) => _vigia.Stop();
        Closing += (_, _) => { _fechando = true; _fila.Clear(); };
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape) FecharUmaVez();
        };
    }

    public void Fechar() => FecharUmaVez();

    private void FecharUmaVez()
    {
        if (_fechando) return;
        _fechando = true;
        _fila.Clear();
        Close();
    }

    // ------------------------------------------------------------------
    // Montagem
    // ------------------------------------------------------------------

    private UIElement Montar()
    {
        bool retro = _v.Id == "Retro";

        // Coluna dos apps: lista em cima, "Todos os programas" e busca embaixo
        var apps = new DockPanel { LastChildFill = true, Margin = new Thickness(retro ? 2 : 8) };

        _busca.Padding = new Thickness(8, 6, 8, 6);
        _busca.Margin = new Thickness(2, 6, 2, 2);
        _busca.Foreground = _texto;
        _busca.CaretBrush = _texto;
        _busca.Background = Pincel(Color.FromArgb(0x18, _v.Texto.R, _v.Texto.G, _v.Texto.B));
        _busca.BorderBrush = Pincel(_v.Borda);
        _busca.BorderThickness = new Thickness(1);
        _busca.ToolTip = "Digite para procurar programas. Enter abre o primeiro.";
        _busca.TextChanged += (_, _) => Preencher();
        _busca.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter && _lista.Children.Count > 0 && _lista.Children[0] is FrameworkElement { Tag: Action abrir })
            {
                abrir();
                e.Handled = true;
            }
            else if (e.Key == Key.Down && _lista.Children.Count > 0)
            {
                _lista.Children[0].Focus();
                e.Handled = true;
            }
        };
        DockPanel.SetDock(_busca, Dock.Bottom);
        apps.Children.Add(_busca);

        if (!_v.DuasColunas)
        {
            var atalhos = PainelDeAtalhos(_texto);
            DockPanel.SetDock(atalhos, Dock.Bottom);
            apps.Children.Add(atalhos);
        }

        _todosTexto.Text = "Todos os programas  ▸";
        _todosTexto.FontWeight = FontWeights.SemiBold;
        var todos = Linha(_todosTexto, _texto, () =>
        {
            _todos = !_todos;
            _busca.Clear();
            Preencher();
        });
        var separado = new Border
        {
            BorderBrush = Pincel(_v.Borda), BorderThickness = new Thickness(0, 1, 0, 0), Margin = new Thickness(0, 4, 0, 0),
            Padding = new Thickness(0, 4, 0, 0), Child = todos,
        };
        DockPanel.SetDock(separado, Dock.Bottom);
        apps.Children.Add(separado);

        KeyboardNavigation.SetDirectionalNavigation(_lista, KeyboardNavigationMode.Cycle);
        apps.Children.Add(new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = _lista, Focusable = false });

        FrameworkElement miolo;
        if (_v.DuasColunas)
        {
            var grade = new Grid();
            grade.ColumnDefinitions.Add(new ColumnDefinition());
            grade.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(190) });
            grade.Children.Add(new Border { Background = Pincel(_v.Fundo), CornerRadius = new CornerRadius(_v.Raio, 0, 0, _v.Raio), Child = apps });
            var direita = new Border
            {
                Background = Pincel(_v.Lateral), CornerRadius = new CornerRadius(0, _v.Raio, _v.Raio, 0),
                Padding = new Thickness(8), Child = PainelDeAtalhos(_textoLateral),
            };
            Grid.SetColumn(direita, 1);
            grade.Children.Add(direita);
            miolo = grade;
        }
        else
        {
            // Retrô: faixa em pé na esquerda, como no menu dos anos 90
            var faixa = new Border
            {
                Width = 24,
                Background = new LinearGradientBrush(Color.FromRgb(0x00, 0x00, 0x80), Color.FromRgb(0x10, 0x84, 0xD0), 90),
                Child = new TextBlock
                {
                    Text = "Windows", Foreground = Brushes.White, FontWeight = FontWeights.Bold, FontSize = 15,
                    LayoutTransform = new RotateTransform(-90), VerticalAlignment = VerticalAlignment.Bottom,
                    HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 0, 0, 8),
                },
            };
            var linha = new DockPanel { Background = Pincel(_v.Fundo), LastChildFill = true };
            DockPanel.SetDock(faixa, Dock.Left);
            linha.Children.Add(faixa);
            linha.Children.Add(apps);
            miolo = linha;
        }

        if (retro)
        {
            // Relevo: claro em cima e à esquerda, escuro embaixo e à direita
            return new Border
            {
                BorderBrush = Pincel(Color.FromRgb(0x0A, 0x0A, 0x0A)), BorderThickness = new Thickness(0, 0, 1, 1),
                Child = new Border
                {
                    BorderBrush = Brushes.White, BorderThickness = new Thickness(1, 1, 0, 0),
                    Child = new Border { BorderBrush = Pincel(Color.FromRgb(0x80, 0x80, 0x80)), BorderThickness = new Thickness(0, 0, 1, 1), Child = miolo },
                },
            };
        }
        return new Border { BorderBrush = Pincel(_v.Borda), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(_v.Raio + 1), Child = miolo };
    }

    /// <summary>Pastas, configurações e desligar (coluna da direita; no Retrô, embaixo da lista).</summary>
    private FrameworkElement PainelDeAtalhos(Brush cor)
    {
        var painel = new DockPanel { LastChildFill = true };

        // Desligar + mais opções
        var energia = new DockPanel { Margin = new Thickness(0, 6, 0, 0) };
        var mais = Linha(new TextBlock { Text = "▸", HorizontalAlignment = HorizontalAlignment.Center }, cor, () => { });
        mais.Width = 30;
        mais.ToolTip = "Reiniciar, suspender, bloquear, sair";
        var opcoes = new ContextMenu { PlacementTarget = mais, Placement = System.Windows.Controls.Primitives.PlacementMode.Top };
        Opcao(opcoes, "Reiniciar", () => Confirmar("Reiniciar o computador agora?", "Reiniciar", "/r /t 0"));
        Opcao(opcoes, "Suspender", () => Rodar("rundll32.exe", "powrprof.dll,SetSuspendState 0,1,0"));
        Opcao(opcoes, "Bloquear", () => Rodar("rundll32.exe", "user32.dll,LockWorkStation"));
        Opcao(opcoes, "Sair da conta", () => Rodar("shutdown", "/l"));
        mais.MouseLeftButtonUp += (_, _) => opcoes.IsOpen = true;
        DockPanel.SetDock(mais, Dock.Right);
        energia.Children.Add(mais);
        energia.Children.Add(Linha(Rotulo("", "Desligar"), cor, () => Confirmar("Desligar o computador agora?", "Desligar", "/s /t 0")));
        DockPanel.SetDock(energia, Dock.Bottom);
        painel.Children.Add(energia);

        var itens = new StackPanel();
        if (_v.DuasColunas)
        {
            itens.Children.Add(new TextBlock
            {
                Text = Environment.UserName, Foreground = cor, FontWeight = FontWeights.SemiBold, FontSize = 15,
                Margin = new Thickness(8, 6, 8, 10), TextTrimming = TextTrimming.CharacterEllipsis,
            });
            Pasta(itens, cor, "Documentos", Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments));
            Pasta(itens, cor, "Imagens", Environment.GetFolderPath(Environment.SpecialFolder.MyPictures));
            Pasta(itens, cor, "Músicas", Environment.GetFolderPath(Environment.SpecialFolder.MyMusic));
            Pasta(itens, cor, "Downloads", "shell:Downloads");
            Pasta(itens, cor, "Computador", "shell:MyComputerFolder");
            itens.Children.Add(new Border { Height = 1, Background = Pincel(Color.FromArgb(0x40, _v.TextoLateral.R, _v.TextoLateral.G, _v.TextoLateral.B)), Margin = new Thickness(6) });
            Pasta(itens, cor, "Painel de Controle", "control.exe");
        }
        else
        {
            itens.Children.Add(new Border { Height = 1, Background = Pincel(Color.FromRgb(0x80, 0x80, 0x80)), Margin = new Thickness(2, 4, 2, 4) });
            Pasta(itens, cor, "Documentos", Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments));
        }
        Pasta(itens, cor, "Configurações", "ms-settings:");
        itens.Children.Add(Linha(Rotulo("", "Executar..."), cor, () => { FecharUmaVez(); Teclado.WinMais('R'); }));
        painel.Children.Add(itens);
        return painel;
    }

    private void Pasta(Panel onde, Brush cor, string nome, string alvo) =>
        onde.Children.Add(Linha(Rotulo("", nome), cor, () => Abrir(alvo, "")));

    private static void Opcao(ContextMenu menu, string texto, Action acao)
    {
        var item = new MenuItem { Header = texto };
        item.Click += (_, _) => acao();
        menu.Items.Add(item);
    }

    // ------------------------------------------------------------------
    // Lista de apps
    // ------------------------------------------------------------------

    private void Preencher()
    {
        _lista.Children.Clear();
        _fila.Clear();
        string filtro = _busca.Text.Trim();
        _todosTexto.Text = _todos ? "◂  Voltar" : "Todos os programas  ▸";

        var fixados = _cfg.DockFixados.Where(f => f.Glifo.Length == 0 && f.Caminho.Length > 0).ToList();
        if (filtro.Length > 0)
        {
            foreach (var app in AppsDoSistema.Listar().Where(a => a.Nome.Contains(filtro, StringComparison.CurrentCultureIgnoreCase)).Take(40))
                _lista.Children.Add(LinhaDeApp(app.Nome, app.Comando, "", fixados));
        }
        else if (_todos)
        {
            foreach (var app in AppsDoSistema.Listar())
                _lista.Children.Add(LinhaDeApp(app.Nome, app.Comando, "", fixados));
        }
        else if (fixados.Count > 0)
        {
            foreach (var f in fixados.Take(12))
                _lista.Children.Add(LinhaDeApp(f.Nome, f.Caminho, f.Argumentos, fixados));
        }
        else
        {
            foreach (var app in AppsDoSistema.Listar().Take(12))
                _lista.Children.Add(LinhaDeApp(app.Nome, app.Comando, "", fixados));
        }

        if (_lista.Children.Count == 0)
            _lista.Children.Add(new TextBlock { Text = "Nada encontrado.", Foreground = _texto, Opacity = 0.6, Margin = new Thickness(10) });
        CarregarIcones();
    }

    private FrameworkElement LinhaDeApp(string nome, string comando, string argumentos, List<ItemDock> fixados)
    {
        var imagem = new Image { Width = 24, Height = 24, Margin = new Thickness(0, 0, 10, 0) };
        if (Icones.TryGetValue(comando, out var pronto)) imagem.Source = pronto;
        else _fila.Enqueue((imagem, comando));

        var conteudo = new DockPanel();
        DockPanel.SetDock(imagem, Dock.Left);
        conteudo.Children.Add(imagem);
        conteudo.Children.Add(new TextBlock { Text = nome, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });

        var linha = Linha(conteudo, _texto, () => Abrir(comando, argumentos));
        linha.ToolTip = nome;

        bool fixado = fixados.Any(f => string.Equals(f.Caminho, comando, StringComparison.OrdinalIgnoreCase));
        var menu = new ContextMenu();
        Opcao(menu, "Abrir", () => Abrir(comando, argumentos));
        Opcao(menu, fixado ? "Desafixar" : "Fixar aqui e na barra", () =>
        {
            try
            {
                var cfg = Config.Carregar();
                cfg.DockFixados.RemoveAll(f => string.Equals(f.Caminho, comando, StringComparison.OrdinalIgnoreCase));
                if (!fixado) cfg.DockFixados.Add(new ItemDock { Nome = nome, Caminho = comando });
                cfg.Salvar();
            }
            catch (Exception ex) { Registro.Erro(ex); }
            FecharUmaVez();
        });
        linha.ContextMenu = menu;
        return linha;
    }

    /// <summary>Carrega os ícones aos poucos, com o menu já na tela (abre na hora mesmo com muitos apps).</summary>
    private void CarregarIcones()
    {
        if (_carregando || _fila.Count == 0) return;
        _carregando = true;
        Dispatcher.BeginInvoke(DispatcherPriority.Background, () =>
        {
            _carregando = false;
            for (int i = 0; i < 6 && _fila.Count > 0; i++)
            {
                var (imagem, caminho) = _fila.Dequeue();
                if (!Icones.TryGetValue(caminho, out var icone))
                {
                    icone = JanelasAbertas.Icone(caminho, 48);
                    Icones[caminho] = icone;
                }
                imagem.Source = icone;
            }
            if (!_fechando) CarregarIcones();
        });
    }

    // ------------------------------------------------------------------
    // Peças
    // ------------------------------------------------------------------

    /// <summary>Uma linha clicável, com realce ao passar o mouse ou focar pelo teclado.</summary>
    private Border Linha(FrameworkElement conteudo, Brush cor, Action acao)
    {
        TextElement.SetForeground(conteudo, cor);
        var linha = new Border
        {
            Child = conteudo, Padding = new Thickness(8, _v.Id == "Retro" ? 4 : 6, 8, _v.Id == "Retro" ? 4 : 6),
            CornerRadius = new CornerRadius(Math.Min(_v.Raio, 5)), Background = Brushes.Transparent,
            Cursor = Cursors.Hand, Focusable = true, FocusVisualStyle = null, Tag = acao,
        };
        void Realcar(bool ligado)
        {
            linha.Background = ligado ? _realce : Brushes.Transparent;
            TextElement.SetForeground(conteudo, ligado ? _textoRealce : cor);
        }
        linha.MouseEnter += (_, _) => Realcar(true);
        linha.MouseLeave += (_, _) => Realcar(linha.IsKeyboardFocused);
        linha.GotKeyboardFocus += (_, _) => { Realcar(true); linha.BringIntoView(); };
        linha.LostKeyboardFocus += (_, _) => Realcar(linha.IsMouseOver);
        linha.MouseLeftButtonUp += (_, _) => acao();
        linha.KeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter) { acao(); e.Handled = true; }
        };
        return linha;
    }

    private static FrameworkElement Rotulo(string glifo, string texto)
    {
        var painel = new StackPanel { Orientation = Orientation.Horizontal };
        if (glifo.Length > 0)
            painel.Children.Add(new TextBlock { Text = glifo, FontFamily = FonteDeIcones, FontSize = 14, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 8, 0) });
        painel.Children.Add(new TextBlock { Text = texto, VerticalAlignment = VerticalAlignment.Center });
        return painel;
    }

    private void Abrir(string comando, string argumentos)
    {
        FecharUmaVez();
        Rodar(comando, argumentos, comShell: true);
    }

    private void Confirmar(string pergunta, string titulo, string argumentos)
    {
        FecharUmaVez();
        if (MessageBox.Show(pergunta, titulo, MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes)
            Rodar("shutdown", argumentos);
    }

    private static void Rodar(string programa, string argumentos, bool comShell = false)
    {
        try
        {
            Process.Start(new ProcessStartInfo(programa, argumentos) { UseShellExecute = comShell, CreateNoWindow = !comShell })?.Dispose();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static Brush Pincel(Color cor)
    {
        var pincel = new SolidColorBrush(cor);
        pincel.Freeze();
        return pincel;
    }

    /// <summary>
    /// O Windows só deixa uma janela ir para a frente se o programa "tiver a vez".
    /// Ligando-se por um instante à janela que está na frente, o menu consegue o foco do teclado.
    /// </summary>
    private void TrazerParaFrente()
    {
        try
        {
            IntPtr eu = new WindowInteropHelper(this).Handle;
            IntPtr frente = GetForegroundWindow();
            uint deles = GetWindowThreadProcessId(frente, out _), meu = GetCurrentThreadId();
            bool ligou = frente != IntPtr.Zero && deles != meu && AttachThreadInput(meu, deles, true);
            SetForegroundWindow(eu);
            if (ligou) AttachThreadInput(meu, deles, false);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern bool AttachThreadInput(uint de, uint para, bool ligar);
    [DllImport("kernel32.dll")] private static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] private static extern short GetAsyncKeyState(int tecla);
    [DllImport("user32.dll")] private static extern bool GetCursorPos(out Janelas.PONTO ponto);
    [DllImport("user32.dll")] private static extern IntPtr WindowFromPoint(Janelas.PONTO ponto);
}
