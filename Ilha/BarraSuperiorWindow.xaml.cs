using System.Diagnostics;
using System.Globalization;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Threading;
using Ilha.Personalizacao;
using Ilha.Shell;
using Windows.System.Power;

namespace Ilha;

/// <summary>
/// Barra superior nativa: menu do sistema, app ativo, rede, som, bateria e relógio.
/// Reserva o espaço no topo da tela.
/// </summary>
public partial class BarraSuperiorWindow : Window
{
    private const double Altura = 30;

    private readonly AppBar _barra;
    private readonly DispatcherTimer _relogio = new() { Interval = TimeSpan.FromSeconds(1) };
    private readonly Action _abrirMixer, _abrirOtimizador, _abrirCentral;
    private readonly CultureInfo _ptBr = new("pt-BR");
    private readonly int _eu = Environment.ProcessId;
    private int _ciclos;

    public BarraSuperiorWindow(Func<int> monitor, Action abrirMixer, Action abrirOtimizador, Action abrirCentral)
    {
        InitializeComponent();
        Atalhos.PreencherJogos(MenuJogos); // liga/desliga direto no menu
        _abrirMixer = abrirMixer;
        _abrirOtimizador = abrirOtimizador;
        _abrirCentral = abrirCentral;
        _barra = new AppBar(this, AppBar.BordaTopo, Altura, 0, monitor);

        SourceInitialized += (_, _) =>
        {
            JanelasAbertas.ComoPecaDoSistema(this);
            _barra.Registrar();
        };
        Loaded += (_, _) =>
        {
            Fundo.ContextMenu = Atalhos.MenuPadrao(); // botão direito em qualquer ponto da barra
            Atualizar();
            _relogio.Start();
        };
        _relogio.Tick += (_, _) => Atualizar();
        Closed += (_, _) =>
        {
            _relogio.Stop();
            _barra.Dispose();
        };
    }

    public void Reposicionar() => _barra.Posicionar();

    private void MenuTarefas_Click(object sender, RoutedEventArgs e) => Atalhos.GerenciadorDeTarefas();
    private void Jogos_Click(object sender, RoutedEventArgs e) => Atalhos.PainelDeJogos();

    /// <summary>Cor própria do estilo ativo (#AARRGGBB), ou null para seguir o tema.</summary>
    public string? CorFixa { get; set; }

    public void AplicarTema(bool claro, Color acento, Paleta? paleta = null)
    {
        if (paleta == null && CorFixa != null)
        {
            Resources["BarraTexto"] = new SolidColorBrush(Colors.White);
            Resources["BarraSobreposicao"] = new SolidColorBrush(Color.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
            Fundo.Background = new SolidColorBrush(SistemaVisual.ParaCor(CorFixa));
            return;
        }

        if (paleta != null)
        {
            var fundo = SistemaVisual.ParaCor(paleta.Fundo);
            var texto = SistemaVisual.ParaCor(paleta.Texto);
            Resources["BarraTexto"] = new SolidColorBrush(texto);
            Resources["BarraSobreposicao"] = new SolidColorBrush(Color.FromArgb(0x24, texto.R, texto.G, texto.B));
            Fundo.Background = new SolidColorBrush(Color.FromArgb(0xE0, fundo.R, fundo.G, fundo.B));
            return;
        }

        Resources["BarraTexto"] = new SolidColorBrush(claro ? Color.FromRgb(0x1C, 0x1C, 0x1E) : Colors.White);
        Resources["BarraSobreposicao"] = new SolidColorBrush(claro ? Color.FromArgb(0x14, 0, 0, 0) : Color.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
        Fundo.Background = new SolidColorBrush(claro ? Color.FromArgb(0xD9, 0xF5, 0xF5, 0xF7) : Color.FromArgb(0xB3, 0x16, 0x16, 0x18));
    }

    // ------------------------------------------------------------------

    private void Atualizar()
    {
        // Relógio: "Dom 15 nov  18:30"
        var agora = DateTime.Now;
        string texto = agora.ToString("ddd d MMM", _ptBr).Replace(".", "");
        TxtRelogio.Text = char.ToUpper(texto[0]) + texto[1..] + "   " + agora.ToString("HH:mm");

        AtualizarAppAtivo();

        // Rede e bateria não precisam ser lidas todo segundo
        if (_ciclos++ % 5 == 0)
        {
            AtualizarRede();
            AtualizarBateria();
        }
    }

    private void AtualizarAppAtivo()
    {
        var janela = NativeMethods.GetForegroundWindow();
        if (janela == IntPtr.Zero) return;

        int pid = JanelasAbertas.PidDaJanela(janela);
        if (pid == _eu) return; // dock, ilha ou a própria barra: mantém o nome anterior

        string classe = JanelasAbertas.Classe(janela);
        TxtApp.Text = classe is "Progman" or "WorkerW" or "Shell_TrayWnd"
            ? "Área de trabalho"
            : JanelasAbertas.NomeDoApp(JanelasAbertas.CaminhoDoProcesso(pid));
    }

    private void AtualizarRede()
    {
        try
        {
            var ativas = NetworkInterface.GetAllNetworkInterfaces()
                .Where(n => n.OperationalStatus == OperationalStatus.Up
                            && n.NetworkInterfaceType != NetworkInterfaceType.Loopback
                            && n.NetworkInterfaceType != NetworkInterfaceType.Tunnel)
                .ToList();
            bool wifi = ativas.Any(n => n.NetworkInterfaceType == NetworkInterfaceType.Wireless80211);
            bool conectado = NetworkInterface.GetIsNetworkAvailable() && ativas.Count > 0;

            IconeRede.Text = wifi || !conectado ? "" : ""; // Wi-Fi : cabo
            IconeRede.Opacity = conectado ? 1 : 0.35;
            IconeRede.ToolTip = conectado ? (wifi ? "Conectado ao Wi-Fi" : "Conectado por cabo") : "Sem internet";
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    private void AtualizarBateria()
    {
        try
        {
            if (PowerManager.BatteryStatus == BatteryStatus.NotPresent)
            {
                PainelBateria.Visibility = Visibility.Collapsed;
                return;
            }
            PainelBateria.Visibility = Visibility.Visible;
            bool carregando = PowerManager.PowerSupplyStatus != PowerSupplyStatus.NotPresent;
            IconeBateria.Text = carregando ? "" : "";
            TxtBateria.Text = $"{PowerManager.RemainingChargePercent}%";
        }
        catch
        {
            PainelBateria.Visibility = Visibility.Collapsed;
        }
    }

    // ------------------------------------------------------------------
    // Menu e botões
    // ------------------------------------------------------------------

    private void BtnMenu_Click(object sender, RoutedEventArgs e)
    {
        if (BtnMenu.ContextMenu == null) return;
        BtnMenu.ContextMenu.PlacementTarget = BtnMenu;
        BtnMenu.ContextMenu.Placement = PlacementMode.Bottom;
        BtnMenu.ContextMenu.IsOpen = true;
    }

    private void MenuCentral_Click(object sender, RoutedEventArgs e) => _abrirCentral();
    private void MenuOtimizar_Click(object sender, RoutedEventArgs e) => _abrirOtimizador();
    private void MenuMixer_Click(object sender, RoutedEventArgs e) => _abrirMixer();
    private void Relogio_Click(object sender, RoutedEventArgs e) => Teclado.WinMais('N');

    private void MenuConfiguracoes_Click(object sender, RoutedEventArgs e)
    {
        try { Process.Start(new ProcessStartInfo("ms-settings:") { UseShellExecute = true }); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void MenuBloquear_Click(object sender, RoutedEventArgs e) => LockWorkStation();

    private void MenuSuspender_Click(object sender, RoutedEventArgs e) => SetSuspendState(false, false, false);

    private void MenuReiniciar_Click(object sender, RoutedEventArgs e)
    {
        if (MessageBox.Show("Reiniciar o computador agora?", "Reiniciar", MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes)
            Desligamento("/r /t 0");
    }

    private void MenuDesligar_Click(object sender, RoutedEventArgs e)
    {
        if (MessageBox.Show("Desligar o computador agora?", "Desligar", MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes)
            Desligamento("/s /t 0");
    }

    private static void Desligamento(string argumentos)
    {
        try { Process.Start(new ProcessStartInfo("shutdown", argumentos) { CreateNoWindow = true, UseShellExecute = false }); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    [DllImport("user32.dll")]
    private static extern bool LockWorkStation();

    [DllImport("powrprof.dll")]
    private static extern bool SetSuspendState(bool hibernate, bool forceCritical, bool disableWakeEvent);
}
