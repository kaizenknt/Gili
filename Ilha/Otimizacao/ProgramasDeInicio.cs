using System.Text;
using Microsoft.Win32;

namespace Ilha.Otimizacao;

/// <summary>Um programa que abre junto com o Windows.</summary>
/// <param name="Origem">De onde vem: "HKCU", "HKLM", "HKLM32", "Pasta" ou "PastaTodos".</param>
internal sealed record ProgramaDeInicio(string Nome, string Comando, string Origem, bool Ligado)
{
    public bool PrecisaAdmin => Origem is "HKLM" or "HKLM32" or "PastaTodos";

    /// <summary>Identificação para mandar ao modo administrador.</summary>
    public string Codigo => Origem + "," + Convert.ToBase64String(Encoding.UTF8.GetBytes(Nome));
}

/// <summary>
/// Lista e liga/desliga os programas de inicialização do mesmo jeito que o Gerenciador de
/// Tarefas: o programa continua instalado, o Windows só deixa de abri-lo ao ligar.
/// </summary>
internal static class ProgramasDeInicio
{
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Run32 = @"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    private const string Aprovados = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";

    public static List<ProgramaDeInicio> Listar()
    {
        var lista = new List<ProgramaDeInicio>();
        DoRegistro(lista, Registry.CurrentUser, Run, "HKCU", Registry.CurrentUser, "Run");
        DoRegistro(lista, Registry.LocalMachine, Run, "HKLM", Registry.LocalMachine, "Run");
        DoRegistro(lista, Registry.LocalMachine, Run32, "HKLM32", Registry.LocalMachine, "Run32");
        DaPasta(lista, Environment.GetFolderPath(Environment.SpecialFolder.Startup), "Pasta", Registry.CurrentUser);
        DaPasta(lista, Environment.GetFolderPath(Environment.SpecialFolder.CommonStartup), "PastaTodos", Registry.LocalMachine);
        return lista.OrderBy(p => p.Nome, StringComparer.CurrentCultureIgnoreCase).ToList();
    }

    private static void DoRegistro(List<ProgramaDeInicio> lista, RegistryKey raiz, string caminho, string origem, RegistryKey raizAprovados, string aprovados)
    {
        try
        {
            using var chave = raiz.OpenSubKey(caminho);
            if (chave == null) return;
            foreach (var nome in chave.GetValueNames())
            {
                if (nome.Length == 0) continue;
                lista.Add(new(nome, Convert.ToString(chave.GetValue(nome)) ?? "", origem, EstaLigado(raizAprovados, aprovados, nome)));
            }
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static void DaPasta(List<ProgramaDeInicio> lista, string pasta, string origem, RegistryKey raizAprovados)
    {
        try
        {
            if (!Directory.Exists(pasta)) return;
            foreach (var arquivo in Directory.EnumerateFiles(pasta))
            {
                string nome = Path.GetFileName(arquivo);
                if (nome.Equals("desktop.ini", StringComparison.OrdinalIgnoreCase)) continue;
                lista.Add(new(nome, arquivo, origem, EstaLigado(raizAprovados, "StartupFolder", nome)));
            }
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    /// <summary>Sem registro em "StartupApproved" = ligado. O primeiro byte ímpar (03, 07...) = desligado.</summary>
    private static bool EstaLigado(RegistryKey raiz, string aprovados, string nome)
    {
        try
        {
            using var chave = raiz.OpenSubKey(Aprovados + aprovados);
            return chave?.GetValue(nome) is not byte[] { Length: > 0 } dados || (dados[0] & 1) == 0;
        }
        catch
        {
            return true;
        }
    }

    public static void Definir(ProgramaDeInicio programa, bool ligar) => Gravar(programa.Origem, programa.Nome, ligar);

    /// <summary>Usado pelo modo administrador: "HKLM,&lt;nome em base64&gt;".</summary>
    public static void DefinirPorCodigo(string codigo, bool ligar)
    {
        try
        {
            var partes = codigo.Split(',', 2);
            if (partes.Length == 2) Gravar(partes[0], Encoding.UTF8.GetString(Convert.FromBase64String(partes[1])), ligar);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private static void Gravar(string origem, string nome, bool ligar)
    {
        try
        {
            var (raiz, aprovados) = origem switch
            {
                "HKCU" => (Registry.CurrentUser, "Run"),
                "HKLM" => (Registry.LocalMachine, "Run"),
                "HKLM32" => (Registry.LocalMachine, "Run32"),
                "Pasta" => (Registry.CurrentUser, "StartupFolder"),
                _ => (Registry.LocalMachine, "StartupFolder"),
            };
            using var chave = raiz.CreateSubKey(Aprovados + aprovados, true);
            // 12 bytes: o primeiro diz ligado (02) ou desligado (03); os outros guardam a data
            var dados = new byte[12];
            dados[0] = (byte)(ligar ? 2 : 3);
            if (!ligar) BitConverter.GetBytes(DateTime.UtcNow.ToFileTimeUtc()).CopyTo(dados, 4);
            chave.SetValue(nome, dados, RegistryValueKind.Binary);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }
}
