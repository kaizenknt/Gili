using System.Diagnostics;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using Ilha.Personalizacao;
using Microsoft.Win32;

namespace Ilha;

/// <summary>Página "Drivers" e exportar/importar o visual inteiro num arquivo.</summary>
public partial class CentralWindow
{
    // =====================================================================
    // Drivers
    // =====================================================================

    private void MontarDrivers()
    {
        try
        {
            ListaPlacas.Children.Clear();
            // As placas de vídeo ficam nesta parte do registro, uma por subchave (0000, 0001...)
            using var classe = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}");
            if (classe != null)
            {
                foreach (var nome in classe.GetSubKeyNames())
                {
                    if (nome.Length != 4 || !nome.All(char.IsDigit)) continue;
                    try
                    {
                        using var placa = classe.OpenSubKey(nome);
                        string modelo = placa?.GetValue("DriverDesc") as string ?? "";
                        if (modelo.Length == 0) continue;
                        string versao = placa?.GetValue("DriverVersion") as string ?? "?";
                        string data = placa?.GetValue("DriverDate") as string ?? "?";
                        ListaPlacas.Children.Add(CartaoDaPlaca(modelo, versao, data));
                    }
                    catch { /* subchave sem permissão de leitura: pula */ }
                }
            }
            if (ListaPlacas.Children.Count == 0)
                ListaPlacas.Children.Add(new TextBlock { Text = "Não achei a placa de vídeo no registro.", Style = (Style)FindResource("Dica") });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private FrameworkElement CartaoDaPlaca(string modelo, string versao, string data)
    {
        string maiusculo = modelo.ToUpperInvariant();
        string fabricante = maiusculo.Contains("NVIDIA") || maiusculo.Contains("GEFORCE") || maiusculo.Contains("QUADRO") ? "NVIDIA"
                          : maiusculo.Contains("AMD") || maiusculo.Contains("RADEON") ? "AMD"
                          : maiusculo.Contains("INTEL") ? "Intel" : "";
        string site = fabricante switch
        {
            "NVIDIA" => "https://www.nvidia.com/Download/index.aspx",
            "AMD" => "https://www.amd.com/en/support",
            "Intel" => "https://www.intel.com/content/www/us/en/download-center/home.html",
            _ => "",
        };
        string instalada = fabricante == "NVIDIA" ? Ilha.Otimizacao.DriverDeVideo.VersaoNvidia(versao) : versao;

        var botoes = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        var detalhe = new TextBlock
        {
            Text = $"Driver instalado: versão {instalada}, de {data}" + (fabricante.Length == 0 ? "  (placa virtual ou genérica: não tem driver de fabricante)" : ""),
            Style = (Style)FindResource("Dica"), TextWrapping = TextWrapping.Wrap,
        };

        if (fabricante == "NVIDIA")
        {
            // Consulta a NVIDIA em segundo plano; se achar versão mais nova, o botão baixa e abre o instalador
            var baixar = new Button { Content = "Procurando...", Style = (Style)FindResource("Botao"), IsEnabled = false };
            botoes.Children.Add(baixar);
            _ = PrepararNvidiaAsync(modelo, instalada, detalhe, baixar);
        }
        else if (fabricante == "Intel")
        {
            var assistente = new Button { Content = "Instalar o assistente da Intel", Style = (Style)FindResource("Botao") };
            assistente.ToolTip = "O Intel Driver & Support Assistant, o programa oficial da Intel que acha e instala os drivers de vídeo, Wi-Fi, Bluetooth e chipset da Intel.";
            assistente.Click += (_, _) => InstalarPeloWinget("Intel Driver & Support Assistant", "Intel.IntelDriverAndSupportAssistant");
            botoes.Children.Add(assistente);
        }
        if (site.Length > 0)
        {
            var abrirSite = new Button { Content = "Site da " + fabricante, Style = (Style)FindResource("Botao"), Margin = new Thickness(8, 0, 0, 0) };
            abrirSite.Click += (_, _) =>
            {
                try { Process.Start(new ProcessStartInfo(site) { UseShellExecute = true }); }
                catch (Exception ex) { Registro.Erro(ex); Status("Não consegui abrir o site: " + ex.Message); }
            };
            botoes.Children.Add(abrirSite);
        }

        var linha = new DockPanel { Margin = new Thickness(0, 0, 0, 12) };
        DockPanel.SetDock(botoes, Dock.Right);
        linha.Children.Add(botoes);
        var textos = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 12, 0) };
        textos.Children.Add(new TextBlock { Text = modelo, FontWeight = FontWeights.SemiBold });
        textos.Children.Add(detalhe);
        if (fabricante == "AMD")
            textos.Children.Add(new TextBlock
            {
                Text = "A AMD não oferece um endereço direto para o driver mais novo: use o site dela (botão ao lado) ou \"Vídeo\" na busca do Windows Update acima.",
                Style = (Style)FindResource("Dica"), TextWrapping = TextWrapping.Wrap,
            });
        linha.Children.Add(textos);
        return linha;
    }

    private async Task PrepararNvidiaAsync(string modelo, string instalada, TextBlock detalhe, Button baixar)
    {
        var novo = await Ilha.Otimizacao.DriverDeVideo.ProcurarNvidiaAsync(modelo);
        if (novo == null)
        {
            baixar.Content = "Sem resposta da NVIDIA";
            baixar.ToolTip = "Não consegui consultar a versão mais nova agora. Use o botão do site.";
            return;
        }
        if (novo.Versao == instalada)
        {
            baixar.Content = "Já é a mais nova";
            detalhe.Text += $"  A NVIDIA confirma: {novo.Versao} é a versão mais recente.";
            return;
        }

        detalhe.Text += $"  Versão mais nova na NVIDIA: {novo.Versao}.";
        baixar.Content = $"Baixar e instalar a {novo.Versao}";
        baixar.IsEnabled = true;
        baixar.Click += async (_, _) =>
        {
            baixar.IsEnabled = false;
            try
            {
                Status(await Ilha.Otimizacao.DriverDeVideo.BaixarEInstalarAsync(novo, new Progress<string>(Status)));
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
                Status("Não consegui baixar o driver: " + ex.Message);
            }
            baixar.IsEnabled = true;
        };
    }

    private void InstalarPeloWinget(string nome, string id)
    {
        try
        {
            Process.Start(new ProcessStartInfo("cmd.exe",
                $"/c title Instalando {nome} & winget install --id {id} -e --accept-package-agreements --accept-source-agreements & echo. & pause")
            { UseShellExecute = true });
            Status($"Instalando {nome}... acompanhe na janela que abriu.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui abrir o instalador: " + ex.Message);
        }
    }

    /// <summary>Botões "Tudo", "Rede", "Som"...: abrem a busca do Windows Update já com aquele tipo marcado.</summary>
    private void ProcurarDrivers_Click(object sender, RoutedEventArgs e)
    {
        string filtro = (sender as FrameworkElement)?.Tag as string ?? "";
        AbrirComoAdmin(("--drivers " + filtro).Trim(), "Instalar drivers precisa da permissão de administrador.");
    }

    private void GuardarRede_Click(object sender, RoutedEventArgs e) =>
        AbrirComoAdmin("--rede guardar", "Guardar os drivers precisa da permissão de administrador.");

    private void ReinstalarRede_Click(object sender, RoutedEventArgs e) =>
        AbrirComoAdmin("--rede reinstalar", "Reinstalar os drivers precisa da permissão de administrador.");

    private void AbrirComoAdmin(string argumentos, string seRecusar)
    {
        try
        {
            if (Environment.ProcessPath is { } exe)
                Process.Start(new ProcessStartInfo(exe, argumentos) { UseShellExecute = true, Verb = "runas" });
        }
        catch (System.ComponentModel.Win32Exception)
        {
            Status(seRecusar);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui abrir: " + ex.Message);
        }
    }

    // =====================================================================
    // Exportar e importar o visual inteiro
    // =====================================================================

    /// <summary>O arquivo exportado: a configuração inteira e as imagens de papel de parede dentro.</summary>
    private sealed class Pacote
    {
        public Config Config { get; set; } = new();
        public Dictionary<string, string> Imagens { get; set; } = new(); // caminho original -> imagem em base64
    }

    private void ExportarVisual_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            LerDaTela();
            var janela = new SaveFileDialog { Filter = "Visual da Ilha (*.ilha)|*.ilha", FileName = "meu-visual.ilha" };
            if (janela.ShowDialog(this) != true) return;

            var pacote = new Pacote { Config = _cfg };
            foreach (var caminho in new[] { _cfg.Aparencia.PapelClaro, _cfg.Aparencia.PapelEscuro })
            {
                if (caminho.Length == 0 || pacote.Imagens.ContainsKey(caminho) || !File.Exists(caminho)) continue;
                if (new FileInfo(caminho).Length > 25 * 1024 * 1024) continue; // imagem grande demais: fica de fora
                pacote.Imagens[caminho] = Convert.ToBase64String(File.ReadAllBytes(caminho));
            }
            File.WriteAllText(janela.FileName, JsonSerializer.Serialize(pacote));
            Status("Visual exportado para " + janela.FileName);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui exportar: " + ex.Message);
        }
    }

    private async void ImportarVisual_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            var janela = new OpenFileDialog { Filter = "Visual da Ilha (*.ilha)|*.ilha" };
            if (janela.ShowDialog(this) != true) return;

            var pacote = JsonSerializer.Deserialize<Pacote>(File.ReadAllText(janela.FileName));
            if (pacote?.Config == null)
            {
                Status("Esse arquivo não é um visual da Ilha.");
                return;
            }
            var resposta = MessageBox.Show(this,
                "Trocar o visual atual pelo do arquivo? Estilo, cores, papel de parede, ilha e apps fixados passam a ser os do arquivo.",
                "Importar visual", MessageBoxButton.YesNo, MessageBoxImage.Question);
            if (resposta != MessageBoxResult.Yes) return;

            // As imagens vão para a pasta da Ilha, e a configuração passa a apontar para lá
            var importada = pacote.Config;
            string pasta = Path.Combine(Config.Pasta, "importados");
            Directory.CreateDirectory(pasta);
            foreach (var (original, base64) in pacote.Imagens)
            {
                string destino = Path.Combine(pasta, Path.GetFileName(original));
                File.WriteAllBytes(destino, Convert.FromBase64String(base64));
                if (importada.Aparencia.PapelClaro == original) importada.Aparencia.PapelClaro = destino;
                if (importada.Aparencia.PapelEscuro == original) importada.Aparencia.PapelEscuro = destino;
            }
            importada.CoresPorEstilo = _cfg.CoresPorEstilo; // os papéis de parede são deste PC
            importada.MonitorBarra = _cfg.MonitorBarra;
            importada.Monitor = _cfg.Monitor; // o monitor é deste PC, não do arquivo

            // Se o visual importado liga um estilo, guarda antes como o Windows estava, para o Padrão devolver
            bool importaEstilo = importada.EstiloAtivo != "Padrao";
            if (importaEstilo)
            {
                try { await EstadoAnterior.GuardarAsync(_cfg); }
                catch (Exception ex) { Registro.Erro(ex); }
            }
            else EstadoAnterior.Esquecer(); // o visual importado passa a ser o "normal"

            // Copia tudo para a configuração em uso
            foreach (var propriedade in typeof(Config).GetProperties())
                if (propriedade.CanRead && propriedade.CanWrite) propriedade.SetValue(_cfg, propriedade.GetValue(importada));

            _cfg.Salvar(); // grava já, com os apps fixados e widgets do arquivo importado
            MostrarNaTela();
            MontarTemas();
            MontarEstilos();
            await SalvarEAplicarAsync(lerTela: false);
            Status("Visual importado.");
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            Status("Não consegui importar: " + ex.Message);
        }
    }
}
