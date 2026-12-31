using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using Ilha.Shell;
using Ilha.Widgets;

namespace Ilha;

/// <summary>Os widgets do dock: ladrilhos ao lado dos apps, cada um com três tamanhos.</summary>
public partial class DockWindow
{
    private readonly List<Widget> _widgets = new();
    private string _assinaturaDosWidgets = "\u0001";
    private Color _acentoDosWidgets = Colors.DodgerBlue;
    private long _segundo;

    private static double LarguraDoWidget(string tamanho) => tamanho switch { "P" => 48, "G" => 196, _ => 116 };

    /// <summary>Monta os widgets conforme a configuração. Não refaz nada se a lista e as cores continuam as mesmas.</summary>
    private void MontarWidgets()
    {
        try
        {
            var cfg = Config.Carregar();
            if (!cfg.DockWidgetsIniciado)
            {
                // Primeira vez: um conjunto inicial, para o dock já nascer com widgets
                cfg.DockWidgetsIniciado = true;
                cfg.DockWidgets = CatalogoDeWidgets.Padrao();
                cfg.Salvar();
            }

            string assinatura = string.Join("|", cfg.DockWidgets.Select(w => w.Tipo + w.Tamanho + w.Lado))
                              + "#" + Cor(_texto) + Cor(_ladrilho) + _acentoDosWidgets;
            if (assinatura == _assinaturaDosWidgets) return;
            _assinaturaDosWidgets = assinatura;

            // Pomodoro e cronômetro continuam contando quando o dock é refeito (mudar tamanho, arrastar...)
            var guardados = _widgets.Where(w => w.GuardaEstado).ToList();
            _widgets.RemoveAll(w => w.GuardaEstado);
            FecharWidgets();
            var contexto = new ContextoDoDock
            {
                Texto = _texto, Ladrilho = _ladrilho, EmPe = _emPe, Icones = (FontFamily)FindResource("Icones"),
                Acento = new SolidColorBrush(Color.FromRgb(_acentoDosWidgets.R, _acentoDosWidgets.G, _acentoDosWidgets.B)),
                Sutil = _texto is SolidColorBrush t ? new SolidColorBrush(Color.FromArgb(0xA6, t.Color.R, t.Color.G, t.Color.B)) : _texto,
            };

            for (int i = 0; i < cfg.DockWidgets.Count; i++)
            {
                var dados = cfg.DockWidgets[i];
                if (CatalogoDeWidgets.Obter(dados.Tipo) is not { } tipo) continue;
                try
                {
                    var widget = guardados.FirstOrDefault(g => g.Dados.Tipo == dados.Tipo);
                    if (widget != null) guardados.Remove(widget);
                    else widget = tipo.Criar();
                    widget.Dados = dados;
                    widget.C = contexto;
                    var ladrilho = CriarLadrilho(widget, tipo, i, cfg.DockWidgets.Count);
                    (dados.Lado == "Antes" ? WidgetsAntes : WidgetsDepois).Children.Add(ladrilho);
                    _widgets.Add(widget);
                }
                catch (Exception ex)
                {
                    Registro.Erro(ex); // um widget com defeito não derruba os outros
                }
            }

            foreach (var sobra in guardados)
            {
                try { sobra.Dispose(); } catch { }
            }

            // Uma linha fina separa os widgets dos apps
            if (WidgetsAntes.Children.Count > 0) WidgetsAntes.Children.Add(Separador());
            if (WidgetsDepois.Children.Count > 0) WidgetsDepois.Children.Insert(0, Separador());
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private static string Cor(Brush pincel) => pincel is SolidColorBrush s ? s.Color.ToString() : "";

    private FrameworkElement CriarLadrilho(Widget widget, TipoDeWidget tipo, int indice, int total)
    {
        var ladrilho = new Border
        {
            Width = _emPe ? 48 : LarguraDoWidget(widget.Dados.Tamanho), Height = 48,
            CornerRadius = new CornerRadius(12), Background = _ladrilho, ClipToBounds = true,
            Margin = _emPe ? new Thickness(0, 3, 0, 3) : new Thickness(3, 0, 3, 10), // 10 embaixo = a altura dos pontinhos dos apps
            VerticalAlignment = VerticalAlignment.Top, ToolTip = tipo.Nome, Cursor = Cursors.Hand,
            Child = widget.Criar(),
        };
        TextElement.SetForeground(ladrilho, _texto);

        ladrilho.MouseLeftButtonDown += (_, e) =>
        {
            if (e.ClickCount == 2) Proteger(widget.DuploClique);
        };
        ladrilho.MouseLeftButtonUp += (_, _) => Proteger(widget.Clique);
        ladrilho.MouseWheel += (_, e) =>
        {
            Proteger(() => widget.Roda(e.Delta));
            e.Handled = true;
        };

        // Botão direito: o que é do widget, depois tamanho, lugar e remover
        var menu = new ContextMenu();
        widget.Menu(menu);
        if (menu.Items.Count > 0) menu.Items.Add(new Separator());

        if (!_emPe)
        {
            var tamanho = new MenuItem { Header = "Tamanho" };
            foreach (var (letra, nome) in new[] { ("P", "Pequeno"), ("M", "Médio"), ("G", "Grande") })
            {
                var opcao = new MenuItem { Header = nome, IsChecked = widget.Dados.Tamanho == letra };
                opcao.Click += (_, _) => MudarWidgets(lista => lista[indice].Tamanho = letra);
                tamanho.Items.Add(opcao);
            }
            menu.Items.Add(tamanho);
        }

        Opcao(menu, "Mover para antes", indice > 0, () => MudarWidgets(lista => Trocar(lista, indice, -1)));
        Opcao(menu, "Mover para depois", indice < total - 1, () => MudarWidgets(lista => Trocar(lista, indice, 1)));
        Opcao(menu, widget.Dados.Lado == "Antes" ? "Passar para a direita dos apps" : "Passar para a esquerda dos apps", true,
            () => MudarWidgets(lista => lista[indice].Lado = lista[indice].Lado == "Antes" ? "Depois" : "Antes"));
        Opcao(menu, "Remover", true, () => MudarWidgets(lista => lista.RemoveAt(indice)));
        menu.Items.Add(new Separator());
        Opcao(menu, "Widgets...", true, () => Atalhos.Central("widgets"));
        ladrilho.ContextMenu = menu;
        PermitirArrastarWidget(ladrilho, indice, widget.Dados.Lado == "Antes" ? "Antes" : "Depois");
        return ladrilho;
    }

    /// <summary>Troca um widget de lugar com o vizinho do mesmo lado (pulando os do outro lado).</summary>
    private static void Trocar(List<WidgetDock> lista, int indice, int passo)
    {
        for (int outro = indice + passo; outro >= 0 && outro < lista.Count; outro += passo)
        {
            if (lista[outro].Lado != lista[indice].Lado) continue;
            (lista[indice], lista[outro]) = (lista[outro], lista[indice]);
            return;
        }
    }

    private static void Opcao(ContextMenu menu, string texto, bool ativo, Action acao)
    {
        var item = new MenuItem { Header = texto, IsEnabled = ativo };
        item.Click += (_, _) => acao();
        menu.Items.Add(item);
    }

    /// <summary>Muda a lista de widgets na configuração e refaz o dock.</summary>
    private void MudarWidgets(Action<List<WidgetDock>> mudanca)
    {
        try
        {
            var cfg = Config.Carregar();
            mudanca(cfg.DockWidgets);
            cfg.Salvar();
            MontarWidgets();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private static void Proteger(Action acao)
    {
        try { acao(); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    /// <summary>Uma vez por segundo, junto com o relógio do dock.</summary>
    private void TiqueDosWidgets()
    {
        _segundo++;
        foreach (var widget in _widgets)
        {
            try { widget.Tique(_segundo); }
            catch (Exception ex) { Registro.Erro(ex); }
        }
    }

    // ------------------------------------------------------------------
    // Arrastar para reorganizar
    // ------------------------------------------------------------------

    private readonly List<(FrameworkElement Ladrilho, int Indice, string Lado)> _ladrilhos = new();
    private FrameworkElement? _widgetArrastado;
    private Point _inicioDoWidget;
    private Border? _marcador;

    /// <summary>
    /// Arrastar um widget muda a ordem dele; passando do meio dos apps, ele troca de lado.
    /// No mesmo lado, os vizinhos deslizam para abrir a vaga; no outro lado, um risco mostra onde ele cai.
    /// </summary>
    private void PermitirArrastarWidget(FrameworkElement ladrilho, int indice, string lado)
    {
        _ladrilhos.Add((ladrilho, indice, lado));
        ladrilho.RenderTransform = new TranslateTransform();

        ladrilho.PreviewMouseLeftButtonDown += (_, e) =>
        {
            _widgetArrastado = ladrilho;
            _inicioDoWidget = e.GetPosition(Linha);
        };

        ladrilho.PreviewMouseMove += (_, e) =>
        {
            if (_widgetArrastado != ladrilho || e.LeftButton != MouseButtonState.Pressed) return;
            double ponto = Eixo(e.GetPosition(Linha));
            double deslocamento = ponto - Eixo(_inicioDoWidget);

            if (!_reordenando)
            {
                if (Math.Abs(deslocamento) < 8) return; // ainda é um clique
                _reordenando = true;                    // o dock não se refaz nem se esconde durante o arrasto
                ladrilho.CaptureMouse();
                Panel.SetZIndex(ladrilho, 10);
                if (ladrilho.Parent is Panel pai) Panel.SetZIndex(pai, 10); // passa por cima dos apps
                ladrilho.Opacity = 0.85;
            }

            if (ladrilho.RenderTransform is not TranslateTransform mover)
                ladrilho.RenderTransform = mover = new TranslateTransform();
            if (_emPe) mover.Y = deslocamento; else mover.X = deslocamento;

            var (paraLado, posicao) = DestinoDoWidget(ladrilho, ponto);
            MostrarDestinoDoWidget(ladrilho, lado, paraLado, posicao);
        };

        ladrilho.PreviewMouseLeftButtonUp += (_, e) =>
        {
            if (_widgetArrastado != ladrilho) return;
            bool moveu = _reordenando;
            double ponto = Eixo(e.GetPosition(Linha));
            _widgetArrastado = null; // antes de soltar o mouse, para o "arrasto cancelado" não disparar
            if (!moveu) return;      // foi um clique normal

            e.Handled = true;        // soltar não conta como clique no widget
            var (paraLado, posicao) = DestinoDoWidget(ladrilho, ponto);
            _reordenando = false;
            ladrilho.ReleaseMouseCapture();
            EsconderMarcador();
            SoltarWidget(indice, paraLado, posicao);
        };

        ladrilho.LostMouseCapture += (_, _) =>
        {
            if (_widgetArrastado != ladrilho || !_reordenando) return;
            _reordenando = false;
            _widgetArrastado = null;
            EsconderMarcador();
            _assinaturaDosWidgets = "\u0001"; // arrasto cancelado: refaz como estava
            MontarWidgets();
        };
    }

    /// <summary>Onde o ladrilho começa e termina na linha do dock, sem contar deslizes de animação.</summary>
    private (double Inicio, double Fim) VagaNaLinha(FrameworkElement elemento)
    {
        var vaga = System.Windows.Controls.Primitives.LayoutInformation.GetLayoutSlot(elemento);
        double doPai = elemento.Parent is UIElement pai ? Eixo(pai.TranslatePoint(new Point(0, 0), Linha)) : 0;
        double inicio = doPai + (_emPe ? vaga.Top : vaga.Left);
        return (inicio, inicio + (_emPe ? vaga.Height : vaga.Width));
    }

    /// <summary>De que lado dos apps e em que posição (entre os outros widgets daquele lado) o mouse está.</summary>
    private (string Lado, int Posicao) DestinoDoWidget(FrameworkElement arrastado, double ponto)
    {
        double inicioDosApps = Eixo(Itens.TranslatePoint(new Point(0, 0), Linha));
        double meioDosApps = inicioDosApps + Comprimento(Itens) / 2;
        string lado = ponto < meioDosApps ? "Antes" : "Depois";
        int posicao = 0;
        foreach (var (outro, _, ladoDele) in _ladrilhos)
        {
            if (outro == arrastado || ladoDele != lado) continue;
            var (inicio, fim) = VagaNaLinha(outro);
            if ((inicio + fim) / 2 < ponto) posicao++;
        }
        return (lado, posicao);
    }

    private void MostrarDestinoDoWidget(FrameworkElement arrastado, string ladoDeOrigem, string paraLado, int posicao)
    {
        // Vizinhos do lado de origem: deslizam para abrir a vaga (ou voltam ao lugar, se o destino é o outro lado)
        var doLado = _ladrilhos.Where(l => l.Lado == ladoDeOrigem).Select(l => l.Ladrilho).ToList();
        int origem = doLado.IndexOf(arrastado);
        double vaga = Largura(arrastado);
        for (int i = 0; i < doLado.Count; i++)
        {
            if (doLado[i] == arrastado) continue;
            double alvo = 0;
            if (paraLado == ladoDeOrigem)
            {
                if (i < origem && i >= posicao) alvo = vaga;        // estava antes: abre espaço para a frente
                else if (i > origem && i <= posicao) alvo = -vaga;  // estava depois: recua
            }
            if (doLado[i].RenderTransform is TranslateTransform mover)
                mover.BeginAnimation(EixoDoDeslize, Animacao(alvo, 180));
        }

        if (paraLado == ladoDeOrigem)
        {
            EsconderMarcador();
            return;
        }

        // Outro lado: um risco na cor de destaque mostra onde o widget vai cair
        var outros = _ladrilhos.Where(l => l.Lado == paraLado).Select(l => l.Ladrilho).ToList();
        double inicioDosApps = Eixo(Itens.TranslatePoint(new Point(0, 0), Linha));
        double onde;
        if (outros.Count == 0) onde = paraLado == "Antes" ? inicioDosApps : inicioDosApps + Comprimento(Itens);
        else if (posicao < outros.Count) onde = VagaNaLinha(outros[posicao]).Inicio;
        else onde = VagaNaLinha(outros[^1]).Fim;

        if (Fundo.Parent is not Grid raiz) return;
        if (_marcador == null)
        {
            _marcador = new Border
            {
                CornerRadius = new CornerRadius(2), IsHitTestVisible = false,
                HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top,
                Background = new SolidColorBrush(Color.FromRgb(_acentoDosWidgets.R, _acentoDosWidgets.G, _acentoDosWidgets.B)),
            };
            raiz.Children.Add(_marcador);
        }
        var canto = Linha.TranslatePoint(_emPe ? new Point(4, onde - 1) : new Point(onde - 1, 4), raiz);
        _marcador.Width = _emPe ? 40 : 3;
        _marcador.Height = _emPe ? 3 : 40;
        _marcador.Margin = new Thickness(canto.X, canto.Y, 0, 0);
        _marcador.Visibility = Visibility.Visible;
    }

    private void EsconderMarcador()
    {
        if (_marcador != null) _marcador.Visibility = Visibility.Collapsed;
    }

    /// <summary>Grava a ordem nova: tira o widget de onde estava e o coloca na posição escolhida do lado escolhido.</summary>
    private void SoltarWidget(int indice, string lado, int posicao)
    {
        _assinaturaDosWidgets = "\u0001"; // refaz o dock mesmo se a ordem acabar igual (o ladrilho volta ao lugar)
        MudarWidgets(lista =>
        {
            if (indice < 0 || indice >= lista.Count) return;
            var item = lista[indice];
            lista.RemoveAt(indice);
            item.Lado = lado;

            // "posição entre os widgets daquele lado" vira o lugar na lista inteira
            int vistos = 0, onde = lista.Count;
            for (int i = 0; i < lista.Count; i++)
            {
                if ((lista[i].Lado == "Antes" ? "Antes" : "Depois") != lado) continue;
                if (vistos == posicao) { onde = i; break; }
                vistos++;
            }
            lista.Insert(onde, item);
        });
    }

    private void FecharWidgets()
    {
        _ladrilhos.Clear();
        foreach (var widget in _widgets)
        {
            try { widget.Dispose(); } catch { }
        }
        _widgets.Clear();
        WidgetsAntes.Children.Clear();
        WidgetsDepois.Children.Clear();
    }
}
