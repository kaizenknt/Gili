using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using NAudio.Dsp;
using NAudio.Wave;

namespace Ilha.Shell;

/// <summary>
/// Coloca uma janela na camada do papel de parede: atrás dos ícones da área de trabalho
/// (a mesma técnica usada por programas de papel de parede animado).
/// </summary>
internal static class AreaDeTrabalho
{
    /// <summary>Verdadeiro quando os ícones ficam dentro do Progman (Windows 11 24H2 em diante).</summary>
    public static bool ModoNovo { get; private set; }

    /// <summary>
    /// Prepara a área de trabalho e devolve a janela onde a cena deve ser criada como filha:
    /// o Progman no Windows 11 24H2 em diante, ou a "WorkerW" de trás dos ícones nos mais antigos.
    /// </summary>
    public static IntPtr Preparar()
    {
        IntPtr progman = FindWindow("Progman", null);
        if (progman == IntPtr.Zero) return IntPtr.Zero;

        // Pede ao Windows para preparar a camada do papel de parede
        SendMessageTimeout(progman, 0x052C, new IntPtr(0xD), new IntPtr(0x1), SMTO_NORMAL, 1000, out _);
        SendMessageTimeout(progman, 0x052C, IntPtr.Zero, IntPtr.Zero, SMTO_NORMAL, 1000, out _);

        if (FindWindowEx(progman, IntPtr.Zero, "SHELLDLL_DefView", null) != IntPtr.Zero)
        {
            ModoNovo = true;
            return progman;
        }

        ModoNovo = false;
        IntPtr camada = IntPtr.Zero;
        EnumWindows((h, _) =>
        {
            if (h != progman && FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null) != IntPtr.Zero)
                camada = FindWindowEx(IntPtr.Zero, h, "WorkerW", null);
            return true;
        }, IntPtr.Zero);
        return camada;
    }

    /// <summary>A "WorkerW" de dentro do Progman (Windows 11 24H2 em diante), ou zero.</summary>
    public static IntPtr PapelNormal()
    {
        IntPtr progman = FindWindow("Progman", null);
        return progman == IntPtr.Zero ? IntPtr.Zero : FindWindowEx(progman, IntPtr.Zero, "WorkerW", null);
    }

    /// <summary>Deixa a janela "layered" com opacidade total (o jeito simples, sem transparência por pixel).</summary>
    public static bool AlfaSimples(IntPtr hwnd)
    {
        long estiloEx = NativeMethods.GetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
        NativeMethods.SetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE, new IntPtr(estiloEx | WS_EX_LAYERED));
        return SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
    }

    /// <summary>
    /// Modo "por cima": mantém a cena logo acima do fundo da área de trabalho (e abaixo de todas as janelas).
    /// </summary>
    public static void ManterAcimaDoFundo(IntPtr hwnd)
    {
        IntPtr progman = FindWindow("Progman", null);
        if (progman == IntPtr.Zero) return;
        IntPtr acima = GetWindow(progman, GW_HWNDPREV);
        if (acima == hwnd) return; // já está no lugar
        SetWindowPos(hwnd, acima == IntPtr.Zero ? IntPtr.Zero : acima, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if (!IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOWNA);
    }

    /// <summary>Mostra ou esconde os ícones da área de trabalho (no modo "por cima" eles ficariam cobertos).</summary>
    public static void MostrarIcones(bool mostrar)
    {
        IntPtr progman = FindWindow("Progman", null);
        IntPtr vista = progman == IntPtr.Zero ? IntPtr.Zero : FindWindowEx(progman, IntPtr.Zero, "SHELLDLL_DefView", null);
        if (vista == IntPtr.Zero)
        {
            // Windows mais antigo: os ícones ficam numa WorkerW separada
            EnumWindows((h, _) =>
            {
                IntPtr v = FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (v != IntPtr.Zero) vista = v;
                return true;
            }, IntPtr.Zero);
        }
        IntPtr lista = vista == IntPtr.Zero ? IntPtr.Zero : FindWindowEx(vista, IntPtr.Zero, "SysListView32", null);
        if (lista != IntPtr.Zero) ShowWindow(lista, mostrar ? SW_SHOWNA : 0);
    }

    /// <summary>Anotações do teste de visibilidade (entram no papel-vivo.txt).</summary>
    public static string Notas { get; set; } = "";

    /// <summary>Canto do monitor em coordenadas da janela-mãe (para criar a cena no lugar certo).</summary>
    public static (int X, int Y) CantoNoPai(IntPtr pai, NativeMethods.RECT monitor)
    {
        var canto = new PONTO { X = monitor.Left, Y = monitor.Top };
        ScreenToClient(pai, ref canto);
        return (canto.X, canto.Y);
    }

    /// <summary>
    /// (Jeito antigo, com uma janela comum do WPF.) Prende a janela atrás dos ícones.
    /// </summary>
    public static bool Anexar(Window janela, NativeMethods.RECT monitor)
    {
        var hwnd = new WindowInteropHelper(janela).Handle;
        IntPtr progman = FindWindow("Progman", null);
        if (progman == IntPtr.Zero) return false;

        // Pede ao Windows para preparar a camada do papel de parede
        SendMessageTimeout(progman, 0x052C, new IntPtr(0xD), new IntPtr(0x1), SMTO_NORMAL, 1000, out _);
        SendMessageTimeout(progman, 0x052C, IntPtr.Zero, IntPtr.Zero, SMTO_NORMAL, 1000, out _);

        IntPtr icones = FindWindowEx(progman, IntPtr.Zero, "SHELLDLL_DefView", null);
        if (icones != IntPtr.Zero)
        {
            // Windows 11 24H2 em diante: dentro do Progman ficam, nesta ordem (de cima para baixo):
            //   os ícones (SHELLDLL_DefView)  →  a nossa cena  →  a WorkerW que pinta o papel normal.
            // O Progman agora não tem "superfície" própria, então a cena precisa ser "layered"
            // (senão ela existe, mas não aparece).
            ModoNovo = true;
            GarantirLayered(hwnd);

            // O papel normal é pintado pela WorkerW de dentro do Progman, e essa pintura fica por
            // cima de qualquer janela "irmã". Por isso a cena entra DENTRO da WorkerW: fica por cima
            // do papel normal e continua atrás dos ícones (que estão acima da WorkerW).
            IntPtr papelNormal = FindWindowEx(progman, IntPtr.Zero, "WorkerW", null);
            if (papelNormal != IntPtr.Zero)
            {
                SetParent(hwnd, papelNormal);
                Posicionar(hwnd, papelNormal, monitor);
                SetWindowPos(hwnd, IntPtr.Zero, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); // topo dentro da WorkerW
                return true;
            }

            // Sem WorkerW: entre os ícones e o resto, dentro do Progman
            SetParent(hwnd, progman);
            Posicionar(hwnd, progman, monitor);
            Reforcar(hwnd, monitor);
            return true;
        }

        // Windows mais antigo: a camada é uma janela "WorkerW" separada, atrás da que tem os ícones
        ModoNovo = false;
        IntPtr camada = IntPtr.Zero;
        EnumWindows((h, _) =>
        {
            if (h != progman && FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null) != IntPtr.Zero)
                camada = FindWindowEx(IntPtr.Zero, h, "WorkerW", null);
            return true;
        }, IntPtr.Zero);
        if (camada == IntPtr.Zero) camada = FindWindowEx(progman, IntPtr.Zero, "WorkerW", null);
        if (camada == IntPtr.Zero) return false;

        SetParent(hwnd, camada);
        Posicionar(hwnd, camada, monitor);
        ShowWindow(hwnd, SW_SHOWNA);
        return true;
    }

    /// <summary>
    /// Confere (a cada segundo) se a cena continua no lugar certo: logo abaixo dos ícones,
    /// acima do papel normal, e do tamanho do monitor. O Explorer às vezes reorganiza tudo.
    /// </summary>
    public static void Reforcar(IntPtr hwnd, NativeMethods.RECT monitor)
    {
        if (!ModoNovo) return;
        IntPtr progman = FindWindow("Progman", null);
        if (progman == IntPtr.Zero) return;
        IntPtr pai = GetAncestor(hwnd, GA_PARENT);

        // Dentro da WorkerW: só confere tamanho, posição e se está visível
        if (pai != progman && pai != IntPtr.Zero && JanelasAbertas.Classe(pai) == "WorkerW")
        {
            NativeMethods.GetWindowRect(hwnd, out var r);
            if (r.Left != monitor.Left || r.Top != monitor.Top || r.Largura != monitor.Largura || r.Altura != monitor.Altura)
                Posicionar(hwnd, pai, monitor);
            if (!IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOWNA);
            return;
        }
        if (pai != progman) return;
        IntPtr icones = FindWindowEx(progman, IntPtr.Zero, "SHELLDLL_DefView", null);
        if (icones == IntPtr.Zero) return;

        GarantirLayered(hwnd);

        if (GetWindow(icones, GW_HWNDNEXT) != hwnd)
            SetWindowPos(hwnd, icones, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);

        IntPtr papelNormal = FindWindowEx(progman, IntPtr.Zero, "WorkerW", null);
        if (papelNormal != IntPtr.Zero && GetWindow(hwnd, GW_HWNDNEXT) != papelNormal)
            SetWindowPos(papelNormal, hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);

        // O WPF ou o Explorer podem ter movido/escondido a janela
        NativeMethods.GetWindowRect(hwnd, out var atual);
        if (atual.Left != monitor.Left || atual.Top != monitor.Top || atual.Largura != monitor.Largura || atual.Altura != monitor.Altura)
            Posicionar(hwnd, progman, monitor);
        if (!IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOWNA);
    }

    /// <summary>Último erro ao tornar a cena "layered" (0 = deu certo).</summary>
    public static int ErroLayered { get; private set; }

    private static void GarantirLayered(IntPtr hwnd)
    {
        // A janela já nasce "layered" (AllowsTransparency no WPF). Aqui só confere:
        // não dá para colocar por fora, o WPF recusa (erro 87).
        long estiloEx = NativeMethods.GetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
        ErroLayered = (estiloEx & WS_EX_LAYERED) != 0 ? 0 : -1;
    }

    private static void Posicionar(IntPtr hwnd, IntPtr pai, NativeMethods.RECT monitor)
    {
        // Coordenadas da filha são relativas ao canto do pai
        var canto = new PONTO { X = monitor.Left, Y = monitor.Top };
        ScreenToClient(pai, ref canto);
        SetWindowPos(hwnd, IntPtr.Zero, canto.X, canto.Y, monitor.Largura, monitor.Altura,
                     SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }

    /// <summary>Grava como estão as janelas da área de trabalho (para descobrir problemas).</summary>
    public static void Diagnosticar(IntPtr nossa)
    {
        try
        {
            var texto = new System.Text.StringBuilder();
            texto.AppendLine($"{DateTime.Now:yyyy-MM-dd HH:mm:ss}  Windows {Environment.OSVersion.Version}  modo novo: {ModoNovo}  layered: {(ErroLayered == 0 ? "sim" : "não")}");
            IntPtr progman = FindWindow("Progman", null);
            long estiloCena = NativeMethods.GetWindowLongPtr(nossa, GWL_STYLE).ToInt64();
            texto.AppendLine($"Progman {progman}  pai da cena: {GetAncestor(nossa, GA_PARENT)}  cena: {nossa}  visível: {IsWindowVisible(nossa)}  estilo=0x{estiloCena:X}");
            texto.AppendLine("Filhas do Progman (de cima para baixo):");
            for (IntPtr h = GetWindow(progman, GW_CHILD); h != IntPtr.Zero; h = GetWindow(h, GW_HWNDNEXT))
            {
                NativeMethods.GetWindowRect(h, out var r);
                long ex = NativeMethods.GetWindowLongPtr(h, NativeMethods.GWL_EXSTYLE).ToInt64();
                texto.AppendLine($"  {(h == nossa ? "-> " : "   ")}{JanelasAbertas.Classe(h),-22} visível={IsWindowVisible(h),-5} " +
                                 $"[{r.Left},{r.Top} {r.Largura}x{r.Altura}] exstyle=0x{ex:X}");
            }
            if (Notas.Length > 0) texto.AppendLine(Notas);
            IntPtr papel = FindWindowEx(progman, IntPtr.Zero, "WorkerW", null);
            if (papel != IntPtr.Zero)
            {
                texto.AppendLine("Filhas da WorkerW (o papel normal):");
                for (IntPtr h = GetWindow(papel, GW_CHILD); h != IntPtr.Zero; h = GetWindow(h, GW_HWNDNEXT))
                {
                    NativeMethods.GetWindowRect(h, out var r);
                    long ex = NativeMethods.GetWindowLongPtr(h, NativeMethods.GWL_EXSTYLE).ToInt64();
                    texto.AppendLine($"  {(h == nossa ? "-> " : "   ")}{JanelasAbertas.Classe(h),-22} visível={IsWindowVisible(h),-5} " +
                                     $"[{r.Left},{r.Top} {r.Largura}x{r.Altura}] exstyle=0x{ex:X}");
                }
            }
            File.WriteAllText(Path.Combine(Config.Pasta, "papel-vivo.txt"), texto.ToString());
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private const uint SMTO_NORMAL = 0;
    private const int GWL_STYLE = -16;
    private const long WS_CHILD = 0x40000000L, WS_POPUP = 0x80000000L;
    private const long WS_EX_LAYERED = 0x00080000L;
    private const uint LWA_ALPHA = 0x2;
    private const uint GW_HWNDNEXT = 2, GW_HWNDPREV = 3, GW_CHILD = 5;
    private const int SW_SHOWNA = 8;
    private const uint GA_PARENT = 1;
    private const uint SWP_NOMOVE = 0x2, SWP_NOSIZE = 0x1;
    private const uint SWP_NOZORDER = 0x4, SWP_NOACTIVATE = 0x10, SWP_SHOWWINDOW = 0x40;

    [StructLayout(LayoutKind.Sequential)]
    private struct PONTO
    {
        public int X, Y;
    }

    private delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lParam);

    [DllImport("user32.dll", EntryPoint = "FindWindowW", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string? className, string? windowName);

    [DllImport("user32.dll", EntryPoint = "FindWindowExW", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindowEx(IntPtr parent, IntPtr childAfter, string? className, string? windowName);

    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);

    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    private static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam,
                                                    uint flags, uint timeout, out IntPtr result);

    [DllImport("user32.dll")]
    private static extern IntPtr SetParent(IntPtr child, IntPtr parent);

    [DllImport("user32.dll")]
    private static extern IntPtr GetAncestor(IntPtr hwnd, uint tipo);

    [DllImport("user32.dll")]
    private static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);

    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern bool ShowWindow(IntPtr hwnd, int cmd);

    [DllImport("user32.dll")]
    private static extern bool ScreenToClient(IntPtr hwnd, ref PONTO ponto);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool SetLayeredWindowAttributes(IntPtr hwnd, uint chave, byte alfa, uint flags);

    [DllImport("user32.dll")]
    private static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
}

/// <summary>
/// Escuta o som que está tocando no PC e divide em faixas de frequência (para o visualizador).
/// </summary>
internal sealed class AudioDoSistema : IDisposable
{
    public const int NumeroDeFaixas = 48;
    private const int TamanhoFft = 1024;
    private const int PotenciaFft = 10; // 2^10 = 1024

    private readonly float[] _amostras = new float[TamanhoFft];
    private readonly float[] _faixas = new float[NumeroDeFaixas];
    private readonly object _trava = new();
    private WasapiLoopbackCapture? _captura;
    private int _posicao;
    private float _graves;

    /// <summary>Verdadeiro quando está escutando o som do PC.</summary>
    public bool Ativo => _captura != null;

    public void Iniciar()
    {
        if (_captura != null) return;
        try
        {
            var captura = new WasapiLoopbackCapture();
            captura.DataAvailable += AoReceber;
            captura.StartRecording();
            _captura = captura;
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            // Sem dispositivo de som agora; a janela tenta de novo depois
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private void AoReceber(object? sender, WaveInEventArgs e)
    {
        var formato = _captura?.WaveFormat;
        if (formato == null || formato.Encoding != WaveFormatEncoding.IeeeFloat || formato.BitsPerSample != 32) return;

        int canais = formato.Channels;
        int quadros = e.BytesRecorded / (4 * canais);
        for (int i = 0; i < quadros; i++)
        {
            _amostras[_posicao++] = BitConverter.ToSingle(e.Buffer, i * 4 * canais);
            if (_posicao == TamanhoFft)
            {
                Processar();
                _posicao = 0;
            }
        }
    }

    private void Processar()
    {
        var dados = new Complex[TamanhoFft];
        for (int i = 0; i < TamanhoFft; i++)
        {
            double janela = 0.5 * (1 - Math.Cos(2 * Math.PI * i / (TamanhoFft - 1))); // janela de Hann
            dados[i].X = (float)(_amostras[i] * janela);
            dados[i].Y = 0;
        }
        FastFourierTransform.FFT(true, PotenciaFft, dados);

        // Faixas em escala logarítmica (como o ouvido escuta), até ~12 kHz
        var novas = new float[NumeroDeFaixas];
        for (int f = 0; f < NumeroDeFaixas; f++)
        {
            int de = Math.Max(1, (int)Math.Pow(256, f / (double)NumeroDeFaixas));
            int ate = Math.Max(de + 1, (int)Math.Pow(256, (f + 1) / (double)NumeroDeFaixas));
            float maior = 0;
            for (int b = de; b < ate && b < TamanhoFft / 2; b++)
            {
                float magnitude = MathF.Sqrt(dados[b].X * dados[b].X + dados[b].Y * dados[b].Y);
                if (magnitude > maior) maior = magnitude;
            }
            novas[f] = Math.Clamp((float)(Math.Log10(1 + maior * 2000) / 2.2), 0f, 1f);
        }

        lock (_trava)
        {
            for (int f = 0; f < NumeroDeFaixas; f++)
                _faixas[f] = Math.Max(novas[f], _faixas[f] * 0.82f); // sobe rápido, desce suave
            _graves = (_faixas[0] + _faixas[1] + _faixas[2] + _faixas[3] + _faixas[4] + _faixas[5]) / 6f;
        }
    }

    /// <summary>Copia as faixas atuais (0 a 1) e a força dos graves.</summary>
    public void Copiar(float[] destino, out float graves)
    {
        lock (_trava)
        {
            Array.Copy(_faixas, destino, Math.Min(destino.Length, NumeroDeFaixas));
            graves = _graves;
            // Se o som parar, as faixas caem até zero
            for (int f = 0; f < NumeroDeFaixas; f++) _faixas[f] *= 0.96f;
            _graves *= 0.96f;
        }
    }

    public void Dispose()
    {
        try
        {
            if (_captura != null)
            {
                _captura.DataAvailable -= AoReceber;
                _captura.StopRecording();
                _captura.Dispose();
            }
        }
        catch
        {
        }
    }
}
