using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace Ilha.Shell;

/// <summary>
/// Ícone na bandeja da barra de tarefas do Windows (perto do relógio), para os estilos
/// que mantêm a barra normal. Clicar nele chama a ação (abrir o painel de jogos).
/// </summary>
internal sealed class IconeDaBandeja : IDisposable
{
    private const int WM_APP_ICONE = 0x8000 + 71, WM_LBUTTONUP = 0x0202, WM_RBUTTONUP = 0x0205;
    private const int NIM_ADD = 0, NIM_DELETE = 2, NIF_MESSAGE = 1, NIF_ICON = 2, NIF_TIP = 4;

    private readonly HwndSource _mensagens;
    private readonly Action _acao;
    private readonly int _barraRecriada = RegisterWindowMessage("TaskbarCreated");
    private readonly string _dica;
    private IntPtr _icone;
    private bool _proprio; // o ícone foi extraído por nós (precisa ser liberado)

    public IconeDaBandeja(string dica, Action acao)
    {
        _dica = dica;
        _acao = acao;
        _mensagens = new HwndSource(new HwndSourceParameters("Ilha.Bandeja") { WindowStyle = 0 });
        _mensagens.AddHook(Mensagens);

        // O ícone do próprio programa; se não tiver, o ícone padrão de aplicativo
        var grande = new IntPtr[1];
        var pequeno = new IntPtr[1];
        if (Environment.ProcessPath is { } exe && ExtractIconEx(exe, 0, grande, pequeno, 1) > 0 && pequeno[0] != IntPtr.Zero)
        {
            _icone = pequeno[0];
            _proprio = true;
            if (grande[0] != IntPtr.Zero) DestroyIcon(grande[0]);
        }
        else
        {
            _icone = LoadIcon(IntPtr.Zero, new IntPtr(32512)); // IDI_APPLICATION
        }
        Mostrar(NIM_ADD);
    }

    private void Mostrar(int comando)
    {
        var dados = new NOTIFYICONDATA
        {
            cbSize = Marshal.SizeOf<NOTIFYICONDATA>(), hWnd = _mensagens.Handle, uID = 1,
            uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage = WM_APP_ICONE, hIcon = _icone,
            szTip = _dica, szInfo = "", szInfoTitle = "",
        };
        Shell_NotifyIcon(comando, ref dados);
    }

    private IntPtr Mensagens(IntPtr hwnd, int mensagem, IntPtr wParam, IntPtr lParam, ref bool tratada)
    {
        if (mensagem == WM_APP_ICONE)
        {
            int evento = lParam.ToInt32() & 0xFFFF;
            if (evento is WM_LBUTTONUP or WM_RBUTTONUP)
            {
                try { _acao(); } catch (Exception ex) { Registro.Erro(ex); }
            }
            tratada = true;
        }
        else if (mensagem == _barraRecriada)
        {
            Mostrar(NIM_ADD); // o Explorador reiniciou: coloca o ícone de volta
        }
        return IntPtr.Zero;
    }

    public void Dispose()
    {
        try
        {
            Mostrar(NIM_DELETE);
            if (_proprio && _icone != IntPtr.Zero) DestroyIcon(_icone);
            _icone = IntPtr.Zero;
            _mensagens.Dispose();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NOTIFYICONDATA
    {
        public int cbSize;
        public IntPtr hWnd;
        public int uID, uFlags, uCallbackMessage;
        public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string szTip;
        public int dwState, dwStateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string szInfo;
        public int uVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string szInfoTitle;
        public int dwInfoFlags;
        public Guid guidItem;
        public IntPtr hBalloonIcon;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Shell_NotifyIcon(int comando, ref NOTIFYICONDATA dados);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern uint ExtractIconEx(string arquivo, int indice, IntPtr[] grandes, IntPtr[] pequenos, uint quantos);

    [DllImport("user32.dll")]
    private static extern IntPtr LoadIcon(IntPtr instancia, IntPtr nome);

    [DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr icone);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int RegisterWindowMessage(string nome);
}
