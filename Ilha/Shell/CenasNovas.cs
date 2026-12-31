using System.Windows;
using System.Windows.Media;
using Ilha.Personalizacao;

namespace Ilha.Shell;

// =====================================================================
// Paleta (o papel de parede dos pacotes de paleta)
// Manchas de cor grandes e suaves flutuando + ondas na parte de baixo.
// =====================================================================

internal sealed class CenaPaleta : Cena
{
    private readonly Brush _fundo;
    private readonly Brush[] _manchas;
    private readonly Brush[] _ondas;
    private readonly bool _claro;
    private readonly Brush _brilho;
    private readonly (double X, double Y, double R, double Fase)[] _pontos;

    public CenaPaleta(Paleta paleta)
    {
        _claro = paleta.Claro;
        var fundo = Cor(paleta.Fundo);
        var superficie = Cor(paleta.Superficie);
        _fundo = Congelar(new LinearGradientBrush(fundo, Misturar(fundo, superficie, 0.9), 90));

        var cores = paleta.Cores.Select(Cor).ToArray();
        _manchas = cores.Select(c => Radial(c, _claro ? 0.42 : 0.5)).ToArray();
        _ondas = cores.Select(c =>
        {
            var pincel = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
            pincel.GradientStops.Add(new GradientStop(Alfa(c, _claro ? 0.45 : 0.55), 0));
            pincel.GradientStops.Add(new GradientStop(Alfa(Misturar(c, fundo, 0.6), _claro ? 0.6 : 0.8), 1));
            return (Brush)Congelar(pincel);
        }).ToArray();
        _brilho = Congelar(new SolidColorBrush(Cor(paleta.Texto)));

        var aleatorio = new Random(paleta.Id.Length * 31 + paleta.Nome.Length);
        _pontos = Enumerable.Range(0, 70)
            .Select(_ => (aleatorio.NextDouble(), aleatorio.NextDouble() * 0.65, 0.6 + aleatorio.NextDouble() * 1.1, aleatorio.NextDouble() * 6.28))
            .ToArray();
    }

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(_fundo, null, new Rect(t));

        // Manchas de cor flutuando devagar (como uma lâmpada de lava)
        for (int i = 0; i < _manchas.Length; i++)
        {
            double fase = i * 1.9;
            double x = t.Width * (0.5 + 0.4 * Math.Sin(c.Tempo * 0.06 * (1 + i * 0.17) + fase));
            double y = t.Height * (0.38 + 0.28 * Math.Cos(c.Tempo * 0.05 * (1 + i * 0.13) + fase * 1.3));
            double r = t.Height * (0.42 + 0.1 * Math.Sin(c.Tempo * 0.09 + i));
            dc.DrawEllipse(_manchas[i], null, new Point(x, y), r * 1.35, r);
        }

        // Pontinhos de luz (só nas paletas escuras)
        if (!_claro)
        {
            foreach (var p in _pontos)
            {
                dc.PushOpacity(0.15 + 0.35 * (0.5 + 0.5 * Math.Sin(c.Tempo * 0.9 + p.Fase)));
                dc.DrawEllipse(_brilho, null, new Point(p.X * t.Width, p.Y * t.Height), p.R, p.R);
                dc.Pop();
            }
        }

        // Três ondas embaixo, cada uma com uma cor da paleta
        for (int k = 0; k < 3; k++)
        {
            double baseY = t.Height * (0.7 + k * 0.09);
            double amplitude = t.Height * (0.035 - k * 0.006);
            double velocidade = 0.25 + k * 0.12;
            var geometria = new StreamGeometry();
            using (var g = geometria.Open())
            {
                g.BeginFigure(new Point(0, t.Height), true, true);
                for (double x = 0; x <= t.Width + 24; x += 24)
                {
                    double y = baseY
                               + amplitude * Math.Sin(x * 0.0035 + c.Tempo * velocidade + k * 2.2)
                               + amplitude * 0.5 * Math.Sin(x * 0.009 - c.Tempo * velocidade * 0.7 + k);
                    g.LineTo(new Point(x, y), true, false);
                }
                g.LineTo(new Point(t.Width, t.Height), true, false);
            }
            geometria.Freeze();
            dc.DrawGeometry(_ondas[(k * 2) % _ondas.Length], null, geometria);
        }
    }
}

// =====================================================================
// Chuva na janela
// =====================================================================

internal sealed class CenaChuva : Cena
{
    private sealed class Gota
    {
        public double X, Y, R, Velocidade, Inicio;
    }

    private sealed class Pingo
    {
        public double X, Y, Velocidade, Comprimento;
    }

    private static readonly Brush Fundo = Vertical(("#070B18", 0), ("#0E1530", 0.55), ("#1A1630", 1));
    private static readonly Brush[] Luzes = new[] { "#FF9F0A", "#FFD60A", "#FF375F", "#64D2FF", "#BF5AF2", "#FF6B4A" }
        .Select(h => Radial(Cor(h), 0.4)).ToArray();
    private static readonly Brush CorpoGota = Congelar(new RadialGradientBrush(Color.FromArgb(0x18, 0xFF, 0xFF, 0xFF), Color.FromArgb(0x70, 0x04, 0x07, 0x12)));
    private static readonly Pen BordaGota = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x55, 0xC8, 0xD8, 0xFF))), 0.8));
    private static readonly Brush BrilhoGota = Congelar(new SolidColorBrush(Color.FromArgb(0xC0, 0xFF, 0xFF, 0xFF)));
    private static readonly Pen Chuva = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x2E, 0xC8, 0xD8, 0xFF))), 1));
    private static readonly Pen Rastro = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x22, 0xC8, 0xD8, 0xFF))), 2.2)
    {
        StartLineCap = PenLineCap.Round,
        EndLineCap = PenLineCap.Round,
    });

    private readonly Random _aleatorio = new(5);
    private (double X, double Y, double R, int Cor, double Fase)[] _luzes = Array.Empty<(double, double, double, int, double)>();
    private readonly List<Gota> _gotas = new();
    private List<Pingo> _chuva = new();
    private Size _tamanho;
    private int _maximoDeGotas;

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        if (t != _tamanho) Criar(t);
        double dt = Math.Min(c.Delta, 0.1);

        dc.DrawRectangle(Fundo, null, new Rect(t));

        // Luzes da cidade desfocadas (bokeh)
        foreach (var luz in _luzes)
        {
            dc.PushOpacity(0.7 + 0.3 * Math.Sin(c.Tempo * 0.6 + luz.Fase));
            dc.DrawEllipse(Luzes[luz.Cor], null, new Point(luz.X, luz.Y), luz.R, luz.R);
            dc.Pop();
        }

        // Chuva caindo lá fora
        foreach (var p in _chuva)
        {
            p.Y += p.Velocidade * dt;
            p.X -= p.Velocidade * 0.12 * dt;
            if (p.Y > t.Height)
            {
                p.Y = -p.Comprimento;
                p.X = _aleatorio.NextDouble() * (t.Width + 100);
            }
            dc.DrawLine(Chuva, new Point(p.X, p.Y), new Point(p.X - p.Comprimento * 0.12, p.Y + p.Comprimento));
        }

        // Gotas no vidro: paradas, e de vez em quando uma escorre
        for (int i = _gotas.Count - 1; i >= 0; i--)
        {
            var g = _gotas[i];
            if (g.Velocidade == 0 && g.R > 2.5 && _aleatorio.NextDouble() < dt * 0.015 * g.R)
            {
                g.Velocidade = 40 + _aleatorio.NextDouble() * 110;
                g.Inicio = g.Y;
            }

            if (g.Velocidade > 0)
            {
                g.Y += g.Velocidade * dt;
                g.X += Math.Sin(g.Y * 0.05) * 0.25;
                double inicioRastro = Math.Max(g.Inicio, g.Y - 220);
                dc.DrawLine(Rastro, new Point(g.X, inicioRastro), new Point(g.X, g.Y - g.R));
                if (g.Y > t.Height + 20)
                {
                    _gotas.RemoveAt(i);
                    continue;
                }
            }

            double alongar = g.Velocidade > 0 ? 1.25 : 1.0;
            dc.DrawEllipse(CorpoGota, BordaGota, new Point(g.X, g.Y), g.R, g.R * alongar);
            dc.DrawEllipse(BrilhoGota, null, new Point(g.X - g.R * 0.35, g.Y - g.R * 0.4), g.R * 0.22, g.R * 0.22);
        }

        // Gotas novas batendo no vidro
        if (_gotas.Count < _maximoDeGotas && _aleatorio.NextDouble() < dt * 30)
            _gotas.Add(NovaGota(t));
    }

    private void Criar(Size t)
    {
        _tamanho = t;
        _luzes = Enumerable.Range(0, 42).Select(_ => (
                _aleatorio.NextDouble() * t.Width,
                t.Height * (0.35 + _aleatorio.NextDouble() * 0.6),
                t.Height * (0.025 + _aleatorio.NextDouble() * 0.07),
                _aleatorio.Next(Luzes.Length),
                _aleatorio.NextDouble() * 6.28))
            .ToArray();
        _chuva = Enumerable.Range(0, 140).Select(_ => new Pingo
        {
            X = _aleatorio.NextDouble() * (t.Width + 100),
            Y = _aleatorio.NextDouble() * t.Height,
            Velocidade = 700 + _aleatorio.NextDouble() * 500,
            Comprimento = 14 + _aleatorio.NextDouble() * 22,
        }).ToList();

        _maximoDeGotas = (int)Math.Clamp(t.Width * t.Height / 7000, 80, 320);
        _gotas.Clear();
        for (int i = 0; i < _maximoDeGotas * 0.8; i++) _gotas.Add(NovaGota(t));
    }

    private Gota NovaGota(Size t)
    {
        double tamanho = _aleatorio.NextDouble();
        return new Gota
        {
            X = _aleatorio.NextDouble() * t.Width,
            Y = _aleatorio.NextDouble() * t.Height,
            R = 1.2 + tamanho * tamanho * 6, // a maioria pequena, algumas grandes
        };
    }
}

// =====================================================================
// Sumi (tinta nanquim, preto e carmim)
// =====================================================================

internal sealed class CenaSumi : Cena
{
    private sealed class Petala
    {
        public double X, Y, VX, VY, Angulo, Giro, Tamanho;
        public int Cor;
    }

    private static readonly Brush Fundo = Vertical(("#0A0A0C", 0), ("#141012", 0.6), ("#1C0E11", 1));
    private static readonly Brush Sol = Congelar(new RadialGradientBrush(Color.FromRgb(0xE5, 0x38, 0x3B), Color.FromRgb(0x9D, 0x02, 0x08)));
    private static readonly Brush HaloSol = Radial(Color.FromRgb(0xE5, 0x38, 0x3B), 0.28);
    private static readonly Brush Nevoa = Radial(Colors.White, 0.07);
    private static readonly Brush[] Montanhas =
    {
        Congelar(new SolidColorBrush(Color.FromArgb(0xFF, 0x2A, 0x23, 0x26))),
        Congelar(new SolidColorBrush(Color.FromArgb(0xFF, 0x1D, 0x18, 0x1A))),
        Congelar(new SolidColorBrush(Color.FromArgb(0xFF, 0x12, 0x0F, 0x10))),
        Congelar(new SolidColorBrush(Color.FromArgb(0xFF, 0x08, 0x07, 0x07))),
    };
    private static readonly Brush[] CoresPetala = new[] { "#E5383B", "#F28482", "#FFB3C1" }
        .Select(h => (Brush)Congelar(new SolidColorBrush(Alfa(Cor(h), 0.85)))).ToArray();

    private readonly Random _aleatorio = new(9);
    private List<Petala> _petalas = new();
    private Size _tamanho;

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        if (t != _tamanho) Criar(t);
        double dt = Math.Min(c.Delta, 0.1);

        dc.DrawRectangle(Fundo, null, new Rect(t));

        // Sol vermelho, respirando bem devagar
        var centro = new Point(t.Width * 0.68, t.Height * 0.34);
        double raio = t.Height * 0.16;
        dc.DrawEllipse(HaloSol, null, centro, raio * (2.6 + 0.15 * Math.Sin(c.Tempo * 0.4)), raio * (2.6 + 0.15 * Math.Sin(c.Tempo * 0.4)));
        dc.DrawEllipse(Sol, null, centro, raio, raio);

        // Camadas de montanha em nanquim, com névoa passando entre elas
        double[] alturas = { 0.42, 0.31, 0.2, 0.09 };
        for (int k = 0; k < Montanhas.Length; k++)
        {
            dc.DrawGeometry(Montanhas[k], null,
                Morros(t, t.Height * alturas[k], 0.0028 + k * 0.0011, 1.2 + k * 2.3, t.Height * (0.09 - k * 0.015)));

            double x = (c.Tempo * (8 + k * 5) + k * t.Width * 0.37) % (t.Width * 1.6) - t.Width * 0.3;
            dc.DrawEllipse(Nevoa, null, new Point(x, t.Height * (1 - alturas[k] + 0.02)), t.Width * 0.35, t.Height * 0.05);
        }

        // Pétalas caindo e girando
        foreach (var p in _petalas)
        {
            p.X += (p.VX + Math.Sin(c.Tempo * 0.8 + p.Angulo * 0.02) * 12) * dt;
            p.Y += p.VY * dt;
            p.Angulo += p.Giro * dt;
            if (p.Y > t.Height + 20 || p.X < -30)
            {
                p.Y = -20 - _aleatorio.NextDouble() * 80;
                p.X = _aleatorio.NextDouble() * t.Width * 1.2;
            }
            dc.PushTransform(new RotateTransform(p.Angulo, p.X, p.Y));
            dc.DrawEllipse(CoresPetala[p.Cor], null, new Point(p.X, p.Y), p.Tamanho, p.Tamanho * 0.55);
            dc.Pop();
        }
    }

    private void Criar(Size t)
    {
        _tamanho = t;
        _petalas = Enumerable.Range(0, 55).Select(_ => new Petala
        {
            X = _aleatorio.NextDouble() * t.Width,
            Y = _aleatorio.NextDouble() * t.Height,
            VX = -10 - _aleatorio.NextDouble() * 25,
            VY = 18 + _aleatorio.NextDouble() * 30,
            Angulo = _aleatorio.NextDouble() * 360,
            Giro = (_aleatorio.NextDouble() - 0.5) * 120,
            Tamanho = 3 + _aleatorio.NextDouble() * 4,
            Cor = _aleatorio.Next(CoresPetala.Length),
        }).ToList();
    }
}

// =====================================================================
// Café lofi
// =====================================================================

internal sealed class CenaCafe : Cena
{
    private static readonly Brush Parede = Vertical(("#1E1613", 0), ("#140E0C", 1));
    private static readonly Brush CeuDaJanela = Vertical(("#0A1230", 0), ("#231D48", 0.7), ("#3A2550", 1));
    private static readonly Brush Lua = Congelar(new SolidColorBrush(Color.FromRgb(0xF2, 0xEC, 0xD8)));
    private static readonly Brush HaloLua = Radial(Color.FromRgb(0xF2, 0xEC, 0xD8), 0.25);
    private static readonly Brush Predio = Congelar(new SolidColorBrush(Color.FromRgb(0x0C, 0x0D, 0x1C)));
    private static readonly Brush JanelaAcesa = Congelar(new SolidColorBrush(Color.FromRgb(0xFF, 0xC8, 0x6B)));
    private static readonly Pen Moldura = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromRgb(0x2B, 0x1F, 0x1A))), 12));
    private static readonly Pen Travessa = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromRgb(0x2B, 0x1F, 0x1A))), 6));
    private static readonly Brush Mesa = Vertical(("#3A281E", 0), ("#24170F", 1));
    private static readonly Brush Caneca = Vertical(("#C9744A", 0), ("#8E4A2C", 1));
    private static readonly Pen Alca = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromRgb(0x9E, 0x55, 0x33))), 6));
    private static readonly Brush Escuro = Congelar(new SolidColorBrush(Color.FromRgb(0x0D, 0x09, 0x08)));
    private static readonly Brush Planta = Congelar(new SolidColorBrush(Color.FromRgb(0x1C, 0x33, 0x24)));
    private static readonly Brush Luz = Radial(Color.FromRgb(0xFF, 0xB3, 0x5C), 0.38);
    private static readonly Brush Cupula = Vertical(("#E8A15A", 0), ("#9A5A2A", 1));
    private static readonly Pen Chuvisco = Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb(0x30, 0xB8, 0xC8, 0xFF))), 1));
    private static readonly Brush[] Livros = new[] { "#5E3A54", "#2F4858", "#7A5230" }
        .Select(h => (Brush)Congelar(new SolidColorBrush(Cor(h)))).ToArray();
    private static readonly Pen Vapor;

    static CenaCafe()
    {
        var pincel = new LinearGradientBrush { StartPoint = new Point(0, 1), EndPoint = new Point(0, 0) };
        pincel.GradientStops.Add(new GradientStop(Color.FromArgb(0x70, 0xFF, 0xFF, 0xFF), 0));
        pincel.GradientStops.Add(new GradientStop(Color.FromArgb(0x00, 0xFF, 0xFF, 0xFF), 1));
        Vapor = Congelar(new Pen(Congelar(pincel), 4) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round });
    }

    private readonly (double X, double Largura, double Altura, int Semente)[] _predios;

    public CenaCafe()
    {
        var aleatorio = new Random(21);
        var lista = new List<(double, double, double, int)>();
        double x = 0;
        while (x < 1)
        {
            double largura = 0.05 + aleatorio.NextDouble() * 0.08;
            lista.Add((x, largura, 0.25 + aleatorio.NextDouble() * 0.5, aleatorio.Next()));
            x += largura + 0.005;
        }
        _predios = lista.ToArray();
    }

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(Parede, null, new Rect(t));

        // Janela com a cidade lá fora
        var janela = new Rect(t.Width * 0.1, t.Height * 0.1, t.Width * 0.5, t.Height * 0.56);
        dc.PushClip(new RectangleGeometry(janela));
        dc.DrawRectangle(CeuDaJanela, null, janela);
        var lua = new Point(janela.Right - janela.Width * 0.18, janela.Top + janela.Height * 0.2);
        dc.DrawEllipse(HaloLua, null, lua, janela.Height * 0.2, janela.Height * 0.2);
        dc.DrawEllipse(Lua, null, lua, janela.Height * 0.055, janela.Height * 0.055);

        foreach (var p in _predios)
        {
            var predio = new Rect(janela.Left + p.X * janela.Width, janela.Bottom - p.Altura * janela.Height,
                                  p.Largura * janela.Width, p.Altura * janela.Height);
            dc.DrawRectangle(Predio, null, predio);

            // Janelinhas acesas (algumas acendem e apagam de vez em quando)
            var sorteio = new Random(p.Semente);
            double lado = Math.Max(3, janela.Width * 0.008);
            for (double yy = predio.Top + lado * 2; yy < predio.Bottom - lado; yy += lado * 2.6)
            for (double xx = predio.Left + lado; xx < predio.Right - lado * 1.5; xx += lado * 2.2)
            {
                double chance = sorteio.NextDouble();
                double fase = sorteio.NextDouble() * 100;
                bool acesa = chance < 0.32 && Math.Sin(c.Tempo * 0.05 + fase) > -0.8;
                if (!acesa) continue;
                dc.PushOpacity(0.55 + 0.4 * sorteio.NextDouble());
                dc.DrawRectangle(JanelaAcesa, null, new Rect(xx, yy, lado, lado * 1.3));
                dc.Pop();
            }
        }

        // Chuvisco lá fora
        for (int i = 0; i < 60; i++)
        {
            double x = janela.Left + ((i * 97.13 + c.Tempo * 30) % janela.Width);
            double y = janela.Top + ((i * 53.7 + c.Tempo * 420) % (janela.Height + 30)) - 30;
            dc.DrawLine(Chuvisco, new Point(x, y), new Point(x - 3, y + 18));
        }
        dc.Pop();

        // Moldura da janela
        dc.DrawRectangle(null, Moldura, janela);
        dc.DrawLine(Travessa, new Point(janela.Left + janela.Width / 2, janela.Top), new Point(janela.Left + janela.Width / 2, janela.Bottom));
        dc.DrawLine(Travessa, new Point(janela.Left, janela.Top + janela.Height * 0.45), new Point(janela.Right, janela.Top + janela.Height * 0.45));

        // Luz quente da luminária
        var lampada = new Point(t.Width * 0.8, t.Height * 0.48);
        double brilho = 0.92 + 0.08 * Math.Sin(c.Tempo * 2.1) * Math.Sin(c.Tempo * 0.7);
        dc.PushOpacity(brilho);
        dc.DrawEllipse(Luz, null, lampada, t.Height * 0.55, t.Height * 0.5);
        dc.Pop();

        // Mesa
        double topoMesa = t.Height * 0.74;
        dc.DrawRectangle(Mesa, null, new Rect(0, topoMesa, t.Width, t.Height - topoMesa));

        // Luminária (haste e cúpula)
        dc.DrawRectangle(Escuro, null, new Rect(lampada.X - 3, lampada.Y, 6, topoMesa - lampada.Y));
        dc.DrawRectangle(Escuro, null, new Rect(lampada.X - t.Height * 0.05, topoMesa - 8, t.Height * 0.1, 8));
        var cupula = new StreamGeometry();
        using (var g = cupula.Open())
        {
            double w = t.Height * 0.09;
            g.BeginFigure(new Point(lampada.X - w * 0.45, lampada.Y - w * 0.75), true, true);
            g.LineTo(new Point(lampada.X + w * 0.45, lampada.Y - w * 0.75), true, false);
            g.LineTo(new Point(lampada.X + w, lampada.Y + w * 0.1), true, false);
            g.LineTo(new Point(lampada.X - w, lampada.Y + w * 0.1), true, false);
        }
        cupula.Freeze();
        dc.DrawGeometry(Cupula, null, cupula);

        // Pilha de livros
        double alturaLivro = t.Height * 0.022;
        for (int i = 0; i < Livros.Length; i++)
        {
            double largura = t.Width * (0.11 - i * 0.012);
            dc.DrawRoundedRectangle(Livros[i], null,
                new Rect(t.Width * 0.12 + i * 6, topoMesa - alturaLivro * (i + 1), largura, alturaLivro - 1), 2, 2);
        }

        // Plantinha
        var vaso = new Rect(t.Width * 0.06, topoMesa - t.Height * 0.06, t.Height * 0.06, t.Height * 0.06);
        for (int f = 0; f < 6; f++)
        {
            double angulo = -150 + f * 24 + 4 * Math.Sin(c.Tempo * 0.8 + f);
            var centroFolha = new Point(vaso.Left + vaso.Width / 2 + Math.Cos(angulo * Math.PI / 180) * t.Height * 0.05,
                                        vaso.Top + Math.Sin(angulo * Math.PI / 180) * t.Height * 0.05);
            dc.PushTransform(new RotateTransform(angulo, centroFolha.X, centroFolha.Y));
            dc.DrawEllipse(Planta, null, centroFolha, t.Height * 0.04, t.Height * 0.013);
            dc.Pop();
        }
        dc.DrawRoundedRectangle(Escuro, null, vaso, 4, 4);

        // Caneca com café
        double larguraCaneca = t.Height * 0.075;
        var caneca = new Rect(t.Width * 0.66, topoMesa - larguraCaneca * 1.05, larguraCaneca, larguraCaneca * 1.05);
        dc.DrawEllipse(null, Alca, new Point(caneca.Right + larguraCaneca * 0.08, caneca.Top + caneca.Height * 0.45),
                       larguraCaneca * 0.22, larguraCaneca * 0.26);
        dc.DrawRoundedRectangle(Caneca, null, caneca, 6, 6);

        // Vapor subindo em curvas
        for (int k = 0; k < 3; k++)
        {
            var vapor = new StreamGeometry();
            using (var g = vapor.Open())
            {
                double baseX = caneca.Left + caneca.Width * (0.28 + k * 0.22);
                double altura = t.Height * 0.16;
                g.BeginFigure(new Point(baseX, caneca.Top - 4), false, false);
                for (double d = 4; d <= altura; d += 4)
                {
                    double progresso = d / altura;
                    double x = baseX + Math.Sin(d * 0.06 - c.Tempo * 1.6 + k * 2) * 8 * progresso;
                    g.LineTo(new Point(x, caneca.Top - 4 - d), true, true);
                }
            }
            vapor.Freeze();
            dc.DrawGeometry(null, Vapor, vapor);
        }
    }
}

// =====================================================================
// Lareira
// =====================================================================

internal sealed class CenaLareira : Cena
{
    private sealed class Brasa
    {
        public double X, Y, VX, VY, Vida, Tamanho;
    }

    private static readonly Brush Sala = Vertical(("#0D0807", 0), ("#160C09", 1));
    private static readonly Brush LuzQuente = Radial(Color.FromRgb(0xFF, 0x7A, 0x2F), 0.32);
    private static readonly Brush Pedra = Vertical(("#30251F", 0), ("#1E1713", 1));
    private static readonly Brush Prateleira = Vertical(("#4A3426", 0), ("#2C1E16", 1));
    private static readonly Brush Boca = Congelar(new SolidColorBrush(Color.FromRgb(0x06, 0x03, 0x03)));
    private static readonly Brush Piso = Vertical(("#1C120E", 0), ("#0E0907", 1));
    private static readonly Brush Lenha = Vertical(("#4B2E1A", 0), ("#25150B", 1));
    private static readonly Brush ChamaFora = Chama(("#FF2A00", 0.0), ("#FF5A1F", 0.35), ("#FF9500", 0.75), ("#FFB000", 1.0));
    private static readonly Brush ChamaDentro = Chama(("#FFB000", 0.0), ("#FFD86B", 0.5), ("#FFF6CF", 1.0));
    private static readonly Brush CorBrasa = Congelar(new SolidColorBrush(Color.FromRgb(0xFF, 0xA0, 0x3A)));
    private static readonly Brush BrilhoBrasa = Radial(Color.FromRgb(0xFF, 0x7A, 0x2F), 0.6);

    private readonly Random _aleatorio = new(13);
    private readonly List<Brasa> _brasas = new();

    /// <summary>Gradiente de baixo (base) para cima (ponta transparente).</summary>
    private static Brush Chama(params (string Hex, double Posicao)[] paradas)
    {
        var pincel = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) };
        pincel.GradientStops.Add(new GradientStop(Alfa(Cor(paradas[0].Hex), 0), 0));
        foreach (var (hex, posicao) in paradas)
            pincel.GradientStops.Add(new GradientStop(Alfa(Cor(hex), 0.95), 0.15 + posicao * 0.85));
        return Congelar(pincel);
    }

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        double dt = Math.Min(c.Delta, 0.1);
        dc.DrawRectangle(Sala, null, new Rect(t));

        // A luz do fogo tremendo na sala
        double tremor = 0.85 + 0.1 * Math.Sin(c.Tempo * 7.3) + 0.05 * Math.Sin(c.Tempo * 13.1);
        var fogo = new Point(t.Width / 2, t.Height * 0.8);
        dc.PushOpacity(tremor);
        dc.DrawEllipse(LuzQuente, null, fogo, t.Width * 0.6, t.Height * 0.85);
        dc.Pop();

        // Piso, lareira de pedra e prateleira
        dc.DrawRectangle(Piso, null, new Rect(0, t.Height * 0.92, t.Width, t.Height * 0.08));
        var lareira = new Rect(t.Width * 0.3, t.Height * 0.4, t.Width * 0.4, t.Height * 0.52);
        dc.DrawRectangle(Pedra, null, lareira);
        dc.DrawRoundedRectangle(Prateleira, null, new Rect(t.Width * 0.27, t.Height * 0.37, t.Width * 0.46, t.Height * 0.04), 3, 3);

        var boca = new Rect(t.Width * 0.36, t.Height * 0.52, t.Width * 0.28, t.Height * 0.4);
        var arco = new CombinedGeometry(GeometryCombineMode.Union,
            new RectangleGeometry(new Rect(boca.Left, boca.Top + boca.Width * 0.18, boca.Width, boca.Height - boca.Width * 0.18)),
            new EllipseGeometry(new Point(boca.Left + boca.Width / 2, boca.Top + boca.Width * 0.18), boca.Width / 2, boca.Width * 0.18));
        arco.Freeze();
        dc.DrawGeometry(Boca, null, arco);

        dc.PushClip(arco);
        double baseFogo = boca.Bottom - boca.Height * 0.12;

        // Chamas: línguas que sobem e balançam (de fora para dentro)
        DesenharChamas(dc, c, boca, baseFogo, ChamaFora, 7, 0.75, 1.0);
        DesenharChamas(dc, c, boca, baseFogo, ChamaDentro, 5, 0.45, 0.55);

        // Lenha
        double w = boca.Width * 0.75, h = boca.Height * 0.07;
        var centroLenha = new Point(boca.Left + boca.Width / 2, baseFogo + h * 0.6);
        dc.PushTransform(new RotateTransform(-6, centroLenha.X, centroLenha.Y));
        dc.DrawRoundedRectangle(Lenha, null, new Rect(centroLenha.X - w / 2, centroLenha.Y - h / 2, w, h), h / 2, h / 2);
        dc.Pop();
        dc.PushTransform(new RotateTransform(7, centroLenha.X, centroLenha.Y + h * 0.7));
        dc.DrawRoundedRectangle(Lenha, null, new Rect(centroLenha.X - w / 2, centroLenha.Y + h * 0.2, w, h), h / 2, h / 2);
        dc.Pop();
        dc.Pop();

        // Brasas subindo
        if (_aleatorio.NextDouble() < dt * 22)
        {
            _brasas.Add(new Brasa
            {
                X = boca.Left + boca.Width * (0.25 + _aleatorio.NextDouble() * 0.5),
                Y = baseFogo,
                VX = (_aleatorio.NextDouble() - 0.5) * 30,
                VY = -60 - _aleatorio.NextDouble() * 90,
                Vida = 1,
                Tamanho = 1 + _aleatorio.NextDouble() * 2,
            });
        }
        for (int i = _brasas.Count - 1; i >= 0; i--)
        {
            var b = _brasas[i];
            b.X += (b.VX + Math.Sin(c.Tempo * 3 + i) * 12) * dt;
            b.Y += b.VY * dt;
            b.Vida -= dt * 0.45;
            if (b.Vida <= 0) { _brasas.RemoveAt(i); continue; }
            dc.PushOpacity(b.Vida);
            dc.DrawEllipse(BrilhoBrasa, null, new Point(b.X, b.Y), b.Tamanho * 4, b.Tamanho * 4);
            dc.DrawEllipse(CorBrasa, null, new Point(b.X, b.Y), b.Tamanho, b.Tamanho);
            dc.Pop();
        }
    }

    private static void DesenharChamas(DrawingContext dc, ContextoCena c, Rect boca, double baseFogo, Brush pincel,
                                       int quantidade, double alturaMaxima, double larguraRelativa)
    {
        double larguraTotal = boca.Width * 0.7 * larguraRelativa;
        double inicio = boca.Left + (boca.Width - larguraTotal) / 2;
        double largura = larguraTotal / quantidade * 1.8;
        for (int i = 0; i < quantidade; i++)
        {
            double centro = inicio + larguraTotal * (i + 0.5) / quantidade;
            double pulso = 0.6 + 0.25 * Math.Sin(c.Tempo * (5.1 + i * 0.7) + i * 1.9) + 0.15 * Math.Sin(c.Tempo * (9.3 + i) + i);
            double meio = 1 - Math.Abs(i - (quantidade - 1) / 2.0) / quantidade; // as do meio são mais altas
            double altura = boca.Height * alturaMaxima * pulso * (0.55 + 0.45 * meio);
            double balanco = Math.Sin(c.Tempo * (3.3 + i * 0.4) + i) * largura * 0.35;

            var chama = new StreamGeometry();
            using (var g = chama.Open())
            {
                g.BeginFigure(new Point(centro - largura / 2, baseFogo), true, true);
                g.QuadraticBezierTo(new Point(centro - largura * 0.55, baseFogo - altura * 0.55),
                                    new Point(centro + balanco, baseFogo - altura), true, false);
                g.QuadraticBezierTo(new Point(centro + largura * 0.55, baseFogo - altura * 0.55),
                                    new Point(centro + largura / 2, baseFogo), true, false);
            }
            chama.Freeze();
            dc.DrawGeometry(pincel, null, chama);
        }
    }
}

// =====================================================================
// Preto e branco (curvas de relevo que se mexem e pulsam com o som)
// =====================================================================

internal sealed class CenaMonocromo : Cena
{
    private static readonly Brush Fundo = Congelar(new RadialGradientBrush(Color.FromRgb(0x12, 0x12, 0x12), Color.FromRgb(0x00, 0x00, 0x00)));
    private static readonly Pen[] Linhas = Enumerable.Range(0, 24)
        .Select(i => Congelar(new Pen(Congelar(new SolidColorBrush(Color.FromArgb((byte)(230 - i * 8), 0xFF, 0xFF, 0xFF))), 1.1)))
        .ToArray();

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(Fundo, null, new Rect(t));

        bool silencio = c.Faixas.Max() < 0.03f;
        double graves = silencio ? 0 : c.Graves;
        var centro = new Point(t.Width * (0.5 + 0.06 * Math.Sin(c.Tempo * 0.07)), t.Height * (0.5 + 0.05 * Math.Cos(c.Tempo * 0.05)));
        double passo = Math.Max(t.Width, t.Height) * 0.028;

        for (int anel = 0; anel < Linhas.Length; anel++)
        {
            double raioBase = passo * (anel + 1.5) * (1 + graves * 0.12);
            var geometria = new StreamGeometry();
            using (var g = geometria.Open())
            {
                const int pontos = 120;
                for (int i = 0; i <= pontos; i++)
                {
                    double a = i / (double)pontos * Math.PI * 2;
                    int faixa = Math.Min(AudioDoSistema.NumeroDeFaixas - 1, (int)(Math.Abs(Math.Sin(a)) * 30));
                    double som = silencio ? 0 : c.Faixas[faixa] * passo * 0.8;
                    double deformacao =
                        Math.Sin(a * 3 + c.Tempo * 0.25 + anel * 0.32) * passo * 0.7
                        + Math.Sin(a * 5 - c.Tempo * 0.18 + anel * 0.21) * passo * 0.45
                        + Math.Sin(a * 2 + c.Tempo * 0.11) * passo * 1.1;
                    double r = raioBase + deformacao + som;
                    var p = new Point(centro.X + Math.Cos(a) * r * 1.25, centro.Y + Math.Sin(a) * r);
                    if (i == 0) g.BeginFigure(p, false, true);
                    else g.LineTo(p, true, true);
                }
            }
            geometria.Freeze();
            dc.DrawGeometry(null, Linhas[anel], geometria);
        }
    }
}

// =====================================================================
// Foco (respiração + progresso do dia, semana e ano)
// =====================================================================

internal sealed class CenaFoco : Cena
{
    private static readonly Brush Fundo = Vertical(("#071417", 0), ("#0C2628", 0.6), ("#081315", 1));
    private static readonly Color Acento = Color.FromRgb(0x00, 0xC7, 0xBE);
    private static readonly Brush Nucleo = Radial(Acento, 0.45);
    private static readonly Pen Anel = Congelar(new Pen(Congelar(new SolidColorBrush(Alfa(Acento, 0.7))), 2));
    private static readonly Pen AnelFraco = Congelar(new Pen(Congelar(new SolidColorBrush(Alfa(Acento, 0.18))), 1));
    private static readonly Brush Texto1 = Congelar(new SolidColorBrush(Color.FromArgb(0xE6, 0xFF, 0xFF, 0xFF)));
    private static readonly Brush Texto2 = Congelar(new SolidColorBrush(Color.FromArgb(0x99, 0xFF, 0xFF, 0xFF)));
    private static readonly Brush Trilha = Congelar(new SolidColorBrush(Color.FromArgb(0x26, 0xFF, 0xFF, 0xFF)));
    private static readonly Brush Preenchimento = Congelar(new SolidColorBrush(Acento));

    // Ciclo de respiração: 4 s inspirando, 2 s segurando, 6 s soltando
    private const double Inspirar = 4, Segurar = 2, Soltar = 6;

    public override void Desenhar(DrawingContext dc, Size t, ContextoCena c)
    {
        dc.DrawRectangle(Fundo, null, new Rect(t));

        double ciclo = c.Tempo % (Inspirar + Segurar + Soltar);
        string instrucao;
        double abertura;
        if (ciclo < Inspirar) { abertura = Suave(ciclo / Inspirar); instrucao = "Inspire"; }
        else if (ciclo < Inspirar + Segurar) { abertura = 1; instrucao = "Segure"; }
        else { abertura = 1 - Suave((ciclo - Inspirar - Segurar) / Soltar); instrucao = "Solte"; }
        if (c.Estatico) abertura = 0.6;

        var centro = new Point(t.Width / 2, t.Height * 0.45);
        double raio = t.Height * (0.1 + 0.09 * abertura);
        dc.DrawEllipse(null, AnelFraco, centro, t.Height * 0.2, t.Height * 0.2);
        dc.DrawEllipse(Nucleo, null, centro, raio * 1.6, raio * 1.6);
        dc.DrawEllipse(null, Anel, centro, raio, raio);

        if (c.Estatico) return;

        var texto = Texto(instrucao, t.Height * 0.03, Texto1, c.PixelsPorDip, FontWeights.Light);
        dc.DrawText(texto, new Point(centro.X - texto.Width / 2, centro.Y + t.Height * 0.23));

        // Progresso do dia, da semana e do ano
        var agora = c.Agora;
        double dia = agora.TimeOfDay.TotalHours / 24;
        int diaDaSemana = ((int)agora.DayOfWeek + 6) % 7; // segunda = 0
        double semana = (diaDaSemana + dia) / 7;
        double ano = (agora.DayOfYear - 1 + dia) / (DateTime.IsLeapYear(agora.Year) ? 366 : 365);

        double x = t.Width * 0.06, largura = t.Width * 0.16, y = t.Height * 0.66;
        foreach (var (nome, valor) in new[] { ("Dia", dia), ("Semana", semana), ("Ano", ano) })
        {
            var rotulo = Texto(nome, 13, Texto2, c.PixelsPorDip);
            var numero = Texto($"{valor * 100:0}%", 13, Texto1, c.PixelsPorDip, FontWeights.SemiBold);
            dc.DrawText(rotulo, new Point(x, y));
            dc.DrawText(numero, new Point(x + largura - numero.Width, y));
            dc.DrawRoundedRectangle(Trilha, null, new Rect(x, y + 22, largura, 4), 2, 2);
            dc.DrawRoundedRectangle(Preenchimento, null, new Rect(x, y + 22, Math.Max(4, largura * valor), 4), 2, 2);
            y += 44;
        }
    }

    private static double Suave(double x) => 0.5 - 0.5 * Math.Cos(Math.Clamp(x, 0, 1) * Math.PI);
}
