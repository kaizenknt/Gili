using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Ilha.Personalizacao;

/// <summary>Temas que já vêm no sistema. Edite ou adicione os seus aqui.</summary>
internal static class TemasProntos
{
    public static readonly List<Tema> Todos = new()
    {
        new Tema
        {
            Nome = "Meia-noite", Modo = "Escuro", CorDestaque = "#0A84FF",
            GradienteEscuro = new[] { "#0B1026", "#1B2A6B", "#05060F" },
            GradienteClaro = new[] { "#DCE6FF", "#9DB8FF", "#F5F7FF" },
        },
        new Tema
        {
            Nome = "Aurora", Modo = "Escuro", CorDestaque = "#30D158", CorNaBarra = true,
            GradienteEscuro = new[] { "#04141A", "#0E5E54", "#3B1F6E" },
            GradienteClaro = new[] { "#E3FFF6", "#9BE7D3", "#D9CCFF" },
        },
        new Tema
        {
            Nome = "Pôr do sol", Modo = "Escuro", CorDestaque = "#FF9F0A",
            GradienteEscuro = new[] { "#1A0B1F", "#7A2E4D", "#E0703A" },
            GradienteClaro = new[] { "#FFE9D6", "#FFB38A", "#F59AB5" },
        },
        new Tema
        {
            Nome = "Lavanda", Modo = "Claro", CorDestaque = "#BF5AF2",
            GradienteClaro = new[] { "#F6F0FF", "#DCC8FF", "#F0E6FF" },
            GradienteEscuro = new[] { "#140B24", "#3D2466", "#0E0818" },
        },
        new Tema
        {
            Nome = "Nuvem", Modo = "Claro", CorDestaque = "#0A84FF",
            GradienteClaro = new[] { "#F2F5FA", "#D5E2F2", "#FFFFFF" },
            GradienteEscuro = new[] { "#0E1116", "#26303D", "#090B0E" },
        },
        new Tema
        {
            Nome = "Dia e noite", Modo = "Automatico", CorDestaque = "#5E5CE6",
            GradienteClaro = new[] { "#E8F1FF", "#B9D4FF", "#FFF4E0" },
            GradienteEscuro = new[] { "#070B1A", "#1F2A55", "#0A0F24" },
        },
    };

    /// <summary>Copia o tema para a aparência (gerando os papéis de parede se for preciso).</summary>
    public static void CopiarPara(Tema tema, AparenciaConfig a)
    {
        a.Tema = tema.Nome;
        a.Modo = tema.Modo;
        a.CorDestaque = tema.CorDestaque;
        a.Transparencia = tema.Transparencia;
        a.CorNaBarra = tema.CorNaBarra;
        a.CorNasJanelas = tema.CorNasJanelas;
        a.Sons = tema.Sons;

        a.PapelClaro = tema.GradienteClaro.Length > 0
            ? GeradorDePapel.Obter(tema.Nome + "-claro", tema.GradienteClaro)
            : tema.PapelClaro;
        a.PapelEscuro = tema.GradienteEscuro.Length > 0
            ? GeradorDePapel.Obter(tema.Nome + "-escuro", tema.GradienteEscuro)
            : tema.PapelEscuro;
    }

    /// <summary>Cria um tema com o visual atual (para "Salvar como tema").</summary>
    public static Tema DoAtual(string nome, AparenciaConfig a) => new()
    {
        Nome = nome,
        Modo = a.Modo,
        CorDestaque = a.CorDestaque,
        Transparencia = a.Transparencia,
        CorNaBarra = a.CorNaBarra,
        CorNasJanelas = a.CorNasJanelas,
        Sons = a.Sons,
        PapelClaro = a.PapelClaro,
        PapelEscuro = a.PapelEscuro,
    };
}

/// <summary>Desenha papéis de parede em gradiente no tamanho da tela.</summary>
internal static class GeradorDePapel
{
    public static string Pasta => Path.Combine(Config.Pasta, "PapeisDeParede");

    /// <summary>Devolve o arquivo do papel de parede, gerando na primeira vez.</summary>
    public static string Obter(string nome, string[] cores)
    {
        foreach (char c in Path.GetInvalidFileNameChars()) nome = nome.Replace(c, '_');
        string caminho = Path.Combine(Pasta, nome + ".png");
        if (!File.Exists(caminho)) Gerar(caminho, cores);
        return caminho;
    }

    /// <summary>As mesmas cores, bem mais escuras, para o modo escuro.</summary>
    public static string[] Escurecer(string[] cores) => cores.Select(c =>
    {
        var cor = SistemaVisual.ParaCor(c);
        return SistemaVisual.ParaHex(Color.FromRgb((byte)(cor.R * 0.24), (byte)(cor.G * 0.24), (byte)(cor.B * 0.30)));
    }).ToArray();

    /// <summary>Pincel para a miniatura do tema na Central.</summary>
    public static LinearGradientBrush Pincel(string[] cores)
    {
        var lista = cores.Select(SistemaVisual.ParaCor).ToArray();
        if (lista.Length == 0) lista = new[] { Colors.Black };
        var pincel = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 1) };
        for (int i = 0; i < lista.Length; i++)
            pincel.GradientStops.Add(new GradientStop(lista[i], lista.Length == 1 ? 0 : (double)i / (lista.Length - 1)));
        pincel.Freeze();
        return pincel;
    }

    private static void Gerar(string caminho, string[] cores)
    {
        // Tamanho do monitor principal (mínimo Full HD).
        var tela = Telas.Listar().FirstOrDefault();
        int largura = Math.Max(1920, tela?.Area.Largura ?? 1920);
        int altura = Math.Max(1080, tela?.Area.Altura ?? 1080);
        var area = new Rect(0, 0, largura, altura);

        var desenho = new DrawingVisual();
        using (var dc = desenho.RenderOpen())
        {
            // Fundo em diagonal
            dc.DrawRectangle(Pincel(cores), null, area);

            // Brilho suave no canto superior direito
            var corBrilho = SistemaVisual.ParaCor(cores.Length > 1 ? cores[1] : cores[0]);
            var brilho = new RadialGradientBrush(
                Color.FromArgb(0x90, corBrilho.R, corBrilho.G, corBrilho.B),
                Color.FromArgb(0x00, corBrilho.R, corBrilho.G, corBrilho.B))
            {
                Center = new Point(0.78, 0.18),
                GradientOrigin = new Point(0.78, 0.18),
                RadiusX = 0.55,
                RadiusY = 0.75,
            };
            dc.DrawRectangle(brilho, null, area);

            // Sombra suave embaixo à esquerda
            var sombra = new RadialGradientBrush(Color.FromArgb(0x50, 0, 0, 0), Color.FromArgb(0, 0, 0, 0))
            {
                Center = new Point(0.15, 0.95),
                GradientOrigin = new Point(0.15, 0.95),
                RadiusX = 0.6,
                RadiusY = 0.6,
            };
            dc.DrawRectangle(sombra, null, area);
        }

        var imagem = new RenderTargetBitmap(largura, altura, 96, 96, PixelFormats.Pbgra32);
        imagem.Render(desenho);

        var codificador = new PngBitmapEncoder();
        codificador.Frames.Add(BitmapFrame.Create(imagem));
        Directory.CreateDirectory(Pasta);
        using var arquivo = File.Create(caminho);
        codificador.Save(arquivo);
    }
}
