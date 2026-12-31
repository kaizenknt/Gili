using System.Runtime.InteropServices;
using System.Text;
using ComTypes = System.Runtime.InteropServices.ComTypes;

namespace Ilha.Shell;

/// <summary>
/// Recebe itens arrastados direto do Windows (OLE), sem depender do WPF.
/// Aceita arquivos e atalhos (CF_HDROP) e apps do menu Iniciar (Shell IDList Array).
/// </summary>
[ComVisible(true)]
public sealed class AlvoDeSoltar : IAlvoOle
{
    private readonly Func<bool> _entrou;
    private readonly Action _saiu;
    private readonly Action<List<(string Caminho, string Nome)>, int, int> _soltou;
    private bool _aceita;

    /// <param name="entrou">Chamado quando algo que serve entra no dock (para destacar).</param>
    /// <param name="saiu">Chamado quando sai sem soltar.</param>
    /// <param name="soltou">Itens soltos e a posição do mouse na tela (pixels).</param>
    public AlvoDeSoltar(Func<bool> entrou, Action saiu, Action<List<(string Caminho, string Nome)>, int, int> soltou)
    {
        _entrou = entrou;
        _saiu = saiu;
        _soltou = soltou;
    }

    /// <summary>Registra a janela para receber itens. Devolve o código do Windows (0 = deu certo).</summary>
    public int Registrar(IntPtr hwnd)
    {
        OleInitialize(IntPtr.Zero); // garante o OLE nesta thread (não faz mal se já estiver)
        RevokeDragDrop(hwnd);       // tira o registro do WPF, se houver
        return RegisterDragDrop(hwnd, this);
    }

    public static void Remover(IntPtr hwnd) => RevokeDragDrop(hwnd);

    // ------------------------------------------------------------------

    int IAlvoOle.DragEnter(ComTypes.IDataObject dados, int teclas, PontoOle ponto, ref int efeito)
    {
        _aceita = TemFormato(dados, CF_HDROP) || TemFormato(dados, FormatoListaShell);
        if (_aceita) _entrou();
        efeito = Efeito(efeito);
        return 0;
    }

    int IAlvoOle.DragOver(int teclas, PontoOle ponto, ref int efeito)
    {
        efeito = Efeito(efeito);
        return 0;
    }

    int IAlvoOle.DragLeave()
    {
        _saiu();
        return 0;
    }

    int IAlvoOle.Drop(ComTypes.IDataObject dados, int teclas, PontoOle ponto, ref int efeito)
    {
        _saiu();
        efeito = Efeito(efeito);
        try
        {
            var itens = new List<(string, string)>();
            if (Ler(dados, FormatoListaShell) is { } lista)
                itens.AddRange(ItensDoShell.LerListaShell(lista));
            if (itens.Count == 0 && Ler(dados, CF_HDROP) is { } arquivos)
                itens.AddRange(LerArquivos(arquivos));
            _soltou(itens, ponto.X, ponto.Y);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        return 0;
    }

    private int Efeito(int permitidos)
    {
        if (!_aceita) return DROPEFFECT_NONE;
        if ((permitidos & DROPEFFECT_LINK) != 0) return DROPEFFECT_LINK;
        if ((permitidos & DROPEFFECT_COPY) != 0) return DROPEFFECT_COPY;
        return permitidos;
    }

    // ------------------------------------------------------------------
    // Leitura dos dados arrastados
    // ------------------------------------------------------------------

    private static short FormatoListaShell => (short)RegisterClipboardFormat("Shell IDList Array");

    private static ComTypes.FORMATETC Formato(short formato) => new()
    {
        cfFormat = formato,
        dwAspect = ComTypes.DVASPECT.DVASPECT_CONTENT,
        lindex = -1,
        tymed = ComTypes.TYMED.TYMED_HGLOBAL,
    };

    private static bool TemFormato(ComTypes.IDataObject dados, short formato)
    {
        try
        {
            var f = Formato(formato);
            return dados.QueryGetData(ref f) == 0;
        }
        catch
        {
            return false;
        }
    }

    /// <summary>Copia os bytes de um formato (HGLOBAL), ou null se não tiver.</summary>
    private static byte[]? Ler(ComTypes.IDataObject dados, short formato)
    {
        if (!TemFormato(dados, formato)) return null;
        var f = Formato(formato);
        dados.GetData(ref f, out var meio);
        try
        {
            IntPtr memoria = meio.unionmember;
            if (memoria == IntPtr.Zero) return null;
            int tamanho = (int)GlobalSize(memoria);
            IntPtr ponteiro = GlobalLock(memoria);
            if (ponteiro == IntPtr.Zero) return null;
            try
            {
                var bytes = new byte[tamanho];
                Marshal.Copy(ponteiro, bytes, 0, tamanho);
                return bytes;
            }
            finally
            {
                GlobalUnlock(memoria);
            }
        }
        finally
        {
            ReleaseStgMedium(ref meio);
        }
    }

    /// <summary>Lê uma lista CF_HDROP (DROPFILES + nomes separados por \0).</summary>
    private static IEnumerable<(string, string)> LerArquivos(byte[] bytes)
    {
        int inicio = BitConverter.ToInt32(bytes, 0);  // pFiles
        bool unicode = BitConverter.ToInt32(bytes, 16) != 0;
        var lista = new List<(string, string)>();
        if (unicode)
        {
            string tudo = Encoding.Unicode.GetString(bytes, inicio, bytes.Length - inicio);
            foreach (var caminho in tudo.Split('\0', StringSplitOptions.RemoveEmptyEntries))
                lista.Add((caminho, Path.GetFileNameWithoutExtension(caminho)));
        }
        else
        {
            string tudo = Encoding.Default.GetString(bytes, inicio, bytes.Length - inicio);
            foreach (var caminho in tudo.Split('\0', StringSplitOptions.RemoveEmptyEntries))
                lista.Add((caminho, Path.GetFileNameWithoutExtension(caminho)));
        }
        return lista;
    }

    // ------------------------------------------------------------------

    private const short CF_HDROP = 15;
    private const int DROPEFFECT_NONE = 0, DROPEFFECT_COPY = 1, DROPEFFECT_LINK = 4;

    [DllImport("ole32.dll")]
    private static extern int OleInitialize(IntPtr reservado);

    [DllImport("ole32.dll")]
    private static extern int RegisterDragDrop(IntPtr hwnd, [MarshalAs(UnmanagedType.Interface)] IAlvoOle alvo);

    [DllImport("ole32.dll")]
    private static extern int RevokeDragDrop(IntPtr hwnd);

    [DllImport("ole32.dll")]
    private static extern void ReleaseStgMedium(ref ComTypes.STGMEDIUM meio);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern uint RegisterClipboardFormat(string nome);

    [DllImport("kernel32.dll")]
    private static extern IntPtr GlobalLock(IntPtr memoria);

    [DllImport("kernel32.dll")]
    private static extern bool GlobalUnlock(IntPtr memoria);

    [DllImport("kernel32.dll")]
    private static extern UIntPtr GlobalSize(IntPtr memoria);
}

/// <summary>Ponto da tela usado pelo OLE.</summary>
[StructLayout(LayoutKind.Sequential)]
public struct PontoOle
{
    public int X, Y;
}

/// <summary>Interface IDropTarget do Windows.</summary>
[ComImport, Guid("00000122-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IAlvoOle
{
    [PreserveSig]
    int DragEnter([In, MarshalAs(UnmanagedType.Interface)] ComTypes.IDataObject dados, [In] int teclas, [In] PontoOle ponto, [In, Out] ref int efeito);

    [PreserveSig]
    int DragOver([In] int teclas, [In] PontoOle ponto, [In, Out] ref int efeito);

    [PreserveSig]
    int DragLeave();

    [PreserveSig]
    int Drop([In, MarshalAs(UnmanagedType.Interface)] ComTypes.IDataObject dados, [In] int teclas, [In] PontoOle ponto, [In, Out] ref int efeito);
}

