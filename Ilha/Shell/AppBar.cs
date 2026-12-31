using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;

namespace Ilha.Shell;

/// <summary>
/// Registra uma janela como "barra do sistema" (como a barra de tarefas):
/// o Windows reserva o espaço dela, e janelas maximizadas não ficam por baixo.
/// </summary>
internal sealed class AppBar : IDisposable
{
    public const uint BordaEsquerda = 0;
    public const uint BordaTopo = 1;
    public const uint BordaDireita = 2;
    public const uint BordaBaixo = 3;

    private const uint ABM_NEW = 0, ABM_REMOVE = 1, ABM_QUERYPOS = 2, ABM_SETPOS = 3;
    private const int ABN_POSCHANGED = 1;

    private readonly Window _janela;
    private readonly uint _borda;
    private readonly Func<int> _monitor;
    private readonly double _alturaReservada;   // em unidades WPF
    private readonly double _alturaExtra;       // espaço transparente além do reservado (ex.: ícones crescendo)
    /// <summary>Falso: a janela só fica na borda, sem reservar espaço (para peças que se escondem).</summary>
    public bool Reservar { get; set; } = true;

    private IntPtr _hwnd;
    private uint _mensagem;
    private bool _registrada;

    public AppBar(Window janela, uint borda, double alturaReservada, double alturaExtra, Func<int> monitor)
    {
        _janela = janela;
        _borda = borda;
        _alturaReservada = alturaReservada;
        _alturaExtra = alturaExtra;
        _monitor = monitor;
    }

    /// <summary>Chamar no SourceInitialized da janela.</summary>
    public void Registrar()
    {
        _hwnd = new WindowInteropHelper(_janela).Handle;
        _mensagem = RegisterWindowMessage("IlhaAppBarMensagem");

        if (Reservar)
        {
            var dados = Novo();
            dados.uCallbackMessage = _mensagem;
            SHAppBarMessage(ABM_NEW, ref dados);
        }
        _registrada = true;

        HwndSource.FromHwnd(_hwnd)?.AddHook(Mensagens);
        Posicionar();
    }

    /// <summary>Reserva o espaço e coloca a janela no lugar.</summary>
    public void Posicionar()
    {
        if (!_registrada) return;

        var telas = Telas.Listar();
        if (telas.Count == 0) return;
        var tela = telas[Math.Clamp(_monitor(), 0, telas.Count - 1)];

        double escala = VisualTreeHelper.GetDpi(_janela).DpiScaleY;
        if (escala <= 0) escala = 1;
        int alturaPx = (int)Math.Round(_alturaReservada * escala);

        var dados = Novo();
        dados.uEdge = _borda;
        dados.rc = tela.Area;
        Ajustar(ref dados.rc, alturaPx);
        if (Reservar)
        {
            SHAppBarMessage(ABM_QUERYPOS, ref dados);
            Ajustar(ref dados.rc, alturaPx);
            SHAppBarMessage(ABM_SETPOS, ref dados);
        }

        var r = dados.rc;
        if (_borda is BordaEsquerda or BordaDireita)
        {
            // Barra em pé, na lateral
            _janela.Top = r.Top / escala;
            _janela.Height = r.Altura / escala;
            _janela.Width = _alturaReservada + _alturaExtra;
            _janela.Left = _borda == BordaEsquerda
                ? r.Left / escala
                : r.Right / escala - _janela.Width;
            return;
        }
        _janela.Left = r.Left / escala;
        _janela.Width = r.Largura / escala;
        _janela.Height = _alturaReservada + _alturaExtra;
        _janela.Top = _borda == BordaTopo
            ? r.Top / escala
            : r.Bottom / escala - _janela.Height;
    }

    private void Ajustar(ref NativeMethods.RECT rc, int alturaPx)
    {
        if (_borda == BordaTopo) rc.Bottom = rc.Top + alturaPx;
        else if (_borda == BordaEsquerda) rc.Right = rc.Left + alturaPx;
        else if (_borda == BordaDireita) rc.Left = rc.Right - alturaPx;
        else rc.Top = rc.Bottom - alturaPx;
    }

    private IntPtr Mensagens(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        // A barra de tarefas ou outra barra mudou: recalcula a posição
        if (_registrada && msg == (int)_mensagem && wParam.ToInt32() == ABN_POSCHANGED)
            Posicionar();
        return IntPtr.Zero;
    }

    private APPBARDATA Novo() => new() { cbSize = Marshal.SizeOf<APPBARDATA>(), hWnd = _hwnd };

    public void Dispose()
    {
        if (!_registrada) return;
        if (Reservar)
        {
            var dados = Novo();
            SHAppBarMessage(ABM_REMOVE, ref dados);
        }
        _registrada = false;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct APPBARDATA
    {
        public int cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public NativeMethods.RECT rc;
        public IntPtr lParam;
    }

    [DllImport("shell32.dll")]
    private static extern UIntPtr SHAppBarMessage(uint message, ref APPBARDATA data);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "RegisterWindowMessageW")]
    private static extern uint RegisterWindowMessage(string name);
}
