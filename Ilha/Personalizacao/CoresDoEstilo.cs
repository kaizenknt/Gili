namespace Ilha.Personalizacao;

/// <summary>
/// As cores e o papel de parede que a pessoa deixou num estilo. Cada estilo guarda as suas: ao sair dele elas são
/// anotadas, e ao voltar são postas de novo no lugar das que vêm com o estilo.
/// </summary>
public class CoresDoEstilo
{
    public string CorDestaque { get; set; } = "";
    public bool CorAutomatica { get; set; }
    public bool Transparencia { get; set; } = true;
    public bool CorNaBarra { get; set; }
    public bool CorNasJanelas { get; set; }
    public string PapelClaro { get; set; } = "";
    public string PapelEscuro { get; set; } = "";
    public string Tema { get; set; } = "";
    public string PaletaAtiva { get; set; } = "";
    // Da ilha
    public string Fundo { get; set; } = "Preto";
    public string EstiloIlha { get; set; } = "Sistema";
    public bool UsarCorDoWindows { get; set; } = true;
    public string CorDaIlha { get; set; } = "";

    /// <summary>Chamar ao sair de um estilo. O Padrão tem a memória dele (EstadoAnterior), que guarda o Windows inteiro.</summary>
    internal static void Guardar(Config cfg, string estilo)
    {
        if (estilo == "Padrao") return;
        var a = cfg.Aparencia;
        cfg.CoresPorEstilo[estilo] = new CoresDoEstilo
        {
            CorDestaque = a.CorDestaque,
            CorAutomatica = a.CorAutomatica,
            Transparencia = a.Transparencia,
            CorNaBarra = a.CorNaBarra,
            CorNasJanelas = a.CorNasJanelas,
            PapelClaro = a.PapelClaro,
            PapelEscuro = a.PapelEscuro,
            Tema = a.Tema,
            PaletaAtiva = cfg.PaletaAtiva,
            Fundo = cfg.Fundo,
            EstiloIlha = cfg.EstiloIlha,
            UsarCorDoWindows = cfg.UsarCorDoWindows,
            CorDaIlha = cfg.CorDeDestaque,
        };
    }

    /// <summary>Põe de volta as cores deixadas neste estilo. Falso se é a primeira vez nele.</summary>
    internal static bool Devolver(Config cfg, string estilo)
    {
        if (!cfg.CoresPorEstilo.TryGetValue(estilo, out var c) || c.CorDestaque.Length == 0) return false;
        var a = cfg.Aparencia;
        a.CorDestaque = c.CorDestaque;
        a.CorAutomatica = c.CorAutomatica;
        a.Transparencia = c.Transparencia;
        a.CorNaBarra = c.CorNaBarra;
        a.CorNasJanelas = c.CorNasJanelas;
        // Uma imagem que a pessoa apagou dá lugar à do estilo
        if (File.Exists(c.PapelClaro)) a.PapelClaro = c.PapelClaro;
        if (File.Exists(c.PapelEscuro)) a.PapelEscuro = c.PapelEscuro;
        if (c.Tema.Length > 0) a.Tema = c.Tema;
        // Claro ou escuro continua como está, menos numa paleta, que só existe de um jeito
        if (Paletas.Obter(c.PaletaAtiva) is { } paleta)
        {
            cfg.PaletaAtiva = paleta.Id;
            a.Modo = paleta.Modo;
        }
        cfg.Fundo = c.Fundo;
        cfg.EstiloIlha = c.EstiloIlha;
        cfg.UsarCorDoWindows = c.UsarCorDoWindows;
        if (c.CorDaIlha.Length > 0) cfg.CorDeDestaque = c.CorDaIlha;
        return true;
    }
}
