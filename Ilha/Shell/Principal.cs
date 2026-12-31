using System.Diagnostics;

namespace Ilha.Shell;

/// <summary>
/// Decide se o Ilha.exe precisa ficar na memória. Tudo o que fica à mostra é do IlhaNativa.exe; este programa
/// abre quando a pessoa pede uma página dele e sai sozinho em seguida.
/// </summary>
internal static class Principal
{
    public const string Trava = @"Local\Ilha.Instancia";

    /// <summary>
    /// Com a ilha nativa no PC, nenhuma peça depende deste programa aberto: ele só vem para a Central e o otimizador.
    /// Sem ela, tudo volta a ser daqui.
    /// </summary>
    public static bool Precisa(Config cfg) => !IlhaNativa.Existe;

    /// <summary>Chamado depois de gravar a configuração: se uma peça daqui foi ligada e ninguém cuida dela, abre o programa.</summary>
    public static void Garantir(Config cfg)
    {
        try
        {
            // Sem a ilha aberta, a pessoa fechou tudo: não é para voltar sozinho
            if (!Precisa(cfg) || !IlhaNativa.Aberta) return;
            if (Mutex.TryOpenExisting(Trava, out var aberto))
            {
                aberto.Dispose();
                return;
            }
            if (Environment.ProcessPath is { } exe) Process.Start(new ProcessStartInfo(exe) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }
}
