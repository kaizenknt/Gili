using System.Globalization;
using System.Windows;
using System.Windows.Media;
using Ilha.Personalizacao;

namespace Ilha.Shell;

/// <summary>
/// Elementos desenhados por cima da cena: relógio (vários estilos), data e uma frase.
/// Leem a configuração a cada quadro, então mudanças na Central aparecem na hora.
/// </summary>
internal static class Sobreposicoes
{
    private static readonly CultureInfo PtBr = new("pt-BR");
    private static readonly Brush Branco = Congelar(new SolidColorBrush(Colors.White));
    private static readonly Brush Sombra = Congelar(new SolidColorBrush(Color.FromArgb(0x55, 0, 0, 0)));
    private static readonly Brush BrancoSuave = Congelar(new SolidColorBrush(Color.FromArgb(0xD9, 0xFF, 0xFF, 0xFF)));

    public static void Desenhar(DrawingContext dc, Size t, ContextoCena c, Config cfg)
    {
        string estilo = cfg.RelogioEstilo;
        bool data = cfg.RelogioData;
        string frase = cfg.TextoNaTela?.Trim() ?? "";
        if (estilo == "Nenhum" && !data && frase.Length == 0) return;

        var acento = SistemaVisual.ParaCor(cfg.Aparencia.CorDestaque);
        double margem = t.Height * 0.09;

        // Monta os blocos (de cima para baixo) e calcula o tamanho total
        var blocos = new List<(double Altura, double Largura, Action<Point> Desenhar)>();

        if (estilo == "Analogico")
        {
            double raio = t.Height * 0.14;
            blocos.Add((raio * 2, raio * 2, origem => Analogico(dc, new Point(origem.X + raio, origem.Y + raio), raio, c.Agora, acento)));
        }
        else if (estilo != "Nenhum")
        {
            var hora = TextoDoRelogio(estilo, c.Agora.ToString("HH:mm"), t, c.PixelsPorDip, acento);
            blocos.Add((hora.Height, hora.Width, origem => DesenharHora(dc, estilo, hora, origem, acento)));
        }

        if (data)
        {
            string texto = c.Agora.ToString("dddd, d 'de' MMMM", PtBr);
            texto = char.ToUpper(texto[0]) + texto[1..];
            var formatado = Texto(texto, t.Height * 0.032, FontWeights.Normal, BrancoSuave, c.PixelsPorDip);
            blocos.Add((formatado.Height, formatado.Width, origem => ComSombra(dc, formatado, origem)));
        }

        if (frase.Length > 0)
        {
            var formatado = Texto(frase, t.Height * 0.026, FontWeights.Normal, BrancoSuave, c.PixelsPorDip);
            formatado.MaxTextWidth = t.Width * 0.6;
            formatado.TextAlignment = TextAlignment.Left;
            blocos.Add((formatado.Height, formatado.Width, origem => ComSombra(dc, formatado, origem)));
        }

        if (blocos.Count == 0) return;
        double espaco = t.Height * 0.012;
        double alturaTotal = blocos.Sum(b => b.Altura) + espaco * (blocos.Count - 1);

        // Posição na tela
        string posicao = cfg.RelogioPosicao;
        bool centralizar = posicao == "Centro";
        double y = posicao switch
        {
            "Centro" => (t.Height - alturaTotal) / 2,
            "SuperiorEsquerdo" or "SuperiorDireito" => margem,
            _ => t.Height - margem - alturaTotal, // inferiores
        };

        foreach (var bloco in blocos)
        {
            double x = centralizar ? (t.Width - bloco.Largura) / 2
                     : posicao.EndsWith("Direito") ? t.Width - margem - bloco.Largura
                     : margem;
            bloco.Desenhar(new Point(x, y));
            y += bloco.Altura + espaco;
        }
    }

    // ------------------------------------------------------------------

    private static FormattedText TextoDoRelogio(string estilo, string hora, Size t, double ppd, Color acento) => estilo switch
    {
        "Fino" => Texto(hora, t.Height * 0.2, FontWeights.ExtraLight, Branco, ppd),
        "Neon" => Texto(hora, t.Height * 0.15, FontWeights.SemiBold, Congelar(new SolidColorBrush(Clarear(acento))), ppd),
        _ => Texto(hora, t.Height * 0.16, FontWeights.Light, Branco, ppd), // Grande
    };

    private static void DesenharHora(DrawingContext dc, string estilo, FormattedText hora, Point origem, Color acento)
    {
        if (estilo == "Neon")
        {
            // Brilho de neon: o contorno do texto com canetas largas e transparentes
            var forma = hora.BuildGeometry(origem);
            dc.DrawGeometry(null, Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x22, acento.R, acento.G, acento.B))), 22)), forma);
            dc.DrawGeometry(null, Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x44, acento.R, acento.G, acento.B))), 10)), forma);
            dc.DrawGeometry(null, Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x99, acento.R, acento.G, acento.B))), 4)), forma);
            dc.DrawText(hora, origem);
            return;
        }
        ComSombra(dc, hora, origem);
    }

    private static void Analogico(DrawingContext dc, Point centro, double raio, DateTime agora, Color acento)
    {
        var fundo = new RadialGradientBrush(Color.FromArgb(0x55, 0, 0, 0), Color.FromArgb(0x22, 0, 0, 0));
        fundo.Freeze();
        dc.DrawEllipse(fundo, Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x99, 0xFF, 0xFF, 0xFF))), raio * 0.025)), centro, raio, raio);

        for (int i = 0; i < 60; i++)
        {
            bool hora = i % 5 == 0;
            double angulo = i * Math.PI / 30;
            var direcao = new Vector(Math.Sin(angulo), -Math.Cos(angulo));
            double dentro = hora ? 0.82 : 0.9;
            var caneta = Congelar(new Pen(hora ? Branco : BrancoSuave, raio * (hora ? 0.03 : 0.012)) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round });
            dc.DrawLine(caneta, centro + direcao * raio * dentro, centro + direcao * raio * 0.95);
        }

        double segundos = agora.Second + agora.Millisecond / 1000.0;
        double minutos = agora.Minute + segundos / 60;
        double horas = agora.Hour % 12 + minutos / 60;
        Ponteiro(dc, centro, horas * 30, raio * 0.5, raio * 0.055, Branco);
        Ponteiro(dc, centro, minutos * 6, raio * 0.75, raio * 0.035, Branco);
        Ponteiro(dc, centro, segundos * 6, raio * 0.82, raio * 0.014, Congelar(new SolidColorBrush(acento)));
        dc.DrawEllipse(Congelar(new SolidColorBrush(acento)), null, centro, raio * 0.04, raio * 0.04);
    }

    private static void Ponteiro(DrawingContext dc, Point centro, double graus, double comprimento, double espessura, Brush cor)
    {
        double angulo = graus * Math.PI / 180;
        var direcao = new Vector(Math.Sin(angulo), -Math.Cos(angulo));
        var caneta = Congelar(new Pen(cor, espessura) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round });
        dc.DrawLine(caneta, centro - direcao * comprimento * 0.12, centro + direcao * comprimento);
    }

    private static void ComSombra(DrawingContext dc, FormattedText texto, Point origem)
    {
        var sombra = texto.BuildGeometry(new Point(origem.X + 2, origem.Y + 3));
        dc.DrawGeometry(Sombra, null, sombra);
        dc.DrawText(texto, origem);
    }

    private static FormattedText Texto(string texto, double tamanho, FontWeight peso, Brush cor, double ppd) =>
        new(texto, PtBr, FlowDirection.LeftToRight,
            new Typeface(new FontFamily("Segoe UI Variable Display, Segoe UI"), FontStyles.Normal, peso, FontStretches.Normal),
            Math.Max(8, tamanho), cor, ppd <= 0 ? 1 : ppd);

    private static Color Clarear(Color c) => Color.FromRgb(
        (byte)(c.R + (255 - c.R) * 0.35), (byte)(c.G + (255 - c.G) * 0.35), (byte)(c.B + (255 - c.B) * 0.35));

    private static T Congelar<T>(T objeto) where T : Freezable
    {
        objeto.Freeze();
        return objeto;
    }
}
