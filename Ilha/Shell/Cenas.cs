using System.Globalization;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Ilha.Personalizacao;

namespace Ilha.Shell;

/// <summary>O que a cena precisa saber a cada quadro.</summary>
internal sealed class ContextoCena
{
    public double Tempo;                 // segundos desde o início
    public double Delta = 1.0 / 30;      // segundos desde o quadro anterior
    public Point Cursor = new(-9999, -9999);
    public float[] Faixas = new float[AudioDoSistema.NumeroDeFaixas];
    public float Graves;
    public DateTime Agora = DateTime.Now;
    public double PixelsPorDip = 1;
    public bool Estatico;                // quadro parado (miniatura / papel de parede normal)
}

/// <summary>Uma cena animada do papel de parede vivo.</summary>
internal abstract class Cena
{
    public abstract void Desenhar(DrawingContext dc, Size tamanho, ContextoCena c);

    protected static Color Cor(string hex) => SistemaVisual.ParaCor(hex);

    protected static Color Alfa(Color c, double alfa) =>
        Color.FromArgb((byte)Math.Clamp(alfa * 255, 0, 255), c.R, c.G, c.B);

    protected static Color Misturar(Color a, Color b, double t)
    {
        t = Math.Clamp(t, 0, 1);
        return Color.FromArgb(
            (byte)(a.A + (b.A - a.A) * t),
            (byte)(a.R + (b.R - a.R) * t),
            (byte)(a.G + (b.G - a.G) * t),
            (byte)(a.B + (b.B - a.B) * t));
    }

    protected static FormattedText Texto(string texto, double tamanho, Brush pincel, double pixelsPorDip,
                                         FontWeight? peso = null)
        => new(texto, CultureInfo.CurrentCulture, FlowDirection.LeftToRight,
               new Typeface(new FontFamily("Segoe UI Variable Display, Segoe UI"), FontStyles.Normal,
                            peso ?? FontWeights.Normal, FontStretches.Normal),
               tamanho, pincel, pixelsPorDip);

    protected static Brush Radial(Color cor, double alfaCentro)
        => Congelar(new RadialGradientBrush(Alfa(cor, alfaCentro), Alfa(cor, 0)));

    protected static T Congelar<T>(T objeto) where T : Freezable
    {
        objeto.Freeze();
        return objeto;
    }

    protected static LinearGradientBrush Vertical(params (string Hex, double Posicao)[] paradas)
    {
        var pincel = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
        foreach (var (hex, posicao) in paradas) pincel.GradientStops.Add(new GradientStop(Cor(hex), posicao));
        pincel.Freeze();
        return pincel;
    }

    /// <summary>Silhueta de morros/montanhas na parte de baixo.</summary>
    protected static StreamGeometry Morros(Size t, double altura, double frequencia, double fase, double amplitude)
    {
        var geometria = new StreamGeometry();
        using (var g = geometria.Open())
        {
            g.BeginFigure(new Point(0, t.Height), true, true);
            for (double x = 0; x <= t.Width + 20; x += 20)
            {
                double y = t.Height - altura
                           - amplitude * Math.Sin(x * frequencia + fase)
                           - amplitude * 0.45 * Math.Sin(x * frequencia * 2.7 + fase * 1.7);
                g.LineTo(new Point(x, y), true, false);
            }
            g.LineTo(new Point(t.Width, t.Height), true, false);
        }
        geometria.Freeze();
        return geometria;
    }
}

/// <summary>Informações de uma cena (mostradas na Central).</summary>
/// <param name="Acento">Cor de destaque que o Windows ganha com a cena.</param>
/// <param name="Modo">"Escuro", "Claro" ou "Automatico" (claro de dia, escuro de noite).</param>
internal sealed record InfoCena(string Id, string Nome, string Descricao, string Acento, string Modo, bool UsaAudio, Func<Cena> Criar);

internal static class Cenas
{
    public static readonly List<InfoCena> Todas = new()
    {
        new("aurora", "Aurora", "Aurora boreal ondulando sobre as montanhas, com estrelas piscando.", "#30D158", "Escuro", false, () => new CenaAurora()),
        new("neon", "Neon", "Pôr do sol retrô com grade em perspectiva andando até o horizonte.", "#FF375F", "Escuro", false, () => new CenaNeon()),
        new("constelacao", "Constelação", "Partículas ligadas por linhas que fogem do cursor do mouse.", "#0A84FF", "Escuro", false, () => new CenaConstelacao()),
        new("visualizador", "Visualizador", "Barras em círculo que dançam com o som que está tocando no PC.", "#BF5AF2", "Escuro", true, () => new CenaVisualizador()),
        new("ceu", "Céu real", "O céu segue o horário de verdade: amanhecer, sol, pôr do sol, lua e estrelas.", "#FF9F0A", "Automatico", false, () => new CenaCeu()),
        new("chuva", "Chuva na janela", "Gotas escorrendo no vidro, com as luzes da cidade desfocadas lá fora.", "#64D2FF", "Escuro", false, () => new CenaChuva()),
        new("sumi", "Sumi", "Montanhas em tinta nanquim, sol vermelho e pétalas caindo. Preto e carmim.", "#E5383B", "Escuro", false, () => new CenaSumi()),
        new("cafe", "Café lofi", "Uma mesa à noite: café fumegando, luminária acesa e a cidade pela janela.", "#E0A458", "Escuro", false, () => new CenaCafe()),
        new("lareira", "Lareira", "Fogo crepitando, com brasas subindo e a luz quente iluminando a sala.", "#FF7A2F", "Escuro", false, () => new CenaLareira()),
        new("monocromo", "Preto e branco", "Linhas de relevo brancas sobre preto, que se movem devagar e pulsam com o som.", "#AEAEB2", "Escuro", true, () => new CenaMonocromo()),
        new("foco", "Foco", "Círculo de respiração para acalmar, com o progresso do dia, da semana e do ano.", "#00C7BE", "Escuro", false, () => new CenaFoco()),
    };

    public static InfoCena? Obter(string id)
    {
        // Cenas dos pacotes de paleta ("paleta-nord", "paleta-dracula"...)
        if (id.StartsWith(Paletas.PrefixoCena, StringComparison.Ordinal))
            return Paletas.Obter(id[Paletas.PrefixoCena.Length..])?.Cena;
        return Todas.FirstOrDefault(c => c.Id == id);
    }

    /// <summary>Desenha um quadro parado da cena (miniatura ou papel de parede estático).</summary>
    public static BitmapSource Quadro(InfoCena info, int largura, int altura, double tempo, DateTime agora)
    {
        var cena = info.Criar();
        var contexto = new ContextoCena { Tempo = tempo, Agora = agora, Estatico = true };
        var tamanho = new Size(largura, altura);

        // Algumas cenas precisam de alguns quadros para "se arrumar"
        for (int i = 0; i < 3; i++)
        {
            using var lixo = new DrawingVisual().RenderOpen();
            cena.Desenhar(lixo, tamanho, contexto);
        }

        var desenho = new DrawingVisual();
        using (var dc = desenho.RenderOpen()) cena.Desenhar(dc, tamanho, contexto);
        var imagem = new RenderTargetBitmap(largura, altura, 96, 96, PixelFormats.Pbgra32);
        imagem.Render(desenho);
        imagem.Freeze();
        return imagem;
    }

    /// <summary>Salva um quadro da cena no tamanho da tela, para usar como papel de parede normal.</summary>
    public static string SalvarComoPapel(InfoCena info, DateTime agora, string sufixo)
    {
        var tela = Telas.Listar().FirstOrDefault();
        int largura = Math.Max(1920, tela?.Area.Largura ?? 1920);
        int altura = Math.Max(1080, tela?.Area.Altura ?? 1080);
        var imagem = Quadro(info, largura, altura, 4.0, agora);

        Directory.CreateDirectory(GeradorDePapel.Pasta);
        string caminho = Path.Combine(GeradorDePapel.Pasta, $"cena-{info.Id}-{sufixo}.png");
        var codificador = new PngBitmapEncoder();
        codificador.Frames.Add(BitmapFrame.Create(imagem));
        using var arquivo = File.Create(caminho);
        codificador.Save(arquivo);
        return caminho;
    }
}

// =====================================================================
// Aurora
// =====================================================================

internal sealed class CenaAurora : Cena
{
    private static readonly Brush Fundo = Vertical(("#020814", 0), ("#04141A", 0.6), ("#0A2A2A", 1));
    private static readonly Brush Estrela = Congelar(new SolidColorBrush(Colors.White));
    private static readonly Brush MontanhaLonge = Congelar(new SolidColorBrush(Color.FromRgb(0x03, 0x10, 0x16)));
    private static readonly Brush MontanhaPerto = Congelar(new SolidColorBrush(Color.FromRgb(0x01, 0x06, 0x0A)));
    private static readonly string[] CoresFaixas = { "#30D158", "#64D2FF", "#BF5AF2" };
    private readonly Brush[] _faixas;
    private readonly (double X, double Y, double R, double Fase, double Vel)[] _estrelas;

    public CenaAurora()
    {
        var aleatorio = new Random(7);
        _estrelas = Enumerable.Range(0, 150)
            .Select(_ => (aleatorio.NextDouble(), aleatorio.NextDouble() * 0.6, 0.5 + aleatorio.NextDouble() * 1.2,
                          aleatorio.NextDouble() * 6.28, 0.4 + aleatorio.NextDouble() * 1.6))
            .ToArray();

        _faixas = CoresFaixas.Select(hex =>
        {
            var cor = Cor(hex);
            var pincel = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
            pincel.GradientStops.Add(new GradientStop(Alfa(cor, 0.0), 0));
            pincel.GradientStops.Add(new GradientStop(Alfa(cor, 0.55), 0.18));
            pincel.GradientStops.Add(new GradientStop(Alfa(cor, 0.18), 0.55));
            pincel.GradientStops.Add(new GradientStop(Alfa(cor, 0.0), 1));
            pincel.Freeze();
            return (Brush)pincel;
        }).ToArray();
    }

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(Fundo, null, new Rect(t));

        foreach (var e in _estrelas)
        {
            double brilho = 0.35 + 0.65 * (0.5 + 0.5 * Math.Sin(c.Tempo * e.Vel + e.Fase));
            dc.PushOpacity(brilho * 0.85);
            dc.DrawEllipse(Estrela, null, new Point(e.X * t.Width, e.Y * t.Height), e.R, e.R);
            dc.Pop();
        }

        for (int i = 0; i < _faixas.Length; i++)
        {
            double baseY = t.Height * (0.16 + 0.08 * i);
            double amplitude = t.Height * 0.06;
            double espessura = t.Height * (0.26 - i * 0.04);
            double Onda(double x) =>
                amplitude * Math.Sin(x * 0.0032 + c.Tempo * (0.22 + 0.08 * i) + i * 2.1)
                + amplitude * 0.5 * Math.Sin(x * 0.0085 - c.Tempo * (0.35 + 0.05 * i) + i);

            var geometria = new StreamGeometry();
            using (var g = geometria.Open())
            {
                g.BeginFigure(new Point(0, baseY + Onda(0)), true, true);
                for (double x = 24; x <= t.Width + 24; x += 24)
                    g.LineTo(new Point(x, baseY + Onda(x)), true, false);
                for (double x = t.Width + 24; x >= 0; x -= 24)
                    g.LineTo(new Point(x, baseY + Onda(x) + espessura * (0.65 + 0.35 * Math.Sin(x * 0.004 + c.Tempo * 0.3 + i))), true, false);
            }
            geometria.Freeze();
            dc.DrawGeometry(_faixas[i], null, geometria);
        }

        dc.DrawGeometry(MontanhaLonge, null, Morros(t, t.Height * 0.2, 0.004, 1.3, t.Height * 0.05));
        dc.DrawGeometry(MontanhaPerto, null, Morros(t, t.Height * 0.1, 0.006, 4.0, t.Height * 0.04));
    }
}

// =====================================================================
// Neon (synthwave)
// =====================================================================

internal sealed class CenaNeon : Cena
{
    private static readonly Brush Ceu = Vertical(("#0D0221", 0), ("#3B0A4F", 0.55), ("#B3205A", 0.9), ("#FF375F", 1));
    private static readonly Brush Sol = Vertical(("#FFD60A", 0), ("#FF9F0A", 0.45), ("#FF375F", 1));
    private static readonly Brush Chao = Vertical(("#12001F", 0), ("#05000A", 1));
    private static readonly Brush Faixa = Congelar(new SolidColorBrush(Color.FromRgb(0x3B, 0x0A, 0x4F)));
    private static readonly Pen Brilho = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x40, 0xFF, 0x37, 0x5F))), 5));
    private static readonly Pen Linha = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0xE0, 0xFF, 0x6B, 0x9A))), 1.4));

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        double horizonte = t.Height * 0.62;
        dc.DrawRectangle(Ceu, null, new Rect(0, 0, t.Width, horizonte));

        // Sol listrado
        double raio = t.Height * 0.2;
        var centro = new Point(t.Width / 2, horizonte - raio * 0.2);
        dc.PushClip(new EllipseGeometry(centro, raio, raio));
        dc.DrawRectangle(Sol, null, new Rect(centro.X - raio, centro.Y - raio, raio * 2, raio * 2));
        double passo = raio * 0.16;
        double deslocamento = c.Tempo * 10 % passo;
        for (int k = 0; k < 8; k++)
        {
            double y = centro.Y + k * passo + deslocamento - passo;
            if (y < centro.Y - raio * 0.05) continue;
            dc.DrawRectangle(Faixa, null, new Rect(centro.X - raio, y, raio * 2, 1.5 + k * 1.4));
        }
        dc.Pop();

        // Chão com grade em perspectiva
        dc.DrawRectangle(Chao, null, new Rect(0, horizonte, t.Width, t.Height - horizonte));
        const int linhas = 18;
        double avanco = c.Tempo * 0.6 % 1;
        for (int i = 0; i < linhas; i++)
        {
            double p = (i + avanco) / linhas;
            double y = horizonte + (t.Height - horizonte) * p * p;
            dc.DrawLine(Brilho, new Point(0, y), new Point(t.Width, y));
            dc.DrawLine(Linha, new Point(0, y), new Point(t.Width, y));
        }
        for (int j = -14; j <= 14; j++)
        {
            var topo = new Point(t.Width / 2 + j * t.Width * 0.01, horizonte);
            var base_ = new Point(t.Width / 2 + j * t.Width * 0.11, t.Height);
            dc.DrawLine(Brilho, topo, base_);
            dc.DrawLine(Linha, topo, base_);
        }
        dc.DrawLine(Linha, new Point(0, horizonte), new Point(t.Width, horizonte));
    }
}

// =====================================================================
// Constelação (partículas que fogem do cursor)
// =====================================================================

internal sealed class CenaConstelacao : Cena
{
    private sealed class Particula
    {
        public double X, Y, VX, VY;
    }

    private const double Distancia = 130;
    private const double RaioDoCursor = 170;
    private static readonly Brush Fundo = Congelar(new RadialGradientBrush(Color.FromRgb(0x0B, 0x10, 0x26), Color.FromRgb(0x03, 0x04, 0x0B)));
    private static readonly Brush Ponto = Congelar(new SolidColorBrush(Color.FromRgb(0x64, 0xD2, 0xFF)));
    private static readonly Pen[] Linhas = Enumerable.Range(1, 5)
        .Select(n => Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb((byte)(n * 30), 0x64, 0xD2, 0xFF))), 1)))
        .ToArray();

    private readonly Random _aleatorio = new(3);
    private List<Particula> _particulas = new();
    private Size _tamanho;

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        if (t != _tamanho) Criar(t);
        dc.DrawRectangle(Fundo, null, new Rect(t));

        double dt = Math.Min(c.Delta, 0.1);
        foreach (var p in _particulas)
        {
            // Foge do cursor
            double dx = p.X - c.Cursor.X, dy = p.Y - c.Cursor.Y;
            double d = Math.Sqrt(dx * dx + dy * dy);
            if (d < RaioDoCursor && d > 0.1)
            {
                double forca = (1 - d / RaioDoCursor) * 260 * dt;
                p.VX += dx / d * forca;
                p.VY += dy / d * forca;
            }

            // Limita a velocidade e volta devagar ao normal
            double v = Math.Sqrt(p.VX * p.VX + p.VY * p.VY);
            if (v > 90) { p.VX *= 90 / v; p.VY *= 90 / v; }
            else if (v > 25) { p.VX *= 0.985; p.VY *= 0.985; }

            p.X += p.VX * dt;
            p.Y += p.VY * dt;
            if (p.X < -10) p.X = t.Width + 10; else if (p.X > t.Width + 10) p.X = -10;
            if (p.Y < -10) p.Y = t.Height + 10; else if (p.Y > t.Height + 10) p.Y = -10;
        }

        for (int i = 0; i < _particulas.Count; i++)
        {
            var a = _particulas[i];
            for (int j = i + 1; j < _particulas.Count; j++)
            {
                var b = _particulas[j];
                double dx = a.X - b.X, dy = a.Y - b.Y;
                double d2 = dx * dx + dy * dy;
                if (d2 > Distancia * Distancia) continue;
                int nivel = Math.Clamp((int)((1 - Math.Sqrt(d2) / Distancia) * 5), 0, 4);
                dc.DrawLine(Linhas[nivel], new Point(a.X, a.Y), new Point(b.X, b.Y));
            }
        }
        foreach (var p in _particulas)
            dc.DrawEllipse(Ponto, null, new Point(p.X, p.Y), 2, 2);
    }

    private void Criar(Size t)
    {
        _tamanho = t;
        int quantidade = (int)Math.Clamp(t.Width * t.Height / 16000, 40, 140);
        _particulas = Enumerable.Range(0, quantidade).Select(_ => new Particula
        {
            X = _aleatorio.NextDouble() * t.Width,
            Y = _aleatorio.NextDouble() * t.Height,
            VX = (_aleatorio.NextDouble() - 0.5) * 40,
            VY = (_aleatorio.NextDouble() - 0.5) * 40,
        }).ToList();
    }
}

// =====================================================================
// Visualizador de música
// =====================================================================

internal sealed class CenaVisualizador : Cena
{
    private static readonly Brush Fundo = Congelar(new RadialGradientBrush(Color.FromRgb(0x1A, 0x0B, 0x2E), Color.FromRgb(0x05, 0x03, 0x0A)));
    private static readonly Brush Nucleo = Congelar(new RadialGradientBrush(Color.FromRgb(0xBF, 0x5A, 0xF2), Color.FromRgb(0x3A, 0x1C, 0x7A)));
    private static readonly Brush Texto = Congelar(new SolidColorBrush(Color.FromArgb(0xE6, 0xFF, 0xFF, 0xFF)));
    private static readonly Color Roxo = Color.FromRgb(0xBF, 0x5A, 0xF2);
    private static readonly Color Ciano = Color.FromRgb(0x64, 0xD2, 0xFF);
    private const int Barras = 72;

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(Fundo, null, new Rect(t));

        bool silencio = c.Faixas.Max() < 0.03f;
        double graves = silencio ? 0.15 + 0.1 * Math.Sin(c.Tempo * 1.6) : c.Graves;
        var centro = new Point(t.Width / 2, t.Height / 2);
        double raio = t.Height * 0.15 * (1 + graves * 0.25);

        // Brilho atrás do círculo
        var halo = new RadialGradientBrush(Alfa(Roxo, 0.35 + graves * 0.3), Alfa(Roxo, 0));
        halo.Freeze();
        dc.DrawEllipse(halo, null, centro, raio * 2.6, raio * 2.6);

        // Barras em volta (espelhadas, para ficar simétrico)
        double espessura = 2 * Math.PI * raio * 1.1 / Barras * 0.55;
        int metade = Barras / 2;
        for (int k = 0; k < Barras; k++)
        {
            int indice = k < metade ? k : Barras - 1 - k;
            int faixa = Math.Min(AudioDoSistema.NumeroDeFaixas - 1, indice * AudioDoSistema.NumeroDeFaixas / metade);
            double valor = silencio
                ? 0.07 + 0.05 * Math.Sin(c.Tempo * 2.2 + k * 0.35)
                : c.Faixas[faixa];

            double angulo = k / (double)Barras * 2 * Math.PI - Math.PI / 2;
            var direcao = new Vector(Math.Cos(angulo), Math.Sin(angulo));
            var inicio = centro + direcao * (raio * 1.12);
            var fim = centro + direcao * (raio * 1.12 + raio * (0.08 + valor * 1.5));

            var caneta = new Pen(new SolidColorBrush(Misturar(Roxo, Ciano, indice / (double)metade)), espessura)
            {
                StartLineCap = PenLineCap.Round,
                EndLineCap = PenLineCap.Round,
            };
            caneta.Freeze();
            dc.DrawLine(caneta, inicio, fim);
        }

        // Círculo central com o relógio
        dc.DrawEllipse(Nucleo, null, centro, raio, raio);
        if (c.Estatico) return;
        var hora = new FormattedText(c.Agora.ToString("HH:mm"), CultureInfo.CurrentCulture, FlowDirection.LeftToRight,
            new Typeface(new FontFamily("Segoe UI Variable Display, Segoe UI"), FontStyles.Normal, FontWeights.SemiBold, FontStretches.Normal),
            raio * 0.42, Texto, c.PixelsPorDip);
        dc.DrawText(hora, new Point(centro.X - hora.Width / 2, centro.Y - hora.Height / 2));
    }
}

// =====================================================================
// Céu real (segue o horário)
// =====================================================================

internal sealed class CenaCeu : Cena
{
    // Hora do dia → cor do céu em cima e embaixo
    private static readonly (double Hora, string Topo, string Base)[] Ceus =
    {
        (0, "#03050F", "#0B1026"),
        (5.0, "#0B1026", "#2A1B4F"),
        (6.0, "#2A3A7A", "#FF9F6B"),
        (7.5, "#3F86D8", "#BFE3FF"),
        (12, "#2C78DC", "#A8D8FF"),
        (16.5, "#3A72C0", "#FFD39A"),
        (18.2, "#2A1B5F", "#FF6B4A"),
        (19.5, "#0E1235", "#2A2050"),
        (24, "#03050F", "#0B1026"),
    };

    private static readonly Brush Branco = Congelar(new SolidColorBrush(Colors.White));
    private static readonly Brush Lua = Congelar(new SolidColorBrush(Color.FromRgb(0xF2, 0xF2, 0xF7)));
    private readonly (double X, double Y, double R, double Fase)[] _estrelas;
    private readonly (double Y, double Escala, double Velocidade, double Inicio)[] _nuvens;

    public CenaCeu()
    {
        var aleatorio = new Random(11);
        _estrelas = Enumerable.Range(0, 140)
            .Select(_ => (aleatorio.NextDouble(), aleatorio.NextDouble() * 0.6, 0.5 + aleatorio.NextDouble(), aleatorio.NextDouble() * 6.28))
            .ToArray();
        _nuvens = Enumerable.Range(0, 7)
            .Select(_ => (0.08 + aleatorio.NextDouble() * 0.35, 0.6 + aleatorio.NextDouble() * 0.9, 4 + aleatorio.NextDouble() * 8, aleatorio.NextDouble()))
            .ToArray();
    }

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        double hora = c.Agora.Hour + c.Agora.Minute / 60.0 + c.Agora.Second / 3600.0;
        var (topo, baixo) = CoresDoCeu(hora);

        var ceu = new LinearGradientBrush(topo, baixo, 90);
        ceu.Freeze();
        dc.DrawRectangle(ceu, null, new Rect(t));

        // Quanto é "noite" (0 dia, 1 noite)
        double noite = hora < 5.5 || hora > 19.5 ? 1
                     : hora < 7 ? 1 - (hora - 5.5) / 1.5
                     : hora > 18 ? (hora - 18) / 1.5
                     : 0;

        if (noite > 0.01)
        {
            foreach (var e in _estrelas)
            {
                dc.PushOpacity(noite * (0.45 + 0.55 * (0.5 + 0.5 * Math.Sin(c.Tempo * 1.3 + e.Fase))));
                dc.DrawEllipse(Branco, null, new Point(e.X * t.Width, e.Y * t.Height), e.R, e.R);
                dc.Pop();
            }
        }

        double horizonte = t.Height * 0.78;

        // Sol (6h às 18h) ou lua (18h às 6h), num arco de um lado ao outro
        bool dia = hora >= 6 && hora < 18;
        double progresso = dia ? (hora - 6) / 12 : ((hora + 6) % 24) / 12;
        var astro = new Point(t.Width * (0.08 + 0.84 * progresso), horizonte - Math.Sin(Math.PI * progresso) * t.Height * 0.6);
        double raio = t.Height * 0.045;
        if (dia)
        {
            var brilho = new RadialGradientBrush(Color.FromArgb(0x90, 0xFF, 0xE0, 0x8A), Color.FromArgb(0, 0xFF, 0xE0, 0x8A));
            brilho.Freeze();
            dc.DrawEllipse(brilho, null, astro, raio * 5, raio * 5);
            dc.DrawEllipse(Congelar(new SolidColorBrush(Color.FromRgb(0xFF, 0xEC, 0xB0))), null, astro, raio, raio);
        }
        else
        {
            var brilho = new RadialGradientBrush(Color.FromArgb(0x50, 0xDD, 0xE6, 0xFF), Color.FromArgb(0, 0xDD, 0xE6, 0xFF));
            brilho.Freeze();
            dc.DrawEllipse(brilho, null, astro, raio * 4, raio * 4);
            dc.DrawEllipse(Lua, null, astro, raio * 0.85, raio * 0.85);
        }

        // Nuvens passando devagar
        double opacidadeNuvem = 0.25 + 0.45 * (1 - noite);
        foreach (var n in _nuvens)
        {
            double largura = t.Width * 0.16 * n.Escala;
            double x = (n.Inicio * (t.Width + largura) + c.Tempo * n.Velocidade) % (t.Width + largura * 2) - largura;
            double y = t.Height * n.Y;
            dc.PushOpacity(opacidadeNuvem);
            dc.DrawEllipse(Branco, null, new Point(x, y), largura * 0.5, largura * 0.16);
            dc.DrawEllipse(Branco, null, new Point(x - largura * 0.22, y + largura * 0.04), largura * 0.28, largura * 0.12);
            dc.DrawEllipse(Branco, null, new Point(x + largura * 0.2, y - largura * 0.05), largura * 0.3, largura * 0.15);
            dc.Pop();
        }

        // Morros com a cor do horizonte, mais escuros
        var corLonge = Misturar(baixo, Color.FromRgb(0x10, 0x18, 0x22), 0.65);
        var corPerto = Misturar(baixo, Color.FromRgb(0x05, 0x08, 0x0C), 0.85);
        dc.DrawGeometry(Congelar(new SolidColorBrush(corLonge)), null, Morros(t, t.Height * 0.2, 0.003, 2.0, t.Height * 0.04));
        dc.DrawGeometry(Congelar(new SolidColorBrush(corPerto)), null, Morros(t, t.Height * 0.1, 0.005, 5.0, t.Height * 0.035));
    }

    private static (Color Topo, Color Base) CoresDoCeu(double hora)
    {
        for (int i = 0; i < Ceus.Length - 1; i++)
        {
            var a = Ceus[i];
            var b = Ceus[i + 1];
            if (hora >= a.Hora && hora <= b.Hora)
            {
                double f = (hora - a.Hora) / (b.Hora - a.Hora);
                return (Misturar(Cor(a.Topo), Cor(b.Topo), f), Misturar(Cor(a.Base), Cor(b.Base), f));
            }
        }
        return (Cor(Ceus[0].Topo), Cor(Ceus[0].Base));
    }
}
