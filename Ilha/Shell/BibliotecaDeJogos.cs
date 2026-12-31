using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace Ilha.Shell;

/// <summary>Um item da grade de apps ou da tela de cartões.</summary>
/// <param name="Comando">O que abrir: atalho, programa ou endereço (ex.: steam://rungameid/730).</param>
/// <param name="Capa">Imagem de capa do jogo, se existir no PC.</param>
/// <param name="Icone">De onde tirar o ícone quando não há capa (padrão: o próprio comando).</param>
internal sealed record ItemLancador(string Nome, string Comando, string? Capa = null, string? Icone = null);

/// <summary>
/// Acha os jogos instalados pela Steam e pela Epic lendo os arquivos que as próprias lojas deixam no PC.
/// Não precisa de internet nem de login. (Jogos do Xbox/Game Pass ainda não entram aqui.)
/// </summary>
internal static class BibliotecaDeJogos
{
    public static List<ItemLancador> Listar()
    {
        var jogos = new List<ItemLancador>();
        try { jogos.AddRange(DaSteam()); } catch (Exception ex) { Registro.Erro(ex); }
        try { jogos.AddRange(DaEpic()); } catch (Exception ex) { Registro.Erro(ex); }
        return jogos.OrderBy(j => j.Nome, StringComparer.CurrentCultureIgnoreCase).ToList();
    }

    // ------------------------------------------------------------------ Steam

    private static IEnumerable<ItemLancador> DaSteam()
    {
        string? steam = (Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath", null) as string)?.Replace('/', '\\');
        if (string.IsNullOrEmpty(steam) || !Directory.Exists(steam)) yield break;

        // Pastas de biblioteca (a Steam pode ter jogos em vários discos)
        var bibliotecas = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { steam };
        string indice = Path.Combine(steam, "steamapps", "libraryfolders.vdf");
        if (File.Exists(indice))
        {
            foreach (Match m in Regex.Matches(File.ReadAllText(indice), "\"path\"\\s+\"(.+?)\""))
                bibliotecas.Add(m.Groups[1].Value.Replace(@"\\", @"\"));
        }

        string[] ignorar = { "Steamworks Common", "Proton", "Steam Linux Runtime", "SteamVR" };
        var vistos = new HashSet<string>();
        foreach (var biblioteca in bibliotecas)
        {
            string pasta = Path.Combine(biblioteca, "steamapps");
            if (!Directory.Exists(pasta)) continue;
            foreach (var arquivo in Directory.EnumerateFiles(pasta, "appmanifest_*.acf"))
            {
                string texto;
                try { texto = File.ReadAllText(arquivo); } catch { continue; }
                var id = Regex.Match(texto, "\"appid\"\\s+\"(\\d+)\"");
                var nome = Regex.Match(texto, "\"name\"\\s+\"(.+?)\"");
                if (!id.Success || !nome.Success || !vistos.Add(id.Groups[1].Value)) continue;
                if (ignorar.Any(p => nome.Groups[1].Value.Contains(p, StringComparison.OrdinalIgnoreCase))) continue;

                string appid = id.Groups[1].Value;
                yield return new ItemLancador(nome.Groups[1].Value, $"steam://rungameid/{appid}", CapaDaSteam(steam, appid),
                                              Path.Combine(steam, "steam.exe"));
            }
        }
    }

    private static string? CapaDaSteam(string steam, string appid)
    {
        string cache = Path.Combine(steam, "appcache", "librarycache");
        string[] candidatos =
        {
            Path.Combine(cache, appid + "_library_600x900.jpg"),      // formato antigo
            Path.Combine(cache, appid, "library_600x900.jpg"),        // formato novo (uma pasta por jogo)
        };
        foreach (var c in candidatos)
            if (File.Exists(c)) return c;

        // Formato novo com nome embaralhado: qualquer imagem "em pé" dentro da pasta do jogo
        string pasta = Path.Combine(cache, appid);
        if (Directory.Exists(pasta))
        {
            try
            {
                return Directory.EnumerateFiles(pasta, "library_600x900*.jpg", SearchOption.AllDirectories).FirstOrDefault();
            }
            catch
            {
                // sem capa
            }
        }
        return null;
    }

    // ------------------------------------------------------------------ Epic

    private static IEnumerable<ItemLancador> DaEpic()
    {
        string pasta = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),
                                    "Epic", "EpicGamesLauncher", "Data", "Manifests");
        if (!Directory.Exists(pasta)) yield break;

        foreach (var arquivo in Directory.EnumerateFiles(pasta, "*.item"))
        {
            string? nome = null, app = null, local = null, exe = null;
            try
            {
                using var json = JsonDocument.Parse(File.ReadAllText(arquivo));
                var raiz = json.RootElement;
                nome = Texto(raiz, "DisplayName");
                app = Texto(raiz, "AppName");
                local = Texto(raiz, "InstallLocation");
                exe = Texto(raiz, "LaunchExecutable");
            }
            catch
            {
                // arquivo estranho: ignora
            }
            if (string.IsNullOrEmpty(nome) || string.IsNullOrEmpty(app)) continue;

            string? icone = !string.IsNullOrEmpty(local) && !string.IsNullOrEmpty(exe) ? Path.Combine(local, exe) : null;
            yield return new ItemLancador(nome, $"com.epicgames.launcher://apps/{app}?action=launch&silent=true", null,
                                          icone != null && File.Exists(icone) ? icone : null);
        }
    }

    private static string? Texto(JsonElement raiz, string nome) =>
        raiz.TryGetProperty(nome, out var valor) && valor.ValueKind == JsonValueKind.String ? valor.GetString() : null;
}
