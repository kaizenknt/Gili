using System.Diagnostics;
using System.Net.Http;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Ilha.Personalizacao;
using Ilha.Servicos;
using Ilha.Shell;

namespace Ilha.Widgets;

// =====================================================================
// Sistema
// =====================================================================

/// <summary>Base dos medidores com anel (processador e memória).</summary>
internal abstract class WidgetMedidor : Widget
{
    protected static readonly DesempenhoService Desempenho = new(); // um só para todos os widgets
    private TextBlock _numero = new();
    private Action<double> _encher = _ => { };

    protected abstract string Rotulo { get; }
    protected abstract double Ler();

    public override FrameworkElement Criar()
    {
        _numero = T("", 11, forte: true);
        var (anel, encher) = Anel(40, _numero);
        _encher = encher;
        Tique(0);
        return Pequeno ? anel : Lado(anel, T(Rotulo, 13));
    }

    public override void Tique(long segundo)
    {
        if (segundo % 2 != 0) return;
        double valor = Ler();
        _numero.Text = $"{valor:0}";
        _encher(valor / 100);
    }

    public override void Clique() => Atalhos.GerenciadorDeTarefas();
}

internal sealed class WidgetCpu : WidgetMedidor
{
    protected override string Rotulo => "Processador";
    protected override double Ler() => Desempenho.Processador();
}

internal sealed class WidgetRam : WidgetMedidor
{
    protected override string Rotulo => "Memória";
    protected override double Ler() => Desempenho.Memoria();
}

/// <summary>Só para o dock antigo: o nativo tem o seu, com a força do sinal.</summary>
internal sealed class WidgetInternet : Widget
{
    private TextBlock _icone = new(), _texto = new();

    public override FrameworkElement Criar()
    {
        _icone = Glifo("", 20);
        _texto = T("", 12, forte: true);
        Tique(0);
        return Pequeno ? _icone : Lado(_icone, _texto);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 5 != 0) return;
        bool ligado = NetworkInterface.GetIsNetworkAvailable();
        _icone.Text = ligado ? "\uE839" : "\uF384";
        _texto.Text = ligado ? "Conectado" : "Desconectado";
    }

    public override void Clique() => Abrir("ms-availablenetworks:");
}

internal sealed class WidgetRede : Widget
{
    private TextBlock _desce = new(), _sobe = new();
    private long _recebidos, _enviados;
    private DateTime _quando;

    public override FrameworkElement Criar()
    {
        _desce = T("↓ 0 KB/s", Pequeno ? 10 : 12, forte: true);
        _sobe = T("↑ 0 KB/s", Pequeno ? 10 : 12, sutil: true);
        (_recebidos, _enviados) = Totais();
        _quando = DateTime.UtcNow;
        return Pilha(_desce, _sobe);
    }

    public override void Tique(long segundo)
    {
        if (segundo % 2 != 0) return;
        var (recebidos, enviados) = Totais();
        double passou = Math.Max(0.5, (DateTime.UtcNow - _quando).TotalSeconds);
        _desce.Text = "↓ " + Velocidade((recebidos - _recebidos) / passou);
        _sobe.Text = "↑ " + Velocidade((enviados - _enviados) / passou);
        _recebidos = recebidos;
        _enviados = enviados;
        _quando = DateTime.UtcNow;
    }

    private static (long Recebidos, long Enviados) Totais()
    {
        long r = 0, e = 0;
        try
        {
            foreach (var placa in NetworkInterface.GetAllNetworkInterfaces())
            {
                if (placa.OperationalStatus != OperationalStatus.Up || placa.NetworkInterfaceType == NetworkInterfaceType.Loopback) continue;
                var numeros = placa.GetIPStatistics();
                r += numeros.BytesReceived;
                e += numeros.BytesSent;
            }
        }
        catch { }
        return (r, e);
    }

    private static string Velocidade(double bytesPorSegundo)
    {
        if (bytesPorSegundo < 0) bytesPorSegundo = 0;
        return bytesPorSegundo >= 1024 * 1024 ? $"{bytesPorSegundo / (1024 * 1024):0.0} MB/s" : $"{bytesPorSegundo / 1024:0} KB/s";
    }
}

internal sealed class WidgetBateria : Widget
{
    private readonly BatteryService _bateria = new();
    private TextBlock _texto = new();
    private Action<double> _encher = _ => { };

    public override FrameworkElement Criar()
    {
        _texto = T("", 11, forte: true);
        var (anel, encher) = Anel(40, _texto);
        _encher = encher;
        Tique(0);
        return Pequeno ? anel : Lado(anel, T("Bateria", 13));
    }

    public override void Tique(long segundo)
    {
        if (segundo % 30 != 0) return;
        try
        {
            if (!_bateria.TemBateria)
            {
                _texto.Text = "—";
                _encher(0);
                return;
            }
            int carga = _bateria.Porcentagem;
            _texto.Text = carga + (_bateria.Conectado ? "+" : "");
            _encher(carga / 100.0);
        }
        catch { _texto.Text = "—"; }
    }
}

/// <summary>Base das chaves de ligar/desligar: o ladrilho fica na cor de destaque quando ligado.</summary>
internal abstract class WidgetChave : Widget
{
    private Border _fundo = new();
    private TextBlock _icone = new(), _rotulo = new();

    protected abstract string Icone { get; }
    protected abstract string Nome { get; }
    protected abstract bool Ligado();
    protected abstract void Mudar(bool ligar);

    public override FrameworkElement Criar()
    {
        _icone = Glifo(Icone, 18);
        _rotulo = T(Nome, 12);
        _fundo = new Border
        {
            CornerRadius = new CornerRadius(12),
            Child = Pequeno ? _icone : Lado(_icone, _rotulo),
        };
        Pintar();
        return _fundo;
    }

    public override void Tique(long segundo)
    {
        if (segundo % 5 == 0) Pintar();
    }

    public override void Clique()
    {
        try { Mudar(!Ligado()); }
        catch (Exception ex) { Registro.Erro(ex); }
        Pintar(invertido: true);
    }

    private bool _ultimo;

    /// <summary>"invertido": logo depois do clique, mostra o estado novo sem esperar o Windows confirmar.</summary>
    protected void Pintar(bool invertido = false)
    {
        bool ligado;
        try { ligado = invertido ? !_ultimo : Ligado(); }
        catch { ligado = false; }
        _ultimo = ligado;
        _fundo.Background = ligado ? C.Acento : Brushes.Transparent;
        _icone.Foreground = ligado ? Brushes.White : C.Texto;
        _rotulo.Foreground = ligado ? Brushes.White : C.Texto;
    }
}

internal sealed class WidgetModoEscuro : WidgetChave
{
    protected override string Icone => "";
    protected override string Nome => "Modo escuro";
    protected override bool Ligado() => !SistemaVisual.ModoClaroAtivo;
    protected override void Mudar(bool ligar) => SistemaVisual.AplicarModo(Config.Carregar().Aparencia, claro: !ligar);
}

internal sealed class WidgetModoLeve : WidgetChave
{
    protected override string Icone => "";
    protected override string Nome => "Modo leve";
    protected override bool Ligado() => Config.Carregar().ModoLeve;
    protected override void Mudar(bool ligar) => MudarConfig(c => c.ModoLeve = ligar);
}

internal sealed class WidgetAltoDesempenho : WidgetChave
{
    private const string PlanoAlto = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", PlanoEquilibrado = "381b4222-f693-41f8-9e2b-6f3c8a2a5fd5";
    private bool _alto;
    private long _proximaLeitura;

    protected override string Icone => "";
    protected override string Nome => "Desempenho";
    protected override bool Ligado() => _alto;

    protected override void Mudar(bool ligar)
    {
        _alto = ligar;
        Process.Start(new ProcessStartInfo("powercfg", "/setactive " + (ligar ? PlanoAlto : PlanoEquilibrado)) { UseShellExecute = false, CreateNoWindow = true })?.Dispose();
    }

    public override void Tique(long segundo)
    {
        // Confere o plano de energia de vez em quando (pode ter mudado por fora)
        if (segundo >= _proximaLeitura)
        {
            _proximaLeitura = segundo + 30;
            _ = LerPlanoAsync();
        }
    }

    private async Task LerPlanoAsync()
    {
        try
        {
            string saida = await Task.Run(() =>
            {
                using var p = Process.Start(new ProcessStartInfo("powercfg", "/getactivescheme")
                { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true });
                if (p == null) return "";
                string texto = p.StandardOutput.ReadToEnd();
                p.WaitForExit(2000);
                return texto;
            });
            _alto = saida.Contains(PlanoAlto, StringComparison.OrdinalIgnoreCase);
            Pintar();
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }
}

// =====================================================================
// Apps e arquivos
// =====================================================================

internal sealed class WidgetBusca : Widget
{
    public override FrameworkElement Criar() =>
        Pequeno ? Glifo("", 20) : Lado(Glifo("", 17), T("Pesquisar", 13, sutil: true));

    public override void Clique() => Teclado.AbrirIniciar();
}

/// <summary>Downloads ou capturas de tela: o clique mostra os arquivos mais recentes da pasta.</summary>
internal sealed class WidgetPasta : Widget
{
    private readonly bool _capturas;

    public WidgetPasta(string qual) => _capturas = qual == "capturas";

    private string Titulo => _capturas ? "Capturas de tela" : "Downloads";
    private string Icone => _capturas ? "" : "";

    private string Pasta()
    {
        if (_capturas) return System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), "Screenshots");
        // Downloads não tem um nome fixo no .NET: pergunta ao Windows, e se não der usa o lugar de sempre
        try
        {
            if (SHGetKnownFolderPath(new Guid("374DE290-123F-4565-9164-39C4925E467B"), 0, IntPtr.Zero, out IntPtr ponteiro) == 0)
            {
                string caminho = Marshal.PtrToStringUni(ponteiro) ?? "";
                Marshal.FreeCoTaskMem(ponteiro);
                if (caminho.Length > 0) return caminho;
            }
        }
        catch { }
        return System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
    }

    public override FrameworkElement Criar() => Pequeno ? Glifo(Icone, 20) : Lado(Glifo(Icone, 18), T(Titulo, 13));

    public override void Clique() => Balao.Alternar(_capturas ? "capturas" : "downloads", 330, balao =>
    {
        string pasta = Pasta();
        var tudo = new StackPanel();
        tudo.Children.Add(balao.Titulo(Titulo));
        List<FileInfo> arquivos = new();
        try
        {
            if (Directory.Exists(pasta))
                arquivos = new DirectoryInfo(pasta).EnumerateFiles().Where(f => (f.Attributes & FileAttributes.Hidden) == 0)
                    .OrderByDescending(f => f.LastWriteTime).Take(7).ToList();
        }
        catch (Exception ex) { Registro.Erro(ex); }

        foreach (var arquivo in arquivos)
        {
            var linha = new DockPanel();
            var quando = new TextBlock { Text = Quando(arquivo.LastWriteTime), Foreground = balao.Sutil, FontSize = 11, Margin = new Thickness(8, 0, 0, 0) };
            DockPanel.SetDock(quando, Dock.Right);
            linha.Children.Add(quando);
            linha.Children.Add(new TextBlock { Text = arquivo.Name, TextTrimming = TextTrimming.CharacterEllipsis });
            string caminho = arquivo.FullName;
            tudo.Children.Add(balao.Linha(linha, () => { balao.Fechar(); Abrir(caminho); }));
        }
        if (arquivos.Count == 0)
            tudo.Children.Add(new TextBlock { Text = "A pasta está vazia.", Foreground = balao.Sutil, Margin = new Thickness(2, 0, 0, 6) });
        tudo.Children.Add(balao.Linha(new TextBlock { Text = "Abrir a pasta", Foreground = balao.Acento, FontWeight = FontWeights.SemiBold },
            () => { balao.Fechar(); Abrir(Directory.Exists(pasta) ? pasta : Environment.GetFolderPath(Environment.SpecialFolder.UserProfile)); }));
        return tudo;
    });

    private static string Quando(DateTime data)
    {
        var passou = DateTime.Now - data;
        if (passou.TotalMinutes < 60) return $"há {Math.Max(1, (int)passou.TotalMinutes)} min";
        if (passou.TotalHours < 24) return $"há {(int)passou.TotalHours} h";
        return data.ToString("dd/MM");
    }

    [DllImport("shell32.dll")]
    private static extern int SHGetKnownFolderPath([MarshalAs(UnmanagedType.LPStruct)] Guid pasta, uint flags, IntPtr token, out IntPtr caminho);
}

/// <summary>Desenhado pelo dock nativo; aqui é só para constar no catálogo.</summary>
internal sealed class WidgetSistema : Widget
{
    public override FrameworkElement Criar() => T("Sistema", 13);
}

/// <summary>Quem passa as fotos é o dock nativo (fotos.rs); aqui é só para constar no catálogo.</summary>
internal sealed class WidgetFotos : Widget
{
    public override FrameworkElement Criar() => T("Fotos", 13);
}

internal sealed class WidgetLixeira : Widget
{
    private TextBlock _itens = new();

    public override FrameworkElement Criar()
    {
        _itens = T("", Pequeno ? 10 : 12, sutil: true);
        Tique(0);
        return Pequeno ? Pilha(Glifo("", 17), _itens) : Lado(Glifo("", 18), Pilha(T("Lixeira", 13), _itens));
    }

    public override void Tique(long segundo)
    {
        if (segundo % 15 != 0) return;
        try
        {
            var info = new SHQUERYRBINFO { cbSize = Marshal.SizeOf<SHQUERYRBINFO>() };
            _itens.Text = SHQueryRecycleBin(null, ref info) == 0 ? (info.i64NumItems == 0 ? "vazia" : info.i64NumItems + (Pequeno ? "" : " itens")) : "";
        }
        catch { _itens.Text = ""; }
    }

    public override void Clique() => Abrir("shell:RecycleBinFolder");

    public override void Menu(ItemsControl menu)
    {
        var esvaziar = new MenuItem { Header = "Esvaziar a Lixeira" };
        esvaziar.Click += (_, _) =>
        {
            try { SHEmptyRecycleBin(IntPtr.Zero, null, 0); } // o próprio Windows pede a confirmação
            catch (Exception ex) { Registro.Erro(ex); }
            Tique(0);
        };
        menu.Items.Add(esvaziar);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SHQUERYRBINFO { public int cbSize; public long i64Size, i64NumItems; }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SHQueryRecycleBin(string? raiz, ref SHQUERYRBINFO info);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SHEmptyRecycleBin(IntPtr janela, string? raiz, uint flags);
}

// =====================================================================
// Mídia e som
// =====================================================================

internal sealed class WidgetTocando : Widget
{
    private readonly MediaService _midia = new();
    private TextBlock _titulo = new(), _artista = new(), _tocar = new();
    private bool _vivo = true;

    public override FrameworkElement Criar()
    {
        _titulo = T("Nada tocando", 12, forte: true);
        _artista = T("", 11, sutil: true);
        var tocar = Botao("", _midia.TocarPausar, Pequeno ? 34 : 28);
        _tocar = (TextBlock)tocar.Child;

        _midia.Mudou += info => Application.Current?.Dispatcher.BeginInvoke(() => Mostrar(info));
        _ = IniciarAsync();

        if (Pequeno) return tocar;
        var textos = Pilha(_titulo, _artista);
        textos.HorizontalAlignment = HorizontalAlignment.Left;
        _titulo.HorizontalAlignment = _artista.HorizontalAlignment = HorizontalAlignment.Left;

        var botoes = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        if (Grande) botoes.Children.Add(Botao("", _midia.Anterior));
        botoes.Children.Add(tocar);
        if (Grande) botoes.Children.Add(Botao("", _midia.Proxima));

        var linha = new DockPanel { Margin = new Thickness(12, 0, 6, 0), VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(botoes, Dock.Right);
        linha.Children.Add(botoes);
        linha.Children.Add(textos);
        return linha;
    }

    private async Task IniciarAsync()
    {
        try { await _midia.IniciarAsync(); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void Mostrar(MediaInfo? info)
    {
        if (!_vivo) return;
        _titulo.Text = info == null || info.Titulo.Length == 0 ? "Nada tocando" : info.Titulo;
        _artista.Text = info?.Artista ?? "";
        _artista.Visibility = _artista.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        _tocar.Text = info?.Tocando == true ? "" : "";
    }

    public override void Dispose() => _vivo = false;
}

internal sealed class WidgetVolume : Widget
{
    private readonly VolumeService _volume = new();
    private TextBlock _icone = new(), _texto = new();
    private bool _vivo = true;

    public override FrameworkElement Criar()
    {
        _icone = Glifo("", Pequeno ? 16 : 18);
        _texto = T("", Pequeno ? 10 : 13, forte: !Pequeno, sutil: Pequeno);
        try
        {
            _volume.Mudou += (_, _) => Application.Current?.Dispatcher.BeginInvoke(new Action(Mostrar));
            _volume.Iniciar();
        }
        catch (Exception ex) { Registro.Erro(ex); }
        Mostrar();
        return Pequeno ? Pilha(_icone, _texto) : Lado(_icone, _texto);
    }

    private void Mostrar()
    {
        if (!_vivo) return;
        try
        {
            if (!_volume.Disponivel) { _texto.Text = "—"; return; }
            bool mudo = _volume.EstaMudo;
            _icone.Text = mudo ? "" : "";
            _texto.Text = mudo ? "mudo" : $"{_volume.Nivel * 100:0}%";
        }
        catch { _texto.Text = "—"; }
    }

    public override void Roda(int delta)
    {
        try { _volume.Mudar(delta > 0 ? 0.04f : -0.04f); } catch { }
        Mostrar();
    }

    public override void Clique()
    {
        try { _volume.AlternarMudo(); } catch { }
        Mostrar();
    }

    public override void Dispose()
    {
        _vivo = false;
        try { _volume.Dispose(); } catch { }
    }
}

/// <summary>O ar-condicionado. Quem conversa com ele e mostra os controles é o IlhaNativa.exe; aqui é só a amostra da Central.</summary>
internal sealed class WidgetAr : Widget
{
    public override FrameworkElement Criar() =>
        Pequeno ? Glifo("\uE9CA", 20) : Lado(Glifo("\uE9CA", 18), Pilha(T("23°", 14, forte: true), T("Frio", 10, sutil: true)));
}

// =====================================================================
// Online
// =====================================================================

/// <summary>Jogos de graça. A lista é da ilha nova; aqui, o clique só abre a página da loja.</summary>
internal sealed class WidgetGratis : Widget
{
    public override FrameworkElement Criar() =>
        Pequeno ? Glifo("\uE7FC", 20) : Lado(Glifo("\uE7FC", 18), T("Jogos grátis", 13));

    public override void Clique()
    {
        try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("https://store.epicgames.com/pt-BR/free-games") { UseShellExecute = true })?.Dispose(); }
        catch (Exception ex) { Registro.Info("Jogos grátis: " + ex.Message); }
    }
}

/// <summary>
/// Clima pelo Open-Meteo (serviço aberto, sem conta nem chave). Só a cidade que você digitar sai do PC.
/// Atualiza a cada 30 minutos.
/// </summary>
internal sealed class WidgetClima : Widget
{
    private static readonly HttpClient Rede = new() { Timeout = TimeSpan.FromSeconds(15) };
    private TextBlock _agora = new(), _resto = new(), _simbolo = new();
    private long _proximaBusca;
    private bool _vivo = true;

    public override FrameworkElement Criar()
    {
        _simbolo = T("☁", Pequeno ? 15 : 22);
        _agora = T("--°", Pequeno ? 12 : 16, forte: true);
        _resto = T("Clique para escolher a cidade", 10, sutil: true);
        _proximaBusca = 0;
        return Pequeno ? Pilha(_simbolo, _agora) : Lado(_simbolo, Pilha(_agora, _resto));
    }

    public override void Tique(long segundo)
    {
        if (segundo < _proximaBusca) return;
        _proximaBusca = segundo + 1800;
        _ = BuscarAsync();
    }

    private async Task BuscarAsync()
    {
        try
        {
            string cidade = Config.Carregar().WidgetCidade.Trim();
            if (cidade.Length == 0) return;

            // 1. Onde fica a cidade
            using var lugar = JsonDocument.Parse(await Rede.GetStringAsync(
                "https://geocoding-api.open-meteo.com/v1/search?count=1&language=pt&name=" + Uri.EscapeDataString(cidade)));
            if (!lugar.RootElement.TryGetProperty("results", out var achados) || achados.GetArrayLength() == 0)
            {
                if (_vivo) _resto.Text = "Cidade não encontrada";
                return;
            }
            string lat = achados[0].GetProperty("latitude").GetRawText(), lon = achados[0].GetProperty("longitude").GetRawText();
            string nome = achados[0].GetProperty("name").GetString() ?? cidade;

            // 2. O tempo agora e a máxima e mínima de hoje
            using var tempo = JsonDocument.Parse(await Rede.GetStringAsync(
                $"https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code" +
                "&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"));
            var atual = tempo.RootElement.GetProperty("current");
            double graus = atual.GetProperty("temperature_2m").GetDouble();
            int codigo = atual.GetProperty("weather_code").GetInt32();
            var dia = tempo.RootElement.GetProperty("daily");
            double maxima = dia.GetProperty("temperature_2m_max")[0].GetDouble(), minima = dia.GetProperty("temperature_2m_min")[0].GetDouble();

            if (!_vivo) return;
            var (simbolo, descricao) = Tempo(codigo);
            _simbolo.Text = simbolo;
            _agora.Text = $"{graus:0}°";
            _resto.Text = Grande ? $"{nome} · {descricao} · {minima:0}° a {maxima:0}°" : $"{descricao} · {minima:0}°/{maxima:0}°";
        }
        catch (Exception ex)
        {
            Registro.Info("Clima: não consegui buscar (" + ex.Message + ")");
            if (_vivo) _resto.Text = "Sem conexão";
        }
    }

    /// <summary>Os códigos de tempo do padrão internacional (WMO) que o serviço usa.</summary>
    private static (string Simbolo, string Descricao) Tempo(int codigo) => codigo switch
    {
        0 => ("☀", "Céu limpo"),
        1 or 2 => ("⛅", "Poucas nuvens"),
        3 => ("☁", "Nublado"),
        45 or 48 => ("☁", "Neblina"),
        >= 51 and <= 67 => ("☂", "Chuva"),
        >= 71 and <= 77 => ("❄", "Neve"),
        >= 80 and <= 82 => ("☂", "Pancadas"),
        85 or 86 => ("❄", "Neve"),
        >= 95 => ("⚡", "Trovoada"),
        _ => ("☁", "Tempo variado"),
    };

    public override void Clique() => Balao.Alternar("clima", 280, balao =>
    {
        var cidade = new TextBox { Text = Config.Carregar().WidgetCidade, Padding = new Thickness(8, 6, 8, 6) };
        void Gravar()
        {
            string nova = cidade.Text.Trim();
            MudarConfig(c => c.WidgetCidade = nova);
            _resto.Text = "Buscando...";
            _proximaBusca = 0;
            balao.Fechar();
        }
        cidade.KeyDown += (_, e) => { if (e.Key == Key.Enter) Gravar(); };
        balao.Loaded += (_, _) => { cidade.Focus(); cidade.SelectAll(); };

        var tudo = new StackPanel();
        tudo.Children.Add(balao.Titulo("Cidade do clima"));
        tudo.Children.Add(cidade);
        tudo.Children.Add(new TextBlock
        {
            Text = "Escreva a cidade e aperte Enter. Exemplo: Campinas", Foreground = balao.Sutil, FontSize = 11,
            Margin = new Thickness(2, 6, 0, 0), TextWrapping = TextWrapping.Wrap,
        });
        return tudo;
    });

    public override void Dispose() => _vivo = false;
}
