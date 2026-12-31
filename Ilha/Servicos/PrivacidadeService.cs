using Microsoft.Win32;

namespace Ilha.Servicos;

/// <summary>
/// Descobre se algum app está usando o microfone ou a câmera agora.
/// Lê o mesmo registro que o Windows usa para mostrar o ícone de privacidade na bandeja.
/// </summary>
internal static class PrivacidadeService
{
    private const string Raiz = @"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\";

    public static bool MicrofoneEmUso() => EmUso("microphone");
    public static bool CameraEmUso() => EmUso("webcam");

    private static bool EmUso(string recurso)
    {
        try
        {
            using var chave = Registry.CurrentUser.OpenSubKey(Raiz + recurso);
            return chave != null && Verificar(chave);
        }
        catch
        {
            return false;
        }
    }

    private static bool Verificar(RegistryKey chave)
    {
        foreach (var nome in chave.GetSubKeyNames())
        {
            using var app = chave.OpenSubKey(nome);
            if (app == null) continue;

            // Programas comuns (não da Store) ficam dentro de "NonPackaged".
            if (nome == "NonPackaged")
            {
                if (Verificar(app)) return true;
                continue;
            }

            // Em uso = começou a usar e ainda não parou.
            if (app.GetValue("LastUsedTimeStop") is long fim && fim == 0 &&
                app.GetValue("LastUsedTimeStart") is long inicio && inicio > 0)
                return true;
        }
        return false;
    }
}
