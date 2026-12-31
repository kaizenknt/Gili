using System.Diagnostics;
using System.Windows.Controls;

namespace Ilha.Shell;

/// <summary>Atalhos que aparecem nos menus de botão direito da ilha, do dock e das barras.</summary>
internal static class Atalhos
{
    public static void GerenciadorDeTarefas() => Abrir("taskmgr.exe");

    /// <summary>Abre a Central numa página (ex.: "jogos").</summary>
    public static void Central(string pagina = "")
    {
        if (Environment.ProcessPath is { } exe) Abrir(exe, ("--config " + pagina).Trim());
    }

    /// <summary>Menu padrão para peças sem menu próprio (fundo do dock, barras).</summary>
    public static ContextMenu MenuPadrao()
    {
        var menu = new ContextMenu();
        Adicionar(menu);
        return menu;
    }

    /// <summary>Painelzinho de jogos e desempenho, com chaves de ligar/desligar.</summary>
    public static void PainelDeJogos() => PainelRapidoWindow.Alternar();

    /// <summary>Acrescenta "Jogos e desempenho", "Gerenciador de Tarefas" e "Central" a um menu.</summary>
    public static void Adicionar(ItemsControl menu, bool comCentral = true)
    {
        Item(menu, "Jogos e desempenho", PainelDeJogos);
        Item(menu, "Gerenciador de Tarefas", GerenciadorDeTarefas);
        if (comCentral) Item(menu, "Central de Personalização", () => Central());
    }

    /// <summary>Faz um item de menu já existente abrir o painel de jogos.</summary>
    public static void PreencherJogos(MenuItem jogos)
    {
        jogos.Header = "Jogos e desempenho";
        jogos.Click += (_, _) => PainelDeJogos();
    }

    private static void Item(ItemsControl menu, string texto, Action acao)
    {
        var item = new MenuItem { Header = texto };
        item.Click += (_, _) => acao();
        menu.Items.Add(item);
    }

    private static void Abrir(string alvo, string argumentos = "")
    {
        try
        {
            Process.Start(new ProcessStartInfo(alvo, argumentos) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }
}
