using System.Diagnostics;
using System.Runtime.InteropServices;
using Ilha.Personalizacao;

namespace Ilha.Otimizacao;

internal sealed record ProcessoPesado(string Nome, int Pid, double Cpu);

/// <summary>Limpeza de disco, memória e ajuste do processador.</summary>
internal static class Otimizador
{
    // =====================================================================
    // Disco
    // =====================================================================

    /// <summary>Pastas de lixo seguras de apagar (arquivos em uso são pulados).</summary>
    private static IEnumerable<(string Nome, string Pasta)> PastasDeLixo()
    {
        string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        string comum = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);

        yield return ("Arquivos temporários", Path.GetTempPath());
        yield return ("Temporários do Windows", Path.Combine(windows, "Temp"));
        yield return ("Downloads do Windows Update", Path.Combine(windows, "SoftwareDistribution", "Download"));
        yield return ("Relatórios de erro", Path.Combine(comum, "Microsoft", "Windows", "WER", "ReportArchive"));
        yield return ("Relatórios de erro na fila", Path.Combine(comum, "Microsoft", "Windows", "WER", "ReportQueue"));
        yield return ("Relatórios de erro do usuário", Path.Combine(local, "Microsoft", "Windows", "WER", "ReportArchive"));
        yield return ("Despejos de travamento", Path.Combine(local, "CrashDumps"));
        yield return ("Despejos de tela azul", Path.Combine(windows, "Minidump"));
    }

    /// <summary>Apaga o lixo e devolve quantos bytes foram liberados.</summary>
    public static long LimparDisco(bool lixeira, Action<string> relatar)
    {
        long total = 0;
        foreach (var (nome, pasta) in PastasDeLixo())
        {
            relatar($"Limpando: {nome}");
            total += ApagarConteudo(pasta);
        }

        if (lixeira)
        {
            relatar("Esvaziando a Lixeira");
            total += EsvaziarLixeira();
        }
        return total;
    }

    private static long ApagarConteudo(string pasta)
    {
        if (!Directory.Exists(pasta)) return 0;
        long liberado = 0;
        var limite = DateTime.Now.AddHours(-1); // não mexe no que acabou de ser criado (instaladores rodando)

        IEnumerable<string> arquivos;
        try { arquivos = Directory.EnumerateFiles(pasta, "*", new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true }); }
        catch { return 0; }

        foreach (var arquivo in arquivos)
        {
            try
            {
                var info = new FileInfo(arquivo);
                if (info.LastWriteTime > limite) continue;
                long tamanho = info.Length;
                info.IsReadOnly = false;
                info.Delete();
                liberado += tamanho;
            }
            catch
            {
                // em uso: fica para a próxima
            }
        }

        // Remove as pastas que ficaram vazias
        try
        {
            foreach (var sub in Directory.EnumerateDirectories(pasta, "*", SearchOption.AllDirectories)
                                         .OrderByDescending(s => s.Length))
            {
                try { if (!Directory.EnumerateFileSystemEntries(sub).Any()) Directory.Delete(sub); }
                catch { }
            }
        }
        catch { }

        return liberado;
    }

    private static long EsvaziarLixeira()
    {
        try
        {
            var info = new SHQUERYRBINFO { cbSize = Marshal.SizeOf<SHQUERYRBINFO>() };
            SHQueryRecycleBin(null, ref info);
            SHEmptyRecycleBin(IntPtr.Zero, null, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND);
            return info.i64Size;
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
            return 0;
        }
    }

    /// <summary>Limpeza profunda: remove versões antigas de componentes do Windows (demora).</summary>
    public static async Task LimpezaProfundaAsync()
    {
        await EstilosService.RodarAsync("dism.exe", "/online /Cleanup-Image /StartComponentCleanup");
    }

    // =====================================================================
    // Memória
    // =====================================================================

    /// <summary>Memória em uso, em bytes.</summary>
    public static ulong MemoriaEmUso()
    {
        var status = new MEMORYSTATUSEX { dwLength = (uint)Marshal.SizeOf<MEMORYSTATUSEX>() };
        return GlobalMemoryStatusEx(ref status) ? status.ullTotalPhys - status.ullAvailPhys : 0;
    }

    public static ulong MemoriaTotal()
    {
        var status = new MEMORYSTATUSEX { dwLength = (uint)Marshal.SizeOf<MEMORYSTATUSEX>() };
        return GlobalMemoryStatusEx(ref status) ? status.ullTotalPhys : 0;
    }

    /// <summary>
    /// Devolve ao sistema a memória que os programas reservaram e não estão usando,
    /// e limpa a "lista de espera" (cache que o Windows guarda por precaução).
    /// </summary>
    public static void LiberarMemoria()
    {
        foreach (var processo in Process.GetProcesses())
        {
            try { EmptyWorkingSet(processo.Handle); }
            catch { /* processo protegido */ }
            finally { processo.Dispose(); }
        }

        try
        {
            if (AtivarPrivilegio("SeProfileSingleProcessPrivilege"))
            {
                int comando = MemoryPurgeStandbyList;
                NtSetSystemInformation(SystemMemoryListInformation, ref comando, sizeof(int));
            }
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    // =====================================================================
    // Processador
    // =====================================================================

    /// <summary>Coloca o Windows em alto desempenho. Devolve a descrição do que foi feito.</summary>
    public static async Task<string> ModoAltoDesempenhoAsync()
    {
        var (codigo, _) = await EstilosService.RodarAsync("powercfg", "/setactive 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
        if (codigo == 0) return "Plano de energia: Alto desempenho";

        // PCs que só têm o plano Equilibrado: usa o modo "Melhor desempenho"
        try
        {
            var melhorDesempenho = new Guid("ded574b5-45a0-4f42-8737-46345c09c238");
            if (PowerSetActiveOverlayScheme(ref melhorDesempenho) == 0)
                return "Modo de energia: Melhor desempenho";
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
        return "Não deu para mudar o modo de energia";
    }

    /// <summary>Mede, por 1 segundo, quais programas mais usam o processador.</summary>
    public static async Task<List<ProcessoPesado>> ProcessosMaisPesadosAsync(int quantos = 5)
    {
        var antes = new Dictionary<int, (string Nome, TimeSpan Tempo)>();
        foreach (var p in Process.GetProcesses())
        {
            try { antes[p.Id] = (p.ProcessName, p.TotalProcessorTime); }
            catch { }
            finally { p.Dispose(); }
        }

        await Task.Delay(1000);

        int nucleos = Environment.ProcessorCount;
        int eu = Environment.ProcessId;
        var lista = new List<ProcessoPesado>();
        foreach (var p in Process.GetProcesses())
        {
            try
            {
                if (p.Id == eu || p.Id <= 4 || !antes.TryGetValue(p.Id, out var anterior)) continue;
                double uso = (p.TotalProcessorTime - anterior.Tempo).TotalMilliseconds / (1000.0 * nucleos) * 100;
                if (uso >= 1) lista.Add(new ProcessoPesado(anterior.Nome, p.Id, Math.Round(uso, 1)));
            }
            catch { }
            finally { p.Dispose(); }
        }
        return lista.OrderByDescending(x => x.Cpu).Take(quantos).ToList();
    }

    // =====================================================================
    // Win32
    // =====================================================================

    private const uint SHERB_NOCONFIRMATION = 0x1, SHERB_NOPROGRESSUI = 0x2, SHERB_NOSOUND = 0x4;
    private const int SystemMemoryListInformation = 80;
    private const int MemoryPurgeStandbyList = 4;

    [StructLayout(LayoutKind.Sequential)]
    private struct SHQUERYRBINFO
    {
        public int cbSize;
        public long i64Size;
        public long i64NumItems;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MEMORYSTATUSEX
    {
        public uint dwLength;
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID
    {
        public uint LowPart;
        public int HighPart;
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    private struct TOKEN_PRIVILEGES
    {
        public uint PrivilegeCount;
        public LUID Luid;
        public uint Attributes;
    }

    private static bool AtivarPrivilegio(string nome)
    {
        const uint TOKEN_ADJUST_PRIVILEGES = 0x20, TOKEN_QUERY = 0x8, SE_PRIVILEGE_ENABLED = 0x2;
        if (!OpenProcessToken(Process.GetCurrentProcess().Handle, TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, out var token))
            return false;
        try
        {
            if (!LookupPrivilegeValue(null, nome, out var luid)) return false;
            var privilegios = new TOKEN_PRIVILEGES { PrivilegeCount = 1, Luid = luid, Attributes = SE_PRIVILEGE_ENABLED };
            return AdjustTokenPrivileges(token, false, ref privilegios, 0, IntPtr.Zero, IntPtr.Zero)
                   && Marshal.GetLastWin32Error() == 0;
        }
        finally
        {
            CloseHandle(token);
        }
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, EntryPoint = "SHQueryRecycleBinW")]
    private static extern int SHQueryRecycleBin(string? rootPath, ref SHQUERYRBINFO info);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, EntryPoint = "SHEmptyRecycleBinW")]
    private static extern int SHEmptyRecycleBin(IntPtr hwnd, string? rootPath, uint flags);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX buffer);

    [DllImport("psapi.dll")]
    private static extern bool EmptyWorkingSet(IntPtr process);

    [DllImport("ntdll.dll")]
    private static extern int NtSetSystemInformation(int infoClass, ref int info, int length);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "LookupPrivilegeValueW")]
    private static extern bool LookupPrivilegeValue(string? system, string name, out LUID luid);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TOKEN_PRIVILEGES newState,
                                                     uint bufferLength, IntPtr previousState, IntPtr returnLength);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("powrprof.dll")]
    private static extern uint PowerSetActiveOverlayScheme(ref Guid overlaySchemeGuid);
}
