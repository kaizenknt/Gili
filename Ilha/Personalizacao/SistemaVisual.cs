using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Media;
using Microsoft.Win32;

namespace Ilha.Personalizacao;

/// <summary>
/// Aplica o visual no Windows (e lê o estado atual), mexendo nas mesmas
/// configurações que o app Configurações do Windows usa.
/// </summary>
internal static class SistemaVisual
{
    private const string ChavePersonalize = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    private const string ChaveAccent = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    private const string ChaveDwm = @"Software\Microsoft\Windows\DWM";
    private const string ChaveAvancado = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    private const string ChavePesquisa = @"Software\Microsoft\Windows\CurrentVersion\Search";
    private const string ChaveIcones = @"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    private const string ChaveDesktop = @"Control Panel\Desktop";
    private const string ChaveCursores = @"Control Panel\Cursors";

    private const string IdComputador = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
    private const string IdLixeira = "{645FF040-5081-101B-9F08-00AA002F954E}";
    private const string IdUsuario = "{59031a47-3f72-44a7-89c5-5595fe6b30ee}";
    private const string IdRede = "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";

    // =====================================================================
    // Aplicar tudo
    // =====================================================================

    /// <summary>Aplica todo o visual. Devolve avisos sobre o que não deu para aplicar.</summary>
    public static List<string> AplicarTudo(AparenciaConfig a)
    {
        var avisos = new List<string>();
        bool claro = a.ClaroAgora(DateTime.Now);

        // Cor automática: a cor de destaque vem do papel de parede
        if (a.CorAutomatica)
            Tentar(avisos, "cor automática", () =>
            {
                if (ExtratorDeCor.DoPapel(a, claro) is { } automatica) a.CorDestaque = ParaHex(automatica);
            });

        Tentar(avisos, "modo claro/escuro", () => DefinirModo(claro));
        Tentar(avisos, "cor de destaque", () => DefinirCorDestaque(ParaCor(a.CorDestaque)));
        Tentar(avisos, "transparência", () => Dword(ChavePersonalize, "EnableTransparency", a.Transparencia ? 1 : 0));
        Tentar(avisos, "cor na barra de tarefas", () => Dword(ChavePersonalize, "ColorPrevalence", a.CorNaBarra ? 1 : 0));
        Tentar(avisos, "cor nas barras de título", () => Dword(ChaveDwm, "ColorPrevalence", a.CorNasJanelas ? 1 : 0));
        Tentar(avisos, "papel de parede", () => AplicarPapelDoModo(a, claro));
        avisos.AddRange(DefinirBarraEIniciar(a));
        Tentar(avisos, "tamanho do cursor", () => DefinirTamanhoCursor(a.CursorTamanho));
        Tentar(avisos, "sons do sistema", () => DefinirSons(a.Sons));
        Tentar(avisos, "ponteiro do mouse", () => DefinirCursores(a.Cursores));
        Tentar(avisos, "ícones da área de trabalho", () => DefinirIcones(a));

        Avisar("ImmersiveColorSet");
        Avisar("WindowsThemeElement");
        Avisar(null);
        return avisos;
    }

    /// <summary>Põe em prática o claro, escuro ou automático que está gravado.</summary>
    public static void AplicarModoEscolhido()
    {
        try
        {
            var a = Config.Carregar().Aparencia;
            AplicarModo(a, a.ClaroAgora(DateTime.Now));
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    /// <summary>Usado pelo modo automático: troca só claro/escuro e o papel de parede.</summary>
    public static void AplicarModo(AparenciaConfig a, bool claro)
    {
        DefinirModo(claro);
        try { AplicarPapelDoModo(a, claro); } catch (Exception ex) { Registro.Erro(ex); }

        // Cor automática: o papel mudou junto com o modo, então a cor acompanha
        if (a.CorAutomatica && ExtratorDeCor.DoPapel(a, claro) is { } automatica)
        {
            try
            {
                DefinirCorDestaque(automatica);
                Avisar("ImmersiveColorSet");
            }
            catch (Exception ex) { Registro.Erro(ex); }
        }
    }

    private static void AplicarPapelDoModo(AparenciaConfig a, bool claro)
    {
        string papel = claro ? a.PapelClaro : a.PapelEscuro;
        if (string.IsNullOrWhiteSpace(papel) || !File.Exists(papel))
            papel = claro ? a.PapelEscuro : a.PapelClaro; // sem imagem para esse modo: usa a outra
        if (!string.IsNullOrWhiteSpace(papel) && File.Exists(papel))
            DefinirPapelDeParede(papel);
    }

    private static void Tentar(List<string> avisos, string oque, Action acao)
    {
        try { acao(); }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            avisos.Add($"Não deu para aplicar: {oque}.");
        }
    }

    // =====================================================================
    // Cores
    // =====================================================================

    public static bool ModoClaroAtivo => (LerDword(ChavePersonalize, "SystemUsesLightTheme") ?? 1) == 1;

    public static void DefinirModo(bool claro)
    {
        Dword(ChavePersonalize, "AppsUseLightTheme", claro ? 1 : 0);
        Dword(ChavePersonalize, "SystemUsesLightTheme", claro ? 1 : 0);
        Avisar("ImmersiveColorSet");
    }

    /// <summary>Cor de destaque atual do Windows, se houver.</summary>
    public static Color? LerCorDestaque()
    {
        int? abgr = LerDword(ChaveDwm, "AccentColor");
        if (abgr == null) return null;
        uint v = unchecked((uint)abgr.Value);
        return Color.FromRgb((byte)(v & 0xFF), (byte)((v >> 8) & 0xFF), (byte)((v >> 16) & 0xFF));
    }

    public static void DefinirCorDestaque(Color cor)
    {
        // O Windows guarda 8 tons da cor (do mais claro ao mais escuro).
        double[] tons = { 0.6, 0.4, 0.2, 0, -0.2, -0.4, -0.6 };
        var paleta = new byte[32];
        for (int i = 0; i < 8; i++)
        {
            Color c = i < 7 ? Tom(cor, tons[i]) : Color.FromRgb(0x88, 0x88, 0x88);
            paleta[i * 4] = c.R;
            paleta[i * 4 + 1] = c.G;
            paleta[i * 4 + 2] = c.B;
            paleta[i * 4 + 3] = 0;
        }

        using (var k = Registry.CurrentUser.CreateSubKey(ChaveAccent, true))
        {
            k.SetValue("AccentPalette", paleta, RegistryValueKind.Binary);
            k.SetValue("AccentColorMenu", unchecked((int)Abgr(cor)), RegistryValueKind.DWord);
            k.SetValue("StartColorMenu", unchecked((int)Abgr(Tom(cor, -0.4))), RegistryValueKind.DWord);
        }
        using (var k = Registry.CurrentUser.CreateSubKey(ChaveDwm, true))
        {
            k.SetValue("AccentColor", unchecked((int)Abgr(cor)), RegistryValueKind.DWord);
            k.SetValue("ColorizationColor", unchecked((int)Argb(cor, 0xC4)), RegistryValueKind.DWord);
            k.SetValue("ColorizationAfterglow", unchecked((int)Argb(cor, 0xC4)), RegistryValueKind.DWord);
        }
        Dword(ChaveDesktop, "AutoColorization", 0); // não escolher a cor pelo papel de parede
        Avisar("ImmersiveColorSet");
    }

    public static Color ParaCor(string hex)
    {
        try { return (Color)ColorConverter.ConvertFromString(hex); }
        catch { return Color.FromRgb(0x0A, 0x84, 0xFF); }
    }

    public static string ParaHex(Color c) => $"#{c.R:X2}{c.G:X2}{c.B:X2}";

    /// <summary>Clareia (positivo) ou escurece (negativo) uma cor.</summary>
    public static Color Tom(Color c, double quanto)
    {
        byte Misturar(byte v) => quanto >= 0
            ? (byte)Math.Round(v + (255 - v) * quanto)
            : (byte)Math.Round(v * (1 + quanto));
        return Color.FromRgb(Misturar(c.R), Misturar(c.G), Misturar(c.B));
    }

    private static uint Abgr(Color c) => 0xFF000000u | ((uint)c.B << 16) | ((uint)c.G << 8) | c.R;
    private static uint Argb(Color c, byte alfa) => ((uint)alfa << 24) | ((uint)c.R << 16) | ((uint)c.G << 8) | c.B;

    // =====================================================================
    // Papel de parede
    // =====================================================================

    public static string PapelAtual()
    {
        using var k = Registry.CurrentUser.OpenSubKey(ChaveDesktop);
        return k?.GetValue("Wallpaper") as string ?? "";
    }

    public static void DefinirPapelDeParede(string caminho)
    {
        using (var k = Registry.CurrentUser.CreateSubKey(ChaveDesktop, true))
        {
            k.SetValue("WallpaperStyle", "10"); // preencher a tela
            k.SetValue("TileWallpaper", "0");
        }
        if (!SystemParametersInfo(SPI_SETDESKWALLPAPER, 0, caminho, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE))
            throw new InvalidOperationException("O Windows recusou o papel de parede.");
    }

    /// <summary>Troca só a imagem, sem mexer no encaixe. "" tira a imagem e deixa a cor de fundo.</summary>
    public static void TrocarPapel(string caminho)
    {
        if (!SystemParametersInfo(SPI_SETDESKWALLPAPER, 0, caminho, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE))
            throw new InvalidOperationException("O Windows recusou o papel de parede.");
    }

    /// <summary>Faz o Windows reler cores, ponteiros, barra e ícones que foram trocados direto no registro.</summary>
    public static void AvisarQueMudou()
    {
        SystemParametersInfo(SPI_SETCURSORS, 0, null, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        Avisar("ImmersiveColorSet");
        Avisar("WindowsThemeElement");
        Avisar("TraySettings");
        Avisar(null);
        SHChangeNotify(SHCNE_ASSOCCHANGED, 0, IntPtr.Zero, IntPtr.Zero);
    }

    // =====================================================================
    // Barra de tarefas e Iniciar
    // =====================================================================

    public static List<string> DefinirBarraEIniciar(AparenciaConfig a)
    {
        var avisos = new List<string>();
        Tentar(avisos, "alinhamento da barra", () => Dword(ChaveAvancado, "TaskbarAl", a.BarraAlinhamento == "Esquerda" ? 0 : 1));
        Tentar(avisos, "botão de pesquisa", () => Dword(ChavePesquisa, "SearchboxTaskbarMode",
            a.Pesquisa switch { "Oculta" => 0, "Caixa" => 2, _ => 1 }));
        Tentar(avisos, "visão de tarefas", () => Dword(ChaveAvancado, "ShowTaskViewButton", a.VisaoDeTarefas ? 1 : 0));
        try
        {
            // Widgets removidos do sistema (pela ISO personalizada): não há o que mudar
            if (!WidgetsRemovidos) Dword(ChaveAvancado, "TaskbarDa", a.Widgets ? 1 : 0);
        }
        catch (UnauthorizedAccessException)
        {
            avisos.Add("O Windows bloqueia a mudança do botão de Widgets por fora; mude em Configurações > Personalização > Barra de tarefas.");
        }
        catch (Exception ex) { Registro.Erro(ex); }
        Tentar(avisos, "layout do Iniciar", () => Dword(ChaveAvancado, "Start_Layout",
            a.IniciarLayout switch { "MaisFixados" => 1, "MaisRecomendacoes" => 2, _ => 0 }));
        Tentar(avisos, "itens recentes do Iniciar", () => Dword(ChaveAvancado, "Start_TrackDocs", a.IniciarRecentes ? 1 : 0));
        Tentar(avisos, "ocultar a barra", () => DefinirOcultarBarra(a.OcultarBarra));

        Avisar("TraySettings");
        return avisos;
    }

    public static bool BarraOculta()
    {
        var dados = new APPBARDATA { cbSize = Marshal.SizeOf<APPBARDATA>() };
        ulong estado = (ulong)SHAppBarMessage(ABM_GETSTATE, ref dados);
        return (estado & ABS_AUTOHIDE) != 0;
    }

    public static void DefinirOcultarBarra(bool ocultar)
    {
        var dados = new APPBARDATA
        {
            cbSize = Marshal.SizeOf<APPBARDATA>(),
            hWnd = FindWindow("Shell_TrayWnd", null),
            lParam = (IntPtr)(ocultar ? ABS_AUTOHIDE : ABS_ALWAYSONTOP)
        };
        SHAppBarMessage(ABM_SETSTATE, ref dados);
    }

    /// <summary>Algumas mudanças da barra só aparecem depois de reiniciar o Explorer.</summary>
    public static void ReiniciarExplorer()
    {
        foreach (var p in Process.GetProcessesByName("explorer"))
        {
            try { p.Kill(); } catch { }
        }
        Thread.Sleep(1500);
        if (Process.GetProcessesByName("explorer").Length == 0)
            Process.Start(new ProcessStartInfo("explorer.exe") { UseShellExecute = true });
    }

    // =====================================================================
    // Cursor, sons e área de trabalho
    // =====================================================================

    public static void DefinirTamanhoCursor(int tamanho)
    {
        Dword(ChaveCursores, "CursorBaseSize", Math.Clamp(tamanho, 32, 256));
        SystemParametersInfo(SPI_SETCURSORS, 0, null, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }

    /// <summary>Padrao, Silencioso, ou um conjunto gerado pela Ilha (Chip, Suave).</summary>
    public static void DefinirSons(string esquema)
    {
        DefinirSons(esquema == "Silencioso");
        if (esquema is not ("Chip" or "Suave")) return;

        // Troca só os sons principais pelos gerados; o resto fica no padrão do Windows
        foreach (var evento in GeradorDeSons.Eventos)
        {
            using var atual = Registry.CurrentUser.CreateSubKey($@"AppEvents\Schemes\Apps\.Default\{evento}\.Current", true);
            atual.SetValue("", GeradorDeSons.Obter(esquema, evento), RegistryValueKind.String);
        }
    }

    /// <summary>Ponteiros do mouse: "Padrao" (branco, do Windows 11) ou "Preto" (o conjunto preto que já vem no Windows).</summary>
    public static void DefinirCursores(string esquema)
    {
        string pasta = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Cursors");
        (string Nome, string Padrao, string Preto)[] ponteiros =
        {
            ("Arrow", "aero_arrow.cur", "arrow_r.cur"), ("Help", "aero_helpsel.cur", "help_r.cur"),
            ("AppStarting", "aero_working.ani", "wait_r.cur"), ("Wait", "aero_busy.ani", "busy_r.cur"),
            ("NWPen", "aero_pen.cur", "pen_r.cur"), ("No", "aero_unavail.cur", "no_r.cur"),
            ("SizeNS", "aero_ns.cur", "size4_r.cur"), ("SizeWE", "aero_ew.cur", "size3_r.cur"),
            ("SizeNWSE", "aero_nwse.cur", "size2_r.cur"), ("SizeNESW", "aero_nesw.cur", "size1_r.cur"),
            ("SizeAll", "aero_move.cur", "move_r.cur"), ("UpArrow", "aero_up.cur", "up_r.cur"),
            ("Crosshair", "", "cross_r.cur"), ("IBeam", "", "beam_r.cur"),
        };
        using var chave = Registry.CurrentUser.CreateSubKey(ChaveCursores, true);
        foreach (var (nome, padrao, preto) in ponteiros)
        {
            string arquivo = esquema == "Preto" ? preto : padrao;
            string caminho = arquivo.Length == 0 ? "" : Path.Combine(pasta, arquivo);
            if (caminho.Length > 0 && !File.Exists(caminho)) continue; // este Windows não tem o arquivo: não mexe
            chave.SetValue(nome, caminho, RegistryValueKind.ExpandString);
        }
        chave.SetValue("", esquema == "Preto" ? "Windows Black" : "Windows Default");
        SystemParametersInfo(SPI_SETCURSORS, 0, null, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }

    /// <summary>Troca a imagem da tela de bloqueio (a mesma função que o Windows oferece aos apps).</summary>
    public static async Task DefinirTelaDeBloqueioAsync(string imagem)
    {
        if (!File.Exists(imagem)) return;
        var arquivo = await global::Windows.Storage.StorageFile.GetFileFromPathAsync(imagem);
        await global::Windows.System.UserProfile.LockScreen.SetImageFileAsync(arquivo);
    }

    public static void DefinirSons(bool silencioso)
    {
        using (var apps = Registry.CurrentUser.OpenSubKey(@"AppEvents\Schemes\Apps", true))
        {
            if (apps != null)
            {
                foreach (var app in apps.GetSubKeyNames())
                {
                    using var chaveApp = apps.OpenSubKey(app, true);
                    if (chaveApp == null) continue;
                    foreach (var evento in chaveApp.GetSubKeyNames())
                    {
                        using var chaveEvento = chaveApp.OpenSubKey(evento, true);
                        if (chaveEvento == null) continue;

                        string som = "";
                        if (!silencioso)
                        {
                            using var padrao = chaveEvento.OpenSubKey(".Default");
                            som = padrao?.GetValue("", "", RegistryValueOptions.DoNotExpandEnvironmentNames) as string ?? "";
                        }
                        using var atual = chaveEvento.CreateSubKey(".Current", true);
                        atual.SetValue("", som, RegistryValueKind.ExpandString);
                    }
                }
            }
        }
        using var esquema = Registry.CurrentUser.CreateSubKey(@"AppEvents\Schemes", true);
        esquema.SetValue("", silencioso ? ".None" : ".Default");
    }

    public static void DefinirIcones(AparenciaConfig a)
    {
        Dword(ChaveIcones, IdComputador, a.IconeComputador ? 0 : 1);
        Dword(ChaveIcones, IdLixeira, a.IconeLixeira ? 0 : 1);
        Dword(ChaveIcones, IdUsuario, a.IconeUsuario ? 0 : 1);
        Dword(ChaveIcones, IdRede, a.IconeRede ? 0 : 1);
        Dword(ChaveAvancado, "HideFileExt", a.MostrarExtensoes ? 0 : 1);
        SHChangeNotify(SHCNE_ASSOCCHANGED, 0, IntPtr.Zero, IntPtr.Zero); // atualiza a área de trabalho
    }

    // =====================================================================
    // Ler o estado atual (primeira vez que a Central abre)
    // =====================================================================

    public static void LerEstadoAtual(AparenciaConfig a)
    {
        try
        {
            a.Modo = ModoClaroAtivo ? "Claro" : "Escuro";
            if (LerCorDestaque() is { } cor) a.CorDestaque = ParaHex(cor);
            a.Transparencia = (LerDword(ChavePersonalize, "EnableTransparency") ?? 1) == 1;
            a.CorNaBarra = (LerDword(ChavePersonalize, "ColorPrevalence") ?? 0) == 1;
            a.CorNasJanelas = (LerDword(ChaveDwm, "ColorPrevalence") ?? 0) == 1;

            string papel = PapelAtual();
            if (File.Exists(papel))
            {
                a.PapelClaro = papel;
                a.PapelEscuro = papel;
            }

            a.BarraAlinhamento = (LerDword(ChaveAvancado, "TaskbarAl") ?? 1) == 0 ? "Esquerda" : "Centro";
            a.Pesquisa = (LerDword(ChavePesquisa, "SearchboxTaskbarMode") ?? 1) switch { 0 => "Oculta", 2 or 3 => "Caixa", _ => "Icone" };
            a.VisaoDeTarefas = (LerDword(ChaveAvancado, "ShowTaskViewButton") ?? 1) == 1;
            a.Widgets = (LerDword(ChaveAvancado, "TaskbarDa") ?? 1) == 1;
            a.OcultarBarra = BarraOculta();
            a.IniciarLayout = (LerDword(ChaveAvancado, "Start_Layout") ?? 0) switch { 1 => "MaisFixados", 2 => "MaisRecomendacoes", _ => "Padrao" };
            a.IniciarRecentes = (LerDword(ChaveAvancado, "Start_TrackDocs") ?? 1) == 1;

            a.CursorTamanho = LerDword(ChaveCursores, "CursorBaseSize") ?? 32;
            using (var esquema = Registry.CurrentUser.OpenSubKey(@"AppEvents\Schemes"))
                a.Sons = (esquema?.GetValue("") as string) == ".None" ? "Silencioso" : "Padrao";

            a.IconeComputador = (LerDword(ChaveIcones, IdComputador) ?? 1) == 0;
            a.IconeLixeira = (LerDword(ChaveIcones, IdLixeira) ?? 0) == 0;
            a.IconeUsuario = (LerDword(ChaveIcones, IdUsuario) ?? 1) == 0;
            a.IconeRede = (LerDword(ChaveIcones, IdRede) ?? 1) == 0;
            a.MostrarExtensoes = (LerDword(ChaveAvancado, "HideFileExt") ?? 1) == 0;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        a.Inicializada = true;
    }

    // =====================================================================
    // Registro e Win32
    // =====================================================================

    private static void Dword(string caminho, string nome, int valor)
    {
        using var k = Registry.CurrentUser.CreateSubKey(caminho, true);
        k.SetValue(nome, valor, RegistryValueKind.DWord);
    }

    /// <summary>Verdadeiro quando os Widgets foram desligados para o PC todo (política da ISO personalizada).</summary>
    public static bool WidgetsRemovidos
    {
        get
        {
            try
            {
                using var k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Policies\Microsoft\Dsh");
                return k?.GetValue("AllowNewsAndInterests") is int v && v == 0;
            }
            catch
            {
                return false;
            }
        }
    }

    private static int? LerDword(string caminho, string nome)
    {
        try
        {
            using var k = Registry.CurrentUser.OpenSubKey(caminho);
            return k?.GetValue(nome) is int v ? v : null;
        }
        catch
        {
            return null;
        }
    }

    /// <summary>Avisa todos os programas que uma configuração mudou.</summary>
    private static void Avisar(string? area)
    {
        SendMessageTimeout((IntPtr)0xFFFF, WM_SETTINGCHANGE, UIntPtr.Zero, area,
                           SMTO_ABORTIFHUNG, 500, out _);
    }

    private const uint WM_SETTINGCHANGE = 0x001A;
    private const uint SMTO_ABORTIFHUNG = 0x0002;
    private const uint SPI_SETDESKWALLPAPER = 0x0014;
    private const uint SPI_SETCURSORS = 0x0057;
    private const uint SPIF_UPDATEINIFILE = 0x01;
    private const uint SPIF_SENDCHANGE = 0x02;
    private const uint ABM_GETSTATE = 0x04;
    private const uint ABM_SETSTATE = 0x0A;
    private const int ABS_AUTOHIDE = 0x01;
    private const int ABS_ALWAYSONTOP = 0x02;
    private const int SHCNE_ASSOCCHANGED = 0x08000000;

    [StructLayout(LayoutKind.Sequential)]
    private struct APPBARDATA
    {
        public int cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public NativeMethods.RECT rc;
        public IntPtr lParam;
    }

    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW", CharSet = CharSet.Unicode)]
    private static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, UIntPtr wParam, string? lParam,
                                                    uint flags, uint timeout, out UIntPtr result);

    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool SystemParametersInfo(uint action, uint param, string? pvParam, uint winIni);

    [DllImport("shell32.dll")]
    private static extern UIntPtr SHAppBarMessage(uint dwMessage, ref APPBARDATA pData);

    [DllImport("user32.dll", EntryPoint = "FindWindowW", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string? className, string? windowName);

    [DllImport("shell32.dll")]
    private static extern void SHChangeNotify(int eventId, uint flags, IntPtr item1, IntPtr item2);
}
