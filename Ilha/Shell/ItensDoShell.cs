using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Ilha.Shell;

/// <summary>
/// Itens do "Shell" do Windows: o que vem arrastado do menu Iniciar, da área de trabalho
/// ou do Explorador, e ícones de apps da Store (que não são um .exe comum).
/// </summary>
internal static class ItensDoShell
{
    private const string PastaDeApps = "::{4234D49B-0245-4DF3-B780-3893943456E1}\\";
    private const string FormatoListaShell = "Shell IDList Array";

    /// <summary>Verdadeiro se o que está sendo arrastado pode virar um item do dock.</summary>
    public static bool PodeSoltar(IDataObject dados) =>
        dados.GetDataPresent(DataFormats.FileDrop) || dados.GetDataPresent(FormatoListaShell);

    /// <summary>
    /// Lê o que foi arrastado. Arquivos e atalhos vêm como caminho comum; apps do menu Iniciar
    /// vêm como "shell:AppsFolder\..." (abre do mesmo jeito que o Iniciar abre).
    /// </summary>
    public static List<(string Caminho, string Nome)> LerArrastados(IDataObject dados)
    {
        var lista = new List<(string, string)>();

        // 1) Lista de itens do Shell (é o que o menu Iniciar manda)
        try
        {
            if (dados.GetDataPresent(FormatoListaShell) && dados.GetData(FormatoListaShell) is MemoryStream fluxo)
                lista.AddRange(LerListaShell(fluxo.ToArray()));
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }

        // 2) Arquivos comuns (área de trabalho, Explorador)
        if (lista.Count == 0 && dados.GetDataPresent(DataFormats.FileDrop) && dados.GetData(DataFormats.FileDrop) is string[] arquivos)
            lista.AddRange(arquivos.Select(a => (a, Path.GetFileNameWithoutExtension(a))));

        return lista;
    }

    internal static IEnumerable<(string Caminho, string Nome)> LerListaShell(byte[] bytes)
    {
        // Formato CIDA: quantidade, depois as posições de cada PIDL (a 1ª é a pasta-mãe)
        int quantidade = BitConverter.ToInt32(bytes, 0);
        if (quantidade <= 0 || quantidade > 100) yield break;

        IntPtr memoria = Marshal.AllocHGlobal(bytes.Length);
        try
        {
            Marshal.Copy(bytes, 0, memoria, bytes.Length);
            IntPtr pasta = memoria + BitConverter.ToInt32(bytes, 4);

            for (int i = 1; i <= quantidade; i++)
            {
                IntPtr filho = memoria + BitConverter.ToInt32(bytes, 4 + i * 4);
                IntPtr completo = ILCombine(pasta, filho);
                if (completo == IntPtr.Zero) continue;
                try
                {
                    string nome = Nome(completo, SIGDN_NORMALDISPLAY) ?? "";
                    string? arquivo = Nome(completo, SIGDN_FILESYSPATH);
                    if (!string.IsNullOrEmpty(arquivo))
                    {
                        yield return (arquivo, string.IsNullOrEmpty(nome) ? Path.GetFileNameWithoutExtension(arquivo) : nome);
                        continue;
                    }

                    string? analise = Nome(completo, SIGDN_DESKTOPABSOLUTEPARSING);
                    if (string.IsNullOrEmpty(analise)) continue;
                    if (analise.StartsWith(PastaDeApps, StringComparison.OrdinalIgnoreCase))
                        yield return ("shell:AppsFolder\\" + analise[PastaDeApps.Length..], nome);
                    else
                        yield return (analise, nome);
                }
                finally
                {
                    ILFree(completo);
                }
            }
        }
        finally
        {
            Marshal.FreeHGlobal(memoria);
        }
    }

    private static string? Nome(IntPtr pidl, uint tipo)
    {
        if (SHGetNameFromIDList(pidl, tipo, out IntPtr texto) != 0 || texto == IntPtr.Zero) return null;
        try { return Marshal.PtrToStringUni(texto); }
        finally { Marshal.FreeCoTaskMem(texto); }
    }

    // ------------------------------------------------------------------
    // Ícones (funciona com apps da Store, pastas, atalhos e "shell:...")
    // ------------------------------------------------------------------

    public static ImageSource? Icone(string caminho, int tamanho)
    {
        IntPtr bitmap = IntPtr.Zero;
        try
        {
            SHCreateItemFromParsingName(caminho, IntPtr.Zero, typeof(IShellItemImageFactory).GUID, out var fabrica);
            if (fabrica.GetImage(new TAMANHO { cx = tamanho, cy = tamanho }, SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY, out bitmap) != 0
                || bitmap == IntPtr.Zero)
                return null;
            return ParaImagem(bitmap, tamanho);
        }
        catch
        {
            return null;
        }
        finally
        {
            if (bitmap != IntPtr.Zero) DeleteObject(bitmap);
        }
    }

    /// <summary>Copia o HBITMAP mantendo a transparência (o jeito comum do WPF perde o canal alfa).</summary>
    private static BitmapSource? ParaImagem(IntPtr bitmap, int tamanho)
    {
        var info = new BITMAP();
        if (GetObject(bitmap, Marshal.SizeOf<BITMAP>(), ref info) == 0 || info.bmWidth <= 0) return null;
        int largura = info.bmWidth, altura = Math.Abs(info.bmHeight);

        var cabecalho = new BITMAPINFOHEADER
        {
            biSize = Marshal.SizeOf<BITMAPINFOHEADER>(),
            biWidth = largura,
            biHeight = -altura, // de cima para baixo
            biPlanes = 1,
            biBitCount = 32,
        };
        var pixels = new byte[largura * altura * 4];
        IntPtr dc = GetDC(IntPtr.Zero);
        try
        {
            if (GetDIBits(dc, bitmap, 0, (uint)altura, pixels, ref cabecalho, 0) == 0) return null;
        }
        finally
        {
            ReleaseDC(IntPtr.Zero, dc);
        }

        var imagem = BitmapSource.Create(largura, altura, 96, 96, PixelFormats.Pbgra32, null, pixels, largura * 4);
        imagem.Freeze();
        return imagem;
    }

    // ------------------------------------------------------------------

    private const uint SIGDN_NORMALDISPLAY = 0x00000000;
    private const uint SIGDN_DESKTOPABSOLUTEPARSING = 0x80028000;
    private const uint SIGDN_FILESYSPATH = 0x80058000;
    private const int SIIGBF_BIGGERSIZEOK = 0x1, SIIGBF_ICONONLY = 0x4;

    [StructLayout(LayoutKind.Sequential)]
    private struct TAMANHO
    {
        public int cx, cy;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAP
    {
        public int bmType, bmWidth, bmHeight, bmWidthBytes;
        public ushort bmPlanes, bmBitsPixel;
        public IntPtr bmBits;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFOHEADER
    {
        public int biSize, biWidth, biHeight;
        public short biPlanes, biBitCount;
        public int biCompression, biSizeImage, biXPelsPerMeter, biYPelsPerMeter, biClrUsed, biClrImportant;
    }

    [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItemImageFactory
    {
        [PreserveSig]
        int GetImage(TAMANHO tamanho, int opcoes, out IntPtr bitmap);
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
    private static extern void SHCreateItemFromParsingName(string caminho, IntPtr contexto,
        [MarshalAs(UnmanagedType.LPStruct)] Guid interfaceId, out IShellItemImageFactory item);

    [DllImport("shell32.dll")]
    private static extern IntPtr ILCombine(IntPtr pasta, IntPtr item);

    [DllImport("shell32.dll")]
    private static extern void ILFree(IntPtr pidl);

    [DllImport("shell32.dll")]
    private static extern int SHGetNameFromIDList(IntPtr pidl, uint tipo, out IntPtr nome);

    [DllImport("gdi32.dll")]
    private static extern int GetObject(IntPtr objeto, int tamanho, ref BITMAP bitmap);

    [DllImport("gdi32.dll")]
    private static extern int GetDIBits(IntPtr dc, IntPtr bitmap, uint inicio, uint linhas, [Out] byte[] bits,
                                        ref BITMAPINFOHEADER info, uint uso);

    [DllImport("gdi32.dll")]
    private static extern bool DeleteObject(IntPtr objeto);

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hwnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
}
