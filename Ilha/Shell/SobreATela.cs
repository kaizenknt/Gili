using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace Ilha.Shell;

/// <summary>Cena que não desenha nada (para mostrar só o relógio por cima do papel de parede normal).</summary>
internal sealed class CenaVazia : Cena
{
    public override void Desenhar(DrawingContext dc, Size tamanho, ContextoCena c) { }
}

/// <summary>
/// Relógio (e data/frase) na área de trabalho, por cima do papel de parede normal.
/// É uma janela transparente e "atravessável": os ícones continuam aparecendo e funcionando.
/// Redesenha uma vez por segundo, então praticamente não gasta nada.
/// </summary>
internal sealed class RelogioNaTela : IDisposable
{
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly TelaDaCena _tela = new() { Cena = new CenaVazia() };
    private readonly Func<int> _monitor;
    private HwndSource? _fonte;
    private bool _oculto;
    private string _ultimo = "";

    public RelogioNaTela(Func<Config> configuracao, Func<int> monitor)
    {
        _tela.Configuracao = configuracao;
        _monitor = monitor;
        _relogio.Tick += (_, _) => Atualizar();
    }

    public void Iniciar()
    {
        try
        {
            var telas = Telas.Listar();
            if (telas.Count == 0) return;
            var area = telas[Math.Clamp(_monitor(), 0, telas.Count - 1)].Area;

            var parametros = new HwndSourceParameters("Ilha.Relogio")
            {
                WindowStyle = Janelas.WS_POPUP | Janelas.WS_VISIBLE,
                ExtendedWindowStyle = Janelas.WS_EX_NOACTIVATE | Janelas.WS_EX_TOOLWINDOW | Janelas.WS_EX_TRANSPARENT,
                UsesPerPixelTransparency = true,
            };
            parametros.SetPosition(area.Left, area.Top);
            parametros.SetSize(area.Largura, area.Altura);
            _fonte = new HwndSource(parametros) { SizeToContent = SizeToContent.Manual, RootVisual = _tela };
            if (_fonte.CompositionTarget != null) _fonte.CompositionTarget.BackgroundColor = Colors.Transparent;
            _tela.Contexto.PixelsPorDip = _fonte.CompositionTarget?.TransformToDevice.M11 ?? 1;

            AreaDeTrabalho.ManterAcimaDoFundo(_fonte.Handle);
            Atualizar();
            _relogio.Start();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    /// <summary>Esconde durante jogos e vídeos em tela cheia.</summary>
    public void Ocultar(bool ocultar)
    {
        _oculto = ocultar;
        if (_fonte != null) Janelas.ShowWindow(_fonte.Handle, ocultar ? 0 : Janelas.SW_SHOWNA);
    }

    private void Atualizar()
    {
        if (_fonte == null || _oculto) return;
        AreaDeTrabalho.ManterAcimaDoFundo(_fonte.Handle); // abaixo de todas as janelas, acima do papel de parede

        // Só redesenha quando o que aparece mudou (o minuto, ou as opções)
        var agora = DateTime.Now;
        var cfg = _tela.Configuracao?.Invoke();
        string atual = $"{agora:yyyyMMddHHmm}|{cfg?.RelogioEstilo}|{cfg?.RelogioPosicao}|{cfg?.RelogioData}|{cfg?.TextoNaTela}";
        if (cfg?.RelogioEstilo == "Analogico") atual += agora.Second; // o analógico tem ponteiro de segundos
        if (atual == _ultimo) return;
        _ultimo = atual;
        _tela.Contexto.Agora = agora;
        _tela.InvalidateVisual();
    }

    public void Dispose()
    {
        _relogio.Stop();
        try
        {
            if (_fonte != null) _fonte.RootVisual = null;
            _fonte?.Dispose();
        }
        catch (Exception ex) { Registro.Erro(ex); }
        _fonte = null;
    }
}

/// <summary>
/// Rastro que segue o mouse (cometa, faíscas ou bolhas).
/// É uma janelinha de 480 px em volta do cursor e não recebe cliques. O desenho é feito
/// direto nos pixels e entregue ao Windows junto com a posição (UpdateLayeredWindow), numa
/// chamada só: assim a janela nunca aparece no lugar novo com o desenho antigo (era isso que piscava).
/// Parado, só confere o mouse 8 vezes por segundo e não desenha nada.
/// </summary>
internal sealed class RastroDoMouse : IDisposable
{
    private const int Lado = 480;          // tamanho da janelinha, em pixels
    private const int Folga = 130;         // o cursor chegou a esta distância da beirada: a janelinha se recentra
    private const double Vida = 0.5;       // segundos que cada ponto dura

    private sealed class Ponto
    {
        public double X, Y, VX, VY, Nascimento;
    }

    private readonly DispatcherTimer _timer = new(DispatcherPriority.Render);
    private readonly Stopwatch _tempo = Stopwatch.StartNew();
    private readonly List<Ponto> _pontos = new();
    private readonly Random _aleatorio = new();
    private readonly int[] _pixels = new int[Lado * Lado]; // BGRA com alfa já multiplicado
    private readonly string _estilo;
    private readonly Color _cor, _claro;
    private IntPtr _janela, _memoria, _bitmap, _bitmapAntigo, _bits;
    private double _escala = 1;
    private Janelas.PONTO _ultimo;
    private double _ultimoQuadro;
    private bool _oculto, _temAlgo, _posicionada;
    private int _janelaX, _janelaY;

    public RastroDoMouse(string estilo, Color cor)
    {
        _estilo = estilo;
        _cor = cor;
        _claro = Color.FromRgb(
            (byte)(cor.R + (255 - cor.R) * 0.6), (byte)(cor.G + (255 - cor.G) * 0.6), (byte)(cor.B + (255 - cor.B) * 0.6));
        _timer.Tick += (_, _) => Quadro();
    }

    public void Iniciar()
    {
        try
        {
            _janela = CreateWindowEx(
                WS_EX_LAYERED | Janelas.WS_EX_NOACTIVATE | Janelas.WS_EX_TOOLWINDOW | Janelas.WS_EX_TRANSPARENT | Janelas.WS_EX_TOPMOST,
                "Static", "Ilha.Rastro", Janelas.WS_POPUP, -10000, -10000, Lado, Lado,
                IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
            if (_janela == IntPtr.Zero) throw new InvalidOperationException("Não consegui criar a janela do rastro.");

            // Um bitmap de 32 bits na memória, criado uma vez só
            IntPtr tela = GetDC(IntPtr.Zero);
            _memoria = CreateCompatibleDC(tela);
            ReleaseDC(IntPtr.Zero, tela);
            var info = new BITMAPINFOHEADER
            {
                biSize = Marshal.SizeOf<BITMAPINFOHEADER>(), biWidth = Lado, biHeight = -Lado, // negativo = de cima para baixo
                biPlanes = 1, biBitCount = 32,
            };
            _bitmap = CreateDIBSection(_memoria, ref info, 0, out _bits, IntPtr.Zero, 0);
            if (_bitmap == IntPtr.Zero || _bits == IntPtr.Zero) throw new InvalidOperationException("Não consegui criar o bitmap do rastro.");
            _bitmapAntigo = SelectObject(_memoria, _bitmap);

            uint dpi = GetDpiForWindow(_janela);
            _escala = dpi > 0 ? dpi / 96.0 : 1;

            Janelas.ShowWindow(_janela, Janelas.SW_SHOWNA);
            Janelas.GetCursorPos(out _ultimo);
            Registro.Info("Rastro do mouse: versão 3 (janela parada, desenho direto)");
            _timer.Interval = TimeSpan.FromMilliseconds(120);
            _timer.Start();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Dispose();
        }
    }

    /// <summary>Some durante jogos e vídeos em tela cheia.</summary>
    public void Ocultar(bool ocultar)
    {
        _oculto = ocultar;
        _pontos.Clear();
        if (_janela != IntPtr.Zero) Janelas.ShowWindow(_janela, ocultar ? 0 : Janelas.SW_SHOWNA);
    }

    private void Quadro()
    {
        if (_janela == IntPtr.Zero || _oculto || !Janelas.GetCursorPos(out var cursor)) return;
        double agora = _tempo.Elapsed.TotalSeconds;
        double dt = Math.Clamp(agora - _ultimoQuadro, 0.001, 0.1);
        _ultimoQuadro = agora;

        bool moveu = cursor.X != _ultimo.X || cursor.Y != _ultimo.Y;
        if (moveu)
        {
            // Pontos novos ao longo do caminho (para o rastro não ficar "picotado" em movimentos rápidos)
            double dx = cursor.X - _ultimo.X, dy = cursor.Y - _ultimo.Y;
            double distancia = Math.Sqrt(dx * dx + dy * dy);
            // Salto grande (troca de monitor, jogo prendendo o mouse): começa do zero em vez de riscar a tela
            if (distancia > Lado) _pontos.Clear();
            int passos = distancia > Lado ? 1 : Math.Clamp((int)(distancia / (9 * _escala)), 1, 6);
            for (int i = 1; i <= passos; i++)
            {
                var p = new Ponto { X = _ultimo.X + dx * i / passos, Y = _ultimo.Y + dy * i / passos, Nascimento = agora };
                if (passos == 1) { p.X = cursor.X; p.Y = cursor.Y; }
                if (_estilo == "Faiscas")
                {
                    p.VX = (_aleatorio.NextDouble() - 0.5) * 120 * _escala;
                    p.VY = (_aleatorio.NextDouble() - 0.3) * 120 * _escala;
                }
                else if (_estilo == "Bolhas")
                {
                    p.VX = (_aleatorio.NextDouble() - 0.5) * 30 * _escala;
                    p.VY = (-30 - _aleatorio.NextDouble() * 50) * _escala;
                }
                _pontos.Add(p);
            }
            if (_pontos.Count > 90) _pontos.RemoveRange(0, _pontos.Count - 90);
            _ultimo = cursor;
        }

        _pontos.RemoveAll(p => agora - p.Nascimento > Vida);
        foreach (var p in _pontos)
        {
            p.X += p.VX * dt;
            p.Y += p.VY * dt;
            if (_estilo == "Faiscas") p.VY += 260 * _escala * dt; // as faíscas caem
        }

        // Parado e sem nada na tela: confere o mouse só de vez em quando
        bool ativo = _pontos.Count > 0;
        _timer.Interval = TimeSpan.FromMilliseconds(ativo ? 16 : 120);
        if (!ativo && !_temAlgo) return;

        // A janelinha fica parada enquanto o cursor anda no miolo dela; só se recentra quando ele
        // chega perto da beirada. Assim quase nenhum quadro move a janela, e quando move,
        // desenho e posição vão juntos para o Windows.
        if (!_posicionada
            || cursor.X < _janelaX + Folga || cursor.X > _janelaX + Lado - Folga
            || cursor.Y < _janelaY + Folga || cursor.Y > _janelaY + Lado - Folga)
        {
            _janelaX = cursor.X - Lado / 2;
            _janelaY = cursor.Y - Lado / 2;
            _posicionada = true;
        }
        Desenhar(_janelaX, _janelaY, agora);
        Entregar(_janelaX, _janelaY);
        _temAlgo = ativo;
    }

    // ------------------------------------------------------------------
    // Desenho direto nos pixels (círculos com borda suave)
    // ------------------------------------------------------------------

    private void Desenhar(int origemX, int origemY, double agora)
    {
        Array.Clear(_pixels);
        foreach (var p in _pontos)
        {
            double idade = Math.Clamp((agora - p.Nascimento) / Vida, 0, 1);
            double opacidade = (1 - idade) * 0.85;
            double cx = p.X - origemX, cy = p.Y - origemY;
            switch (_estilo)
            {
                case "Faiscas":
                    Circulo(cx, cy, 2.2 * (1 - idade * 0.6) * _escala, 0, idade < 0.35 ? _claro : _cor, opacidade);
                    break;
                case "Bolhas":
                    Circulo(cx, cy, (3 + idade * 7) * _escala, 1.4 * _escala, _claro, opacidade);
                    break;
                default: // Cometa
                    Circulo(cx, cy, 5.5 * (1 - idade) * _escala, 0, _cor, opacidade);
                    break;
            }
        }
    }

    /// <summary>Círculo cheio (aro = 0) ou só o contorno (aro = espessura), misturado por cima do que já tem.</summary>
    private void Circulo(double cx, double cy, double raio, double aro, Color cor, double opacidade)
    {
        if (raio <= 0.05 || opacidade <= 0.01) return;
        double alcance = raio + aro / 2 + 1;
        int x0 = Math.Max(0, (int)(cx - alcance)), x1 = Math.Min(Lado - 1, (int)(cx + alcance) + 1);
        int y0 = Math.Max(0, (int)(cy - alcance)), y1 = Math.Min(Lado - 1, (int)(cy + alcance) + 1);
        for (int y = y0; y <= y1; y++)
        {
            double dy = y + 0.5 - cy;
            int linha = y * Lado;
            for (int x = x0; x <= x1; x++)
            {
                double dx = x + 0.5 - cx;
                double d = Math.Sqrt(dx * dx + dy * dy);
                double cobertura = aro > 0 ? aro / 2 + 0.5 - Math.Abs(d - raio) : raio + 0.5 - d;
                if (cobertura <= 0) continue;
                double a = Math.Min(cobertura, 1) * opacidade;

                int antes = _pixels[linha + x];
                double resto = 1 - a;
                int af = (int)(a * 255 + ((antes >> 24) & 0xFF) * resto);
                int rf = (int)(cor.R * a + ((antes >> 16) & 0xFF) * resto);
                int gf = (int)(cor.G * a + ((antes >> 8) & 0xFF) * resto);
                int bf = (int)(cor.B * a + (antes & 0xFF) * resto);
                _pixels[linha + x] = (af << 24) | (rf << 16) | (gf << 8) | bf;
            }
        }
    }

    private void Entregar(int x, int y)
    {
        Marshal.Copy(_pixels, 0, _bits, _pixels.Length);
        var destino = new Janelas.PONTO { X = x, Y = y };
        var tamanho = new Janelas.PONTO { X = Lado, Y = Lado };
        var origem = new Janelas.PONTO();
        var mistura = new BLENDFUNCTION { SourceConstantAlpha = 255, AlphaFormat = 1 }; // AC_SRC_ALPHA
        UpdateLayeredWindow(_janela, IntPtr.Zero, ref destino, ref tamanho, _memoria, ref origem, 0, ref mistura, 2); // ULW_ALPHA
    }

    public void Dispose()
    {
        _timer.Stop();
        try
        {
            if (_memoria != IntPtr.Zero)
            {
                if (_bitmapAntigo != IntPtr.Zero) SelectObject(_memoria, _bitmapAntigo);
                DeleteDC(_memoria);
            }
            if (_bitmap != IntPtr.Zero) DeleteObject(_bitmap);
            if (_janela != IntPtr.Zero) DestroyWindow(_janela);
        }
        catch (Exception ex) { Registro.Erro(ex); }
        _memoria = _bitmap = _bitmapAntigo = _bits = _janela = IntPtr.Zero;
    }

    private const int WS_EX_LAYERED = 0x80000;

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFOHEADER
    {
        public int biSize, biWidth, biHeight;
        public short biPlanes, biBitCount;
        public int biCompression, biSizeImage, biXPelsPerMeter, biYPelsPerMeter, biClrUsed, biClrImportant;
    }

    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    private struct BLENDFUNCTION
    {
        public byte BlendOp, BlendFlags, SourceConstantAlpha, AlphaFormat;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateWindowEx(int estiloEx, string classe, string titulo, int estilo,
        int x, int y, int largura, int altura, IntPtr pai, IntPtr menu, IntPtr instancia, IntPtr parametro);

    [DllImport("user32.dll")]
    private static extern bool DestroyWindow(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);

    [DllImport("user32.dll")]
    private static extern bool UpdateLayeredWindow(IntPtr hwnd, IntPtr dcDestino, ref Janelas.PONTO destino, ref Janelas.PONTO tamanho,
        IntPtr dcOrigem, ref Janelas.PONTO origem, int corChave, ref BLENDFUNCTION mistura, int flags);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateCompatibleDC(IntPtr dc);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateDIBSection(IntPtr dc, ref BITMAPINFOHEADER info, uint uso, out IntPtr bits, IntPtr secao, uint deslocamento);

    [DllImport("gdi32.dll")]
    private static extern IntPtr SelectObject(IntPtr dc, IntPtr objeto);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteObject(IntPtr objeto);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteDC(IntPtr dc);
}

/// <summary>Funções do Windows usadas pelas janelinhas que ficam por cima da tela.</summary>
internal static class Janelas
{
    public const int WS_POPUP = unchecked((int)0x80000000), WS_VISIBLE = 0x10000000;
    public const int WS_EX_NOACTIVATE = 0x08000000, WS_EX_TOOLWINDOW = 0x80, WS_EX_TRANSPARENT = 0x20, WS_EX_TOPMOST = 0x8;
    public const int SW_SHOWNA = 8;
    public const uint SWP_NOSIZE = 0x1, SWP_NOACTIVATE = 0x10;
    public static readonly IntPtr HWND_TOPMOST = new(-1);

    [StructLayout(LayoutKind.Sequential)]
    public struct PONTO
    {
        public int X, Y;
    }

    [DllImport("user32.dll")]
    public static extern bool GetCursorPos(out PONTO ponto);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hwnd, int comando);

    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hwnd, IntPtr depois, int x, int y, int largura, int altura, uint flags);
}
