using System.Net.Http;
using System.Runtime.InteropServices;
using System.Security.Cryptography.X509Certificates;
using System.Text.Json;
using System.Xml.Linq;

namespace Ilha.Otimizacao;

/// <summary>O driver mais novo que o fabricante oferece para uma placa de vídeo.</summary>
internal sealed record DriverNovo(string Versao, string Endereco);

/// <summary>
/// Acha, baixa e abre o instalador do driver de vídeo direto do fabricante, sem passar pelo site.
/// Hoje só a NVIDIA tem uma consulta que dá o endereço do arquivo; para Intel e AMD veja a Central.
/// O arquivo só é aberto se vier de um endereço da NVIDIA e tiver a assinatura digital dela.
/// </summary>
internal static class DriverDeVideo
{
    private static readonly HttpClient Rede = CriarCliente();

    private static HttpClient CriarCliente()
    {
        var cliente = new HttpClient { Timeout = TimeSpan.FromSeconds(30) };
        cliente.DefaultRequestHeaders.UserAgent.ParseAdd("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Ilha");
        return cliente;
    }

    /// <summary>"32.0.15.6636" (como o Windows guarda) vira "566.36" (como a NVIDIA chama).</summary>
    public static string VersaoNvidia(string versaoDoWindows)
    {
        var partes = versaoDoWindows.Split('.');
        if (partes.Length < 4) return versaoDoWindows;
        string digitos = partes[2] + partes[3];
        if (digitos.Length < 5) return versaoDoWindows;
        digitos = digitos[^5..];
        return digitos[..3] + "." + digitos[3..];
    }

    /// <summary>Consulta a NVIDIA pelo driver mais novo do modelo. Devolve null se não achar (aí vale o botão do site).</summary>
    public static async Task<DriverNovo?> ProcurarNvidiaAsync(string modelo)
    {
        try
        {
            string nome = modelo.Replace("NVIDIA", "", StringComparison.OrdinalIgnoreCase).Trim();
            bool notebook = nome.Contains("Laptop", StringComparison.OrdinalIgnoreCase) || nome.Contains("Max-Q", StringComparison.OrdinalIgnoreCase)
                            || nome.EndsWith("M", StringComparison.Ordinal) || TemBateria();

            // 1. As séries (para saber quais são de notebook) e os produtos (para achar o código do modelo)
            var series = XDocument.Parse(await Rede.GetStringAsync("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=2"));
            var deNotebook = series.Descendants("LookupValue")
                .Where(s => ((string?)s.Element("Name") ?? "").Contains("Notebook", StringComparison.OrdinalIgnoreCase))
                .Select(s => (string?)s.Element("Value") ?? "").ToHashSet();

            var produtos = XDocument.Parse(await Rede.GetStringAsync("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3"));
            var candidatos = produtos.Descendants("LookupValue")
                .Where(p => string.Equals(((string?)p.Element("Name") ?? "").Trim(), nome, StringComparison.OrdinalIgnoreCase))
                .Select(p => (Serie: (string?)p.Attribute("ParentID") ?? "", Produto: (string?)p.Element("Value") ?? ""))
                .Where(p => p.Serie.Length > 0 && p.Produto.Length > 0)
                .ToList();
            if (candidatos.Count == 0) return null;
            var escolhido = candidatos.FirstOrDefault(c => deNotebook.Contains(c.Serie) == notebook);
            if (escolhido.Produto == null) escolhido = candidatos[0];

            // 2. O driver mais novo (certificado, do tipo DCH) para Windows 11 de 64 bits
            string consulta = "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php" +
                              $"?func=DriverManualLookup&psid={escolhido.Serie}&pfid={escolhido.Produto}&osID=135&languageCode=1033" +
                              "&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&qnf=0&sort1=1&numberOfResults=1";
            using var resposta = JsonDocument.Parse(await Rede.GetStringAsync(consulta));
            if (!resposta.RootElement.TryGetProperty("IDS", out var lista) || lista.GetArrayLength() == 0) return null;
            var info = lista[0].GetProperty("downloadInfo");
            string versao = Uri.UnescapeDataString(info.GetProperty("Version").GetString() ?? "");
            string endereco = Uri.UnescapeDataString(info.GetProperty("DownloadURL").GetString() ?? "");
            return versao.Length > 0 && EnderecoDaNvidia(endereco) ? new DriverNovo(versao, endereco) : null;
        }
        catch (Exception ex)
        {
            Registro.Info("Driver de vídeo: a consulta à NVIDIA não funcionou (" + ex.Message + ")");
            return null;
        }
    }

    private static bool EnderecoDaNvidia(string endereco) =>
        Uri.TryCreate(endereco, UriKind.Absolute, out var uri) && uri.Scheme == Uri.UriSchemeHttps
        && uri.Host.EndsWith(".nvidia.com", StringComparison.OrdinalIgnoreCase);

    /// <summary>Baixa o instalador mostrando o andamento, confere a assinatura e abre. Devolve o que dizer ao usuário.</summary>
    public static async Task<string> BaixarEInstalarAsync(DriverNovo driver, IProgress<string> andamento)
    {
        if (!EnderecoDaNvidia(driver.Endereco)) return "O endereço do driver não é da NVIDIA; não baixei.";
        string pasta = Path.Combine(Path.GetTempPath(), "Ilha-drivers");
        Directory.CreateDirectory(pasta);
        string arquivo = Path.Combine(pasta, "nvidia-" + driver.Versao + ".exe");

        using (var resposta = await Rede.GetAsync(driver.Endereco, HttpCompletionOption.ResponseHeadersRead))
        {
            resposta.EnsureSuccessStatusCode();
            long total = resposta.Content.Headers.ContentLength ?? 0;
            await using var origem = await resposta.Content.ReadAsStreamAsync();
            await using var destino = File.Create(arquivo);
            var bloco = new byte[1 << 16];
            long baixado = 0, ultimoAviso = 0;
            int lido;
            while ((lido = await origem.ReadAsync(bloco)) > 0)
            {
                await destino.WriteAsync(bloco.AsMemory(0, lido));
                baixado += lido;
                if (baixado - ultimoAviso > 8 * 1024 * 1024)
                {
                    ultimoAviso = baixado;
                    andamento.Report(total > 0
                        ? $"Baixando o driver {driver.Versao}: {baixado * 100 / total}% de {total / (1024 * 1024)} MB"
                        : $"Baixando o driver {driver.Versao}: {baixado / (1024 * 1024)} MB");
                }
            }
        }

        andamento.Report("Conferindo a assinatura digital do arquivo...");
        if (!AssinadoPor(arquivo, "NVIDIA"))
        {
            try { File.Delete(arquivo); } catch { }
            return "O arquivo baixado não tem a assinatura digital da NVIDIA; apaguei sem abrir.";
        }

        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(arquivo) { UseShellExecute = true });
        return $"Driver {driver.Versao} baixado. O instalador da NVIDIA abriu: é só seguir os passos dele.";
    }

    // ------------------------------------------------------------------
    // Assinatura digital (o mesmo teste que o Windows faz ao abrir um programa baixado)
    // ------------------------------------------------------------------

    private static bool AssinadoPor(string arquivo, string empresa)
    {
        try
        {
            if (!AssinaturaValida(arquivo)) return false;
#pragma warning disable SYSLIB0057 // forma antiga, mas é a que lê o assinante de um .exe
            using var certificado = X509Certificate.CreateFromSignedFile(arquivo);
#pragma warning restore SYSLIB0057
            return certificado.Subject.Contains(empresa, StringComparison.OrdinalIgnoreCase);
        }
        catch
        {
            return false;
        }
    }

    private static bool AssinaturaValida(string arquivo)
    {
        var infoArquivo = new WINTRUST_FILE_INFO { cbStruct = Marshal.SizeOf<WINTRUST_FILE_INFO>(), pcwszFilePath = arquivo };
        IntPtr pArquivo = Marshal.AllocHGlobal(Marshal.SizeOf<WINTRUST_FILE_INFO>());
        IntPtr pDados = Marshal.AllocHGlobal(Marshal.SizeOf<WINTRUST_DATA>());
        try
        {
            Marshal.StructureToPtr(infoArquivo, pArquivo, false);
            var dados = new WINTRUST_DATA
            {
                cbStruct = Marshal.SizeOf<WINTRUST_DATA>(), dwUIChoice = 2 /* sem janelas */, fdwRevocationChecks = 0,
                dwUnionChoice = 1 /* arquivo */, pFile = pArquivo,
            };
            Marshal.StructureToPtr(dados, pDados, false);
            var acao = new Guid("00AAC56B-CD44-11d0-8CC2-00C04FC295EE"); // verificação padrão de assinatura
            return WinVerifyTrust(IntPtr.Zero, ref acao, pDados) == 0;
        }
        finally
        {
            Marshal.DestroyStructure<WINTRUST_FILE_INFO>(pArquivo);
            Marshal.FreeHGlobal(pArquivo);
            Marshal.FreeHGlobal(pDados);
        }
    }

    private static bool TemBateria()
    {
        try { return GetSystemPowerStatus(out var energia) && energia.BatteryFlag != 128 && energia.BatteryFlag != 255; }
        catch { return false; }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct WINTRUST_FILE_INFO
    {
        public int cbStruct;
        [MarshalAs(UnmanagedType.LPWStr)] public string pcwszFilePath;
        public IntPtr hFile, pgKnownSubject;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct WINTRUST_DATA
    {
        public int cbStruct;
        public IntPtr pPolicyCallbackData, pSIPClientData;
        public int dwUIChoice, fdwRevocationChecks, dwUnionChoice;
        public IntPtr pFile;
        public int dwStateAction;
        public IntPtr hWVTStateData, pwszURLReference;
        public int dwProvFlags, dwUIContext;
        public IntPtr pSignatureSettings;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SYSTEM_POWER_STATUS
    {
        public byte ACLineStatus, BatteryFlag, BatteryLifePercent, SystemStatusFlag;
        public int BatteryLifeTime, BatteryFullLifeTime;
    }

    [DllImport("wintrust.dll", ExactSpelling = true)]
    private static extern int WinVerifyTrust(IntPtr hwnd, ref Guid acao, IntPtr dados);

    [DllImport("kernel32.dll")]
    private static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS status);
}
