using NAudio.CoreAudioApi;
using NAudio.CoreAudioApi.Interfaces;

namespace Ilha.Servicos;

/// <summary>
/// Avisa quando o volume do sistema muda (teclado, mouse, qualquer app)
/// e acompanha a troca do dispositivo de som padrão (ex.: plugar um fone).
/// </summary>
public sealed class VolumeService : IMMNotificationClient, IDisposable
{
    private MMDeviceEnumerator? _enumerador;
    private MMDevice? _dispositivo;

    /// <summary>Volume de 0 a 1 e se está no mudo.</summary>
    public event Action<float, bool>? Mudou;

    public void Iniciar()
    {
        _enumerador = new MMDeviceEnumerator();
        _enumerador.RegisterEndpointNotificationCallback(this);
        Conectar();
    }

    private void Conectar()
    {
        try
        {
            if (_dispositivo != null)
            {
                _dispositivo.AudioEndpointVolume.OnVolumeNotification -= AoNotificar;
                _dispositivo.Dispose();
                _dispositivo = null;
            }

            _dispositivo = _enumerador?.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            if (_dispositivo != null)
                _dispositivo.AudioEndpointVolume.OnVolumeNotification += AoNotificar;
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            // Nenhum dispositivo de som (comum em máquinas virtuais): não é erro
            _dispositivo = null;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _dispositivo = null;
        }
    }

    /// <summary>Se há um dispositivo de som para controlar.</summary>
    public bool Disponivel => _dispositivo != null;

    /// <summary>Volume atual (0 a 1).</summary>
    public float Nivel
    {
        get
        {
            try { return _dispositivo?.AudioEndpointVolume.MasterVolumeLevelScalar ?? 0f; }
            catch { return 0f; }
        }
    }

    public bool EstaMudo
    {
        get
        {
            try { return _dispositivo?.AudioEndpointVolume.Mute ?? false; }
            catch { return false; }
        }
    }

    /// <summary>Sobe ou desce o volume em passos de 2%, como o Windows faz.</summary>
    public void Mudar(float passo)
    {
        try
        {
            var controle = _dispositivo?.AudioEndpointVolume;
            if (controle == null) return;
            if (passo > 0 && controle.Mute) controle.Mute = false;
            float novo = MathF.Round((controle.MasterVolumeLevelScalar + passo) * 50f) / 50f;
            controle.MasterVolumeLevelScalar = Math.Clamp(novo, 0f, 1f);
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    public void AlternarMudo()
    {
        try
        {
            var controle = _dispositivo?.AudioEndpointVolume;
            if (controle != null) controle.Mute = !controle.Mute;
        }
        catch (Exception ex) { Registro.Erro(ex); }
    }

    private void AoNotificar(AudioVolumeNotificationData dados)
        => Mudou?.Invoke(dados.MasterVolume, dados.Muted);

    // --- IMMNotificationClient ---

    public void OnDefaultDeviceChanged(DataFlow flow, Role role, string defaultDeviceId)
    {
        if (flow == DataFlow.Render && role == Role.Multimedia)
        {
            // Não reconectar dentro do callback do Windows.
            Task.Run(async () =>
            {
                await Task.Delay(300);
                Conectar();
            });
        }
    }

    public void OnDeviceStateChanged(string deviceId, DeviceState newState) => ReconectarSeFaltar();
    public void OnDeviceAdded(string pwstrDeviceId) => ReconectarSeFaltar();

    /// <summary>Se não havia som (ex.: máquina virtual), tenta de novo quando um dispositivo aparece.</summary>
    private void ReconectarSeFaltar()
    {
        if (_dispositivo != null) return;
        Task.Run(async () =>
        {
            await Task.Delay(500);
            Conectar();
        });
    }
    public void OnDeviceRemoved(string deviceId) { }
    public void OnPropertyValueChanged(string pwstrDeviceId, PropertyKey key) { }

    public void Dispose()
    {
        try
        {
            if (_dispositivo != null)
            {
                _dispositivo.AudioEndpointVolume.OnVolumeNotification -= AoNotificar;
                _dispositivo.Dispose();
            }
            _enumerador?.UnregisterEndpointNotificationCallback(this);
            _enumerador?.Dispose();
        }
        catch
        {
        }
    }
}
