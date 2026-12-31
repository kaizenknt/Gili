using System.Diagnostics;
using System.Runtime.InteropServices;
using Ilha.Otimizacao;

namespace Ilha.Servicos;

/// <summary>Uso de processador, memória e placa de vídeo (para o estilo Gamer).</summary>
internal sealed class DesempenhoService : IDisposable
{
    private long _ociosoAnterior, _kernelAnterior, _usuarioAnterior;
    private readonly Dictionary<string, PerformanceCounter> _contadoresGpu = new();
    private DateTime _ultimaListaGpu = DateTime.MinValue;
    private bool _gpuIndisponivel;

    /// <summary>Uso do processador em % desde a última chamada.</summary>
    public double Processador()
    {
        if (!GetSystemTimes(out long ocioso, out long kernel, out long usuario)) return 0;
        long dOcioso = ocioso - _ociosoAnterior;
        long dTotal = (kernel - _kernelAnterior) + (usuario - _usuarioAnterior); // kernel já inclui o ocioso
        _ociosoAnterior = ocioso;
        _kernelAnterior = kernel;
        _usuarioAnterior = usuario;
        return dTotal <= 0 ? 0 : Math.Clamp((1.0 - (double)dOcioso / dTotal) * 100, 0, 100);
    }

    /// <summary>Memória em uso em %.</summary>
    public double Memoria()
    {
        ulong total = Otimizador.MemoriaTotal();
        return total == 0 ? 0 : Otimizador.MemoriaEmUso() * 100.0 / total;
    }

    /// <summary>Uso 3D da placa de vídeo em %, ou null se o Windows não informar.</summary>
    public double? PlacaDeVideo()
    {
        if (_gpuIndisponivel) return null;
        try
        {
            if (DateTime.Now - _ultimaListaGpu > TimeSpan.FromSeconds(5)) AtualizarContadoresGpu();
            double soma = 0;
            foreach (var contador in _contadoresGpu.Values)
            {
                try { soma += contador.NextValue(); }
                catch { }
            }
            return Math.Min(100, soma);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            _gpuIndisponivel = true;
            return null;
        }
    }

    private void AtualizarContadoresGpu()
    {
        _ultimaListaGpu = DateTime.Now;
        var categoria = new PerformanceCounterCategory("GPU Engine");
        var atuais = categoria.GetInstanceNames().Where(n => n.Contains("engtype_3D")).ToHashSet();

        foreach (var nome in _contadoresGpu.Keys.Where(k => !atuais.Contains(k)).ToList())
        {
            _contadoresGpu[nome].Dispose();
            _contadoresGpu.Remove(nome);
        }
        foreach (var nome in atuais.Where(n => !_contadoresGpu.ContainsKey(n)))
        {
            var contador = new PerformanceCounter("GPU Engine", "Utilization Percentage", nome, true);
            contador.NextValue(); // a primeira leitura é sempre 0
            _contadoresGpu[nome] = contador;
        }
    }

    public void Dispose()
    {
        foreach (var contador in _contadoresGpu.Values) contador.Dispose();
        _contadoresGpu.Clear();
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetSystemTimes(out long idleTime, out long kernelTime, out long userTime);
}
