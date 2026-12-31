using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Ilha.Shell;

internal sealed record JanelaAberta(IntPtr Hwnd, int Pid, string Titulo, string Caminho);

/// <summary>As janelas de apps abertas (as mesmas que aparecem no Alt+Tab).</summary>
internal static class JanelasAbertas
{
    private static readonly Dictionary<int, string> CaminhoPorPid = new();

    /// <summary>Lista em ordem: a janela mais à frente primeiro.</summary>
    public static List<JanelaAberta> Listar()
    {
        var lista = new List<JanelaAberta>();
        int eu = Environment.ProcessId;
        EnumWindows((hwnd, _) =>
        {
            if (EhJanelaDeApp(hwnd))
            {
                GetWindowThreadProcessId(hwnd, out uint pid);
                if (pid != eu)
                    lista.Add(new JanelaAberta(hwnd, (int)pid, Titulo(hwnd), CaminhoDoProcesso((int)pid)));
            }
            return true;
        }, IntPtr.Zero);
        return lista;
    }

    private static bool EhJanelaDeApp(IntPtr hwnd)
    {
        if (!IsWindowVisible(hwnd)) return false;
        if (GetWindow(hwnd, GW_OWNER) != IntPtr.Zero) return false;
        if (GetWindowTextLength(hwnd) == 0) return false;

        long estilo = NativeMethods.GetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
        if ((estilo & NativeMethods.WS_EX_TOOLWINDOW) != 0) return false;

        // Janelas "escondidas" (apps da Store suspensos, outras áreas de trabalho)
        if (DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, out int escondida, sizeof(int)) == 0 && escondida != 0) return false;

        string classe = Classe(hwnd);
        return classe is not ("Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd");
    }

    public static string Classe(IntPtr hwnd)
    {
        var texto = new StringBuilder(256);
        NativeMethods.GetClassName(hwnd, texto, texto.Capacity);
        return texto.ToString();
    }

    public static string Titulo(IntPtr hwnd)
    {
        var texto = new StringBuilder(GetWindowTextLength(hwnd) + 1);
        GetWindowText(hwnd, texto, texto.Capacity);
        return texto.ToString();
    }

    public static string CaminhoDoProcesso(int pid)
    {
        lock (CaminhoPorPid)
        {
            if (CaminhoPorPid.TryGetValue(pid, out var conhecido)) return conhecido;
        }

        string caminho = "";
        IntPtr processo = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
        if (processo != IntPtr.Zero)
        {
            try
            {
                var texto = new StringBuilder(1024);
                int tamanho = texto.Capacity;
                if (QueryFullProcessImageName(processo, 0, texto, ref tamanho)) caminho = texto.ToString();
            }
            finally
            {
                CloseHandle(processo);
            }
        }

        lock (CaminhoPorPid)
        {
            if (CaminhoPorPid.Count > 500) CaminhoPorPid.Clear();
            CaminhoPorPid[pid] = caminho;
        }
        return caminho;
    }

    /// <summary>Nome amigável do app (ex.: "Google Chrome" em vez de "chrome").</summary>
    public static string NomeDoApp(string caminho)
    {
        if (string.IsNullOrEmpty(caminho)) return "";
        try
        {
            var descricao = FileVersionInfo.GetVersionInfo(caminho).FileDescription;
            if (!string.IsNullOrWhiteSpace(descricao)) return descricao.Trim();
        }
        catch { }
        return Path.GetFileNameWithoutExtension(caminho);
    }

    public static int PidDaJanela(IntPtr hwnd)
    {
        GetWindowThreadProcessId(hwnd, out uint pid);
        return (int)pid;
    }

    /// <summary>Deixa a janela fora do Alt+Tab e sem roubar o foco (para dock, barras e ilha).</summary>
    public static void ComoPecaDoSistema(Window janela)
    {
        var hwnd = new WindowInteropHelper(janela).Handle;
        long estilo = NativeMethods.GetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE).ToInt64();
        estilo |= NativeMethods.WS_EX_TOOLWINDOW | NativeMethods.WS_EX_NOACTIVATE;
        NativeMethods.SetWindowLongPtr(hwnd, NativeMethods.GWL_EXSTYLE, new IntPtr(estilo));
    }

    public static void Ativar(IntPtr hwnd)
    {
        if (IsIconic(hwnd)) ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }

    /// <summary>
    /// Traz uma janela nossa para a frente mesmo quando o Windows não quer deixar: liga-se
    /// por um instante à janela que está na frente, que aí "cede a vez".
    /// </summary>
    public static void TrazerParaFrente(IntPtr hwnd)
    {
        try
        {
            IntPtr frente = NativeMethods.GetForegroundWindow();
            uint deles = GetWindowThreadProcessId(frente, out _), meu = GetCurrentThreadId();
            bool ligou = frente != IntPtr.Zero && deles != meu && AttachThreadInput(meu, deles, true);
            SetForegroundWindow(hwnd);
            if (ligou) AttachThreadInput(meu, deles, false);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    public static void Minimizar(IntPtr hwnd) => ShowWindow(hwnd, SW_MINIMIZE);

    public static void Fechar(IntPtr hwnd) => PostMessage(hwnd, WM_CLOSE, IntPtr.Zero, IntPtr.Zero);

    // ---- Ícones em boa resolução ----

    private static readonly Dictionary<string, ImageSource?> CacheIcones = new(StringComparer.OrdinalIgnoreCase);

    public static ImageSource? Icone(string caminho, int tamanho = 64)
    {
        if (string.IsNullOrEmpty(caminho)) return null;
        string chave = caminho + "|" + tamanho;
        if (CacheIcones.TryGetValue(chave, out var guardado)) return guardado;

        ImageSource? imagem = null;
        try
        {
            // Apps da Store e itens do menu Iniciar ("shell:AppsFolder\...")
            if (caminho.StartsWith("shell:", StringComparison.OrdinalIgnoreCase))
                imagem = ItensDoShell.Icone(caminho, tamanho);
            else if (SHDefExtractIcon(caminho, 0, 0, out IntPtr grande, out IntPtr pequeno, (uint)tamanho) == 0 && grande != IntPtr.Zero)
            {
                imagem = ParaImagem(grande);
                DestroyIcon(grande);
                if (pequeno != IntPtr.Zero) DestroyIcon(pequeno);
            }
            else
            {
                var info = new SHFILEINFO();
                if (SHGetFileInfo(caminho, 0, ref info, (uint)Marshal.SizeOf<SHFILEINFO>(), SHGFI_ICON) != IntPtr.Zero
                    && info.hIcon != IntPtr.Zero)
                {
                    imagem = ParaImagem(info.hIcon);
                    DestroyIcon(info.hIcon);
                }
            }
            imagem ??= ItensDoShell.Icone(caminho, tamanho);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }

        CacheIcones[chave] = imagem;
        return imagem;
    }

    private static ImageSource ParaImagem(IntPtr icone)
    {
        var imagem = Imaging.CreateBitmapSourceFromHIcon(icone, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
        imagem.Freeze();
        return imagem;
    }

    // ---- Win32 ----

    private const uint GW_OWNER = 4;
    private const int DWMWA_CLOAKED = 14;
    private const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
    private const int SW_RESTORE = 9, SW_MINIMIZE = 6;
    private const uint WM_CLOSE = 0x0010;
    private const uint SHGFI_ICON = 0x100;

    private delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SHFILEINFO
    {
        public IntPtr hIcon;
        public int iIcon;
        public uint dwAttributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string szDisplayName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string szTypeName;
    }

    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
    [DllImport("user32.dll", EntryPoint = "GetWindowTextLengthW")] private static extern int GetWindowTextLength(IntPtr hwnd);
    [DllImport("user32.dll", EntryPoint = "GetWindowTextW", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr hwnd, int cmd);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool AttachThreadInput(uint de, uint para, bool ligar);
    [DllImport("kernel32.dll")] private static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", EntryPoint = "PostMessageW")] private static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] private static extern bool DestroyIcon(IntPtr icon);
    [DllImport("dwmapi.dll")] private static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out int value, int size);
    [DllImport("kernel32.dll")] private static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
    [DllImport("kernel32.dll")] private static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", EntryPoint = "QueryFullProcessImageNameW", CharSet = CharSet.Unicode)]
    private static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder name, ref int size);
    [DllImport("shell32.dll", EntryPoint = "SHDefExtractIconW", CharSet = CharSet.Unicode)]
    private static extern int SHDefExtractIcon(string iconFile, int index, uint flags, out IntPtr large, out IntPtr small, uint size);
    [DllImport("shell32.dll", EntryPoint = "SHGetFileInfoW", CharSet = CharSet.Unicode)]
    private static extern IntPtr SHGetFileInfo(string path, uint attributes, ref SHFILEINFO info, uint size, uint flags);
}

/// <summary>
/// Esconde e mostra a barra de tarefas do Windows (usado quando o dock nativo está ligado).
/// </summary>
internal static class BarraDoWindows
{
    private static readonly string[] Classes = { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" };

    /// <summary>Esconde a barra. Chamar de novo de tempos em tempos: o Windows às vezes a mostra sozinho.</summary>
    public static void Esconder()
    {
        foreach (var hwnd in Barras())
            if (IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_HIDE);
    }

    public static void Mostrar()
    {
        foreach (var hwnd in Barras())
            ShowWindow(hwnd, SW_SHOW);
    }

    private static IEnumerable<IntPtr> Barras()
    {
        foreach (var classe in Classes)
        {
            IntPtr hwnd = IntPtr.Zero;
            while ((hwnd = FindWindowEx(IntPtr.Zero, hwnd, classe, null)) != IntPtr.Zero)
                yield return hwnd;
        }
    }

    private const int SW_HIDE = 0, SW_SHOW = 5;

    [DllImport("user32.dll", EntryPoint = "FindWindowExW", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindowEx(IntPtr parent, IntPtr childAfter, string? className, string? windowName);

    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr hwnd, int cmd);
}

/// <summary>Teclas do sistema (abrir o Iniciar, a central de notificações...).</summary>
internal static class Teclado
{
    private const byte VK_LWIN = 0x5B;
    private const uint KEYEVENTF_KEYUP = 0x2;

    /// <summary>Quando existe um menu Iniciar próprio, os botões "Iniciar" abrem ele.</summary>
    public static Action? IniciarProprio;

    public static void AbrirIniciar()
    {
        if (IniciarProprio is { } proprio) { proprio(); return; }
        keybd_event(VK_LWIN, 0, 0, UIntPtr.Zero);
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }

    /// <summary>Win + tecla (ex.: 'N' abre notificações e calendário).</summary>
    public static void WinMais(char tecla)
    {
        byte vk = (byte)char.ToUpperInvariant(tecla);
        keybd_event(VK_LWIN, 0, 0, UIntPtr.Zero);
        keybd_event(vk, 0, 0, UIntPtr.Zero);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }

    [DllImport("user32.dll")]
    private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extraInfo);
}
