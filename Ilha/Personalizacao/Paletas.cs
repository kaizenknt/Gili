using System.Windows.Media;
using Ilha.Shell;

namespace Ilha.Personalizacao;

/// <summary>
/// Um pacote de paleta: muda o Windows inteiro para um esquema de cores famoso
/// (cor de destaque, modo, papel de parede gerado, ilha, dock e barra superior).
/// </summary>
/// <param name="Fundo">Cor de fundo principal (ilha, dock, barra).</param>
/// <param name="Superficie">Fundo um pouco mais claro/escuro, para variações.</param>
/// <param name="Texto">Cor do texto.</param>
/// <param name="Acento">Cor de destaque do Windows.</param>
/// <param name="Cores">Cores vivas usadas no papel de parede.</param>
public sealed record Paleta(string Id, string Nome, string Descricao, bool Claro,
                            string Fundo, string Superficie, string Texto, string Acento, string[] Cores)
{
    public string Modo => Claro ? "Claro" : "Escuro";

    /// <summary>Texto secundário: o texto misturado com o fundo.</summary>
    public Color TextoSutil
    {
        get
        {
            var t = SistemaVisual.ParaCor(Texto);
            var f = SistemaVisual.ParaCor(Fundo);
            return Color.FromRgb((byte)(t.R * 0.62 + f.R * 0.38), (byte)(t.G * 0.62 + f.G * 0.38), (byte)(t.B * 0.62 + f.B * 0.38));
        }
    }

    /// <summary>A cena viva (e o papel de parede) desta paleta.</summary>
    internal InfoCena Cena => new("paleta-" + Id, Nome, Descricao, Acento, Modo, false, () => new CenaPaleta(this));
}

internal static class Paletas
{
    public const string PrefixoCena = "paleta-";

    // Cores tiradas das paletas oficiais de cada projeto.
    public static readonly List<Paleta> Todas = new()
    {
        new("catppuccin-mocha", "Catppuccin Mocha", "Pastel cremoso sobre um fundo escuro e aconchegante.", false,
            "#1E1E2E", "#313244", "#CDD6F4", "#CBA6F7", new[] { "#CBA6F7", "#F5C2E7", "#89B4FA", "#94E2D5", "#FAB387" }),
        new("catppuccin-latte", "Catppuccin Latte", "A versão clara do Catppuccin: leve, com cores pastel.", true,
            "#EFF1F5", "#DCE0E8", "#4C4F69", "#8839EF", new[] { "#8839EF", "#EA76CB", "#1E66F5", "#179299", "#FE640B" }),
        new("tokyo-night", "Tokyo Night", "Azuis profundos e roxos, como as luzes de Tóquio à noite.", false,
            "#1A1B26", "#24283B", "#C0CAF5", "#7AA2F7", new[] { "#7AA2F7", "#BB9AF7", "#7DCFFF", "#F7768E", "#FF9E64" }),
        new("nord", "Nord", "Inspirado no Ártico: frio, limpo e calmo.", false,
            "#2E3440", "#3B4252", "#ECEFF4", "#88C0D0", new[] { "#88C0D0", "#81A1C1", "#5E81AC", "#B48EAD", "#A3BE8C" }),
        new("dracula", "Dracula", "Roxo, rosa e ciano vibrantes sobre cinza-azulado.", false,
            "#282A36", "#44475A", "#F8F8F2", "#BD93F9", new[] { "#BD93F9", "#FF79C6", "#8BE9FD", "#50FA7B", "#FFB86C" }),
        new("gruvbox", "Gruvbox", "Tons quentes e terrosos, com cara retrô.", false,
            "#282828", "#3C3836", "#EBDBB2", "#FE8019", new[] { "#FE8019", "#FABD2F", "#B8BB26", "#8EC07C", "#D3869B" }),
        new("rose-pine", "Rosé Pine", "Rosa suave, dourado e pinho sobre um roxo bem escuro.", false,
            "#191724", "#26233A", "#E0DEF4", "#EBBCBA", new[] { "#EB6F92", "#F6C177", "#EBBCBA", "#31748F", "#9CCFD8", "#C4A7E7" }),
        new("rose-pine-dawn", "Rosé Pine Dawn", "O Rosé Pine de manhã: creme, rosa e azul-pinho.", true,
            "#FAF4ED", "#F2E9E1", "#575279", "#D7827E", new[] { "#B4637A", "#EA9D34", "#D7827E", "#286983", "#56949F", "#907AA9" }),
        new("kanagawa", "Kanagawa", "Inspirado na pintura japonesa da grande onda.", false,
            "#1F1F28", "#2A2A37", "#DCD7BA", "#7E9CD8", new[] { "#7E9CD8", "#957FB8", "#D27E99", "#7AA89F", "#E6C384" }),
        new("everforest", "Everforest", "Verdes de floresta, suaves para os olhos.", false,
            "#2D353B", "#343F44", "#D3C6AA", "#A7C080", new[] { "#A7C080", "#83C092", "#7FBBB3", "#DBBC7F", "#E67E80" }),
    };

    public static Paleta? Obter(string? id) =>
        string.IsNullOrEmpty(id) ? null : Todas.FirstOrDefault(p => p.Id == id);
}
