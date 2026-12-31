using System.Runtime.InteropServices;

namespace Ilha.Shell;

/// <summary>
/// A lista de apps instalados, a mesma do "Todos os apps" do Windows: programas comuns
/// e também os da Microsoft Store. Fica guardada por alguns minutos para abrir rápido.
/// </summary>
internal static class AppsDoSistema
{
    public const string Prefixo = @"shell:AppsFolder\";

    private static readonly string[] Ignorar =
        { "uninstall", "desinstalar", "remover", "readme", "leia-me", "help", "ajuda", "website", "license", "licença", "release notes", "documentation" };

    private static List<ItemLancador>? _lista;
    private static DateTime _lidaEm;

    public static List<ItemLancador> Listar()
    {
        if (_lista != null && DateTime.UtcNow - _lidaEm < TimeSpan.FromMinutes(5)) return _lista;
        var apps = DaPastaDeApps();
        if (apps.Count < 5) apps = DosAtalhos(); // se o jeito completo falhar, usa os atalhos do Iniciar
        _lista = apps;
        _lidaEm = DateTime.UtcNow;
        return apps;
    }

    /// <summary>Lê a pasta virtual "Aplicativos" do Windows (inclui os apps da Store).</summary>
    private static List<ItemLancador> DaPastaDeApps()
    {
        var vistos = new Dictionary<string, string>(StringComparer.CurrentCultureIgnoreCase);
        object? shell = null;
        try
        {
            var tipo = Type.GetTypeFromProgID("Shell.Application");
            if (tipo == null) return new();
            shell = Activator.CreateInstance(tipo);
            dynamic pasta = ((dynamic)shell!).NameSpace("shell:AppsFolder");
            if (pasta == null) return new();
            foreach (dynamic item in pasta.Items())
            {
                string nome = item.Name ?? "";
                string id = item.Path ?? "";
                if (nome.Length == 0 || id.Length == 0) continue;
                if (id.StartsWith("http", StringComparison.OrdinalIgnoreCase)) continue; // atalhos de site
                if (Ignorar.Any(p => nome.Contains(p, StringComparison.OrdinalIgnoreCase))) continue;
                vistos.TryAdd(nome, Prefixo + id);
            }
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return new();
        }
        finally
        {
            try { if (shell != null) Marshal.FinalReleaseComObject(shell); } catch { }
        }
        return Ordenar(vistos);
    }

    /// <summary>Os atalhos do menu Iniciar (de todos os usuários e do usuário atual), sem repetidos.</summary>
    private static List<ItemLancador> DosAtalhos()
    {
        var vistos = new Dictionary<string, string>(StringComparer.CurrentCultureIgnoreCase);
        string[] pastas =
        {
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs"),
        };
        foreach (var pasta in pastas)
        {
            try
            {
                if (!Directory.Exists(pasta)) continue;
                foreach (var arquivo in Directory.EnumerateFiles(pasta, "*.lnk", SearchOption.AllDirectories))
                {
                    string nome = Path.GetFileNameWithoutExtension(arquivo);
                    if (Ignorar.Any(p => nome.Contains(p, StringComparison.OrdinalIgnoreCase))) continue;
                    vistos.TryAdd(nome, arquivo);
                }
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
        }
        return Ordenar(vistos);
    }

    private static List<ItemLancador> Ordenar(Dictionary<string, string> vistos) =>
        vistos.OrderBy(v => v.Key, StringComparer.CurrentCultureIgnoreCase).Select(v => new ItemLancador(v.Key, v.Value)).ToList();
}
