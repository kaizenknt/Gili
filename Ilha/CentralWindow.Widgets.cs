using System.Windows;
using System.Windows.Controls;
using Ilha.Widgets;

namespace Ilha;

/// <summary>Página "Widgets" da Central: o que está no dock e o catálogo para adicionar.</summary>
public partial class CentralWindow
{
    /// <summary>O arquivo como esta janela o viu pela última vez.</summary>
    private Config _visto = Config.Carregar();

    /// <summary>
    /// A ilha também muda a configuração (botão direito, painel de jogos, dock). O que ela mudou e aqui ninguém mexeu
    /// vale; o que foi mudado aqui, ganha. Assim uma não desfaz a outra.
    /// </summary>
    private void JuntarComODisco()
    {
        var disco = Config.Carregar();
        // Listas que só o dock conhece
        _cfg.DockWidgets = disco.DockWidgets;
        _cfg.DockFixados = disco.DockFixados;
        _cfg.IniciarFixados = disco.IniciarFixados;
        _cfg.IlhaApps = disco.IlhaApps;
        _cfg.PainelBlocos = disco.PainelBlocos;
        _cfg.PainelAtalhos = disco.PainelAtalhos;
        Juntar(_cfg, _visto, disco);
        Juntar(_cfg.Aparencia, _visto.Aparencia, disco.Aparencia);
        _visto = disco;
    }

    private static void Juntar(object aqui, object antes, object disco)
    {
        foreach (var p in aqui.GetType().GetProperties())
        {
            if (!p.CanWrite || !p.CanRead) continue;
            if (p.PropertyType != typeof(string) && p.PropertyType != typeof(bool) && p.PropertyType != typeof(int) && p.PropertyType != typeof(double)) continue;
            if (Equals(p.GetValue(aqui), p.GetValue(antes))) p.SetValue(aqui, p.GetValue(disco));
        }
    }

    private void SalvarConfig()
    {
        try { JuntarComODisco(); }
        catch (Exception ex) { Registro.Erro(ex); }
        _cfg.Salvar();
        _visto = Config.Carregar();
    }

    /// <summary>Ao voltar para esta janela: mostra o que foi mudado por fora, se não há nada esperando para aplicar.</summary>
    private void AoVoltarParaCa()
    {
        if (_haMudancas || _haMudancasDeRecursos || !BtnAplicar.IsEnabled) return;
        try
        {
            JuntarComODisco();
            MostrarNaTela();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void MudarWidgetsDoDock(Action<List<WidgetDock>> mudanca)
    {
        try
        {
            var cfg = Config.Carregar();
            cfg.DockWidgetsIniciado = true;
            mudanca(cfg.DockWidgets);
            cfg.Salvar(); // a ilha percebe o arquivo e o dock se refaz
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui mudar os widgets: " + ex.Message);
        }
        MontarWidgetsAtuais();
    }

    private void MontarPaginaWidgets()
    {
        try
        {
            MontarWidgetsAtuais();
            MontarCatalogoDeWidgets();
            // Se os widgets mudaram pelo próprio dock, a lista se atualiza ao voltar para esta página
            PaginaWidgets.IsVisibleChanged += (_, _) => { if (PaginaWidgets.IsVisible) MontarWidgetsAtuais(); };
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private void MontarWidgetsAtuais()
    {
        ListaWidgetsAtuais.Children.Clear();
        var atuais = Config.Carregar().DockWidgets;
        if (atuais.Count == 0)
        {
            ListaWidgetsAtuais.Children.Add(new TextBlock { Text = "Nenhum widget no dock. Adicione pelo catálogo abaixo.", Style = (Style)FindResource("Dica") });
            return;
        }

        for (int i = 0; i < atuais.Count; i++)
        {
            int indice = i;
            var dados = atuais[i];
            string nome = CatalogoDeWidgets.Obter(dados.Tipo)?.Nome ?? NomeDoPrograma(dados.Tipo);
            if (dados.Outros.Count > 0) nome += $" e mais {dados.Outros.Count}"; // uma pilha
            var linha = new DockPanel { Margin = new Thickness(0, 0, 0, 8) };

            var remover = BotaoPequeno("✕", () => MudarWidgetsDoDock(l => { if (indice < l.Count) l.RemoveAt(indice); }));
            var descer = BotaoPequeno("↓", () => MudarWidgetsDoDock(l => { if (indice + 1 < l.Count) (l[indice], l[indice + 1]) = (l[indice + 1], l[indice]); }));
            var subir = BotaoPequeno("↑", () => MudarWidgetsDoDock(l => { if (indice > 0 && indice < l.Count) (l[indice], l[indice - 1]) = (l[indice - 1], l[indice]); }));
            remover.ToolTip = "Tirar do dock";
            subir.IsEnabled = i > 0;
            descer.IsEnabled = i < atuais.Count - 1;

            var lado = Escolha(new[] { ("Antes", "À esquerda dos apps"), ("Depois", "À direita dos apps"),
                                      ("Solto", "Solto na tela") }, dados.Lado.StartsWith("Canto") ? "Solto" : dados.Lado, 184,
                valor => MudarWidgetsDoDock(l => { if (indice < l.Count) l[indice].Lado = valor; }));
            var tamanho = Escolha(new[] { ("P", "Pequeno"), ("M", "Médio"), ("G", "Grande"), ("X", "Bloco grande") }, dados.Tamanho, 126,
                valor => MudarWidgetsDoDock(l => { if (indice < l.Count) l[indice].Tamanho = valor; }));

            foreach (var controle in new FrameworkElement[] { remover, descer, subir, lado, tamanho })
            {
                DockPanel.SetDock(controle, Dock.Right);
                controle.Margin = new Thickness(8, 0, 0, 0);
                controle.VerticalAlignment = VerticalAlignment.Center;
                linha.Children.Add(controle);
            }
            linha.Children.Add(new TextBlock { Text = nome, VerticalAlignment = VerticalAlignment.Center, FontWeight = FontWeights.SemiBold });
            ListaWidgetsAtuais.Children.Add(linha);
        }
    }

    /// <summary>"app:C:\...\programa.exe|1": um ícone de perto do relógio que foi posto no dock.</summary>
    private static string NomeDoPrograma(string tipo)
    {
        if (!tipo.StartsWith("app:")) return tipo;
        int fim = tipo.LastIndexOf('|');
        string caminho = tipo[4..(fim < 4 ? tipo.Length : fim)];
        if (!caminho.StartsWith("shell:")) return System.IO.Path.GetFileNameWithoutExtension(caminho);
        string id = caminho[(caminho.LastIndexOf('\\') + 1)..];
        return id.Split('_')[0];
    }

    private void MontarCatalogoDeWidgets()
    {
        CatalogoWidgets.Children.Clear();
        foreach (var grupo in CatalogoDeWidgets.Todos.GroupBy(t => t.Grupo))
        {
            var itens = new StackPanel();
            itens.Children.Add(new TextBlock { Text = grupo.Key, Style = (Style)FindResource("Secao"), Margin = new Thickness(0, 0, 0, 10) });
            var botoes = new WrapPanel();
            foreach (var tipo in grupo)
            {
                var adicionar = BotaoPequeno("", () =>
                {
                    MudarWidgetsDoDock(l => l.Add(new WidgetDock { Tipo = tipo.Id, Tamanho = tipo.TamanhoPadrao, Lado = "Depois" }));
                    Status($"\"{tipo.Nome}\" adicionado ao dock.");
                });
                var dentro = new StackPanel { Orientation = Orientation.Horizontal };
                dentro.Children.Add(new TextBlock { Text = "\uE710", FontFamily = (System.Windows.Media.FontFamily)FindResource("Icones"), FontSize = 10, Foreground = Cor("Sutil"), VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 1, 8, 0) });
                dentro.Children.Add(new TextBlock { Text = tipo.Nome });
                adicionar.Content = dentro;
                adicionar.ToolTip = tipo.Descricao;
                adicionar.Margin = new Thickness(0, 0, 8, 8);
                botoes.Children.Add(adicionar);
            }
            itens.Children.Add(botoes);
            CatalogoWidgets.Children.Add(new Border { Style = (Style)FindResource("Cartao"), Child = itens });
        }
    }

    private Button BotaoPequeno(string texto, Action acao)
    {
        var botao = new Button { Content = texto, Style = (Style)FindResource("Botao"), Padding = new Thickness(12, 5, 12, 5) };
        botao.Click += (_, _) => acao();
        return botao;
    }

    /// <summary>Caixa de escolha que avisa quando o usuário troca (não quando o código preenche).</summary>
    private static ComboBox Escolha((string Valor, string Nome)[] opcoes, string atual, double largura, Action<string> aoMudar)
    {
        var caixa = new ComboBox { Width = largura };
        foreach (var (valor, nome) in opcoes)
        {
            var item = new ComboBoxItem { Content = nome, Tag = valor };
            caixa.Items.Add(item);
            if (valor == atual) caixa.SelectedItem = item;
        }
        caixa.SelectionChanged += (_, _) =>
        {
            if (caixa.SelectedItem is ComboBoxItem { Tag: string valor } && valor != atual) aoMudar(valor);
        };
        return caixa;
    }
}
