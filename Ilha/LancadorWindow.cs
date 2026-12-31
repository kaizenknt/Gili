using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Ilha.Shell;

namespace Ilha;

/// <summary>
/// Lançador de apps em tela cheia: uma grade com os programas do menu Iniciar e uma busca.
/// No modo "cartões" (estilo Console) os itens são grandes, para usar de longe com as setas do teclado.
/// Só existe enquanto está aberto: fechou, não gasta nada.
/// </summary>
public sealed class LancadorWindow : Window
{
    private static List<ItemLancador>? _apps;   // lista guardada entre aberturas
    private List<ItemLancador>? _jogos;          // jogos da Steam e da Epic (só no modo cartões)
    private readonly DispatcherTimer _controle = new() { Interval = TimeSpan.FromMilliseconds(110) };
    private int _direcaoAnterior;
    private ushort _botoesAnteriores;
    private DateTime _ultimaRepeticao;

    private readonly bool _cartoes;
    private readonly bool _blocos; // tela Iniciar de blocos coloridos (estilo Windows 8)
    private static readonly string[] CoresDosBlocos = { "#2D89EF", "#00A300", "#DA532C", "#7E3878", "#00ABA9", "#B91D47", "#E3A21A", "#603CBA" };
    private readonly WrapPanel _grade = new() { HorizontalAlignment = HorizontalAlignment.Center };
    private readonly TextBox _busca = new();
    private readonly Brush _texto = Brushes.White;
    private readonly Brush _fundoItem = new SolidColorBrush(Color.FromArgb(0x00, 0xFF, 0xFF, 0xFF));
    private readonly Brush _fundoFoco;
    private bool _fechando;

    public LancadorWindow(bool cartoes, Color acento, bool blocos = false)
    {
        _cartoes = cartoes;
        _blocos = blocos;
        _fundoFoco = new SolidColorBrush(Color.FromArgb(0x59, acento.R, acento.G, acento.B));

        Title = "Apps";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = new SolidColorBrush(blocos ? Color.FromArgb(0xFA, 0x18, 0x00, 0x52) : Color.FromArgb(0xEB, 0x0E, 0x0E, 0x12));
        ShowInTaskbar = false;
        Topmost = true;
        Left = 0;
        Top = 0;
        Width = SystemParameters.PrimaryScreenWidth;
        Height = SystemParameters.PrimaryScreenHeight;
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI");
        Foreground = _texto;

        Content = Montar();

        Loaded += (_, _) =>
        {
            JanelasAbertas.TrazerParaFrente(new System.Windows.Interop.WindowInteropHelper(this).Handle); // vale também quando abre pela tecla Windows
            Activate();
            _busca.Focus();
            Preencher("");
            if (_cartoes) _controle.Start(); // controle de videogame (padrão Xbox)
        };
        _controle.Tick += (_, _) => LerControle();
        Closed += (_, _) => _controle.Stop();
        Deactivated += (_, _) => FecharUmaVez();
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape) FecharUmaVez();
        };
        MouseLeftButtonUp += (_, e) =>
        {
            if (e.OriginalSource == this || e.OriginalSource is ScrollViewer or WrapPanel or DockPanel) FecharUmaVez();
        };
    }

    private void FecharUmaVez()
    {
        if (_fechando) return;
        _fechando = true;
        Close();
    }

    private UIElement Montar()
    {
        var tudo = new DockPanel { Margin = new Thickness(60, 50, 60, 40), Background = Brushes.Transparent };

        _busca.Width = 420;
        _busca.FontSize = 17;
        _busca.Padding = new Thickness(14, 9, 14, 9);
        _busca.Foreground = _texto;
        _busca.CaretBrush = _texto;
        _busca.Background = new SolidColorBrush(Color.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
        _busca.BorderThickness = new Thickness(0);
        _busca.HorizontalAlignment = HorizontalAlignment.Center;
        _busca.Margin = new Thickness(0, 0, 0, 28);
        _busca.ToolTip = "Digite para procurar. Enter abre o primeiro; seta para baixo vai para a grade.";
        _busca.TextChanged += (_, _) => Preencher(_busca.Text);
        _busca.PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter && _grade.Children.Count > 0 && _grade.Children[0] is FrameworkElement { Tag: string caminho })
            {
                Abrir(caminho);
                e.Handled = true;
            }
            else if (e.Key == Key.Down && _grade.Children.Count > 0)
            {
                (_grade.Children[0] as UIElement)?.Focus();
                e.Handled = true;
            }
        };
        if (_blocos)
        {
            // Título grande e fino no canto, como na tela Iniciar do Windows 8
            var titulo = new TextBlock { Text = "Iniciar", FontSize = 44, FontWeight = FontWeights.Light, Foreground = _texto, Margin = new Thickness(8, 0, 0, 10) };
            DockPanel.SetDock(titulo, Dock.Top);
            tudo.Children.Add(titulo);
        }
        DockPanel.SetDock(_busca, Dock.Top);
        tudo.Children.Add(_busca);

        KeyboardNavigation.SetDirectionalNavigation(_grade, KeyboardNavigationMode.Contained);
        tudo.Children.Add(new ScrollViewer
        {
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = _grade,
            Background = Brushes.Transparent,
        });
        return tudo;
    }

    // ------------------------------------------------------------------

    private void Preencher(string filtro)
    {
        _apps = AppsDoSistema.Listar(); // inclui os apps da Store
        if (_cartoes) _jogos ??= BibliotecaDeJogos.Listar();
        filtro = filtro.Trim();
        _grade.Children.Clear();

        // No modo cartões os jogos vêm primeiro
        var itens = _cartoes ? _jogos!.Concat(_apps) : _apps;
        foreach (var item in itens)
        {
            if (filtro.Length > 0 && !item.Nome.Contains(filtro, StringComparison.CurrentCultureIgnoreCase)) continue;
            _grade.Children.Add(CriarItem(item));
            if (_grade.Children.Count >= 160) break;
        }
    }

    private FrameworkElement CriarItem(ItemLancador dados)
    {
        string nome = dados.Nome, caminho = dados.Comando;
        bool comCapa = dados.Capa != null;
        double lado = _cartoes ? 84 : 48;
        var imagem = new Image { Width = lado, Height = lado, HorizontalAlignment = HorizontalAlignment.Center };
        var conteudo = new StackPanel { VerticalAlignment = VerticalAlignment.Center };

        if (comCapa)
        {
            // Capa do jogo ocupando o cartão, com cantos arredondados
            imagem.Width = 170;
            imagem.Height = 255;
            imagem.Stretch = Stretch.UniformToFill;
            imagem.Clip = new RectangleGeometry(new Rect(0, 0, 170, 255), 14, 14);
            conteudo.Children.Add(imagem);
        }
        else
        {
            conteudo.Children.Add(imagem);
            conteudo.Children.Add(new TextBlock
            {
                Text = nome,
                FontSize = _cartoes ? 16 : 12,
                FontWeight = _cartoes ? FontWeights.SemiBold : FontWeights.Normal,
                Foreground = _texto,
                TextAlignment = TextAlignment.Center,
                TextTrimming = TextTrimming.CharacterEllipsis,
                TextWrapping = TextWrapping.Wrap,
                MaxHeight = _cartoes ? 44 : 34,
                Margin = new Thickness(6, 10, 6, 0),
            });
        }

        var item = new Border
        {
            Width = comCapa ? 186 : _cartoes ? 220 : 118,
            Height = comCapa ? 271 : _cartoes ? 180 : 112,
            Margin = new Thickness(_cartoes ? 10 : 6),
            CornerRadius = new CornerRadius(_cartoes ? 18 : 12),
            Background = _cartoes ? new SolidColorBrush(Color.FromArgb(0x1F, 0xFF, 0xFF, 0xFF)) : _fundoItem,
            Child = conteudo,
            Cursor = Cursors.Hand,
            Focusable = true,
            FocusVisualStyle = null,
            Tag = caminho,
            ToolTip = nome,
        };
        if (_blocos && !comCapa)
        {
            // Bloco quadrado de cor cheia; as cores se revezam
            item.Width = 150;
            item.Height = 150;
            item.Margin = new Thickness(3);
            item.CornerRadius = new CornerRadius(0);
            item.Background = new SolidColorBrush((Color)ColorConverter.ConvertFromString(CoresDosBlocos[_grade.Children.Count % CoresDosBlocos.Length]));
        }
        var normal = item.Background;
        item.MouseEnter += (_, _) => item.Background = _fundoFoco;
        item.MouseLeave += (_, _) => { if (!item.IsKeyboardFocused) item.Background = normal; };
        item.GotKeyboardFocus += (_, _) =>
        {
            item.Background = _fundoFoco;
            item.BringIntoView();
        };
        item.LostKeyboardFocus += (_, _) => item.Background = normal;
        item.MouseLeftButtonUp += (_, e) =>
        {
            e.Handled = true;
            Abrir(caminho);
        };
        item.KeyDown += (_, e) =>
        {
            if (e.Key is Key.Enter or Key.Space)
            {
                e.Handled = true;
                Abrir(caminho);
            }
        };

        // A imagem é carregada depois, com calma, para a grade aparecer na hora
        Dispatcher.InvokeAsync(() =>
        {
            try
            {
                if (comCapa)
                {
                    var capa = new BitmapImage();
                    capa.BeginInit();
                    capa.UriSource = new Uri(dados.Capa!, UriKind.Absolute);
                    capa.DecodePixelWidth = 340; // não guarda a imagem inteira na memória
                    capa.CacheOption = BitmapCacheOption.OnLoad;
                    capa.EndInit();
                    capa.Freeze();
                    imagem.Source = capa;
                }
                else
                {
                    string origem = dados.Icone ?? caminho;
                    imagem.Source = ItensDoShell.Icone(origem, (int)(lado * 2)) ?? JanelasAbertas.Icone(origem, 64);
                }
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
        }, DispatcherPriority.Background);
        return item;
    }

    // ------------------------------------------------------------------
    // Controle de videogame (padrão Xbox): direcional ou analógico escolhem, A abre, B fecha
    // ------------------------------------------------------------------

    private void LerControle()
    {
        XINPUT_STATE estado = default;
        bool achou = false;
        try
        {
            for (uint i = 0; i < 4 && !achou; i++) achou = XInputGetState(i, out estado) == 0;
        }
        catch (Exception)
        {
            _controle.Stop(); // este Windows não tem a biblioteca de controle
            return;
        }
        if (!achou) return;

        var c = estado.Gamepad;
        const int zona = 16000;
        int direcao = (c.wButtons & 0x4) != 0 || c.sThumbLX < -zona ? 1      // esquerda
                    : (c.wButtons & 0x8) != 0 || c.sThumbLX > zona ? 2       // direita
                    : (c.wButtons & 0x1) != 0 || c.sThumbLY > zona ? 3       // cima
                    : (c.wButtons & 0x2) != 0 || c.sThumbLY < -zona ? 4      // baixo
                    : 0;

        // Anda uma vez ao apertar, e repete devagar se ficar segurando
        if (direcao != 0 && (direcao != _direcaoAnterior || DateTime.Now - _ultimaRepeticao > TimeSpan.FromMilliseconds(260)))
        {
            _ultimaRepeticao = DateTime.Now;
            if (Keyboard.FocusedElement is not Border && _grade.Children.Count > 0)
                (_grade.Children[0] as UIElement)?.Focus();
            else
                (Keyboard.FocusedElement as UIElement)?.MoveFocus(new TraversalRequest(direcao switch
                {
                    1 => FocusNavigationDirection.Left,
                    2 => FocusNavigationDirection.Right,
                    3 => FocusNavigationDirection.Up,
                    _ => FocusNavigationDirection.Down,
                }));
        }
        _direcaoAnterior = direcao;

        ushort apertados = (ushort)(c.wButtons & ~_botoesAnteriores);
        _botoesAnteriores = c.wButtons;
        if ((apertados & 0x1000) != 0 && Keyboard.FocusedElement is Border { Tag: string comando }) Abrir(comando); // A
        else if ((apertados & 0x2000) != 0) FecharUmaVez();                                                          // B
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct XINPUT_GAMEPAD
    {
        public ushort wButtons;
        public byte bLeftTrigger, bRightTrigger;
        public short sThumbLX, sThumbLY, sThumbRX, sThumbRY;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct XINPUT_STATE
    {
        public uint dwPacketNumber;
        public XINPUT_GAMEPAD Gamepad;
    }

    [DllImport("xinput1_4.dll")]
    private static extern uint XInputGetState(uint indice, out XINPUT_STATE estado);

    private void Abrir(string caminho)
    {
        try
        {
            Process.Start(new ProcessStartInfo(caminho) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        FecharUmaVez();
    }
}
