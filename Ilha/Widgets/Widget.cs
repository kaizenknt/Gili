using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Ilha.Widgets;

/// <summary>Cores e formato que o dock passa aos widgets.</summary>
internal sealed class ContextoDoDock
{
    public Brush Texto = Brushes.White;
    public Brush Sutil = Brushes.Gray;
    public Brush Ladrilho = Brushes.Transparent;
    public Brush Acento = Brushes.DodgerBlue;
    public bool EmPe;   // dock na lateral: todo widget vira quadrado
    public FontFamily Icones = new("Segoe Fluent Icons, Segoe MDL2 Assets");
}

/// <summary>
/// Um widget do dock. Cada um desenha o seu conteúdo em três tamanhos (P quadrado, M e G mais largos)
/// e recebe um "tique" por segundo para se atualizar; o que não muda a cada segundo conta os tiques.
/// </summary>
internal abstract class Widget : IDisposable
{
    public WidgetDock Dados = new();
    public ContextoDoDock C = new();

    protected bool Pequeno => C.EmPe || Dados.Tamanho == "P";
    protected bool Grande => !C.EmPe && Dados.Tamanho == "G";

    /// <summary>Verdadeiro nos widgets que contam tempo: ao refazer o dock, o mesmo widget continua (não zera).</summary>
    public virtual bool GuardaEstado => false;

    public abstract FrameworkElement Criar();
    public virtual void Tique(long segundo) { }
    public virtual void Clique() { }
    public virtual void DuploClique() { }
    public virtual void Roda(int delta) { }
    /// <summary>Itens próprios no menu de botão direito (ex.: "Esvaziar a Lixeira").</summary>
    public virtual void Menu(ItemsControl menu) { }
    public virtual void Dispose() { }

    // ---------------- peças prontas ----------------

    protected TextBlock T(string texto, double tamanho, bool forte = false, bool sutil = false) => new()
    {
        Text = texto, FontSize = tamanho, FontWeight = forte ? FontWeights.SemiBold : FontWeights.Normal,
        Foreground = sutil ? C.Sutil : C.Texto, TextTrimming = TextTrimming.CharacterEllipsis,
        HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
    };

    protected TextBlock Glifo(string codigo, double tamanho = 18) => new()
    {
        Text = codigo, FontFamily = C.Icones, FontSize = tamanho, Foreground = C.Texto,
        HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
    };

    /// <summary>Dois textos, um em cima do outro, centralizados.</summary>
    protected StackPanel Pilha(params UIElement[] itens)
    {
        var pilha = new StackPanel { VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center };
        foreach (var item in itens) pilha.Children.Add(item);
        return pilha;
    }

    /// <summary>Um ícone (ou anel) à esquerda e o resto à direita.</summary>
    protected FrameworkElement Lado(FrameworkElement esquerda, FrameworkElement direita)
    {
        var linha = new DockPanel { Margin = new Thickness(10, 0, 10, 0), VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(esquerda, Dock.Left);
        esquerda.Margin = new Thickness(0, 0, 8, 0);
        direita.HorizontalAlignment = HorizontalAlignment.Left;
        linha.Children.Add(esquerda);
        linha.Children.Add(direita);
        return linha;
    }

    /// <summary>Anel de progresso. Devolve o desenho e uma função para dizer quanto está cheio (0 a 1).</summary>
    protected (Grid Desenho, Action<double> Encher) Anel(double lado, FrameworkElement? centro = null)
    {
        const double traco = 4;
        double volta = Math.PI * (lado - traco) / traco; // comprimento do círculo, medido em "traços"
        var fundo = new Ellipse { Width = lado, Height = lado, Stroke = C.Ladrilho, StrokeThickness = traco };
        var cheio = new Ellipse
        {
            Width = lado, Height = lado, Stroke = C.Acento, StrokeThickness = traco,
            StrokeDashArray = new DoubleCollection { 0, volta + 1 }, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round,
            RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = new RotateTransform(-90),
        };
        var grade = new Grid { Width = lado, Height = lado, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center };
        grade.Children.Add(fundo);
        grade.Children.Add(cheio);
        if (centro != null) grade.Children.Add(centro);
        return (grade, parte => cheio.StrokeDashArray = new DoubleCollection { Math.Clamp(parte, 0, 1) * volta, volta + 1 });
    }

    /// <summary>Botãozinho redondo dentro de um widget (não dispara o clique do widget).</summary>
    protected Border Botao(string glifo, Action acao, double lado = 28)
    {
        var botao = new Border
        {
            Width = lado, Height = lado, CornerRadius = new CornerRadius(lado / 2), Background = Brushes.Transparent,
            Child = Glifo(glifo, lado * 0.5), Cursor = System.Windows.Input.Cursors.Hand, VerticalAlignment = VerticalAlignment.Center,
        };
        botao.MouseEnter += (_, _) => botao.Background = C.Ladrilho;
        botao.MouseLeave += (_, _) => botao.Background = Brushes.Transparent;
        botao.MouseLeftButtonUp += (_, e) =>
        {
            e.Handled = true;
            acao();
        };
        return botao;
    }

    protected static void Abrir(string alvo, string argumentos = "")
    {
        try
        {
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(alvo, argumentos) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    /// <summary>Lê a configuração do disco, muda e grava; a ilha percebe o arquivo e avisa o dock.</summary>
    protected static void MudarConfig(Action<Config> mudanca)
    {
        try
        {
            var cfg = Config.Carregar();
            mudanca(cfg);
            cfg.Salvar();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }
}

/// <summary>Um tipo de widget no catálogo.</summary>
internal sealed record TipoDeWidget(string Id, string Grupo, string Nome, string Descricao, Func<Widget> Criar, string TamanhoPadrao = "M");

internal static class CatalogoDeWidgets
{
    public static readonly TipoDeWidget[] Todos =
    {
        new("relogio", "Relógios", "Relógio digital", "Hora e, nos tamanhos maiores, a data. Clique abre o calendário.", () => new WidgetRelogio()),
        new("analogico", "Relógios", "Relógio de ponteiros", "Mostrador redondo com os ponteiros. Clique abre o calendário.", () => new WidgetAnalogico(), "P"),
        new("data", "Relógios", "Data", "Dia do mês e dia da semana.", () => new WidgetData(), "P"),
        new("mundo", "Relógios", "Relógio mundial", "Nova York, Londres e Tóquio.", () => new WidgetMundo()),

        new("pomodoro", "Produtividade", "Pomodoro", "25 minutos de foco e 5 de pausa. Clique inicia e pausa; duplo clique zera.", () => new WidgetPomodoro()),
        new("cronometro", "Produtividade", "Cronômetro", "Clique inicia e pausa; duplo clique zera.", () => new WidgetCronometro()),
        new("tarefas", "Produtividade", "Tarefas", "Lista de afazeres: clique para ver, marcar e adicionar.", () => new WidgetTarefas()),
        new("notas", "Produtividade", "Notas", "Bloco de anotações rápido.", () => new WidgetNotas()),
        new("calendario", "Produtividade", "Calendário", "Clique para abrir o mês.", () => new WidgetCalendario(), "P"),
        new("tempo", "Produtividade", "Tempo de tela", "Quanto tempo você usou o PC hoje e em quais apps.", () => new WidgetTempoDeTela()),

        new("cpu", "Sistema", "Processador", "Uso do processador.", () => new WidgetCpu(), "P"),
        new("ram", "Sistema", "Memória", "Uso da memória.", () => new WidgetRam(), "P"),
        new("sistema", "Sistema", "Processador, memória e vídeo", "Os três juntos. Solto na tela e em Bloco grande, vira uma torre com os anéis.", () => new WidgetSistema()),
        new("internet", "Sistema", "Internet", "Mostra se está conectado, por Wi-Fi ou cabo. Clique abre as redes.", () => new WidgetInternet(), "P"),
        new("rede", "Sistema", "Velocidade da rede", "Velocidade de download e upload agora.", () => new WidgetRede()),
        new("bateria", "Sistema", "Bateria", "Carga da bateria (em notebooks).", () => new WidgetBateria(), "P"),
        new("escuro", "Sistema", "Modo escuro", "Liga e desliga o modo escuro.", () => new WidgetModoEscuro(), "P"),
        new("desempenho", "Sistema", "Alto desempenho", "Liga e desliga o plano de energia de alto desempenho.", () => new WidgetAltoDesempenho(), "P"),
        new("leve", "Sistema", "Modo leve", "Desliga o rastro do mouse e as animações contínuas.", () => new WidgetModoLeve(), "P"),

        new("busca", "Apps e arquivos", "Pesquisar", "Abre o menu Iniciar para procurar apps.", () => new WidgetBusca()),
        new("downloads", "Apps e arquivos", "Downloads", "Os arquivos baixados mais recentes.", () => new WidgetPasta("downloads"), "P"),
        new("capturas", "Apps e arquivos", "Capturas de tela", "As capturas de tela mais recentes.", () => new WidgetPasta("capturas"), "P"),
        new("lixeira", "Apps e arquivos", "Lixeira", "Quantos itens tem; clique abre, botão direito esvazia.", () => new WidgetLixeira(), "P"),

        new("tocando", "Mídia e som", "Tocando agora", "Música ou vídeo atual, com os controles.", () => new WidgetTocando(), "G"),
        new("volume", "Mídia e som", "Volume", "Role o mouse em cima para mudar; clique silencia.", () => new WidgetVolume(), "P"),

        new("fotos", "Mídia e som", "Fotos", "Passa as fotos de uma pasta sua. Solto na tela ele fica grande; o botão direito escolhe a pasta.", () => new WidgetFotos()),

        new("clima", "Online", "Clima", "Temperatura e previsão do dia para a sua cidade.", () => new WidgetClima()),
        new("gratis", "Online", "Jogos grátis", "Os jogos que a Epic está dando e as promoções da Steam. Clique para ver a lista e abrir a loja.", () => new WidgetGratis()),
        new("ar", "Casa", "Ar-condicionado", "A temperatura do ar da Gree na sua rede. Clique abre os controles.", () => new WidgetAr()),
    };

    public static TipoDeWidget? Obter(string id) => Todos.FirstOrDefault(t => t.Id == id);

    /// <summary>
    /// O dock nativo desenha os widgets sozinho; só os balões (que têm lista, calendário e texto para digitar) abrem por aqui.
    /// </summary>
    public static void AbrirBalao(string id)
    {
        try
        {
            if (id == "tempo") TempoDeTela.Reler(); // quem conta agora é o dock nativo
            if (Obter(id)?.Criar() is not { } widget) return;
            widget.Dados = new WidgetDock { Tipo = id };
            widget.Criar();
            widget.Clique();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    /// <summary>Os widgets que o dock mostra na primeira vez.</summary>
    public static List<WidgetDock> Padrao() => new()
    {
        new() { Tipo = "tocando", Tamanho = "G", Lado = "Antes" },
        new() { Tipo = "cpu", Tamanho = "P", Lado = "Depois" },
        new() { Tipo = "ram", Tamanho = "P", Lado = "Depois" },
        new() { Tipo = "relogio", Tamanho = "M", Lado = "Depois" },
    };
}
