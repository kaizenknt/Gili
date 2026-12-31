using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Ilha.Widgets;

// =====================================================================
// Relógios
// =====================================================================

internal sealed class WidgetRelogio : Widget
{
    private static readonly CultureInfo PtBr = new("pt-BR");
    private TextBlock _hora = new(), _data = new();

    public override FrameworkElement Criar()
    {
        _hora = T("", Pequeno ? 15 : Grande ? 20 : 18, forte: true);
        _data = T("", 11, sutil: true);
        Tique(0);
        return Pequeno ? _hora : Pilha(_hora, _data);
    }

    public override void Tique(long segundo)
    {
        var agora = DateTime.Now;
        _hora.Text = agora.ToString(Grande ? "HH:mm:ss" : "HH:mm", PtBr);
        _data.Text = agora.ToString(Grande ? "dddd, d 'de' MMMM" : "ddd, d MMM", PtBr);
    }
}

internal sealed class WidgetAnalogico : Widget
{
    private readonly RotateTransform _horas = new(), _minutos = new();

    public override FrameworkElement Criar()
    {
        const double lado = 40;
        var tela = new Grid { Width = lado, Height = lado, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        tela.Children.Add(new Ellipse { Stroke = C.Sutil, StrokeThickness = 1.5 });
        tela.Children.Add(Ponteiro(11, 2.5, C.Texto, _horas));
        tela.Children.Add(Ponteiro(16, 1.5, C.Acento, _minutos));
        tela.Children.Add(new Ellipse { Width = 4, Height = 4, Fill = C.Texto });
        Tique(0);
        return Pequeno ? tela : Lado(tela, T(DateTime.Now.ToString("dddd", new CultureInfo("pt-BR")), 13));
    }

    private static Line Ponteiro(double comprimento, double grossura, Brush cor, RotateTransform giro) => new()
    {
        X1 = 20, Y1 = 20, X2 = 20, Y2 = 20 - comprimento, Stroke = cor, StrokeThickness = grossura,
        StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round,
        RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = giro,
    };

    public override void Tique(long segundo)
    {
        if (segundo % 10 != 0) return;
        var agora = DateTime.Now;
        _minutos.Angle = agora.Minute * 6 + agora.Second * 0.1;
        _horas.Angle = agora.Hour % 12 * 30 + agora.Minute * 0.5;
    }
}

internal sealed class WidgetData : Widget
{
    private static readonly CultureInfo PtBr = new("pt-BR");
    private TextBlock _dia = new(), _resto = new();

    public override FrameworkElement Criar()
    {
        _dia = T("", Pequeno ? 18 : 22, forte: true);
        _resto = T("", 11, sutil: true);
        Tique(0);
        return Pequeno ? Pilha(_dia, _resto) : Lado(_dia, _resto);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 30 != 0) return;
        var hoje = DateTime.Now;
        _dia.Text = hoje.Day.ToString();
        _resto.Text = Pequeno ? hoje.ToString("MMM", PtBr) : hoje.ToString("dddd, MMMM", PtBr);
    }
}

internal sealed class WidgetMundo : Widget
{
    private static readonly (string Cidade, string Fuso)[] Cidades =
    {
        ("Nova York", "Eastern Standard Time"), ("Londres", "GMT Standard Time"), ("Tóquio", "Tokyo Standard Time"),
    };
    private readonly List<(TextBlock Hora, TimeZoneInfo Fuso)> _horas = new();

    public override FrameworkElement Criar()
    {
        _horas.Clear();
        var linha = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        int quantas = Pequeno ? 1 : Grande ? 3 : 2;
        foreach (var (cidade, fuso) in Cidades.Take(quantas))
        {
            TimeZoneInfo zona;
            try { zona = TimeZoneInfo.FindSystemTimeZoneById(fuso); }
            catch { continue; }
            var hora = T("", 14, forte: true);
            var bloco = Pilha(T(Pequeno ? cidade.Split(' ')[^1] : cidade, 10, sutil: true), hora);
            bloco.Margin = new Thickness(7, 0, 7, 0);
            linha.Children.Add(bloco);
            _horas.Add((hora, zona));
        }
        Tique(0);
        return linha;
    }

    public override void Tique(long segundo)
    {
        if (segundo % 10 != 0) return;
        foreach (var (hora, fuso) in _horas)
            hora.Text = TimeZoneInfo.ConvertTime(DateTime.UtcNow, fuso).ToString("HH:mm");
    }
}

// =====================================================================
// Produtividade
// =====================================================================

internal sealed class WidgetPomodoro : Widget
{
    private static readonly TimeSpan Foco = TimeSpan.FromMinutes(25), Pausa = TimeSpan.FromMinutes(5);
    private TimeSpan _resta = Foco;
    private DateTime? _fim;      // null = parado
    private bool _emPausa;       // falso = período de foco
    private TextBlock _texto = new(), _fase = new();
    private Action<double> _encher = _ => { };

    public override bool GuardaEstado => true;

    public override FrameworkElement Criar()
    {
        _texto = T("", Pequeno ? 11 : 15, forte: true);
        _fase = T("", 11, sutil: true);
        FrameworkElement desenho;
        if (Pequeno)
        {
            var (anel, encher) = Anel(40, _texto);
            _encher = encher;
            desenho = anel;
        }
        else
        {
            var (anel, encher) = Anel(34);
            _encher = encher;
            desenho = Lado(anel, Pilha(_texto, _fase));
        }
        Mostrar();
        return desenho;
    }

    public override void Clique()
    {
        if (_fim == null) _fim = DateTime.Now + _resta;      // inicia ou continua
        else { _resta = _fim.Value - DateTime.Now; _fim = null; } // pausa
        Mostrar();
    }

    public override void DuploClique()
    {
        _fim = null;
        _emPausa = false;
        _resta = Foco;
        Mostrar();
    }

    public override void Tique(long segundo)
    {
        if (_fim == null) return;
        _resta = _fim.Value - DateTime.Now;
        if (_resta <= TimeSpan.Zero)
        {
            // Acabou o período: toca um aviso e passa para o outro
            try { System.Media.SystemSounds.Asterisk.Play(); } catch { }
            _emPausa = !_emPausa;
            _resta = _emPausa ? Pausa : Foco;
            _fim = DateTime.Now + _resta;
        }
        Mostrar();
    }

    private void Mostrar()
    {
        var total = _emPausa ? Pausa : Foco;
        var resta = _resta < TimeSpan.Zero ? TimeSpan.Zero : _resta;
        _texto.Text = $"{(int)resta.TotalMinutes:00}:{resta.Seconds:00}";
        _fase.Text = (_emPausa ? "Pausa" : "Foco") + (_fim == null ? " · parado" : "");
        _encher(1 - resta.TotalSeconds / total.TotalSeconds);
    }
}

internal sealed class WidgetCronometro : Widget
{
    private readonly Stopwatch _relogio = new();
    private TextBlock _texto = new();

    public override bool GuardaEstado => true;

    public override FrameworkElement Criar()
    {
        _texto = T("", Pequeno ? 13 : 17, forte: true);
        Mostrar();
        return Pequeno ? _texto : Lado(Glifo("", 18), _texto);
    }

    public override void Clique()
    {
        if (_relogio.IsRunning) _relogio.Stop();
        else _relogio.Start();
        Mostrar();
    }

    public override void DuploClique()
    {
        _relogio.Reset();
        Mostrar();
    }

    public override void Tique(long segundo)
    {
        if (_relogio.IsRunning) Mostrar();
    }

    private void Mostrar()
    {
        var t = _relogio.Elapsed;
        _texto.Text = t.TotalHours >= 1 ? $"{(int)t.TotalHours}:{t.Minutes:00}:{t.Seconds:00}" : $"{t.Minutes:00}:{t.Seconds:00}";
        _texto.Opacity = _relogio.IsRunning || t == TimeSpan.Zero ? 1 : 0.6;
    }
}

/// <summary>A lista de tarefas, guardada em %AppData%\Ilha\tarefas.json.</summary>
internal static class Tarefas
{
    public sealed class Tarefa
    {
        public string Texto { get; set; } = "";
        public bool Feita { get; set; }
    }

    private static string Arquivo => System.IO.Path.Combine(Config.Pasta, "tarefas.json");

    public static List<Tarefa> Ler()
    {
        try
        {
            if (File.Exists(Arquivo)) return JsonSerializer.Deserialize<List<Tarefa>>(File.ReadAllText(Arquivo)) ?? new();
        }
        catch (Exception ex) { Registro.Erro(ex); }
        return new();
    }

    public static void Gravar(List<Tarefa> lista)
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            File.WriteAllText(Arquivo, JsonSerializer.Serialize(lista));
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }
}

internal sealed class WidgetTarefas : Widget
{
    private TextBlock _numero = new(), _primeira = new();

    public override FrameworkElement Criar()
    {
        _numero = T("", Pequeno ? 16 : 18, forte: true);
        _primeira = T("", 12, sutil: true);
        Mostrar();
        return Pequeno ? Pilha(_numero, T("tarefas", 9, sutil: true)) : Lado(_numero, _primeira);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 20 == 0) Mostrar();
    }

    private void Mostrar()
    {
        var pendentes = Tarefas.Ler().Where(t => !t.Feita).ToList();
        _numero.Text = pendentes.Count.ToString();
        _primeira.Text = pendentes.Count == 0 ? "Nada pendente" : pendentes[0].Texto;
    }

    public override void Clique() => Balao.Alternar("tarefas", 300, balao =>
    {
        var lista = Tarefas.Ler();
        var linhas = new StackPanel();
        var tudo = new StackPanel();
        tudo.Children.Add(balao.Titulo("Tarefas"));

        void Montar()
        {
            linhas.Children.Clear();
            foreach (var tarefa in lista)
            {
                var caixa = new CheckBox
                {
                    Content = new TextBlock { Text = tarefa.Texto, TextWrapping = TextWrapping.Wrap, Foreground = balao.Texto },
                    IsChecked = tarefa.Feita, Foreground = balao.Texto, Margin = new Thickness(2, 5, 0, 5),
                    Opacity = tarefa.Feita ? 0.55 : 1,
                };
                caixa.Click += (_, _) =>
                {
                    tarefa.Feita = caixa.IsChecked == true;
                    caixa.Opacity = tarefa.Feita ? 0.55 : 1;
                    Tarefas.Gravar(lista);
                    Mostrar();
                };
                linhas.Children.Add(caixa);
            }
            if (lista.Count == 0)
                linhas.Children.Add(new TextBlock { Text = "Nenhuma tarefa. Escreva abaixo e aperte Enter.", Foreground = balao.Sutil, Margin = new Thickness(2, 4, 0, 4), TextWrapping = TextWrapping.Wrap });
        }
        Montar();
        tudo.Children.Add(new ScrollViewer { Content = linhas, MaxHeight = 260, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });

        var nova = new TextBox { Margin = new Thickness(0, 10, 0, 0), Padding = new Thickness(8, 6, 8, 6), ToolTip = "Escreva a tarefa e aperte Enter" };
        nova.KeyDown += (_, e) =>
        {
            if (e.Key != Key.Enter || nova.Text.Trim().Length == 0) return;
            lista.Add(new Tarefas.Tarefa { Texto = nova.Text.Trim() });
            nova.Clear();
            Tarefas.Gravar(lista);
            Montar();
            Mostrar();
        };
        tudo.Children.Add(nova);

        tudo.Children.Add(balao.Linha(new TextBlock { Text = "Apagar as concluídas", Foreground = balao.Sutil, FontSize = 12 }, () =>
        {
            lista.RemoveAll(t => t.Feita);
            Tarefas.Gravar(lista);
            Montar();
            Mostrar();
        }));
        balao.Loaded += (_, _) => nova.Focus();
        return tudo;
    });
}

internal sealed class WidgetNotas : Widget
{
    private static string Arquivo => System.IO.Path.Combine(Config.Pasta, "notas.txt");
    private TextBlock _linha = new();

    public override FrameworkElement Criar()
    {
        _linha = T("", 12, sutil: true);
        Mostrar();
        return Pequeno ? Glifo("", 20) : Lado(Glifo("", 18), _linha);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 20 == 0) Mostrar();
    }

    private void Mostrar()
    {
        try
        {
            string primeira = File.Exists(Arquivo) ? File.ReadLines(Arquivo).FirstOrDefault(l => l.Trim().Length > 0) ?? "" : "";
            _linha.Text = primeira.Length == 0 ? "Notas" : primeira.Trim();
        }
        catch { _linha.Text = "Notas"; }
    }

    public override void Clique() => Balao.Alternar("notas", 320, balao =>
    {
        var caixa = new TextBox
        {
            AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, Height = 240, Padding = new Thickness(8),
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
        };
        try { if (File.Exists(Arquivo)) caixa.Text = File.ReadAllText(Arquivo); } catch { }
        balao.Closed += (_, _) =>
        {
            try
            {
                Directory.CreateDirectory(Config.Pasta);
                File.WriteAllText(Arquivo, caixa.Text);
            }
            catch (Exception ex) { Registro.Erro(ex); }
            Mostrar();
        };
        balao.Loaded += (_, _) => { caixa.Focus(); caixa.CaretIndex = caixa.Text.Length; };
        var tudo = new StackPanel();
        tudo.Children.Add(balao.Titulo("Notas"));
        tudo.Children.Add(caixa);
        return tudo;
    });
}

internal sealed class WidgetCalendario : Widget
{
    private static readonly CultureInfo PtBr = new("pt-BR");
    private TextBlock _dia = new(), _semana = new();

    public override FrameworkElement Criar()
    {
        _dia = T("", Pequeno ? 18 : 20, forte: true);
        _semana = T("", Pequeno ? 10 : 12, sutil: true);
        Tique(0);
        return Pequeno ? Pilha(_semana, _dia) : Lado(_dia, _semana);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 30 != 0) return;
        var hoje = DateTime.Now;
        _dia.Text = hoje.Day.ToString();
        _semana.Text = Pequeno ? hoje.ToString("ddd", PtBr).TrimEnd('.') : hoje.ToString("dddd, MMMM", PtBr);
    }

    public override void Clique() => Balao.Alternar("calendario", 250, _ => new System.Windows.Controls.Calendar
    {
        Language = System.Windows.Markup.XmlLanguage.GetLanguage("pt-BR"), HorizontalAlignment = HorizontalAlignment.Center,
        SelectedDate = DateTime.Today, DisplayDate = DateTime.Today, IsTodayHighlighted = true,
    });
}

/// <summary>
/// Conta, a cada 5 segundos, qual app está na frente, e soma por dia.
/// Só conta se você mexeu no PC no último minuto. Fica em %AppData%\Ilha\tempo-de-tela.json.
/// </summary>
internal static class TempoDeTela
{
    private static Dictionary<string, int> _hoje = new(StringComparer.OrdinalIgnoreCase);
    private static string _dia = "";
    private static int _semGravar;

    private static string Arquivo => System.IO.Path.Combine(Config.Pasta, "tempo-de-tela.json");

    private sealed class Dia
    {
        public string Data { get; set; } = "";
        public Dictionary<string, int> Apps { get; set; } = new();
    }

    public static IReadOnlyDictionary<string, int> Hoje { get { Garantir(); return _hoje; } }
    public static int TotalDeHoje => Hoje.Values.Sum();

    /// <summary>Esquece o que está na memória: a próxima consulta lê o arquivo de novo.</summary>
    public static void Reler() => _dia = "";

    private static void Garantir()
    {
        string dia = DateTime.Now.ToString("yyyy-MM-dd");
        if (_dia == dia) return;
        _dia = dia;
        _hoje = new(StringComparer.OrdinalIgnoreCase);
        try
        {
            if (File.Exists(Arquivo) && JsonSerializer.Deserialize<Dia>(File.ReadAllText(Arquivo)) is { } salvo && salvo.Data == dia)
                _hoje = new(salvo.Apps, StringComparer.OrdinalIgnoreCase);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    /// <summary>Chamado a cada 5 segundos por um widget de tempo de tela.</summary>
    public static void Contar()
    {
        try
        {
            Garantir();
            var info = new LASTINPUTINFO { cbSize = Marshal.SizeOf<LASTINPUTINFO>() };
            if (GetLastInputInfo(ref info) && unchecked((uint)Environment.TickCount - info.dwTime) > 60000) return; // parado há mais de 1 minuto

            IntPtr janela = NativeMethods.GetForegroundWindow();
            if (janela == IntPtr.Zero) return;
            GetWindowThreadProcessId(janela, out uint pid);
            string nome;
            using (var processo = Process.GetProcessById((int)pid)) nome = processo.ProcessName;
            if (nome.Length == 0 || nome.Equals("Ilha", StringComparison.OrdinalIgnoreCase)) return;
            _hoje[nome] = _hoje.GetValueOrDefault(nome) + 5;

            if (++_semGravar >= 12) // grava uma vez por minuto
            {
                _semGravar = 0;
                Directory.CreateDirectory(Config.Pasta);
                File.WriteAllText(Arquivo, JsonSerializer.Serialize(new Dia { Data = _dia, Apps = _hoje }));
            }
        }
        catch { /* processo que fechou no meio, sem permissão etc.: pula esta contagem */ }
    }

    public static string Formatar(int segundos) =>
        segundos >= 3600 ? $"{segundos / 3600}h {segundos % 3600 / 60:00}m" : $"{segundos / 60}m";

    [StructLayout(LayoutKind.Sequential)]
    private struct LASTINPUTINFO { public int cbSize; public uint dwTime; }

    [DllImport("user32.dll")] private static extern bool GetLastInputInfo(ref LASTINPUTINFO info);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
}

internal sealed class WidgetTempoDeTela : Widget
{
    private TextBlock _total = new();

    public override FrameworkElement Criar()
    {
        _total = T("", Pequeno ? 12 : 16, forte: true);
        Mostrar();
        return Pequeno ? Pilha(Glifo("", 15), _total) : Lado(Glifo("", 18), Pilha(_total, T("hoje", 10, sutil: true)));
    }

    public override void Tique(long segundo)
    {
        if (segundo % 5 != 0) return;
        TempoDeTela.Contar();
        if (segundo % 30 == 0) Mostrar();
    }

    private void Mostrar() => _total.Text = TempoDeTela.Formatar(TempoDeTela.TotalDeHoje);

    public override void Clique() => Balao.Alternar("tempo", 300, balao =>
    {
        var tudo = new StackPanel();
        tudo.Children.Add(balao.Titulo("Tempo de tela hoje: " + TempoDeTela.Formatar(TempoDeTela.TotalDeHoje)));
        var apps = TempoDeTela.Hoje.OrderByDescending(a => a.Value).Take(7).ToList();
        int maior = apps.Count > 0 ? Math.Max(apps[0].Value, 1) : 1;
        foreach (var (nome, segundos) in apps)
        {
            var linha = new DockPanel { Margin = new Thickness(2, 4, 2, 0) };
            var tempo = new TextBlock { Text = TempoDeTela.Formatar(segundos), Foreground = balao.Sutil, FontSize = 12 };
            DockPanel.SetDock(tempo, Dock.Right);
            linha.Children.Add(tempo);
            linha.Children.Add(new TextBlock { Text = nome, TextTrimming = TextTrimming.CharacterEllipsis });
            tudo.Children.Add(linha);
            tudo.Children.Add(new Border
            {
                Height = 4, CornerRadius = new CornerRadius(2), Background = balao.Acento, HorizontalAlignment = HorizontalAlignment.Left,
                Width = Math.Max(4, 268.0 * segundos / maior), Margin = new Thickness(2, 3, 0, 4),
            });
        }
        if (apps.Count == 0)
            tudo.Children.Add(new TextBlock { Text = "Ainda sem dados de hoje. A contagem começa agora.", Foreground = balao.Sutil, TextWrapping = TextWrapping.Wrap });
        return tudo;
    });
}
