using System.Runtime.InteropServices;
using System.Windows.Media;
using Ilha.Personalizacao;

namespace Ilha.Shell;

/// <summary>
/// Muda a moldura das janelas conforme o estilo: cor da barra de título (ativa e inativa),
/// cor do texto e da borda, e cantos quadrados (Retrô). Usa o ajuste por janela do próprio
/// Windows 11 (DWM), sem trocar arquivos do sistema. Só trabalha quando a janela em uso muda.
/// Ao sair do estilo, devolve todas as janelas ao padrão.
/// </summary>
internal sealed class Molduras : IDisposable
{
    private const int DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWA_BORDER_COLOR = 34, DWMWA_CAPTION_COLOR = 35, DWMWA_TEXT_COLOR = 36;
    private const int CorPadrao = unchecked((int)0xFFFFFFFF);
    private const uint EVENT_SYSTEM_FOREGROUND = 0x0003, WINEVENT_OUTOFCONTEXT = 0, WINEVENT_SKIPOWNPROCESS = 2;

    private readonly int _ativa, _inativa, _texto, _textoInativo, _borda, _cantos;
    private readonly HashSet<IntPtr> _mexidas = new();
    private readonly WinEventDelegate _aoEvento; // guardado para o coletor de lixo não levar embora
    private IntPtr _gancho, _frente;
    private bool _avisou;

    public Molduras(VisualEstilo visual)
    {
        _ativa = Cor(visual.JanelaTitulo!);
        _inativa = Cor(visual.JanelaTituloInativo ?? visual.JanelaTitulo!);
        _texto = Cor(visual.JanelaTexto);
        _textoInativo = Cor(visual.JanelaTextoInativo ?? visual.JanelaTexto);
        _borda = Cor(visual.JanelaBorda ?? visual.JanelaTitulo!);
        _cantos = visual.JanelaQuadrada ? 1 : 0; // 1 = sem arredondar

        // Janelas que já estão abertas
        _frente = NativeMethods.GetForegroundWindow();
        foreach (var janela in JanelasAbertas.Listar()) Aplicar(janela.Hwnd, janela.Hwnd == _frente);

        _aoEvento = (_, _, hwnd, _, _, _, _) => AoTrocarDeJanela(hwnd);
        _gancho = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, IntPtr.Zero, _aoEvento, 0, 0,
                                  WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    }

    private void AoTrocarDeJanela(IntPtr hwnd)
    {
        try
        {
            if (hwnd == IntPtr.Zero || hwnd == _frente) return;
            if (_frente != IntPtr.Zero && IsWindow(_frente)) Aplicar(_frente, false);
            _frente = hwnd;
            Aplicar(hwnd, true);
            if (_mexidas.Count > 200) _mexidas.RemoveWhere(h => !IsWindow(h)); // esquece as que já fecharam
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private void Aplicar(IntPtr hwnd, bool ativa)
    {
        int titulo = ativa ? _ativa : _inativa, texto = ativa ? _texto : _textoInativo, borda = _borda, cantos = _cantos;
        int resultado = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, ref titulo, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR, ref texto, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, ref borda, 4);
        if (_cantos != 0) DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, ref cantos, 4);
        _mexidas.Add(hwnd);

        // Uma linha no registro.log na primeira vez, para saber se o Windows aceitou
        if (!_avisou)
        {
            _avisou = true;
            Registro.Info($"Molduras: primeira janela \"{JanelasAbertas.Titulo(hwnd)}\" -> resultado 0x{resultado:X8} (0 = aceito)");
        }
    }

    public void Dispose()
    {
        if (_gancho != IntPtr.Zero) UnhookWinEvent(_gancho);
        _gancho = IntPtr.Zero;
        foreach (var hwnd in _mexidas)
        {
            if (!IsWindow(hwnd)) continue;
            int padrao = CorPadrao, cantos = 0;
            DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, ref padrao, 4);
            DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR, ref padrao, 4);
            DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, ref padrao, 4);
            if (_cantos != 0) DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, ref cantos, 4);
        }
        _mexidas.Clear();
    }

    /// <summary>"#RRGGBB" para o formato do Windows (0x00BBGGRR).</summary>
    private static int Cor(string hex)
    {
        var c = SistemaVisual.ParaCor(hex);
        return c.R | (c.G << 8) | (c.B << 16);
    }

    private delegate void WinEventDelegate(IntPtr gancho, uint evento, IntPtr hwnd, int objeto, int filho, uint thread, uint tempo);

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int atributo, ref int valor, int tamanho);

    [DllImport("user32.dll")]
    private static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr modulo, WinEventDelegate funcao, uint processo, uint thread, uint flags);

    [DllImport("user32.dll")]
    private static extern bool UnhookWinEvent(IntPtr gancho);

    [DllImport("user32.dll")]
    private static extern bool IsWindow(IntPtr hwnd);
}
