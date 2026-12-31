using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.Win32;

namespace Ilha.Personalizacao;

/// <summary>
/// Guarda como o Windows estava antes de a pessoa sair do estilo Padrão, para o Padrão devolver tudo igual.
///
/// Guarda os valores do próprio registro do Windows (e não só as opções da Central), porque a pessoa
/// pode ter mudado alguma coisa pelas Configurações do Windows sem a Central saber.
/// O arquivo existe só enquanto há algo a devolver: nasce ao sair do Padrão e some ao voltar.
/// </summary>
internal static class EstadoAnterior
{
    private static string Arquivo => Path.Combine(Config.Pasta, "antes-do-estilo.json");
    private static string PastaDeImagens => Path.Combine(Config.Pasta, "AntesDoEstilo");

    private const string Personalize = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    private const string Accent = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    private const string Dwm = @"Software\Microsoft\Windows\DWM";
    private const string Desktop = @"Control Panel\Desktop";
    private const string Avancado = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    private const string Pesquisa = @"Software\Microsoft\Windows\CurrentVersion\Search";
    private const string Icones = @"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    private const string Cursores = @"Control Panel\Cursors";
    private const string Sons = @"AppEvents\Schemes";
    private const string Destaques = @"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    private const string GerenteDeTemas = @"Software\Microsoft\Windows\CurrentVersion\ThemeManager";
    private const string Historico = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers";

    private static readonly (string Chave, string[] Nomes)[] Valores =
    {
        (Personalize, new[] { "AppsUseLightTheme", "SystemUsesLightTheme", "EnableTransparency", "ColorPrevalence" }),
        (Accent, new[] { "AccentPalette", "AccentColorMenu", "StartColorMenu" }),
        (Dwm, new[] { "AccentColor", "ColorizationColor", "ColorizationAfterglow", "ColorPrevalence" }),
        (Desktop, new[] { "AutoColorization", "WallpaperStyle", "TileWallpaper" }),
        (Avancado, new[] { "TaskbarAl", "ShowTaskViewButton", "TaskbarDa", "Start_Layout", "Start_TrackDocs", "HideFileExt" }),
        (Pesquisa, new[] { "SearchboxTaskbarMode" }),
        (Icones, new[] { "{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "{645FF040-5081-101B-9F08-00AA002F954E}",
                         "{59031a47-3f72-44a7-89c5-5595fe6b30ee}", "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}" }),
        (Cursores, new[] { "", "Scheme Source", "CursorBaseSize", "Arrow", "Help", "AppStarting", "Wait", "NWPen", "No", "SizeNS", "SizeWE",
                           "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Crosshair", "IBeam" }),
    };

    /// <summary>Um valor do registro. Sem tipo = o valor não existia.</summary>
    private sealed class Valor
    {
        public string Chave { get; set; } = "";
        public string Nome { get; set; } = "";
        public string Tipo { get; set; } = "";
        public string Texto { get; set; } = "";
        public int Numero { get; set; }
        public byte[] Bytes { get; set; } = Array.Empty<byte>();

        public bool Igual(Valor o) => Tipo == o.Tipo && Texto == o.Texto && Numero == o.Numero && Bytes.AsSpan().SequenceEqual(o.Bytes);
    }

    private sealed class PapelDeMonitor
    {
        public string Monitor { get; set; } = "";
        public Imagem Papel { get; set; } = new();
    }

    /// <summary>Onde a imagem estava e uma cópia dela, para o caso de o original sumir.</summary>
    private sealed class Imagem
    {
        public string Original { get; set; } = "";
        public string Copia { get; set; } = "";

        /// <summary>Vazio quando a área de trabalho era só uma cor.</summary>
        public string Caminho => Original.Length == 0 || File.Exists(Original) ? Original : File.Exists(Copia) ? Copia : "";
        public bool Perdida => Original.Length > 0 && Caminho.Length == 0;
    }

    private sealed class Foto
    {
        public DateTime Quando { get; set; }
        public List<Valor> Registro { get; set; } = new();
        public bool BarraOculta { get; set; }
        public Imagem Papel { get; set; } = new();
        public List<PapelDeMonitor> PorMonitor { get; set; } = new();
        public string Bloqueio { get; set; } = "";
        public List<Valor> BloqueioDestaques { get; set; } = new();
        public string Janelas { get; set; } = "";
        public string Energia { get; set; } = "";

        // As opções da Central que os estilos trocam
        public AparenciaConfig Aparencia { get; set; } = new();
        public string PaletaAtiva { get; set; } = "";
        public string CenaAtiva { get; set; } = "";
        public string Fundo { get; set; } = "Preto";
        public string EstiloIlha { get; set; } = "Sistema";
        public bool UsarCorDoWindows { get; set; } = true;
    }

    public static bool Existe => File.Exists(Arquivo);

    /// <summary>O Padrão está ativo, mas ainda com pedaços de outro estilo (versões antigas não devolviam tudo).</summary>
    public static bool TemRestos(Config cfg) =>
        cfg.EstiloAtivo == "Padrao" && (Existe || cfg.Aparencia.Tema.StartsWith("Estilo: ", StringComparison.Ordinal));

    public static void Esquecer()
    {
        try
        {
            if (File.Exists(Arquivo)) File.Delete(Arquivo);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    // ------------------------------------------------------------------
    // Guardar
    // ------------------------------------------------------------------

    /// <summary>Chamar antes de sair do Padrão. Não faz nada se já houver um estado guardado.</summary>
    public static async Task GuardarAsync(Config cfg)
    {
        // Já existe: uma troca anterior parou no meio, e o guardado é que é o original
        if (Existe || cfg.EstiloAtivo != "Padrao") return;
        if (TemRestos(cfg)) await LimparRestosAsync(cfg, new List<string>()); // para não guardar pedaço de estilo como original

        Directory.CreateDirectory(PastaDeImagens);
        var foto = await Task.Run(() => Fotografar(cfg));
        foto.Energia = await PlanoDeEnergiaAsync();
        if (cfg.Aparencia.BloqueioSegueEstilo)
        {
            foto.Bloqueio = await CopiarBloqueioAsync();
            foto.BloqueioDestaques = new[] { "RotatingLockScreenEnabled", "RotatingLockScreenOverlayEnabled" }.Select(n => Ler(Destaques, n)).ToList();
        }

        // Grava ao lado e troca, para nunca ficar um arquivo pela metade
        string temporario = Arquivo + ".novo";
        File.WriteAllText(temporario, JsonSerializer.Serialize(foto, new JsonSerializerOptions { WriteIndented = true }));
        File.Move(temporario, Arquivo, true);
        global::Ilha.Registro.Info($"Estado do Windows guardado antes do estilo ({foto.Registro.Count} valores).");
    }

    private static Foto Fotografar(Config cfg)
    {
        var foto = new Foto
        {
            Quando = DateTime.Now,
            BarraOculta = SistemaVisual.BarraOculta(),
            Janelas = TemaDeJanelas(),
            Aparencia = JsonSerializer.Deserialize<AparenciaConfig>(JsonSerializer.Serialize(cfg.Aparencia))!,
            PaletaAtiva = cfg.PaletaAtiva,
            CenaAtiva = cfg.CenaAtiva,
            Fundo = cfg.Fundo,
            EstiloIlha = cfg.EstiloIlha,
            UsarCorDoWindows = cfg.UsarCorDoWindows,
        };
        foreach (var (chave, nomes) in Valores)
            foreach (var nome in nomes)
                foto.Registro.Add(Ler(chave, nome));
        foto.Registro.AddRange(LerSons());

        // O que a Central mostra tem de bater com o que o Windows está usando de verdade
        if (foto.Aparencia.Modo != "Automatico") foto.Aparencia.Modo = SistemaVisual.ModoClaroAtivo ? "Claro" : "Escuro";
        if (!foto.Aparencia.CorAutomatica && SistemaVisual.LerCorDestaque() is { } cor) foto.Aparencia.CorDestaque = SistemaVisual.ParaHex(cor);
        foto.Aparencia.OcultarBarra = foto.BarraOculta;

        foto.Papel = Guardada(SistemaVisual.PapelAtual(), "papel");
        try
        {
            var mesa = (IDesktopWallpaper)new DesktopWallpaper();
            mesa.GetMonitorDevicePathCount(out uint monitores);
            for (uint i = 0; i < monitores; i++)
            {
                try
                {
                    mesa.GetMonitorDevicePathAt(i, out string monitor);
                    mesa.GetWallpaper(monitor, out string papel);
                    foto.PorMonitor.Add(new PapelDeMonitor { Monitor = monitor, Papel = Guardada(papel, "papel-monitor" + i) });
                }
                catch (COMException) { /* monitor que não está mais ligado */ }
            }
        }
        catch (Exception ex) { global::Ilha.Registro.Erro(ex); }
        return foto;
    }

    private static Imagem Guardada(string? caminho, string nome)
    {
        var imagem = new Imagem { Original = caminho ?? "" };
        if (!File.Exists(imagem.Original)) return imagem;
        try
        {
            imagem.Copia = Path.Combine(PastaDeImagens, nome + Path.GetExtension(imagem.Original));
            File.Copy(imagem.Original, imagem.Copia, true);
        }
        catch (Exception ex)
        {
            imagem.Copia = "";
            global::Ilha.Registro.Erro(ex);
        }
        return imagem;
    }

    private static async Task<string> CopiarBloqueioAsync()
    {
        try
        {
            using var origem = global::Windows.System.UserProfile.LockScreen.GetImageStream();
            if (origem == null) return "";
            string destino = Path.Combine(PastaDeImagens, "bloqueio.jpg");
            await using var arquivo = File.Create(destino);
            await origem.AsStreamForRead().CopyToAsync(arquivo);
            return destino;
        }
        catch (Exception ex)
        {
            global::Ilha.Registro.Erro(ex);
            return "";
        }
    }

    // ------------------------------------------------------------------
    // Voltar
    // ------------------------------------------------------------------

    /// <summary>Devolve o Windows ao que era antes do estilo. Devolve avisos sobre o que não deu.</summary>
    public static async Task<List<string>> VoltarAsync(Config cfg)
    {
        var avisos = new List<string>();
        Foto? foto = null;
        try
        {
            if (Existe) foto = JsonSerializer.Deserialize<Foto>(File.ReadAllText(Arquivo));
        }
        catch (Exception ex) { global::Ilha.Registro.Erro(ex); }

        if (foto == null)
        {
            await LimparRestosAsync(cfg, avisos);
            Esquecer();
            return avisos;
        }

        bool claro = SistemaVisual.ModoClaroAtivo;
        await Task.Run(() =>
        {
            Devolver(foto, avisos);
            if (SistemaVisual.ModoClaroAtivo != claro) SistemaVisual.DefinirModo(claro);
        });

        string agora = await PlanoDeEnergiaAsync();
        if (foto.Energia.Length > 0 && agora != foto.Energia)
            await EstilosService.RodarAsync("powercfg", "/setactive " + foto.Energia);

        if (foto.Bloqueio.Length > 0)
        {
            try
            {
                await SistemaVisual.DefinirTelaDeBloqueioAsync(foto.Bloqueio);
                foreach (var valor in foto.BloqueioDestaques) Gravar(valor); // liga de novo a imagem do dia, se era ela
            }
            catch (Exception ex)
            {
                global::Ilha.Registro.Erro(ex);
                avisos.Add("Não consegui devolver a tela de bloqueio.");
            }
        }

        // Claro ou escuro fica como a pessoa deixou da última vez, em qualquer estilo
        foto.Aparencia.Modo = cfg.Aparencia.Modo == "Automatico" ? "Automatico" : claro ? "Claro" : "Escuro";

        // Estas duas são preferências da pessoa, não parte do estilo: ficam como estão agora
        foto.Aparencia.BloqueioSegueEstilo = cfg.Aparencia.BloqueioSegueEstilo;
        foto.Aparencia.JanelasPorEstilo = cfg.Aparencia.JanelasPorEstilo;
        cfg.Aparencia = foto.Aparencia;
        cfg.PaletaAtiva = foto.PaletaAtiva;
        cfg.CenaAtiva = foto.CenaAtiva;
        cfg.Fundo = foto.Fundo;
        cfg.EstiloIlha = foto.EstiloIlha;
        cfg.UsarCorDoWindows = foto.UsarCorDoWindows;

        if (avisos.Count == 0) Esquecer();
        global::Ilha.Registro.Info($"Windows devolvido ao que era em {foto.Quando:dd/MM HH:mm}, com {avisos.Count} aviso(s).");
        return avisos;
    }

    private static void Devolver(Foto foto, List<string> avisos)
    {
        // Primeiro o tema de janelas: trocá-lo pode mexer nas cores, que vêm logo depois
        Tentar(avisos, "tema das janelas", () => VoltarJanelas(foto.Janelas));

        bool falhou = false;
        foreach (var valor in foto.Registro)
        {
            try { Gravar(valor); }
            // O Windows não deixa mexer por fora no botão de Widgets; se ele já estava certo, nem chega aqui
            catch (UnauthorizedAccessException) when (valor.Nome == "TaskbarDa") { }
            catch (Exception ex)
            {
                falhou = true;
                global::Ilha.Registro.Erro(ex);
            }
        }
        if (falhou) avisos.Add("Alguma opção do Windows não voltou.");

        if (foto.Papel.Perdida) avisos.Add("A imagem do papel de parede antigo não existe mais.");
        else Tentar(avisos, "papel de parede", () => SistemaVisual.TrocarPapel(foto.Papel.Caminho));

        // Um papel diferente em cada monitor
        if (foto.PorMonitor.Select(m => m.Papel.Original).Distinct().Count() > 1)
            Tentar(avisos, "papel de parede de cada monitor", () =>
            {
                var mesa = (IDesktopWallpaper)new DesktopWallpaper();
                foreach (var m in foto.PorMonitor)
                {
                    if (m.Papel.Caminho.Length == 0) continue;
                    try { mesa.SetWallpaper(m.Monitor, m.Papel.Caminho); }
                    catch (COMException) { /* esse monitor não está ligado agora */ }
                }
            });

        Tentar(avisos, "barra de tarefas", () => SistemaVisual.DefinirOcultarBarra(foto.BarraOculta));
        SistemaVisual.AvisarQueMudou();
    }

    // ------------------------------------------------------------------
    // Sem nada guardado (o estilo foi ligado por uma versão antiga)
    // ------------------------------------------------------------------

    /// <summary>Tira os pedaços do estilo e põe no lugar o que o próprio Windows lembra de antes.</summary>
    private static async Task LimparRestosAsync(Config cfg, List<string> avisos)
    {
        var a = cfg.Aparencia;
        bool vindoDeOutro = cfg.EstiloAtivo != "Padrao"; // já no Padrão, o claro/escuro é escolha da pessoa
        await Task.Run(() =>
        {
            var tema = TemaSalvoPeloWindows();
            if (TemaDeJanelas().Contains(@"\Ilha\estilo-", StringComparison.OrdinalIgnoreCase))
                Tentar(avisos, "tema das janelas", EstilosVisuais.Restaurar);

            if (vindoDeOutro && tema.TryGetValue("SystemMode", out var modo) && a.Modo != "Automatico")
            {
                a.Modo = modo.Equals("Light", StringComparison.OrdinalIgnoreCase) ? "Claro" : "Escuro";
                Tentar(avisos, "modo claro/escuro", () => SistemaVisual.DefinirModo(a.Modo == "Claro"));
            }

            string papel = SistemaVisual.PapelAtual();
            if (EhDeEstilo(papel))
            {
                papel = PapelDeAntes(tema);
                Tentar(avisos, "papel de parede", () => SistemaVisual.TrocarPapel(papel));
            }
            if (EhDeEstilo(a.PapelClaro)) a.PapelClaro = papel;
            if (EhDeEstilo(a.PapelEscuro)) a.PapelEscuro = papel;

            if (a.Sons != "Silencioso") a.Sons = "Padrao";
            a.Cursores = "Padrao";
            Tentar(avisos, "sons do sistema", () => SistemaVisual.DefinirSons(a.Sons));
            Tentar(avisos, "ponteiro do mouse", () => SistemaVisual.DefinirCursores(a.Cursores));
            a.OcultarBarra = false;
            Tentar(avisos, "barra de tarefas", () => SistemaVisual.DefinirOcultarBarra(false));
            SistemaVisual.AvisarQueMudou();
        });
        if (a.BloqueioSegueEstilo)
        {
            string original = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Web", "Screen", "img100.jpg");
            try { await SistemaVisual.DefinirTelaDeBloqueioAsync(original); }
            catch (Exception ex) { global::Ilha.Registro.Erro(ex); }
        }
        if (a.Tema.StartsWith("Estilo: ", StringComparison.Ordinal)) a.Tema = "Personalizado";
        cfg.Fundo = "Preto";
        global::Ilha.Registro.Info($"Restos de estilo retirados (não havia estado guardado). Papel de parede: \"{SistemaVisual.PapelAtual()}\".");
    }

    private static bool EhDeEstilo(string caminho) =>
        caminho.StartsWith(Path.Combine(GeradorDePapel.Pasta, "estilo-"), StringComparison.OrdinalIgnoreCase);

    /// <summary>O último tema que a pessoa montou pelas Configurações do Windows.</summary>
    private static Dictionary<string, string> TemaSalvoPeloWindows()
    {
        var valores = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        try
        {
            string arquivo = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                                          "Microsoft", "Windows", "Themes", "Custom.theme");
            if (!File.Exists(arquivo)) return valores;
            foreach (var linha in File.ReadAllLines(arquivo, System.Text.Encoding.Latin1))
            {
                int igual = linha.IndexOf('=');
                if (igual > 0 && linha[0] != ';') valores.TryAdd(linha[..igual].Trim(), linha[(igual + 1)..].Trim());
            }
        }
        catch (Exception ex) { global::Ilha.Registro.Erro(ex); }
        return valores;
    }

    /// <summary>"" quer dizer sem imagem, só a cor de fundo.</summary>
    private static string PapelDeAntes(Dictionary<string, string> tema)
    {
        if (tema.TryGetValue("Wallpaper", out var doTema))
        {
            doTema = Environment.ExpandEnvironmentVariables(doTema);
            if (doTema.Length == 0 || (File.Exists(doTema) && !EhDeEstilo(doTema))) return doTema;
        }
        using var historico = Registry.CurrentUser.OpenSubKey(Historico);
        for (int i = 0; i < 5; i++)
            if (historico?.GetValue("BackgroundHistoryPath" + i) is string h && File.Exists(h) && !EhDeEstilo(h)) return h;
        string padrao = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Web", "Wallpaper", "Windows", "img0.jpg");
        return File.Exists(padrao) ? padrao : "";
    }

    // ------------------------------------------------------------------

    private static void Tentar(List<string> avisos, string oque, Action acao)
    {
        try { acao(); }
        catch (Exception ex)
        {
            global::Ilha.Registro.Erro(ex);
            avisos.Add($"Não consegui devolver: {oque}.");
        }
    }

    private static string TemaDeJanelas()
    {
        using var chave = Registry.CurrentUser.OpenSubKey(GerenteDeTemas);
        return Environment.ExpandEnvironmentVariables(chave?.GetValue("DllName") as string ?? "");
    }

    private static void VoltarJanelas(string antes)
    {
        string agora = TemaDeJanelas();
        if (antes.Length == 0) antes = EstilosVisuais.Original;
        if (agora.Length == 0 || agora.Equals(antes, StringComparison.OrdinalIgnoreCase)) return;
        EstilosVisuais.Aplicar(File.Exists(antes) ? antes : EstilosVisuais.Original);
    }

    private static async Task<string> PlanoDeEnergiaAsync()
    {
        var (_, saida) = await EstilosService.RodarAsync("powercfg", "/getactivescheme");
        var achado = System.Text.RegularExpressions.Regex.Match(saida, "[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}");
        return achado.Success ? achado.Value.ToLowerInvariant() : "";
    }

    /// <summary>O som de cada evento do Windows, e o nome do conjunto em uso.</summary>
    private static List<Valor> LerSons()
    {
        var lista = new List<Valor> { Ler(Sons, "") };
        using var apps = Registry.CurrentUser.OpenSubKey(Sons + @"\Apps");
        foreach (var app in apps?.GetSubKeyNames() ?? Array.Empty<string>())
        {
            using var chave = apps!.OpenSubKey(app);
            foreach (var evento in chave?.GetSubKeyNames() ?? Array.Empty<string>())
                lista.Add(Ler($@"{Sons}\Apps\{app}\{evento}\.Current", ""));
        }
        return lista;
    }

    private static Valor Ler(string chave, string nome)
    {
        var v = new Valor { Chave = chave, Nome = nome };
        using var k = Registry.CurrentUser.OpenSubKey(chave);
        object? dado = k?.GetValue(nome, null, RegistryValueOptions.DoNotExpandEnvironmentNames);
        if (dado == null) return v;
        switch (dado)
        {
            case int n: v.Numero = n; break;
            case string s: v.Texto = s; break;
            case byte[] b: v.Bytes = b; break;
            default: v.Tipo = NaoGuardado; return v; // tipo que não usamos: não mexer ao voltar
        }
        v.Tipo = k!.GetValueKind(nome).ToString();
        return v;
    }

    private const string NaoGuardado = "?";

    /// <summary>Só escreve o que está diferente.</summary>
    private static void Gravar(Valor v)
    {
        if (v.Tipo == NaoGuardado) return;
        if (Ler(v.Chave, v.Nome).Igual(v)) return;
        if (v.Tipo.Length == 0)
        {
            using var existente = Registry.CurrentUser.OpenSubKey(v.Chave, true);
            existente?.DeleteValue(v.Nome, false);
            return;
        }
        var tipo = Enum.Parse<RegistryValueKind>(v.Tipo);
        object dado = tipo switch
        {
            RegistryValueKind.DWord => v.Numero,
            RegistryValueKind.Binary => v.Bytes,
            _ => v.Texto,
        };
        using var k = Registry.CurrentUser.CreateSubKey(v.Chave, true);
        k.SetValue(v.Nome, dado, tipo);
    }

    // Só as primeiras funções da interface do Windows, na ordem em que ela as declara
    [ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDesktopWallpaper
    {
        void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? monitor, [MarshalAs(UnmanagedType.LPWStr)] string papel);
        void GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string? monitor, [MarshalAs(UnmanagedType.LPWStr)] out string papel);
        void GetMonitorDevicePathAt(uint indice, [MarshalAs(UnmanagedType.LPWStr)] out string monitor);
        void GetMonitorDevicePathCount(out uint quantos);
    }

    [ComImport, Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")]
    private class DesktopWallpaper { }
}
