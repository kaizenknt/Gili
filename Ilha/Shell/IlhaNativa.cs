using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Ilha.Shell;

/// <summary>
/// Abre e acompanha o IlhaNativa.exe: a ilha e a barra de cima feitas em Rust, desenhadas pelo compositor do Windows.
/// Quando este programa não tem mais nada para fazer, ele se despede e sai da memória; ela continua sozinha.
/// Se ela cair, abre de novo; se cair várias vezes seguidas, desiste e avisa, e a ilha antiga assume.
/// </summary>
internal sealed class IlhaNativa : IDisposable
{
    private const int CodigoFechada = 10; // a pessoa escolheu "Fechar a ilha" no menu

    private readonly IntPtr _janela;
    private readonly Action _fechada, _desistiu;
    private DateTime _abriuEm;
    private int _quedas;
    private bool _encerrando;

    private static string Caminho =>
        Path.Combine(Path.GetDirectoryName(Environment.ProcessPath) ?? AppContext.BaseDirectory, "IlhaNativa.exe");

    /// <summary>A janela dela que recebe mensagens, ou zero se não está aberta.</summary>
    private static IntPtr JanelaDela => FindWindow("Ilha.Nativa", "Ilha (toque)");
    public static bool Aberta => JanelaDela != IntPtr.Zero;

    /// <summary>O programa está na mesma pasta do Ilha.exe?</summary>
    public static bool Existe => File.Exists(Caminho);

    /// <param name="janela">A janela que recebe os pedidos dela (abrir o mixer, a Central...).</param>
    /// <param name="fechada">A pessoa fechou a ilha pelo menu dela.</param>
    /// <param name="desistiu">Não conseguiu ficar aberta.</param>
    public IlhaNativa(IntPtr janela, Action fechada, Action desistiu)
    {
        _janela = janela;
        _fechada = fechada;
        _desistiu = desistiu;
    }

    public void Abrir()
    {
        if (_encerrando) return;
        try
        {
            // Já estava aberta, sozinha: só passa a acompanhar
            if (Avisar("Ilha.Principal", _janela, Environment.ProcessId))
            {
                GetWindowThreadProcessId(JanelaDela, out uint pid);
                var dela = Process.GetProcessById((int)pid);
                dela.EnableRaisingEvents = true;
                dela.Exited += (_, _) => AoSair(dela);
                _abriuEm = DateTime.UtcNow;
                return;
            }

            var processo = new Process
            {
                StartInfo = new ProcessStartInfo(Caminho, $"--pai {Environment.ProcessId} --janela {_janela.ToInt64()}") { UseShellExecute = false },
                EnableRaisingEvents = true,
            };
            processo.Exited += (_, _) => AoSair(processo);
            _abriuEm = DateTime.UtcNow;
            processo.Start();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _desistiu();
        }
    }

    private async void AoSair(Process processo)
    {
        try
        {
            if (_encerrando) return;
            int codigo = Codigo(processo);
            processo.Dispose();
            if (codigo == CodigoFechada)
            {
                _fechada();
                return;
            }

            _quedas = DateTime.UtcNow - _abriuEm > TimeSpan.FromMinutes(1) ? 1 : _quedas + 1;
            Registro.Info($"A ilha nativa fechou sozinha (código {codigo}, {_quedas}ª vez seguida).");
            if (_quedas >= 4)
            {
                _desistiu();
                return;
            }
            await Task.Delay(700);
            Abrir();
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _desistiu();
        }
    }

    private static int Codigo(Process processo)
    {
        try { return processo.ExitCode; }
        catch (InvalidOperationException) { return -1; } // não fomos nós que a abrimos
    }

    /// <summary>Avisa que este programa vai sair e ela deve continuar. Falso se ela não respondeu: aí é melhor ficar.</summary>
    public bool Despedir()
    {
        if (DateTime.UtcNow - _abriuEm < TimeSpan.FromSeconds(8) || !Avisar("Ilha.Adeus", IntPtr.Zero, 0)) return false;
        _encerrando = true;
        return true;
    }

    /// <summary>Manda a mensagem e espera ela confirmar.</summary>
    private static bool Avisar(string mensagem, IntPtr w, int l)
    {
        IntPtr dela = JanelaDela;
        const uint SeTravarDesiste = 2;
        return dela != IntPtr.Zero
            && SendMessageTimeout(dela, RegisterWindowMessage(mensagem), w, l, SeTravarDesiste, 2000, out IntPtr resposta) != IntPtr.Zero
            && resposta == 1;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "FindWindowW")]
    private static extern IntPtr FindWindow(string classe, string titulo);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "RegisterWindowMessageW")]
    private static extern uint RegisterWindowMessage(string nome);
    [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    private static extern IntPtr SendMessageTimeout(IntPtr janela, uint mensagem, IntPtr w, IntPtr l, uint jeito, uint ms, out IntPtr resposta);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr janela, out uint pid);

    /// <summary>
    /// Só para de acompanhar. Ela fecha sozinha quando este programa termina; encerrada à força,
    /// não devolveria ao Windows o espaço da barra de cima.
    /// </summary>
    public void Dispose() => _encerrando = true;
}
