using Windows.System.Power;

namespace Ilha.Servicos;

/// <summary>Bateria e carregador (em PCs de mesa, sem bateria, fica em silêncio).</summary>
public sealed class BatteryService
{
    private bool _conectadoAnterior;

    /// <summary>Porcentagem e se o carregador está conectado.</summary>
    public event Action<int, bool>? CarregadorMudou;

    public bool TemBateria => PowerManager.BatteryStatus != BatteryStatus.NotPresent;
    public int Porcentagem => PowerManager.RemainingChargePercent;
    public bool Conectado => PowerManager.PowerSupplyStatus != PowerSupplyStatus.NotPresent;

    public void Iniciar()
    {
        _conectadoAnterior = Conectado;
        PowerManager.PowerSupplyStatusChanged += (_, _) =>
        {
            bool agora = Conectado;
            if (agora == _conectadoAnterior) return;
            _conectadoAnterior = agora;
            if (TemBateria) CarregadorMudou?.Invoke(Porcentagem, agora);
        };
    }
}
