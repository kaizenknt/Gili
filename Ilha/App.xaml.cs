using System.Windows;

namespace Ilha;

public partial class App : Application
{
    private Mutex? _instancia;

    private async Task AtivarEstiloESairAsync(string id)
    {
        try
        {
            ShutdownMode = ShutdownMode.OnExplicitShutdown;
            if (Ilha.Personalizacao.Estilos.Todos.FirstOrDefault(x => x.Id == id) is { } qual)
                await new CentralWindow().AtivarEstiloAsync(qual);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        Shutdown();
    }

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        // Um erro inesperado não deve derrubar a ilha.
        DispatcherUnhandledException += (_, ev) =>
        {
            Registro.Erro(ev.Exception);
            ev.Handled = true;
        };

        // Menus, caixas e barras de rolagem sempre no visual moderno. Sem isto, quando o tema de
        // janelas em uso não é o original do Windows, o WPF cai no visual "clássico" (cinza, anos 90).
        try
        {
            Resources.MergedDictionaries.Add(new ResourceDictionary
            {
                Source = new Uri("/PresentationFramework.Aero2;component/themes/aero2.normalcolor.xaml", UriKind.Relative),
            });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }

        // Tema de janelas gerado por uma versão antiga (nome de arquivo errado): troca pelo certo
        Ilha.Personalizacao.EstilosVisuais.ConsertarNomeAntigo();

        // Menus de clique direito sempre fecham ao clicar fora (veja MenusQueFecham)
        MenusQueFecham.Registrar();

        // "Ilha.exe --aquecer": a ilha chama uma vez depois de ligar. Monta a Central sem mostrar e sai,
        // para o Windows já ter tudo lido e examinado quando a pessoa abrir de verdade.
        if (TemArgumento(e.Args, "--aquecer"))
        {
            try
            {
                // Na primeiríssima vez a Central anota como o Windows está: isso é só com a pessoa abrindo
                if (Config.Carregar().Aparencia.Inicializada)
                    new System.Windows.Interop.WindowInteropHelper(new CentralWindow()).EnsureHandle();
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
            Environment.Exit(0);
        }

        // "Ilha.exe --mixer" abre o mixer de volume.
        if (TemArgumento(e.Args, "--mixer"))
        {
            var mixer = new MixerWindow();
            MainWindow = mixer;
            mixer.Show();
            return;
        }

        // "Ilha.exe --jogos" abre o painel "Jogos e desempenho" (usado pelo menu da ilha nativa).
        if (TemArgumento(e.Args, "--jogos"))
        {
            PainelRapidoWindow.Alternar();
            if (Windows.Count == 0) Shutdown(); // não conseguiu abrir: não fica rodando à toa
            return;
        }

        // "Ilha.exe --balao tarefas" abre só o balão de um widget do dock e sai quando ele fecha.
        int balao = Array.FindIndex(e.Args, a => a.Equals("--balao", StringComparison.OrdinalIgnoreCase));
        if (balao >= 0)
        {
            if (balao + 1 < e.Args.Length) Ilha.Widgets.CatalogoDeWidgets.AbrirBalao(e.Args[balao + 1]);
            if (Windows.Count == 0) Shutdown();
            return;
        }

        // "Ilha.exe --modo" põe o Windows no modo (claro ou escuro) que está na configuração.
        if (TemArgumento(e.Args, "--modo"))
        {
            Ilha.Personalizacao.SistemaVisual.AplicarModoEscolhido();
            Shutdown();
            return;
        }

        // "Ilha.exe --estilo Mac" ativa um estilo sem mostrar nada (o código de um visual, na ilha).
        int estilo = Array.FindIndex(e.Args, a => a.Equals("--estilo", StringComparison.OrdinalIgnoreCase));
        if (estilo >= 0)
        {
            _ = AtivarEstiloESairAsync(estilo + 1 < e.Args.Length ? e.Args[estilo + 1] : "");
            return;
        }

        // "Ilha.exe --otimizar" otimiza o PC (precisa de administrador).
        if (TemArgumento(e.Args, "--otimizar"))
        {
            if (!EhAdministrador())
            {
                try
                {
                    if (Environment.ProcessPath is { } exe)
                        System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(exe, "--otimizar")
                        { UseShellExecute = true, Verb = "runas" });
                }
                catch
                {
                    // a pessoa recusou a permissão
                }
                Shutdown();
                return;
            }
            var otimizador = new OtimizadorWindow();
            MainWindow = otimizador;
            otimizador.Show();
            return;
        }

        // "Ilha.exe --limpar": limpeza silenciosa dos arquivos temporários (usada pela tarefa semanal).
        if (TemArgumento(e.Args, "--limpar"))
        {
            try
            {
                long liberado = Ilha.Otimizacao.Otimizador.LimparDisco(Config.Carregar().OtimizarLixeira, _ => { });
                Registro.Info($"Limpeza semanal: {liberado / (1024 * 1024)} MB liberados.");
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
            Shutdown();
            return;
        }

        // "Ilha.exe --rede guardar|reinstalar": cópia de segurança dos drivers de rede (precisa de administrador).
        int rede = Array.FindIndex(e.Args, a => a.Equals("--rede", StringComparison.OrdinalIgnoreCase));
        if (rede >= 0)
        {
            if (EhAdministrador() && rede + 1 < e.Args.Length)
            {
                string resultado = e.Args[rede + 1] == "reinstalar"
                    ? Ilha.Otimizacao.DriversDeRede.Reinstalar()
                    : Ilha.Otimizacao.DriversDeRede.Guardar();
                MessageBox.Show(resultado, "Drivers de rede", MessageBoxButton.OK, MessageBoxImage.Information);
            }
            Shutdown();
            return;
        }

        // "Ilha.exe --drivers" procura e instala drivers pelo Windows Update (precisa de administrador).
        if (TemArgumento(e.Args, "--drivers"))
        {
            if (!EhAdministrador())
            {
                Shutdown(); // só abre pela Central, que já pede a permissão
                return;
            }
            int onde = Array.FindIndex(e.Args, a => a.Equals("--drivers", StringComparison.OrdinalIgnoreCase));
            var drivers = new DriversWindow(onde + 1 < e.Args.Length ? e.Args[onde + 1] : "");
            MainWindow = drivers;
            drivers.Show();
            return;
        }

        // "Ilha.exe --recursos lista" aplica, como administrador, opções do Windows escolhidas na Central.
        int recursos = Array.FindIndex(e.Args, a => a.Equals("--recursos", StringComparison.OrdinalIgnoreCase));
        if (recursos >= 0)
        {
            if (EhAdministrador() && recursos + 1 < e.Args.Length)
                Ilha.Otimizacao.RecursosDoWindows.AplicarComoAdmin(e.Args[recursos + 1]);
            Shutdown();
            return;
        }

        // "Ilha.exe --config [seção]" abre a Central de Personalização.
        int indice = Array.FindIndex(e.Args, a => a.Equals("--config", StringComparison.OrdinalIgnoreCase));
        if (indice >= 0)
        {
            string? secao = indice + 1 < e.Args.Length ? e.Args[indice + 1] : null;
            var central = new CentralWindow(secao);
            MainWindow = central;
            central.Show();
            return;
        }

        // A ilha nunca deve rodar como administrador: o Windows bloqueia arrastar coisas
        // de programas normais (Explorador, Iniciar) para janelas de administrador.
        if (EhAdministrador() && ReabrirComoUsuarioNormal())
        {
            Shutdown();
            return;
        }

        // Só uma ilha por usuário.
        _instancia = new Mutex(true, Ilha.Shell.Principal.Trava, out bool primeira);
        if (!primeira)
        {
            Shutdown();
            return;
        }

        var ilha = new IslandWindow();
        MainWindow = ilha;
        ilha.Show();
    }

    private static bool TemArgumento(string[] argumentos, string nome) =>
        argumentos.Any(a => a.Equals(nome, StringComparison.OrdinalIgnoreCase));

    /// <summary>Abre a ilha de novo pelo Explorer (que roda como usuário normal).</summary>
    private static bool ReabrirComoUsuarioNormal()
    {
        try
        {
            // Evita ficar reabrindo sem parar se o próprio Explorer estiver como administrador
            string marca = Path.Combine(Config.Pasta, "reabriu.txt");
            if (File.Exists(marca) && DateTime.Now - File.GetLastWriteTime(marca) < TimeSpan.FromSeconds(30))
                return false;
            Directory.CreateDirectory(Config.Pasta);
            File.WriteAllText(marca, DateTime.Now.ToString("O"));

            // 1º: a tarefa agendada da instalação (sempre roda como usuário normal)
            var tarefa = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(
                "schtasks.exe", "/run /tn \"\\Personalizacao\\Ilha\"")
            {
                UseShellExecute = false,
                CreateNoWindow = true,
            });
            if (tarefa != null && tarefa.WaitForExit(5000) && tarefa.ExitCode == 0) return true;

            // 2º: pelo Explorer
            if (Environment.ProcessPath is not { } exe) return false;
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("explorer.exe", $"\"{exe}\"")
            {
                UseShellExecute = false,
            });
            return true;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return false;
        }
    }

    internal static bool EhAdministrador()
    {
        using var identidade = System.Security.Principal.WindowsIdentity.GetCurrent();
        return new System.Security.Principal.WindowsPrincipal(identidade)
            .IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _instancia?.Dispose();
        base.OnExit(e);
    }
}

/// <summary>
/// A ilha, o dock e a barra nunca "pegam o foco" (para não roubar o do seu programa).
/// Por isso o Windows às vezes não avisa o menu de clique direito que você clicou fora,
/// e ele fica aberto. Enquanto um menu está aberto, aqui se confere (de leve, poucas vezes
/// por segundo) se você clicou fora dele ou trocou de janela, e então ele se fecha.
/// Não mexe no foco: mexer no foco fechava o menu logo ao abrir.
/// </summary>
internal static class MenusQueFecham
{
    public static void Registrar()
    {
        EventManager.RegisterClassHandler(typeof(System.Windows.Controls.ContextMenu),
            System.Windows.Controls.ContextMenu.OpenedEvent, new RoutedEventHandler(AoAbrir));
    }

    private static void AoAbrir(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.ContextMenu menu) return;
        IntPtr frente = GetForegroundWindow();
        bool botaoJaSolto = false;

        var vigia = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(120) };
        vigia.Tick += (_, _) =>
        {
            if (!menu.IsOpen) { vigia.Stop(); return; }

            // Outra janela foi para a frente (Alt+Tab, tecla Windows, clique em outro programa)
            var fonteMenu = PresentationSource.FromVisual(menu) as System.Windows.Interop.HwndSource;
            IntPtr agora = GetForegroundWindow();
            if (agora != frente && agora != (fonteMenu?.Handle ?? IntPtr.Zero)) { menu.IsOpen = false; return; }

            // Clique fora do menu (espera soltar o clique que abriu o menu)
            bool apertado = (GetAsyncKeyState(0x01) & 0x8000) != 0 || (GetAsyncKeyState(0x02) & 0x8000) != 0;
            if (!apertado) { botaoJaSolto = true; return; }
            if (!botaoJaSolto) return;
            if (PresentationSource.FromVisual(menu) is System.Windows.Interop.HwndSource fonte
                && GetWindowRect(fonte.Handle, out var r) && GetCursorPos(out var p)
                && (p.X < r.Left || p.X > r.Right || p.Y < r.Top || p.Y > r.Bottom)
                && !SobreSubmenu(p))
                menu.IsOpen = false;
        };
        vigia.Start();
        menu.Closed += Parar;

        void Parar(object? s, RoutedEventArgs a)
        {
            menu.Closed -= Parar;
            vigia.Stop();
        }
    }

    /// <summary>O ponteiro está em cima de um submenu (outra janelinha de menu nossa)?</summary>
    private static bool SobreSubmenu(Ponto p)
    {
        try
        {
            IntPtr alvo = WindowFromPoint(p);
            return alvo != IntPtr.Zero
                && System.Windows.Interop.HwndSource.FromHwnd(alvo)?.RootVisual?.GetType().Name == "PopupRoot";
        }
        catch { return false; }
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern IntPtr WindowFromPoint(Ponto p);

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    private struct Retangulo { public int Left, Top, Right, Bottom; }

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    private struct Ponto { public int X, Y; }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern short GetAsyncKeyState(int tecla);

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hwnd, out Retangulo r);

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool GetCursorPos(out Ponto p);
}
