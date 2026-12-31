using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;

namespace Ilha;

/// <summary>A cara da Central: cores, navegação, página inicial, miniaturas e o aviso de mudanças.</summary>
public partial class CentralWindow
{
    // =====================================================================
    // Cores: seguem o claro/escuro e a cor de destaque do Windows
    // =====================================================================

    private Brush Cor(string nome) => (Brush)Resources[nome];

    private static SolidColorBrush Pincel(string hex)
    {
        var pincel = new SolidColorBrush(SistemaVisual.ParaCor(hex));
        pincel.Freeze();
        return pincel;
    }

    private void AplicarCores()
    {
        bool claro = SistemaVisual.ModoClaroAtivo;
        var acento = SistemaVisual.LerCorDestaque() ?? SistemaVisual.ParaCor(_cfg.Aparencia.CorDestaque);
        (string Nome, string Escuro, string Claro)[] cores =
        {
            ("Fundo", "#17171A", "#F5F5F8"), ("Lateral", "#1C1C20", "#ECECF1"), ("FundoCartao", "#222227", "#FFFFFF"),
            ("Campo", "#2C2C33", "#EBEBF0"), ("CampoSobre", "#3B3B44", "#D5D5DE"),
            ("Contorno", "#26262C", "#ECECF1"), ("Realce", "#4A4A55", "#FFFFFF"), ("Texto", "#F3F3F6", "#1B1B1F"), ("Sutil", "#9A9AA6", "#666672"),
        };
        foreach (var (nome, escura, clara) in cores) Resources[nome] = Pincel(claro ? clara : escura);
        // Uma cor de destaque quase igual ao fundo sumiria nos botões
        double brilho = (0.299 * acento.R + 0.587 * acento.G + 0.114 * acento.B) / 255;
        if (claro && brilho > 0.82) acento = SistemaVisual.Tom(acento, -0.4);
        if (!claro && brilho < 0.12) acento = SistemaVisual.Tom(acento, 0.4);
        brilho = (0.299 * acento.R + 0.587 * acento.G + 0.114 * acento.B) / 255;
        Resources["Acento"] = Pincel(SistemaVisual.ParaHex(acento));
        Resources["AcentoSuave"] = Pincel($"#{(claro ? "22" : "30")}{acento.R:X2}{acento.G:X2}{acento.B:X2}");
        // A mesma cor, com mais vida: para o que está ligado ou escolhido
        Resources["AcentoVivo"] = Fixa(new LinearGradientBrush(SistemaVisual.Tom(acento, 0.05), SistemaVisual.Tom(acento, -0.04), 55));
        Resources["Aura"] = Fixa(new RadialGradientBrush(Color.FromArgb((byte)(claro ? 0x10 : 0x18), acento.R, acento.G, acento.B), Color.FromArgb(0, acento.R, acento.G, acento.B))
        {
            Center = new Point(0.82, -0.08), GradientOrigin = new Point(0.82, -0.08), RadiusX = 0.75, RadiusY = 0.62,
        });
        Resources["NoAcento"] = brilho > 0.68 ? Pincel("#1B1B1F") : Brushes.White;
    }

    /// <summary>Depois de mudar cores ou estilo: a própria Central acompanha.</summary>
    private void AtualizarVisual()
    {
        AplicarCores();
        MontarTemas();
        MontarPaletas();
        MontarEstilos();
        MontarEssenciais();
        AtualizarAtalhos();
    }

    // =====================================================================
    // Navegação: sete itens na lateral, cada um com as suas abas
    // =====================================================================

    private static readonly (string Grupo, string Titulo, string[] Paginas)[] Grupos =
    {
        ("Inicio", "Início", new[] { "Inicio" }),
        ("Aparencia", "Aparência", new[] { "Estilos", "Temas", "MeusTemas", "Cores", "Papel", "PapelVivo" }),
        ("Ilha", "Ilha dinâmica", new[] { "Ilha", "IlhaConteudo", "IlhaUso" }),
        ("Barra", "Barra e dock", new[] { "Barra", "Iniciar", "Widgets", "Janelas" }),
        ("Mouse", "Mouse e ícones", new[] { "CursorSons", "AreaTrabalho" }),
        ("Desempenho", "Desempenho", new[] { "Otimizacao", "Jogos", "Instalar" }),
        ("Sistema", "Windows", new[] { "Windows", "AoLigar", "AppsRemovidos", "Drivers", "Atualizacoes" }),
    };
    private readonly Dictionary<string, string> _ultimaAba = new();
    private bool _navegando;

    private void Grupo_Checked(object sender, RoutedEventArgs e)
    {
        if (_navegando || sender is not RadioButton { Tag: string grupo }) return;
        string pagina = _ultimaAba.TryGetValue(grupo, out var ultima) ? ultima : Grupos.First(g => g.Grupo == grupo).Paginas[0];
        IrPara(pagina);
    }

    private void Menu_Checked(object sender, RoutedEventArgs e)
    {
        if (!_navegando && sender is RadioButton { Tag: string pagina }) IrPara(pagina);
    }

    private void IrPara(string pagina)
    {
        if (_paginas == null) return;
        var (grupo, titulo, abas) = Grupos.First(g => g.Paginas.Contains(pagina));
        bool outroGrupo = TxtTitulo.Text != titulo;
        _ultimaAba[grupo] = pagina;
        _navegando = true;
        try
        {
            if (FindName("Grupo" + grupo) is RadioButton item) item.IsChecked = true;
            if (FindName("Menu" + pagina) is RadioButton aba) aba.IsChecked = true;
        }
        finally { _navegando = false; }

        MontarNaPrimeiraVisita(pagina);
        TxtTitulo.Text = titulo;
        foreach (var g in Grupos)
            if (FindName("Abas" + g.Grupo) is UIElement lista)
                lista.Visibility = g.Grupo == grupo && abas.Length > 1 ? Visibility.Visible : Visibility.Collapsed;
        foreach (var (chave, elemento) in _paginas)
            elemento.Visibility = chave == pagina ? Visibility.Visible : Visibility.Collapsed;
        if (pagina == "Inicio") AtualizarAtalhos();
        DicaDaPagina.ToolTip = _dicas.GetValueOrDefault(pagina);
        DicaDaPagina.Visibility = DicaDaPagina.ToolTip == null ? Visibility.Collapsed : Visibility.Visible;
        Rolagem.ScrollToTop();
        Entrou(pagina, outroGrupo);
    }

    /// <summary>A explicação de cada página, que aparece no "i" ao lado do título.</summary>
    private readonly Dictionary<string, string> _dicas = new();

    /// <summary>
    /// As explicações saem da frente: a da página vai para o "i" do título, e a de cada linha para um "i" ao lado do nome.
    /// O texto continua inteiro no Tag, que é onde a busca lê.
    /// </summary>
    private void Enxugar(DependencyObject onde)
    {
        foreach (var filho in LogicalTreeHelper.GetChildren(onde).OfType<DependencyObject>().ToList())
        {
            if (filho is TextBlock { Name: "" } geral && geral.Style == FindResource("Descricao") && _paginas.FirstOrDefault(p => p.Value == onde).Key is { } pagina)
            {
                _dicas[pagina] = geral.Text;
                geral.Visibility = Visibility.Collapsed;
            }
            else if (filho is StackPanel { Children: [TextBlock, TextBlock { Name: "", Tag: null } dica] } par && par.Parent is DockPanel && dica.Style == FindResource("Dica"))
            {
                par.Orientation = Orientation.Horizontal;
                par.HorizontalAlignment = HorizontalAlignment.Left;
                par.Background = Brushes.Transparent; // o mouse vale também entre as letras
                par.ToolTip = dica.Tag = dica.Text;
                ToolTipService.SetInitialShowDelay(par, 250);
                dica.Text = "\uE946";
                dica.FontFamily = (FontFamily)FindResource("Icones");
                dica.Opacity = 0.75;
                dica.Margin = new Thickness(8, 1, 0, 0);
                dica.VerticalAlignment = VerticalAlignment.Center;
            }
            else Enxugar(filho);
        }
    }

    private readonly HashSet<string> _visitadas = new();

    /// <summary>Cartões e listas só existem para as páginas que a pessoa abriu: menos memória e abertura mais rápida.</summary>
    private void MontarNaPrimeiraVisita(string pagina)
    {
        if (!_visitadas.Add(pagina)) return;
        switch (pagina)
        {
            case "Estilos": MontarEstilos(); break;
            case "Temas": MontarTemas(); MontarPaletas(); break;
            case "MeusTemas": MontarTemas(); break;
            case "Instalar": MontarEssenciais(); break;
            // As três se aplicam juntas: abrir uma lê todas, uma vez só
            case "Windows" or "AoLigar" or "AppsRemovidos":
                if (_caixasDeRecursos.Count == 0) MontarPaginaWindows();
                break;
            case "Drivers": MontarDrivers(); break;
            case "Atualizacoes": MontarAtualizacoes(); break;
            case "Widgets": MontarPaginaWidgets(); break;
        }
    }

    private bool _aliviando;

    /// <summary>Um segundo depois de abrir, ou de ir para outra janela, devolve ao Windows o que só serviu para montar a tela.</summary>
    private async void AliviarMemoria()
    {
        if (_aliviando) return;
        _aliviando = true;
        await Task.Delay(1000);
        _aliviando = false;
        GC.Collect(2, GCCollectionMode.Aggressive, true, true);
        SetProcessWorkingSetSize(new IntPtr(-1), new IntPtr(-1), new IntPtr(-1));
    }

    [System.Runtime.InteropServices.DllImport("kernel32.dll")]
    private static extern bool SetProcessWorkingSetSize(IntPtr processo, IntPtr minimo, IntPtr maximo);

    // =====================================================================
    // Botões da janela
    // =====================================================================

    /// <summary>A Central já estava aberta e a ilha pediu uma página: vai até ela, sem abrir outra janela.</summary>
    private nint OuvirAIlha(nint janela, int mensagem, nint w, nint l, ref bool tratada)
    {
        const int WM_COPYDATA = 0x004A;
        if (mensagem != WM_COPYDATA || l == 0) return 0;
        // COPYDATASTRUCT: número, tamanho em bytes e texto
        if (System.Runtime.InteropServices.Marshal.ReadIntPtr(l) != 0x494C) return 0;
        int bytes = System.Runtime.InteropServices.Marshal.ReadInt32(l, nint.Size);
        nint texto = System.Runtime.InteropServices.Marshal.ReadIntPtr(l, nint.Size * 2);
        if (texto == 0 || bytes is <= 0 or > 128) return 0;
        string pagina = System.Runtime.InteropServices.Marshal.PtrToStringUni(texto, bytes / 2);
        if (_paginas?.Keys.FirstOrDefault(p => p.Equals(pagina, StringComparison.OrdinalIgnoreCase)) is { } achada)
            Dispatcher.InvokeAsync(() => IrPara(achada));
        tratada = true;
        return 1;
    }

    private void PrepararJanela()
    {
        SourceInitialized += (_, _) =>
        {
            int redondo = 2; // cantos redondos do Windows 11
            nint eu = new WindowInteropHelper(this).Handle;
            _ = DwmSetWindowAttribute(eu, 33, ref redondo, sizeof(int));
            HwndSource.FromHwnd(eu)?.AddHook(OuvirAIlha);
        };
        // Maximizada, a janela passa um pouco da borda da tela; esta folga traz o conteúdo de volta
        StateChanged += (_, _) => Raiz.Margin = new Thickness(WindowState == WindowState.Maximized ? 7 : 0);
    }

    private void Minimizar_Click(object sender, RoutedEventArgs e) => SystemCommands.MinimizeWindow(this);

    private void Maximizar_Click(object sender, RoutedEventArgs e)
    {
        if (WindowState == WindowState.Maximized) SystemCommands.RestoreWindow(this);
        else SystemCommands.MaximizeWindow(this);
    }

    private void Fechar_Click(object sender, RoutedEventArgs e) => Close();

    [System.Runtime.InteropServices.DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int atributo, ref int valor, int tamanho);

    // =====================================================================
    // Página inicial
    // =====================================================================

    private void AtualizarAtalhos()
    {
        AtalhoIlha.IsChecked = _cfg.Ativada;
        AtalhoEscuro.IsChecked = !SistemaVisual.ModoClaroAtivo;
        AtalhoLeve.IsChecked = _cfg.ModoLeve;
        AtalhoJogo.IsChecked = _cfg.ModoJogoAuto;
    }

    /// <summary>Os botões da página inicial valem na hora, sem precisar de Aplicar.</summary>
    private async void Atalho_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not ToggleButton botao) return;
        bool ligado = botao.IsChecked == true;
        _mostrando = true; // mexer nas chaves das outras páginas aqui não conta como mudança a aplicar
        try
        {
            if (botao == AtalhoIlha) _cfg.Ativada = (ChkAtivada.IsChecked = ligado) == true;
            else if (botao == AtalhoLeve) _cfg.ModoLeve = (ChkModoLeve.IsChecked = ligado) == true;
            else if (botao == AtalhoJogo) _cfg.ModoJogoAuto = (ChkModoJogoAuto.IsChecked = ligado) == true;
            else if (botao == AtalhoEscuro)
            {
                _cfg.Aparencia.Modo = ligado ? "Escuro" : "Claro";
                (ligado ? RbEscuro : RbClaro).IsChecked = true;
            }
        }
        finally { _mostrando = false; }

        try
        {
            SalvarConfig();
            if (botao == AtalhoEscuro)
            {
                var aparencia = _cfg.Aparencia;
                await Task.Run(() => SistemaVisual.AplicarModo(aparencia, !ligado));
                AtualizarVisual();
            }
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui mudar: " + ex.Message);
        }
    }

    private void TrocarEstilo_Click(object sender, RoutedEventArgs e) => IrPara("Estilos");

    private async void VoltarPadrao_Click(object sender, RoutedEventArgs e)
    {
        BtnVoltarPadrao.IsEnabled = false;
        try { await AtivarEstiloAsync(Estilos.Obter("Padrao")); }
        finally { BtnVoltarPadrao.IsEnabled = true; }
    }

    private void MontarInicio(Estilo ativo)
    {
        TxtEstiloAtivo.Text = ativo.Nome;
        TxtDescricaoAtivo.Text = ativo.Descricao;
        TxtDicaEstilo.Text = ativo.Dica;
        CartaoComoUsar.Visibility = ativo.Id != "Padrao" && ativo.Dica.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        BtnVoltarPadrao.Content = ativo.Id == "Padrao" ? "Restaurar" : "Voltar ao Padrão";
        BtnVoltarPadrao.Visibility = ativo.Id != "Padrao" || EstadoAnterior.TemRestos(_cfg) ? Visibility.Visible : Visibility.Collapsed;
        MiniaturaAtiva.Child = Miniatura(ativo, 168, new CornerRadius(12));
    }

    // =====================================================================
    // Miniatura de um estilo: um desenho da tela com as peças que ele tem
    // =====================================================================

    private static Border Miniatura(Estilo estilo, double altura, CornerRadius cantos)
    {
        var visual = estilo.Visual;
        bool Tem(string peca) => estilo.Componentes.Contains(peca);
        bool claro = visual?.Modo == "Claro";
        var acento = Pincel(visual?.Acento ?? "#0A84FF");
        var tela = new Grid { ClipToBounds = true };

        Border Peca(double largura, double alturaDaPeca, double raio, Brush cor, HorizontalAlignment h, VerticalAlignment v, Thickness margem) => new()
        {
            Width = largura, Height = alturaDaPeca, CornerRadius = new CornerRadius(raio), Background = cor,
            HorizontalAlignment = h, VerticalAlignment = v, Margin = margem,
        };

        // Janelas
        double raioDaJanela = visual?.JanelaQuadrada == true ? 0 : 5;
        Border Janela(double largura, double alturaDaJanela, bool emUso)
        {
            var corpo = new DockPanel { LastChildFill = true };
            string titulo = (emUso ? visual?.JanelaTitulo : visual?.JanelaTituloInativo ?? visual?.JanelaTitulo) ?? (claro ? "#F0F0F3" : "#34343B");
            var barra = new Border { Height = 9, Background = Pincel(titulo), CornerRadius = new CornerRadius(raioDaJanela, raioDaJanela, 0, 0) };
            DockPanel.SetDock(barra, Dock.Top);
            corpo.Children.Add(barra);
            var linhas = new StackPanel { Margin = new Thickness(7, 7, 7, 0) };
            foreach (var (tamanho, cor) in new[] { (0.45, (Brush)acento), (0.8, Pincel(claro ? "#D9D9E0" : "#4A4A54")), (0.62, Pincel(claro ? "#D9D9E0" : "#4A4A54")) })
                linhas.Children.Add(new Border { Height = 4, CornerRadius = new CornerRadius(2), Background = cor, Width = (largura - 14) * tamanho, HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 0, 0, 5) });
            corpo.Children.Add(linhas);
            return new Border
            {
                Width = largura, Height = alturaDaJanela, CornerRadius = new CornerRadius(raioDaJanela),
                Background = Pincel(visual?.JanelaFundo ?? (claro ? "#FBFBFD" : "#26262C")), Child = corpo,
            };
        }

        double k = altura / 128;
        if (Tem("Cartoes"))
        {
            var cartoes = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            foreach (var hex in visual?.Papel ?? estilo.Gradiente)
                cartoes.Children.Add(new Border { Width = 44 * k, Height = 58 * k, CornerRadius = new CornerRadius(7), Margin = new Thickness(5, 0, 5, 0), Background = new SolidColorBrush(SistemaVisual.Tom(SistemaVisual.ParaCor(hex), 0.28)) });
            tela.Children.Add(cartoes);
        }
        else if (Tem("Mosaico"))
        {
            var lado = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 10, 0, 0) };
            var esquerda = Janela(96 * k, 84 * k, true);
            esquerda.Margin = new Thickness(0, 0, 5, 0);
            lado.Children.Add(esquerda);
            lado.Children.Add(Janela(96 * k, 84 * k, false));
            tela.Children.Add(lado);
        }
        else
        {
            var janela = Janela(112 * k, 62 * k, true);
            janela.HorizontalAlignment = HorizontalAlignment.Center;
            janela.VerticalAlignment = VerticalAlignment.Center;
            janela.Margin = new Thickness(Tem("DockEsquerda") ? 18 : 0, 6, 0, 0);
            tela.Children.Add(janela);
        }

        // Barra de cima e ilha
        bool barraEmCima = Tem("BarraSuperior");
        if (barraEmCima)
            tela.Children.Add(new Border { Height = 8, VerticalAlignment = VerticalAlignment.Top, Background = Pincel(visual?.BarraCor ?? (claro ? "#D9F5F5F7" : "#CC161618")) });
        tela.Children.Add(Peca(38, 10, 5, Brushes.Black, HorizontalAlignment.Center, VerticalAlignment.Top, new Thickness(0, barraEmCima ? 12 : 6, 0, 0)));

        // Dock ou barra de tarefas
        if (Tem("Dock") || Tem("DockEsquerda") || Tem("DockOculto"))
        {
            bool emPe = Tem("DockEsquerda");
            var icones = new StackPanel { Orientation = emPe ? Orientation.Vertical : Orientation.Horizontal, Margin = new Thickness(4) };
            foreach (var hex in new[] { visual?.Acento ?? "#0A84FF", "#FF9F0A", "#30D158", "#BF5AF2", "#8E8E93" })
                icones.Children.Add(new Border { Width = 9, Height = 9, CornerRadius = new CornerRadius(Math.Min(3, (visual?.DockRaio ?? 20) / 5)), Margin = new Thickness(2), Background = Pincel(hex) });
            tela.Children.Add(new Border
            {
                Background = Pincel(visual?.DockCor ?? (claro ? "#D0FFFFFF" : "#B01C1C20")), CornerRadius = new CornerRadius(Math.Min(9, (visual?.DockRaio ?? 20) / 2)),
                HorizontalAlignment = emPe ? HorizontalAlignment.Left : HorizontalAlignment.Center,
                VerticalAlignment = emPe ? VerticalAlignment.Center : VerticalAlignment.Bottom,
                Margin = emPe ? new Thickness(6, 8, 0, 0) : new Thickness(0, 0, 0, Tem("DockOculto") ? -10 : 6), Child = icones,
            });
        }
        else if (estilo.Id == "Ilhas")
        {
            var ilhas = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(0, 0, 0, 6) };
            foreach (var largura in new[] { 18.0, 30, 64, 32, 20 })
                ilhas.Children.Add(new Border { Width = largura, Height = 13, CornerRadius = new CornerRadius(6.5), Background = Pincel("#C81C1C20"), Margin = new Thickness(2, 0, 2, 0) });
            tela.Children.Add(ilhas);
        }
        else if (estilo.Id == "Console")
        {
            var fileira = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(8, 0, 0, 6) };
            foreach (var (lado, hex) in new[] { (18.0, "#5BC0BE"), (13, "#FF9F0A"), (13, "#BF5AF2"), (13, "#30D158") })
                fileira.Children.Add(new Border { Width = lado, Height = lado, CornerRadius = new CornerRadius(3), Background = Pincel(hex), Margin = new Thickness(0, 0, 4, 0), VerticalAlignment = VerticalAlignment.Center });
            tela.Children.Add(fileira);
        }
        else if (estilo.Id is "Padrao" or "Painel" || Tem("BarraClassica") || Tem("BarraSete"))
        {
            string cor = estilo.Id switch { "Retro" => "#C0C0C0", "XP" => "#245EDC", "Sete" => "#B0305070", "Oito" => "#E0101014", "Dez" => "#F0101014", _ => claro ? "#E6F3F3F6" : "#E61C1C20" };
            var barra = new Grid { Height = 13, VerticalAlignment = VerticalAlignment.Bottom, Background = Pincel(cor) };
            bool aEsquerda = estilo.Id is "Retro" or "XP" or "Sete" or "Oito" or "Dez";
            var botoes = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = aEsquerda ? HorizontalAlignment.Left : HorizontalAlignment.Center, Margin = new Thickness(4, 0, 4, 0) };
            botoes.Children.Add(new Border { Width = estilo.Id == "XP" ? 24 : 8, Height = 8, CornerRadius = new CornerRadius(estilo.Id switch { "Sete" => 4, "Retro" => 0, _ => 2 }), Background = Pincel(estilo.Id switch { "XP" => "#3DA639", "Retro" => "#008080", _ => visual?.Acento ?? "#0A84FF" }), Margin = new Thickness(0, 0, 4, 0) });
            for (int i = 0; i < 3; i++)
                botoes.Children.Add(new Border { Width = 7, Height = 7, CornerRadius = new CornerRadius(aEsquerda ? 0 : 2), Background = Pincel("#808E8E98"), Margin = new Thickness(0, 0, 4, 0) });
            barra.Children.Add(botoes);
            tela.Children.Add(barra);
        }
        if (Tem("PainelLateral"))
            tela.Children.Add(Peca(34 * k, 84 * k, 7, Pincel("#B01C1C20"), HorizontalAlignment.Right, VerticalAlignment.Center, new Thickness(0, 0, 7, 0)));

        var moldura = new Border { Height = altura, CornerRadius = cantos, Background = GeradorDePapel.Pincel(visual?.Papel ?? estilo.Gradiente), Child = tela };
        // O conteúdo respeita os cantos redondos
        moldura.SizeChanged += (_, e) => tela.Clip = Redondo(e.NewSize, cantos);
        return moldura;
    }

    private static Geometry Redondo(Size s, CornerRadius c)
    {
        var g = new StreamGeometry();
        using (var d = g.Open())
        {
            Size R(double r) => new(r, r);
            d.BeginFigure(new Point(c.TopLeft, 0), true, true);
            d.LineTo(new Point(s.Width - c.TopRight, 0), false, false);
            d.ArcTo(new Point(s.Width, c.TopRight), R(c.TopRight), 0, false, SweepDirection.Clockwise, false, false);
            d.LineTo(new Point(s.Width, s.Height - c.BottomRight), false, false);
            d.ArcTo(new Point(s.Width - c.BottomRight, s.Height), R(c.BottomRight), 0, false, SweepDirection.Clockwise, false, false);
            d.LineTo(new Point(c.BottomLeft, s.Height), false, false);
            d.ArcTo(new Point(0, s.Height - c.BottomLeft), R(c.BottomLeft), 0, false, SweepDirection.Clockwise, false, false);
            d.LineTo(new Point(0, c.TopLeft), false, false);
            d.ArcTo(new Point(c.TopLeft, 0), R(c.TopLeft), 0, false, SweepDirection.Clockwise, false, false);
        }
        g.Freeze();
        return g;
    }

    // =====================================================================
    // Cartões (estilos, temas, paletas, apps)
    // =====================================================================

    private const double LarguraDoCartao = 246;

    private Border CartaoDeImagem(UIElement imagem, UIElement corpo, bool ativo)
    {
        var conteudo = new StackPanel();
        conteudo.Children.Add(imagem);
        conteudo.Children.Add(corpo);
        var cartao = new Border
        {
            Width = LarguraDoCartao,
            Margin = new Thickness(0, 0, 14, 14),
            CornerRadius = new CornerRadius(16),
            Background = Cor("FundoCartao"),
            BorderThickness = new Thickness(2),
            BorderBrush = ativo ? Cor("Acento") : Brushes.Transparent,
            VerticalAlignment = VerticalAlignment.Top,
            Child = conteudo,
            Tag = ativo ? null : "Luz", // acende e sobe com o mouse em cima (Iluminar)
        };
        return cartao;
    }

    // =====================================================================
    // Aviso de baixo: aparece com uma mensagem ou quando há mudanças para aplicar
    // =====================================================================

    private readonly DispatcherTimer _sumirAviso = new() { Interval = TimeSpan.FromSeconds(6) };
    private bool _mostrando;   // o código está preenchendo a tela: não é mudança da pessoa
    private bool _haMudancas;

    /// <summary>Estes não fazem parte do Aplicar.</summary>
    private static readonly string[] SemAplicar = { "TxtNomeTema", "TxtCorHex", "ChkPaletaViva", "ChkEstiloJanelas" };

    private void VigiarMudancas()
    {
        RoutedEventHandler mudou = (_, e) =>
        {
            if (!_mostrando && e.OriginalSource is FrameworkElement { Name.Length: > 3 } c && !SemAplicar.Contains(c.Name)
                && (c.Name.StartsWith("Chk") || c.Name.StartsWith("Rb") || c.Name.StartsWith("Cmb") || c.Name.StartsWith("Txt")))
                Mudou();
        };
        Paginas.AddHandler(ToggleButton.CheckedEvent, mudou);
        Paginas.AddHandler(ToggleButton.UncheckedEvent, mudou);
        Paginas.AddHandler(Selector.SelectionChangedEvent, new SelectionChangedEventHandler((s, e) => mudou(s, e)));
        Paginas.AddHandler(TextBoxBase.TextChangedEvent, new TextChangedEventHandler((s, e) => mudou(s, e)));
        _sumirAviso.Tick += (_, _) =>
        {
            _sumirAviso.Stop();
            if (TxtStatus.Text.EndsWith("...", StringComparison.Ordinal)) return; // ainda trabalhando
            TxtStatus.Text = "";
            MostrarAviso();
        };
    }

    private void Mudou()
    {
        _haMudancas = true;
        TxtStatus.Text = "";
        MostrarAviso();
    }

    private void SemMudancas()
    {
        _haMudancas = false;
        MostrarAviso();
    }

    private void MostrarAviso()
    {
        bool ha = _haMudancas || _haMudancasDeRecursos;
        if (ha && TxtStatus.Text.Length == 0) TxtStatus.Text = "Você tem mudanças para aplicar.";
        else if (!ha && TxtStatus.Text == "Você tem mudanças para aplicar.") TxtStatus.Text = "";
        var botoes = ha ? Visibility.Visible : Visibility.Collapsed;
        BtnAplicar.Visibility = BtnDesfazer.Visibility = botoes;
        bool mostrar = TxtStatus.Text.Length > 0;
        if (mostrar && BarraMudancas.Visibility != Visibility.Visible)
            BarraMudancas.BeginAnimation(OpacityProperty, new System.Windows.Media.Animation.DoubleAnimation(0, 1, TimeSpan.FromMilliseconds(140)));
        BarraMudancas.Visibility = mostrar ? Visibility.Visible : Visibility.Collapsed;
    }

    private void Status(string texto)
    {
        TxtStatus.Text = texto;
        MostrarAviso();
        _sumirAviso.Stop();
        _sumirAviso.Start();
    }

    private void Desfazer_Click(object sender, RoutedEventArgs e)
    {
        _cfg.Aparencia = Config.Carregar().Aparencia;
        MostrarNaTela();
        if (_haMudancasDeRecursos) MontarPaginaWindows();
        _haMudancasDeRecursos = false;
        SemMudancas();
    }
}
