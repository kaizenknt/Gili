using System.Diagnostics;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;

namespace Ilha;

/// <summary>
/// Página "Atualizações": pede ao IlhaNativa.exe que procure ou instale a versão nova e mostra o andamento,
/// que ele escreve no atualizacao.json. Na hora da troca ele fecha esta janela e a abre de novo.
/// </summary>
public partial class CentralWindow
{
    private sealed class Andamento
    {
        public string Estado { get; set; } = "";
        public string Texto { get; set; } = "";
        public double Parte { get; set; }
        public int Versao { get; set; }
        public int Processo { get; set; }
        public List<string> Novidades { get; set; } = new();
    }

    private readonly DispatcherTimer _acompanhar = new() { Interval = TimeSpan.FromMilliseconds(350) };
    private DateTime _pedidoEm;
    private bool _haVersaoNova;

    private static string PastaDoPrograma => Path.GetDirectoryName(Environment.ProcessPath) ?? AppContext.BaseDirectory;

    private void MontarAtualizacoes()
    {
        int versao = 0;
        try
        {
            string arquivo = Path.Combine(PastaDoPrograma, "versao.json");
            if (File.Exists(arquivo))
            {
                using var json = JsonDocument.Parse(File.ReadAllText(arquivo));
                versao = json.RootElement.GetProperty("versao").GetInt32();
            }
        }
        catch (Exception ex) { Registro.Erro(ex); }
        VersaoDaqui.Text = versao > 0 ? $"Versão {versao}" : "Compilada neste PC";
        _acompanhar.Tick += (_, _) => MostrarAndamento();
        MostrarAndamento();
    }

    private void Atualizar_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            string pedido = _haVersaoNova ? "agora" : "procurar";
            using var _ = Process.Start(new ProcessStartInfo(Path.Combine(PastaDoPrograma, "IlhaNativa.exe"), "--atualizar " + pedido)
            { UseShellExecute = false });
            _pedidoEm = DateTime.UtcNow;
            BtnAtualizar.IsEnabled = false;
            AndamentoDaAtualizacao.Text = _haVersaoNova ? "Começando..." : "Procurando...";
            _acompanhar.Start();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            AndamentoDaAtualizacao.Text = "Não consegui começar: " + ex.Message;
        }
    }

    private void MostrarAndamento()
    {
        string arquivo = Path.Combine(Config.Pasta, "atualizacao.json");
        Andamento? a = null;
        DateTime quando = default;
        try
        {
            if (File.Exists(arquivo))
            {
                quando = File.GetLastWriteTimeUtc(arquivo);
                a = JsonSerializer.Deserialize<Andamento>(File.ReadAllText(arquivo));
            }
        }
        catch (Exception ex) when (ex is IOException or JsonException or UnauthorizedAccessException) { return; } // está sendo trocado agora
        bool esperandoResposta = a == null || quando < _pedidoEm.AddSeconds(-1);
        if (esperandoResposta && DateTime.UtcNow - _pedidoEm < TimeSpan.FromSeconds(10)) return;

        bool trabalhando = a is { Estado: "procurando" or "baixando" or "trocando" or "permissao" } && Vivo(a.Processo);
        // Recusou a permissão, ou o programa parou no meio
        bool parou = a is { Estado: "procurando" or "baixando" or "trocando" or "permissao" } && !trabalhando;
        if (parou && a!.Estado == "permissao" && DateTime.UtcNow - quando < TimeSpan.FromSeconds(60) && _acompanhar.IsEnabled) return;

        _haVersaoNova = a is { Estado: "nova" or "recusada" or "erro" or "esperando" or "permissao", Versao: > 0 };
        BtnAtualizar.Content = _haVersaoNova ? "Atualizar agora" : "Procurar atualizações";
        BtnAtualizar.IsEnabled = !trabalhando;
        AndamentoDaAtualizacao.Text = a switch
        {
            null => "Clique para ver se há uma versão nova.",
            { Estado: "nova" } => $"A versão {a.Versao} está pronta para instalar.",
            { Estado: "recusada" } => $"A versão {a.Versao} não abriu direito neste PC, e a de antes voltou.",
            _ when parou => "A última procura não terminou. Clique para tentar de novo.",
            _ => a.Texto,
        };
        ProgressoDaAtualizacao.Visibility = trabalhando ? Visibility.Visible : Visibility.Collapsed;
        ProgressoDaAtualizacao.IsIndeterminate = a is not { Estado: "baixando" };
        ProgressoDaAtualizacao.Value = a?.Parte ?? 0;

        if (a is { Novidades.Count: > 0 })
        {
            TituloNovidades.Text = $"Novidades da versão {a.Versao}";
            ListaNovidades.Children.Clear();
            foreach (string novidade in a.Novidades.Take(12))
                ListaNovidades.Children.Add(new TextBlock { Text = novidade, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 6) });
        }
        CartaoNovidades.Visibility = a is { Novidades.Count: > 0 } ? Visibility.Visible : Visibility.Collapsed;

        if (trabalhando) _acompanhar.Start();
        else _acompanhar.Stop();
    }

    private static bool Vivo(int processo)
    {
        try
        {
            using var p = Process.GetProcessById(processo);
            return p.ProcessName.Equals("IlhaNativa", StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception ex) when (ex is ArgumentException or InvalidOperationException) { return false; }
    }
}
