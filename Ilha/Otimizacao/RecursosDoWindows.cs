using System.Diagnostics;
using Microsoft.Win32;

namespace Ilha.Otimizacao;

/// <summary>Um valor do registro que muda quando a opção liga ou desliga (null = apagar o valor).</summary>
/// <param name="Raiz">"HKCU" (só este usuário) ou "HKLM" (o PC todo; precisa de administrador).</param>
internal sealed record ValorDeRegistro(string Raiz, string Caminho, string Nome, object? Ligado, object? Desligado)
{
    /// <summary>O PC todo (HKLM) e a área de "políticas" do usuário só aceitam mudança com administrador.</summary>
    public bool PrecisaAdmin => Raiz == "HKLM" || Caminho.StartsWith(@"Software\Policies", StringComparison.OrdinalIgnoreCase);
}

/// <summary>Uma opção do Windows que dá para ligar e desligar.</summary>
/// <param name="Padrao">Como vem no Windows original (para o botão "voltar ao padrão").</param>
/// <param name="Servico">Nome de um serviço do Windows que liga/desliga junto (opcional).</param>
/// <param name="ComandoLigar">Comando extra ao ligar, "programa|argumentos" (opcional).</param>
internal sealed record Recurso(string Id, string Grupo, string Nome, string Descricao, bool Padrao, ValorDeRegistro[] Valores,
                               string? Servico = null, string ServicoInicio = "auto",
                               string? ComandoLigar = null, string? ComandoDesligar = null, string? Aviso = null, bool SoAdmin = false)
{
    public bool PrecisaAdmin => SoAdmin || Servico != null || ComandoLigar != null || Valores.Any(v => v.PrecisaAdmin);
}

/// <summary>
/// Tudo o que a ISO desliga (e mais algumas opções de limpeza), com o jeito de ligar de volta.
/// É só uma tabela: cada opção diz quais valores do registro mudam.
/// </summary>
internal static class RecursosDoWindows
{
    private const string Pol = @"SOFTWARE\Policies\Microsoft\Windows";
    private const string Avancado = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    private const string Cdm = @"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

    public static readonly Recurso[] Todos =
    {
        // ---------------- O que a ISO desliga ----------------
        new("widgets", "Recursos do Windows", "Widgets", "Painel de notícias e clima na barra de tarefas.", true,
            new[] { new ValorDeRegistro("HKLM", @"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", null, 0) },
            Aviso: "Para os Widgets voltarem, instale também o \"Windows Web Experience Pack\" na lista de apps abaixo."),
        new("copilot", "Recursos do Windows", "Copilot", "Assistente de IA da Microsoft e o botão dele.", true,
            new[]
            {
                new ValorDeRegistro("HKLM", Pol + @"\WindowsCopilot", "TurnOffWindowsCopilot", null, 1),
                new ValorDeRegistro("HKCU", @"Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", null, 1),
                new ValorDeRegistro("HKCU", Avancado, "ShowCopilotButton", 1, 0),
            }),
        new("recall", "Recursos do Windows", "Recall", "Tira capturas da tela o tempo todo para você pesquisar depois (só em PCs Copilot+).", true,
            new[]
            {
                new ValorDeRegistro("HKLM", Pol + @"\WindowsAI", "DisableAIDataAnalysis", null, 1),
                new ValorDeRegistro("HKLM", Pol + @"\WindowsAI", "AllowRecallEnablement", null, 0),
            }),
        new("sugestoes", "Recursos do Windows", "Sugestões e propagandas", "Apps sugeridos no Iniciar, dicas e instalação automática de jogos e apps.", true,
            new[]
            {
                new ValorDeRegistro("HKLM", Pol + @"\CloudContent", "DisableWindowsConsumerFeatures", null, 1),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContentEnabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SystemPaneSuggestionsEnabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SilentInstalledAppsEnabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SoftLandingEnabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-310093Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-338388Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-338389Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-338393Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-353694Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Cdm, "SubscribedContent-353696Enabled", 1, 0),
                new ValorDeRegistro("HKCU", Avancado, "Start_IrisRecommendations", 1, 0),
            }),
        new("bing", "Recursos do Windows", "Resultados da internet na pesquisa", "A pesquisa do Iniciar também procura no Bing.", true,
            new[] { new ValorDeRegistro("HKCU", @"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", null, 1) }),
        new("gamedvr", "Recursos do Windows", "Gravação de fundo dos jogos", "A Xbox Game Bar grava os últimos segundos do jogo o tempo todo (gasta desempenho).", true,
            new[]
            {
                new ValorDeRegistro("HKCU", @"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 1, 0),
                new ValorDeRegistro("HKCU", @"System\GameConfigStore", "GameDVR_Enabled", 1, 0),
            }),
        new("edgefundo", "Recursos do Windows", "Edge aberto em segundo plano", "O Edge fica carregado mesmo fechado, para abrir mais rápido.", true,
            new[]
            {
                new ValorDeRegistro("HKLM", @"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", null, 0),
                new ValorDeRegistro("HKLM", @"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", null, 0),
            }),
        new("entrega", "Recursos do Windows", "Enviar atualizações a outros PCs", "Usa a sua internet para mandar pedaços de atualizações a outros computadores.", true,
            new[] { new ValorDeRegistro("HKLM", Pol + @"\DeliveryOptimization", "DODownloadMode", null, 0) }),
        new("reservado", "Recursos do Windows", "Armazenamento reservado", "Cerca de 7 GB guardados pelo Windows para as atualizações.", true,
            new[] { new ValorDeRegistro("HKLM", @"SOFTWARE\Microsoft\Windows\CurrentVersion\ReserveManager", "ShippedWithReserves", 1, 0) },
            ComandoLigar: "dism.exe|/Online /Set-ReservedStorageState /State:Enabled",
            ComandoDesligar: "dism.exe|/Online /Set-ReservedStorageState /State:Disabled"),

        // ---------------- Privacidade ----------------
        new("telemetria", "Privacidade", "Dados de diagnóstico opcionais", "Envio de dados de uso para a Microsoft além do mínimo obrigatório.", true,
            new[] { new ValorDeRegistro("HKLM", Pol + @"\DataCollection", "AllowTelemetry", null, 0) }),
        new("anuncios", "Privacidade", "ID de anúncios", "Deixa os apps mostrarem propaganda personalizada.", true,
            new[] { new ValorDeRegistro("HKCU", @"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 1, 0) }),
        new("atividades", "Privacidade", "Histórico de atividades", "Guarda o que você abriu para sincronizar entre aparelhos.", true,
            new[]
            {
                new ValorDeRegistro("HKLM", Pol + @"\System", "PublishUserActivities", null, 0),
                new ValorDeRegistro("HKLM", Pol + @"\System", "EnableActivityFeed", null, 0),
            }),
        new("localizacao", "Privacidade", "Localização", "Apps e o Windows podem saber onde o PC está.", true,
            new[] { new ValorDeRegistro("HKLM", @"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location", "Value", "Allow", "Deny") }),

        // ---------------- Explorador e efeitos ----------------
        new("menuclassico", "Explorador e efeitos", "Menu de botão direito completo", "Mostra o menu antigo, com todas as opções, sem precisar de \"Mostrar mais opções\".", false,
            new[] { new ValorDeRegistro("HKCU", @"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", "", "", null) },
            Aviso: "Vale depois de sair e entrar na conta."),
        new("estepc", "Explorador e efeitos", "Explorador abre em \"Este Computador\"", "Em vez de abrir na tela Início.", false,
            new[] { new ValorDeRegistro("HKCU", Avancado, "LaunchTo", 1, 2) }),
        new("ocultos", "Explorador e efeitos", "Mostrar arquivos ocultos", "Pastas e arquivos escondidos aparecem meio apagados.", false,
            new[] { new ValorDeRegistro("HKCU", Avancado, "Hidden", 1, 2) }),
        new("galeria", "Explorador e efeitos", "\"Galeria\" no Explorador", "O atalho Galeria na lateral do Explorador.", true,
            new[] { new ValorDeRegistro("HKCU", @"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}", "System.IsPinnedToNameSpaceTree", null, 0) }),
        new("animacoes", "Explorador e efeitos", "Animações das janelas", "Animação ao minimizar e maximizar.", true,
            new[] { new ValorDeRegistro("HKCU", @"Control Panel\Desktop\WindowMetrics", "MinAnimate", "1", "0") },
            Aviso: "Vale depois de sair e entrar na conta."),

        // ---------------- Atualizações e espaço ----------------
        new("atualizacoes", "Atualizações e espaço", "Atualizações automáticas", "Desmarcar pausa as atualizações do Windows por 35 dias (o máximo que o Windows aceita de uma vez).", true,
            Array.Empty<ValorDeRegistro>(), SoAdmin: true, Aviso: "Depois dos 35 dias elas voltam sozinhas."),
        new("limpeza", "Atualizações e espaço", "Limpeza automática toda semana", "Todo domingo ao meio-dia apaga arquivos temporários, sem abrir janela nenhuma.", false,
            new[] { new ValorDeRegistro("HKCU", @"Software\Ilha", "LimpezaSemanal", 1, 0) }, SoAdmin: true),
        new("reinicio", "Atualizações e espaço", "Reiniciar sozinho após atualizar", "O Windows reinicia mesmo com você usando o PC.", true,
            new[] { new ValorDeRegistro("HKLM", Pol + @"\WindowsUpdate\AU", "NoAutoRebootWithLoggedOnUsers", null, 1) }),
        new("driverswu", "Atualizações e espaço", "Drivers pelo Windows Update", "O Windows troca drivers por conta própria junto com as atualizações.", true,
            new[] { new ValorDeRegistro("HKLM", Pol + @"\WindowsUpdate", "ExcludeWUDriversInQualityUpdate", null, 1) }),
        new("hibernacao", "Atualizações e espaço", "Hibernação e inicialização rápida", "Guarda a memória no disco ao desligar. Desligar libera vários GB (o arquivo hiberfil.sys).", true,
            new[] { new ValorDeRegistro("HKLM", @"SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled", 1, 0) },
            ComandoLigar: "powercfg.exe|/hibernate on", ComandoDesligar: "powercfg.exe|/hibernate off"),

        // ---------------- Serviços em segundo plano ----------------
        new("svc-pesquisa", "Serviços em segundo plano", "Indexação da pesquisa", "Deixa a busca de arquivos instantânea, mas lê o disco em segundo plano.", true,
            Array.Empty<ValorDeRegistro>(), Servico: "WSearch", ServicoInicio: "delayed-auto"),
        new("svc-sysmain", "Serviços em segundo plano", "Pré-carregamento de programas (SysMain)", "Carrega na memória o que você mais usa. Em SSD faz pouca diferença.", true,
            Array.Empty<ValorDeRegistro>(), Servico: "SysMain"),
        new("svc-impressao", "Serviços em segundo plano", "Impressão", "Necessário para impressoras e para \"Imprimir em PDF\".", true,
            Array.Empty<ValorDeRegistro>(), Servico: "Spooler"),
        new("svc-mapas", "Serviços em segundo plano", "Mapas baixados", "Atualiza mapas offline. Sem o app Mapas não serve para nada.", true,
            Array.Empty<ValorDeRegistro>(), Servico: "MapsBroker", ServicoInicio: "delayed-auto"),
        new("svc-diag", "Serviços em segundo plano", "Serviço de telemetria", "O serviço que envia os dados de diagnóstico.", true,
            Array.Empty<ValorDeRegistro>(), Servico: "DiagTrack"),
        new("svc-fax", "Serviços em segundo plano", "Fax", "Envio e recebimento de fax.", true,
            Array.Empty<ValorDeRegistro>(), Servico: "Fax", ServicoInicio: "demand"),
    };

    /// <summary>Apps que a ISO remove, com o código deles na Microsoft Store.</summary>
    public static readonly (string Nome, string IdDaLoja)[] AppsRemovidos =
    {
        ("Clima", "9WZDNCRFJ3Q2"), ("Notícias", "9WZDNCRFHVFW"), ("Mapas", "9WZDNCRDTBVB"), ("Outlook", "9NRX63209R7B"),
        ("Microsoft Teams", "XP8BT8DW290MPQ"), ("Microsoft To Do", "9NBLGGH5R558"), ("Clipchamp", "9P1J8S7CCWWT"),
        ("Vincular ao Celular", "9NMPJ99VJBWV"), ("Paciência", "9WZDNCRFHWD2"), ("Copilot", "9NHT9RB2F4HD"),
        ("Windows Web Experience Pack (Widgets)", "9MSSGKG348SP"), ("Filmes e TV", "9WZDNCRFJ3P2"), ("Microsoft 365", "9WZDNCRD29V9"),
        ("Hub de Comentários", "9NBLGGH4R32N"), ("Obter Ajuda", "9PKDZBMV1H3T"), ("Assistência Rápida", "9P7BP5VNWKX5"),
        ("Power Automate", "9NFTCH6J7FHV"), ("Family Safety", "9PDJDJS743XF"),
    };

    public static Recurso? Obter(string id) => Todos.FirstOrDefault(r => r.Id == id);

    // ------------------------------------------------------------------
    // Ler o estado
    // ------------------------------------------------------------------

    /// <summary>A opção está ligada agora?</summary>
    public static bool Ligado(Recurso r)
    {
        try
        {
            if (r.Id == "atualizacoes")
            {
                // Pausadas enquanto a data de fim da pausa ainda não chegou
                using var pausa = Registry.LocalMachine.OpenSubKey(ChaveDaPausa);
                return !(DateTime.TryParse(pausa?.GetValue("PauseUpdatesExpiryTime") as string, null,
                             System.Globalization.DateTimeStyles.AdjustToUniversal, out var fim) && fim > DateTime.UtcNow);
            }
            if (r.Servico != null)
            {
                using var chave = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\" + r.Servico);
                if (chave == null) return false;            // serviço não existe neste Windows
                return (chave.GetValue("Start") as int? ?? 3) != 4; // 4 = desativado
            }
            if (r.Valores.Length == 0) return r.Padrao;

            // Decide pelo primeiro valor: está no estado "desligado"?
            var v = r.Valores[0];
            object? atual = Ler(v);
            if (Igual(atual, v.Desligado, v)) return false;
            if (Igual(atual, v.Ligado, v)) return true;
            return r.Padrao;
        }
        catch
        {
            return r.Padrao;
        }
    }

    private static object? Ler(ValorDeRegistro v)
    {
        using var chave = Raiz(v.Raiz).OpenSubKey(v.Caminho);
        if (chave == null) return null;
        // Valor sem nome ("") com a chave existindo conta como texto vazio
        return chave.GetValue(v.Nome, v.Nome.Length == 0 ? "" : null);
    }

    private static bool Igual(object? atual, object? esperado, ValorDeRegistro v)
    {
        if (esperado == null) return atual == null;
        if (atual == null) return false;
        return string.Equals(Convert.ToString(atual), Convert.ToString(esperado), StringComparison.OrdinalIgnoreCase);
    }

    private static RegistryKey Raiz(string nome) => nome == "HKLM" ? Registry.LocalMachine : Registry.CurrentUser;

    // ------------------------------------------------------------------
    // Mudar
    // ------------------------------------------------------------------

    /// <summary>
    /// Aplica a parte que este processo pode: sem administrador, só os valores comuns do usuário;
    /// como administrador, a parte do PC (HKLM, políticas, serviços, comandos).
    /// </summary>
    public static void Definir(Recurso r, bool ligar, bool comoAdmin)
    {
        foreach (var v in r.Valores)
        {
            if (v.PrecisaAdmin != comoAdmin) continue;
            try
            {
                object? valor = ligar ? v.Ligado : v.Desligado;
                if (valor == null)
                {
                    if (v.Nome.Length == 0) Raiz(v.Raiz).DeleteSubKeyTree(PaiDe(v.Caminho), false); // a chave inteira existe só para isso
                    else
                    {
                        using var chave = Raiz(v.Raiz).OpenSubKey(v.Caminho, true);
                        chave?.DeleteValue(v.Nome, false);
                    }
                }
                else
                {
                    using var chave = Raiz(v.Raiz).CreateSubKey(v.Caminho, true);
                    if (valor is int numero) chave.SetValue(v.Nome, numero, RegistryValueKind.DWord);
                    else chave.SetValue(v.Nome, Convert.ToString(valor) ?? "", RegistryValueKind.String);
                }
            }
            catch (Exception ex)
            {
                Registro.Erro(ex);
            }
        }

        if (!comoAdmin) return;
        if (r.Id == "atualizacoes") PausarAtualizacoes(!ligar);
        if (r.Id == "limpeza")
        {
            // Tarefa agendada do Windows que roda "Ilha.exe --limpar"
            if (ligar && Environment.ProcessPath is { } exe)
                Rodar("schtasks.exe", $"/Create /F /SC WEEKLY /D SUN /ST 12:00 /TN IlhaLimpezaSemanal /TR \"\\\"{exe}\\\" --limpar\"");
            else
                Rodar("schtasks.exe", "/Delete /F /TN IlhaLimpezaSemanal");
        }
        if (r.Servico != null)
        {
            Rodar("sc.exe", $"config {r.Servico} start= {(ligar ? r.ServicoInicio : "disabled")}");
            Rodar("sc.exe", (ligar ? "start " : "stop ") + r.Servico);
        }
        string? comando = ligar ? r.ComandoLigar : r.ComandoDesligar;
        if (comando != null)
        {
            var partes = comando.Split('|', 2);
            Rodar(partes[0], partes.Length > 1 ? partes[1] : "");
        }
    }

    private const string ChaveDaPausa = @"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

    /// <summary>Pausa (ou retoma) as atualizações do jeito que a tela de Configurações faz.</summary>
    private static void PausarAtualizacoes(bool pausar)
    {
        try
        {
            using var chave = Registry.LocalMachine.CreateSubKey(ChaveDaPausa, true);
            string[] nomes =
            {
                "PauseUpdatesStartTime", "PauseUpdatesExpiryTime", "PauseFeatureUpdatesStartTime", "PauseFeatureUpdatesEndTime",
                "PauseQualityUpdatesStartTime", "PauseQualityUpdatesEndTime",
            };
            if (!pausar)
            {
                foreach (var nome in nomes) chave.DeleteValue(nome, false);
                return;
            }
            string inicio = DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ");
            string fim = DateTime.UtcNow.AddDays(35).ToString("yyyy-MM-ddTHH:mm:ssZ");
            foreach (var nome in nomes)
                chave.SetValue(nome, nome.Contains("Start") ? inicio : fim, RegistryValueKind.String);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }

    /// <summary>"...\CLSID\{id}\InprocServer32" -> "...\CLSID\{id}" (a chave criada só para a opção).</summary>
    private static string PaiDe(string caminho)
    {
        int corte = caminho.LastIndexOf('\\');
        return corte > 0 ? caminho[..corte] : caminho;
    }

    /// <summary>
    /// Modo administrador ("Ilha.exe --recursos widgets=1;svc-fax=0;inicio:..."): aplica a parte do PC.
    /// </summary>
    public static void AplicarComoAdmin(string lista)
    {
        foreach (var item in lista.Split(';', StringSplitOptions.RemoveEmptyEntries))
        {
            int igual = item.LastIndexOf('=');
            if (igual <= 0) continue;
            string id = item[..igual];
            bool ligar = item[(igual + 1)..] == "1";
            if (id.StartsWith("inicio:", StringComparison.Ordinal)) ProgramasDeInicio.DefinirPorCodigo(id[7..], ligar);
            else if (Obter(id) is { } recurso) Definir(recurso, ligar, comoAdmin: true);
        }
        Registro.Info("Recursos do Windows aplicados como administrador: " + lista);
    }

    private static void Rodar(string programa, string argumentos)
    {
        try
        {
            using var p = Process.Start(new ProcessStartInfo(programa, argumentos) { UseShellExecute = false, CreateNoWindow = true });
            p?.WaitForExit(120000);
        }
        catch (Exception ex)
        {
            Registro.Erro(ex);
        }
    }
}
