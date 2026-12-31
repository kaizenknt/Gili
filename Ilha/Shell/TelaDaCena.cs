using System.Windows;
using System.Windows.Media;

namespace Ilha.Shell;

/// <summary>Superfície onde a cena é desenhada a cada quadro.</summary>
public class TelaDaCena : FrameworkElement
{
    internal Cena? Cena { get; set; }
    internal ContextoCena Contexto { get; } = new();
    internal Func<Config>? Configuracao { get; set; }

    /// <summary>Quando definida, a tela inteira fica dessa cor (usado para testar se a cena aparece).</summary>
    internal Color? CorDeTeste { get; set; }

    protected override void OnRender(DrawingContext dc)
    {
        if (CorDeTeste is { } teste)
        {
            dc.DrawRectangle(new SolidColorBrush(teste), null, new Rect(RenderSize));
            return;
        }
        if (Cena == null || RenderSize.Width < 1 || RenderSize.Height < 1) return;
        try
        {
            Cena.Desenhar(dc, RenderSize, Contexto);
            if (Configuracao != null) Sobreposicoes.Desenhar(dc, RenderSize, Contexto, Configuracao());
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Cena = null; // não fica repetindo o erro a cada quadro
        }
    }
}
