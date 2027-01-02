//! A ilha dinâmica do Windows personalizado.
//!
//! O Ilha.exe (Central, dock, barras) abre este programa com `--pai <número do processo>`; quando ele
//! fecha, a ilha fecha junto. Sair com o código 10 quer dizer "a pessoa escolheu Fechar a ilha".
#![windows_subsystem = "windows"]
mod abertas;
mod ajudante;
mod alternador;
mod animar;
mod anotar;
mod apps;
mod ar;
mod arquivos;
mod arrumacoes;
mod atualizar;
mod avisos;
mod baixados;
mod bandeja;
mod barra;
mod campo;
mod capturas;
mod celular;
mod cena;
mod controle;
mod converter;
mod copiar;
mod desempenho;
mod desenho;
mod desinstalar;
mod despertar;
mod diario;
mod discos;
mod dock;
mod elenco;
mod energia;
mod espiar;
mod evento;
mod folha;
mod fotos;
mod fps;
mod galeria;
mod horario;
mod icone_direto;
mod icones;
mod iniciar;
mod janelas;
mod ladrilho;
mod lancador;
mod lateral;
mod leitor;
mod letra;
mod levar;
mod ligar;
mod medidor;
mod microfone;
mod midia;
mod minimizados;
mod mixer;
mod modos;
mod molduras;
mod monitores;
mod mosaico;
mod mostruario;
mod opcoes;
mod organizar;
mod paineis;
mod painel;
mod palco;
mod papel;
mod pareado;
mod pasta;
mod previa;
mod programas;
mod quadro;
mod quem;
mod rapido;
mod rastro;
mod recentes;
mod recepcao;
mod recorte;
mod relogio;
mod reserva;
mod responder;
mod socorro;
mod soltar;
mod solto;
mod som;
mod tarefas;
mod tecla;
mod telas;
mod tema;
mod temperatura;
mod tinta;
mod uso;
mod util;
mod vigia;
mod vigias;
mod visual;
mod vivo;
mod voo;

use alternador::Alternador;
use animar::{Animador, Lugar};
use apps::Guardados;
use bandeja::Bandeja;
use barra::Barra;
use cena::{Cena, ALTURA, LARGURA};
use desenho::Dados;
use dock::Dock;
use evento::{Evento, Shell};
use iniciar::{Aberto, Menu};
use janelas::{menu, mouse, Item, Ouvinte, Par, Tela};
use lancador::Lancador;
use lateral::Lateral;
use medidor::MedidorDoJogo;
use mosaico::Mosaico;
use nucleo::ajeitar::JEITOS;
use nucleo::alarme::{self, Alarme};
use nucleo::alternador::MODOS;
use nucleo::avisos::Clique;
use nucleo::barra::Peca;
use nucleo::config::Config;
use nucleo::cores::{cores, Cores, Sistema};
use nucleo::estado::{botoes, cobre_a_ilha, cobre_tudo, largura_do_app, vista, zona, Acao, Aviso, Situacao, Vista, Zona, APPS_NA_ILHA};
use nucleo::estilo;
use nucleo::foco::{Foco, DURACOES};
use nucleo::gaveta::{self, Gaveta};
use nucleo::jogos::{e_jogo, Ajustes, Jogos};
use nucleo::letra::{Linha, OPCOES as LETRAS};
use nucleo::minimizados::{cargas, de_endereco};
use nucleo::pc::Ordem;
use nucleo::rede::Rede;
use nucleo::texto;
use quadro::Qual;
use rastro::RastroDoMouse;
use recepcao::Recepcao;
use recorte::{Oque, Recorte};
use relogio::Relogio;
use smooth_compose::{Bitmap, Gfx};
use smooth_shapes::color::rgb;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tarefas::Tarefas;
use util::Comando;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::{MessageBeep, SetErrorMode, SetUnhandledExceptionFilter, EXCEPTION_POINTERS, SEM_FAILCRITICALERRORS};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, VK_CAPITAL, VK_DELETE, VK_LBUTTON, VK_NUMLOCK, VK_RBUTTON};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP};
use windows::Win32::UI::WindowsAndMessaging::*;

// Alarmes
const ENTRADA: usize = 1;
const SAIDA: usize = 2;
const AVISO: usize = 3;
const RELOGIO: usize = 4;
const CONTAGEM: usize = 5;
const JANELA: usize = 6;
const ESPIAR: usize = 7;
const DESEMPENHO: usize = 8;
const SUMIR: usize = 9;
const PROGRESSO: usize = 10;
const CAPTURA: usize = 11;
const MODO: usize = 12;
const FORA: usize = 13;
pub const MEMORIA: usize = 14;
const ORGANIZAR: usize = 15;

// Itens do menu; de 100 em diante são timers de tantos minutos
/// Os programas do dock e da ilha: juntar vários avisos seguidos, e conferir se algum fechou.
const APPS: usize = 16;
const APPS_VIVOS: usize = 17;
/// Deixar a Central pronta para abrir rápido.
const AQUECER: usize = 18;
/// Um tempo depois de trocar de programa: muitos jogos abrem pequenos e só depois ocupam a tela.
const REVER: usize = 19;
/// Soltar o que acabou de sumir da tela.
const DESPEDIR: usize = 20;
/// Devolver a memória que sobrou: um pouco depois de fechar algo ou de entrar num jogo, e de tempos em tempos.
const ENXUGAR: usize = 21;
/// A próxima linha da música.
const LETRA: usize = 22;
/// O próximo alarme marcado, e parar o som de um que ninguém atendeu.
const DESPERTAR: usize = 23;
const CALAR: usize = 24;
/// Tirar o volume de cima da ilha aberta.
const VOLUME_SOME: usize = 25;
/// A barrinha do microfone, com a chamada à mostra.
const CAPTAR: usize = 26;
/// Contar o tempo de uso.
const USO: usize = 27;
/// Procurar uma versão nova.
const ATUALIZAR: usize = 28;
/// O que está marcado em energia.rs.
const ENERGIA: usize = 29;
/// Um instante depois de sair do jogo: o que chegou enquanto isso.
const RESUMO: usize = 30;
/// Um celular está olhando: ver se ainda está.
const CELULAR: usize = 31;

const M_CANCELAR: usize = 1;
const M_MIXER: usize = 2;
const M_OTIMIZAR: usize = 3;
const M_JOGOS: usize = 4;
const M_TAREFAS: usize = 5;
const M_CENTRAL: usize = 6;
const M_FECHAR: usize = 7;
const M_ESCURO: usize = 8;
const M_GAVETA: usize = 9;
const M_NOTIFICACOES: usize = 85;
const M_ALTTAB: usize = 86;
const M_TEXTO: usize = 88;
const M_COR: usize = 89;
const M_ORGANIZAR: usize = 90;
const M_DESARRUMAR: usize = 91;
const M_LIGAR: usize = 92;
const M_ALARMES: usize = 93;
const M_DISCO: usize = 94;
const M_FOCO_MUSICA: usize = 95;
const M_TOMAR: usize = 98;
const M_PALCO: usize = 6690;
const M_ELENCO: usize = 6696;
const M_ENERGIA: usize = 6691;
const M_TELA: usize = 6692;
const M_CODIGO: usize = 6693;
const M_USAR_CODIGO: usize = 6694;
const M_VOLTAR_VISUAL: usize = 6695;
const M_PALAVRA: usize = 99;
const M_CODIGOS: usize = 96;
const M_USO: usize = 97;
/// O visual do Alt+Tab e a letra da música: de tantos em diante, na ordem das opções.
const M_VISUAL: usize = 6900;
const M_LETRA: usize = 6910;
/// Um foco de tantos minutos.
const M_FOCO: usize = 6700;
const M_TIMER: usize = 100;
/// Depois dos números dos monitores e do timer.
const M_APPS: usize = 7000;

struct App {
    cfg: Config,
    cores: Cores,
    tela: Tela,
    /// Onde ficam a barra, o dock e o menu Iniciar: pode ser outro monitor.
    tela_barra: Tela,
    telas: usize,
    /// Há um jogo ou vídeo em tela cheia em algum monitor.
    cheia: bool,
    /// A versão nova de que a pessoa já foi avisada.
    avisei_versao: u64,
    /// O processo que parou de responder.
    travou: u32,
    gfx: Rc<Gfx>,
    par: Par,
    cena: Cena,
    ouvinte: Ouvinte,
    sit: Situacao,
    atual: Vista,
    dados: Dados,
    capa: Option<std::sync::Arc<midia::Capa>>,
    tempo: Option<midia::Tempo>,
    /// De que música é a letra (título e artista), e as linhas.
    letra: (String, String, Vec<Linha>),
    /// Quanto a pessoa já adiantou esta letra, em milissegundos.
    ajuste_da_letra: i64,
    /// Quanto dura a música para a qual ela foi pedida.
    total_da_letra: u64,
    alarmes: Vec<Alarme>,
    /// Um alarme está na ilha, esperando a pessoa.
    despertando: Option<Alarme>,
    /// O que mandar de volta ao programa do aviso que está na tela.
    resposta: nucleo::avisos::Resposta,
    /// Aonde leva um clique no aviso.
    clique: Option<Clique>,
    /// O arquivo da captura que está na ilha.
    captura: Option<String>,
    /// O andamento da música está na mão, nesta parte dela.
    arrastando: Option<f32>,
    /// Onde o botão desceu em cima da captura: dali pode sair um arrasto.
    pegou: Option<(i32, i32, String)>,
    gaveta: Gaveta,
    /// Com a gaveta aberta: o botão do mouse já foi solto desde que ela abriu.
    soltou: bool,
    /// O painel aberto, e o último que fechou: o clique que fecha não pode abrir de novo.
    painel: Option<paineis::Aberto>,
    painel_fechou: Option<(Comando, Instant)>,
    /// Painéis e menus que estão sumindo.
    saindo: Vec<Box<dyn std::any::Any>>,
    alternador: Option<Alternador>,
    /// Quanto a ilha ocupava, em MB, e quantas vezes ainda anotar.
    antes_do_alt_tab: f32,
    demora_do_alt_tab: Duration,
    anotar_alt_tab: u8,
    recorte: Option<Recorte>,
    bandeja: Option<Bandeja>,
    /// O jogo que está na frente, com o que foi ligado por causa dele.
    jogo: Option<Jogando>,
    jogos: Jogos,
    medidor_do_jogo: Option<MedidorDoJogo>,
    fim_timer: Option<Instant>,
    /// A contagem é de uma sessão de foco.
    foco: Option<Foco>,
    /// Os avisos que chegaram durante um jogo ou vídeo em tela cheia.
    no_jogo: Foco,
    /// A tela está apagada ou o PC está bloqueado: ninguém vê nada.
    ausente: bool,
    /// Um código que copiamos: não vai para a gaveta.
    segredo: String,
    /// Com o mouse na tela mas ainda na espera para abrir ou fechar.
    esperando: bool,
    sobre: desenho::Sobre,
    na_tomada: bool,
    medidor: Option<(desempenho::Medidor, temperatura::Placas)>,
    janela_marcada: bool,
    barra: Option<Barra>,
    dock: Option<Dock>,
    /// No lugar da barra de tarefas do Windows, nos estilos de outros tempos.
    tarefas: Option<Tarefas>,
    /// A cor do papel de parede, e se a parte de cima dele é clara.
    papel: Option<(Option<smooth_shapes::color::Color>, bool)>,
    lateral: Option<Lateral>,
    relogio: Option<Relogio>,
    tinta: Option<tinta::Tinta>,
    palco: Option<palco::Palco>,
    elenco: Option<elenco::Elenco>,
    rastro: Option<RastroDoMouse>,
    mosaico: Option<Mosaico>,
    animador: Option<Animador>,
    /// O menu Iniciar ou a tela de programas, enquanto está à mostra.
    inicio: Option<Aberto>,
    inicio_fechou: Option<Instant>,
    guardados: Guardados,
    /// Recebe os ícones dos programas enquanto a barra do Windows está escondida.
    recepcao: Option<Recepcao>,
    minimizados: Option<minimizados::Painel>,
    apps_mudaram: bool,
    revisoes: u8,
    minimizados_fechou: Option<Instant>,
    horario: Option<horario::Horario>,
    horario_fechou: Option<Instant>,
    /// A pasta do dock que está aberta, e quando a última fechou.
    pasta: Option<Box<dyn pasta::Aberta>>,
    pasta_fechou: Option<Instant>,
    volume: Option<(f32, bool)>,
    rede: Rede,
    enxugou: Instant,
}

/// Um jogo na frente e o que devolver quando ele sair.
struct Jogando {
    processo: u32,
    caminho: String,
    tela: Tela,
    ajustes: Ajustes,
    /// O plano de energia fomos nós que mudamos.
    mudou_plano: bool,
    prioridade: bool,
}

fn ler_config() -> Option<Config> {
    let mut c = Config::ler(&std::fs::read_to_string(util::pasta().join("config.json")).ok()?)?;
    // Só vale aqui, sem ir para o arquivo: quando a economia acaba, volta o que a pessoa escolheu
    c.modo_leve |= vigias::economizando();
    Some(c)
}
/// A cor da capa, enquanto a música toma conta. Zero: não toma.
static MUSICA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn sistema() -> Sistema {
    let cor = MUSICA.load(std::sync::atomic::Ordering::Relaxed);
    Sistema {
        musica: (cor != 0).then(|| rgb(cor & 0xFFFFFF)),
        ..sistema_sem_musica()
    }
}
fn sistema_sem_musica() -> Sistema {
    const PERSONALIZAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let abgr = util::ler_dword(r"Software\Microsoft\Windows\DWM", "AccentColor");
    Sistema {
        musica: None,
        claro: util::ler_dword(PERSONALIZAR, "SystemUsesLightTheme").unwrap_or(1) == 1,
        transparencia: util::ler_dword(PERSONALIZAR, "EnableTransparency").unwrap_or(1) == 1,
        destaque: abgr.map(|v| rgb((v & 0xFF) << 16 | (v & 0xFF00) | (v >> 16 & 0xFF))),
    }
}
/// O monitor da ilha, o da barra e quantos existem.
fn escolher_telas(cfg: &Config) -> (Tela, Tela, usize) {
    let telas = janelas::telas();
    let (ilha, barra) = cfg.monitores(telas.len());
    let de = |i: usize| {
        telas.get(i).copied().unwrap_or(Tela {
            area: (0, 0, 1920, 1080),
            escala: 1.0,
        })
    };
    (de(ilha), de(barra), telas.len())
}

impl App {
    fn novo() -> Result<App> {
        let cfg = ler_config().unwrap_or_default();
        socorro::AVISAR.store(cfg.avisar_travados, std::sync::atomic::Ordering::Relaxed);
        let cores = cores(&cfg, sistema());
        let (tela, tela_barra, telas) = escolher_telas(&cfg);
        let gfx = Gfx::new()?;
        let par = Par::criar()?;
        let cena = Cena::nova(&gfx, par.vista, tela.escala, cfg.fator(), cfg.topo(telas))?;
        let mut a = App {
            cfg,
            cores,
            tela,
            tela_barra,
            telas,
            cheia: false,
            avisei_versao: 0,
            travou: 0,
            gfx,
            par,
            cena,
            ouvinte: Ouvinte::novo(),
            sit: Default::default(),
            atual: Vista::Escondida,
            dados: Default::default(),
            capa: None,
            tempo: None,
            letra: Default::default(),
            ajuste_da_letra: 0,
            total_da_letra: 0,
            alarmes: despertar::ler(),
            despertando: None,
            resposta: Default::default(),
            clique: None,
            captura: None,
            arrastando: None,
            pegou: None,
            gaveta: Gaveta::default(),
            soltou: false,
            painel: None,
            painel_fechou: None,
            saindo: vec![],
            alternador: None,
            antes_do_alt_tab: 0.0,
            demora_do_alt_tab: Duration::ZERO,
            anotar_alt_tab: 0,
            recorte: None,
            bandeja: None,
            jogo: None,
            jogos: Jogos::ler(&std::fs::read_to_string(util::pasta().join("jogos.json")).unwrap_or_default()),
            medidor_do_jogo: None,
            fim_timer: None,
            foco: None,
            no_jogo: Foco::default(),
            ausente: false,
            segredo: String::new(),
            esperando: false,
            sobre: None,
            na_tomada: vigias::bateria().is_some_and(|b| b.1),
            medidor: None,
            janela_marcada: false,
            barra: None,
            dock: None,
            tarefas: None,
            papel: None,
            lateral: None,
            relogio: None,
            tinta: None,
            palco: None,
            elenco: None,
            rastro: None,
            mosaico: None,
            animador: None,
            inicio: None,
            inicio_fechou: None,
            guardados: Guardados::default(),
            recepcao: None,
            minimizados: None,
            apps_mudaram: false,
            revisoes: 0,
            minimizados_fechou: None,
            horario: None,
            horario_fechou: None,
            pasta: None,
            pasta_fechou: None,
            volume: None,
            rede: Rede::default(),
            enxugou: Instant::now(),
        };
        a.gaveta.repor(copiar::ler_fixados());
        a.aplicar()?;
        a.conferir_janela();
        a.atualizar(true)?;
        Ok(a)
    }

    /// Cores, animação, lugar e teclas, conforme a configuração.
    fn ligar_avisos(&self) {
        let quer = self.cfg.mostrar_notificacoes || self.cfg.mostrar_codigos;
        avisos::mostrar(quer);
        avisos::ligar(quer || self.dock.as_ref().is_some_and(|d| d.quer_avisos()));
    }
    /// Os menus do botão direito, com as cores de agora.
    fn vestir_menus(&self) {
        let (s, qual) = (sistema(), estilo::iniciar(&self.cfg).unwrap_or(estilo::Iniciar::Ilha));
        opcoes::vestir(opcoes::Roupa {
            gfx: self.gfx.clone(),
            v: nucleo::iniciar::visual(qual, &self.cfg, s, self.cores.destaque),
            retro: qual == estilo::Iniciar::Retro,
            destaque: self.cores.destaque,
            claro: self.cores.claro,
            transparente: s.transparencia,
            parado: self.cfg.modo_leve,
        });
    }
    fn aplicar(&mut self) -> Result<()> {
        self.vestir_menus();
        self.largar_sobras();
        self.arrumar_barra()?;
        self.arrumar_dock()?;
        self.arrumar_tarefas()?;
        // Com a barra do Windows à mostra, quem mostra os ícones é ela, a não ser que a ilha também mostre algum
        let mut apps = self.cfg.ilha_apps.clone();
        if self.dock.is_some() {
            apps.extend(dock::ler_dados().into_iter().flat_map(|d| d.dock_widgets).map(|w| w.tipo));
        }
        recepcao::observar(&apps);
        self.ligar_avisos();
        if self.cfg.sem_barra_propria() {
            self.minimizados = None;
        }
        if self.cfg.sem_barra_propria() && self.cfg.ilha_apps.is_empty() {
            self.recepcao = None;
        } else if self.recepcao.is_none() {
            self.recepcao = Some(Recepcao::nova());
        }
        self.ler_apps();
        if self.cfg.ilha_apps.is_empty() {
            self.par.desligar(APPS_VIVOS);
        } else {
            self.par.alarme(APPS_VIVOS, 20_000);
        }
        self.arrumar_resto();
        self.cena.cores(&self.cores)?;
        self.cena.animacao(&self.cfg.animacao);
        let ((l, t, r, _), s) = (self.tela.area, self.tela.escala);
        let w = (LARGURA * s) as i32;
        self.par.colocar(l + (r - l - w) / 2, t, w, (ALTURA * s) as i32);
        match (self.cfg.barra_do_windows(), &self.bandeja) {
            (true, None) => self.bandeja = Bandeja::nova().ok(),
            (false, Some(_)) => self.bandeja = None,
            _ => {}
        }
        self.par.atalhos(estilo::lancador(&self.cfg.estilo_ativo).is_some(), self.mosaico.is_some());
        self.conferir_modo();
        self.contar_uso();
        som::assumir_teclas(self.cfg.ativada && self.cfg.mostrar_volume && self.cfg.substituir_popup_volume);
        Ok(())
    }
    fn contar_uso(&self) {
        if self.cfg.tempo_de_uso {
            uso::contar();
            self.par.alarme(USO, 15_000);
        } else {
            self.par.desligar(USO);
        }
    }
    /// Claro e escuro na hora marcada. O alarme não conta o tempo com o PC suspenso, então olha de vez em quando.
    fn conferir_modo(&self) {
        if tema::conferir(&self.cfg) {
            self.par.alarme(MODO, 5 * 60_000);
        } else {
            self.par.desligar(MODO);
        }
    }
    /// Põe, tira ou refaz a barra de cima, conforme o estilo.
    fn arrumar_barra(&mut self) -> Result<()> {
        if !nucleo::barra::tem_barra(&self.cfg.estilo_ativo) {
            self.barra = None;
            return Ok(());
        }
        let jeito = nucleo::barra::jeito(&self.cfg.estilo_ativo);
        if jeito == nucleo::barra::Jeito::Limpa {
            midia::olhar_papel(); // a resposta volta aqui, se ele for outro
        }
        let cores = nucleo::barra::cores_da_barra(&self.cfg, sistema(), self.papel.map(|p| p.1));
        match &mut self.barra {
            // Mantida: refazer mexeria à toa no espaço das janelas maximizadas
            Some(b) if b.serve(&self.gfx, self.tela_barra, jeito) => b.cores(cores),
            outra => {
                *outra = None; // a antiga devolve o espaço antes de a nova pedir
                let mut b = Barra::nova(&self.gfx, self.tela_barra, cores, jeito)?;
                b.rede(&self.rede)?;
                *outra = Some(b);
                vigias::rede();
                Ok(())
            }
        }
    }
    /// Com a opção ligada e uma música tocando, tudo fica na cor da capa; senão, volta ao normal.
    fn tomar_conta(&mut self) -> Result<()> {
        let cor = self
            .dados
            .cor_da_capa
            .filter(|_| (self.cfg.musica_toma_conta || self.palco.is_some()) && self.cfg.mostrar_midia && self.sit.midia);
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let novo = cor.map_or(0, |c| 1 << 24 | q(c.r) << 16 | q(c.g) << 8 | q(c.b));
        let mudou = MUSICA.swap(novo, std::sync::atomic::Ordering::Relaxed) != novo;
        if mudou {
            self.vestir()?;
        }
        match (cor, &self.tinta) {
            (None, _) => self.tinta = None,
            (Some(c), Some(t)) if t.serve(&self.gfx) => {
                if mudou {
                    t.cor(&self.gfx, c)?;
                }
            }
            (Some(c), _) => {
                self.tinta = None;
                self.tinta = Some(tinta::Tinta::nova(&self.gfx, c)?);
                self.afundar();
            }
        }
        Ok(())
    }
    /// Tudo o que já está na tela passa para as cores de agora, aos poucos e sem ser refeito.
    fn vestir(&mut self) -> Result<()> {
        let novas = cores(&self.cfg, sistema());
        let mesmo_vidro = (novas.claro, novas.vidro) == (self.cores.claro, self.cores.vidro);
        self.cores = novas;
        if mesmo_vidro {
            self.cena.recolorir(&self.cores)?;
        } else {
            self.cena.cores(&self.cores)?;
        }
        self.cena.cor_da_musica(self.dados.cor_da_capa)?;
        self.vestir_menus();
        self.arrumar_barra()?;
        self.arrumar_dock()?;
        self.arrumar_tarefas()?;
        if let Some(l) = &mut self.lateral {
            l.cores(self.cores)?;
        }
        let qual = self.cfg_inicio();
        if let (Some(a), Some(qual)) = (&mut self.inicio, qual) {
            a.vestir(nucleo::iniciar::visual(qual, &self.cfg, sistema(), self.cores.destaque), &mut self.guardados)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- tela da música

    fn alternar_palco(&mut self) -> Result<()> {
        if self.palco.is_some() {
            return self.fechar_palco();
        }
        if !self.sit.midia || self.cheia {
            return Ok(());
        }
        self.fechar_painel();
        self.fechar_inicio();
        let mut p = palco::Palco::novo(&self.gfx, self.tela, self.cfg.modo_leve)?;
        p.musica(&self.dados.titulo, &self.dados.artista, self.dados.tocando)?;
        p.imagem(self.dados.capa.as_ref(), self.dados.ambiente.as_ref(), true)?;
        if self.sit.letra {
            p.letra(&self.letra.2)?;
        }
        p.tempo(self.tempo)?;
        p.aparecer()?;
        self.palco = Some(p);
        self.par.levantar(); // a ilha e o dock continuam por cima
        midia::capa_grande(true);
        midia::seguir(true);
        midia::pedir(midia::Pedido::Tempo);
        self.sit.mouse = false;
        self.dados.canto = None; // a letra da tela começa do ponto em que a música está
        self.tomar_conta()?;
        self.atualizar(true)?;
        self.cantar()
    }
    fn fechar_palco(&mut self) -> Result<()> {
        let Some(p) = self.palco.take() else { return Ok(()) };
        midia::capa_grande(false);
        if self.cfg.modo_leve || p.despedir().is_err() {
            drop(p);
        } else {
            self.sumindo(Box::new(p));
        }
        self.par.alarme(ENXUGAR, 3000);
        self.tomar_conta()?;
        self.atualizar(true)
    }
    /// Um jogo ou outra janela tomou o monitor dela: não há por que continuar mexendo embaixo.
    fn conferir_palco(&mut self) {
        let Some(p) = &self.palco else { return };
        let coberta = janelas::em_uso()
            .is_some_and(|(a, maximizada)| cobre_tudo(a, p.tela.area) || maximizada && janelas::tela_em(((a.0 + a.2) / 2, (a.1 + a.3) / 2)).0.area == p.tela.area);
        if self.cheia || coberta {
            if let Err(e) = self.fechar_palco() {
                util::anotar(&format!("tela da música: {e}"));
            }
        }
    }
    /// A cor da música e o relógio ficam em cima do papel de parede, nesta ordem.
    fn afundar(&self) {
        let mut l = self.tinta.as_ref().map_or(vec![], |t| t.janelas());
        l.extend(self.relogio.as_ref().map(|r| r.janela()));
        if !l.is_empty() {
            relogio::afundar(&l);
        }
    }
    fn musica_no_dock(&mut self) -> Result<()> {
        if let Some(t) = &mut self.tarefas {
            let midia = self.sit.midia && !self.dados.titulo.is_empty();
            t.musica(
                midia.then(|| (self.dados.titulo.clone(), self.sit.tocando)),
                self.dados.capa.clone().filter(|_| midia),
            )?;
        }
        let Some(d) = &mut self.dock else { return Ok(()) };
        let (m, midia) = (&self.dados, self.sit.midia);
        d.musica(
            midia.then(|| (m.titulo.clone(), m.artista.clone(), self.sit.tocando)),
            m.capa.clone().filter(|_| midia),
            self.cfg.disco_girando && !self.cfg.modo_leve,
        )
    }
    /// Põe, tira ou refaz o dock, conforme o estilo.
    fn arrumar_dock(&mut self) -> Result<()> {
        // Arquivo pela metade: o aviso da gravação completa chega em seguida
        let Some(dados) = dock::ler_dados().or_else(|| self.dock.is_none().then(Default::default)) else {
            return Ok(());
        };
        let Some(forma) = nucleo::dock::forma(&self.cfg.estilo_ativo, &dados.dock_posicao) else {
            self.dock = None;
            return Ok(());
        };
        let s = sistema();
        let cores = nucleo::dock::cores_do_dock(&self.cfg, s, forma);
        match &mut self.dock {
            Some(d) if d.serve(&self.gfx, self.tela_barra, forma) => d.configurar(forma, dados, cores, s.transparencia),
            outro => {
                *outro = None; // o antigo devolve o espaço antes de o novo pedir
                let mut d = Dock::novo(&self.gfx, self.tela_barra, forma, dados, cores, s.transparencia)?;
                d.volume(self.volume)?;
                d.internet(&self.rede)?;
                *outro = Some(d);
                self.musica_no_dock()?;
                som::informar();
                vigias::rede();
                self.par.levantar();
                Ok(())
            }
        }
    }
    /// O que este estilo não tem sai antes de o resto entrar: quem fica no lugar da barra de tarefas a devolve ao sair,
    /// e isso não pode acontecer depois de o próximo já a ter escondido.
    fn largar_sobras(&mut self) {
        let e = &self.cfg.estilo_ativo;
        if nucleo::dock::forma(e, "").is_none() {
            self.dock = None;
        }
        let serve = |t: &Tarefas| estilo::barra(e).is_some_and(|b| t.serve(&self.gfx, self.tela_barra, b));
        if !self.tarefas.as_ref().is_some_and(serve) {
            self.tarefas = None;
        }
    }
    fn arrumar_tarefas(&mut self) -> Result<()> {
        let Some(qual) = estilo::barra(&self.cfg.estilo_ativo) else { return Ok(()) };
        // Arquivo pela metade: o aviso da gravação completa chega em seguida
        let Some(dados) = dock::ler_dados().or_else(|| self.tarefas.is_none().then(Default::default)) else {
            return Ok(());
        };
        let s = sistema();
        let cores = nucleo::dock::cores_da_barra_de_baixo(qual, &self.cfg, s);
        if let Some(t) = &mut self.tarefas {
            return t.configurar(dados, s.claro, cores, s.transparencia);
        }
        let mut t = Tarefas::nova(&self.gfx, self.tela_barra, qual, dados, s.claro, cores, s.transparencia)?;
        t.papel(self.papel.and_then(|p| p.0))?;
        t.mudo(self.volume.is_some_and(|v| v.1))?;
        t.rede(&self.rede)?;
        self.tarefas = Some(t);
        self.musica_no_dock()?;
        vigias::rede();
        som::informar();
        self.par.levantar();
        Ok(())
    }
    /// Molduras, mosaico, painel, relógio, rastro e animações. Se um deles falhar, os outros seguem.
    fn arrumar_resto(&mut self) {
        let e = self.cfg.estilo_ativo.clone();
        // O relógio, o rastro e as animações não mudam a cada música: teriam de ser refeitos
        let destaque = cores(&self.cfg, sistema_sem_musica()).destaque;
        let falhou = |oque: &str, e: Error| util::anotar(&format!("{oque}: {e}"));
        molduras::usar(estilo::moldura(&e));
        controle::usar(e == "Console");

        if !estilo::mosaico(&e) {
            self.mosaico = None;
        } else if self.mosaico.is_none() {
            self.mosaico = Some(Mosaico::default());
            self.par.alarme(ORGANIZAR, 300); // depois de as barras tomarem o lugar delas
        }

        if !self.elenco.as_ref().is_some_and(|p| self.cfg.palco && p.serve(&self.gfx, self.tela_barra)) {
            self.tirar_elenco();
            if self.cfg.palco {
                match elenco::Elenco::novo(&self.gfx, self.tela_barra, self.cfg.modo_leve) {
                    Ok(p) => self.elenco = Some(p),
                    Err(e) => falhou("palco", e),
                }
            }
        }

        let serve = self.lateral.as_ref().is_some_and(|l| l.serve(&self.gfx, self.tela_barra));
        if !estilo::painel_lateral(&e) || !serve {
            self.lateral = None;
        }
        if estilo::painel_lateral(&e) {
            let r = match &mut self.lateral {
                Some(l) => l.cores(self.cores),
                None => Lateral::novo(&self.gfx, self.tela_barra, self.cores).map(|l| self.lateral = Some(l)),
            };
            r.unwrap_or_else(|e| falhou("painel lateral", e));
        }

        if !self.relogio.as_ref().is_some_and(|r| r.serve(&self.gfx, self.tela, &self.cfg, destaque)) {
            self.relogio = None;
            if relogio::quer(&self.cfg) {
                match Relogio::novo(&self.gfx, self.tela, &self.cfg, destaque) {
                    Ok(r) => self.relogio = Some(r),
                    Err(e) => falhou("relógio na tela", e),
                }
            }
        }

        let como = (self.cfg.rastro_mouse.clone(), destaque, self.tela.escala);
        if self.cfg.modo_leve || self.rastro.as_ref().is_none_or(|r| r.como != como) {
            self.rastro = None;
        }
        if self.rastro.is_none() && !self.cfg.modo_leve {
            self.rastro = RastroDoMouse::novo(&como.0, destaque, como.2);
        }

        let quer = self.cfg.animar_janelas && !self.cfg.modo_leve;
        let movimento = estilo::movimento(&e).filter(|_| quer).map(|m| (m, m.cor.map_or(destaque, rgb)));
        levar::animar(movimento.as_ref().map_or(if quer { 260 } else { 0 }, |m| m.0.ms));
        match movimento {
            Some((m, cor)) if self.animador.as_ref().is_some_and(|a| a.serve(&self.gfx, m, cor)) => {}
            outro => {
                self.animador = None; // o antigo devolve a animação do Windows antes de o novo a tomar
                if let Some((m, cor)) = outro {
                    match Animador::novo(&self.gfx, m, cor) {
                        Ok(a) => self.animador = Some(a),
                        Err(e) => falhou("animações", e),
                    }
                }
            }
        }

        self.afundar();
        self.arrumar_tecla();
        if self.qual_inicio().is_some() {
            self.guardados.renovar(e == "Console"); // a lista já fica pronta para o primeiro clique
        }
    }
    /// As janelas voltam ao lugar delas e a cortina some.
    fn tirar_elenco(&mut self) {
        let Some(mut p) = self.elenco.take() else { return };
        if !self.cfg.modo_leve && p.serve(&self.gfx, self.tela_barra) && p.despedir().is_ok() {
            self.sumindo(Box::new(p));
        }
        self.par.alarme(ENXUGAR, 3000);
        self.organizar_logo();
    }
    fn conferir_elenco(&mut self) {
        let pode = !self.cheia && !self.ausente;
        if let Some(Err(e)) = self.elenco.as_mut().map(|p| p.conferir(pode, &mut self.guardados)) {
            util::anotar(&format!("palco: {e}"));
            self.elenco = None;
        }
    }
    fn arrumar_tecla(&self) {
        tecla::assumir(estilo::iniciar(&self.cfg).is_some() && !self.cheia);
        tecla::assumir_alt_tab(self.cfg.alt_tab_proprio && !self.cheia);
        tecla::assumir_travas(self.cfg.avisar_teclas && !self.cheia);
        espiar::assumir(self.cfg.ver_com_espaco && !self.cheia);
    }

    // ---------------------------------------------------------------- menu Iniciar

    /// O menu que está aberto é um que tem cores próprias para trocar?
    fn cfg_inicio(&self) -> Option<estilo::Iniciar> {
        self.qual_inicio().filter(|q| !q.tela_cheia())
    }
    fn qual_inicio(&self) -> Option<estilo::Iniciar> {
        estilo::lancador(&self.cfg.estilo_ativo).or_else(|| estilo::iniciar(&self.cfg))
    }
    fn fechar_inicio(&mut self) {
        if let Some(a) = self.inicio.take() {
            self.guardados.aliviar(&a.ficam());
            arquivos::esquecer();
            if self.cfg.modo_leve || a.despedir().is_err() {
                drop(a);
                self.gfx.trim();
                self.par.alarme(ENXUGAR, 3000);
            } else {
                self.sumindo(Box::new(a));
            }
            self.inicio_fechou = Some(Instant::now());
        }
    }
    /// Abre, ou fecha se já está aberto. Sem um nosso, é o do Windows.
    fn alternar_inicio(&mut self) -> Result<()> {
        // O clique que fechou o menu também chega ao botão: não pode abrir de novo
        let agora_mesmo = self.inicio_fechou.take().is_some_and(|q| q.elapsed() < Duration::from_millis(350));
        if self.inicio.is_some() || agora_mesmo {
            self.fechar_inicio();
            self.inicio_fechou = None;
            return Ok(());
        }
        let Some(qual) = self.qual_inicio() else {
            janelas::tecla_windows();
            return Ok(());
        };
        self.guardados.renovar(qual == estilo::Iniciar::Cartoes);
        let g = &mut self.guardados;
        let aberto = if qual.tela_cheia() {
            Lancador::novo(&self.gfx, self.tela_barra, qual, self.cores.destaque, g).map(|l| Aberto::Tela(Box::new(l)))
        } else {
            let s = sistema();
            let v = nucleo::iniciar::visual(qual, &self.cfg, s, self.cores.destaque);
            let dados = dock::ler_dados().unwrap_or_default();
            // No automático, o menu nasce do botão do dock; sem dock, segue a barra do Windows; na Ilha total, sai da ilha
            let mut onde = self.cfg.iniciar_posicao.as_str();
            let botao = self.dock.as_ref().and_then(Dock::lugar_do_iniciar);
            if !matches!(onde, "Centro" | "Embaixo" | "Esquerda" | "Ilha") {
                const AVANCADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
                let barra_na_esquerda = self.cfg.sem_barra_propria() && util::ler_dword(AVANCADO, "TaskbarAl") == Some(0);
                onde = match () {
                    _ if self.cfg.estilo_ativo == "IlhaTotal" => "Ilha",
                    _ if barra_na_esquerda => "Esquerda",
                    _ => "Automatico",
                };
            }
            let tela = if onde == "Ilha" { self.tela } else { self.tela_barra };
            let ilha = tela.area.1 + ((self.cfg.topo(self.telas) + 34.0 * self.cfg.fator()) * tela.escala) as i32;
            Menu::novo(
                &self.gfx,
                tela,
                qual,
                v,
                s.claro,
                dados,
                iniciar::Tocando::de(&self.dados, self.sit.midia && self.cfg.mostrar_midia),
                (onde, botao, ilha),
                g,
            )
            .map(|m| Aberto::Menu(Box::new(m)))
        };
        match aberto {
            Ok(a) => self.inicio = Some(a),
            Err(e) => {
                util::anotar(&format!("menu Iniciar: {e}"));
                janelas::tecla_windows();
            }
        }
        Ok(())
    }

    // ---------------------------------------------------------------- janelas dos programas

    /// O ícone da janela no dock ou na barra. Sem ícone à mostra, vale a ilha, ou o meio da barra do Windows.
    fn lugar_do_icone(&self, h: isize) -> Lugar {
        let no_dock = self.dock.as_ref().and_then(|d| d.lugar_da_janela(h));
        no_dock.or_else(|| self.botao_na_barra(h)).unwrap_or_else(|| {
            let ((l, t, r, b), s) = (self.tela.area, self.tela.escala);
            let lado = 44.0 * s;
            let y = if self.cfg.barra_do_windows() {
                b as f32 - lado
            } else {
                t as f32 + self.cfg.topo(self.telas) * s
            };
            [(l + r) as f32 / 2.0 - lado / 2.0, y, lado, lado]
        })
    }
    fn botao_na_barra(&self, h: isize) -> Option<Lugar> {
        self.tarefas.as_ref()?.lugar_da_janela(h)
    }
    /// Uma animação que falha não pode derrubar o resto: desliga e segue.
    fn animar(&mut self, f: impl FnOnce(&mut Animador) -> Result<()>) {
        if self.cheia || levar::levando() {
            return;
        }
        if let Some(Err(e)) = self.animador.as_mut().map(f) {
            util::anotar(&format!("animação: {e}"));
            self.animador = None;
        }
    }
    fn janela_apareceu(&mut self, h: isize) {
        let botao = self.botao_na_barra(h);
        self.animar(|a| a.conheceu(h, botao));
    }
    /// Liga ou desliga o Palco; a configuração gravada é que o põe e tira.
    fn alternar_elenco(&mut self) {
        let sim = !self.cfg.palco;
        util::mudar_json(|v| v["Palco"] = sim.into());
    }
    fn organizar_logo(&self) {
        if self.mosaico.is_some() {
            self.par.alarme(ORGANIZAR, 120); // junta vários avisos seguidos num arranjo só
        }
    }

    /// A configuração, o tema ou a tela mudou.
    fn recarregar(&mut self) -> Result<()> {
        let antes = self.cfg.estilo_ativo.clone();
        if let Some(c) = ler_config() {
            self.cfg = c;
        }
        self.fechar_inicio();
        if self.palco.take().is_some() {
            midia::capa_grande(false);
        }
        self.minimizados = None;
        self.horario = None;
        self.pasta = None;
        let (tela, tela_barra, telas) = escolher_telas(&self.cfg);
        let novas = cores(&self.cfg, sistema());
        self.fechar_painel();
        self.saindo.clear(); // o alarme que os soltaria é da janela que vai embora
        self.gfx.recover();
        (self.tela, self.tela_barra, self.telas) = (tela, tela_barra, telas);
        self.cores = novas;
        // Refazer a cena inteira é rápido e não deixa resto da escala ou das cores antigas
        self.cena = {
            // O Windows aceita um alvo por janela: o velho sai antes de o novo entrar
            self.par.largar_tecla();
            std::mem::replace(&mut self.par, Par::criar()?).destruir();
            Cena::nova(&self.gfx, self.par.vista, tela.escala, self.cfg.fator(), self.cfg.topo(self.telas))?
        };
        self.atual = Vista::Escondida;
        self.sit.mouse = false;
        self.sobre = None;
        self.esperando = false;
        self.aplicar()?;
        self.cena.cor_da_musica(self.dados.cor_da_capa)?;
        self.tomar_conta()?; // os monitores podem ser outros
        self.religar_alarmes();
        self.conferir_janela();
        if self.cfg.estilo_ativo == "Console" && antes != "Console" {
            self.alternar_inicio()?; // o Console já começa na tela de cartões
        }
        self.atualizar(true)
    }
    /// Os alarmes são da janela; com janela nova, precisam ser ligados de novo.
    fn religar_alarmes(&mut self) {
        self.janela_marcada = false;
        self.apps_mudaram = false;
        if self.fim_timer.is_some() {
            self.par.alarme(CONTAGEM, 1000);
        }
        if self.sit.aviso.is_some() {
            self.par.alarme(AVISO, 1500);
        }
        if self.sit.coberta {
            self.par.alarme(ESPIAR, 200);
        }
        if self.sit.captura {
            self.par.alarme(CAPTURA, 7000);
        }
        if self.sit.gaveta.is_some() {
            self.par.alarme(FORA, 100);
        }
        self.armar_alarme();
        self.par.alarme(ENERGIA, 500);
        self.organizar_logo();
        self.par.alarme(MEMORIA, 30_000);
        self.par.alarme(AQUECER, 12_000);
    }

    /// Os programas escolhidos para a ilha que estão abertos. Devolve se algo mudou.
    fn ler_apps(&mut self) -> bool {
        let achados = self.cfg.ilha_apps.iter().filter_map(|e| Some((e, recepcao::procurar(e)?)));
        let mut achados: Vec<_> = achados.take(APPS_NA_ILHA).collect();
        let mut largura = 0;
        achados.retain(|(_, m)| {
            largura += largura_do_app(cargas(&m.nome).len());
            largura <= 300 // com a música junto, é o que cabe na janela da ilha
        });
        let antes = std::mem::take(&mut self.dados.apps);
        let iguais = antes.len() == achados.len()
            && antes
                .iter()
                .zip(&achados)
                .all(|(a, (e, m))| (&a.endereco, a.serie, &a.dica, a.aparelho) == (*e, m.serie, &m.nome, recepcao::aparelho(m)));
        if iguais {
            self.dados.apps = antes;
            return false;
        }
        let um = |(e, m): (&String, recepcao::Minimizado)| desenho::App {
            endereco: e.clone(),
            imagem: match antes.iter().find(|a| a.endereco == *e && a.serie == m.serie) {
                Some(a) => a.imagem.clone(),
                None => recepcao::imagem(m.icone).map(|c| Bitmap::new(c.w, c.h, c.pixels)),
            },
            cargas: cargas(&m.nome),
            aparelho: recepcao::aparelho(&m),
            dica: m.nome,
            serie: m.serie,
        };
        self.dados.apps = achados.into_iter().map(um).collect();
        self.sit.apps = self.dados.apps.len() as u8;
        self.sit.largura_apps = self.dados.apps.iter().map(|a| largura_do_app(a.cargas.len())).sum();
        true
    }
    /// Mostra o que tem de ser mostrado agora. `repintar`: o conteúdo mudou, mesmo que a vista seja a mesma.
    fn atualizar(&mut self, repintar: bool) -> Result<()> {
        self.sit.timer = self.fim_timer.is_some();
        (self.dados.leve, self.dados.disco) = (self.cfg.modo_leve, self.cfg.disco_girando);
        self.dados.foco = self.foco.is_some();
        paineis::EM_FOCO.store(self.dados.foco, std::sync::atomic::Ordering::Relaxed);
        if self.sit.mic {
            self.dados.mic.2 = microfone::mudo();
        }
        if self.sit.painel && repintar {
            let m = self.tocando();
            if let Some(p) = &mut self.painel {
                p.musica(m)?;
            }
        }
        let v = vista(&self.cfg, self.sit);
        midia::seguir(pareado::olhando() || self.sit.painel || self.palco.is_some() || matches!(v, Vista::Midia { .. } | Vista::Compacta { letra: true, .. }));
        let antes = std::mem::replace(&mut self.atual, v);
        if v == antes && !repintar {
            return Ok(());
        }
        if v != antes {
            (self.sobre, self.arrastando) = (None, None);
            match v {
                Vista::Relogio { .. } => self.par.alarme(RELOGIO, 5000),
                _ => self.par.desligar(RELOGIO),
            }
            if matches!(v, Vista::Midia { letra: true, .. } | Vista::Compacta { letra: true, .. }) {
                self.par.alarme(LETRA, 30);
            }
            if matches!(v, Vista::Midia { .. }) {
                self.par.alarme(PROGRESSO, 1000);
            } else {
                self.par.desligar(PROGRESSO);
            }
            match v {
                Vista::Chamada if !self.cfg.modo_leve => self.par.alarme(CAPTAR, 60),
                Vista::Chamada => self.par.alarme(CAPTAR, 250),
                _ => self.par.desligar(CAPTAR),
            }
            if v == Vista::Desempenho {
                let mut m = desempenho::Medidor::novo();
                self.dados.uso = m.medir();
                self.dados.uso.cpu = None; // a primeira leitura não tem com o que comparar
                self.medidor = Some((m, temperatura::Placas::novas()));
                self.par.alarme(DESEMPENHO, 1000);
            } else if self.medidor.take().is_some() {
                self.par.desligar(DESEMPENHO);
            }
        }
        if v == Vista::Escondida {
            if antes != Vista::Escondida {
                self.par.alcance(None);
                self.cena.equalizador(v, false, false)?;
                self.cena.esconder()?;
                self.par.alarme(SUMIR, 220);
            }
            return Ok(());
        }
        if matches!(v, Vista::Relogio { .. }) {
            self.ler_relogio();
        }
        self.dados.tempo = self.tempo_na_tela();
        if v == antes {
            self.cena.pintar(v, &self.dados, &self.cores, self.sobre)?;
        } else {
            self.cena.ir(v, &self.dados, &self.cores, self.sobre)?;
            let (r, raio) = self.cena.lugar(v);
            self.par.alcance(Some((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, raio as i32)));
        }
        let tocando = matches!(v, Vista::Compacta { tocando: true, timer: false, .. });
        self.cena.equalizador(v, tocando, !self.cfg.modo_leve)?;
        let nivel = if self.dados.mudo { 0.0 } else { self.dados.volume };
        self.cena.volume((v == Vista::Aviso(Aviso::Volume)).then_some(nivel))
    }

    fn anotar_volume(&mut self, v: Option<(f32, bool)>) -> Result<()> {
        self.volume = v;
        if let Some(t) = &mut self.tarefas {
            t.mudo(v.is_some_and(|v| v.1))?;
        }
        match &mut self.dock {
            Some(d) => d.volume(v),
            None => Ok(()),
        }
    }
    fn avisar(&mut self, a: Aviso, ms: u32) -> Result<()> {
        if self.atual.expandida() || self.despertando.is_some() {
            return self.atualizar(true); // com a ilha aberta, o aviso só atrapalharia
        }
        self.sit.aviso = Some(a);
        self.par.alarme(AVISO, ms);
        self.atualizar(true)
    }

    fn nome_do_aviso(&self, quem: &str) -> String {
        let endereco = format!("{}{quem}", apps::PASTA);
        let achado = self.guardados.apps.iter().find(|a| a.comando.eq_ignore_ascii_case(&endereco));
        achado.map_or_else(|| nucleo::avisos::nome_de_quem(quem), |a| a.nome.clone())
    }
    /// Um programa mandou um aviso: aparece na ilha, a não ser que a pessoa já esteja nele ou não queira ser incomodada.
    fn notificar(&mut self, quem: String, titulo: String, texto: String, resposta: Option<nucleo::avisos::Resposta>, clique: Option<Clique>) -> Result<()> {
        // Quem assiste a uma transmissão não precisa ler as mensagens nem os códigos da pessoa
        if self.cfg.silencio_ao_compartilhar && vigias::tela_compartilhada() {
            return Ok(());
        }
        if self.cfg.mostrar_codigos && !self.cheia {
            if let Some(codigo) = nucleo::avisos::codigo(&titulo, &texto) {
                self.dados.codigo = (codigo, self.nome_do_aviso(&quem));
                return self.avisar(Aviso::Codigo, 12_000);
            }
        }
        // A captura já aparece na ilha do nosso jeito
        let captura = ["ScreenSketch", "ScreenClipping", "SnippingTool"].iter().any(|c| quem.contains(c));
        if self.cfg.mostrar_notificacoes && self.cheia && !captura && self.foco.is_none() && !avisos::em_uso(&quem) {
            let nome = self.nome_do_aviso(&quem);
            self.no_jogo.guardar(&nome);
            return Ok(());
        }
        let quieto = !matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_ACCEPTS_NOTIFICATIONS | QUNS_APP));
        if !self.cfg.mostrar_notificacoes || self.cheia || quieto || avisos::em_uso(&quem) || (captura && self.cfg.mostrar_capturas) {
            return Ok(());
        }
        let nome = self.nome_do_aviso(&quem);
        if let Some(f) = &mut self.foco {
            f.guardar(&nome); // espera o fim do foco
            return Ok(());
        }
        let endereco = format!("{}{quem}", apps::PASTA);
        self.dados.aviso = desenho::Notificacao {
            nome,
            imagem: self.guardados.icone(&endereco, icones::para(40.0, self.tela.escala * self.cfg.fator())),
            quem,
            titulo,
            texto,
        };
        let da = resposta.is_some();
        self.resposta = resposta.unwrap_or_default();
        self.clique = clique;
        self.avisar(if da { Aviso::Mensagem } else { Aviso::Notificacao }, if da { 8000 } else { 5500 })
    }
    /// A linha da música que está sendo cantada, e quando trocar.
    fn cantar(&mut self) -> Result<()> {
        self.par.desligar(LETRA);
        let Some(t) = self.tempo.filter(|_| self.sit.letra) else { return Ok(()) };
        let vendo = match self.atual {
            _ if self.sit.painel || self.palco.is_some() => self.cfg.letra_da_musica != "Nao",
            Vista::Midia { letra, .. } | Vista::Compacta { letra, .. } => letra,
            _ => false,
        };
        if !vendo {
            return Ok(());
        }
        // Um tantinho antes, para dar tempo de ler
        let ms = t.agora() + 150;
        let (atual, depois, troca) = nucleo::letra::agora(&self.letra.2, ms);
        if let Some(q) = troca.filter(|_| t.tocando) {
            self.par.alarme(LETRA, (q - ms).clamp(30, 60_000) as u32);
        }
        if t.lido.elapsed() > Duration::from_secs(10) {
            midia::pedir(midia::Pedido::Tempo); // a pessoa pode ter pulado um pedaço
        }
        let nova = (atual, depois);
        let canto = (self.cfg.letra_por_palavra && !self.cfg.modo_leve)
            .then(|| vivo::Canto::novo(&nucleo::letra::ritmo(&self.letra.2, ms), t.agora(), t.velocidade, t.tocando))
            .flatten();
        if let Some(p) = &mut self.palco {
            p.cantar(ms, &canto)?; // tem a letra inteira: sabe sozinha em que verso está
        }
        let segue = match (&self.dados.canto, &canto) {
            (Some(a), Some(b)) => a.igual(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if self.dados.letra != nova || !segue {
            (self.dados.letra, self.dados.canto) = (nova, canto);
            if let Some(p) = &mut self.painel {
                p.canto(self.dados.canto.clone());
            }

            if self.sit.painel {
                return self.andou();
            }
            return self.cena.cantar(self.atual, &self.dados, &self.cores);
        }
        Ok(())
    }
    /// Agora se sabe quanto a música dura: dá para procurar a letra dela.
    fn procurar_letra(&mut self) {
        let Some(t) = self.tempo.filter(|_| self.cfg.letra_da_musica != "Nao") else {
            return;
        };
        let (titulo, artista) = (&self.dados.titulo, &self.dados.artista);
        if !titulo.is_empty() && (&self.letra.0, &self.letra.1) != (titulo, artista) {
            self.letra = (titulo.clone(), artista.clone(), vec![]);
            (self.sit.letra, self.dados.letra, self.dados.canto) = (false, Default::default(), None);
            (self.ajuste_da_letra, self.total_da_letra) = (0, t.total);
            letra::pedir(titulo.clone(), artista.clone(), t.total);
        }
    }
    fn ler_relogio(&mut self) {
        let t = unsafe { GetLocalTime() };
        self.dados.hora = format!("{:02}:{:02}", t.wHour, t.wMinute);
        self.dados.data = texto::data(t.wDayOfWeek, t.wDay, t.wMonth);
        self.dados.bateria = if self.cfg.mostrar_bateria { vigias::bateria() } else { None };
    }

    /// Tela cheia? Alguma janela no lugar da ilha?
    fn conferir_janela(&mut self) {
        let (m, topo, s) = (self.tela.area, self.cfg.topo(self.telas), self.tela.escala);
        let j = janelas::em_uso();
        // Um jogo num monitor não esconde o que está no outro
        let cobre = |monitor| j.is_some_and(|(a, maximizada)| cobre_tudo(a, monitor) && !maximizada);
        janelas::sair_da_frente(self.cfg.esconder_em_tela_cheia);
        let (na_ilha, na_barra) = (janelas::tela_cheia_em(m), janelas::tela_cheia_em(self.tela_barra.area));
        // Com a tela apagada nada precisa se mexer, nem ser lido
        let (na_ilha, na_barra) = (na_ilha || self.ausente, na_barra || self.ausente);
        let some = self.cfg.esconder_em_tela_cheia || self.ausente;
        self.sit.tela_cheia = some && na_ilha;
        let esconder_barra = some && na_barra;
        let cheia = janelas::telas().iter().any(|t| cobre(t.area));
        if std::mem::replace(&mut self.cheia, cheia) != cheia {
            self.par.alarme(ENXUGAR, 5000);
            if !cheia && !self.no_jogo.perdidos.is_empty() {
                self.par.alarme(RESUMO, 2000);
            }
            uso::tela_cheia(cheia);
            socorro::CHEIA.store(cheia, std::sync::atomic::Ordering::Relaxed);
        }
        self.conferir_jogo(j.is_some_and(|(_, maximizada)| !maximizada));
        if let Some(b) = &mut self.barra {
            b.mostrar(!esconder_barra);
            if let Err(e) = b.app(janelas::app_em_uso()) {
                util::anotar(&format!("barra: {e}"));
            }
        }
        if let Some(d) = &mut self.dock {
            d.mostrar(!esconder_barra);
            d.afastar_soltos(self.cfg.esconder_em_tela_cheia);
        }
        // Estes ficam por cima de tudo, então saem da frente de um jogo mesmo se a ilha foi configurada para ficar
        if let Some(t) = &self.tarefas {
            t.mostrar(!na_barra);
        }
        if let Some(Err(e)) = self.lateral.as_mut().map(|l| l.mostrar(!na_barra)) {
            util::anotar(&format!("painel lateral: {e}"));
        }
        self.afundar();
        self.conferir_palco();
        self.conferir_elenco();
        rastro::pausar(self.cheia || self.ausente);
        avisos::descansar(self.cheia || self.ausente);
        self.arrumar_tecla();
        let frente = abertas::da_frente();
        self.janela_apareceu(frente); // algumas ainda não estavam prontas quando o Windows avisou
        let arrastando = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0; // o efeito ficaria para trás da janela
        if self.animador.as_mut().is_some_and(|a| a.anotar(frente)) && !arrastando {
            self.animar(|a| a.entrar(frente, None)); // maximizou, ou voltou ao tamanho normal
        }
        let coberta = self.cfg.recolher_sob_janelas && j.is_some_and(|(a, _)| cobre_a_ilha(a, m, topo, s));
        if coberta != self.sit.coberta {
            self.sit.coberta = coberta;
            self.sit.espiando = false;
            if coberta {
                self.par.alarme(ESPIAR, 200); // só enquanto está escondida, para voltar quando o mouse encostar
            } else {
                self.par.desligar(ESPIAR);
            }
        }
    }
    /// Entrou, saiu ou trocou de jogo: liga e desliga o que foi escolhido para ele.
    fn conferir_jogo(&mut self, sem_moldura: bool) {
        let agora = if self.cheia && sem_moldura { janelas::processo_em_uso() } else { None };
        let agora = agora.and_then(|(pid, area)| {
            let caminho = programas::caminho(pid)?;
            let tela = janelas::telas().into_iter().find(|t| cobre_tudo(area, t.area))?;
            if std::env::current_exe().is_ok_and(|eu| nucleo::dock::igual(&eu.to_string_lossy(), &caminho)) {
                return None; // outra cópia nossa: a captura, a galeria, o papel de parede
            }
            // O turbo automático sempre valeu para qualquer tela cheia, mas vídeo e navegador não são jogos
            e_jogo(&caminho).then_some((pid, caminho, tela))
        });
        let Some((processo, caminho, tela)) = agora else {
            self.sair_do_jogo();
            return;
        };
        if self.jogos.viu(&programas::nome_do_arquivo(&caminho), &caminho) {
            if let Err(e) = std::fs::write(util::pasta().join("jogos.json"), self.jogos.gravar()) {
                util::anotar(&format!("não gravei os jogos: {e}"));
            }
        }
        let ajustes = self.jogos.ajustes(&caminho, &self.cfg);
        let mesmo = self
            .jogo
            .as_ref()
            .is_some_and(|j| (j.processo, &j.caminho, j.tela, &j.ajustes) == (processo, &caminho, tela, &ajustes));
        if mesmo {
            return;
        }
        self.sair_do_jogo();
        let mudou_plano = ajustes.alto && !leitor::alto_desempenho() && leitor::definir_plano(true);
        let prioridade = ajustes.prioridade && util::priorizar(processo, true);
        if !matches!(ajustes.medidor.as_str(), "" | "Nenhum") {
            match MedidorDoJogo::novo(&self.gfx, tela, &ajustes.medidor, processo, self.cores.destaque) {
                Ok(m) => self.medidor_do_jogo = Some(m),
                Err(e) => util::anotar(&format!("medidor do jogo: {e}")),
            }
        }
        util::anotar(&format!(
            "jogo: {} (turbo {}, prioridade {prioridade}, medidor {}), {:.0} MB",
            programas::sem_extensao(&caminho),
            ajustes.alto,
            ajustes.medidor,
            util::reservado()
        ));
        self.jogo = Some(Jogando {
            processo,
            caminho,
            tela,
            ajustes,
            mudou_plano,
            prioridade,
        });
    }
    fn sair_do_jogo(&mut self) {
        self.medidor_do_jogo = None;
        if let Some(j) = self.jogo.take() {
            if j.mudou_plano {
                leitor::definir_plano(false);
            }
            if j.prioridade {
                util::priorizar(j.processo, false);
            }
        }
    }
    fn mouse_no_topo(&self) -> bool {
        let ((l, t, r, _), s) = (self.tela.area, self.tela.escala);
        let (x, y) = mouse();
        y >= t && y <= t + (self.cfg.topo(self.telas) * s) as i32 + 3 && (x - (l + r) / 2).abs() < (150.0 * s) as i32
    }

    fn tempo_na_tela(&self) -> Option<(u64, u64)> {
        self.tempo.map(|t| (self.arrastando.map_or(t.agora(), |p| (t.total as f32 * p) as u64), t.total))
    }
    /// Só o tempo da música andou: pinta a faixa dele, e não tudo.
    fn andou(&mut self) -> Result<()> {
        self.dados.tempo = self.tempo_na_tela();
        if self.sit.painel {
            let m = self.tocando();
            return self.painel.as_mut().map_or(Ok(()), |p| p.musica(m));
        }
        match self.atual {
            Vista::Midia { tempo: true, .. } => self.cena.andar(self.atual, &self.dados, &self.cores, self.sobre),
            _ => Ok(()),
        }
    }
    /// Para o painel da ilha.
    fn tocando(&self) -> Option<paineis::Tocando> {
        let (d, letra) = (&self.dados, self.sit.letra && self.sit.tempo && self.cfg.letra_da_musica != "Nao");
        (self.cfg.mostrar_midia && self.sit.midia).then(|| paineis::Tocando {
            titulo: d.titulo.clone(),
            artista: d.artista.clone(),
            tocando: d.tocando,
            tempo: self.tempo.map(|t| (t.agora(), t.total)),
            letra: letra.then(|| d.letra.clone()),
            ajuste: self.ajuste_da_letra,
            capa: d.capa.clone(),
            ambiente: d.ambiente.clone(),
        })
    }
    /// Em que parte do andamento está o mouse, na ilha aberta.
    fn parte_da_musica(&self, x: i32) -> Option<f32> {
        let (r, _) = botoes(self.atual).into_iter().find(|b| b.1 == Acao::Progresso)?;
        Some(((self.cena.ponto(self.atual, x, 0).0 - r.x) / r.w).clamp(0.0, 1.0))
    }
    /// Pula para um ponto da música, de 0 a 1.
    fn pular(&mut self, parte: f32) -> Result<()> {
        let Some(t) = &mut self.tempo else { return Ok(()) };
        (t.ms, t.lido) = ((t.total as f32 * parte) as u64, Instant::now()); // já mostra, sem esperar o tocador
        midia::pedir(midia::Pedido::IrPara(t.ms));
        if let Some(p) = &mut self.palco {
            p.tempo(self.tempo)?;
        }
        self.atualizar(true)?;
        self.cantar()
    }

    // ---------------------------------------------------------------- alarmes

    /// Liga o relógio para o próximo. De minuto em minuto: o PC pode dormir ou alguém pode acertar a hora.
    fn armar_alarme(&mut self) {
        self.par.desligar(DESPERTAR);
        if let Some(a) = self.alarmes.first() {
            let s = unsafe { GetLocalTime() };
            let falta = (a.quando - despertar::agora()) * 60_000 - s.wSecond as i64 * 1000 - s.wMilliseconds as i64;
            self.par.alarme(DESPERTAR, falta.clamp(50, 60_000) as u32);
        }
    }
    fn despertar(&mut self) -> Result<()> {
        let agora = despertar::agora();
        if self.alarmes.first().is_none_or(|a| a.quando > agora) {
            self.armar_alarme();
            return Ok(());
        }
        let a = self.alarmes.remove(0);
        despertar::gravar(&self.alarmes);
        self.armar_alarme();
        let hora = match agora - a.quando {
            0..5 => format!("{:02}:{:02}", a.quando.rem_euclid(1440) / 60, a.quando.rem_euclid(60)),
            _ => format!("Era {}", alarme::por_extenso(a.quando, agora)),
        };
        let nome = if a.texto.is_empty() { "Alarme" } else { &a.texto };
        self.dados.alarme = format!("{hora}  {nome}");
        self.despertando = Some(a);
        self.fechar_painel();
        self.par.desligar(AVISO);
        (self.sit.mouse, self.sit.aviso) = (false, Some(Aviso::Alarme));
        despertar::tocar();
        self.par.alarme(CALAR, 120_000);
        self.atualizar(true)
    }
    fn parar_alarme(&mut self) -> Result<()> {
        despertar::parar();
        self.par.desligar(CALAR);
        (self.despertando, self.sit.aviso) = (None, None);
        self.atualizar(false)
    }

    /// Uma ordem para o PC.
    fn ordenar(&mut self, o: Ordem) -> Result<()> {
        let recado = match o {
            Ordem::Acabar(f, q) => energia::acabar(f, q),
            Ordem::Desistir if energia::desistir() => "O PC continua ligado".into(),
            Ordem::Desistir => "Nada estava marcado".into(),
            Ordem::Acordado(m) => energia::acordar(m),
            Ordem::PodeDormir => {
                energia::dormir();
                "O PC já pode dormir".into()
            }
            Ordem::Volume(v) => {
                som::por(v as f32 / 100.0);
                return Ok(()); // a ilha mostra o volume novo
            }
            Ordem::Mudo => {
                som::alternar_mudo();
                return Ok(());
            }
            Ordem::Brilho(v) => {
                rapido::por_brilho(v as f32 / 100.0);
                format!("Brilho em {v}%")
            }
            Ordem::Escuro(sim) => {
                if tema::escuro() != sim {
                    tema::alternar(&self.cfg);
                }
                return Ok(());
            }
        };
        self.par.alarme(ENERGIA, 50);
        self.dizer_com(Some(nucleo::pc::glifo(o)), recado)
    }
    fn conferir_energia(&mut self) -> Result<()> {
        match energia::passo() {
            energia::Passo::Espera(None) => Ok(()),
            energia::Passo::Espera(Some(ms)) => {
                self.par.alarme(ENERGIA, ms);
                Ok(())
            }
            energia::Passo::Contar(f, s) => {
                self.par.alarme(ENERGIA, 1000);
                self.dados.acaba = (f.nome(), s);
                if self.despertando.is_none() {
                    self.par.desligar(AVISO); // o de outro aviso tiraria este da tela
                    self.sit.aviso = Some(Aviso::Acabando);
                }
                self.atualizar(true)
            }
            energia::Passo::Agora(f) => {
                self.sit.aviso = None;
                energia::executar(f);
                self.atualizar(false)
            }
            energia::Passo::PodeDormir => {
                self.par.alarme(ENERGIA, 50);
                self.dizer_com(Some(nucleo::pc::glifo(Ordem::PodeDormir)), "O PC já pode dormir".into())
            }
        }
    }
    fn iniciar_timer(&mut self, minutos: u64) -> Result<()> {
        self.largar_foco();
        self.fim_timer = Some(Instant::now() + Duration::from_secs(minutos * 60));
        self.anotar_timer();
        self.par.alarme(CONTAGEM, 1000);
        self.contar()
    }
    /// Um tempo sem avisos na ilha. Com o foco já ligado, ou com zero minutos, termina o que está valendo.
    fn alternar_foco(&mut self, minutos: u64) -> Result<()> {
        if self.foco.is_some() {
            self.parar_timer();
            return self.contar_o_foco();
        }
        if minutos == 0 {
            return Ok(());
        }
        self.iniciar_timer(minutos)?;
        let parou = self.cfg.foco_para_musica && self.sit.midia && self.sit.tocando;
        if parou {
            midia::pedir(midia::Pedido::TocarPausar);
        }
        self.foco = Some(Foco {
            parou_a_musica: parou,
            ..Default::default()
        });
        self.anotar_timer();
        self.dizer(format!("Foco por {minutos} min. Os avisos esperam"))
    }
    /// A música volta, se fomos nós que a paramos e ninguém mexeu nela.
    fn largar_foco(&mut self) -> Option<Foco> {
        let f = self.foco.take()?;
        if f.parou_a_musica && self.sit.midia && !self.sit.tocando {
            midia::pedir(midia::Pedido::TocarPausar);
        }
        Some(f)
    }
    fn contar_o_foco(&mut self) -> Result<()> {
        let Some(f) = self.largar_foco() else { return Ok(()) };
        self.dados.recado = f.resumo();
        self.dados.do_jogo = false;
        self.sit.aviso = Some(Aviso::Foco);
        self.par.alarme(AVISO, 8000);
        self.atualizar(true)
    }
    fn silenciar(&mut self) -> Result<()> {
        let mudo = microfone::alternar();
        if let Some(p) = self.painel.as_mut().filter(|p| p.com_som()) {
            return p.refazer();
        }
        let recado = match mudo {
            Some(_) if self.atual.expandida() => return self.atualizar(true),
            Some(true) => "Microfone mudo",
            Some(false) => "Microfone aberto",
            None => "Nenhum programa está usando o microfone",
        };
        self.dizer(recado.into())
    }
    fn parar_timer(&mut self) {
        self.fim_timer = None;
        self.par.desligar(CONTAGEM);
        self.anotar_timer();
    }
    /// A hora em que o timer acaba fica no disco: ele continua se a ilha ou o PC reiniciar.
    fn anotar_timer(&self) {
        let arquivo = util::pasta().join("timer.json");
        let Some(fim) = self.fim_timer else {
            let _ = std::fs::remove_file(arquivo);
            return;
        };
        let acaba = SystemTime::now() + fim.saturating_duration_since(Instant::now());
        let segundos = acaba.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = std::fs::write(arquivo, format!(r#"{{"Fim":{segundos},"Foco":{}}}"#, self.foco.is_some()));
    }
    fn retomar_timer(&mut self) -> Result<()> {
        let lido = std::fs::read_to_string(util::pasta().join("timer.json")).unwrap_or_default();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&lido) else { return Ok(()) };
        let fim = UNIX_EPOCH + Duration::from_secs(v["Fim"].as_u64().unwrap_or(0).min(1 << 40));
        match fim.duration_since(SystemTime::now()) {
            Ok(falta) if falta < Duration::from_secs(48 * 3600) => {
                self.foco = (v["Foco"] == true).then(Foco::default);
                self.fim_timer = Some(Instant::now() + falta);
                self.par.alarme(CONTAGEM, 1000);
                self.contar()
            }
            Ok(_) => {
                self.anotar_timer();
                Ok(())
            }
            // Acabou com o PC desligado
            Err(_) => {
                self.anotar_timer();
                self.avisar(Aviso::TimerFim, 6000)
            }
        }
    }
    fn contar(&mut self) -> Result<()> {
        let Some(fim) = self.fim_timer else { return Ok(()) };
        let resta = fim.saturating_duration_since(Instant::now());
        if resta.is_zero() {
            self.parar_timer();
            unsafe {
                let _ = MessageBeep(MB_ICONEXCLAMATION);
            }
            self.sit.mouse = false;
            if self.foco.is_some() {
                return self.contar_o_foco();
            }
            self.atualizar(false)?;
            return self.avisar(Aviso::TimerFim, 5000);
        }
        self.dados.timer = texto::contagem(resta.as_millis() as u64);
        self.atualizar(true)
    }

    fn agir(&mut self, a: Acao) -> Result<()> {
        match a {
            Acao::Anterior => midia::pedir(midia::Pedido::Anterior),
            Acao::Proxima => midia::pedir(midia::Pedido::Proxima),
            Acao::TocarPausar => midia::pedir(midia::Pedido::TocarPausar),
            Acao::Capa => self.alternar_palco()?,
            Acao::Mixer => util::pedir(Comando::Mixer),
            Acao::Painel => util::pedir(Comando::Rapido),
            Acao::Responder => {
                let a = std::mem::take(&mut self.dados.aviso);
                responder::deixar(responder::Mensagem {
                    quem: a.quem,
                    nome: a.nome,
                    titulo: a.titulo,
                    texto: a.texto,
                    resposta: std::mem::take(&mut self.resposta),
                });
                self.sit.aviso = None;
                util::pedir(Comando::Responder);
                return self.atualizar(false);
            }
            Acao::AbrirNotificacao => {
                let quem = std::mem::take(&mut self.dados.aviso.quem);
                self.sit.aviso = None;
                let clique = self.clique.take();
                if let Some(Clique::Endereco(e)) = &clique {
                    util::executar(e, "", false);
                    return self.atualizar(false);
                }
                let janela = abertas::listar().iter().find(|j| nucleo::avisos::e_dele(&quem, &j.caminho)).map(|j| j.h);
                if let Some(h) = janela {
                    abertas::ativar(h);
                }
                match clique {
                    Some(c) => responder::clicar(quem, c, janela.is_none()),
                    None if janela.is_none() => util::executar(&format!("{}{quem}", apps::PASTA), "", false),
                    _ => {}
                }
                return self.atualizar(false);
            }
            Acao::AbrirGaveta => return self.abrir_gaveta(),
            Acao::App(i) => {
                if let Some(m) = self.dados.apps.get(i as usize).and_then(|a| recepcao::procurar(&a.endereco)) {
                    recepcao::abrir(m, mouse());
                }
            }
            Acao::LimparGaveta => {
                self.gaveta.limpar();
                return self.arrumar_gaveta();
            }
            Acao::TirarItem(i) => {
                let fixo = self.gaveta.fixo(i);
                self.gaveta.tirar(i);
                if fixo {
                    copiar::guardar_fixados(self.gaveta.fixados());
                }
                return self.arrumar_gaveta();
            }
            Acao::Qr(i) => match self.gaveta.item(i).and_then(|i| i.endereco()) {
                Some(e) => {
                    paineis::mostrar_qr(e);
                    return self.fechar_gaveta();
                }
                None => return self.agir(Acao::Item(i)),
            },
            Acao::Item(i) => {
                if let Some(item) = self.gaveta.item(i).cloned() {
                    self.fechar_gaveta()?;
                    copiar::colar(self.par.toque, &item);
                }
            }
            Acao::Progresso => {} // pula quando se solta, em Evento::Soltou
            Acao::AbrirCaptura | Acao::PastaDaCaptura | Acao::ExcluirCaptura | Acao::AnotarCaptura => {
                let Some(arquivo) = self.captura.clone() else { return Ok(()) };
                match a {
                    Acao::AbrirCaptura => util::executar(&arquivo, "", false),
                    Acao::AnotarCaptura => anotar::abrir(Some(&arquivo)),
                    Acao::PastaDaCaptura => util::executar("explorer.exe", &format!("/select,\"{arquivo}\""), false),
                    _ => capturas::excluir(arquivo),
                }
                return self.largar_captura();
            }
            Acao::PararAlarme => return self.parar_alarme(),
            Acao::AdiarAlarme => {
                if let Some(a) = self.despertando.take() {
                    despertar::marcar(Alarme {
                        quando: despertar::agora() + 5,
                        ..a
                    });
                }
                return self.parar_alarme();
            }
            Acao::MaisUmMinuto => {
                self.fim_timer = self.fim_timer.map(|f| f + Duration::from_secs(60));
                self.anotar_timer();
                return self.contar();
            }
            Acao::CancelarTimer if self.foco.is_some() => {
                self.sit.mouse = false; // o resumo aparece no lugar
                return self.alternar_foco(0);
            }
            Acao::Microfone => return self.silenciar(),
            Acao::EsperarTravado => {
                self.sit.aviso = None;
                return self.atualizar(false);
            }
            Acao::FecharTravado => {
                let pid = self.travou;
                std::thread::spawn(move || programas::encerrar(&[pid]));
                self.sit.aviso = None;
                return self.atualizar(false);
            }
            Acao::NaoAcabar => {
                self.sit.aviso = None;
                return self.ordenar(Ordem::Desistir);
            }
            Acao::CopiarCodigo => {
                self.segredo = std::mem::take(&mut self.dados.codigo.0);
                copiar::copiar(self.par.toque, &self.segredo);
                self.sit.aviso = None;
                return self.dizer("Código copiado".into());
            }
            Acao::CancelarTimer => {
                self.parar_timer();
                return self.atualizar(false);
            }
        }
        Ok(())
    }
    fn fechar_painel(&mut self) {
        self.largar_painel();
        if std::mem::take(&mut self.sit.painel) {
            self.par.desligar(PROGRESSO);
            // A ilha volta para o lugar dela enquanto o painel encolhe
            if let Err(e) = self.atualizar(false) {
                util::anotar(&format!("ilha depois do painel: {e}"));
            }
        }
    }
    fn largar_painel(&mut self) {
        if let Some(mut p) = self.painel.take() {
            self.painel_fechou = Some((p.qual, Instant::now()));
            if !self.cfg.modo_leve && p.despedir().is_ok() {
                self.sumindo(Box::new(p));
            }
        }
    }
    fn fechar_horario(&mut self) {
        if let Some(h) = self.horario.take() {
            self.horario_fechou = Some(Instant::now());
            if !self.cfg.modo_leve && h.despedir().is_ok() {
                self.sumindo(Box::new(h));
            }
        }
    }
    fn fechar_pasta(&mut self) {
        if let Some(p) = self.pasta.take() {
            self.pasta_fechou = Some(Instant::now());
            if !self.cfg.modo_leve && p.despedir().is_ok() {
                self.sumindo(Box::new(p));
            }
        }
    }
    /// `do_disco`: uma pasta de verdade, e não apps juntados no dock.
    fn abrir_pasta(&mut self, caminho: String, botao: [f32; 4], ao_lado: bool, do_disco: bool) -> Result<()> {
        // O clique que fechou a pasta também chega ao dock
        let agora_mesmo = self.pasta_fechou.take().is_some_and(|q| q.elapsed() < Duration::from_millis(350));
        if self.pasta.is_some() || agora_mesmo {
            self.fechar_pasta();
            return Ok(());
        }
        if let Some(f) = nucleo::dock::forma(&self.cfg.estilo_ativo, "") {
            let cores = nucleo::dock::cores_do_dock(&self.cfg, sistema(), f);
            let (gfx, animar) = (&self.gfx, !self.cfg.modo_leve);
            self.pasta = if do_disco {
                let m = mostruario::Mostruario::novo(gfx, caminho.as_ref(), botao, ao_lado, cores, animar)?;
                m.map(|m| Box::new(m) as _)
            } else {
                pasta::Pasta::nova(gfx, caminho, botao, ao_lado, cores, animar)?.map(|p| Box::new(p) as _)
            };
        }
        Ok(())
    }
    fn abrir_horario(&mut self, widget: [f32; 4], ao_lado: bool) -> Result<()> {
        // O clique que fechou o painel também chega ao relógio
        let agora_mesmo = self.horario_fechou.take().is_some_and(|q| q.elapsed() < Duration::from_millis(350));
        if self.horario.is_some() || agora_mesmo {
            self.fechar_horario();
            return Ok(());
        }
        let forma = nucleo::dock::forma(&self.cfg.estilo_ativo, "").or_else(|| nucleo::dock::forma("Mac", ""));
        if let Some(f) = forma {
            let cores = nucleo::dock::cores_do_dock(&self.cfg, sistema(), f);
            self.horario = Some(horario::Horario::novo(&self.gfx, widget, ao_lado, cores, !self.cfg.modo_leve)?);
        }
        Ok(())
    }
    fn sumindo(&mut self, oque: Box<dyn std::any::Any>) {
        self.saindo.push(oque);
        self.par.alarme(DESPEDIR, 150);
    }
    /// O cartão que está embaixo do arquivo que vem sendo arrastado.
    fn zona_em(&self, x: i32) -> Zona {
        zona((x as f32 - (self.tela.area.0 + self.tela.area.2) as f32 / 2.0) / self.tela.escala)
    }
    fn abrir_painel(&mut self, c: Comando) {
        let mesmo = self.painel.as_ref().is_some_and(|p| p.qual == c);
        self.largar_painel();
        let agora_mesmo = self.painel_fechou.is_some_and(|(q, h)| q == c && h.elapsed() < Duration::from_millis(350));
        if mesmo || agora_mesmo {
            self.painel_fechou = None;
            return self.fechar_painel();
        }
        // A ilha vira o painel; em outro monitor, ele só aparece
        let ilha = (janelas::tela_em(mouse()).0.area == self.tela.area && self.cfg.ativada).then(|| {
            let (r, raio) = self.cena.lugar(self.atual);
            (r.w, r.h, raio)
        });
        let musica = self.tocando();
        match paineis::Aberto::novo(c, &self.gfx, &self.cfg, &self.cores, sistema().transparencia, self.cfg.topo(self.telas), ilha, musica) {
            Ok(p) => {
                let na_ilha = p.na_ilha;
                let p = self.painel.insert(p);
                p.canto(self.dados.canto.clone());
                if !na_ilha {
                    self.fechar_o_lugar();
                    return;
                }
                (self.sit.painel, self.sit.mouse, self.esperando) = (true, false, false);
                self.par.desligar(ENTRADA);
                if let Err(e) = self.atualizar(false) {
                    util::anotar(&format!("ilha no painel: {e}"));
                }
                if c == Comando::Rapido && self.sit.midia {
                    midia::pedir(midia::Pedido::Tempo);
                    self.par.alarme(PROGRESSO, 1000);
                }
            }
            Err(e) => {
                self.fechar_o_lugar();
                util::anotar(&format!("painel {c:?}: {e}"));
                util::pedir_de_fora(c); // o antigo, do Ilha.exe
            }
        }
    }
    /// O painel de agora não é na ilha: se o de antes era, ela volta.
    fn fechar_o_lugar(&mut self) {
        if std::mem::take(&mut self.sit.painel) {
            self.par.desligar(PROGRESSO);
            let _ = self.atualizar(false);
        }
    }
    fn recortar(&mut self, oque: Oque) {
        self.fechar_painel();
        self.recorte = None;
        match Recorte::novo(&self.gfx, oque) {
            Ok(r) => self.recorte = Some(r),
            Err(e) => util::anotar(&format!("escolher na tela: {e}")),
        }
    }
    fn dizer(&mut self, recado: String) -> Result<()> {
        self.dizer_com(None, recado)
    }
    fn dizer_com(&mut self, icone: Option<char>, recado: String) -> Result<()> {
        self.dados.recado_icone = icone;
        self.dados.recado = recado;
        self.sit.aviso = Some(Aviso::Organizou);
        self.par.alarme(AVISO, 4000);
        self.atualizar(true)
    }
    /// Guarda e avisa o que saiu da tela.
    fn recortou(&mut self, oque: Oque, achado: String) -> Result<()> {
        if achado == recorte::SEM_IDIOMA {
            return self.dizer("Falta o leitor de texto do idioma".into());
        }
        if achado.trim().is_empty() {
            return self.dizer("Nenhum texto encontrado ali".into());
        }
        copiar::copiar(self.par.toque, &achado);
        let recado = match oque {
            Oque::Cor => format!("Cor copiada: {achado}"),
            Oque::Texto => match achado.split_whitespace().count() {
                1 => "Copiada 1 palavra".into(),
                n => format!("Copiadas {n} palavras"),
            },
        };
        if self.cfg.guardar_copiados {
            self.gaveta.guardar(gaveta::Item::Texto(achado));
        }
        self.dizer(recado)
    }

    // ---------------------------------------------------------------- Alt+Tab

    fn alt_tab(&mut self, passo: i32) -> Result<()> {
        if let Some(a) = self.alternador.as_mut().filter(|a| a.aberto()) {
            return a.andar(passo, &mut self.guardados);
        }
        let inicio = Instant::now();
        self.antes_do_alt_tab = util::reservado();
        let qual = estilo::iniciar(&self.cfg).unwrap_or(estilo::Iniciar::Ilha);
        let v = nucleo::iniciar::visual(qual, &self.cfg, sistema(), self.cores.destaque);
        let retro = qual == estilo::Iniciar::Retro;
        let modo = nucleo::alternador::modo(&self.cfg.alt_tab_visual);
        let pronto = self.alternador.take().filter(|a| a.serve(&self.gfx, &v, retro, modo));
        let abriu = pronto.map_or_else(|| Alternador::novo(&self.gfx, v, retro, modo), Ok).and_then(|mut a| {
            let abriu = a.abrir(passo, &mut self.guardados)?;
            self.alternador = Some(a);
            Ok(abriu)
        });
        self.demora_do_alt_tab = inicio.elapsed();
        if !matches!(abriu, Ok(true)) {
            tecla::fechou_alternador();
        }
        if let Err(e) = abriu {
            util::anotar(&format!("Alt+Tab: {e}"));
        }
        Ok(())
    }
    fn fim_do_alt_tab(&mut self, escolher: bool) {
        let Some(a) = self.alternador.as_mut().filter(|a| a.aberto()) else { return };
        a.fechar(escolher);
        let (qual, n) = (a.escolhida(), a.quantas());
        match qual.filter(|_| escolher) {
            Some(alternador::Escolha::Janela(h)) => abertas::trazer(h), // antes de tudo o que pode esperar
            Some(alternador::Escolha::App(a)) => apps::abrir(&a, self.par.toque),
            None => {}
        }
        self.par.alarme(ENXUGAR, 20_000);
        // As primeiras vezes vão para o registro
        if self.anotar_alt_tab < 12 {
            self.anotar_alt_tab += 1;
            let (antes, com, demora) = (self.antes_do_alt_tab, util::reservado(), self.demora_do_alt_tab.as_secs_f32() * 1000.0);
            util::anotar(&format!("Alt+Tab: {n} janelas, apareceu em {demora:.0} ms, de {antes:.0} para {com:.0} MB"));
        }
    }
    fn abrir_gaveta(&mut self) -> Result<()> {
        if self.sit.gaveta.is_some() {
            return self.fechar_gaveta();
        }
        self.gaveta.do_comeco();
        self.sit.gaveta = Some(0);
        self.soltou = false;
        self.par.alarme(FORA, 100);
        self.arrumar_gaveta()
    }
    /// Os itens mudaram ou rolaram.
    fn arrumar_gaveta(&mut self) -> Result<()> {
        if self.sit.gaveta.is_none() {
            return Ok(());
        }
        self.sit.gaveta = Some(self.gaveta.quantos());
        self.dados.gaveta_fixos = (0..self.gaveta.quantos()).filter(|i| self.gaveta.fixo(*i)).count() as u8;
        (self.dados.gaveta, self.dados.gaveta_sobra) = (self.gaveta.a_mostra().to_vec(), self.gaveta.sobra());
        self.atualizar(true)
    }
    fn fechar_gaveta(&mut self) -> Result<()> {
        self.par.desligar(FORA);
        (self.sit.gaveta, self.pegou) = (None, None);
        self.atualizar(false)
    }
    /// Um clique fora fecha a gaveta. Só confere enquanto ela está aberta.
    fn clicou_fora(&mut self) -> bool {
        let apertado = [VK_LBUTTON, VK_RBUTTON].iter().any(|t| unsafe { GetAsyncKeyState(t.0 as i32) } < 0);
        if !apertado {
            self.soltou = true;
            return false;
        }
        let (x, y) = self.par.mouse();
        self.soltou && !self.cena.lugar(self.atual).0.contains(x as f32, y as f32)
    }
    fn largar_captura(&mut self) -> Result<()> {
        self.par.desligar(CAPTURA);
        (self.sit.captura, self.captura, self.dados.captura, self.pegou) = (false, None, None, None);
        self.dados.baixado = None;
        self.atualizar(false)
    }
    /// O último texto copiado, se é o código de um visual.
    fn visual_copiado(&self) -> Option<String> {
        copiar::texto_de_agora(self.par.toque).filter(|t| nucleo::visual::ler(t).is_some())
    }
    /// O botão direito num item copiado.
    fn menu_do_item(&mut self, i: u8) -> Result<()> {
        const JEITO: usize = 10;
        let Some(item) = self.gaveta.item(i).cloned() else { return Ok(()) };
        let mut itens = vec![Item::Chave(1, "Fixar em cima", self.gaveta.fixo(i))];
        if let gaveta::Item::Texto(_) = &item {
            let jeitos = JEITOS.iter().enumerate().map(|(n, j)| Item::Opcao(JEITO + n, j.0, true));
            itens.push(Item::Grupo("Colar de outro jeito", jeitos.collect()));
        }
        itens.extend([Item::Linha, Item::Opcao(2, "Tirar da lista", true)]);
        let qual = menu(self.par.toque, mouse(), &itens, self.cores.claro);
        self.soltou = false; // o clique no menu não é um clique fora da gaveta
        match (qual, item) {
            (1, _) => {
                if !self.gaveta.alternar_fixo(i) {
                    return Ok(());
                }
                copiar::guardar_fixados(self.gaveta.fixados());
                self.arrumar_gaveta()
            }
            (2, _) => self.agir(Acao::TirarItem(i)),
            (n, gaveta::Item::Texto(t)) if (JEITO..JEITO + JEITOS.len()).contains(&n) => {
                self.fechar_gaveta()?;
                copiar::colar(self.par.toque, &gaveta::Item::Texto(JEITOS[n - JEITO].1(&t)));
                Ok(())
            }
            _ => Ok(()),
        }
    }
    fn menu(&mut self) -> Result<()> {
        if self.sit.gaveta.is_some() {
            let (x, y) = self.par.mouse();
            if let Some(Acao::Item(i) | Acao::Qr(i) | Acao::TirarItem(i)) = self.botao_em(x, y) {
                return self.menu_do_item(i);
            }
        }
        let tempos = [
            (1, "1 minuto"),
            (5, "5 minutos"),
            (10, "10 minutos"),
            (15, "15 minutos"),
            (30, "30 minutos"),
            (60, "1 hora"),
        ];
        let mut foco: Vec<Item> = DURACOES.iter().map(|(m, nome)| Item::Opcao(M_FOCO + *m as usize, nome, true)).collect();
        foco.extend([Item::Linha, Item::Chave(M_FOCO_MUSICA, "Parar a música", self.cfg.foco_para_musica)]);
        let mut timer: Vec<Item> = tempos.iter().map(|(m, nome)| Item::Opcao(M_TIMER + m, nome, true)).collect();
        timer.extend([Item::Linha, Item::Grupo("Foco, sem avisos", foco)]);
        if self.fim_timer.is_some() {
            timer.push(Item::Opcao(M_CANCELAR, if self.foco.is_some() { "Encerrar o foco" } else { "Cancelar timer" }, true));
        }
        timer.extend([Item::Linha, Item::Opcao(M_ENERGIA, "Desligar depois ou não dormir...", true)]);
        let modo = nucleo::alternador::modo(&self.cfg.alt_tab_visual);
        let visuais = MODOS.iter().enumerate().map(|(i, m)| Item::Texto(M_VISUAL + i, m.1.into(), m.2 == modo));
        let letras = LETRAS
            .iter()
            .enumerate()
            .map(|(i, l)| Item::Texto(M_LETRA + i, l.1.into(), l.0 == self.cfg.letra_da_musica));
        let mut musica = vec![Item::Opcao(0, "Letra na ilha", false)];
        musica.extend(letras);
        musica.extend([
            Item::Linha,
            Item::Opcao(M_PALCO, "Abrir a tela da música", self.sit.midia),
            Item::Linha,
            Item::Chave(M_TOMAR, "Cor da música em tudo", self.cfg.musica_toma_conta),
            Item::Chave(M_PALAVRA, "Letra palavra por palavra", self.cfg.letra_por_palavra),
            Item::Chave(M_DISCO, "Capa da música girando", self.cfg.disco_girando),
        ]);
        let mut janelas = vec![
            Item::Chave(M_ELENCO, "Palco: uma janela por vez", self.cfg.palco),
            Item::Chave(M_ALTTAB, "Alt+Tab da ilha", self.cfg.alt_tab_proprio),
        ];
        janelas.push(Item::Opcao(0, "Visual dele", false));
        janelas.extend(visuais);
        janelas.extend([
            Item::Linha,
            arrumacoes::itens(),
            Item::Opcao(M_ORGANIZAR, "Organizar área de trabalho", true),
            Item::Opcao(M_DESARRUMAR, "Desfazer a organização", organizar::da_para_desfazer()),
            Item::Linha,
            Item::Opcao(M_TELA, "Hertz e monitores...", true),
        ]);
        let mut ajustes = vec![
            Item::Chave(M_NOTIFICACOES, "Notificações na ilha", self.cfg.mostrar_notificacoes),
            Item::Chave(M_CODIGOS, "Códigos de login na ilha", self.cfg.mostrar_codigos),
            Item::Chave(M_USO, "Contar o tempo de uso", self.cfg.tempo_de_uso),
            Item::Chave(M_LIGAR, "Abrir ao ligar o Windows", ligar::ligado()),
        ];
        ajustes.extend(monitores::itens(true));
        let apps = self.cfg.ilha_apps.clone();
        if !apps.is_empty() {
            let nome = |e: &String| programas::nome_do_arquivo(de_endereco(e).map_or("", |e| e.0));
            let linhas = apps.iter().enumerate().map(|(i, e)| Item::Texto(M_APPS + i, nome(e), true));
            ajustes.push(Item::Grupo("Programas na ilha", linhas.collect()));
        }
        let mut codigo = vec![
            Item::Opcao(M_CODIGO, "Copiar o código do meu visual", true),
            Item::Opcao(M_USAR_CODIGO, "Usar o código copiado", self.visual_copiado().is_some()),
        ];
        if visual::anterior().is_some() {
            codigo.push(Item::Opcao(M_VOLTAR_VISUAL, "Voltar ao visual de antes", true));
        }
        ajustes.push(Item::Grupo("Compartilhar o visual", codigo));
        ajustes.extend([Item::Linha, Item::Opcao(M_FECHAR, "Fechar a ilha", true)]);
        // O que se faz com um clique em cima; o resto, por assunto. O painel abre clicando na ilha
        let itens = [
            Item::Botao(M_GAVETA, "Copiados", '\u{E77F}', false),
            Item::Botao(M_ALARMES, "Alarmes", '\u{E7ED}', !self.alarmes.is_empty()),
            Item::Botao(M_TEXTO, "Copiar texto", '\u{E8C8}', false),
            Item::Botao(M_COR, "Pegar cor", '\u{EF3C}', false),
            Item::Botao(M_MIXER, "Mixer", '\u{E767}', false),
            Item::Botao(M_JOGOS, "Jogos", '\u{E7FC}', false),
            Item::Botao(M_OTIMIZAR, "Otimizar", '\u{EC4A}', false),
            Item::Botao(M_ESCURO, "Modo escuro", '\u{E708}', tema::escuro()),
            Item::Linha,
            Item::Grupo("Timer e foco", timer),
            Item::Grupo("Música", musica),
            Item::Grupo("Janelas e área de trabalho", janelas),
            Item::Grupo("Ajustes da ilha", ajustes),
            Item::Linha,
            Item::Opcao(M_TAREFAS, "Gerenciador de Tarefas", true),
            Item::Opcao(M_CENTRAL, "Central de Personalização...", true),
        ];
        let qual = menu(self.par.toque, mouse(), &itens, self.cores.claro);
        match qual {
            M_CANCELAR if self.foco.is_some() => self.alternar_foco(0)?,
            n if DURACOES.iter().any(|d| M_FOCO + d.0 as usize == n) => {
                if self.foco.is_some() {
                    self.alternar_foco(0)?;
                }
                self.alternar_foco((n - M_FOCO) as u64)?;
            }
            M_FOCO_MUSICA | M_CODIGOS | M_USO | M_TOMAR | M_PALAVRA => {
                let (chave, sim) = match qual {
                    M_FOCO_MUSICA => ("FocoParaMusica", self.cfg.foco_para_musica),
                    M_TOMAR => ("MusicaTomaConta", self.cfg.musica_toma_conta),
                    M_PALAVRA => ("LetraPorPalavra", self.cfg.letra_por_palavra),
                    M_CODIGOS => ("MostrarCodigos", self.cfg.mostrar_codigos),
                    _ => ("TempoDeUso", self.cfg.tempo_de_uso),
                };
                util::mudar_json(|v| v[chave] = (!sim).into());
            }
            M_CANCELAR => {
                self.parar_timer();
                self.atualizar(false)?;
            }
            M_GAVETA => self.abrir_gaveta()?,
            M_PALCO => self.alternar_palco()?,
            M_ELENCO => self.alternar_elenco(),
            M_ESCURO => tema::alternar(&self.cfg),
            M_ALARMES => util::pedir(Comando::Alarmes),
            M_DISCO => {
                let sim = !self.cfg.disco_girando;
                util::mudar_json(|v| v["DiscoGirando"] = sim.into());
            }
            M_TEXTO => self.recortar(Oque::Texto),
            M_COR => self.recortar(Oque::Cor),
            M_NOTIFICACOES => {
                let sim = !self.cfg.mostrar_notificacoes;
                util::mudar_json(|v| v["MostrarNotificacoes"] = sim.into());
            }
            M_LIGAR => {
                let sim = !ligar::ligado();
                let recado = match (ligar::mudar(sim), sim) {
                    (true, true) => "Vai abrir junto com o Windows",
                    (true, false) => "Não abre mais sozinha",
                    _ => "O Windows não deixou mudar isso",
                };
                self.dizer(recado.into())?;
            }
            M_ALTTAB => {
                let sim = !self.cfg.alt_tab_proprio;
                util::mudar_json(|v| v["AltTabProprio"] = sim.into());
            }
            M_CODIGO => {
                copiar::copiar(self.par.toque, &visual::meu());
                self.dizer_com(Some('\u{E790}'), "Código copiado: é só mandar".into())?;
            }
            M_USAR_CODIGO => {
                if let Some(c) = self.visual_copiado() {
                    visual::usar(&c);
                }
            }
            M_VOLTAR_VISUAL => visual::voltar(),
            M_ENERGIA => util::pedir(Comando::Energia),
            M_TELA => util::pedir(Comando::Telas),
            M_MIXER => util::pedir(Comando::Mixer),
            M_OTIMIZAR => util::pedir(Comando::Otimizar),
            M_JOGOS => util::pedir(Comando::Jogos),
            M_TAREFAS => util::executar("taskmgr.exe", "", false),
            M_ORGANIZAR => organizar::organizar(),
            M_DESARRUMAR => organizar::desfazer(),
            M_CENTRAL => util::pedir(Comando::CentralIlha),
            M_FECHAR => util::sair(10),
            n if (M_VISUAL..M_VISUAL + MODOS.len()).contains(&n) => util::mudar_json(|v| v["AltTabVisual"] = MODOS[n - M_VISUAL].0.into()),
            n if (M_LETRA..M_LETRA + LETRAS.len()).contains(&n) => util::mudar_json(|v| v["LetraDaMusica"] = LETRAS[n - M_LETRA].0.into()),
            n if arrumacoes::escolher(n) => {}
            n if n >= M_APPS => {
                if let Some(e) = apps.get(n - M_APPS) {
                    minimizados::por_na_ilha(e, false);
                }
            }
            n if monitores::escolher(n) => {}
            n if n > M_TIMER => self.iniciar_timer((n - M_TIMER) as u64)?,
            _ => {}
        }
        Ok(())
    }

    fn botao_em(&self, x: i32, y: i32) -> Option<Acao> {
        let (x, y) = self.cena.ponto(self.atual, x, y);
        botoes(self.atual).into_iter().find(|b| b.0.contains(x, y)).map(|b| b.1)
    }
    /// A luz do clique, só nos botões: em cima de um cartão inteiro seria demais.
    fn brilhar(&mut self, a: Acao, x: i32, y: i32) -> Result<()> {
        let v = self.atual;
        if self.cfg.modo_leve || matches!(a, Acao::Painel | Acao::Capa | Acao::Progresso | Acao::AbrirNotificacao | Acao::AbrirCaptura) {
            return Ok(());
        }
        match botoes(v).into_iter().find(|b| b.1 == a) {
            Some((r, _)) => {
                let raio = if r.w > 200.0 { 10.0 } else { r.h / 2.0 };
                self.cena.brilhar(v, r, raio, self.cena.ponto(v, x, y), self.cores.texto.alpha(0.35))
            }
            None => Ok(()),
        }
    }
    fn destacar(&mut self, s: desenho::Sobre) -> Result<()> {
        if self.sobre == s {
            return Ok(());
        }
        self.sobre = s;
        self.atualizar(true)
    }

    fn tratar(&mut self, e: Evento) -> Result<()> {
        // Só o que aparece no celular, e só com ele olhando
        let conta = pareado::olhando()
            && matches!(
                e,
                Evento::Musica(_)
                    | Evento::Tempo(_)
                    | Evento::Letra(..)
                    | Evento::Volume(..)
                    | Evento::VolumeAtual(_)
                    | Evento::Copiou
                    | Evento::Anotacoes
                    | Evento::Config
                    | Evento::Pc(_)
                    | Evento::IrPara(_)
                    | Evento::Rapido(rapido::Novidade::Ar(_))
                    | Evento::Alarme(ENERGIA)
                    | Evento::DoCelular(_)
            );
        let r = self.tratar_um(e);
        if conta {
            self.contar_ao_celular();
        }
        r
    }
    fn contar_ao_celular(&self) {
        let tocando = self.sit.midia.then_some(&self.dados);
        let letra: Vec<_> = self.letra.2.iter().map(|l| serde_json::json!([l.ms, l.texto])).collect();
        let v = serde_json::json!({
            "titulo": tocando.map(|d| &d.titulo), "artista": tocando.map(|d| &d.artista), "tocando": tocando.is_some_and(|d| d.tocando),
            "capa": self.capa.as_ref().filter(|_| self.sit.midia).map_or(0, |c| std::sync::Arc::as_ptr(c) as usize),
            "volume": self.volume.map(|v| (v.0 * 100.0).round() / 100.0), "mudo": self.volume.is_some_and(|v| v.1),
            "modo": modos::qual(&self.cfg.modo_atual), "acaba": energia::marcado().map(|m| m.1),
            "acordado": energia::acordado().map_or(serde_json::json!(false), |q| q.unwrap_or_default().into()),
            "ar": pareado::do_ar(),
        });
        let tempo = self.tempo.filter(|_| self.sit.midia);
        pareado::contar(
            v,
            tempo,
            serde_json::Value::from(letra).to_string(),
            self.cfg.guardar_copiados.then(|| self.gaveta.textos()),
        );
    }
    fn do_celular(&mut self, r: pareado::Recado) -> Result<()> {
        use nucleo::pareado::Faz;
        use pareado::Recado;
        match r {
            Recado::Olhando => {
                self.par.alarme(CELULAR, 10_000);
                midia::seguir(true);
                midia::pedir(midia::Pedido::Tempo);
                som::informar();
                Ok(())
            }
            Recado::Mostrar => Ok(()),
            Recado::Pareou(nome) => self.dizer_com(Some('\u{E8EA}'), format!("{nome} pareado")),
            Recado::Link(l) if self.cheia => {
                // Abrir o navegador tiraria a pessoa do jogo: fica copiado para depois
                copiar::copiar(self.par.toque, &l);
                self.dizer_com(Some('\u{E71B}'), "Link do celular copiado".into())
            }
            Recado::Link(l) => {
                util::executar(&l, "", false);
                self.dizer_com(Some('\u{E71B}'), "Link do celular".into())
            }
            Recado::Texto(t) | Recado::Fazer(Faz::Copiar(t)) => {
                copiar::copiar(self.par.toque, &t);
                self.dizer_com(Some('\u{E8C8}'), "Texto do celular copiado".into())
            }
            Recado::Fazer(f) => {
                match f {
                    Faz::TocarPausar => midia::pedir(midia::Pedido::TocarPausar),
                    Faz::Proxima => midia::pedir(midia::Pedido::Proxima),
                    Faz::Anterior => midia::pedir(midia::Pedido::Anterior),
                    Faz::IrPara(ms) => {
                        if let Some(t) = self.tempo.filter(|t| t.total > 0) {
                            return self.pular(ms as f32 / t.total as f32);
                        }
                    }
                    Faz::Volume(v) => som::por(v),
                    Faz::Mudo => som::alternar_mudo(),
                    Faz::Bloquear => barra::bloquear(),
                    Faz::Ordem(o) => return self.ordenar(o),
                    Faz::Modo(i) => modos::trocar(i),
                    Faz::Ar(p) => pareado::mudar_ar(p),
                    Faz::VerAr(sim) => pareado::ver_ar(sim),
                    Faz::Copiar(_) => {}
                }
                Ok(())
            }
        }
    }
    fn tratar_um(&mut self, e: Evento) -> Result<()> {
        match e {
            Evento::MouseMexeu(x, y) => {
                self.par.desligar(SAIDA);
                if self.arrastando.is_some() {
                    self.arrastando = self.parte_da_musica(x);
                    return self.andou();
                }
                let longe = (6.0 * self.tela.escala) as i32;
                if self.pegou.as_ref().is_some_and(|p| (x - p.0).abs().max((y - p.1).abs()) > longe) {
                    self.cena.apertar(false)?;
                    if let Some((_, _, arquivo)) = self.pegou.take() {
                        // Só volta quando a pessoa solta o mouse; se soltou em algum lugar, a ilha já pode ir
                        if capturas::arrastar(self.par.toque, &arquivo) {
                            self.fechar_gaveta()?;
                            return self.largar_captura();
                        }
                        self.par.alarme(SAIDA, 350); // o mouse pode ter ficado longe; se está em cima, o próximo movimento desliga
                        return Ok(());
                    }
                }
                if self.sit.midia && !self.sit.mouse && !self.esperando {
                    midia::pedir(midia::Pedido::Tempo); // a resposta chega antes de a ilha abrir
                }
                if !self.sit.mouse && !self.esperando {
                    self.esperando = true;
                    self.par.alarme(ENTRADA, 180); // para não abrir quando o mouse só passa pelo topo
                }
                let apertado = self.sobre.is_some_and(|s| s.1);
                self.destacar(self.botao_em(x, y).map(|a| (a, apertado)))?;
            }
            Evento::MouseSaiu if self.arrastando.is_some() => {} // continua na mão; o fim vem quando soltar
            Evento::MouseSaiu => {
                self.pegou = None;
                self.par.desligar(ENTRADA);
                self.esperando = false;
                self.cena.apertar(false)?;
                self.destacar(None)?;
                if self.sit.mouse {
                    self.par.alarme(SAIDA, 350);
                }
            }
            Evento::Apertou(x, y) => {
                let arquivo = match self.botao_em(x, y) {
                    Some(Acao::AbrirCaptura) => self.captura.clone(),
                    Some(Acao::Item(i) | Acao::Qr(i)) => match self.gaveta.item(i) {
                        Some(gaveta::Item::Arquivo(a)) => Some(a.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                self.pegou = arquivo.map(|a| (x, y, a));
                if self.botao_em(x, y) == Some(Acao::Progresso) {
                    self.arrastando = self.parte_da_musica(x);
                    unsafe { SetCapture(self.par.toque) }; // segue mesmo com o mouse fora da ilha
                }
                if !self.atual.expandida() {
                    self.cena.apertar(true)?;
                }
                self.destacar(self.botao_em(x, y).map(|a| (a, true)))?;
            }
            Evento::Soltou(x, y) => {
                self.pegou = None;
                if self.arrastando.take().is_some() {
                    let _ = unsafe { ReleaseCapture() };
                    let parte = self.parte_da_musica(x);
                    self.par.alarme(SAIDA, 350); // se o mouse ainda está em cima, o próximo movimento desliga
                    self.destacar(None)?;
                    return parte.map_or(Ok(()), |p| self.pular(p));
                }
                self.cena.apertar(false)?;
                let era = self.sobre.filter(|s| s.1).map(|s| s.0);
                let agora = self.botao_em(x, y);
                self.destacar(agora.map(|a| (a, false)))?;
                if let Some(a) = agora.filter(|a| era == Some(*a)) {
                    self.brilhar(a, x, y)?;
                    self.agir(a)?;
                }
            }
            Evento::Menu => self.menu()?,
            Evento::Alarme(id) => self.alarme(id)?,
            Evento::Musica(m) => {
                self.sit.midia = m.is_some();
                let mut trocou_a_capa = false;
                if matches!(self.atual, Vista::Midia { .. })
                    || self.sit.painel
                    || self.palco.is_some()
                    || pareado::olhando()
                    || (m.is_some() && self.cfg.letra_da_musica == "Sempre")
                {
                    midia::pedir(midia::Pedido::Tempo); // outra música, ou pausou
                } else if m.is_none() {
                    (self.sit.tempo, self.tempo) = (false, None);
                }
                self.sit.tocando = m.as_ref().is_some_and(|m| m.tocando);
                if let Some(m) = m {
                    let mesma = match (&m.capa, &self.capa) {
                        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    };
                    trocou_a_capa = !mesma;
                    if !mesma {
                        self.dados.capa = m.capa.as_ref().map(|c| Bitmap::new(c.w, c.h, c.pixels.clone()));
                        let (ambiente, cor) = m.capa.as_ref().map(|c| midia::ambiente(c)).unzip();
                        (self.dados.ambiente, self.dados.cor_da_capa) = (ambiente, cor.flatten());
                        self.cena.cor_da_musica(self.dados.cor_da_capa)?;
                        self.capa = m.capa.clone();
                    }
                    if (&m.titulo, &m.artista) != (&self.dados.titulo, &self.dados.artista) {
                        // Outra música: a letra e o tempo eram da anterior
                        (self.sit.letra, self.dados.letra, self.dados.canto) = (false, Default::default(), None);
                        self.letra = Default::default();
                        self.tempo = None;
                    }
                    (self.dados.titulo, self.dados.artista, self.dados.tocando) = (m.titulo, m.artista, m.tocando);
                }
                self.tomar_conta()?;
                self.musica_no_dock()?;
                if !self.sit.midia {
                    self.fechar_palco()?;
                }
                if let Some(p) = &mut self.palco {
                    let outra = p.musica(&self.dados.titulo, &self.dados.artista, self.dados.tocando)?;
                    if outra || trocou_a_capa {
                        p.imagem(self.dados.capa.as_ref(), self.dados.ambiente.as_ref(), outra)?;
                    }
                    if outra {
                        p.letra(&[])?;
                    }
                }
                if let Some(i) = &mut self.inicio {
                    i.musica(iniciar::Tocando::de(&self.dados, self.sit.midia), &mut self.guardados)?;
                }
                self.atualizar(true)?;
            }
            Evento::Volume(nivel, mudo) => {
                (self.dados.volume, self.dados.mudo) = (nivel, mudo);
                self.anotar_volume(Some((nivel, mudo)))?;
                if let Some(p) = self.painel.as_mut().filter(|p| p.com_som()) {
                    return p.refazer(); // o mixer já mostra
                }
                if self.cfg.mostrar_volume {
                    if self.atual.expandida() {
                        self.dados.volume_a_mostra = true;
                        self.par.alarme(VOLUME_SOME, 1400);
                    }
                    self.avisar(Aviso::Volume, 1600)?;
                }
            }
            Evento::Tempo(t) => {
                let ja_tinha = self.sit.tempo && self.tempo.is_some() && t.is_some();
                self.sit.tempo = t.is_some();
                self.tempo = t;
                if let Some(p) = &mut self.palco {
                    p.tempo(t)?;
                }
                self.procurar_letra();
                self.atualizar(!ja_tinha && (self.atual.expandida() || self.sit.painel))?;
                if ja_tinha {
                    self.andou()?;
                }
                self.cantar()?;
            }
            Evento::Letra(titulo, artista, linhas, ajuste) => {
                if (&titulo, &artista) == (&self.letra.0, &self.letra.1) {
                    self.ajuste_da_letra = ajuste;
                    self.sit.letra = !linhas.is_empty();
                    self.letra.2 = linhas;
                    if let Some(p) = &mut self.palco {
                        p.letra(&self.letra.2)?;
                        self.dados.canto = None;
                    }
                    self.atualizar(self.sit.painel)?;
                    self.cantar()?;
                }
            }
            Evento::AjustarLetra(quanto) => {
                if self.sit.letra {
                    letra::mudar(self.letra.0.clone(), self.letra.1.clone(), self.total_da_letra, quanto);
                }
            }
            Evento::IrPara(parte) => self.pular(parte)?,
            Evento::NovoAlarme(t) => {
                let agora = despertar::agora();
                let recado = match alarme::entender(&t, agora) {
                    Some(a) => {
                        let quando = alarme::por_extenso(a.quando, agora);
                        despertar::marcar(a);
                        format!("Alarme marcado: {quando}")
                    }
                    None => "Essa hora de hoje já passou".into(),
                };
                self.dizer(recado)?;
            }
            Evento::Alarmes => {
                self.alarmes = despertar::ler();
                self.armar_alarme();
            }
            Evento::ModoEscuro => tema::alternar(&self.cfg),
            Evento::Bandeja(direito) => {
                let Some(b) = &self.bandeja else { return Ok(()) };
                if !direito {
                    util::pedir(Comando::Jogos);
                    return Ok(());
                }
                let mut itens = vec![
                    Item::Chave(M_ESCURO, "Modo escuro", tema::escuro()),
                    Item::Opcao(M_JOGOS, "Jogos e desempenho", true),
                    Item::Opcao(M_TAREFAS, "Gerenciador de Tarefas", true),
                    Item::Opcao(M_CENTRAL, "Central de Personalização", true),
                ];
                itens.extend(monitores::itens(true));
                match menu(b.janela, mouse(), &itens, self.cores.claro) {
                    M_ESCURO => tema::alternar(&self.cfg),
                    M_JOGOS => util::pedir(Comando::Jogos),
                    M_TAREFAS => util::executar("taskmgr.exe", "", false),
                    M_CENTRAL => util::pedir(Comando::Central),
                    n => drop(monitores::escolher(n)),
                }
            }
            Evento::BandejaSumiu => {
                if let Some(b) = &self.bandeja {
                    b.mostrar();
                }
            }
            Evento::Previa(e) => {
                if let Some(d) = &mut self.dock {
                    d.na_previa(e)?;
                }
            }
            Evento::Painel(c) => self.abrir_painel(c),
            Evento::NoPainel(e) => {
                if let Some(p) = &mut self.painel {
                    if let paineis::Depois::Fechar = p.tratar(e)? {
                        self.fechar_painel();
                    }
                }
            }
            Evento::Icone(caminho, imagem) => {
                let imagem = imagem.map(|c| Bitmap::new(c.w, c.h, c.pixels));
                if let Some(d) = &mut self.dock {
                    d.chegou_icone(&caminho, &imagem)?;
                }
                if let Some(t) = &mut self.tarefas {
                    t.chegou_icone(&caminho, &imagem)?;
                }
                if let Some(p) = &mut self.minimizados {
                    p.chegou_icone(&caminho, &imagem)?;
                }
                if let Some(p) = &mut self.pasta {
                    p.chegou_icone(&caminho, &imagem)?;
                }
                if imagem.is_some() && caminho.strip_prefix(apps::PASTA) == Some(self.dados.aviso.quem.as_str()) {
                    self.dados.aviso.imagem = imagem.clone();
                    if self.sit.aviso.is_some_and(Aviso::de_programa) {
                        self.atualizar(true)?;
                    }
                }
                if self.guardados.chegou(&caminho, &imagem) {
                    if let Some(i) = &self.inicio {
                        i.sujar();
                    }
                    if let Some(a) = &self.alternador {
                        a.sujar();
                    }
                    if let Some(p) = &self.elenco {
                        p.sujar();
                    }
                }
                if let Some(p) = &mut self.painel {
                    p.icone(&caminho, &imagem)?;
                }
            }
            Evento::Copiou => {
                if self.cfg.guardar_copiados {
                    // De trás para a frente: o primeiro da lista fica em cima
                    let novos = copiar::ler(self.par.toque);
                    let segredo = std::mem::take(&mut self.segredo);
                    let vale = |i: &gaveta::Item| segredo.is_empty() || !matches!(i, gaveta::Item::Texto(t) if t.trim() == segredo);
                    novos.into_iter().rev().filter(vale).for_each(|i| self.gaveta.guardar(i));
                    self.arrumar_gaveta()?;
                }
            }
            Evento::Atalho(janelas::TECLA_LANCADOR) | Evento::Iniciar => self.alternar_inicio()?,
            Evento::Atalho(janelas::TECLA_TEXTO) => self.recortar(Oque::Texto),
            Evento::Atalho(janelas::TECLA_COR) => self.recortar(Oque::Cor),
            Evento::Atalho(janelas::TECLA_ANOTAR) => {
                self.fechar_painel();
                // O painel ainda está sumindo, e não é para sair na foto
                let espera = if self.saindo.is_empty() { 0 } else { 180 };
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(espera));
                    anotar::abrir(None);
                });
            }
            Evento::Visual(recado) => self.dizer_com(Some('\u{E790}'), recado.into())?,
            Evento::Atalho(janelas::TECLA_MICROFONE) => self.silenciar()?,
            Evento::Foco(minutos) => self.alternar_foco(minutos)?,
            Evento::Pc(o) => self.ordenar(o)?,
            Evento::PorCima => self.par.levantar(),
            Evento::Ausente(sim) => {
                if std::mem::replace(&mut self.ausente, sim) != sim {
                    self.conferir_janela();
                    self.atualizar(false)?;
                }
            }
            Evento::Atalho(id) => match janelas::TECLAS_DO_MOSAICO.iter().find(|t| t.0 == id) {
                Some(t) => {
                    if let Some(m) = &mut self.mosaico {
                        m.tecla(t.2, &self.tela_barra);
                    }
                }
                None => self.abrir_gaveta()?,
            },
            Evento::Notificacao {
                quem,
                titulo,
                texto,
                resposta,
                clique,
            } => self.notificar(quem, titulo, texto, resposta, clique)?,
            Evento::Timer(minutos) => self.iniciar_timer(minutos)?,
            Evento::AltTab(passo) => self.alt_tab(passo)?,
            Evento::AltTabSeta(t) => {
                let Some(a) = self.alternador.as_mut().filter(|a| a.aberto()) else { return Ok(()) };
                if t != VK_DELETE.0 {
                    a.seta(t, &mut self.guardados)?;
                } else if !a.fechar_escolhida(&mut self.guardados)? {
                    a.fechar(false);
                    tecla::fechou_alternador();
                }
            }
            Evento::AltTabFim(escolher) => {
                if !escolher {
                    tecla::fechou_alternador(); // ao soltar o Alt, tecla.rs já sabe; e outro Alt+Tab pode ter começado
                }
                self.fim_do_alt_tab(escolher);
            }
            Evento::Recortar(oque) => self.recortar(oque),
            Evento::Recortou(oque, achado) => self.recortou(oque, achado)?,
            Evento::AbrirPasta(caminho, botao, ao_lado) => self.abrir_pasta(caminho, botao, ao_lado, false)?,
            Evento::AbrirArquivos(caminho, botao, ao_lado) => self.abrir_pasta(caminho, botao, ao_lado, true)?,
            Evento::Papel(cor, claro) => {
                self.papel = Some((cor, claro));
                if let Some(t) = &mut self.tarefas {
                    t.papel(cor)?;
                }
                self.arrumar_barra()?;
            }
            Evento::Rapido(n) => {
                if let (Some(t), rapido::Novidade::Ceu(c, _)) = (&mut self.tarefas, &n) {
                    t.clima(c.clone())?;
                }
                if let Some(p) = &mut self.painel {
                    p.novidade(n)?;
                }
            }
            Evento::Quadro(qual, e) => match qual {
                Qual::Alternador => {
                    let Some(a) = &mut self.alternador else { return Ok(()) };
                    match a.tratar(e, &mut self.guardados)? {
                        alternador::Depois::Nada => {}
                        d => {
                            tecla::fechou_alternador();
                            self.fim_do_alt_tab(d == alternador::Depois::Escolher);
                        }
                    }
                }
                Qual::Recorte => {
                    if let Some(r) = &mut self.recorte {
                        if r.tratar(e)? {
                            self.recorte = None;
                        }
                    }
                }
                Qual::Tarefas => {
                    if let Some(t) = &mut self.tarefas {
                        t.tratar(e)?;
                    }
                }
                Qual::Lateral => {
                    if let Some(l) = &mut self.lateral {
                        l.tratar(e)?;
                    }
                }
                Qual::Tinta => {}
                Qual::Elenco => {
                    let Some(p) = &mut self.elenco else { return Ok(()) };
                    match p.tratar(e, &mut self.guardados)? {
                        elenco::Pediu::Nada => {}
                        elenco::Pediu::Sair => self.alternar_elenco(),
                        elenco::Pediu::Menu(h) => {
                            let mut itens = vec![];
                            if h.is_some() {
                                itens.extend([Item::Opcao(1, "Minimizar", true), Item::Opcao(2, "Fechar", true), Item::Linha]);
                            }
                            itens.push(Item::Opcao(3, "Sair do Palco", true));
                            match (menu(self.par.toque, mouse(), &itens, self.cores.claro), h) {
                                (1, Some(h)) => abertas::minimizar(h),
                                (2, Some(h)) => abertas::fechar(h),
                                (3, _) => self.alternar_elenco(),
                                _ => {}
                            }
                        }
                    }
                }
                Qual::Palco => {
                    let Some(p) = &mut self.palco else { return Ok(()) };
                    match p.tratar(e)? {
                        palco::Pediu::Nada => {}
                        palco::Pediu::Fechar => self.fechar_palco()?,
                        palco::Pediu::IrPara(ms) => {
                            if let Some(t) = self.tempo.filter(|t| t.total > 0) {
                                self.pular(ms as f32 / t.total as f32)?;
                            }
                        }
                    }
                }
                Qual::Relogio => {
                    if let Some(r) = &mut self.relogio {
                        r.tratar(e)?;
                    }
                }
                Qual::Minimizados => {
                    if let Some(p) = &mut self.minimizados {
                        if p.tratar(e)? {
                            self.minimizados = None;
                            self.minimizados_fechou = Some(Instant::now());
                        }
                    }
                }
                Qual::Horario => {
                    if let Some(h) = &mut self.horario {
                        if h.tratar(e)? {
                            self.fechar_horario();
                        }
                    }
                }
                Qual::Pasta => {
                    if let Some(p) = &mut self.pasta {
                        if p.tratar(e)? {
                            self.fechar_pasta();
                        }
                    }
                }
                Qual::Medidor => {
                    if let Some(m) = &mut self.medidor_do_jogo {
                        m.tratar(e)?;
                    }
                }
                Qual::Efeitos => {
                    if let Some(a) = &mut self.animador {
                        a.tratar(e)?;
                    }
                }
                Qual::Iniciar => {
                    if let Some(i) = &mut self.inicio {
                        if i.tratar(e, &mut self.guardados)? {
                            self.fechar_inicio();
                        }
                    }
                }
            },
            Evento::Apps(l) => {
                self.guardados.apps = l;
                if let Some(i) = &mut self.inicio {
                    i.chegaram(&mut self.guardados)?;
                }
                if let Some(a) = self.alternador.as_mut().filter(|a| a.aberto()) {
                    a.chegaram_apps(&mut self.guardados)?;
                }
            }
            Evento::Jogos(l) => {
                self.guardados.jogos = l;
                if let Some(i) = &mut self.inicio {
                    i.chegaram(&mut self.guardados)?;
                }
            }
            Evento::Arquivos(busca, l) => {
                self.guardados.arquivos = (busca, l);
                if let Some(i) = &mut self.inicio {
                    i.chegaram(&mut self.guardados)?;
                }
            }
            Evento::Organizou(recado) => {
                // Mesmo com a ilha aberta: foi a pessoa que pediu, e está esperando a resposta
                self.dizer(recado)?;
            }
            Evento::Avisos => {
                if let Some(d) = &mut self.dock {
                    d.mudaram_avisos()?;
                }
            }
            Evento::Frente(h) => {
                if self.ausente && janelas::alguem_mexendo() {
                    self.ausente = false; // o aviso de que a tela acendeu se perdeu
                }
                self.conferir_elenco(); // na hora: a janela nova já está na frente da lateral
                avisos::olhou(h);
                self.revisoes = 0;
                self.par.alarme(REVER, 1500);
                molduras::trocou(h);
                if let Some(t) = &mut self.tarefas {
                    t.trocou(h)?;
                }
                self.janela_apareceu(h); // algumas só aparecem de fato quando vêm para a frente
            }
            Evento::Shell(s, h) => {
                if let Some(t) = &mut self.tarefas {
                    t.shell(s, h)?;
                }
                match s {
                    Shell::Abriu => self.janela_apareceu(h),
                    Shell::Fechou => {
                        if let Some(a) = &mut self.animador {
                            a.fechou(h);
                        }
                    }
                    _ => return Ok(()),
                }
                self.organizar_logo();
            }
            Evento::Minimizados => {
                if let Some(p) = &self.minimizados {
                    p.mudou();
                }
                // Alguns mudam várias vezes por segundo: o alarme já ligado não recomeça
                if !std::mem::replace(&mut self.apps_mudaram, true) {
                    self.par.alarme(APPS, 200);
                }
            }
            Evento::Calados(l) => {
                if let Some(p) = &mut self.minimizados {
                    p.chegaram(l)?;
                }
            }
            Evento::AbrirHorario(lugar, ao_lado) => self.abrir_horario(lugar, ao_lado)?,
            Evento::AbrirMinimizados(lugar) => {
                // O clique que fechou o painel também chega ao botão
                let agora_mesmo = self.minimizados_fechou.take().is_some_and(|q| q.elapsed() < Duration::from_millis(350));
                if self.minimizados.take().is_some() || agora_mesmo {
                    return Ok(());
                }
                let s = sistema();
                let forma = nucleo::dock::forma(&self.cfg.estilo_ativo, "").or_else(|| nucleo::dock::forma("Mac", ""));
                if let Some(f) = forma {
                    let cores = nucleo::dock::cores_do_dock(&self.cfg, s, f);
                    self.minimizados = Some(minimizados::Painel::novo(&self.gfx, lugar, cores, self.dock.is_some())?);
                }
            }
            Evento::Perfis => {
                self.jogos = Jogos::ler(&std::fs::read_to_string(util::pasta().join("jogos.json")).unwrap_or_default());
                self.conferir_janela();
            }
            Evento::Arrumaram => self.organizar_logo(),
            Evento::Minimizou(h) => {
                let para = self.lugar_do_icone(h);
                self.animar(|a| a.sair(h, para));
                self.organizar_logo();
            }
            Evento::Voltou(h) => {
                let botao = self.botao_na_barra(h);
                self.animar(|a| a.entrar(h, botao));
                self.organizar_logo();
            }
            Evento::Roda(q) => {
                if self.sit.gaveta.is_some() {
                    self.gaveta.rolar(-q.signum());
                    self.arrumar_gaveta()?;
                } else {
                    som::mudar(q as f32 / 120.0 * 0.04);
                }
            }
            Evento::Arrastando(sim) => {
                self.sit.soltando = sim;
                self.atualizar(false)?;
            }
            Evento::ArrastandoEm(x) => {
                let zona = self.zona_em(x);
                if std::mem::replace(&mut self.dados.zona, zona) != zona && self.sit.soltando {
                    self.atualizar(true)?;
                }
            }
            Evento::Soltaram(arquivos, x) if self.zona_em(x) != Zona::Guardar => match self.zona_em(x) {
                Zona::Converter => converter::receber(arquivos),
                Zona::Celular => celular::mandar(arquivos),
                Zona::Papel => {
                    if !papel::receber(arquivos) {
                        self.dizer("Solte uma imagem para virar papel de parede".into())?;
                    }
                }
                _ => quem::receber(arquivos),
            },
            Evento::Palco => self.alternar_palco()?,
            Evento::DoCelular(r) => self.do_celular(r)?,
            Evento::AlternarPalco => self.alternar_elenco(),
            Evento::FundoDoPalco(c) => {
                if let Some(p) = &mut self.elenco {
                    p.chegou_papel(c, &mut self.guardados)?;
                    self.par.alarme(ENXUGAR, 3000);
                }
                self.conferir_elenco(); // um jogo pode ter começado enquanto isso
            }
            Evento::CorDoVidro(cor, soltou) => {
                if self.cfg.cor_do_vidro != cor {
                    self.cfg.cor_do_vidro = cor.clone();
                    self.vestir()?;
                }
                if soltou {
                    util::mudar_json(|v| v["CorDoVidro"] = cor.into());
                }
            }
            Evento::Trava(num) => {
                let qual = if num { VK_NUMLOCK } else { VK_CAPITAL };
                self.dados.trava = (num, unsafe { GetKeyState(qual.0 as i32) } & 1 == 1);
                self.avisar(Aviso::Tecla, 1300)?;
            }
            Evento::Travou(pid) => {
                let ocupada = self.cheia || self.foco.is_some() || self.painel.is_some() || !self.cfg.avisar_travados;
                if !ocupada && socorro::da_para_fechar(pid) {
                    self.dados.travou = programas::nome(pid);
                    self.travou = pid;
                    self.avisar(Aviso::Travou, 15_000)?;
                }
            }
            // Com o painel dele aberto, o resultado já está à vista
            Evento::Converteu(arquivos) if !self.painel.as_ref().is_some_and(|p| p.qual == Comando::Converter) => {
                let Some(ultimo) = arquivos.last().cloned() else { return Ok(()) };
                self.dados.baixado = match arquivos.len() {
                    1 => ultimo.rsplit('\\').next().map(String::from),
                    n => Some(format!("{n} arquivos")),
                };
                (self.dados.convertido, self.dados.captura, self.sit.anotar) = (true, None, false);
                self.captura = Some(ultimo);
                self.sit.captura = true;
                self.par.alarme(CAPTURA, 8000);
                self.atualizar(true)?;
            }
            Evento::Converteu(_) => {}
            Evento::Soltaram(arquivos, _) => {
                let itens = arquivos.into_iter().rev().map(gaveta::Item::Arquivo);
                itens.for_each(|i| self.gaveta.guardar(i));
                if self.sit.gaveta.is_none() {
                    self.abrir_gaveta()?; // mostra que guardou; some quando o mouse sair
                }
                self.arrumar_gaveta()?;
                self.par.alarme(SAIDA, 2500);
            }
            Evento::Captura(arquivo, imagem) if self.cfg.mostrar_capturas => {
                self.gaveta.guardar(gaveta::Item::Arquivo(arquivo.clone()));
                self.captura = Some(arquivo);
                self.dados.captura = Some(Bitmap::new(imagem.w, imagem.h, imagem.pixels));
                self.dados.baixado = None;
                (self.sit.captura, self.sit.anotar) = (true, true);
                self.par.alarme(CAPTURA, 7000);
                self.atualizar(true)?;
            }
            Evento::Captura(..) => {}
            Evento::Baixou(arquivo, imagem) if self.cfg.mostrar_downloads && self.foco.is_none() && !vigias::tela_compartilhada() => {
                self.dados.baixado = arquivo.rsplit('\\').next().map(String::from);
                self.dados.convertido = false;
                self.captura = Some(arquivo);
                self.sit.anotar = imagem.is_some();
                self.dados.captura = imagem.map(|i| Bitmap::new(i.w, i.h, i.pixels));
                self.sit.captura = true;
                self.par.alarme(CAPTURA, 8000);
                self.atualizar(true)?;
            }
            Evento::Baixou(..) => {}
            Evento::VolumeAtual(v) => self.anotar_volume(v)?,
            Evento::Dock(e) => {
                let balao = self.painel.is_some() && !self.sit.painel;
                let aberto = balao || self.pasta.is_some() || self.horario.is_some() || self.minimizados.is_some();
                if let Some(d) = &mut self.dock {
                    d.segurar = aberto;
                    d.tratar(e)?;
                }
            }
            Evento::BarraDeTarefas => {
                if let Some(d) = &self.dock {
                    d.esconder_barra_de_tarefas();
                }
                if let Some(t) = &self.tarefas {
                    t.esconder_a_do_windows();
                }
            }
            Evento::Anotacoes => {
                if let Some(l) = &mut self.lateral {
                    l.reler()?;
                }
                if let Some(d) = &mut self.dock {
                    d.reler()?;
                }
            }
            Evento::Energia => {
                let leve = ler_config().is_some_and(|c| c.modo_leve);
                if leve != self.cfg.modo_leve {
                    evento::enviar(Evento::Config);
                }
                if let Some(d) = &mut self.dock {
                    d.reler()?;
                }
                if let Some(b) = &mut self.barra {
                    b.atualizar()?;
                }
                let Some((pct, tomada)) = vigias::bateria() else { return Ok(()) };
                if std::mem::replace(&mut self.na_tomada, tomada) != tomada && self.cfg.mostrar_bateria {
                    self.dados.bateria = Some((pct, tomada));
                    self.avisar(Aviso::Bateria, 2500)?;
                }
            }
            Evento::Privacidade(mic, camera) => {
                (self.sit.mic, self.sit.camera) = (mic.is_some(), camera);
                self.dados.mic = (mic.clone().unwrap_or_default(), 0.0, false);
                microfone::em_uso(mic);
                self.atualizar(true)?;
            }
            Evento::Config => {
                let nova = ler_config().unwrap_or_else(|| self.cfg.clone());
                if nova != self.cfg && nova.mesma_cara(&self.cfg) {
                    // Só ligou ou desligou algo: nada da ilha muda de lugar, e o painel aberto continua aberto
                    socorro::AVISAR.store(nova.avisar_travados, std::sync::atomic::Ordering::Relaxed);
                    self.cfg = nova;
                    self.vestir_menus();
                    self.ligar_avisos();
                    self.arrumar_dock()?; // o widget do modo leve
                    self.musica_no_dock()?; // a capa pode ter parado de girar
                    self.arrumar_resto();
                    self.contar_uso();
                    if cores(&self.cfg, sistema()) != self.cores {
                        self.vestir()?;
                    }
                    self.tomar_conta()?;
                    self.cantar()?;
                    self.conferir_janela();
                    self.par.levantar();
                    self.atualizar(true)?;
                } else if nova != self.cfg {
                    // A nossa barra se refaz no outro monitor; a do Windows precisa ser levada
                    if nova.monitor_barra >= 0 && nova.monitor_barra != self.cfg.monitor_barra && nova.sem_barra_propria() {
                        monitores::levar_a_do_windows(&nova);
                    }
                    self.recarregar()?;
                } else {
                    self.arrumar_dock()?;
                    self.arrumar_tarefas()?;
                    self.par.levantar(); // o dock ou uma barra pode ter sido refeito por cima
                }
            }
            Evento::Tema => {
                if cores(&self.cfg, sistema()) != self.cores {
                    self.recarregar()?;
                } else {
                    self.arrumar_barra()?;
                    self.arrumar_dock()?;
                    self.arrumar_tarefas()?;
                }
            }
            Evento::Tela => {
                if escolher_telas(&self.cfg) != (self.tela, self.tela_barra, self.telas) || self.gfx.recover() {
                    self.recarregar()?;
                }
            }
            Evento::Rede(r) => {
                self.rede = r;
                if let Some(b) = &mut self.barra {
                    b.rede(&self.rede)?;
                }
                if let Some(d) = &mut self.dock {
                    d.internet(&self.rede)?;
                }
                if let Some(t) = &mut self.tarefas {
                    t.rede(&self.rede)?;
                }
            }
            Evento::Barra(e) => {
                if let Some(b) = &mut self.barra {
                    match (b.tratar(e)?, b.menu_fechou()) {
                        (Some(Peca::Menu), false) => b.menu_do_sistema()?,
                        (Some(Peca::Jogos), _) => util::pedir(Comando::Jogos),
                        (Some(Peca::Rede), _) => util::executar(self.rede.onde_mexer(), "", false),
                        (Some(Peca::Mixer), _) => util::pedir(Comando::Mixer),
                        (Some(Peca::Relogio), _) => janelas::win_mais(b'N'),
                        (Some(Peca::Cpu | Peca::Ram), _) => util::executar("taskmgr.exe", "", false),
                        (Some(Peca::Area(i)), _) => b.ir_para(i)?,
                        _ => {}
                    }
                }
            }
            Evento::Janela => {
                if !std::mem::replace(&mut self.janela_marcada, true) {
                    self.par.alarme(JANELA, 80); // junta a enxurrada de avisos de quem arrasta uma janela
                }
            }
        }
        Ok(())
    }

    fn alarme(&mut self, id: usize) -> Result<()> {
        // Estes repetem até alguém desligar; os outros valem uma vez
        if !matches!(id, RELOGIO | CONTAGEM | ESPIAR | DESEMPENHO | PROGRESSO | MODO | FORA | APPS_VIVOS | CAPTAR | USO) {
            self.par.desligar(id);
        }
        match id {
            ENTRADA => {
                self.esperando = false;
                self.sit.mouse = true;
                // Um aviso de programa fica: a pessoa pode estar indo clicar nele
                let sai = self.sit.aviso.is_some_and(|a| !a.de_programa());
                if self.cfg.expandir_ao_passar_mouse && sai {
                    self.sit.aviso = None;
                    self.par.desligar(AVISO);
                }
                self.atualizar(false)
            }
            SAIDA => {
                self.sit.mouse = false;
                if self.sit.gaveta.is_some() {
                    return self.fechar_gaveta();
                }
                self.atualizar(false)
            }
            // Com o mouse em cima, espera
            AVISO if self.sit.aviso.is_some_and(Aviso::de_programa) && self.sit.mouse => {
                self.par.alarme(AVISO, 1200);
                Ok(())
            }
            AVISO => {
                self.sit.aviso = self.despertando.as_ref().map(|_| Aviso::Alarme);
                self.atualizar(false)
            }
            APPS | APPS_VIVOS => {
                if id == APPS {
                    self.par.desligar(APPS);
                    self.apps_mudaram = false;
                }
                if let Some(d) = &mut self.dock {
                    d.mudou_app()?;
                }
                let quais = |s: &Self| s.dados.apps.iter().map(|a| a.endereco.clone()).collect::<Vec<_>>();
                let antes = quais(self);
                if self.ler_apps() {
                    self.atualizar(true)?;
                    // Um aparelho ligou ou desligou: a ilha muda de tamanho e o conteúdo volta crescendo
                    if quais(self) != antes && !self.cfg.modo_leve && matches!(self.atual, Vista::Compacta { .. }) {
                        self.cena.renovar()?;
                    }
                }
                Ok(())
            }
            RELOGIO => {
                let antes = self.dados.hora.clone();
                self.ler_relogio();
                if antes != self.dados.hora {
                    self.atualizar(true)
                } else {
                    Ok(())
                }
            }
            CONTAGEM => self.contar(),
            CAPTAR => {
                let nivel = microfone::pico();
                // Cai devagar, para não piscar
                let novo = nivel.max(self.dados.mic.1 * 0.82);
                if (novo - self.dados.mic.1).abs() < 0.004 {
                    return Ok(());
                }
                self.dados.mic.1 = novo;
                self.cena.captar(&self.dados, &self.cores, self.sobre)
            }
            USO => {
                uso::contar();
                Ok(())
            }
            LETRA => self.cantar(),
            ENERGIA => self.conferir_energia(),
            CELULAR => {
                if pareado::foram_embora() {
                    self.par.desligar(CELULAR);
                    self.atualizar(false)?; // a música deixa de ser seguida, se mais ninguém olha
                    self.par.alarme(ENXUGAR, 3000);
                }
                Ok(())
            }
            RESUMO if self.cheia || self.ausente => Ok(()), // voltou para o jogo: fica para depois
            RESUMO => {
                self.dados.recado = std::mem::take(&mut self.no_jogo).resumo();
                self.dados.do_jogo = true;
                self.avisar(Aviso::Foco, 8000)
            }
            DESPERTAR => self.despertar(),
            CALAR => {
                despertar::parar(); // o aviso continua na tela até a pessoa voltar
                Ok(())
            }
            VOLUME_SOME => {
                self.dados.volume_a_mostra = false;
                self.atualizar(self.atual.expandida())
            }
            PROGRESSO if self.sit.tempo && self.sit.tocando => self.andou(),
            PROGRESSO => self.atualizar(false),
            MODO => {
                self.conferir_modo();
                Ok(())
            }
            FORA if self.clicou_fora() => self.fechar_gaveta(),
            MEMORIA => {
                self.gfx.trim();
                util::anotar_gasto();
                self.par.alarme(MEMORIA, 30 * 60_000);
                Ok(())
            }
            DESPEDIR => {
                self.saindo.clear();
                self.gfx.trim();
                self.par.alarme(ENXUGAR, 3000);
                Ok(())
            }
            ENXUGAR => {
                self.enxugou = Instant::now();
                self.alternador.take_if(|a| a.esquecido());
                self.gfx.trim();
                let anotar = self.anotar_alt_tab > 0 && self.anotar_alt_tab < 12;
                // Ninguém espera por isto
                std::thread::spawn(move || {
                    let antes = util::reservado();
                    util::enxugar();
                    if anotar {
                        util::anotar(&format!("enxugou: de {antes:.0} para {:.0} MB", util::reservado()));
                    }
                    util::anotar_piso();
                });
                let logo = self.alternador.is_some(); // ainda pode ser usado de novo
                self.par.alarme(ENXUGAR, if logo { 20_000 } else { 10 * 60_000 });
                Ok(())
            }
            AQUECER if self.cheia => {
                ar::retomar();
                self.par.alarme(AQUECER, 60_000); // no meio de um jogo, não
                Ok(())
            }
            AQUECER => {
                self.par.desligar(AQUECER);
                ligar::arrumar();
                ar::retomar();
                pareado::retomar();
                util::aquecer();
                recentes::aquecer();
                self.par.alarme(ENXUGAR, 10_000);
                Ok(())
            }
            ATUALIZAR if self.cheia => {
                self.par.alarme(ATUALIZAR, 5 * 60_000);
                Ok(())
            }
            ATUALIZAR => {
                self.par.alarme(ATUALIZAR, 60 * 60_000);
                if !self.cfg.atualizar_sozinho {
                    return Ok(());
                }
                let nova = atualizar::esperando().filter(|v| *v != self.avisei_versao);
                atualizar::procurar_sozinha();
                match nova {
                    Some(v) => {
                        self.avisei_versao = v;
                        self.dizer(format!("Versão {v} pronta: Central, Windows, Atualizações"))
                    }
                    None => Ok(()),
                }
            }
            // Com o mouse em cima, espera
            CAPTURA if self.sit.mouse => {
                self.par.alarme(CAPTURA, 1500);
                Ok(())
            }
            CAPTURA => self.largar_captura(),
            ORGANIZAR => {
                // Uma janela que está sendo levada entra no arranjo quando for solta
                if let Some(m) = self.mosaico.as_mut().filter(|_| !levar::levando() && self.elenco.is_none()) {
                    m.organizar(&self.tela_barra);
                }
                Ok(())
            }
            REVER => {
                self.revisoes += 1;
                if self.revisoes < 4 {
                    self.par.alarme(REVER, 5000);
                }
                self.par.alarme(JANELA, 1);
                Ok(())
            }
            JANELA => {
                self.janela_marcada = false;
                self.ouvinte.seguir();
                self.conferir_janela();
                self.atualizar(false)
            }
            ESPIAR => {
                self.sit.espiando = self.sit.mouse || self.esperando || self.mouse_no_topo();
                self.atualizar(false)
            }
            DESEMPENHO => {
                if let Some((m, placas)) = &mut self.medidor {
                    self.dados.uso = m.medir();
                    self.dados.uso.graus = placas.graus();
                }
                self.atualizar(true)
            }
            SUMIR if self.atual == Vista::Escondida => {
                self.cena.concluir()?;
                self.gfx.trim();
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn rodar() -> Result<()> {
    let _fila = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    unsafe {
        let _ = OleInitialize(None); // para arrastar
    }
    let mut app = App::novo()?;
    som::iniciar();
    midia::iniciar();
    socorro::vigiar();
    vigias::configuracao();
    vigias::privacidade();
    vigias::energia();
    capturas::vigiar();
    baixados::vigiar();
    app.retomar_timer()?;
    let cedo = if unsafe { GetShellWindow() }.is_invalid() {
        ", antes da área de trabalho"
    } else {
        ""
    };
    util::anotar(&format!(
        "aberta (tela {:?}, escala {}, vidro {}){cedo}",
        app.tela.area, app.tela.escala, app.cores.vidro
    ));

    app.armar_alarme();
    app.par.alarme(MEMORIA, 30_000);
    app.par.alarme(AQUECER, 12_000);
    app.par.alarme(ATUALIZAR, 3 * 60_000);
    let argumentos: Vec<String> = std::env::args().collect();
    if let Some(v) = argumentos.iter().position(|a| a == atualizar::ATUALIZADA).and_then(|i| argumentos.get(i + 1)) {
        app.dizer(format!("Atualizada para a versão {v}"))?;
    }

    // No login somos nós que abrimos primeiro; o Ilha.exe só vem se alguma peça ligada for dele
    if !std::env::args().any(|a| a == "--pai") && util::principal_faz_falta() {
        util::chamar_principal();
    }
    if app.cfg.estilo_ativo == "Console" {
        evento::enviar(Evento::Iniciar); // como num videogame: liga e já mostra os jogos
    }
    let mut falhas = 0;
    let mut subidas = util::Subidas::default();
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        evento::atento();
        while let Some(e) = evento::proximo() {
            let nome = e.nome();
            if let Err(e) = app.tratar(e) {
                // Placa de vídeo reiniciou, por exemplo: refaz tudo. Se nem assim der, sai e o Ilha.exe reabre.
                falhas += 1;
                util::anotar(&format!("falha {falhas}: {e}"));
                if falhas > 5 {
                    return Err(e);
                }
                app.recarregar()?;
            }
            if subidas.conferir(nome) {
                // Assim que tudo se acalmar, o que sobrou volta para o Windows. Cada subida recomeça a conta
                let falta = 12_000u32.saturating_sub(app.enxugou.elapsed().as_millis().min(12_000) as u32);
                app.par.alarme(ENXUGAR, falta.max(2500));
            }
        }
    }
    Ok(())
}

/// Vamos fechar por erro: devolve o que é do Windows e, se ninguém nos acompanha, pede para abrir de novo.
/// Quem acompanha é o Ilha.exe; ele sai da memória quando não tem outra coisa para fazer.
fn emergencia() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| {
        reserva::devolver_tudo();
        // Caindo logo depois de o Ilha.exe nos abrir, reabrir só repetiria o problema.
        // Abertos direto pelo login, é ele quem conta as quedas e, se preciso, assume.
        let abriu_so = !std::env::args().any(|a| a == "--pai");
        if util::processo_principal() == 0 && (abriu_so || ABRIU.get().is_some_and(|q| q.elapsed() > Duration::from_secs(60))) {
            util::chamar_principal();
            util::esperar_aberturas();
        }
    });
}
static ABRIU: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

unsafe extern "system" fn travou(_: *const EXCEPTION_POINTERS) -> i32 {
    emergencia();
    0 // o Windows encerra como de costume
}

/// Existe enquanto uma ilha está aberta.
const TRAVA: PCWSTR = w!(r"Local\IlhaNativa.Instancia");

fn main() {
    let argumentos: Vec<String> = std::env::args().collect();
    if ajudante::ser(&argumentos)
        || converter::ser(&argumentos)
        || vigia::ser(&argumentos)
        || recentes::ser(&argumentos)
        || atualizar::ser(&argumentos)
        || espiar::ser(&argumentos)
        || fotos::ser(&argumentos)
        || papel::ser(&argumentos)
        || anotar::ser(&argumentos)
        || galeria::ser(&argumentos)
    {
        return;
    }
    // Instalada para todos, mas esta pessoa não quer
    let ao_ligar = argumentos.iter().any(|a| a == ligar::AO_LIGAR);
    if ao_ligar && !ligar::pode_abrir() {
        return;
    }
    if ao_ligar {
        // Todos os programas abrem ao mesmo tempo nesta hora: a ilha passa na frente até se aprontar
        socorro::passar_na_frente(true);
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(12));
            socorro::passar_na_frente(false);
        });
    }
    let _ = ABRIU.set(Instant::now());
    unsafe {
        SetUnhandledExceptionFilter(Some(travou));
        // Um complemento estragado de outro programa (a DLL do OneDrive, por exemplo) não abre um aviso em nome da ilha
        SetErrorMode(SEM_FAILCRITICALERRORS);
    };
    std::panic::set_hook(Box::new(|p| {
        util::anotar(&format!("parou: {p}"));
        if std::thread::current().name() == Some("main") {
            emergencia(); // só aqui o programa vai fechar mesmo
        }
    }));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Uma ilha por usuário
        // (a trava vale até o programa fechar)
        if CreateMutexW(None, true, TRAVA).is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    let depois_de = |nome: &str| argumentos.iter().position(|a| a == nome).and_then(|i| argumentos.get(i + 1)?.parse::<i64>().ok());
    if let Some(pid) = depois_de("--pai") {
        util::apresentar(depois_de("--janela").unwrap_or(0) as isize, pid as u32);
        vigias::programa_principal(pid as u32);
    }
    if let Err(e) = rodar() {
        util::anotar(&format!("fechou com erro: {e}"));
        emergencia();
        util::sair(1);
    }
}
