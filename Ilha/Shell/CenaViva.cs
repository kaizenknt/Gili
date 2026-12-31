using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;

namespace Ilha.Shell;

/// <summary>
/// Papel de parede vivo: desenha a cena atrás dos ícones da área de trabalho.
///
/// A cena é criada desde o início como janela FILHA da área de trabalho, com transparência
/// por camada. No Windows 11 24H2 em diante só esse tipo de janela é desenhado ali
/// (é o mesmo tipo da janela dos ícones); uma janela comum do WPF não vira isso depois de criada.
/// Pausa sozinha quando uma janela está maximizada ou em tela cheia.
/// </summary>
internal sealed class CenaViva : IDisposable
{
    private readonly DispatcherTimer _quadros = new(DispatcherPriority.Render);
    private readonly DispatcherTimer _vigia = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly Stopwatch _relogio = Stopwatch.StartNew();
    private readonly TelaDaCena _tela = new();
    private readonly Func<int> _monitor;
    private readonly Func<bool> _pausarMaximizado;
    private readonly AudioDoSistema? _audio;
    private HwndSource? _fonte;
    private NativeMethods.RECT _area;
    private IntPtr _hwnd;
    private double _ultimoTempo;
    private bool _pausado;
    private int _ciclosDeVigia;

    public CenaViva(InfoCena info, Func<Config> configuracao, Func<int> monitor, int quadrosPorSegundo, Func<bool> pausarMaximizado)
    {
        _monitor = monitor;
        _pausarMaximizado = pausarMaximizado;
        _tela.Configuracao = configuracao;
        _tela.Cena = info.Criar();
        if (info.UsaAudio) _audio = new AudioDoSistema();

        _quadros.Interval = TimeSpan.FromMilliseconds(1000.0 / Math.Clamp(quadrosPorSegundo, 15, 60));
        _quadros.Tick += (_, _) => Quadro();
        _vigia.Tick += (_, _) => Vigiar();
    }

    // Jeitos de colocar a cena atrás dos ícones. Cada versão do Windows aceita um; em vez de
    // adivinhar, a cena testa um por um (pinta a tela de uma cor e confere se ela apareceu de verdade).
    private sealed record Jeito(string Nome, bool DentroDaWorkerW, int Camada, bool PorCima = false); // Camada: 0 nenhuma, 1 por pixel, 2 simples

    private static readonly Jeito[] Jeitos =
    {
        new("dentro da WorkerW, janela comum", true, 0),
        new("no Progman, camada simples", false, 2),
        new("no Progman, janela comum", false, 0),
        new("dentro da WorkerW, camada simples", true, 2),
        new("dentro da WorkerW, camada por pixel", true, 1),
        new("no Progman, camada por pixel", false, 1),
        // Último recurso (funciona em qualquer versão): a cena fica por cima da área de trabalho,
        // abaixo de todas as janelas, e os ícones da área de trabalho ficam escondidos.
        new("por cima da área de trabalho, ícones escondidos", false, 2, PorCima: true),
    };

    private bool _porCima;

    private static string ArquivoDoJeito => Path.Combine(Config.Pasta, "papel-vivo-jeito.txt");
    private bool _encerrado;

    /// <summary>Cria a cena atrás dos ícones e começa a animar.</summary>
    public async void Iniciar()
    {
        try
        {
            var telas = Telas.Listar();
            if (telas.Count == 0) return;
            _area = telas[Math.Clamp(_monitor(), 0, telas.Count - 1)].Area;

            IntPtr pai = AreaDeTrabalho.Preparar();
            if (pai == IntPtr.Zero)
            {
                Registro.Erro(new InvalidOperationException("Não achei a camada do papel de parede."));
                return;
            }

            if (!AreaDeTrabalho.ModoNovo)
            {
                // Windows mais antigo: só existe um jeito, e ele funciona
                Criar(pai, 0, false);
            }
            else
            {
                var notas = new System.Text.StringBuilder("Teste de visibilidade:");
                int guardado = JeitoGuardado();
                bool achou = false;

                if (guardado >= 0)
                {
                    achou = TentarCriar(Jeitos[guardado], pai);
                    notas.Append($" usando o jeito já testado ({Jeitos[guardado].Nome}).");
                }

                for (int i = 0; i < Jeitos.Length && !achou && !_encerrado; i++)
                {
                    if (!TentarCriar(Jeitos[i], pai))
                    {
                        notas.Append($"\n  {Jeitos[i].Nome}: não deu para criar");
                        continue;
                    }

                    // Pinta tudo de uma cor e vê se ela chegou à tela
                    _tela.CorDeTeste = CorDeTeste;
                    _tela.InvalidateVisual();
                    await Task.Delay(700);
                    if (_encerrado) return;
                    int vistos = PontosComACor();
                    notas.Append($"\n  {Jeitos[i].Nome}: {(vistos >= 2 ? "APARECEU" : "não apareceu")} ({vistos} de 55 pontos; {_amostra})");

                    if (vistos >= 2)
                    {
                        achou = true;
                        try { File.WriteAllText(ArquivoDoJeito, $"{Environment.OSVersion.Version.Build}|{i}"); } catch { }
                    }
                    else
                    {
                        Fechar();
                    }
                }

                _tela.CorDeTeste = null;
                AreaDeTrabalho.Notas = notas.ToString();
                if (!achou)
                {
                    notas.Append("\n  Nenhum jeito funcionou: papel vivo desligado para não gastar à toa.");
                    AreaDeTrabalho.Notas = notas.ToString();
                    AreaDeTrabalho.Diagnosticar(IntPtr.Zero);
                    return;
                }
            }

            if (_fonte == null || _encerrado) return;
            if (_porCima) AreaDeTrabalho.MostrarIcones(false); // ficariam cobertos pela cena
            AreaDeTrabalho.Diagnosticar(_hwnd);
            _tela.Contexto.PixelsPorDip = _fonte.CompositionTarget?.TransformToDevice.M11 ?? 1;
            _tela.InvalidateVisual();
            _audio?.Iniciar();
            _quadros.Start();
            _vigia.Start();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private static readonly Color CorDeTeste = Color.FromRgb(255, 0, 255);

    private static int JeitoGuardado()
    {
        try
        {
            var partes = File.ReadAllText(ArquivoDoJeito).Trim().Split('|');
            if (partes.Length == 2 && partes[0] == Environment.OSVersion.Version.Build.ToString()
                && int.TryParse(partes[1], out int i) && i >= 0 && i < Jeitos.Length)
                return i;
        }
        catch
        {
            // ainda não testou
        }
        return -1;
    }

    private bool TentarCriar(Jeito jeito, IntPtr progman)
    {
        try
        {
            IntPtr pai = progman;
            if (jeito.DentroDaWorkerW)
            {
                pai = AreaDeTrabalho.PapelNormal();
                if (pai == IntPtr.Zero) return false;
            }
            Criar(pai, jeito.Camada, jeito.PorCima);
            return true;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Fechar();
            return false;
        }
    }

    private void Criar(IntPtr pai, int camada, bool porCima)
    {
        Fechar();
        _porCima = porCima;
        var (x, y) = porCima ? (_area.Left, _area.Top) : AreaDeTrabalho.CantoNoPai(pai, _area);
        var parametros = new HwndSourceParameters("Ilha.CenaViva")
        {
            WindowStyle = porCima ? WS_POPUP | WS_VISIBLE : WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            // Por cima: fora do Alt+Tab. Ela mesma recebe os cliques, para ter o próprio menu de botão direito
            // (os ícones estão escondidos, então o menu normal da área de trabalho não abriria).
            ExtendedWindowStyle = porCima ? WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW : WS_EX_NOACTIVATE,
            UsesPerPixelTransparency = camada == 1,
        };
        if (!porCima) parametros.ParentWindow = pai;
        parametros.SetPosition(x, y);
        parametros.SetSize(_area.Largura, _area.Altura);

        _fonte = new HwndSource(parametros)
        {
            SizeToContent = SizeToContent.Manual,
            RootVisual = _tela,
        };
        if (_fonte.CompositionTarget != null) _fonte.CompositionTarget.BackgroundColor = Colors.Black;
        _hwnd = _fonte.Handle;
        if (camada == 2) AreaDeTrabalho.AlfaSimples(_hwnd);
        if (porCima) AreaDeTrabalho.ManterAcimaDoFundo(_hwnd);
        else AreaDeTrabalho.Reforcar(_hwnd, _area);
        _tela.ContextMenu = porCima ? MenuDaAreaDeTrabalho() : null;
    }

    /// <summary>Menu de botão direito da área de trabalho enquanto a cena está por cima.</summary>
    private static System.Windows.Controls.ContextMenu MenuDaAreaDeTrabalho()
    {
        var menu = new System.Windows.Controls.ContextMenu();
        void Item(string texto, Action acao)
        {
            var item = new System.Windows.Controls.MenuItem { Header = texto };
            item.Click += (_, _) =>
            {
                try { acao(); } catch (Exception ex) { Registro.Erro(ex); }
            };
            menu.Items.Add(item);
        }
        void Abrir(string alvo, string argumentos = "") =>
            Process.Start(new ProcessStartInfo(alvo, argumentos) { UseShellExecute = true });

        Item("Abrir a pasta Área de Trabalho", () => Abrir(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory)));
        Item("Explorador de Arquivos", () => Abrir("explorer.exe"));
        menu.Items.Add(new System.Windows.Controls.Separator());
        Item("Central de Personalização", () => { if (Environment.ProcessPath is { } exe) Abrir(exe, "--config"); });
        Item("Configurações de tela", () => Abrir("ms-settings:display"));
        menu.Items.Add(new System.Windows.Controls.Separator());
        Item("Desligar o papel animado (voltar os ícones)", () =>
        {
            var cfg = Config.Carregar();
            cfg.CenaAtiva = "";
            cfg.Salvar(); // a ilha percebe, fecha a cena e mostra os ícones de novo
        });
        return menu;
    }

    private void Fechar()
    {
        if (_fonte == null) return;
        try
        {
            _fonte.RootVisual = null;
            _fonte.Dispose();
        }
        catch (Exception ex) { Registro.Erro(ex); }
        _fonte = null;
        _hwnd = IntPtr.Zero;
    }

    private string _amostra = "";

    /// <summary>
    /// Em quantos pontos da tela a cor de teste está aparecendo de verdade. São 55 pontos, incluindo
    /// as bordas esquerda e direita, porque no meio costuma haver uma janela aberta na frente (a Central).
    /// </summary>
    private int PontosComACor()
    {
        int vistos = 0;
        IntPtr dc = GetDC(IntPtr.Zero);
        try
        {
            foreach (double fy in new[] { 0.15, 0.3, 0.45, 0.6, 0.75 })
            for (int i = 0; i <= 10; i++)
            {
                int x = i == 0 ? _area.Left + 3 : i == 10 ? _area.Right - 4 : _area.Left + _area.Largura * i / 10;
                uint cor = GetPixel(dc, x, _area.Top + (int)(_area.Altura * fy));
                int r = (int)(cor & 0xFF), g = (int)((cor >> 8) & 0xFF), b = (int)((cor >> 16) & 0xFF);
                if (r > 240 && g < 15 && b > 240) vistos++;
                if (i == 10 && fy == 0.45) _amostra = $"borda direita = #{r:X2}{g:X2}{b:X2}";
            }
        }
        finally
        {
            ReleaseDC(IntPtr.Zero, dc);
        }
        return vistos;
    }

    public void Dispose()
    {
        _encerrado = true;
        _quadros.Stop();
        _vigia.Stop();
        _audio?.Dispose();
        if (_porCima && _fonte != null) AreaDeTrabalho.MostrarIcones(true);
        Fechar();

        // Repinta o papel de parede normal no lugar da cena
        try
        {
            string atual = SistemaVisual.PapelAtual();
            if (File.Exists(atual)) SistemaVisual.DefinirPapelDeParede(atual);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    // ------------------------------------------------------------------

    private void Quadro()
    {
        double agora = _relogio.Elapsed.TotalSeconds;
        var contexto = _tela.Contexto;
        contexto.Delta = Math.Clamp(agora - _ultimoTempo, 0.001, 0.1);
        contexto.Tempo = agora;
        contexto.Agora = DateTime.Now;
        _ultimoTempo = agora;

        // Posição do cursor dentro da cena (em unidades WPF)
        if (GetCursorPos(out var cursor))
        {
            double escala = contexto.PixelsPorDip <= 0 ? 1 : contexto.PixelsPorDip;
            contexto.Cursor = new Point((cursor.X - _area.Left) / escala, (cursor.Y - _area.Top) / escala);
        }

        if (_audio != null)
        {
            _audio.Copiar(contexto.Faixas, out float graves);
            contexto.Graves = graves;
        }

        _tela.InvalidateVisual();
    }

    /// <summary>Mantém a cena no lugar e pausa quando a área de trabalho está coberta.</summary>
    private void Vigiar()
    {
        if (_hwnd == IntPtr.Zero) return;
        // Continua logo abaixo dos ícones (o Explorer às vezes reorganiza as janelas)
        if (_porCima) AreaDeTrabalho.ManterAcimaDoFundo(_hwnd);
        else AreaDeTrabalho.Reforcar(_hwnd, _area);
        if (_ciclosDeVigia == 3) AreaDeTrabalho.Diagnosticar(_hwnd);

        // Sem som ainda? Tenta escutar de novo a cada 5 segundos
        _ciclosDeVigia++;
        if (_audio != null && !_audio.Ativo && _ciclosDeVigia % 5 == 0) _audio.Iniciar();

        bool coberta = false;
        var frente = NativeMethods.GetForegroundWindow();
        if (frente != IntPtr.Zero && frente != _hwnd)
        {
            string classe = JanelasAbertas.Classe(frente);
            bool areaDeTrabalho = classe is "Progman" or "WorkerW" or "Shell_TrayWnd";
            if (!areaDeTrabalho && NativeMethods.MonitorFromWindow(frente, NativeMethods.MONITOR_DEFAULTTONEAREST)
                                   == MonitorDoPapel())
            {
                bool maximizada = IsZoomed(frente);
                bool telaCheia = NativeMethods.GetWindowRect(frente, out var r)
                                 && r.Left <= _area.Left && r.Top <= _area.Top && r.Right >= _area.Right && r.Bottom >= _area.Bottom;
                coberta = telaCheia || (maximizada && _pausarMaximizado());
            }
        }

        if (coberta && !_pausado)
        {
            _pausado = true;
            _quadros.Stop();
            _relogio.Stop();
        }
        else if (!coberta && _pausado)
        {
            _pausado = false;
            _relogio.Start();
            _quadros.Start();
        }
    }

    private IntPtr MonitorDoPapel()
    {
        var centro = new POINT { X = (_area.Left + _area.Right) / 2, Y = (_area.Top + _area.Bottom) / 2 };
        return MonitorFromPoint(centro, NativeMethods.MONITOR_DEFAULTTONEAREST);
    }

    private const int WS_CHILD = 0x40000000, WS_VISIBLE = 0x10000000, WS_CLIPSIBLINGS = 0x04000000;
    private const int WS_EX_NOACTIVATE = 0x08000000, WS_EX_TOOLWINDOW = 0x80;
    private const int WS_POPUP = unchecked((int)0x80000000);

    [StructLayout(LayoutKind.Sequential)]
    private struct POINT
    {
        public int X, Y;
    }

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);

    [DllImport("gdi32.dll")]
    private static extern uint GetPixel(IntPtr dc, int x, int y);

    [DllImport("user32.dll")]
    private static extern bool GetCursorPos(out POINT point);

    [DllImport("user32.dll")]
    private static extern bool IsZoomed(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromPoint(POINT point, uint flags);
}
