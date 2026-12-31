using System.Runtime.InteropServices;

namespace Ilha.Servicos;

/// <summary>
/// "Segura" as teclas de volume do teclado antes que cheguem ao Windows.
/// Assim o pop-up de volume do sistema não aparece, e a ilha muda o volume e mostra a barra no lugar.
/// </summary>
internal sealed class TeclasDeVolume : IDisposable
{
    public const int Mudo = 0xAD;     // VK_VOLUME_MUTE
    public const int Diminuir = 0xAE; // VK_VOLUME_DOWN
    public const int Aumentar = 0xAF; // VK_VOLUME_UP

    private readonly NativeMethods.LowLevelKeyboardProc _callback; // guardado para o coletor de lixo não apagar
    private readonly Action<int> _aoPressionar;
    private IntPtr _gancho = IntPtr.Zero;

    public TeclasDeVolume(Action<int> aoPressionar)
    {
        _aoPressionar = aoPressionar;
        _callback = AoTeclar;
    }

    public bool Ativo => _gancho != IntPtr.Zero;

    public void Ativar()
    {
        if (Ativo) return;
        _gancho = NativeMethods.SetWindowsHookEx(NativeMethods.WH_KEYBOARD_LL, _callback,
                                                 NativeMethods.GetModuleHandle(null), 0);
        if (_gancho == IntPtr.Zero)
            Registro.Erro(new InvalidOperationException($"Gancho de teclado falhou (erro {Marshal.GetLastWin32Error()})."));
    }

    public void Desativar()
    {
        if (!Ativo) return;
        NativeMethods.UnhookWindowsHookEx(_gancho);
        _gancho = IntPtr.Zero;
    }

    private IntPtr AoTeclar(int nCode, IntPtr wParam, IntPtr lParam)
    {
        if (nCode >= 0)
        {
            var tecla = Marshal.PtrToStructure<NativeMethods.KBDLLHOOKSTRUCT>(lParam);
            int vk = (int)tecla.vkCode;
            if (vk == Mudo || vk == Diminuir || vk == Aumentar)
            {
                int mensagem = wParam.ToInt32();
                if (mensagem == NativeMethods.WM_KEYDOWN || mensagem == NativeMethods.WM_SYSKEYDOWN)
                    _aoPressionar(vk); // precisa ser rápido: quem chama só agenda o trabalho
                return (IntPtr)1;      // engole a tecla (apertar e soltar)
            }
        }
        return NativeMethods.CallNextHookEx(_gancho, nCode, wParam, lParam);
    }

    public void Dispose() => Desativar();
}
