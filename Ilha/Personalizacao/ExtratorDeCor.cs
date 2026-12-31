using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Ilha.Personalizacao;

/// <summary>
/// "Cor automática" (como o Material You do Android): olha o papel de parede
/// e escolhe a cor viva que mais aparece nele, já ajustada para ficar bonita como destaque.
/// </summary>
internal static class ExtratorDeCor
{
    private const int Baldes = 36; // faixas de matiz de 10 graus

    /// <summary>Cor de destaque tirada da imagem, ou null se ela for cinza/preta/branca demais.</summary>
    public static Color? DaImagem(string caminho)
    {
        if (string.IsNullOrWhiteSpace(caminho) || !File.Exists(caminho)) return null;

        // As imagens do WPF são mais seguras numa thread própria "STA"
        Color? resultado = null;
        var thread = new Thread(() =>
        {
            try { resultado = Calcular(caminho); }
            catch (Exception ex) { Registro.Erro(ex); }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.IsBackground = true;
        thread.Start();
        thread.Join(TimeSpan.FromSeconds(10));
        return resultado;
    }

    /// <summary>Cor do papel de parede do modo (claro ou escuro) da aparência.</summary>
    public static Color? DoPapel(AparenciaConfig a, bool claro)
    {
        string papel = claro ? a.PapelClaro : a.PapelEscuro;
        if (string.IsNullOrWhiteSpace(papel) || !File.Exists(papel)) papel = claro ? a.PapelEscuro : a.PapelClaro;
        if (string.IsNullOrWhiteSpace(papel) || !File.Exists(papel)) papel = SistemaVisual.PapelAtual();
        return DaImagem(papel);
    }

    private static Color? Calcular(string caminho)
    {
        var imagem = new BitmapImage();
        imagem.BeginInit();
        imagem.UriSource = new Uri(caminho, UriKind.Absolute);
        imagem.CacheOption = BitmapCacheOption.OnLoad;
        imagem.CreateOptions = BitmapCreateOptions.IgnoreImageCache;
        imagem.DecodePixelWidth = 120; // pequena: rápido e suficiente
        imagem.EndInit();
        imagem.Freeze();

        var bgra = new FormatConvertedBitmap(imagem, PixelFormats.Bgra32, null, 0);
        int largura = bgra.PixelWidth, altura = bgra.PixelHeight;
        var pixels = new byte[largura * altura * 4];
        bgra.CopyPixels(pixels, largura * 4, 0);

        var peso = new double[Baldes];
        var somaR = new double[Baldes];
        var somaG = new double[Baldes];
        var somaB = new double[Baldes];
        double total = 0;

        for (int i = 0; i < pixels.Length; i += 4)
        {
            byte b = pixels[i], g = pixels[i + 1], r = pixels[i + 2];
            var (h, s, v) = ParaHsv(r, g, b);
            if (s < 0.22 || v < 0.2) continue; // ignora cinzas e sombras

            double p = s * s * v;              // cores vivas pesam mais
            int balde = (int)(h / 360 * Baldes) % Baldes;
            peso[balde] += p;
            somaR[balde] += r * p;
            somaG[balde] += g * p;
            somaB[balde] += b * p;
            total += p;
        }

        // Pouca cor na imagem: deixa a cor atual como está
        if (total < largura * altura * 0.01) return null;

        // Melhor faixa somando as vizinhas (cores parecidas se juntam)
        int melhor = 0;
        double melhorPeso = -1;
        for (int k = 0; k < Baldes; k++)
        {
            double soma = peso[(k + Baldes - 1) % Baldes] + peso[k] + peso[(k + 1) % Baldes];
            if (soma > melhorPeso) { melhorPeso = soma; melhor = k; }
        }

        double pr = 0, pg = 0, pb = 0, pp = 0;
        foreach (int k in new[] { (melhor + Baldes - 1) % Baldes, melhor, (melhor + 1) % Baldes })
        {
            pr += somaR[k]; pg += somaG[k]; pb += somaB[k]; pp += peso[k];
        }
        if (pp <= 0) return null;

        // Ajusta para virar uma boa cor de destaque: viva, mas não estourada
        var (hm, sm, vm) = ParaHsv((byte)(pr / pp), (byte)(pg / pp), (byte)(pb / pp));
        return DeHsv(hm, Math.Clamp(sm, 0.45, 0.85), Math.Clamp(vm, 0.78, 1.0));
    }

    private static (double H, double S, double V) ParaHsv(byte r, byte g, byte b)
    {
        double rf = r / 255.0, gf = g / 255.0, bf = b / 255.0;
        double max = Math.Max(rf, Math.Max(gf, bf)), min = Math.Min(rf, Math.Min(gf, bf));
        double d = max - min;
        double h = 0;
        if (d > 0)
        {
            if (max == rf) h = 60 * (((gf - bf) / d) % 6);
            else if (max == gf) h = 60 * ((bf - rf) / d + 2);
            else h = 60 * ((rf - gf) / d + 4);
        }
        if (h < 0) h += 360;
        return (h, max == 0 ? 0 : d / max, max);
    }

    private static Color DeHsv(double h, double s, double v)
    {
        double c = v * s;
        double x = c * (1 - Math.Abs(h / 60 % 2 - 1));
        double m = v - c;
        (double r, double g, double b) = h switch
        {
            < 60 => (c, x, 0.0),
            < 120 => (x, c, 0.0),
            < 180 => (0.0, c, x),
            < 240 => (0.0, x, c),
            < 300 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        return Color.FromRgb((byte)Math.Round((r + m) * 255), (byte)Math.Round((g + m) * 255), (byte)Math.Round((b + m) * 255));
    }
}
