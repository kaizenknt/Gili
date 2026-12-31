using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using NAudio.CoreAudioApi;

namespace Ilha;

/// <summary>
/// Mixer de volume próprio: aparece logo abaixo da ilha, com o volume geral
/// e um controle para cada app que está tocando som. Fecha ao clicar fora.
/// </summary>
public partial class MixerWindow : Window
{
    private readonly MMDeviceEnumerator _enumerador = new();
    private MMDevice? _dispositivo;
    private bool _atualizando;

    /// <param name="fecharAoPerderFoco">Falso quando aberto pelo atalho do Iniciar (janela "normal").</param>
    public MixerWindow(bool fecharAoPerderFoco = true)
    {
        InitializeComponent();
        Loaded += (_, _) =>
        {
            Posicionar();
            Carregar();
            Activate();
        };
        if (fecharAoPerderFoco)
            Deactivated += (_, _) => Close();
        KeyDown += (_, e) => { if (e.Key == System.Windows.Input.Key.Escape) Close(); };
        Closed += (_, _) =>
        {
            _dispositivo?.Dispose();
            _enumerador.Dispose();
        };
    }

    private void Posicionar()
    {
        // Logo abaixo da ilha, no centro de cima da tela principal
        Left = (SystemParameters.PrimaryScreenWidth - ActualWidth) / 2;
        Top = SystemParameters.WorkArea.Top + 48; // a barra superior (estilo Mac) empurra para baixo
    }

    private void Carregar()
    {
        _atualizando = true;
        try
        {
            _dispositivo = _enumerador.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            var geral = _dispositivo.AudioEndpointVolume;
            SliderGeral.Value = Math.Round(geral.MasterVolumeLevelScalar * 100);
            TxtGeral.Text = $"{(int)SliderGeral.Value}%";
            BtnMudoGeral.Content = geral.Mute ? "" : "";

            MontarApps();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            TxtNenhumApp.Text = "Nenhum dispositivo de som encontrado.";
            TxtNenhumApp.Visibility = Visibility.Visible;
        }
        finally
        {
            _atualizando = false;
        }
    }

    private void MontarApps()
    {
        ListaApps.Children.Clear();
        if (_dispositivo == null) return;

        var gerenciador = _dispositivo.AudioSessionManager;
        gerenciador.RefreshSessions();
        var sessoes = gerenciador.Sessions;

        // Um app pode ter várias sessões (ex.: navegador): junta por processo
        var porProcesso = new Dictionary<uint, List<AudioSessionControl>>();
        for (int i = 0; i < sessoes.Count; i++)
        {
            var sessao = sessoes[i];
            if (sessao.State == NAudio.CoreAudioApi.Interfaces.AudioSessionState.AudioSessionStateExpired) continue;
            uint pid = sessao.IsSystemSoundsSession ? 0 : sessao.GetProcessID;
            if (!porProcesso.TryGetValue(pid, out var lista)) porProcesso[pid] = lista = new List<AudioSessionControl>();
            lista.Add(sessao);
        }

        foreach (var (pid, lista) in porProcesso.OrderBy(p => p.Key == 0 ? 1 : 0))
            ListaApps.Children.Add(CriarLinha(pid, lista));

        TxtNenhumApp.Visibility = porProcesso.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private FrameworkElement CriarLinha(uint pid, List<AudioSessionControl> sessoes)
    {
        string nome = "Sons do sistema";
        ImageSource? icone = null;
        if (pid != 0)
        {
            try
            {
                using var processo = Process.GetProcessById((int)pid);
                nome = processo.ProcessName;
                string? caminho = processo.MainModule?.FileName;
                if (caminho != null)
                {
                    var descricao = FileVersionInfo.GetVersionInfo(caminho).FileDescription;
                    if (!string.IsNullOrWhiteSpace(descricao)) nome = descricao;
                    icone = IconeDoArquivo(caminho);
                }
            }
            catch
            {
                // processo protegido ou já fechou
            }
        }

        var principal = sessoes[0].SimpleAudioVolume;

        var linha = new Grid { Margin = new Thickness(0, 0, 0, 10) };
        linha.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(34) });
        linha.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        linha.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(44) });
        linha.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        linha.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        // Ícone (clicar silencia o app)
        var botao = new Button
        {
            Style = (Style)FindResource("BotaoIcone"),
            ToolTip = "Silenciar " + nome,
            Content = icone != null
                ? (UIElement)new Image { Source = icone, Width = 22, Height = 22, Opacity = principal.Mute ? 0.35 : 1 }
                : new TextBlock { Text = pid == 0 ? "" : "", FontFamily = (FontFamily)FindResource("Icones"), Opacity = principal.Mute ? 0.35 : 1 },
        };
        Grid.SetRowSpan(botao, 2);
        linha.Children.Add(botao);

        var texto = new TextBlock
        {
            Text = nome,
            FontSize = 12,
            Foreground = new SolidColorBrush(Color.FromRgb(0xC8, 0xC8, 0xC8)),
            TextTrimming = TextTrimming.CharacterEllipsis,
            Margin = new Thickness(8, 0, 0, 0),
        };
        Grid.SetColumn(texto, 1);
        linha.Children.Add(texto);

        var slider = new Slider
        {
            Minimum = 0,
            Maximum = 100,
            Value = Math.Round(principal.Volume * 100),
            IsMoveToPointEnabled = true,
            Margin = new Thickness(8, 2, 8, 0),
        };
        Grid.SetColumn(slider, 1);
        Grid.SetRow(slider, 1);
        linha.Children.Add(slider);

        var porcentagem = new TextBlock
        {
            Text = $"{(int)slider.Value}%",
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Center,
        };
        Grid.SetColumn(porcentagem, 2);
        Grid.SetRow(porcentagem, 1);
        linha.Children.Add(porcentagem);

        slider.ValueChanged += (_, e) =>
        {
            porcentagem.Text = $"{(int)e.NewValue}%";
            foreach (var s in sessoes)
            {
                try { s.SimpleAudioVolume.Volume = (float)(e.NewValue / 100); }
                catch { }
            }
        };

        botao.Click += (_, _) =>
        {
            bool mudo = !principal.Mute;
            foreach (var s in sessoes)
            {
                try { s.SimpleAudioVolume.Mute = mudo; }
                catch { }
            }
            if (botao.Content is UIElement elemento) elemento.Opacity = mudo ? 0.35 : 1;
        };

        return linha;
    }

    private void SliderGeral_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (TxtGeral == null) return;
        TxtGeral.Text = $"{(int)e.NewValue}%";
        if (_atualizando || _dispositivo == null) return;
        try { _dispositivo.AudioEndpointVolume.MasterVolumeLevelScalar = (float)(e.NewValue / 100); }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void MudoGeral_Click(object sender, RoutedEventArgs e)
    {
        if (_dispositivo == null) return;
        try
        {
            var geral = _dispositivo.AudioEndpointVolume;
            geral.Mute = !geral.Mute;
            BtnMudoGeral.Content = geral.Mute ? "" : "";
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void ConfigSom_Click(object sender, RoutedEventArgs e)
    {
        try { Process.Start(new ProcessStartInfo("ms-settings:apps-volume") { UseShellExecute = true }); }
        catch (Exception ex) { Registro.Erro(ex); }
        Close();
    }

    // ---- Ícone do programa ----

    private static ImageSource? IconeDoArquivo(string caminho)
    {
        var info = new SHFILEINFO();
        IntPtr resultado = SHGetFileInfo(caminho, 0, ref info, (uint)Marshal.SizeOf<SHFILEINFO>(), SHGFI_ICON | SHGFI_LARGEICON);
        if (resultado == IntPtr.Zero || info.hIcon == IntPtr.Zero) return null;
        try
        {
            var imagem = Imaging.CreateBitmapSourceFromHIcon(info.hIcon, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
            imagem.Freeze();
            return imagem;
        }
        finally
        {
            DestroyIcon(info.hIcon);
        }
    }

    private const uint SHGFI_ICON = 0x100, SHGFI_LARGEICON = 0x0;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SHFILEINFO
    {
        public IntPtr hIcon;
        public int iIcon;
        public uint dwAttributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string szDisplayName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string szTypeName;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, EntryPoint = "SHGetFileInfoW")]
    private static extern IntPtr SHGetFileInfo(string path, uint attributes, ref SHFILEINFO info, uint size, uint flags);

    [DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr icon);
}
