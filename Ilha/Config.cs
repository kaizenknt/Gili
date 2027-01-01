using System.Text.Json;

namespace Ilha;

/// <summary>Todas as opções, salvas em %AppData%\Ilha\config.json.</summary>
public class Config
{
    // ---------------- Ilha ----------------
    public bool Ativada { get; set; } = true;
    public bool MostrarMidia { get; set; } = true;
    public bool MostrarVolume { get; set; } = true;
    public bool MostrarBateria { get; set; } = true;
    public bool ExpandirAoPassarMouse { get; set; } = true;
    public string CorDeDestaque { get; set; } = "#0A84FF";
    public bool UsarCorDoWindows { get; set; } = true;     // a ilha usa a cor de destaque do Windows
    public string EstiloIlha { get; set; } = "Sistema";    // Sistema (segue claro/escuro), Escuro, Claro

    public bool SubstituirPopupVolume { get; set; } = true;
    public bool MostrarMicCamera { get; set; } = true;
    public bool GuardarCopiados { get; set; } = true;   // o que for copiado fica à mão na ilha (só na memória)
    public bool MostrarCapturas { get; set; } = true;   // a captura de tela nova aparece na ilha, pronta para arrastar
    public bool EsconderEmTelaCheia { get; set; } = true;
    public bool RecolherSobJanelas { get; set; } = true;   // some quando uma janela ocupa o lugar dela; volta ao encostar o mouse no topo

    public string Tamanho { get; set; } = "Normal";     // Pequena, Normal, Grande
    public string Fundo { get; set; } = "Preto";        // Preto (sólido), Grafite (suave), Vidro
    public string Animacao { get; set; } = "Mola";      // Mola, Suave, Rapida
    public int DistanciaTopo { get; set; } = 6;
    public int Monitor { get; set; } = 0;
    public int MonitorBarra { get; set; } = -1;           // barra, dock e menu Iniciar; -1 = no mesmo da ilha
    [System.Text.Json.Serialization.JsonIgnore]
    public int OndeFicaABarra => MonitorBarra < 0 ? Monitor : MonitorBarra;

    // ---------------- Estilos e otimização ----------------
    public string EstiloAtivo { get; set; } = "Padrao";
    public bool OtimizarLixeira { get; set; } = true;
    public bool OtimizarProfundo { get; set; }
    public string DockPosicao { get; set; } = "Embaixo";   // Embaixo, Esquerda, Direita
    public string RastroMouse { get; set; } = "Nenhum";    // Nenhum, Cometa, Faiscas, Bolhas
    public bool IniciarProprio { get; set; }           // menu Iniciar da Ilha em todos os estilos
    public bool ModoJogoAuto { get; set; }             // alto desempenho sozinho em tela cheia
    public string IniciarPosicao { get; set; } = "Automatico";  // onde o Iniciar da Ilha abre: Automatico, Centro, Embaixo, Esquerda, Ilha
    public string MedidorJogo { get; set; } = "Nenhum";    // FPS e temperatura por cima do jogo: Nenhum, Esquerda, Ilha, Direita
    public bool AnimarJanelas { get; set; } = true;       // cada estilo abre e minimiza as janelas de um jeito
    public bool MostrarNotificacoes { get; set; } = true;  // os avisos dos programas também na ilha
    public bool AltTabProprio { get; set; } = true;        // o Alt+Tab com a cara do estilo, em vez do do Windows
    public string AltTabVisual { get; set; } = "Janelas";    // Janelas, Carrossel, Icones, Lista
    public string CorDoVidro { get; set; } = "";            // cor da ilha, do dock, das barras e do Iniciar; vazio = a do estilo
    public string ModoAtual { get; set; } = "";             // Normal, Jogo, Estudo ou Relaxar (modos.rs)
    public Dictionary<string, CaraDoModo> Modos { get; set; } = new();
    public bool DockIconesDeVidro { get; set; }              // ícones de uma cor só, em ladrilhos de vidro (nucleo::vidro)
    public bool MusicaTomaConta { get; set; }                // dock, barras e papel de parede na cor da capa (tinta.rs)
    public bool LetraPorPalavra { get; set; } = true;        // a letra acende conforme é cantada
    public string FotosPasta { get; set; } = "";             // pasta do widget de fotos; vazio = Imagens
    public bool DiscoGirando { get; set; } = true;           // a capa da música gira como um disco
    public bool FocoParaMusica { get; set; } = true;         // o foco para a música ao começar
    public bool Palco { get; set; }                          // a janela em uso no meio, as outras na lateral (elenco.rs)
    public bool MostrarCodigos { get; set; } = true;         // código de login numa notificação ganha um botão de copiar
    public bool MostrarDownloads { get; set; } = true;       // um download que termina aparece na ilha
    public bool SilencioAoCompartilhar { get; set; } = true; // sem avisos enquanto outro programa grava ou transmite a tela
    public bool TempoDeUso { get; set; }                     // conta as horas de cada programa, só neste PC
    public List<string> PainelBlocos { get; set; } = new();  // o que aparece no painel da ilha, na ordem; "-" na frente = escondido
    public List<string> PainelAtalhos { get; set; } = new();
    public string LetraDaMusica { get; set; } = "Aberta";    // a letra da música na ilha: Nao, Aberta, Sempre
    public bool AtualizarSozinho { get; set; } = true;       // baixa e instala as versões novas do GitHub (atualizar.rs)
    public bool AvisarTravados { get; set; } = true;         // um programa que para de responder aparece na ilha, com o botão de fechar
    public bool AvisarTeclas { get; set; } = true;           // Caps Lock e Num Lock aparecem na ilha ao mudar
    public bool VerComEspaco { get; set; } = true;           // Espaço no Explorador mostra o arquivo sem abrir (espiar.rs)
    public bool AbrirAoLigar { get; set; } = true;         // só vale se houver algo para abrir a ilha no login (ligar.rs)
    public bool ModoLeve { get; set; }                 // sem papel animado nem animações contínuas

    // ---------------- Papel de parede vivo ----------------
    public string CenaAtiva { get; set; } = "";       // "" = desligado
    public string PaletaAtiva { get; set; } = "";     // pacote de paleta aplicado ("" = nenhum)
    public int PapelVivoFps { get; set; } = 30;
    public bool PapelVivoPausar { get; set; } = true;  // pausa com janela maximizada
    public string RelogioEstilo { get; set; } = "Nenhum";      // Nenhum, Grande, Fino, Neon, Analogico
    public string RelogioPosicao { get; set; } = "Centro";     // Centro, SuperiorEsquerdo, SuperiorDireito, InferiorEsquerdo, InferiorDireito
    public bool RelogioData { get; set; }
    public string TextoNaTela { get; set; } = "";

    public List<string> IlhaApps { get; set; } = new();         // ícones de programas mostrados na ilha

    // ---------------- Dock ----------------
    public bool DockSemBandeja { get; set; }                   // sem o botão dos programas minimizados
    public bool DockSemAvisos { get; set; }                    // sem o número de avisos em cima dos ícones
    public string DockTamanho { get; set; } = "Normal";        // Mini, Pequeno, Normal, Grande
    public List<ItemDock> DockFixados { get; set; } = new();
    public List<ItemDock> IniciarFixados { get; set; } = new();   // os do menu Iniciar, separados dos do dock
    public bool IniciarSeparado { get; set; }                    // falso: o Iniciar ainda mostra os do dock
    public bool DockIniciado { get; set; }   // falso até o dock criar os fixados padrão
    public List<WidgetDock> DockWidgets { get; set; } = new();   // widgets do dock, na ordem em que aparecem
    public bool DockWidgetsIniciado { get; set; }                // falso até o dock criar os widgets padrão
    public bool DockInternetIniciado { get; set; }               // o ícone da internet já foi posto no dock uma vez
    public string WidgetCidade { get; set; } = "";               // cidade do widget de clima

    // ---------------- Visual do Windows ----------------
    public AparenciaConfig Aparencia { get; set; } = new();
    /// <summary>As cores que a pessoa deixou em cada estilo, para voltarem com ele.</summary>
    public Dictionary<string, Personalizacao.CoresDoEstilo> CoresPorEstilo { get; set; } = new();
    public List<Tema> TemasPersonalizados { get; set; } = new();

    // ---------------- Arquivo ----------------
    public static string Pasta =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Ilha");

    public static string Arquivo => Path.Combine(Pasta, "config.json");

    public static Config Carregar()
    {
        try
        {
            if (File.Exists(Arquivo))
                return JsonSerializer.Deserialize<Config>(File.ReadAllText(Arquivo)) ?? new Config();
        }
        catch
        {
            // Arquivo sendo gravado ou corrompido: usa o padrão.
            return new Config();
        }

        // Primeira vez neste usuário: se o Windhawk veio instalado (ISO), os estilos já recolorem por dentro das janelas
        var novo = new Config();
        try
        {
            novo.Aparencia.JanelasPorEstilo = File.Exists(Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "Windhawk", "windhawk.exe"));
        }
        catch { }
        return novo;
    }

    /// <summary>Alguma peça ligada é do Ilha.exe. O IlhaNativa.exe lê isto no login para saber se precisa abri-lo.</summary>
    public bool PrecisaDoPrincipal { get; set; } = true;

    public void Salvar()
    {
        PrecisaDoPrincipal = Shell.Principal.Precisa(this);
        Directory.CreateDirectory(Pasta);
        var json = JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true });
        File.WriteAllText(Arquivo, json);
        Shell.Principal.Garantir(this);
    }
}

/// <summary>Como o Windows deve parecer.</summary>
public class AparenciaConfig
{
    /// <summary>Falso até a Central ler o estado atual do Windows pela primeira vez.</summary>
    public bool Inicializada { get; set; }
    public string Tema { get; set; } = "Personalizado";

    // Cores
    public string Modo { get; set; } = "Escuro";          // Claro, Escuro, Automatico
    public string HoraClaro { get; set; } = "07:00";
    public string HoraEscuro { get; set; } = "19:00";
    public string CorDestaque { get; set; } = "#0A84FF";
    public bool CorAutomatica { get; set; }               // pega a cor do papel de parede (estilo Material You)
    public bool Transparencia { get; set; } = true;
    public bool CorNaBarra { get; set; }                  // Iniciar e barra de tarefas (só no modo escuro)
    public bool CorNasJanelas { get; set; }               // barras de título

    // Papel de parede (um para o modo claro e outro para o escuro)
    public string PapelClaro { get; set; } = "";
    public string PapelEscuro { get; set; } = "";

    // Barra de tarefas e Iniciar
    public string BarraAlinhamento { get; set; } = "Centro"; // Centro, Esquerda
    public string Pesquisa { get; set; } = "Icone";          // Oculta, Icone, Caixa
    public bool VisaoDeTarefas { get; set; } = true;
    public bool Widgets { get; set; } = true;
    public bool OcultarBarra { get; set; }
    public string IniciarLayout { get; set; } = "Padrao";    // Padrao, MaisFixados, MaisRecomendacoes
    public bool IniciarRecentes { get; set; } = true;

    // Cursor e sons
    public int CursorTamanho { get; set; } = 32;             // 32, 48, 64, 96
    public string Sons { get; set; } = "Padrao";             // Padrao, Silencioso, Chip, Suave
    public string Cursores { get; set; } = "Padrao";         // Padrao (branco), Preto
    public bool BloqueioSegueEstilo { get; set; } = true;    // a tela de bloqueio usa o papel de parede do estilo
    public bool JanelasPorEstilo { get; set; }               // recolore botões e barras das janelas (precisa do liberador de temas)

    // Área de trabalho
    public bool IconeComputador { get; set; }
    public bool IconeLixeira { get; set; } = true;
    public bool IconeUsuario { get; set; }
    public bool IconeRede { get; set; }
    public bool MostrarExtensoes { get; set; }

    /// <summary>No modo automático, diz se agora é "dia" (claro).</summary>
    public bool ClaroAgora(DateTime agora)
    {
        if (Modo == "Claro") return true;
        if (Modo == "Escuro") return false;

        if (!TimeSpan.TryParse(HoraClaro, out var inicio)) inicio = new TimeSpan(7, 0, 0);
        if (!TimeSpan.TryParse(HoraEscuro, out var fim)) fim = new TimeSpan(19, 0, 0);
        var t = agora.TimeOfDay;
        return inicio <= fim ? t >= inicio && t < fim : t >= inicio || t < fim;
    }
}

/// <summary>Um tema: muda o visual inteiro de uma vez.</summary>
public class Tema
{
    public string Nome { get; set; } = "";
    public string Modo { get; set; } = "Escuro";
    public string CorDestaque { get; set; } = "#0A84FF";
    public bool Transparencia { get; set; } = true;
    public bool CorNaBarra { get; set; }
    public bool CorNasJanelas { get; set; }
    public string Sons { get; set; } = "Padrao";

    // Temas prontos usam gradientes gerados; temas salvos usam imagens.
    public string[] GradienteClaro { get; set; } = Array.Empty<string>();
    public string[] GradienteEscuro { get; set; } = Array.Empty<string>();
    public string PapelClaro { get; set; } = "";
    public string PapelEscuro { get; set; } = "";
}

/// <summary>O que um modo lembra: o papel de parede e a cor do vidro.</summary>
public class CaraDoModo
{
    public string Papel { get; set; } = "";
    public string CorDoVidro { get; set; } = "";
}

/// <summary>Um app fixado no dock.</summary>
/// <summary>Um widget colocado no dock.</summary>
public class WidgetDock
{
    public string Tipo { get; set; } = "";          // id do catálogo (relogio, cpu, tocando...)
    public string Tamanho { get; set; } = "M";      // P, M, G ou X (bloco grande, só solto na tela)
    public int X { get; set; }                      // onde fica solto, em pixels; 0 e 0 = ainda sem lugar
    public int Y { get; set; }
    public List<string> Outros { get; set; } = new();   // os que dividem o lugar com este; a roda do mouse troca
    public string Visual { get; set; } = "";        // aparência só dele: Claro, Escuro, Transparente, Destaque ou #RRGGBB
    public string Lado { get; set; } = "Depois";    // Antes (à esquerda dos apps), Depois (à direita) ou Solto (em qualquer lugar da tela)
}

public class ItemDock
{
    public string Nome { get; set; } = "";
    public string Caminho { get; set; } = "";      // .exe, pasta ou endereço (ex.: ms-settings:)
    public string Argumentos { get; set; } = "";
    public string Glifo { get; set; } = "";        // ícone de fonte, para itens sem .exe
    public List<ItemDock> Itens { get; set; } = new();   // os apps de uma pasta do dock (Caminho "pasta:1")
}

/// <summary>Log simples de erros em %AppData%\Ilha\erros.log.</summary>
public static class Registro
{
    /// <summary>Anota algo útil (não é erro) em %AppData%\Ilha\registro.log.</summary>
    public static void Info(string texto)
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            File.AppendAllText(Path.Combine(Config.Pasta, "registro.log"),
                $"[{DateTime.Now:yyyy-MM-dd HH:mm:ss}] {texto}{Environment.NewLine}");
        }
        catch
        {
        }
    }

    public static void Erro(Exception ex)
    {
        try
        {
            Directory.CreateDirectory(Config.Pasta);
            File.AppendAllText(Path.Combine(Config.Pasta, "erros.log"),
                $"[{DateTime.Now:yyyy-MM-dd HH:mm:ss}] {ex}{Environment.NewLine}");
        }
        catch
        {
        }
    }
}
