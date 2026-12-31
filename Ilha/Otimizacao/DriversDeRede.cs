using System.Diagnostics;

namespace Ilha.Otimizacao;

/// <summary>
/// Cópia de segurança dos drivers de rede (cabo, Wi-Fi, Bluetooth) em C:\Drivers\Rede.
/// Sem driver de rede o PC não baixa mais nada, então eles ficam sempre guardados no próprio
/// disco e podem ser reinstalados sem internet. Precisa de administrador.
/// </summary>
internal static class DriversDeRede
{
    public static string Pasta => Path.Combine(Path.GetPathRoot(Environment.SystemDirectory) ?? @"C:\", "Drivers", "Rede");

    /// <summary>Exporta os drivers de rede instalados para a pasta. Devolve um resumo para mostrar.</summary>
    public static string Guardar()
    {
        try
        {
            Directory.CreateDirectory(Pasta);
            // O PowerShell do Windows lista os drivers por tipo; o pnputil copia cada um com todos os arquivos
            string comando =
                "$n = 0; foreach ($d in (Get-WindowsDriver -Online | Where-Object { $_.ClassName -in 'Net','Bluetooth','NetTrans','NetClient','NetService' })) { " +
                "$dest = Join-Path '" + Pasta + "' ($d.Driver -replace '\\.inf$',''); New-Item -ItemType Directory -Force -Path $dest | Out-Null; " +
                "& pnputil.exe /export-driver $d.Driver $dest | Out-Null; $n++ }; Write-Output $n";
            var (codigo, saida) = Rodar("powershell.exe", "-NoProfile -ExecutionPolicy Bypass -Command \"" + comando + "\"");
            string quantos = saida.Trim().Split('\n').LastOrDefault()?.Trim() ?? "0";
            string resumo = codigo == 0
                ? $"{quantos} driver(s) de rede guardado(s) em {Pasta}."
                : "Não consegui guardar os drivers de rede (código " + codigo + ").";
            Registro.Info("Drivers de rede: " + resumo);
            return resumo;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return "Não consegui guardar os drivers de rede: " + ex.Message;
        }
    }

    /// <summary>Instala de volta tudo o que está na pasta (funciona sem internet).</summary>
    public static string Reinstalar()
    {
        try
        {
            if (!Directory.Exists(Pasta) || !Directory.EnumerateFiles(Pasta, "*.inf", SearchOption.AllDirectories).Any())
                return "Não há drivers de rede guardados em " + Pasta + ". Use \"Guardar\" primeiro, num momento em que a rede esteja funcionando.";
            var (codigo, _) = Rodar("pnputil.exe", "/add-driver \"" + Path.Combine(Pasta, "*.inf") + "\" /subdirs /install");
            // 0 = instalou; 259 = nada novo para instalar; 3010 = instalou e pede para reiniciar
            string resumo = codigo is 0 or 259 or 3010
                ? "Drivers de rede reinstalados." + (codigo == 3010 ? " Reinicie o PC para terminar." : "")
                : "O Windows não aceitou algum driver (código " + codigo + ").";
            Registro.Info("Drivers de rede: " + resumo);
            return resumo;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return "Não consegui reinstalar: " + ex.Message;
        }
    }

    private static (int Codigo, string Saida) Rodar(string programa, string argumentos)
    {
        using var p = Process.Start(new ProcessStartInfo(programa, argumentos)
        { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true });
        if (p == null) return (-1, "");
        string saida = p.StandardOutput.ReadToEnd();
        p.WaitForExit(600000);
        return (p.ExitCode, saida);
    }
}
