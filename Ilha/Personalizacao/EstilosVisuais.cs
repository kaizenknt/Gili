using System.Runtime.InteropServices;
using System.Windows.Media.Imaging;
using libmsstyle;
using CorDesenho = System.Drawing.Color;
using PixelFormats = System.Windows.Media.PixelFormats;

namespace Ilha.Personalizacao;

/// <summary>
/// Estilos visuais completos (.msstyles): o "esqueleto" das janelas clássicas do Windows
/// (botões, menus, listas, seleção, Painel de Controle, textos de destaque...).
///
/// Pega o tema original do próprio Windows (aero.msstyles) e gera uma cópia recolorida
/// com a cor da paleta. O Windows só aceita temas assinados pela Microsoft, então é preciso
/// um "liberador" de temas ativo (o mod UXTheme hook do Windhawk, por exemplo).
/// </summary>
internal static class EstilosVisuais
{
    private static string Windows => Environment.GetFolderPath(Environment.SpecialFolder.Windows);
    public static string Original => Path.Combine(Windows, "Resources", "Themes", "aero", "aero.msstyles");

    /// <summary>Pasta dos estilos gerados: a do sistema (criada pelo instalador) ou, sem permissão, a do usuário.</summary>
    public static string Pasta
    {
        get
        {
            string sistema = Path.Combine(Windows, "Resources", "Themes", "Ilha");
            if (PodeEscrever(sistema)) return sistema;
            return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                                "Microsoft", "Windows", "Themes", "Ilha");
        }
    }

    /// <summary>Gera o estilo da paleta (se ainda não existir) e devolve o caminho do .msstyles.</summary>
    public static string Gerar(Paleta paleta, bool refazer = false)
    {
        string pasta = Path.Combine(Pasta, paleta.Id);
        // O arquivo se chama "aero.msstyles" de propósito: vários programas (o WPF, por exemplo)
        // escolhem como desenhar caixas e botões pelo NOME do tema. Com outro nome eles caem
        // no visual "clássico", e os sinais de marcado somem.
        string destino = Path.Combine(pasta, "aero.msstyles");
        if (!refazer && File.Exists(destino)) return destino;

        Directory.CreateDirectory(pasta);
        string temporaria = Path.Combine(Path.GetTempPath(), "Ilha-estilo-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(temporaria);

        Exception? erro = null;
        // As imagens do WPF são mais seguras numa thread própria "STA"
        var thread = new Thread(() =>
        {
            try { Recolorir(paleta, destino, temporaria); }
            catch (Exception ex) { erro = ex; }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();

        try { Directory.Delete(temporaria, true); } catch { /* sobras temporárias */ }
        if (erro != null) throw new InvalidOperationException("Não consegui gerar o estilo visual: " + erro.Message, erro);

        EscreverTema(paleta, destino);
        return destino;
    }

    /// <summary>Aplica um .msstyles em todo o sistema, sem abrir a tela de Configurações.</summary>
    public static void Aplicar(string msstyles)
    {
        int resultado = SetSystemVisualStyle(msstyles, "NormalColor", "NormalSize", 0);
        if (resultado != 0)
            throw new InvalidOperationException(
                $"O Windows recusou o estilo (código 0x{resultado:X8}). Confira se o liberador de temas (UXTheme hook) está ativo.");
    }

    /// <summary>Volta ao estilo original do Windows.</summary>
    public static void Restaurar() => Aplicar(Original);

    /// <summary>
    /// Versões antigas geravam o tema com outro nome de arquivo ("dracula.msstyles"), e com isso
    /// vários programas desenhavam tudo no visual clássico. Se um desses ainda estiver em uso,
    /// troca pelo arquivo de nome certo (ou, se não existir, volta ao original do Windows).
    /// </summary>
    public static void ConsertarNomeAntigo()
    {
        try
        {
            using var chave = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\ThemeManager");
            string emUso = Environment.ExpandEnvironmentVariables(chave?.GetValue("DllName") as string ?? "");
            if (emUso.Length == 0) return;
            bool nosso = emUso.Contains(@"\Themes\Ilha\", StringComparison.OrdinalIgnoreCase);
            bool nomeCerto = string.Equals(Path.GetFileName(emUso), "aero.msstyles", StringComparison.OrdinalIgnoreCase);
            if (!nosso || nomeCerto) return;

            string certo = Path.Combine(Pasta, Path.GetFileNameWithoutExtension(emUso), "aero.msstyles");
            Aplicar(File.Exists(certo) ? certo : Original);
            Registro.Info("Tema de janelas com nome antigo trocado: " + emUso + " -> " + (File.Exists(certo) ? certo : Original));
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    // ------------------------------------------------------------------
    // Recolorir
    // ------------------------------------------------------------------

    private static void Recolorir(Paleta paleta, string destino, string temporaria)
    {
        var acento = SistemaVisual.ParaCor(paleta.Acento);
        var (matiz, saturacao, _) = ParaHsv(acento.R, acento.G, acento.B);

        using var estilo = new VisualStyle();
        estilo.Load(Original);

        var imagensFeitas = new HashSet<int>();
        int cores = 0, imagens = 0;

        foreach (var classe in estilo.Classes.Values)
        {
            // As bordas e botões da barra de título são da DWM: mexer ali costuma quebrar o visual
            bool dwm = classe.ClassName.StartsWith("DWM", StringComparison.OrdinalIgnoreCase);

            foreach (var parte in classe.Parts.Values)
            foreach (var estado in parte.States.Values)
            foreach (var propriedade in estado.Properties)
            {
                switch ((IDENTIFIER)propriedade.Header.typeID)
                {
                    case IDENTIFIER.COLOR:
                        if (propriedade.GetValue() is CorDesenho cor && NovaCor(cor.R, cor.G, cor.B, matiz, saturacao) is { } nova)
                        {
                            propriedade.SetValue((object)CorDesenho.FromArgb(cor.A, nova.R, nova.G, nova.B));
                            cores++;
                        }
                        break;

                    case IDENTIFIER.FILENAME:
                    case IDENTIFIER.FILENAME_LITE:
                        if (dwm || !imagensFeitas.Add(propriedade.Header.shortFlag)) break;
                        var recurso = estilo.GetResourceFromProperty(propriedade);
                        if (recurso?.Data == null) break;
                        var png = RecolorirImagem(recurso.Data, matiz, saturacao);
                        if (png == null) break;
                        string arquivo = Path.Combine(temporaria, recurso.ResourceId + ".png");
                        File.WriteAllBytes(arquivo, png);
                        estilo.QueueResourceUpdate(recurso.ResourceId, StyleResourceType.Image, arquivo);
                        imagens++;
                        break;
                }
            }
        }

        if (File.Exists(destino)) File.Delete(destino);
        estilo.Save(destino, makeStandalone: true);
        Registro.Info($"Estilo visual \"{paleta.Nome}\" gerado: {cores} cores e {imagens} imagens recoloridas.");
    }

    /// <summary>Troca a matiz de uma cor viva pela da paleta. Cinzas, preto e branco ficam como estão.</summary>
    private static (byte R, byte G, byte B)? NovaCor(byte r, byte g, byte b, double matiz, double saturacao)
    {
        var (h, s, v) = ParaHsv(r, g, b);
        if (s < 0.28 || v < 0.18) return null;
        var nova = DeHsv(matiz, Math.Clamp((s + saturacao) / 2, 0, 1), v);
        if (nova.R == r && nova.G == g && nova.B == b) return null;
        return nova;
    }

    /// <summary>Recolore os pixels vivos de uma imagem PNG (as cinzas ficam iguais). Null se nada mudou.</summary>
    private static byte[]? RecolorirImagem(byte[] dados, double matiz, double saturacao)
    {
        BitmapSource origem;
        try
        {
            using var fluxo = new MemoryStream(dados);
            var decodificador = BitmapDecoder.Create(fluxo, BitmapCreateOptions.PreservePixelFormat, BitmapCacheOption.OnLoad);
            origem = decodificador.Frames[0];
        }
        catch
        {
            return null; // não é PNG (ou é um formato que não entendemos): fica como está
        }

        // Mantém os valores dos pixels exatamente como estão (o Windows guarda alfa pré-multiplicado)
        var bgra = origem.Format == PixelFormats.Bgra32 || origem.Format == PixelFormats.Pbgra32
            ? origem
            : new FormatConvertedBitmap(origem, PixelFormats.Bgra32, null, 0);
        int largura = bgra.PixelWidth, altura = bgra.PixelHeight;
        var pixels = new byte[largura * altura * 4];
        bgra.CopyPixels(pixels, largura * 4, 0);

        bool mudou = false;
        for (int i = 0; i < pixels.Length; i += 4)
        {
            if (pixels[i + 3] == 0) continue;
            if (NovaCor(pixels[i + 2], pixels[i + 1], pixels[i], matiz, saturacao) is not { } nova) continue;
            pixels[i] = nova.B;
            pixels[i + 1] = nova.G;
            pixels[i + 2] = nova.R;
            mudou = true;
        }
        if (!mudou) return null;

        var resultado = BitmapSource.Create(largura, altura, 96, 96, PixelFormats.Bgra32, null, pixels, largura * 4);
        var codificador = new PngBitmapEncoder();
        codificador.Frames.Add(BitmapFrame.Create(resultado));
        using var saida = new MemoryStream();
        codificador.Save(saida);
        return saida.ToArray();
    }

    // ------------------------------------------------------------------
    // Arquivo .theme (para o tema aparecer também em Configurações > Personalização > Temas)
    // ------------------------------------------------------------------

    private static void EscreverTema(Paleta paleta, string msstyles)
    {
        var acento = SistemaVisual.ParaCor(paleta.Acento);
        string cor = $"0XC4{acento.R:X2}{acento.G:X2}{acento.B:X2}";
        string modo = paleta.Claro ? "Light" : "Dark";
        string texto = $"""
            [Theme]
            DisplayName=Ilha - {paleta.Nome}

            [Control Panel\Desktop]
            Wallpaper=
            TileWallpaper=0
            WallpaperStyle=10

            [VisualStyles]
            Path={msstyles}
            ColorStyle=NormalColor
            Size=NormalSize
            AutoColorization=0
            ColorizationColor={cor}
            SystemMode={modo}
            AppMode={modo}

            [MasterThemeSelector]
            MTSM=RJSPBS
            """;
        File.WriteAllText(Path.Combine(Path.GetDirectoryName(msstyles)!, paleta.Id + ".theme"), texto);
    }

    // ------------------------------------------------------------------

    private static bool PodeEscrever(string pasta)
    {
        try
        {
            Directory.CreateDirectory(pasta);
            string teste = Path.Combine(pasta, ".teste");
            File.WriteAllText(teste, "");
            File.Delete(teste);
            return true;
        }
        catch
        {
            return false;
        }
    }

    private static (double H, double S, double V) ParaHsv(byte r, byte g, byte b)
    {
        double rf = r / 255.0, gf = g / 255.0, bf = b / 255.0;
        double max = Math.Max(rf, Math.Max(gf, bf)), min = Math.Min(rf, Math.Min(gf, bf));
        double d = max - min, h = 0;
        if (d > 0)
        {
            if (max == rf) h = 60 * (((gf - bf) / d) % 6);
            else if (max == gf) h = 60 * ((bf - rf) / d + 2);
            else h = 60 * ((rf - gf) / d + 4);
        }
        if (h < 0) h += 360;
        return (h, max == 0 ? 0 : d / max, max);
    }

    private static (byte R, byte G, byte B) DeHsv(double h, double s, double v)
    {
        double c = v * s, x = c * (1 - Math.Abs(h / 60 % 2 - 1)), m = v - c;
        (double r, double g, double b) = h switch
        {
            < 60 => (c, x, 0.0),
            < 120 => (x, c, 0.0),
            < 180 => (0.0, c, x),
            < 240 => (0.0, x, c),
            < 300 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        return ((byte)Math.Round((r + m) * 255), (byte)Math.Round((g + m) * 255), (byte)Math.Round((b + m) * 255));
    }

    [DllImport("uxtheme.dll", EntryPoint = "#65", CharSet = CharSet.Unicode)]
    private static extern int SetSystemVisualStyle(string arquivo, string cor, string tamanho, int reservado);
}
