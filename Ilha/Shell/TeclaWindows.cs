using System.Runtime.InteropServices;
using System.Windows.Threading;

namespace Ilha.Shell;

/// <summary>
/// Faz a tecla Windows, apertada sozinha, abrir o nosso menu Iniciar em vez do menu do Windows.
/// Os atalhos (Win+D, Win+E, Win+setas...) passam direto, sem mudança.
/// Fica pausada em tela cheia, para não se meter em jogos.
/// </summary>
internal sealed class TeclaWindows : IDisposable
{
    private const int WH_KEYBOARD_LL = 13, WM_KEYDOWN = 0x100, WM_SYSKEYDOWN = 0x104;
    private const int VK_LWIN = 0x5B, VK_RWIN = 0x5C, VK_SHIFT = 0x10, VK_CONTROL = 0x11, VK_MENU = 0x12;
    private const byte TeclaFantasma = 0xE8; // tecla sem função: o Windows vê "Win + algo" e não abre o Iniciar dele
    private const uint LLKHF_INJECTED = 0x10, KEYEVENTF_KEYUP = 0x2;

    private readonly Action _acao;
    private readonly Dispatcher _dispatcher = Dispatcher.CurrentDispatcher;
    private readonly Gancho _gancho; // guardado para o coletor de lixo não levar embora
    private IntPtr _id;
    private bool _apertada, _sozinha, _pausada;

    private delegate IntPtr Gancho(int codigo, IntPtr wParam, IntPtr lParam);

    public TeclaWindows(Action acao)
    {
        _acao = acao;
        _gancho = AoTeclar;
        _id = SetWindowsHookEx(WH_KEYBOARD_LL, _gancho, GetModuleHandle(null), 0);
        if (_id == IntPtr.Zero) Registro.Info("Tecla Windows: não consegui instalar o gancho (erro " + Marshal.GetLastWin32Error() + ")");
    }

    public void Pausar(bool pausar)
    {
        _pausada = pausar;
        _apertada = _sozinha = false;
    }

    private IntPtr AoTeclar(int codigo, IntPtr wParam, IntPtr lParam)
    {
        try
        {
            if (codigo >= 0 && !_pausada)
            {
                var tecla = Marshal.PtrToStructure<KBDLLHOOKSTRUCT>(lParam);
                if ((tecla.flags & LLKHF_INJECTED) == 0) // só teclas de verdade, não as que programas simulam
                {
                    int mensagem = wParam.ToInt32();
                    bool desceu = mensagem is WM_KEYDOWN or WM_SYSKEYDOWN;
                    bool win = tecla.vkCode is VK_LWIN or VK_RWIN;
                    if (desceu)
                    {
                        if (!win) _sozinha = false; // Win + outra tecla: é atalho
                        else if (!_apertada)
                        {
                            _apertada = true;
                            _sozinha = !Apertada(VK_CONTROL) && !Apertada(VK_MENU) && !Apertada(VK_SHIFT);
                        }
                    }
                    else if (win)
                    {
                        bool abrir = _apertada && _sozinha;
                        _apertada = _sozinha = false;
                        if (abrir)
                        {
                            keybd_event(TeclaFantasma, 0, 0, UIntPtr.Zero);
                            keybd_event(TeclaFantasma, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
                            _dispatcher.BeginInvoke(_acao);
                        }
                    }
                }
            }
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        return CallNextHookEx(_id, codigo, wParam, lParam);
    }

    private static bool Apertada(int tecla) => (GetAsyncKeyState(tecla) & 0x8000) != 0;

    public void Dispose()
    {
        if (_id != IntPtr.Zero) UnhookWindowsHookEx(_id);
        _id = IntPtr.Zero;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct KBDLLHOOKSTRUCT
    {
        public int vkCode, scanCode;
        public uint flags, time;
        public IntPtr dwExtraInfo;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetWindowsHookEx(int tipo, Gancho gancho, IntPtr modulo, uint thread);

    [DllImport("user32.dll")]
    private static extern bool UnhookWindowsHookEx(IntPtr id);

    [DllImport("user32.dll")]
    private static extern IntPtr CallNextHookEx(IntPtr id, int codigo, IntPtr wParam, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr GetModuleHandle(string? nome);

    [DllImport("user32.dll")]
    private static extern short GetAsyncKeyState(int tecla);

    [DllImport("user32.dll")]
    private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extraInfo);
}
