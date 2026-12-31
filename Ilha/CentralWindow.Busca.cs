using System.Globalization;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Ilha.Otimizacao;
using Ilha.Personalizacao;
using Ilha.Widgets;

namespace Ilha;

/// <summary>A busca da Central: acha qualquer opção pelo nome ou pela explicação, leva até ela e a faz piscar.</summary>
public partial class CentralWindow
{
    private sealed record Achavel(string Texto, string Detalhe, string Pagina)
    {
        public string Nome { get; } = Simples(Texto);
        public string Tudo { get; } = Simples(Texto + " " + Detalhe + " " + string.Join(" ", OutrosNomes.Where(o => Simples(Texto).Contains(o.Nome)).Select(o => o.Tambem)));
    }

    /// <summary>Como as pessoas chamam algumas opções.</summary>
    private static readonly (string Nome, string Tambem)[] OutrosNomes =
    {
        ("escuro", "dark noite preto"), ("claro", "light dia branco"), ("cor de destaque", "acento cor do windows"),
        ("transparencia", "vidro blur desfoque"), ("lixeira", "limpar apagar"), ("medidor", "fps temperatura gpu desempenho"),
        ("turbo", "fps jogo game desempenho energia"), ("menu iniciar", "start"), ("animacao", "movimento efeito"),
        ("rastro", "cursor ponteiro mouse"), ("ponteiro", "cursor mouse"), ("monitor", "tela segunda dois"), ("estilo", "tema"),
        ("drivers", "placa de video nvidia amd intel atualizar"), ("sons", "som barulho"), ("atualiz", "update versao nova github"), ("otimizar", "limpar memoria ram acelerar"),
    };

    private List<Achavel>? _achaveis;

    /// <summary>Minúsculas e sem acento: "musica" acha "Música".</summary>
    private static string Simples(string texto)
    {
        var limpo = new StringBuilder(texto.Length);
        foreach (char c in texto.Normalize(NormalizationForm.FormD))
            if (CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark) limpo.Append(char.ToLowerInvariant(c));
        return limpo.ToString();
    }

    /// <summary>Lê as opções das próprias páginas, para a lista nunca ficar desatualizada. Só na primeira busca.</summary>
    private List<Achavel> Achaveis()
    {
        if (_achaveis != null) return _achaveis;
        var lista = new List<Achavel>();
        void Por(string texto, string detalhe, string pagina)
        {
            texto = texto.Replace("...", "").Trim();
            if (texto.Length is < 3 or > 70 || lista.Any(a => a.Pagina == pagina && a.Texto == texto)) return;
            lista.Add(new(texto, detalhe, pagina));
        }
        void Olhar(DependencyObject onde, string pagina)
        {
            var filhos = LogicalTreeHelper.GetChildren(onde).OfType<DependencyObject>().ToList();
            for (int i = 0; i < filhos.Count; i++)
            {
                switch (filhos[i])
                {
                    case ComboBox or Pilulas: continue;
                    case FrameworkElement { Visibility: not Visibility.Visible } e when e != PainelHorarios: continue;
                    case ContentControl { Content: string rotulo } c: Por(rotulo, c.Tag as string ?? "", pagina); continue;
                    case TextBlock t:
                        if (EhDica(t)) continue;
                        Por(t.Text, i + 1 < filhos.Count && filhos[i + 1] is TextBlock d && EhDica(d) ? d.Tag as string ?? d.Text : "", pagina);
                        continue;
                }
                Olhar(filhos[i], pagina);
            }
        }
        foreach (var (pagina, elemento) in _paginas)
        {
            string aba = Grupos.First(g => g.Paginas.Contains(pagina)).Titulo;
            if (FindName("Menu" + pagina) is RadioButton { Content: string nome }) Por(nome, aba, pagina);
            if (pagina != "Inicio") Olhar(elemento, pagina);
        }
        // Os cartões só existem depois que a página é aberta; os nomes vêm das listas
        foreach (var e in Estilos.Todos) Por(e.Nome, "Estilo. " + e.Descricao, "Estilos");
        foreach (var p in Paletas.Todas) Por(p.Nome, "Paleta de cores. " + p.Descricao, "Temas");
        foreach (var t in TemasProntos.Todos) Por(t.Nome, "Tema de cores.", "Temas");
        foreach (var r in RecursosDoWindows.Todos) Por(r.Nome, r.Descricao, "Windows");
        foreach (var w in CatalogoDeWidgets.Todos) Por(w.Nome, "Widget do dock. " + w.Descricao, "Widgets");
        foreach (var (nome, _, descricao) in Essenciais) Por(nome, "Instalar. " + descricao, "Instalar");
        return _achaveis = lista;
    }

    private bool EhDica(TextBlock t) => t.Style != null && (t.Style == TryFindResource("Dica") || t.Style == TryFindResource("Descricao"));

    /// <summary>Todas as palavras precisam aparecer. Quem começa pelo que foi digitado vem antes.</summary>
    private List<Achavel> Procurar(string texto)
    {
        var palavras = Simples(texto).Split(' ', StringSplitOptions.RemoveEmptyEntries);
        if (palavras.Length == 0) return new();
        int Nota(Achavel a) =>
            a.Nome.StartsWith(palavras[0], StringComparison.Ordinal) ? 0
            : palavras.All(a.Nome.Contains) ? 1
            : palavras.All(p => (" " + a.Tudo).Contains(" " + p)) ? 2 : 3;
        return Achaveis().Where(a => palavras.All(a.Tudo.Contains)).OrderBy(Nota).Take(14).ToList();
    }

    private void Busca_Mudou(object sender, TextChangedEventArgs e)
    {
        if (DicaBusca == null || PainelBusca == null) return; // a janela ainda está nascendo
        string texto = TxtBusca.Text.Trim();
        DicaBusca.Visibility = TxtBusca.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        PainelBusca.Visibility = texto.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        ListaBusca.Children.Clear();
        if (texto.Length == 0) return;
        var achados = Procurar(texto);
        if (achados.Count == 0)
            ListaBusca.Children.Add(new TextBlock { Text = "Nada com esse nome. Tente outra palavra.", Style = (Style)FindResource("Descricao") });
        foreach (var a in achados) ListaBusca.Children.Add(LinhaDaBusca(a));
    }

    private FrameworkElement LinhaDaBusca(Achavel a)
    {
        var (_, titulo, abas) = Grupos.First(g => g.Paginas.Contains(a.Pagina));
        string onde = abas.Length > 1 && FindName("Menu" + a.Pagina) is RadioButton { Content: string aba } ? $"{titulo} › {aba}" : titulo;
        var textos = new StackPanel();
        textos.Children.Add(new TextBlock { Text = a.Texto, FontWeight = FontWeights.SemiBold });
        if (a.Detalhe.Length > 0)
            textos.Children.Add(new TextBlock { Text = a.Detalhe, FontSize = 12, Foreground = Cor("Sutil"), TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 1, 0, 0) });
        var lugar = new TextBlock { Text = onde, FontSize = 12, Foreground = Cor("Sutil"), VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(16, 0, 0, 0) };
        DockPanel.SetDock(lugar, Dock.Right);
        var conteudo = new DockPanel();
        conteudo.Children.Add(lugar);
        conteudo.Children.Add(textos);
        var linha = new Border
        {
            Child = conteudo, Background = Cor("FundoCartao"), CornerRadius = new CornerRadius(12), Padding = new Thickness(16, 11, 16, 11),
            Margin = new Thickness(0, 0, 0, 8), Cursor = Cursors.Hand, Tag = a, Focusable = true, FocusVisualStyle = null,
        };
        linha.MouseEnter += (_, _) => linha.Background = Cor("CampoSobre");
        linha.MouseLeave += (_, _) => { if (!linha.IsKeyboardFocused) linha.Background = Cor("FundoCartao"); };
        linha.GotKeyboardFocus += (_, _) => { linha.Background = Cor("CampoSobre"); linha.BringIntoView(); };
        linha.LostKeyboardFocus += (_, _) => linha.Background = Cor("FundoCartao");
        linha.MouseLeftButtonUp += (_, _) => IrAteA(a);
        linha.KeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter) { IrAteA(a); e.Handled = true; }
            else if (e.Key is Key.Down or Key.Up)
            {
                int i = ListaBusca.Children.IndexOf(linha) + (e.Key == Key.Down ? 1 : -1);
                if (i < 0) TxtBusca.Focus();
                else if (i < ListaBusca.Children.Count) ListaBusca.Children[i].Focus();
                e.Handled = true;
            }
        };
        return linha;
    }

    private void Busca_Tecla(object sender, KeyEventArgs e)
    {
        if (e.Key == Key.Escape) TxtBusca.Clear();
        else if (e.Key == Key.Enter && ListaBusca.Children.OfType<Border>().FirstOrDefault()?.Tag is Achavel a) IrAteA(a);
        else if (e.Key == Key.Down && ListaBusca.Children.Count > 0) ListaBusca.Children[0].Focus();
        else return;
        e.Handled = true;
    }

    protected override void OnPreviewKeyDown(KeyEventArgs e)
    {
        base.OnPreviewKeyDown(e);
        if (e.Key == Key.F && Keyboard.Modifiers == ModifierKeys.Control)
        {
            TxtBusca.Focus();
            TxtBusca.SelectAll();
            e.Handled = true;
        }
        else if (e.Key == Key.Escape && PainelBusca.Visibility == Visibility.Visible) TxtBusca.Clear();
    }

    private void IrAteA(Achavel a)
    {
        TxtBusca.Clear();
        IrPara(a.Pagina);
        // Só depois de a página estar montada na tela dá para achar a opção dentro dela
        Dispatcher.BeginInvoke(DispatcherPriority.ContextIdle, () =>
        {
            if (AcharTexto(_paginas[a.Pagina], a.Texto) is not { } achado) return;
            var linha = LinhaDe(achado);
            linha.BringIntoView(new Rect(0, -90, Math.Max(1, linha.ActualWidth), linha.ActualHeight + 180)); // com folga em volta
            var piscar = new DoubleAnimation(1, 0.25, TimeSpan.FromMilliseconds(260)) { AutoReverse = true, RepeatBehavior = new RepeatBehavior(3), FillBehavior = FillBehavior.Stop };
            linha.BeginAnimation(OpacityProperty, piscar);
        });
    }

    private static FrameworkElement? AcharTexto(DependencyObject onde, string texto)
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(onde); i++)
        {
            var filho = VisualTreeHelper.GetChild(onde, i);
            if (filho is TextBlock t && t.IsVisible && t.Text.Replace("...", "").Trim() == texto) return t;
            if (AcharTexto(filho, texto) is { } achado) return achado;
        }
        return null;
    }

    /// <summary>A linha inteira da opção (com a chave ou a caixa do lado), e não só o nome dela.</summary>
    private FrameworkElement LinhaDe(FrameworkElement e)
    {
        for (DependencyObject? p = e; p != null && p != Paginas; p = VisualTreeHelper.GetParent(p))
            if (p is CheckBox or RadioButton or Button or DockPanel or Border { Width: LarguraDoCartao }) return (FrameworkElement)p;
        return e;
    }
}
