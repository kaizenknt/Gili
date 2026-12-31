using System.Diagnostics;
using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using Ilha.Otimizacao;

namespace Ilha;

/// <summary>Otimização de 1 clique: abre, faz tudo sozinha e mostra o resultado.</summary>
public partial class OtimizadorWindow : Window
{
    private static readonly CultureInfo PtBr = new("pt-BR");
    private readonly Config _cfg = Config.Carregar();

    public OtimizadorWindow()
    {
        InitializeComponent();
        Loaded += async (_, _) => await OtimizarAsync();
    }

    private async Task OtimizarAsync()
    {
        IProgress<string> etapa = new Progress<string>(texto => TxtEtapa.Text = texto);
        try
        {
            ulong memoriaAntes = Otimizador.MemoriaEmUso();

            long liberado = await Task.Run(() => Otimizador.LimparDisco(_cfg.OtimizarLixeira, etapa.Report));
            if (_cfg.OtimizarProfundo)
            {
                etapa.Report("Limpeza profunda do Windows (pode levar vários minutos)...");
                await Otimizador.LimpezaProfundaAsync();
            }

            etapa.Report("Liberando memória...");
            await Task.Run(Otimizador.LiberarMemoria);
            await Task.Delay(800);
            ulong memoriaDepois = Otimizador.MemoriaEmUso();

            etapa.Report("Ajustando o processador...");
            string cpu = await Otimizador.ModoAltoDesempenhoAsync();

            etapa.Report("Vendo o que está pesando...");
            var pesados = await Otimizador.ProcessosMaisPesadosAsync();

            // Resultado
            TxtTitulo.Text = "Pronto!";
            TxtEtapa.Text = "Seu PC foi otimizado.";
            TxtDisco.Text = liberado > 0 ? $"{Tamanho(liberado)} liberados" : "Nada para limpar agora";
            long diferenca = (long)memoriaAntes - (long)memoriaDepois;
            TxtMemoria.Text = $"Em uso: {Tamanho((long)memoriaAntes)} → {Tamanho((long)memoriaDepois)}"
                              + (diferenca > 0 ? $" ({Tamanho(diferenca)} a menos)" : "");
            TxtCpu.Text = cpu;
            MostrarPesados(pesados);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            TxtTitulo.Text = "Algo deu errado";
            TxtEtapa.Text = ex.Message;
        }
        finally
        {
            Progresso.Visibility = Visibility.Collapsed;
            PainelResultado.Visibility = TxtTitulo.Text == "Pronto!" ? Visibility.Visible : Visibility.Collapsed;
            BtnPronto.IsEnabled = true;
        }
    }

    private void MostrarPesados(List<ProcessoPesado> pesados)
    {
        ListaPesados.Children.Clear();
        if (pesados.Count == 0)
        {
            TxtPesadosTitulo.Text = "Nenhum programa pesando no processador agora.";
            return;
        }

        foreach (var processo in pesados)
        {
            var linha = new Grid { Margin = new Thickness(0, 0, 0, 6) };
            linha.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            linha.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            linha.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var nome = new TextBlock { Text = processo.Nome, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
            var uso = new TextBlock
            {
                Text = processo.Cpu.ToString("0.#", PtBr) + "%",
                Foreground = new SolidColorBrush(Color.FromRgb(0xC8, 0xC8, 0xC8)),
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(12, 0, 12, 0),
            };
            var fechar = new Button { Content = "Fechar", Style = (Style)FindResource("Botao"), Padding = new Thickness(12, 4, 12, 4) };
            fechar.Click += (_, _) =>
            {
                try
                {
                    using var p = Process.GetProcessById(processo.Pid);
                    p.Kill();
                    fechar.Content = "Fechado";
                }
                catch
                {
                    fechar.Content = "Não deu";
                }
                fechar.IsEnabled = false;
            };

            Grid.SetColumn(uso, 1);
            Grid.SetColumn(fechar, 2);
            linha.Children.Add(nome);
            linha.Children.Add(uso);
            linha.Children.Add(fechar);
            ListaPesados.Children.Add(linha);
        }
    }

    private static string Tamanho(long bytes)
    {
        double gb = bytes / 1024.0 / 1024 / 1024;
        return gb >= 1 ? gb.ToString("0.0", PtBr) + " GB" : (bytes / 1024.0 / 1024).ToString("0", PtBr) + " MB";
    }

    private void Pronto_Click(object sender, RoutedEventArgs e) => Close();
}
