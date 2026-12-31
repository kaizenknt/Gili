using System.Text;

namespace Ilha.Personalizacao;

/// <summary>
/// Gera os sons do sistema dos estilos (bipes curtos), em vez de trazer arquivos de áudio prontos.
/// "Chip" usa onda quadrada, com cara de videogame antigo; "Suave" usa notas redondas e baixas.
/// Os arquivos ficam em %AppData%\Ilha\Sons e são criados uma vez só.
/// </summary>
internal static class GeradorDeSons
{
    private const int Taxa = 22050; // amostras por segundo

    /// <summary>Eventos do Windows que ganham som próprio.</summary>
    public static readonly string[] Eventos =
    {
        ".Default", "SystemAsterisk", "SystemExclamation", "SystemHand", "SystemNotification",
        "Notification.Default", "DeviceConnect", "DeviceDisconnect", "WindowsUAC",
    };

    /// <summary>As notas de cada evento: (frequência em Hz, duração em ms).</summary>
    private static (double Hz, int Ms)[] Notas(string evento) => evento switch
    {
        "SystemAsterisk" => new[] { (659.0, 70), (880.0, 110) },
        "SystemExclamation" => new[] { (880.0, 80), (659.0, 130) },
        "SystemHand" => new[] { (220.0, 120), (185.0, 200) },
        "SystemNotification" or "Notification.Default" => new[] { (784.0, 70), (988.0, 70), (1175.0, 140) },
        "DeviceConnect" => new[] { (523.0, 80), (784.0, 130) },
        "DeviceDisconnect" => new[] { (784.0, 80), (523.0, 130) },
        "WindowsUAC" => new[] { (587.0, 90), (587.0, 90), (740.0, 150) },
        _ => new[] { (740.0, 90) },
    };

    public static string Obter(string esquema, string evento)
    {
        string pasta = Path.Combine(Config.Pasta, "Sons");
        string nome = (esquema + "-" + evento.Replace('.', '_')).ToLowerInvariant() + ".wav";
        string caminho = Path.Combine(pasta, nome);
        if (File.Exists(caminho)) return caminho;

        Directory.CreateDirectory(pasta);
        bool quadrada = esquema == "Chip";
        double volume = quadrada ? 0.16 : 0.30;
        double afinacao = quadrada ? 1.0 : 0.5; // o Suave toca uma oitava abaixo

        var amostras = new List<short>();
        foreach (var (hz, ms) in Notas(evento))
        {
            int total = Taxa * ms / 1000;
            for (int i = 0; i < total; i++)
            {
                double fase = 2 * Math.PI * hz * afinacao * i / Taxa;
                double onda = quadrada ? Math.Sign(Math.Sin(fase)) : Math.Sin(fase) + 0.25 * Math.Sin(fase * 2);
                // Entrada rápida e saída suave, para não dar estalo
                double envelope = Math.Min(1, i / (Taxa * 0.004)) * Math.Pow(1 - (double)i / total, quadrada ? 0.6 : 1.6);
                amostras.Add((short)(onda * envelope * volume * short.MaxValue));
            }
            for (int i = 0; i < Taxa * 12 / 1000; i++) amostras.Add(0); // pausa curta entre as notas
        }

        // Arquivo WAV: cabeçalho de 44 bytes + as amostras (16 bits, mono)
        using var arquivo = new BinaryWriter(File.Create(caminho));
        int bytes = amostras.Count * 2;
        arquivo.Write(Encoding.ASCII.GetBytes("RIFF"));
        arquivo.Write(36 + bytes);
        arquivo.Write(Encoding.ASCII.GetBytes("WAVEfmt "));
        arquivo.Write(16);
        arquivo.Write((short)1);        // PCM
        arquivo.Write((short)1);        // mono
        arquivo.Write(Taxa);
        arquivo.Write(Taxa * 2);        // bytes por segundo
        arquivo.Write((short)2);        // bytes por amostra
        arquivo.Write((short)16);       // bits
        arquivo.Write(Encoding.ASCII.GetBytes("data"));
        arquivo.Write(bytes);
        foreach (short amostra in amostras) arquivo.Write(amostra);
        return caminho;
    }
}
