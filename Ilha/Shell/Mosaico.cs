using System.Runtime.InteropServices;
using System.Windows.Interop;
using System.Windows.Threading;

namespace Ilha.Shell;

/// <summary>
/// Organizador de janelas em mosaico (estilo Produtividade), feito no próprio sistema.
/// A janela principal fica à esquerda e as outras se empilham à direita.
/// Não fica verificando o tempo todo: só reorganiza quando uma janela abre, fecha,
/// minimiza ou termina de ser arrastada.
///
/// Atalhos:
///   Alt+Shift+Enter     a janela atual vira a principal
///   Alt+Shift+← / →     move a janela atual na ordem
///   Alt+Shift+↑ / ↓     muda o foco para a janela anterior / próxima
///   Alt+Shift+F         pausa / volta a organizar (janelas soltas)
/// </summary>
internal sealed class Mosaico : IDisposable
{
    private const int Espaco = 10;            // espaço entre as janelas (pixels)
    private const double ProporcaoPrincipal = 0.55;

    private readonly Func<int> _monitor;
    private readonly List<IntPtr> _ordem = new();
    private readonly DispatcherTimer _espera = new() { Interval = TimeSpan.FromMilliseconds(120) };
    private readonly WinEventDelegate _aoEvento;   // guardado para o Windows poder chamar
    private readonly List<IntPtr> _ganchos = new();
    private readonly HwndSource _mensagens;
    private bool _pausado;
    private bool _organizando;

    public Mosaico(Func<int> monitor)
    {
        _monitor = monitor;
        _espera.Tick += (_, _) =>
        {
            _espera.Stop();
            Organizar();
        };

        // Eventos do Windows que mudam o arranjo
        _aoEvento = AoEvento;
        foreach (var (de, ate) in new (uint, uint)[]
                 {
                     (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
                     (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                     (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                 })
            _ganchos.Add(SetWinEventHook(de, ate, IntPtr.Zero, _aoEvento, 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));

        // Janela invisível só para receber os atalhos de teclado
        _mensagens = new HwndSource(new HwndSourceParameters("Ilha.Mosaico") { ParentWindow = new IntPtr(-3) });
        _mensagens.AddHook(Mensagens);
        Atalho(1, VK_RETURN);
        Atalho(2, VK_LEFT);
        Atalho(3, VK_RIGHT);
        Atalho(4, VK_UP);
        Atalho(5, VK_DOWN);
        Atalho(6, 'F');

        Organizar();
    }

    public void Dispose()
    {
        _espera.Stop();
        foreach (var gancho in _ganchos) UnhookWinEvent(gancho);
        for (int i = 1; i <= 6; i++) UnregisterHotKey(_mensagens.Handle, i);
        _mensagens.Dispose();
    }

    // ------------------------------------------------------------------

    private void AoEvento(IntPtr gancho, uint evento, IntPtr hwnd, int objeto, int filho, uint thread, uint tempo)
    {
        if (objeto != OBJID_WINDOW || _organizando) return;
        // Junta vários eventos seguidos num só rearranjo
        _espera.Stop();
        _espera.Start();
    }

    /// <summary>Coloca as janelas do monitor no mosaico.</summary>
    public void Organizar()
    {
        if (_pausado) return;
        var telas = Telas.Listar();
        if (telas.Count == 0) return;
        var tela = telas[Math.Clamp(_monitor(), 0, telas.Count - 1)];
        var info = new NativeMethods.MONITORINFO { cbSize = Marshal.SizeOf<NativeMethods.MONITORINFO>() };
        if (!NativeMethods.GetMonitorInfo(tela.Handle, ref info)) return;
        var area = info.rcWork; // já sem a barra superior e o dock

        // Janelas que entram no mosaico: visíveis, redimensionáveis, não minimizadas, neste monitor
        var janelas = JanelasAbertas.Listar()
            .Select(j => j.Hwnd)
            .Where(h => !IsIconic(h) && !IsZoomed(h) && Redimensionavel(h)
                        && NativeMethods.MonitorFromWindow(h, NativeMethods.MONITOR_DEFAULTTONEAREST) == tela.Handle)
            .ToList();

        // Mantém a ordem que a pessoa escolheu; as novas entram no fim
        _ordem.RemoveAll(h => !janelas.Contains(h));
        foreach (var h in janelas)
            if (!_ordem.Contains(h)) _ordem.Add(h);
        if (_ordem.Count == 0) return;

        _organizando = true;
        try
        {
            int largura = area.Largura - Espaco * 2, altura = area.Altura - Espaco * 2;
            int x0 = area.Left + Espaco, y0 = area.Top + Espaco;

            if (_ordem.Count == 1)
            {
                Posicionar(_ordem[0], x0, y0, largura, altura);
                return;
            }

            int larguraPrincipal = (int)((largura - Espaco) * ProporcaoPrincipal);
            Posicionar(_ordem[0], x0, y0, larguraPrincipal, altura);

            int resto = _ordem.Count - 1;
            int xPilha = x0 + larguraPrincipal + Espaco;
            int larguraPilha = largura - larguraPrincipal - Espaco;
            int alturaItem = (altura - Espaco * (resto - 1)) / resto;
            for (int i = 0; i < resto; i++)
                Posicionar(_ordem[i + 1], xPilha, y0 + i * (alturaItem + Espaco), larguraPilha, alturaItem);
        }
        finally
        {
            _organizando = false;
        }
    }

    /// <summary>Posiciona compensando a borda invisível que o Windows coloca em volta das janelas.</summary>
    private static void Posicionar(IntPtr hwnd, int x, int y, int largura, int altura)
    {
        NativeMethods.GetWindowRect(hwnd, out var janela);
        if (DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, out NativeMethods.RECT visivel, Marshal.SizeOf<NativeMethods.RECT>()) == 0)
        {
            int esquerda = visivel.Left - janela.Left, topo = visivel.Top - janela.Top;
            int direita = janela.Right - visivel.Right, baixo = janela.Bottom - visivel.Bottom;
            x -= esquerda;
            y -= topo;
            largura += esquerda + direita;
            altura += topo + baixo;
        }
        if (janela.Left == x && janela.Top == y && janela.Largura == largura && janela.Altura == altura) return;
        SetWindowPos(hwnd, IntPtr.Zero, x, y, largura, altura, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }

    private static bool Redimensionavel(IntPtr hwnd)
    {
        long estilo = NativeMethods.GetWindowLongPtr(hwnd, GWL_STYLE).ToInt64();
        return (estilo & WS_THICKFRAME) != 0;
    }

    // ------------------------------------------------------------------
    // Atalhos
    // ------------------------------------------------------------------

    private void Atalho(int id, int tecla)
    {
        if (!RegisterHotKey(_mensagens.Handle, id, MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, (uint)tecla))
            Registro.Info($"Mosaico: o atalho Alt+Shift+{tecla} já é usado por outro programa.");
    }

    private IntPtr Mensagens(IntPtr hwnd, int mensagem, IntPtr wParam, IntPtr lParam, ref bool tratada)
    {
        if (mensagem != WM_HOTKEY) return IntPtr.Zero;
        tratada = true;
        var atual = NativeMethods.GetForegroundWindow();
        int indice = _ordem.IndexOf(atual);

        switch (wParam.ToInt32())
        {
            case 1 when indice > 0: // vira a principal
                _ordem.RemoveAt(indice);
                _ordem.Insert(0, atual);
                Organizar();
                break;
            case 2 when indice > 0: // move para trás
                (_ordem[indice - 1], _ordem[indice]) = (_ordem[indice], _ordem[indice - 1]);
                Organizar();
                break;
            case 3 when indice >= 0 && indice < _ordem.Count - 1: // move para frente
                (_ordem[indice + 1], _ordem[indice]) = (_ordem[indice], _ordem[indice + 1]);
                Organizar();
                break;
            case 4 when _ordem.Count > 0: // foco na anterior
                JanelasAbertas.Ativar(_ordem[(Math.Max(indice, 0) - 1 + _ordem.Count) % _ordem.Count]);
                break;
            case 5 when _ordem.Count > 0: // foco na próxima
                JanelasAbertas.Ativar(_ordem[(indice + 1) % _ordem.Count]);
                break;
            case 6: // pausa / volta
                _pausado = !_pausado;
                if (!_pausado) Organizar();
                break;
        }
        return IntPtr.Zero;
    }

    // ------------------------------------------------------------------

    private delegate void WinEventDelegate(IntPtr gancho, uint evento, IntPtr hwnd, int objeto, int filho, uint thread, uint tempo);

    private const uint EVENT_SYSTEM_MOVESIZEEND = 0x000B;
    private const uint EVENT_SYSTEM_MINIMIZESTART = 0x0016, EVENT_SYSTEM_MINIMIZEEND = 0x0017;
    private const uint EVENT_OBJECT_DESTROY = 0x8001, EVENT_OBJECT_HIDE = 0x8003; // inclui SHOW (0x8002)
    private const uint WINEVENT_OUTOFCONTEXT = 0, WINEVENT_SKIPOWNPROCESS = 2;
    private const int OBJID_WINDOW = 0;
    private const int GWL_STYLE = -16;
    private const long WS_THICKFRAME = 0x00040000L;
    private const int DWMWA_EXTENDED_FRAME_BOUNDS = 9;
    private const uint SWP_NOZORDER = 0x4, SWP_NOACTIVATE = 0x10, SWP_ASYNCWINDOWPOS = 0x4000;
    private const int WM_HOTKEY = 0x0312;
    private const uint MOD_ALT = 0x1, MOD_SHIFT = 0x4, MOD_NOREPEAT = 0x4000;
    private const int VK_RETURN = 0x0D, VK_LEFT = 0x25, VK_UP = 0x26, VK_RIGHT = 0x27, VK_DOWN = 0x28;

    [DllImport("user32.dll")]
    private static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr modulo, WinEventDelegate funcao, uint processo, uint thread, uint flags);

    [DllImport("user32.dll")]
    private static extern bool UnhookWinEvent(IntPtr gancho);

    [DllImport("user32.dll")]
    private static extern bool RegisterHotKey(IntPtr hwnd, int id, uint modificadores, uint tecla);

    [DllImport("user32.dll")]
    private static extern bool UnregisterHotKey(IntPtr hwnd, int id);

    [DllImport("user32.dll")]
    private static extern bool IsIconic(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern bool IsZoomed(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern bool SetWindowPos(IntPtr hwnd, IntPtr depois, int x, int y, int largura, int altura, uint flags);

    [DllImport("dwmapi.dll")]
    private static extern int DwmGetWindowAttribute(IntPtr hwnd, int atributo, out NativeMethods.RECT valor, int tamanho);
}
