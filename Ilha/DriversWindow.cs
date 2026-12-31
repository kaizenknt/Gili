using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Ilha;

/// <summary>
/// Procura e instala drivers pelo catálogo oficial do Windows Update (os mesmos que a Microsoft
/// distribui, assinados pelos fabricantes). Roda como administrador ("Ilha.exe --drivers").
/// </summary>
internal sealed class DriversWindow : Window
{
    private sealed record Driver(string Id, string Titulo, string Detalhe, string Grupo);

    private readonly string _filtro; // "", "rede", "som", "video" ou "placa": o que já vem marcado

    /// <summary>Em que grupo mostrar um driver, pela classe de dispositivo que o Windows informa.</summary>
    private static string GrupoDe(string classe) => classe.ToUpperInvariant() switch
    {
        "NET" or "NETTRANS" or "NETCLIENT" or "NETSERVICE" => "Rede",
        "BLUETOOTH" => "Bluetooth",
        "MEDIA" or "AUDIOENDPOINT" or "AUDIOPROCESSINGOBJECT" => "Som",
        "DISPLAY" or "MONITOR" => "Vídeo",
        "SYSTEM" or "USB" or "HDC" or "SCSIADAPTER" or "FIRMWARE" or "PROCESSOR" or "SOFTWARECOMPONENT" or "EXTENSION" => "Placa-mãe e chipset",
        _ => "Outros",
    };

    private bool Marcado(string grupo) => _filtro switch
    {
        "rede" => grupo is "Rede" or "Bluetooth",
        "som" => grupo == "Som",
        "video" => grupo == "Vídeo",
        "placa" => grupo == "Placa-mãe e chipset",
        _ => true,
    };

    private readonly TextBlock _status = new() { TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 12), Opacity = 0.85 };
    private readonly StackPanel _lista = new();
    private readonly Button _instalar = new() { Content = "Instalar selecionados", Padding = new Thickness(16, 7, 16, 7), IsEnabled = false };
    private readonly Button _procurar = new() { Content = "Procurar de novo", Padding = new Thickness(16, 7, 16, 7), Margin = new Thickness(8, 0, 0, 0), IsEnabled = false };
    private readonly List<(CheckBox Caixa, Driver Driver)> _caixas = new();

    public DriversWindow(string filtro = "")
    {
        _filtro = filtro.ToLowerInvariant();
        Title = "Drivers";
        Width = 640;
        Height = 520;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Background = new SolidColorBrush(Color.FromRgb(0x1C, 0x1C, 0x1E));
        Foreground = Brushes.White;
        FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI");
        FontSize = 13;

        var botoes = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 12, 0, 0) };
        botoes.Children.Add(_instalar);
        botoes.Children.Add(_procurar);
        DockPanel.SetDock(botoes, Dock.Bottom);

        var topo = new StackPanel();
        topo.Children.Add(new TextBlock { Text = "Drivers pelo Windows Update", FontSize = 20, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 0, 0, 6) });
        topo.Children.Add(_status);
        DockPanel.SetDock(topo, Dock.Top);

        var tudo = new DockPanel { Margin = new Thickness(22), LastChildFill = true };
        tudo.Children.Add(topo);
        tudo.Children.Add(botoes);
        tudo.Children.Add(new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = _lista });
        Content = tudo;

        _instalar.Click += async (_, _) => await InstalarAsync();
        _procurar.Click += async (_, _) => await ProcurarAsync();
        Loaded += async (_, _) => await ProcurarAsync();
    }

    // ------------------------------------------------------------------
    // Procurar
    // ------------------------------------------------------------------

    private async Task ProcurarAsync()
    {
        _instalar.IsEnabled = _procurar.IsEnabled = false;
        _lista.Children.Clear();
        _caixas.Clear();
        _status.Text = "Procurando drivers novos ou que faltam... Isso costuma levar de 20 segundos a 2 minutos e precisa de internet.";

        List<Driver> achados;
        try
        {
            achados = await NaThreadCom(() =>
            {
                var lista = new List<Driver>();
                dynamic sessao = CriarCom("Microsoft.Update.Session");
                dynamic busca = sessao.CreateUpdateSearcher();
                dynamic resultado = busca.Search("IsInstalled=0 and Type='Driver'");
                foreach (dynamic u in resultado.Updates)
                {
                    string id = u.Identity.UpdateID;
                    string titulo = u.Title ?? "(sem nome)";
                    string detalhe = "", classe = "";
                    try
                    {
                        classe = u.DriverClass ?? "";
                        string fabricante = u.DriverProviderName ?? "";
                        string modelo = u.DriverModel ?? "";
                        DateTime data = u.DriverVerDate;
                        detalhe = string.Join(" · ", new[] { modelo, fabricante, data.Year > 1990 ? data.ToString("dd/MM/yyyy") : "" }.Where(t => t.Length > 0));
                    }
                    catch { /* alguns itens não trazem os detalhes de driver */ }
                    lista.Add(new Driver(id, titulo, detalhe, GrupoDe(classe)));
                }
                return lista;
            });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _status.Text = "Não consegui procurar: " + ex.Message + "\nConfira a internet e se o serviço Windows Update está ligado.";
            _procurar.IsEnabled = true;
            return;
        }

        if (achados.Count == 0)
        {
            _status.Text = "Nenhum driver novo no Windows Update: está tudo em dia por lá. " +
                           "Para a placa de vídeo, o driver mais recente vem do site do fabricante (veja na Central, em Drivers).";
            _procurar.IsEnabled = true;
            return;
        }

        var sutil = new SolidColorBrush(Color.FromRgb(0xA0, 0xA0, 0xA0));
        // Agrupados por tipo de peça, com a rede em primeiro lugar
        string[] ordem = { "Rede", "Bluetooth", "Som", "Vídeo", "Placa-mãe e chipset", "Outros" };
        foreach (var grupo in achados.GroupBy(d => d.Grupo).OrderBy(g => Array.IndexOf(ordem, g.Key)))
        {
            bool marcado = Marcado(grupo.Key);
            var doGrupo = new List<CheckBox>();
            var titulo = new CheckBox
            {
                Content = $"{grupo.Key} ({grupo.Count()})", IsChecked = marcado, Foreground = Brushes.White,
                FontWeight = FontWeights.SemiBold, FontSize = 15, Margin = new Thickness(0, 14, 0, 2),
            };
            // Marcar ou desmarcar o título vale para o grupo inteiro
            titulo.Click += (_, _) => { foreach (var c in doGrupo) c.IsChecked = titulo.IsChecked; };
            _lista.Children.Add(titulo);

            foreach (var driver in grupo)
            {
                var caixa = new CheckBox { Content = driver.Titulo, IsChecked = marcado, Foreground = Brushes.White, Margin = new Thickness(22, 8, 0, 0) };
                _lista.Children.Add(caixa);
                if (driver.Detalhe.Length > 0)
                    _lista.Children.Add(new TextBlock { Text = driver.Detalhe, Foreground = sutil, FontSize = 12, Margin = new Thickness(48, 2, 0, 0), TextWrapping = TextWrapping.Wrap });
                _caixas.Add((caixa, driver));
                doGrupo.Add(caixa);
            }
        }
        _status.Text = $"{achados.Count} driver(s) disponível(is), separados por tipo. Marque o que quer e clique em Instalar. " +
                       "Antes de instalar, os drivers de rede atuais são guardados em C:\\Drivers\\Rede.";
        _instalar.IsEnabled = _procurar.IsEnabled = true;
    }

    // ------------------------------------------------------------------
    // Instalar
    // ------------------------------------------------------------------

    private async Task InstalarAsync()
    {
        var escolhidos = _caixas.Where(c => c.Caixa.IsChecked == true).Select(c => c.Driver.Id).ToHashSet(StringComparer.OrdinalIgnoreCase);
        if (escolhidos.Count == 0)
        {
            _status.Text = "Marque pelo menos um driver.";
            return;
        }
        _instalar.IsEnabled = _procurar.IsEnabled = false;
        foreach (var (caixa, _) in _caixas) caixa.IsEnabled = false;
        // Sempre guarda os drivers de rede antes de mexer: se algo der errado, dá para reinstalar sem internet
        _status.Text = "Guardando os drivers de rede atuais em C:\\Drivers\\Rede...";
        await Task.Run(() => Ilha.Otimizacao.DriversDeRede.Guardar());

        _status.Text = $"Baixando e instalando {escolhidos.Count} driver(s)... Não desligue o PC. A tela pode piscar durante a instalação.";

        try
        {
            var (codigo, reiniciar, instalados) = await NaThreadCom(() =>
            {
                dynamic sessao = CriarCom("Microsoft.Update.Session");
                dynamic busca = sessao.CreateUpdateSearcher();
                dynamic resultado = busca.Search("IsInstalled=0 and Type='Driver'");
                dynamic colecao = CriarCom("Microsoft.Update.UpdateColl");
                int quantos = 0;
                foreach (dynamic u in resultado.Updates)
                {
                    string id = u.Identity.UpdateID;
                    if (!escolhidos.Contains(id)) continue;
                    if (!(bool)u.EulaAccepted) u.AcceptEula();
                    colecao.Add(u);
                    quantos++;
                }
                if (quantos == 0) return (0, false, 0);

                dynamic download = sessao.CreateUpdateDownloader();
                download.Updates = colecao;
                download.Download();

                dynamic instalador = sessao.CreateUpdateInstaller();
                instalador.Updates = colecao;
                dynamic fim = instalador.Install();
                return ((int)fim.ResultCode, (bool)fim.RebootRequired, quantos);
            });

            // 2 = deu certo; 3 = deu certo com avisos; 4 = falhou; 5 = cancelado
            string texto = codigo switch
            {
                2 => $"{instalados} driver(s) instalado(s).",
                3 => "Instalado, mas algum driver deu aviso. Procure de novo para ver o que sobrou.",
                0 => "Esses drivers não estão mais na lista do Windows Update. Procure de novo.",
                _ => $"A instalação não terminou (código {codigo}). Procure de novo e tente outra vez.",
            };
            _status.Text = texto + (reiniciar ? " Reinicie o PC para terminar." : "");
            Registro.Info("Drivers: " + _status.Text);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _status.Text = "Não consegui instalar: " + ex.Message;
        }
        _procurar.IsEnabled = true;
    }

    // ------------------------------------------------------------------
    // Apoio
    // ------------------------------------------------------------------

    private static object CriarCom(string nome)
    {
        var tipo = Type.GetTypeFromProgID(nome) ?? throw new InvalidOperationException("O Windows Update não está disponível neste sistema (" + nome + ").");
        return Activator.CreateInstance(tipo) ?? throw new InvalidOperationException("Não consegui abrir " + nome + ".");
    }

    /// <summary>Roda numa thread própria do tipo que o Windows Update exige (STA), sem travar a janela.</summary>
    private static Task<T> NaThreadCom<T>(Func<T> trabalho)
    {
        var promessa = new TaskCompletionSource<T>();
        var thread = new Thread(() =>
        {
            try { promessa.SetResult(trabalho()); }
            catch (Exception ex) { promessa.SetException(ex); }
        })
        { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return promessa.Task;
    }
}
