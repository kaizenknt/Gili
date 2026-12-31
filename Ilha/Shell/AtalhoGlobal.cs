using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace Ilha.Shell;

/// <summary>Um atalho de teclado que funciona em qualquer lugar (ex.: Ctrl+Alt+Espaço).</summary>
internal sealed class AtalhoGlobal : IDisposable
{
    public const uint Alt = 0x1, Ctrl = 0x2, Shift = 0x4;
    private const int WM_HOTKEY = 0x0312;
    private readonly HwndSource _mensagens;
    private readonly Action _acao;

    public bool Registrado { get; }

    public AtalhoGlobal(uint modificadores, int tecla, Action acao)
    {
        _acao = acao;
        // Janela invisível só para receber o atalho
        _mensagens = new HwndSource(new HwndSourceParameters("Ilha.Atalho") { ParentWindow = new IntPtr(-3) });
        _mensagens.AddHook(Mensagens);
        Registrado = RegisterHotKey(_mensagens.Handle, 1, modificadores | 0x4000, (uint)tecla);
    }

    private IntPtr Mensagens(IntPtr hwnd, int mensagem, IntPtr wParam, IntPtr lParam, ref bool tratada)
    {
        if (mensagem != WM_HOTKEY) return IntPtr.Zero;
        tratada = true;
        try { _acao(); } catch (Exception ex) { Registro.Erro(ex); }
        return IntPtr.Zero;
    }

    public void Dispose()
    {
        UnregisterHotKey(_mensagens.Handle, 1);
        _mensagens.Dispose();
    }

    [DllImport("user32.dll")]
    private static extern bool RegisterHotKey(IntPtr hwnd, int id, uint modificadores, uint tecla);

    [DllImport("user32.dll")]
    private static extern bool UnregisterHotKey(IntPtr hwnd, int id);
}
