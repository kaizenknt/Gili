//! O dock: apps fixados e abertos, com os widgets dos lados. Fica no lugar da barra de tarefas.
//! Quem mexe as peças é o compositor; aqui só se diz onde cada uma termina.
use crate::abertas::{self, Janela};
use crate::evento::{enviar, Evento, NaPrevia, NoDock, NoSolto};
use crate::janelas::{melhor_nao_aparecer, menu, mouse, tela_cheia_em, tela_em, Item, Tela};
use crate::ladrilho;
use crate::leitor::{self, Leitor};
use crate::levar::Puxada;
use crate::mixer::{Pedido, SomDoApp};
use crate::previa::{Mostra, Previa};
use crate::recentes::Extras;
use crate::reserva::{self, Borda, SemBarraDeTarefas};
use crate::solto::Solto;
use crate::util::{self, Comando};
use crate::vivo::DiscoBotao;
use crate::{avisos, icones, levar, midia, programas, recepcao, soltar, som};
use nucleo::avisos::{Andamento, Selo};
use nucleo::dock::*;
use nucleo::gratis::Jogo;
use nucleo::minimizados::de_endereco;
use nucleo::rede::Rede;
use nucleo::widgets::{quadro, Botao, Figura, Quadro};
use smooth_compose::glass::{fade, go, scale, ui_color, zoom};
use smooth_compose::parts::glide;
use smooth_compose::play::hop;
use smooth_compose::{Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_motion::Spring;
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{ContainerVisual, SpriteVisual, Visual};
use windows_numerics::{Vector2, Vector3};

// Alarmes
const RELOGIO: usize = 1;
const JANELAS: usize = 2;
const RECOLHER: usize = 3;
const CONFERIR: usize = 4;
const PREVIA_ABRIR: usize = 5;
const PREVIA_FECHAR: usize = 6;
const SAIRAM: usize = 7;
const JUNTAR: usize = 8;
/// Quanto segurar um app em cima de outro para os dois virarem uma pasta.
const PARADO: u32 = 320;
/// Quanto crescem as que ficam dos lados da que está embaixo do mouse.
const VIZINHA: f32 = 1.12;

/// Da borda da tela até onde a janela vai: cabem os ícones crescidos e o nome deles.
const FOLGA: f32 = 150.0;
const FOLGA_EM_PE: f32 = 380.0;
const RAPIDO: Duration = Duration::from_millis(170);
const MOLA: Spring = Spring::new(19.0, 0.86);

/// O que uma peça mostra agora. Igual ao que já está pintado, não pinta de novo.
#[derive(Clone, PartialEq)]
enum Conteudo {
    Separador,
    Iniciar,
    Bandeja,
    App {
        com_icone: bool,
        glifo: char,
        janelas: usize,
        chamando: bool,
        selo: Selo,
        andamento: Option<Andamento>,
    },
    /// Os primeiros apps dela, se cada ícone já chegou, e se há um app em cima para entrar.
    Pasta {
        itens: Vec<(String, bool, char)>,
        recebendo: bool,
        /// Quantas janelas os apps dela têm abertas, se uma chama, e se há avisos por ler.
        janelas: usize,
        chamando: bool,
        selo: Selo,
    },
    Widget {
        quadro: Box<Quadro>,
        medida: (f32, f32),
        sobre: Option<Botao>,
        com_icone: bool,
        /// A aparência dele, e qual da pilha está à mostra.
        visual: String,
        pilha: (usize, usize),
    },
}

struct Elemento {
    /// Fica no lugar da peça e anda com ela.
    caixa: ContainerVisual,
    /// Pula ao abrir.
    pulo: ContainerVisual,
    desenho: Layer,
    /// O mesmo desenho em tamanho maior, para continuar nítido embaixo do mouse.
    grande: Option<Layer>,
    pontos: Option<Layer>,
    risco: Option<SpriteVisual>,
    /// A capa da música, por cima do desenho.
    disco: Option<DiscoBotao>,
    pintado: Option<Conteudo>,
}
type Som = (String, SomDoApp, Option<(f32, bool)>);
/// Botão do mouse apertado numa peça.
struct Aperto {
    chave: String,
    x: i32,
    y: i32,
}
struct Arrasto {
    chave: String,
    peca: Peca,
    /// Onde a peça estava quando começou.
    origem: (f32, f32),
    inicio: (i32, i32),
    /// A ordem nova, se soltar agora.
    novo: Dados,
    /// Um widget, fora do dock: o que está na mão, e onde o mouse o segura.
    solto: Option<Solto<Conteudo>>,
    pega: (i32, i32),
    /// Se largar agora, fica solto na tela.
    fora: bool,
    /// O fixado ou o widget em que vai entrar, se largar agora.
    junto: Option<Peca>,
}

pub struct Dock {
    vista: HWND,
    toque: HWND,
    gfx: Rc<Gfx>,
    geracao: u64,
    tela: Tela,
    forma: Forma,
    cores: CoresDoDock,
    transparente: bool,
    _alvo: DesktopWindowTarget,
    raiz: ContainerVisual,
    vidro: Glass,
    fundo: ContainerVisual,
    etiqueta: Layer,
    sem_barra: SemBarraDeTarefas,
    /// Tamanho da janela em pixels e onde ela está na tela.
    tamanho: (i32, i32),
    canto: (i32, i32),
    /// Pixels por unidade do dock.
    k: f32,
    faixa: Faixa,
    comprimento: f32,
    dados: Dados,
    janelas: Vec<Janela>,
    vagas: Vec<(Vaga, String)>,
    itens: HashMap<String, Elemento>,
    /// As que já saíram do dock e ainda estão sumindo.
    saindo: Vec<(Instant, Elemento)>,
    vizinhas: Vec<String>,
    nomeada: Cell<bool>,
    icones: HashMap<String, Option<Rc<Bitmap>>>,
    /// As imagens dos programas que ficam perto do relógio, com a série de cada uma.
    fotos: HashMap<String, (u32, Option<Rc<Bitmap>>)>,
    chamando: HashSet<isize>,
    leitor: Leitor,
    sobre: Option<(String, Option<Botao>)>,
    aperto: Option<Aperto>,
    arrasto: Option<Arrasto>,
    recebendo: bool,
    visivel: bool,
    recolhido: bool,
    fora_desde: Option<Instant>,
    /// Uma pasta ou um balão que saiu do dock está aberto: ele espera fechar para se esconder.
    pub segurar: bool,
    marcada: bool,
    fechou_lista: Option<(String, Instant)>,
    previa: Option<Previa>,
    /// O volume do programa embaixo do mouse: a peça, quem mexe nele e quanto está, se ele usa o som.
    som: Option<Som>,
    /// A capa da música que está tocando, e se ela pode girar.
    capa: Option<Rc<Bitmap>>,
    serie_da_capa: u32,
    girar: bool,
    /// Os widgets que a pessoa pôs em outro lugar da tela.
    na_tela: Vec<Solto<Conteudo>>,
    /// Os de um aparelho desligado: não ocupam lugar até ele voltar.
    sumidos: Vec<String>,
    /// Somem em tela cheia, cada um no monitor em que está.
    somem: bool,
    /// A última vez que a roda trocou o widget de uma pilha.
    virou: Option<Instant>,
    serie_da_foto: u32,
}

thread_local!(static DENTRO: Cell<bool> = const { Cell::new(false) });

pub fn mensagem_do_shell() -> u32 {
    static NUMERO: OnceLock<u32> = OnceLock::new();
    *NUMERO.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |e| enviar(Evento::Dock(e));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !DENTRO.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            avisar(NoDock::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            DENTRO.set(false);
            avisar(NoDock::MouseSaiu);
        }
        WM_LBUTTONDOWN => {
            SetCapture(h); // o arrasto continua mesmo com o mouse fora do dock
            avisar(NoDock::Apertou(x, y));
        }
        WM_LBUTTONUP => {
            avisar(NoDock::Soltou(x, y));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => avisar(NoDock::Cancelou),
        WM_LBUTTONDBLCLK => {
            SetCapture(h);
            avisar(NoDock::Duplo(x, y));
        }
        WM_MBUTTONUP => avisar(NoDock::Meio(x, y)),
        WM_RBUTTONUP => avisar(NoDock::Menu(x, y)),
        WM_MOUSEWHEEL => {
            let mut p = POINT { x, y }; // este vem com o ponto da tela
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
            avisar(NoDock::Roda(p.x, p.y, (w.0 >> 16) as u16 as i16 as i32));
        }
        WM_TIMER => avisar(NoDock::Alarme(w.0)),
        WM_TIMECHANGE => avisar(NoDock::Alarme(RELOGIO)),
        WM_POWERBROADCAST => {
            avisar(NoDock::Alarme(RELOGIO));
            return LRESULT(1);
        }
        WM_DROPFILES => {
            let (itens, x, y) = soltar::pelo_jeito_antigo(HDROP(w.0 as _));
            let mut p = POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut p);
            avisar(NoDock::Soltaram(itens, p.x, p.y));
        }
        _ if m == mensagem_do_shell() => {
            // O Windows avisa por aqui o que a barra de tarefas precisaria saber
            const CHAMOU: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
            const ATIVOU: u32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;
            match w.0 as u32 {
                CHAMOU => avisar(NoDock::Chamou(l.0)),
                HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED | HSHELL_REDRAW | HSHELL_WINDOWREPLACED | ATIVOU => avisar(NoDock::Janelas),
                _ => {}
            }
        }
        _ if reserva::mudou_de_lugar(m, w) => avisar(NoDock::Lugar),
        _ if reserva::explorador_reiniciou(m) => avisar(NoDock::Registrar),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// `vista` mostra e deixa os cliques passarem; `toque` é invisível e só existe em cima do dock.
fn criar_janelas() -> Result<(HWND, HWND)> {
    unsafe {
        let instancia = GetModuleHandleW(None)?;
        let classe = w!("Ilha.Dock");
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(janela),
            hInstance: instancia.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: classe,
            ..Default::default()
        });
        let base = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let nova = |ex, nome| CreateWindowExW(ex, classe, nome, WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None);
        let vista = nova(base | WS_EX_TRANSPARENT | WS_EX_LAYERED, w!("Dock"))?;
        SetLayeredWindowAttributes(vista, COLORREF(0), 255, LWA_ALPHA)?;
        let toque = nova(base, w!("Dock (toque)")).inspect_err(|_| {
            let _ = DestroyWindow(vista);
        })?;
        SetWindowRgn(toque, Some(CreateRectRgn(0, 0, 0, 0)), false);
        let sim = BOOL(1);
        for h in [vista, toque] {
            for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK] {
                let _ = DwmSetWindowAttribute(h, atributo, &sim as *const _ as _, 4);
            }
        }
        DENTRO.set(false);
        Ok((vista, toque))
    }
}
fn destruir(janelas: (HWND, HWND)) {
    unsafe {
        let _ = DestroyWindow(janelas.0);
        let _ = DestroyWindow(janelas.1);
    }
}
fn em_ordem(mut l: Vec<&Janela>) -> Vec<&Janela> {
    l.sort_by_key(|j| j.h);
    l
}
/// O ponto está bem em cima desta peça, e não entre ela e a do lado?
fn u_em(u: f32, v: &Vaga) -> bool {
    (u - v.meio()).abs() < v.tamanho * 0.42
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

pub fn ler_dados() -> Option<Dados> {
    Dados::ler(&std::fs::read_to_string(util::pasta().join("config.json")).ok()?)
}
/// Na primeira vez o dock já nasce com alguma coisa.
fn preparar(d: Dados) -> Dados {
    if d.dock_iniciado && d.dock_widgets_iniciado && d.dock_internet_iniciado && d.iniciar_separado {
        return d;
    }
    util::mudar_config(|d| {
        if !std::mem::replace(&mut d.dock_iniciado, true) {
            d.dock_fixados = fixados_iniciais();
        }
        if !std::mem::replace(&mut d.dock_widgets_iniciado, true) {
            d.dock_widgets = widgets_iniciais();
        }
        if !std::mem::replace(&mut d.dock_internet_iniciado, true) {
            por_internet(&mut d.dock_widgets);
        }
        d.separar_o_iniciar();
    })
    .unwrap_or(d)
}
fn fixados_iniciais() -> Vec<ItemDock> {
    let pasta = |nome: &str| std::env::var(nome).unwrap_or_default();
    let item = |nome: &str, caminho: String, argumentos: &str, glifo: &str| ItemDock {
        nome: nome.into(),
        caminho,
        argumentos: argumentos.into(),
        glifo: glifo.into(),
        ..Default::default()
    };
    let mut lista = vec![item("Explorador de Arquivos", format!(r"{}\explorer.exe", pasta("SystemRoot")), "", "")];
    let edge = format!(r"{}\Microsoft\Edge\Application\msedge.exe", pasta("ProgramFiles(x86)"));
    if std::path::Path::new(&edge).exists() {
        lista.push(item("Microsoft Edge", edge, "", ""));
    }
    lista.push(item("Configurações", "ms-settings:".into(), "", "\u{E713}"));
    if let Ok(eu) = std::env::current_exe() {
        let central = eu.with_file_name("Ilha.exe").to_string_lossy().into_owned();
        lista.push(item("Central de Personalização", central, "--config", "\u{E790}"));
    }
    lista
}

/// Põe, atualiza ou esconde a capa que gira num widget que acabou de ser pintado.
fn por_disco(gfx: &Rc<Gfx>, em: &Layer, disco: &mut Option<DiscoBotao>, q: &Conteudo, capa: &Option<Rc<Bitmap>>, k: f32) -> Result<()> {
    let quer = match q {
        Conteudo::Widget { quadro, sobre, .. } => quadro.disco.zip(capa.as_ref()).map(|(d, c)| (d, c, *sobre == Some(Botao::Tocar))),
        _ => None,
    };
    match (quer, &mut *disco) {
        (None, None) => Ok(()),
        (None, Some(d)) => d.esconder(),
        (Some((d, c, sobre)), Some(x)) => x.mostrar(d.onde, k, c, d.tocando, sobre),
        (Some((d, c, sobre)), None) => disco.insert(DiscoBotao::novo(gfx, em)?).mostrar(d.onde, k, c, d.tocando, sobre),
    }
}

/// Outra foto, ou outro widget da pilha: aparece aos poucos, em vez de trocar de repente.
fn revelar(em: &Layer, antes: Option<&Conteudo>, novo: &Conteudo) -> Result<()> {
    let (Some(Conteudo::Widget { quadro: a, pilha: p, .. }), Conteudo::Widget { quadro: b, pilha: q, .. }) = (antes, novo) else {
        return Ok(());
    };
    let outra_foto = a.figura != b.figura && matches!((&a.figura, &b.figura), (Figura::Foto(_), Figura::Foto(_)));
    if !outra_foto && p == q {
        return Ok(());
    }
    fade(
        &em.visual,
        Some(if outra_foto { 0.2 } else { 0.0 }),
        1.0,
        Duration::from_millis(if outra_foto { 500 } else { 200 }),
        Duration::ZERO,
    )
}

impl Dock {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, forma: Forma, dados: Dados, cores: CoresDoDock, transparente: bool) -> Result<Dock> {
        let c = &gfx.compositor;
        let (vista, toque) = criar_janelas()?;
        let partes = || -> Result<_> {
            let alvo = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(vista, true)? };
            let raiz = c.CreateContainerVisual()?;
            alvo.SetRoot(&raiz)?;
            let vidro = Glass::new(gfx, (1.0, 1.0))?;
            vidro.set_anchor(0.5, 0.5)?; // cresce para os dois lados
            let fundo = c.CreateContainerVisual()?;
            let etiqueta = gfx.layer()?;
            etiqueta.visual.SetOpacity(0.0)?;
            raiz.Children()?.InsertAtTop(&vidro.root)?;
            raiz.Children()?.InsertAtTop(&fundo)?;
            raiz.Children()?.InsertAtTop(&etiqueta.visual)?;
            Ok((alvo, raiz, vidro, fundo, etiqueta))
        };
        let (alvo, raiz, vidro, fundo, etiqueta) = partes().inspect_err(|_| destruir((vista, toque)))?;
        let mut d = Dock {
            vista,
            toque,
            gfx: gfx.clone(),
            geracao: gfx.generation(),
            tela,
            forma,
            cores,
            transparente,
            _alvo: alvo,
            raiz,
            vidro,
            fundo,
            etiqueta,
            sem_barra: SemBarraDeTarefas::nova(),
            tamanho: (0, 0),
            canto: (0, 0),
            k: 0.0,
            faixa: Faixa::default(),
            comprimento: 0.0,
            dados: preparar(dados),
            janelas: abertas::listar(),
            vagas: vec![],
            itens: HashMap::new(),
            saindo: vec![],
            vizinhas: vec![],
            nomeada: Cell::new(false),
            icones: HashMap::new(),
            fotos: HashMap::new(),
            chamando: HashSet::new(),
            leitor: Leitor::novo(),
            sobre: None,
            aperto: None,
            arrasto: None,
            recebendo: false,
            visivel: true,
            recolhido: forma.oculto,
            fora_desde: None,
            segurar: false,
            marcada: false,
            fechou_lista: None,
            previa: None,
            som: None,
            capa: None,
            serie_da_capa: 0,
            girar: false,
            na_tela: vec![],
            somem: true,
            sumidos: vec![],
            virou: None,
            serie_da_foto: 0,
        };
        d.vestir()?;
        d.leitor.cidade(&d.dados.widget_cidade);
        d.leitor.anotacoes();
        d.ler_chaves();
        d.leitor.ler(&d.widgets(), true);
        d.registrar()?;
        d.vidro.show()?;
        if d.recolhido {
            d.raiz.SetOpacity(0.0)?;
        }
        unsafe {
            let _ = RegisterShellHookWindow(toque);
        }
        soltar::aceitar(toque, soltar::Destino::Dock);
        d.mostrar_janelas(true);
        d.agendar();
        Ok(d)
    }
    /// Continua valendo para esta tela, esta placa de vídeo e este jeito de dock?
    pub fn serve(&self, gfx: &Gfx, tela: Tela, f: Forma) -> bool {
        self.tela == tela && self.geracao == gfx.generation() && (f.lado, f.oculto) == (self.forma.lado, self.forma.oculto)
    }
    /// A configuração ou o tema mudou.
    pub fn configurar(&mut self, forma: Forma, dados: Dados, cores: CoresDoDock, transparente: bool) -> Result<()> {
        // Os desenhos de vidro são feitos na cor do texto e a partir do ícone: mudou um dos dois, pede todos de novo
        if dados.dock_icones_de_vidro != self.dados.dock_icones_de_vidro || dados.dock_icones_de_vidro && cores.texto != self.cores.texto {
            self.icones.clear();
        }
        let nova_cara = (forma, cores, transparente) != (self.forma, self.cores, self.transparente);
        let so_as_cores = (forma, cores.claro, transparente) == (self.forma, self.cores.claro, self.transparente);
        (self.forma, self.cores, self.transparente) = (forma, cores, transparente);
        if nova_cara {
            if so_as_cores {
                self.recolorir()?;
            } else {
                self.vestir()?;
            }
            self.repintar();
        }
        let novos = dados != self.dados;
        let outro_tamanho = dados.fator() != self.dados.fator();
        if novos && self.arrasto.is_none() {
            self.dados = preparar(dados);
            self.leitor.cidade(&self.dados.widget_cidade);
        }
        self.ler_chaves();
        if outro_tamanho {
            self.fechar_previa();
            self.posicionar()?; // o Windows reserva outra faixa para ele
        }
        if novos || nova_cara {
            self.leitor.ler(&self.widgets(), false);
            self.arrumar(true)?;
            self.agendar();
        }
        self.atualizar()
    }
    /// Modo escuro e modo leve: quem muda avisa, então não precisam de ritmo.
    fn ler_chaves(&mut self) {
        self.leitor.l.leve = self.dados.modo_leve;
        self.leitor.l.escuro = util::ler_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") == Some(0);
    }
    /// O vidro do fundo e o dos widgets soltos, na cor do estilo.
    fn vestir(&mut self) -> Result<()> {
        for n in 0..self.na_tela.len() {
            let roupa = self.roupa(&self.na_tela[n].visual, true)?;
            self.na_tela[n].vestir(&roupa)?;
        }
        let roupa = self.roupa("", false)?;
        self.vidro.style(&roupa.0, &roupa.1)
    }
    /// Os mesmos vidros, mudando de cor aos poucos.
    fn recolorir(&mut self) -> Result<()> {
        for n in 0..self.na_tela.len() {
            let tinta = self.tinta(&self.na_tela[n].visual).0;
            self.na_tela[n].recolorir(&tinta)?;
        }
        self.vidro.recolor(&self.tinta("").0, crate::tinta::TROCA)
    }
    /// As cores do vidro, e se ele é claro. `visual`: a aparência de um widget solto.
    fn tinta(&self, visual: &str) -> (Palette, bool) {
        let c = cores_do_widget(&self.cores, visual).map_or(self.cores, |c| c.0);
        let mut p = Palette::new(!c.claro, c.destaque, 0.5);
        p.tint = (c.fundo, c.fundo);
        p.solid = c.fundo.alpha(1.0);
        p.rim = if self.recebendo { c.texto } else { c.borda };
        (p, c.claro)
    }
    fn roupa(&self, visual: &str, solto: bool) -> Result<(GlassStyle, Palette)> {
        let (p, claro) = self.tinta(visual);
        let fundo = if self.transparente { Backdrop::Live } else { Backdrop::Solid };
        let forca = match (solto, claro) {
            // A janela é do tamanho do widget: a sombra não caberia, só escureceria os quatro cantos
            (true, _) => 0.0,
            (_, true) => 0.45,
            _ => 0.7,
        };
        Ok((GlassStyle::new(&self.gfx, fundo, self.tela.escala, forca)?, p))
    }
    fn repintar(&mut self) {
        for i in self.itens.values_mut() {
            i.pintado = None;
        }
    }
    /// Tipo e tamanho de cada widget.
    fn widgets(&self) -> Vec<(String, String)> {
        self.dados.dock_widgets.iter().map(|w| (w.tipo.clone(), self.tamanho_de(w).into())).collect()
    }
    /// Os que contam o tempo não param, nem escondidos embaixo de outro numa pilha.
    fn sempre(&self) -> Vec<(String, String)> {
        let todos = self.dados.dock_widgets.iter().flat_map(|w| w.outros.iter().chain([&w.tipo]));
        todos
            .filter(|t| matches!(t.as_str(), "tempo" | "pomodoro"))
            .map(|t| (t.clone(), "P".into()))
            .collect()
    }
    /// No dock em pé só cabem os pequenos.
    fn tamanho_de<'a>(&self, w: &'a WidgetDock) -> &'a str {
        if self.forma.lado.em_pe() && !w.solto() {
            "P"
        } else if w.tamanho == "X" && !(w.solto() && tem_bloco(&w.tipo)) {
            "G"
        } else {
            &w.tamanho
        }
    }
    /// Os que alguém está vendo agora.
    fn a_mostra(&self) -> Vec<(String, String)> {
        let no_dock = self.visivel && !self.recolhido;
        let visto = |i: usize, w: &WidgetDock| {
            if w.solto() {
                self.na_tela.iter().any(|s| s.qual == i && s.visivel())
            } else {
                no_dock
            }
        };
        let todos = self.widgets().into_iter().zip(&self.dados.dock_widgets).enumerate();
        todos.filter(|(i, (_, w))| visto(*i, w)).map(|(_, w)| w.0).collect()
    }

    // ---------------------------------------------------------------- lugar na tela

    fn registrar(&mut self) -> Result<()> {
        if !self.forma.oculto {
            reserva::registrar(self.toque);
        }
        self.posicionar()
    }
    fn posicionar(&mut self) -> Result<()> {
        let s = self.tela.escala;
        let (l, t, r, b) = if self.forma.oculto {
            self.tela.area
        } else {
            let borda = match self.forma.lado {
                Lado::Embaixo => Borda::Embaixo,
                Lado::Esquerda => Borda::Esquerda,
                Lado::Direita => Borda::Direita,
            };
            reserva::posicionar(self.toque, borda, self.tela.area, (RESERVA * s * self.dados.fator()).round() as i32)
        };
        let folga = |f: f32| (f * s * self.dados.fator().max(1.0)).round() as i32;
        let (x, y, w, h) = match self.forma.lado {
            Lado::Embaixo => (l, b - folga(FOLGA), r - l, folga(FOLGA)),
            Lado::Esquerda => (l, t, folga(FOLGA_EM_PE), b - t),
            Lado::Direita => (r - folga(FOLGA_EM_PE), t, folga(FOLGA_EM_PE), b - t),
        };
        if (x, y) == self.canto && (w, h) == self.tamanho {
            return Ok(());
        }
        (self.canto, self.tamanho) = ((x, y), (w, h));
        for j in [self.vista, self.toque] {
            unsafe { SetWindowPos(j, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE)? };
        }
        self.vidro.resize_overlay(w as f32, h as f32)?;
        self.arrumar(false)
    }
    fn mostrar_janelas(&self, sim: bool) {
        for j in [self.vista, self.toque] {
            unsafe {
                let _ = ShowWindow(j, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }
    /// Some em tela cheia.
    pub fn mostrar(&mut self, sim: bool) {
        if std::mem::replace(&mut self.visivel, sim) != sim {
            self.fechar_previa();
            self.mostrar_janelas(sim);
            self.leitor.ler(&self.widgets(), sim);
            self.agendar();
            let _ = self.girar_discos();
        }
    }
    /// Depois de `mostrar`: os widgets soltos saem da frente só no monitor que está em tela cheia.
    pub fn afastar_soltos(&mut self, somem: bool) {
        self.somem = somem;
        if self.na_tela.is_empty() {
            return;
        }
        let antes: Vec<bool> = self.na_tela.iter().map(|s| s.visivel()).collect();
        self.mostrar_soltos();
        if self.na_tela.iter().map(|s| s.visivel()).ne(antes) {
            self.leitor.ler(&self.a_mostra(), true);
            if let Err(e) = self.atualizar() {
                util::anotar(&format!("widgets soltos: {e}"));
            }
            self.agendar();
        }
    }
    fn mostrar_soltos(&mut self) {
        for s in &mut self.na_tela {
            let (x, y, w, h) = s.lugar();
            let sim = !(self.somem && tela_cheia_em(tela_em((x + w / 2, y + h / 2)).0.area));
            if let Err(e) = s.mostrar(sim) {
                util::anotar(&format!("widget solto: {e}"));
            }
        }
    }
    pub fn esconder_barra_de_tarefas(&self) {
        self.sem_barra.esconder();
    }
    /// Onde o dock recebe o mouse. A borda da tela conta: dá para jogar o mouse até o fim e clicar.
    fn alcance(&self) {
        let (w, h) = self.tamanho;
        let r = if self.recolhido {
            match self.forma.lado {
                Lado::Embaixo => (0, h - 2, w, h),
                Lado::Esquerda => (0, 0, 2, h),
                Lado::Direita => (w - 2, 0, w, h),
            }
        } else {
            let r = if self.forma.colado {
                self.faixa.fundo(0.0, true)
            } else {
                self.faixa.lugar(0.0, self.comprimento, 0.0, RESERVA)
            };
            let r = r.scale(self.k);
            (r.x as i32, r.y as i32, r.right().ceil() as i32, r.bottom().ceil() as i32)
        };
        unsafe { SetWindowRgn(self.toque, Some(CreateRectRgn(r.0, r.1, r.2, r.3)), false) };
    }
    /// O dock que se esconde: vem da borda e volta para ela.
    fn recolher(&mut self, sim: bool) -> Result<()> {
        if std::mem::replace(&mut self.recolhido, sim) == sim {
            return Ok(());
        }
        self.fora_desde = None;
        let longe = RESERVA * self.k;
        let (nome, longe) = match self.forma.lado {
            Lado::Embaixo => (h!("Offset.Y"), longe),
            Lado::Esquerda => (h!("Offset.X"), -longe),
            Lado::Direita => (h!("Offset.X"), longe),
        };
        let (de, ate) = if sim { (None, longe) } else { (Some(longe), 0.0) };
        go(&self.raiz, nome, de, ate, Some(Spring::new(24.0, 0.95)), Duration::ZERO)?;
        fade(
            &self.raiz,
            None,
            if sim { 0.0 } else { 1.0 },
            Duration::from_millis(if sim { 180 } else { 110 }),
            Duration::ZERO,
        )?;
        self.alcance();
        self.girar_discos()?;
        if sim {
            self.passar(None)?;
            self.desligar(RECOLHER);
        } else {
            self.leitor.ler(&self.widgets(), true);
            self.atualizar()?;
            self.alarme(RECOLHER, 200);
        }
        self.agendar();
        Ok(())
    }
    fn conferir_mouse(&mut self) -> Result<()> {
        if self.recolhido || !self.forma.oculto {
            self.desligar(RECOLHER);
            return Ok(());
        }
        let (x, y) = mouse();
        let (x, y) = ((x - self.canto.0) as f32 / self.k, (y - self.canto.1) as f32 / self.k);
        let d = self.faixa.ponto(x, y).1;
        let dentro = (0.0..=self.faixa.w).contains(&x) && (0.0..=self.faixa.h).contains(&y) && d <= RESERVA;
        if dentro || self.arrasto.is_some() || self.recebendo || self.previa.is_some() || self.segurar {
            self.fora_desde = None;
        } else if self.fora_desde.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(500) {
            return self.recolher(true);
        }
        Ok(())
    }

    fn alarme(&self, id: usize, ms: u32) {
        crate::janelas::alarme(self.toque, id, ms);
    }
    fn desligar(&self, id: usize) {
        let _ = unsafe { KillTimer(Some(self.toque), id) };
    }
    fn agendar(&self) {
        let vistos = self.leitor.proximo(&self.a_mostra(), true);
        let sempre = self.leitor.proximo(&self.sempre(), false);
        match vistos.into_iter().chain(sempre).min() {
            Some(ms) => self.alarme(RELOGIO, ms),
            None => self.desligar(RELOGIO),
        }
    }

    // ---------------------------------------------------------------- montagem

    /// Os programas abertos que não estão fixados, uma vez cada, na ordem do caminho para não ficarem trocando de lugar.
    /// Os abertos que não estão fixados, nem no dock nem dentro de uma pasta dele.
    fn soltos(&self, d: &Dados) -> Vec<String> {
        let mut lista: Vec<String> = vec![];
        let fixados = d.fixados_soltos();
        for j in self.janelas.iter().filter(|j| !j.da_loja()) {
            if !fixados.iter().any(|f| igual(&f.caminho, &j.caminho)) && !lista.iter().any(|c| igual(c, &j.caminho)) {
                lista.push(j.caminho.clone());
            }
        }
        lista.sort_by_key(|c| c.to_lowercase());
        lista
    }
    fn da_loja(&self) -> Vec<&Janela> {
        let fixados = self.dados.fixados_soltos();
        let fixada = |j: &Janela| fixados.iter().any(|f| igual(&f.caminho, &j.icone));
        let mut lista: Vec<_> = self.janelas.iter().filter(|j| j.da_loja() && !fixada(j)).collect();
        lista.sort_by_key(|j| j.h);
        lista
    }
    /// As vagas e o nome interno de cada peça: com ele, a peça continua a mesma quando muda de lugar.
    fn planejar(&self, d: &Dados) -> (Vec<(Vaga, String)>, f32) {
        let (soltos, loja) = (self.soltos(d), self.da_loja());
        let (vagas, total) = dispor(d, soltos.len(), loja.len(), self.forma.lado.em_pe(), &self.sumidos);
        let mut vistas: HashMap<String, usize> = HashMap::new();
        let vagas = vagas
            .into_iter()
            .map(|v| {
                let chave = match v.peca {
                    Peca::Separador => "risco".into(),
                    Peca::Iniciar => "iniciar".into(),
                    Peca::Bandeja => "bandeja".into(),
                    Peca::Widget(i) => format!("widget {}", d.dock_widgets[i].raiz()),
                    Peca::Fixado(i) => format!("app {} {}", d.dock_fixados[i].caminho.to_lowercase(), d.dock_fixados[i].argumentos),
                    Peca::Aberto(i) => format!("app {} ", soltos[i].to_lowercase()),
                    Peca::Loja(i) => format!("loja {}", loja[i].h),
                };
                let n = vistas.entry(chave.clone()).and_modify(|n| *n += 1).or_insert(0);
                let chave = if *n > 0 { format!("{chave}#{n}") } else { chave };
                (v, chave)
            })
            .collect();
        (vagas, total)
    }
    fn janelas_de(&self, caminho: &str) -> Vec<&Janela> {
        self.janelas.iter().filter(|j| igual(&j.caminho, caminho) || igual(&j.icone, caminho)).collect()
    }

    /// Põe cada peça na vaga dela, criando as novas e tirando as que não existem mais.
    fn arrumar(&mut self, animar: bool) -> Result<()> {
        if self.arrasto.is_some() {
            return Ok(()); // refaz quando soltar
        }
        self.sumidos = self.quem_sumiu();
        let (vagas, total) = self.planejar(&self.dados);
        let (w, h) = (self.tamanho.0 as f32, self.tamanho.1 as f32);
        let borda = if self.forma.lado.em_pe() { h } else { w };
        let base = self.tela.escala * self.dados.fator();
        let k = base * encolher(borda / base, total);
        let mudou_k = std::mem::replace(&mut self.k, k) != k;
        let animar = animar && !mudou_k;
        if mudou_k {
            // Outra escala: nenhuma peça serve mais
            self.fundo.Children()?.RemoveAll()?;
            self.saindo.clear();
            self.vizinhas.clear();
            self.itens.clear();
            self.icones.clear();
        }
        self.faixa = self.faixa_para(w / k, h / k, total);
        self.comprimento = total;
        let r = self.faixa.fundo(total, self.forma.colado).scale(k);
        let forma = Shape {
            rect: rect(r.x.round(), r.y.round(), r.w.round(), r.h.round()),
            radius: self.forma.raio * k,
        };
        self.vidro.move_to(forma, animar.then_some(MOLA))?;

        let ficam: HashSet<&String> = vagas.iter().map(|v| &v.1).collect();
        let saem: Vec<String> = self.itens.keys().filter(|c| !ficam.contains(c)).cloned().collect();
        for chave in saem {
            if let Some(i) = self.itens.remove(&chave) {
                if !animar {
                    self.fundo.Children()?.Remove(&i.caixa)?;
                    continue;
                }
                let meio = PECA * k / 2.0;
                i.caixa.SetCenterPoint(v3(meio, meio))?;
                zoom(&i.caixa, None, 0.4, Duration::from_millis(200))?;
                fade(&i.caixa, None, 0.0, Duration::from_millis(170), Duration::ZERO)?;
                self.saindo.push((Instant::now(), i));
                self.alarme(SAIRAM, 260);
            }
        }
        for (v, chave) in &vagas {
            let nova = !self.itens.contains_key(chave);
            if nova {
                let item = self.criar_item(&v.peca)?;
                self.itens.insert(chave.clone(), item);
            }
            let (x, y) = self.lugar_de(v, &self.faixa);
            let i = &self.itens[chave];
            glide(&i.caixa, x, y, (animar && !nova).then_some(MOLA))?;
            if nova && animar {
                let largura = if self.forma.lado.em_pe() { PECA } else { v.tamanho };
                i.caixa.SetCenterPoint(v3(largura * k / 2.0, PECA * k / 2.0))?;
                zoom(&i.caixa, Some(0.5), 1.0, Duration::from_millis(260))?;
                fade(&i.caixa, Some(0.0), 1.0, Duration::from_millis(160), Duration::ZERO)?;
            }
        }
        self.vagas = vagas;
        self.alcance();
        self.arrumar_soltos()?;
        self.atualizar()
    }
    /// Cada widget solto na janela dele, do tamanho e no lugar certos.
    fn arrumar_soltos(&mut self) -> Result<()> {
        let mut antigos = std::mem::take(&mut self.na_tela);
        let mut vistas: HashMap<String, usize> = HashMap::new();
        // Os que ainda não têm lugar ficam um do lado do outro, no canto de baixo
        let mut fila = 0;
        let lista: Vec<(usize, WidgetDock)> = self.dados.dock_widgets.iter().cloned().enumerate().collect();
        for (i, w) in lista
            .into_iter()
            .filter(|(_, w)| w.solto() && nome_do_widget(&w.tipo).is_some() && !self.sumidos.contains(&w.tipo))
        {
            let n = vistas.entry(w.raiz().to_string()).and_modify(|n| *n += 1).or_insert(0);
            let chave = format!("solto {}#{n}", w.raiz());
            let mut s = match antigos.iter().position(|s| s.chave == chave) {
                Some(p) => antigos.swap_remove(p),
                None => Solto::novo(&self.gfx, chave, i, w.visual.clone(), &self.roupa(&w.visual, true)?)?,
            };
            s.qual = i;
            if s.visual != w.visual {
                s.visual = w.visual.clone();
                s.vestir(&self.roupa(&w.visual, true)?)?;
            }
            let sem_lugar = (w.x, w.y) == (0, 0);
            let (tela, area) = if sem_lugar {
                let a = self.tela.area;
                tela_em(((a.0 + a.2) / 2, (a.1 + a.3) / 2))
            } else {
                tela_em((w.x, w.y))
            };
            let k = tela.escala * self.dados.fator();
            let (lw, lh) = self.medida_do_solto(&w, k);
            let margem = (MARGEM * k).round() as i32;
            let (x, y) = if sem_lugar {
                fila += lw + margem;
                (area.2 - fila, area.3 - margem - lh)
            } else {
                (w.x, w.y)
            };
            // O monitor pode ter mudado de tamanho, ou nem existir mais
            let (x, y) = encaixar((x, y, lw, lh), [tela.area; 2], &[], 0, 0);
            s.medir((lw, lh), k, borda_do_solto(&w.tipo), self.forma.raio)?;
            s.por(x, y);
            self.na_tela.push(s);
        }
        self.mostrar_soltos();
        self.medir_fotos();
        Ok(())
    }
    /// De que tamanho a foto precisa ser para o maior dos widgets que a mostram.
    fn medir_fotos(&mut self) {
        let em_pe = self.forma.lado.em_pe();
        let um = |w: &WidgetDock| {
            let (lw, lh) = medidas_do_widget("fotos", &w.tamanho, em_pe, w.solto());
            // A foto cabe neste lado inteira, e o que sobra dela ainda cobre o widget
            (lw.max(lh) * self.k.max(self.tela.escala * self.dados.fator()) * 1.34) as u32
        };
        let lado = self.dados.dock_widgets.iter().filter(|w| w.tipo == "fotos").map(um).max().unwrap_or(0);
        let (pasta, _, antes) = &self.leitor.fotos;
        let outra = *pasta != self.dados.fotos_pasta;
        let nova = lado > 0 && (lado > *antes || outra);
        if outra {
            self.leitor.fotos.1.clear();
        }
        (self.leitor.fotos.0, self.leitor.fotos.2) = (self.dados.fotos_pasta.clone(), lado);
        if lado == 0 && self.fotos.remove("fotos").is_some() {
            self.leitor.l.foto = None; // ninguém mostra: sai da memória
        }
        if nova {
            self.leitor.outra_foto();
        }
    }
    /// O tamanho da janela de um widget solto, em pixels.
    fn medida_do_solto(&self, w: &WidgetDock, k: f32) -> (i32, i32) {
        let (lw, lh) = medidas_do_widget(&w.tipo, self.tamanho_de(w), false, true);
        let borda = borda_do_solto(&w.tipo) * 2.0;
        (((lw + borda) * k).round() as i32, ((lh + borda) * k).round() as i32)
    }
    /// O canto da peça na janela, em pixels.
    fn lugar_de(&self, v: &Vaga, f: &Faixa) -> (f32, f32) {
        let r = match v.peca {
            Peca::Separador => f.lugar(v.inicio, 1.0, ICONES + 4.0, 40.0),
            _ => f.lugar(v.inicio, v.tamanho, ICONES, PECA),
        };
        ((r.x * self.k).round(), (r.y * self.k).round())
    }
    fn criar_item(&self, p: &Peca) -> Result<Elemento> {
        let c = &self.gfx.compositor;
        let i = Elemento {
            caixa: c.CreateContainerVisual()?,
            pulo: c.CreateContainerVisual()?,
            desenho: self.gfx.layer()?,
            grande: None,
            pontos: match p {
                Peca::Fixado(_) | Peca::Aberto(_) | Peca::Loja(_) => Some(self.gfx.layer()?),
                _ => None,
            },
            risco: match p {
                Peca::Separador => Some(c.CreateSpriteVisual()?),
                _ => None,
            },
            disco: None,
            pintado: None,
        };
        i.pulo.Children()?.InsertAtTop(&i.desenho.visual)?;
        i.caixa.Children()?.InsertAtTop(&i.pulo)?;
        if let Some(p) = &i.pontos {
            i.caixa.Children()?.InsertAtTop(&p.visual)?;
        }
        if let Some(r) = &i.risco {
            i.caixa.Children()?.InsertAtTop(r)?;
        }
        self.fundo.Children()?.InsertAtTop(&i.caixa)?;
        Ok(i)
    }

    fn conteudo(&mut self, p: &Peca, chave: &str) -> Conteudo {
        let sobre = self.sobre.as_ref().filter(|s| s.0 == chave).and_then(|s| s.1);
        match p {
            Peca::Separador => Conteudo::Separador,
            Peca::Iniciar => Conteudo::Iniciar,
            Peca::Bandeja => Conteudo::Bandeja,
            Peca::Widget(i) => {
                let w = &self.dados.dock_widgets[*i];
                let tamanho = self.tamanho_de(w);
                let medida = medidas_do_widget(&w.tipo, tamanho, self.forma.lado.em_pe() && !w.solto(), w.solto());
                let (visual, pilha) = (w.visual.clone(), w.na_pilha());
                let (quadro, tipo) = (quadro(&w.tipo, tamanho, &self.leitor.l), w.tipo.clone());
                let com_icone = match quadro.figura {
                    Figura::Imagem(..) => self.fotografar(&tipo),
                    Figura::Foto(_) => true,
                    _ => false,
                };
                Conteudo::Widget {
                    quadro: Box::new(quadro),
                    medida,
                    sobre,
                    com_icone,
                    visual,
                    pilha,
                }
            }
            Peca::Loja(i) => {
                let j = self.da_loja()[*i].clone();
                let selo = self.selo(&j.icone, &[&j]);
                Conteudo::App {
                    selo,
                    andamento: None,
                    com_icone: !j.icone.is_empty() && self.icone(&j.icone),
                    glifo: '\u{E737}',
                    janelas: 1,
                    chamando: self.chamando.contains(&j.h),
                }
            }
            Peca::Fixado(i) if self.dados.dock_fixados[*i].e_pasta() => {
                let itens = self.dados.dock_fixados[*i].itens.clone();
                let abertas: Vec<Janela> = self.janelas_da(p).into_iter().cloned().collect();
                let mut selo = Selo::Nenhum;
                for f in &itens {
                    let dele: Vec<&Janela> = abertas.iter().filter(|j| igual(&j.caminho, &f.caminho) || igual(&j.icone, &f.caminho)).collect();
                    match self.selo(&f.caminho, &dele) {
                        Selo::Nenhum => {}
                        // O número de um só confundiria: na pasta fica o ponto, e dentro dela se vê de quem é
                        _ => selo = Selo::Ponto,
                    }
                }
                Conteudo::Pasta {
                    janelas: abertas.len(),
                    chamando: abertas.iter().any(|j| self.chamando.contains(&j.h)),
                    selo,
                    itens: itens
                        .into_iter()
                        .take(4)
                        .map(|f| {
                            let glifo = f.glifo.chars().next();
                            let com_icone = glifo.is_none() && self.icone(&f.caminho);
                            (f.caminho, com_icone, glifo.unwrap_or('\u{E737}'))
                        })
                        .collect(),
                    recebendo: self.arrasto.as_ref().is_some_and(|a| a.junto == Some(Peca::Fixado(*i))),
                }
            }
            Peca::Fixado(_) | Peca::Aberto(_) => {
                let (caminho, glifo) = match p {
                    Peca::Fixado(i) => (self.dados.dock_fixados[*i].caminho.clone(), self.dados.dock_fixados[*i].glifo.chars().next()),
                    Peca::Aberto(i) => (self.soltos(&self.dados)[*i].clone(), None),
                    _ => unreachable!(),
                };
                let com_icone = glifo.is_none() && self.icone(&caminho);
                let selo = {
                    let abertas: Vec<Janela> = self.janelas_de(&caminho).into_iter().cloned().collect();
                    self.selo(&caminho, &abertas.iter().collect::<Vec<_>>())
                };
                let abertas = self.janelas_de(&caminho);
                Conteudo::App {
                    selo,
                    andamento: avisos::andamento(&caminho),
                    com_icone,
                    glifo: glifo.unwrap_or('\u{E737}'),
                    janelas: abertas.len(),
                    chamando: abertas.iter().any(|j| self.chamando.contains(&j.h)),
                }
            }
        }
    }
    pub fn quer_avisos(&self) -> bool {
        !self.dados.dock_sem_avisos
    }
    pub fn mudaram_avisos(&mut self) -> Result<()> {
        self.atualizar()
    }
    /// Os avisos por ler de um programa. O desenho que ele mandou já fica pronto para pintar.
    fn selo(&mut self, caminho: &str, janelas: &[&Janela]) -> Selo {
        if caminho.is_empty() {
            return Selo::Nenhum;
        }
        let s = avisos::selo(caminho, janelas.iter().map(|j| j.titulo.as_str()));
        let Selo::Desenho(serie) = s else { return s };
        let chave = format!("selo {caminho}");
        if self.fotos.get(&chave).is_none_or(|f| f.0 != serie) {
            let foto = avisos::imagem(serie).map(|c| Bitmap::new(c.w, c.h, c.pixels));
            self.fotos.insert(chave.clone(), (serie, foto));
        }
        // Se a imagem não veio, pelo menos o ponto
        if self.fotos.get(&chave).is_some_and(|f| f.1.is_some()) {
            s
        } else {
            Selo::Ponto
        }
    }
    /// A imagem de agora de um programa perto do relógio; sem ela, a do arquivo dele. Devolve se há alguma.
    fn fotografar(&mut self, tipo: &str) -> bool {
        let serie = self.leitor.l.apps.get(tipo).map_or(0, |a| a.serie);
        if self.fotos.get(tipo).is_none_or(|f| f.0 != serie) {
            let m = recepcao::procurar(tipo).filter(|m| m.icone != 0);
            let foto = m.and_then(|m| recepcao::imagem(m.icone)).map(|c| Bitmap::new(c.w, c.h, c.pixels));
            self.fotos.insert(tipo.to_string(), (serie, foto));
        }
        let tem = self.fotos.get(tipo).is_some_and(|f| f.1.is_some());
        tem || de_endereco(tipo).is_some_and(|e| self.icone(e.0))
    }
    /// Um dos programas perto do relógio mudou o ícone ou o que diz nele.
    pub fn mudou_app(&mut self) -> Result<()> {
        let tipos: Vec<String> = self.dados.dock_widgets.iter().map(|w| w.tipo.clone()).collect();
        for t in tipos.iter().filter(|t| de_endereco(t).is_some()) {
            self.leitor.ler_app(t);
        }
        if self.quem_sumiu() != self.sumidos {
            return self.arrumar(true); // ligou ou desligou: entra ou sai com a animação das peças
        }
        self.atualizar()
    }
    fn quem_sumiu(&self) -> Vec<String> {
        let tipos: Vec<String> = self.dados.dock_widgets.iter().map(|w| w.tipo.clone()).collect();
        recepcao::sumidos(&tipos)
    }
    /// O ícone já chegou? Se ninguém pediu ainda, pede.
    fn icone(&mut self, caminho: &str) -> bool {
        if let Some(i) = self.icones.get(caminho) {
            return i.is_some();
        }
        let precisa = 44.0 * AMPLIAR * self.k;
        let tamanho = [64, 96, 128, 256].into_iter().find(|t| *t as f32 >= precisa).unwrap_or(256);
        self.icones.insert(caminho.to_string(), None);
        let janela = self.janelas_de(caminho).first().map_or(0, |j| j.h);
        icones::pedir_com_janela(caminho.to_string(), tamanho, janela);
        false
    }
    fn caminho_de(&self, p: &Peca) -> Option<String> {
        match p {
            Peca::Fixado(i) => self.dados.dock_fixados.get(*i).map(|f| f.caminho.clone()),
            Peca::Aberto(i) => self.soltos(&self.dados).get(*i).cloned(),
            _ => None,
        }
    }
    /// Onde está o botão Iniciar, em pixels da tela.
    pub fn lugar_do_iniciar(&self) -> Option<[f32; 4]> {
        self.lugar_na_tela(&Peca::Iniciar)
    }
    fn lugar_na_tela(&self, qual: &Peca) -> Option<[f32; 4]> {
        if self.recolhido || !self.visivel {
            return None;
        }
        let v = self.vagas.iter().map(|v| &v.0).find(|v| v.peca == *qual)?;
        let (x, y) = self.lugar_de(v, &self.faixa);
        let lado = PECA * self.k;
        Some([self.canto.0 as f32 + x, self.canto.1 as f32 + y, lado, lado])
    }
    fn icone_de(&self, p: &Peca) -> Option<String> {
        match p {
            Peca::Loja(i) => self.da_loja().get(*i).map(|j| j.icone.clone()),
            _ => self.caminho_de(p),
        }
    }
    /// Onde fica o ícone da janela, em pixels da tela: (x, y, largura, altura).
    pub fn lugar_da_janela(&self, h: isize) -> Option<[f32; 4]> {
        if self.recolhido || !self.visivel {
            return None;
        }
        let v = self.vagas.iter().map(|v| &v.0).find(|v| self.janelas_da(&v.peca).iter().any(|j| j.h == h))?;
        let (x, y) = self.lugar_de(v, &self.faixa);
        let lado = PECA * self.k;
        Some([self.canto.0 as f32 + x, self.canto.1 as f32 + y, lado, lado])
    }
    /// Pinta o que mudou.
    fn atualizar(&mut self) -> Result<()> {
        self.atualizar_so(|_| true)
    }
    fn atualizar_so(&mut self, quais: impl Fn(&Peca) -> bool) -> Result<()> {
        self.pintar_soltos()?;
        if self.recolhido && self.itens.values().all(|i| i.pintado.is_some()) {
            return self.girar_discos(); // ninguém está vendo
        }
        let vagas: Vec<_> = self.vagas.iter().filter(|v| quais(&v.0.peca)).cloned().collect();
        for (v, chave) in vagas {
            let novo = self.conteudo(&v.peca, &chave);
            if self.itens.get(&chave).is_some_and(|i| i.pintado.as_ref() != Some(&novo)) {
                self.pintar(&v.peca, &chave, &novo)?;
                if let Some(i) = self.itens.get_mut(&chave) {
                    por_disco(&self.gfx, &i.desenho, &mut i.disco, &novo, &self.capa, self.k)?;
                    revelar(&i.desenho, i.pintado.as_ref(), &novo)?;
                    i.pintado = Some(novo);
                }
            }
        }
        self.girar_discos()
    }
    /// Só gira o que se vê.
    fn girar_discos(&mut self) -> Result<()> {
        let (girar, no_dock) = (self.girar, self.visivel && !self.recolhido);
        for d in self.itens.values_mut().filter_map(|i| i.disco.as_mut()) {
            d.girar(girar && no_dock)?;
        }
        for s in &mut self.na_tela {
            let visivel = s.visivel();
            if let Some(d) = &mut s.disco {
                d.girar(girar && visivel)?;
            }
        }
        Ok(())
    }
    fn pintar_soltos(&mut self) -> Result<()> {
        for n in 0..self.na_tela.len() {
            let s = &self.na_tela[n];
            if !s.visivel() && s.pintado.is_some() || s.qual >= self.dados.dock_widgets.len() {
                continue;
            }
            let (p, chave) = (Peca::Widget(s.qual), s.chave.clone());
            let novo = self.conteudo(&p, &chave);
            let s = &self.na_tela[n];
            if s.pintado.as_ref() != Some(&novo) {
                self.desenhar(&s.desenho, &p, &novo, s.k)?;
                let s = &mut self.na_tela[n];
                por_disco(&self.gfx, &s.desenho, &mut s.disco, &novo, &self.capa, s.k)?;
                revelar(&s.desenho, s.pintado.as_ref(), &novo)?;
                s.pintado = Some(novo);
            }
        }
        Ok(())
    }
    fn pintar(&self, p: &Peca, chave: &str, q: &Conteudo) -> Result<()> {
        let (i, c, k, lado) = (&self.itens[chave], &self.cores, self.k, self.forma.lado);
        if let (Conteudo::Separador, Some(risco)) = (q, &i.risco) {
            let (fino, longo) = (k.round().max(1.0), (40.0 * k).round());
            let (x, y) = if lado.em_pe() { (longo, fino) } else { (fino, longo) };
            risco.SetSize(Vector2 { X: x, Y: y })?;
            return risco.SetBrush(&self.gfx.compositor.CreateColorBrushWithColor(ui_color(c.texto.alpha(0.25)))?);
        }
        self.desenhar(&i.desenho, p, q, k)?;
        let (w, h) = (self.medida_de(q).0 * k, PECA * k);
        // Cresce a partir do lado da borda da tela
        let centro = match lado {
            Lado::Embaixo => v3(w / 2.0, h),
            Lado::Esquerda => v3(0.0, h / 2.0),
            Lado::Direita => v3(w, h / 2.0),
        };
        i.desenho.visual.SetCenterPoint(centro)?;
        i.pulo.SetSize(Vector2 { X: w, Y: h })?;
        i.pulo.SetCenterPoint(v3(w / 2.0, h))?;
        if let Some(g) = &i.grande {
            self.desenhar(g, p, q, k * AMPLIAR)?;
        }
        if let (Conteudo::App { janelas, chamando, .. } | Conteudo::Pasta { janelas, chamando, .. }, Some(pontos)) = (q, &i.pontos) {
            let em_pe = lado.em_pe();
            let (w, h) = if em_pe { (6.0, PECA) } else { (PECA, 6.0) };
            pontos.paint(w, h, k, |t| ladrilho::pontos(t, c, *janelas, *chamando, em_pe))?;
            let longe = (ICONES - PONTOS) * k; // do ícone até o começo dos pontos
            let (x, y) = match lado {
                Lado::Embaixo => (0.0, PECA * k + longe - 6.0 * k),
                Lado::Esquerda => (-longe, 0.0),
                Lado::Direita => (PECA * k + longe - 6.0 * k, 0.0),
            };
            pontos.visual.SetOffset(v3(x.round(), y.round()))?;
        }
        Ok(())
    }
    fn medida_de(&self, q: &Conteudo) -> (f32, f32) {
        match q {
            Conteudo::Widget { medida, .. } => *medida,
            _ => (PECA, PECA),
        }
    }
    fn desenhar(&self, em: &Layer, p: &Peca, q: &Conteudo, escala: f32) -> Result<()> {
        let c = &self.cores;
        let (w, h) = self.medida_de(q);
        em.paint(w, h, escala, |t| match q {
            Conteudo::Separador => {}
            Conteudo::Iniciar => ladrilho::iniciar(t, c),
            Conteudo::Bandeja => ladrilho::bandeja(t, c),
            Conteudo::Pasta { itens, recebendo, selo, .. } => {
                let um = |(c, tem, glifo): &(String, bool, char)| {
                    let icone = if *tem { self.icones.get(c).cloned().flatten() } else { None };
                    (icone, *glifo)
                };
                ladrilho::pasta(t, c, &itens.iter().map(um).collect::<Vec<_>>(), *recebendo);
                ladrilho::selo(t, *selo, None)
            }
            Conteudo::App {
                glifo,
                com_icone,
                selo,
                andamento,
                ..
            } => {
                let caminho = if *com_icone { self.icone_de(p) } else { None };
                let icone = caminho.and_then(|c| self.icones.get(&c)?.clone());
                ladrilho::app(t, c, icone.as_deref(), *glifo, self.dados.dock_icones_de_vidro);
                let foto = self.icone_de(p).and_then(|c| self.fotos.get(&format!("selo {c}"))?.1.clone());
                if let Some(a) = andamento {
                    ladrilho::andamento(t, c, *a);
                }
                ladrilho::selo(t, *selo, foto.as_deref());
            }
            Conteudo::Widget {
                quadro, sobre, visual, pilha, ..
            } => {
                let tipo = match p {
                    Peca::Widget(i) => self.dados.dock_widgets[*i].tipo.as_str(),
                    _ => "",
                };
                let foto = self.fotos.get(tipo).and_then(|f| f.1.clone());
                let foto = foto.or_else(|| self.icones.get(de_endereco(tipo)?.0)?.clone());
                let proprias = cores_do_widget(c, visual);
                let solto = matches!(p, Peca::Widget(i) if self.dados.dock_widgets[*i].solto());
                // Solto na tela, a cor já está no vidro
                let fundo = proprias.map(|p| if solto { p.1.alpha(0.0) } else { p.1 });
                let c = proprias.map_or(*c, |p| p.0);
                ladrilho::widget(t, &c, quadro, *sobre, foto.as_deref(), fundo, *pilha)
            }
        })
    }

    // ---------------------------------------------------------------- mouse

    /// A peça num ponto da janela, e o ponto dentro dela.
    fn peca_em(&self, x: i32, y: i32) -> Option<(&Vaga, &String, (f32, f32))> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        let (u, d) = self.faixa.ponto(x, y);
        if !(0.0..=RESERVA).contains(&d) {
            return None;
        }
        let (v, chave) = self
            .vagas
            .iter()
            .find(|(v, _)| v.peca != Peca::Separador && u >= v.inicio - 3.0 && u < v.inicio + v.tamanho + 3.0)?;
        let r = self.faixa.lugar(v.inicio, v.tamanho, ICONES, PECA);
        Some((v, chave, (x - r.x, y - r.y)))
    }
    fn botao_em(&self, v: &Vaga, (x, y): (f32, f32)) -> Option<Botao> {
        let Peca::Widget(i) = v.peca else { return None };
        self.botao_do_widget(i, (x, y))
    }
    fn botao_do_widget(&self, i: usize, (x, y): (f32, f32)) -> Option<Botao> {
        let w = self.dados.dock_widgets.get(i)?;
        quadro(&w.tipo, self.tamanho_de(w), &self.leitor.l).botao_em(x, y)
    }

    /// Troca a peça que está embaixo do mouse: ela cresce e mostra o nome.
    fn passar(&mut self, nova: Option<(String, Option<Botao>)>) -> Result<()> {
        if self.sobre == nova {
            return Ok(());
        }
        let antes = std::mem::replace(&mut self.sobre, nova.clone());
        let (velha, atual) = (antes.map(|s| s.0), nova.map(|s| s.0));
        if velha != atual {
            if let Some(v) = &velha {
                self.crescer(v, false)?;
            }
            if let Some(a) = &atual {
                self.crescer(a, true)?;
            }
            self.acompanhar(atual.as_deref())?;
            match atual.as_deref().filter(|c| self.tem_janelas(c)) {
                Some(c) => {
                    self.perguntar_som(c);
                    self.desligar(PREVIA_FECHAR);
                    // Com uma prévia já aberta, a do vizinho vem na hora
                    self.alarme(PREVIA_ABRIR, if self.previa.is_some() { 60 } else { 420 });
                }
                None => {
                    self.desligar(PREVIA_ABRIR);
                    if self.previa.is_some() {
                        self.alarme(PREVIA_FECHAR, 260); // dá tempo de levar o mouse até ela
                    }
                }
            }
            self.nomear(atual.as_deref())?;
        }
        self.atualizar()
    }
    // ---------------------------------------------------------------- prévia das janelas

    fn janelas_da(&self, p: &Peca) -> Vec<&Janela> {
        match p {
            Peca::Loja(i) => self.da_loja().get(*i).copied().into_iter().collect(),
            Peca::Fixado(i) if self.dados.dock_fixados.get(*i).is_some_and(|f| f.e_pasta()) => {
                self.dados.dock_fixados[*i].itens.iter().flat_map(|f| self.janelas_de(&f.caminho)).collect()
            }
            _ => self.caminho_de(p).map(|c| self.janelas_de(&c)).unwrap_or_default(),
        }
    }
    fn tem_janelas(&self, chave: &str) -> bool {
        self.vaga(chave).is_some_and(|v| !self.janelas_da(&v.peca).is_empty())
    }
    fn fechar_previa(&mut self) {
        self.desligar(PREVIA_ABRIR);
        self.desligar(PREVIA_FECHAR);
        (self.previa, self.som) = (None, None);
    }
    /// Já fica sabendo do volume enquanto a prévia não abre.
    fn perguntar_som(&mut self, chave: &str) {
        if self.som.as_ref().is_none_or(|s| s.0 != chave) {
            let caminho = self.vaga(chave).and_then(|v| self.caminho_de(&v.peca));
            self.som = caminho.map(|c| (chave.to_string(), SomDoApp::novo(c), None));
        }
    }
    fn abrir_previa(&mut self, chave: &str) -> Result<()> {
        let Some(v) = self.vaga(chave) else { return Ok(()) };
        let meio = v.meio();
        let janelas = self.janelas_da(&v.peca);
        if janelas.is_empty() || !self.visivel || self.recolhido {
            self.fechar_previa();
            return Ok(());
        }
        let (k, em_pe) = (self.k, self.forma.lado.em_pe());
        let borda = if em_pe { self.faixa.h } else { self.faixa.w };
        let ((w, h), lugares) = previas(janelas.len(), em_pe, borda - 16.0);
        let som = self.som.as_ref().filter(|s| s.0 == chave).and_then(|s| s.2);
        let h = h + if som.is_some() { SOM_DA_PREVIA } else { 0.0 };
        let mostra = Mostra {
            som,
            chave: chave.to_string(),
            // Na ordem em que foram abertas: a ordem do Windows muda a cada clique
            janelas: em_ordem(janelas).into_iter().zip(lugares).map(|(j, r)| (j.h, j.titulo.clone(), r)).collect(),
        };
        if let Some(p) = &mut self.previa {
            if p.atualizar(&mostra)? {
                return Ok(());
            }
        }
        let (comprimento, espessura) = if em_pe { (h, w) } else { (w, h) };
        let livre = borda - comprimento - 8.0;
        let u = (self.faixa.inicio + meio - comprimento / 2.0).clamp(8.0, livre.max(8.0)) - self.faixa.inicio;
        let r = self.faixa.lugar(u, comprimento, RESERVA + 8.0, espessura);
        let canto = (self.canto.0 + (r.x * k) as i32, self.canto.1 + (r.y * k) as i32);
        self.previa = None;
        self.previa = Some(Previa::nova(&self.gfx, canto, (w, h), k, self.cores, self.transparente, mostra)?);
        self.nomear(None) // a prévia já diz o nome
    }
    pub fn na_previa(&mut self, e: NaPrevia) -> Result<()> {
        if let NaPrevia::Som(caminho, volume) = e {
            let Some(chave) = self.som.as_ref().map(|s| s.0.clone()) else { return Ok(()) };
            // Pode ser a resposta de outro, de quando o mouse passou por ele
            let e_dele = self.vaga(&chave).and_then(|v| self.caminho_de(&v.peca)).is_some_and(|c| igual(&c, &caminho));
            if let Some(s) = self.som.as_mut().filter(|_| e_dele) {
                s.2 = Some(volume);
            }
            let aberta = self.previa.as_ref().is_some_and(|p| p.mostra.chave == chave);
            return if aberta && e_dele { self.abrir_previa(&chave) } else { Ok(()) };
        }
        let Some(p) = &mut self.previa else { return Ok(()) };
        if let Some(novo) = p.no_som(&e) {
            let Some(novo) = novo else { return Ok(()) };
            let antes = p.mostra.som;
            p.mudar_som(novo)?;
            if let Some(s) = &mut self.som {
                s.2 = Some(novo);
                if antes.is_none_or(|a| a.1 != novo.1) {
                    s.1.pedir(Pedido::Mudo(novo.1));
                }
                if antes.is_none_or(|a| a.0 != novo.0) {
                    s.1.pedir(Pedido::Nivel(novo.0));
                }
            }
            self.desligar(PREVIA_FECHAR);
            return Ok(());
        }
        match e {
            NaPrevia::Roda(_) | NaPrevia::Som(..) => {}
            NaPrevia::Apertou(x, y) => p.apertar(x, y),
            NaPrevia::MouseMexeu(..) | NaPrevia::MouseSaiu if levar::levando() => {}
            NaPrevia::MouseMexeu(x, y) => {
                if let Some(puxada) = p.puxou(Some((x, y))) {
                    levar::levar(puxada);
                    // A imagem sai de cima da miniatura, e só depois a prévia some
                    self.alarme(PREVIA_FECHAR, 70);
                    return Ok(());
                }
                p.passar(Some((x, y)))?;
                self.desligar(PREVIA_FECHAR);
            }
            NaPrevia::MouseSaiu => {
                if let Some(puxada) = p.puxou(None) {
                    levar::levar(puxada);
                    // A imagem sai de cima da miniatura, e só depois a prévia some
                    self.alarme(PREVIA_FECHAR, 70);
                    return Ok(());
                }
                p.passar(None)?;
                self.alarme(PREVIA_FECHAR, 260);
            }
            NaPrevia::Clicou(x, y) => match p.janela_em(x, y) {
                Some((h, true)) => abertas::fechar(h), // a prévia se refaz quando a janela sair
                Some((h, false)) => {
                    self.fechar_previa();
                    abertas::ativar(h);
                }
                None => {}
            },
            NaPrevia::Fechar(x, y) => {
                if let Some((h, _)) = p.janela_em(x, y) {
                    abertas::fechar(h);
                }
            }
        }
        Ok(())
    }

    fn vaga(&self, chave: &str) -> Option<&Vaga> {
        self.vagas.iter().find(|v| v.1 == chave).map(|v| &v.0)
    }
    /// As vizinhas crescem um pouco junto, como numa onda.
    fn acompanhar(&mut self, chave: Option<&str>) -> Result<()> {
        let e_icone = |v: &(Vaga, String)| !matches!(v.0.peca, Peca::Widget(_) | Peca::Separador);
        let meio = chave.and_then(|c| self.vagas.iter().position(|v| v.1 == c)).filter(|i| e_icone(&self.vagas[*i]));
        let lados = |i: usize| [i.checked_sub(1), Some(i + 1)].into_iter().flatten();
        let novas: Vec<String> = meio
            .into_iter()
            .flat_map(lados)
            .filter_map(|i| self.vagas.get(i).filter(|v| e_icone(v)).map(|v| v.1.clone()))
            .collect();
        for v in std::mem::replace(&mut self.vizinhas, novas) {
            if !self.vizinhas.contains(&v) && Some(v.as_str()) != chave {
                if let Some(i) = self.itens.get(&v) {
                    zoom(&i.desenho.visual, None, 1.0, RAPIDO)?;
                }
            }
        }
        for v in &self.vizinhas {
            if let Some(i) = self.itens.get(v) {
                zoom(&i.desenho.visual, None, VIZINHA, RAPIDO)?;
            }
        }
        Ok(())
    }
    /// Cede sob o dedo, e volta com um balanço.
    fn apertar(&self, chave: &str, sim: bool) -> Result<()> {
        match self.itens.get(chave) {
            Some(i) if sim => scale(&i.pulo, None, 0.88, Some(Spring::new(40.0, 1.0)), Duration::ZERO),
            Some(i) => scale(&i.pulo, None, 1.0, Some(Spring::new(24.0, 0.45)), Duration::ZERO),
            None => Ok(()),
        }
    }
    fn crescer(&mut self, chave: &str, sim: bool) -> Result<()> {
        let Some(peca) = self.vaga(chave).map(|v| v.peca.clone()) else {
            return Ok(());
        };
        if matches!(peca, Peca::Widget(_) | Peca::Separador) {
            return Ok(());
        }
        if sim && self.itens.get(chave).is_some_and(|i| i.grande.is_none()) {
            let g = self.gfx.layer()?;
            if let Some(q) = self.itens[chave].pintado.clone() {
                self.desenhar(&g, &peca, &q, self.k * AMPLIAR)?;
            }
            // Mesmo ponto fixo do desenho pequeno, no tamanho dele
            let c = self.itens[chave].desenho.visual.CenterPoint()?;
            g.visual.SetCenterPoint(v3(c.X * AMPLIAR, c.Y * AMPLIAR))?;
            g.visual.SetOffset(v3(c.X - c.X * AMPLIAR, c.Y - c.Y * AMPLIAR))?;
            g.visual.SetScale(Vector3 {
                X: 1.0 / AMPLIAR,
                Y: 1.0 / AMPLIAR,
                Z: 1.0,
            })?;
            if let Some(i) = self.itens.get_mut(chave) {
                i.pulo.Children()?.InsertAtTop(&g.visual)?;
                i.grande = Some(g);
            }
        }
        let Some(i) = self.itens.get(chave) else { return Ok(()) };
        if sim {
            self.por_cima(&i.caixa)?;
        }
        i.desenho.visual.SetIsVisible(!sim)?;
        zoom(&i.desenho.visual, None, if sim { AMPLIAR } else { 1.0 }, RAPIDO)?;
        if let Some(g) = &i.grande {
            g.visual.SetIsVisible(sim)?;
            zoom(&g.visual, None, if sim { 1.0 } else { 1.0 / AMPLIAR }, RAPIDO)?;
        }
        Ok(())
    }
    fn por_cima(&self, v: &ContainerVisual) -> Result<()> {
        let irmaos = self.fundo.Children()?;
        irmaos.Remove(v)?;
        irmaos.InsertAtTop(v)
    }
    /// O nome da peça, do lado de dentro da tela.
    fn nomear(&self, chave: Option<&str>) -> Result<()> {
        let alvo = chave.and_then(|c| self.vaga(c)).map(|v| (v, self.nome_de(&v.peca)));
        let Some((v, nome)) = alvo.filter(|a| !a.1.is_empty()) else {
            self.nomeada.set(false);
            return fade(&self.etiqueta.visual, None, 0.0, Duration::from_millis(90), Duration::ZERO);
        };
        let w = (self.gfx.shared.measure(&nome, 12.5, 500, None).0.ceil() + 20.0).min(270.0);
        self.etiqueta.paint(w, 26.0, self.k, |p| ladrilho::etiqueta(p, &self.cores, &nome))?;
        let em_pe = self.forma.lado.em_pe();
        let (comprimento, espessura) = if em_pe { (26.0, w) } else { (w, 26.0) };
        let r = self.faixa.lugar(v.meio() - comprimento / 2.0, comprimento, RESERVA + 14.0, espessura);
        let limite = (self.faixa.w - w - 4.0).max(4.0);
        let x = r.x.clamp(4.0, limite);
        // De um ícone para o outro o nome desliza; do nada, aparece no lugar
        let desliza = self.nomeada.replace(true);
        glide(
            &self.etiqueta.visual,
            (x * self.k).round(),
            (r.y * self.k).round(),
            desliza.then_some(Spring::new(30.0, 0.9)),
        )?;
        fade(&self.etiqueta.visual, None, 1.0, Duration::from_millis(110), Duration::ZERO)
    }
    fn nome_de(&self, p: &Peca) -> String {
        match p {
            Peca::Separador => String::new(),
            Peca::Iniciar => "Iniciar".into(),
            Peca::Bandeja => "Programas minimizados".into(),
            Peca::Widget(i) => {
                let tipo = &self.dados.dock_widgets[*i].tipo;
                match self.leitor.l.apps.get(tipo) {
                    Some(a) if a.aberto => a.dica.clone(),
                    Some(a) => format!("{} (fechado)", a.nome),
                    None if tipo == "internet" => self.leitor.l.internet.frase(),
                    None => nome_do_widget(tipo).unwrap_or_default().into(),
                }
            }
            Peca::Loja(i) => self.da_loja()[*i].titulo.clone(),
            Peca::Fixado(_) | Peca::Aberto(_) => {
                let caminho = self.caminho_de(p).unwrap_or_default();
                let nome = match p {
                    Peca::Fixado(i) if !self.dados.dock_fixados[*i].nome.is_empty() => self.dados.dock_fixados[*i].como_se_chama(),
                    _ => programas::nome_do_arquivo(&caminho),
                };
                match self.janelas_de(&caminho).len() {
                    0 | 1 => nome,
                    n => format!("{nome} ({n} janelas)"),
                }
            }
        }
    }

    pub fn tratar(&mut self, e: NoDock) -> Result<()> {
        match e {
            NoDock::MouseMexeu(x, y) => {
                if self.recolhido {
                    if melhor_nao_aparecer(self.tela.area) {
                        return Ok(());
                    }
                    return self.recolher(false);
                }
                if self.tirar_janela(x, y) {
                    return Ok(());
                }
                if self.arrasto.is_some() {
                    return self.arrastar();
                }
                if self.aperto.as_ref().is_some_and(|a| self.puxou(a, x, y)) && self.comecar_arrasto()? {
                    return self.arrastar();
                }
                let nova = self.peca_em(x, y).map(|(v, c, p)| (c.clone(), self.botao_em(v, p)));
                self.passar(nova)?;
            }
            NoDock::MouseSaiu if self.arrasto.is_none() => self.passar(None)?,
            NoDock::MouseSaiu => {}
            NoDock::Apertou(x, y) => {
                self.aperto = self.peca_em(x, y).map(|(_, c, _)| Aperto { chave: c.clone(), x, y });
                if let Some(a) = &self.aperto {
                    self.apertar(&a.chave, true)?;
                }
            }
            NoDock::Soltou(x, y) => {
                let aperto = self.aperto.take();
                if let Some(a) = &aperto {
                    self.apertar(&a.chave, false)?;
                }
                if self.arrasto.is_some() {
                    return self.soltar();
                }
                let alvo = self.peca_em(x, y).map(|(v, c, p)| (v.peca.clone(), c.clone(), self.botao_em(v, p)));
                if let Some((peca, chave, botao)) = alvo.filter(|a| aperto.is_some_and(|p| p.chave == a.1)) {
                    self.clicar(&peca, &chave, botao)?;
                }
            }
            NoDock::Cancelou => {
                if let Some(a) = self.aperto.take() {
                    self.apertar(&a.chave, false)?;
                }
                self.desistir()?;
            }
            NoDock::Duplo(x, y) => {
                let tipo = match self.peca_em(x, y).map(|a| &a.0.peca) {
                    Some(Peca::Widget(i)) => self.dados.dock_widgets[*i].tipo.clone(),
                    _ => String::new(),
                };
                if !matches!(tipo.as_str(), "pomodoro" | "cronometro") {
                    return self.tratar(NoDock::Apertou(x, y)); // nos outros, são dois cliques rápidos
                }
                self.aperto = None; // soltar agora não conta como outro clique
                self.leitor.zerar(&tipo);
                self.atualizar()?;
                self.agendar();
            }
            NoDock::Meio(x, y) => {
                if let Some((v, chave, _)) = self.peca_em(x, y) {
                    let (peca, chave) = (v.peca.clone(), chave.clone());
                    self.abrir(&peca, &chave)?;
                }
            }
            NoDock::Roda(x, y, quanto) => match self.peca_em(x, y).map(|a| (&a.0.peca, a.1.clone())) {
                Some((Peca::Widget(i), _)) => {
                    let i = *i;
                    if !self.dados.dock_widgets[i].outros.is_empty() {
                        return self.virar(i, quanto < 0);
                    }
                    if self.dados.dock_widgets[i].tipo == "volume" {
                        som::mudar(quanto as f32 / 120.0 * 0.04);
                    }
                }
                Some((Peca::Fixado(_) | Peca::Aberto(_) | Peca::Loja(_), chave)) => self.volume_do_app(&chave, quanto)?,
                _ => {}
            },
            NoDock::Menu(x, y) => {
                let alvo = self.peca_em(x, y).map(|(v, c, _)| (v.peca.clone(), c.clone()));
                self.passar(None)?;
                self.fechar_previa();
                self.menu(alvo)?;
            }
            NoDock::Alarme(SAIRAM) => {
                self.desligar(SAIRAM);
                let pecas = self.fundo.Children()?;
                for (_, i) in self.saindo.extract_if(.., |s| s.0.elapsed() > Duration::from_millis(200)) {
                    pecas.Remove(&i.caixa)?;
                }
                if !self.saindo.is_empty() {
                    self.alarme(SAIRAM, 200);
                }
            }
            NoDock::Alarme(RELOGIO) => {
                // Os escondidos não são lidos, menos os que contam o tempo
                let mut quais = self.a_mostra();
                quais.extend(self.sempre());
                self.leitor.ler(&quais, false);
                // Só o que depende da hora: os ícones dos programas têm os avisos deles
                self.atualizar_so(|p| matches!(p, Peca::Widget(_)))?;
                self.agendar();
            }
            NoDock::Alarme(id @ (JANELAS | CONFERIR)) => {
                self.desligar(id);
                if id == JANELAS {
                    self.marcada = false;
                    self.alarme(CONFERIR, 1200); // algumas janelas só ganham nome um pouco depois
                }
                self.conferir_janelas()?;
            }
            NoDock::Alarme(RECOLHER) => self.conferir_mouse()?,
            NoDock::Alarme(PREVIA_ABRIR) => {
                self.desligar(PREVIA_ABRIR);
                let chave = self.sobre.as_ref().map(|s| s.0.clone());
                if let Some(chave) = chave.filter(|_| self.arrasto.is_none()) {
                    self.abrir_previa(&chave)?;
                }
            }
            NoDock::Alarme(PREVIA_FECHAR) => self.fechar_previa(),
            NoDock::Alarme(JUNTAR) => {
                self.desligar(JUNTAR);
                self.parou()?;
            }
            NoDock::Alarme(_) => {}
            NoDock::Lugar if self.forma.oculto => {}
            NoDock::Lugar => self.posicionar()?,
            NoDock::Registrar => {
                self.sem_barra.vigiar();
                self.registrar()?;
            }
            NoDock::Janelas => {
                if !std::mem::replace(&mut self.marcada, true) {
                    self.alarme(JANELAS, 120); // junta os avisos que chegam em bando
                }
            }
            NoDock::Chamou(h) => {
                if abertas::da_frente() != h && self.chamando.insert(h) {
                    self.atualizar()?;
                    let caminho = self.janelas.iter().find(|j| j.h == h).map(|j| j.caminho.clone());
                    let peca = self
                        .vagas
                        .iter()
                        .find(|v| caminho.is_some() && self.caminho_de(&v.0.peca).is_some_and(|c| igual(&c, caminho.as_deref().unwrap_or_default())));
                    if let Some(chave) = peca.map(|v| v.1.clone()) {
                        self.pular(&chave)?;
                    }
                }
            }
            NoDock::Arrastando(sim) => {
                if sim && self.recolhido && melhor_nao_aparecer(self.tela.area) {
                    return Ok(());
                }
                self.recebendo = sim;
                self.recolher(false)?;
                self.vestir()?;
                if !sim {
                    self.passar(None)?;
                }
            }
            NoDock::ArrastandoEm(x, y) if self.recebendo && !self.recolhido => {
                let (x, y) = (x - self.canto.0, y - self.canto.1);
                let nova = self.app_que_recebe(x, y).map(|a| (a.0, None));
                self.passar(nova)?; // ele cresce e diz o nome
            }
            NoDock::ArrastandoEm(..) => {}
            NoDock::Soltaram(itens, x, y) => {
                let onde = (x - self.canto.0, y - self.canto.1);
                let documentos = !itens.is_empty()
                    && itens
                        .iter()
                        .all(|i| nucleo::dock::e_documento(&i.caminho) && std::path::Path::new(&i.caminho).is_file());
                match self.app_que_recebe(onde.0, onde.1).filter(|_| documentos) {
                    Some((chave, caminho, argumentos)) => {
                        self.pular(&chave)?;
                        util::abrir_com(caminho, argumentos, itens.into_iter().map(|i| i.caminho).collect());
                    }
                    None => self.fixar(itens, onde)?,
                }
            }
            NoDock::Lixeira(n) => {
                self.leitor.l.lixeira = n;
                self.atualizar()?;
            }
            NoDock::Clima(cidade, c) => {
                self.leitor.clima(&cidade, c);
                self.atualizar()?;
            }
            NoDock::Ofertas(o) => {
                self.leitor.chegaram_ofertas(o);
                self.atualizar()?;
            }
            NoDock::Foto(arquivo, c) => {
                self.serie_da_foto += 1;
                let b = Bitmap::new(c.w, c.h, c.pixels);
                self.fotos.insert("fotos".into(), (self.serie_da_foto, Some(b)));
                self.leitor.fotos.1 = arquivo;
                self.leitor.l.foto = Some(self.serie_da_foto);
                self.atualizar()?;
            }
            NoDock::Ar(e) => {
                self.leitor.l.ar = e;
                self.atualizar()?;
            }
            NoDock::Solto(h, e) => self.no_solto(h, e)?,
        }
        Ok(())
    }
    /// Mostra outro widget da pilha. Uma girada forte da roda chega em pedaços: um por vez.
    fn virar(&mut self, i: usize, frente: bool) -> Result<()> {
        if self.virou.is_some_and(|v| v.elapsed() < Duration::from_millis(160)) {
            return Ok(());
        }
        self.virou = Some(Instant::now());
        self.passar(None)?;
        self.mudar(|d| {
            if let Some(w) = d.dock_widgets.get_mut(i) {
                w.girar(frente);
            }
        })
    }
    /// O mouse num widget solto.
    fn no_solto(&mut self, h: isize, e: NoSolto) -> Result<()> {
        // Um deles está na mão: a janela é a dele, e o resto é com o arrasto
        if self.arrasto.is_some() {
            return match e {
                NoSolto::MouseMexeu(..) => self.arrastar(),
                NoSolto::Soltou(..) => self.soltar(),
                NoSolto::Cancelou => self.desistir(),
                _ => Ok(()),
            };
        }
        let Some(n) = self.na_tela.iter().position(|s| s.janela.0 as isize == h) else {
            return Ok(());
        };
        let s = &self.na_tela[n];
        let (i, k, chave) = (s.qual, s.k, s.chave.clone());
        let Some(tipo) = self.dados.dock_widgets.get(i).map(|w| w.tipo.clone()) else {
            return Ok(());
        };
        let botao = |x: i32, y: i32| self.botao_do_widget(i, (x as f32 / k - borda_do_solto(&tipo), y as f32 / k - borda_do_solto(&tipo)));
        match e {
            NoSolto::MouseMexeu(x, y) => {
                if !self.dados.modo_leve {
                    s.olhar(Some((x, y)))?;
                }
                if self
                    .aperto
                    .as_ref()
                    .is_some_and(|a| a.chave == chave && (x - a.x).abs().max((y - a.y).abs()) as f32 >= 6.0 * k)
                {
                    let a = self.aperto.take();
                    self.passar(None)?;
                    let s = self.na_tela.remove(n);
                    s.erguer(true)?;
                    self.arrasto = Some(Arrasto {
                        chave,
                        peca: Peca::Widget(i),
                        origem: (0.0, 0.0),
                        inicio: (0, 0),
                        novo: self.dados.clone(),
                        pega: a.map_or((0, 0), |a| (a.x, a.y)),
                        solto: Some(s),
                        fora: true,
                        junto: None,
                    });
                    return self.arrastar();
                }
                let nova = Some((chave, botao(x, y)));
                self.passar(nova)
            }
            NoSolto::MouseSaiu => {
                s.olhar(None)?;
                self.passar(None)
            }
            NoSolto::Apertou(x, y) => {
                self.aperto = Some(Aperto { chave, x, y });
                Ok(())
            }
            NoSolto::Soltou(x, y) => {
                let botao = botao(x, y);
                match self.aperto.take().filter(|a| a.chave == chave) {
                    Some(_) => self.clicar_widget(&tipo, &chave, botao),
                    None => Ok(()),
                }
            }
            NoSolto::Cancelou => {
                self.aperto = None;
                Ok(())
            }
            NoSolto::Duplo(x, y) => {
                if !matches!(tipo.as_str(), "pomodoro" | "cronometro") {
                    return self.no_solto(h, NoSolto::Apertou(x, y));
                }
                self.aperto = None;
                self.leitor.zerar(&tipo);
                self.atualizar()?;
                self.agendar();
                Ok(())
            }
            NoSolto::Menu => {
                self.passar(None)?;
                self.menu_do_widget(i)
            }
            NoSolto::Roda(quanto) => {
                if !self.dados.dock_widgets[i].outros.is_empty() {
                    return self.virar(i, quanto < 0);
                }
                if tipo == "volume" {
                    som::mudar(quanto as f32 / 120.0 * 0.04);
                }
                Ok(())
            }
            NoSolto::Tela => {
                self.arrumar_soltos()?;
                self.atualizar()
            }
        }
    }
    pub fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        // Só um dos dois fica na memória: o ícone ou o desenho de vidro
        let de_vidro = self.dados.dock_icones_de_vidro && self.icones.contains_key(caminho);
        let imagem = &match imagem {
            Some(b) if de_vidro => {
                let t = self.cores.texto;
                let tinta = [t.r, t.g, t.b].map(|v| (v * 255.0 + 0.5) as u8);
                let pixels = nucleo::vidro::desenho(&b.bgra, b.w as usize, b.h as usize, tinta.into());
                Some(Bitmap::new(b.w, b.h, pixels))
            }
            outra => outra.clone(),
        };
        match self.icones.get_mut(caminho) {
            Some(i) if icones::melhor(imagem, i) => {
                *i = imagem.clone();
                self.atualizar()
            }
            _ => Ok(()),
        }
    }
    pub fn musica(&mut self, m: Option<(String, String, bool)>, capa: Option<Rc<Bitmap>>, girar: bool) -> Result<()> {
        let mesma = match (&capa, &self.capa) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !mesma {
            self.serie_da_capa += 1;
            self.leitor.l.capa = capa.as_ref().map(|_| self.serie_da_capa);
            self.capa = capa;
        }
        self.girar = girar;
        self.leitor.l.musica = m;
        self.atualizar()
    }
    pub fn volume(&mut self, v: Option<(f32, bool)>) -> Result<()> {
        self.leitor.l.volume = v;
        self.atualizar()
    }
    pub fn internet(&mut self, r: &Rede) -> Result<()> {
        if self.leitor.l.internet != *r {
            self.leitor.l.internet = r.clone();
            self.atualizar()?;
            self.agendar(); // com Wi-Fi, a força do sinal passa a ser acompanhada
        }
        Ok(())
    }
    /// Bateria, tarefas ou notas.
    pub fn reler(&mut self) -> Result<()> {
        self.leitor.anotacoes();
        self.leitor.l.bateria = crate::vigias::bateria();
        self.atualizar()
    }
    fn conferir_janelas(&mut self) -> Result<()> {
        self.sem_barra.esconder();
        let agora = abertas::listar();
        self.chamando.retain(|h| *h != abertas::da_frente() && agora.iter().any(|j| j.h == *h));
        // A ordem muda a cada clique e não interessa ao dock
        let resumo = |l: &[Janela]| {
            let mut r: Vec<_> = l.iter().map(|j| (j.h, j.caminho.clone())).collect();
            r.sort();
            r
        };
        let mudou = resumo(&agora) != resumo(&self.janelas);
        self.janelas = agora;
        if mudou {
            // Quem ficou sem ícone enquanto estava fechado pode ter um agora, na janela
            let janelas = &self.janelas;
            self.icones.retain(|c, i| i.is_some() || !janelas.iter().any(|j| igual(&j.caminho, c)));
            self.arrumar(true)?;
        } else {
            self.atualizar()?;
        }
        match self.previa.as_ref().map(|p| p.mostra.chave.clone()) {
            Some(chave) if self.vaga(&chave).is_some() => self.abrir_previa(&chave),
            Some(_) => {
                self.fechar_previa();
                Ok(())
            }
            None => Ok(()),
        }
    }

    // ---------------------------------------------------------------- arrastar para mudar a ordem

    fn longe(&self, a: &Aperto, x: i32, y: i32) -> f32 {
        (if self.forma.lado.em_pe() { y - a.y } else { x - a.x }).abs() as f32
    }
    /// Já andou o bastante para ser um arrasto? Os widgets também saem para longe da borda; os apps, só ao longo dela.
    fn puxou(&self, a: &Aperto, x: i32, y: i32) -> bool {
        let e_widget = self.vaga(&a.chave).is_some_and(|v| matches!(v.peca, Peca::Widget(_)));
        let andou = (x - a.x).abs().max((y - a.y).abs()) as f32;
        self.longe(a, x, y) >= 8.0 * self.k || (e_widget && andou >= 12.0 * self.k)
    }
    /// Um app puxado para longe do dock traz a janela dele: a minimizada, ou a que está mais à frente.
    fn tirar_janela(&mut self, x: i32, y: i32) -> bool {
        let d = self.faixa.ponto(x as f32 / self.k, y as f32 / self.k).1;
        if d < RESERVA * 1.7 || levar::levando() {
            return false;
        }
        let Some(v) = self.aperto.as_ref().and_then(|a| self.vaga(&a.chave)) else {
            return false;
        };
        let janelas = self.janelas_da(&v.peca);
        let Some(h) = abertas::minimizada_ou_primeira(janelas.iter().map(|j| j.h)) else {
            return false;
        };
        levar::levar(Puxada {
            janela: h,
            ao_lado: 0.5,
            de: None,
        });
        self.aperto = None;
        // Avisa por Cancelou, que devolve o ícone ao lugar
        let _ = unsafe { ReleaseCapture() };
        true
    }
    fn comecar_arrasto(&mut self) -> Result<bool> {
        let Some(a) = self.aperto.as_ref() else { return Ok(false) };
        let Some(v) = self.vaga(&a.chave).filter(|v| matches!(v.peca, Peca::Fixado(_) | Peca::Widget(_))) else {
            return Ok(false);
        };
        let origem = self.lugar_de(v, &self.faixa);
        let borda = BORDA_DO_SOLTO * self.k;
        let arrasto = Arrasto {
            chave: a.chave.clone(),
            peca: v.peca.clone(),
            origem,
            solto: None,
            fora: false,
            junto: None,
            pega: ((a.x as f32 - origem.0 + borda) as i32, (a.y as f32 - origem.1 + borda) as i32),
            inicio: (a.x, a.y),
            novo: self.dados.clone(),
        };
        self.passar(None)?;
        self.fechar_previa();
        if let Some(i) = self.itens.get(&arrasto.chave) {
            self.por_cima(&i.caixa)?;
            fade(&i.caixa, None, 0.88, Duration::from_millis(90), Duration::ZERO)?;
        }
        self.arrasto = Some(arrasto);
        Ok(true)
    }
    /// O ponto da janela do dock está em cima dele, ou quase?
    fn sobre_o_dock(&self, x: i32, y: i32) -> bool {
        let (u, d) = self.faixa.ponto(x as f32 / self.k, y as f32 / self.k);
        !self.recolhido && (-4.0..=RESERVA * 1.2).contains(&d) && (-30.0..=self.comprimento + 30.0).contains(&u)
    }
    /// Um widget na mão, fora do dock: anda com o mouse para qualquer lado e se encaixa quando chega perto de uma borda,
    /// do dock ou de outro widget. Devolve se está mesmo fora.
    fn levar_solto(&mut self, (mx, my): (i32, i32)) -> Result<bool> {
        let (x, y) = (mx - self.canto.0, my - self.canto.1);
        // Escondido, o dock aparece quando o widget chega na borda dele
        let (u, d) = self.faixa.ponto(x as f32 / self.k, y as f32 / self.k);
        let na_borda = (-4.0..=4.0).contains(&d) && (0.0..=self.comprimento).contains(&u);
        if self.recolhido && self.visivel && na_borda {
            self.recolher(false)?;
        }
        let fora = !self.sobre_o_dock(x, y);
        let Some(Peca::Widget(i)) = self.arrasto.as_ref().map(|a| a.peca.clone()) else {
            return Ok(false);
        };
        let Some(w) = self.dados.dock_widgets.get(i).cloned() else { return Ok(false) };
        let saindo = fora && self.arrasto.as_ref().is_some_and(|a| a.solto.is_none());
        if saindo {
            // Saiu do dock agora: ganha a janela dele, e a peça some de lá
            let mut s = Solto::novo(&self.gfx, format!("solto {}#0", w.raiz()), i, w.visual.clone(), &self.roupa(&w.visual, true)?)?;
            let k = self.tela.escala * self.dados.fator();
            let como_solto = WidgetDock {
                lado: Grupo::Solto.nome().into(),
                ..w.clone()
            };
            s.medir(self.medida_do_solto(&como_solto, k), k, borda_do_solto(&w.tipo), self.forma.raio)?;
            let q = {
                let com_icone = self.fotos.get(&w.tipo).is_some_and(|f| f.1.is_some());
                Conteudo::Widget {
                    quadro: Box::new(quadro(&w.tipo, self.tamanho_de(&como_solto), &self.leitor.l)),
                    medida: medidas_do_widget(&w.tipo, self.tamanho_de(&como_solto), false, true),
                    sobre: None,
                    com_icone,
                    visual: w.visual.clone(),
                    pilha: w.na_pilha(),
                }
            };
            self.desenhar(&s.desenho, &Peca::Widget(i), &q, k)?;
            por_disco(&self.gfx, &s.desenho, &mut s.disco, &q, &self.capa, k)?;
            s.pintado = Some(q);
            if let Some(a) = &mut self.arrasto {
                let (.., lw, lh) = s.lugar();
                a.pega = (a.pega.0.clamp(0, lw), a.pega.1.clamp(0, lh));
                a.solto = Some(s);
            }
        }
        let (tela, area) = tela_em((mx, my));
        let mut outros: Vec<Lugar> = self.na_tela.iter().map(|s| s.lugar()).collect();
        if self.visivel && !self.recolhido {
            let r = self.faixa.lugar(0.0, self.comprimento, MARGEM, ESPESSURA).scale(self.k);
            outros.push((
                self.canto.0 + r.x.round() as i32,
                self.canto.1 + r.y.round() as i32,
                r.w.round() as i32,
                r.h.round() as i32,
            ));
        }
        let Some(a) = &mut self.arrasto else { return Ok(false) };
        if let Some(s) = &mut a.solto {
            let (.., lw, lh) = s.lugar();
            let (x, y) = (mx - a.pega.0, my - a.pega.1);
            let medida = |v: f32| (v * s.k).round() as i32;
            let (x, y) = if fora {
                encaixar((x, y, lw, lh), [tela.area, area], &outros, medida(20.0), medida(MARGEM))
            } else {
                (x, y)
            };
            s.por(x, y);
            s.mostrar(true)?;
        }
        if saindo {
            if let Some(i) = self.itens.get(&a.chave) {
                fade(&i.caixa, None, 0.0, Duration::from_millis(90), Duration::ZERO)?;
            }
        }
        Ok(fora)
    }
    fn arrastar(&mut self) -> Result<()> {
        let na_tela = mouse();
        let (x, y) = (na_tela.0 - self.canto.0, na_tela.1 - self.canto.1);
        let e_widget = self.arrasto.as_ref().is_some_and(|a| matches!(a.peca, Peca::Widget(_)));
        let fora = e_widget && self.levar_solto(na_tela)?;
        if let Some(a) = &mut self.arrasto {
            a.fora = fora;
        }
        let Some(a) = &self.arrasto else { return Ok(()) };
        let em_pe = self.forma.lado.em_pe();
        let u = self.faixa.ponto(x as f32 / self.k, y as f32 / self.k).0;
        // Só anda ao longo do dock
        let (dx, dy) = if em_pe { (0, y - a.inicio.1) } else { (x - a.inicio.0, 0) };
        if let Some(i) = self.itens.get(&a.chave) {
            glide(&i.caixa, a.origem.0 + dx as f32, a.origem.1 + dy as f32, None)?;
        }
        if a.junto.as_ref().is_some_and(|j| self.esta_em(j, u, na_tela)) {
            return Ok(()); // continua em cima do mesmo: vai entrar nele
        }
        // Parado um instante em cima de outro, os dois apps podem virar uma pasta, e os dois widgets, uma pilha
        if matches!(a.peca, Peca::Fixado(_) | Peca::Widget(_)) {
            self.alarme(JUNTAR, PARADO);
        }
        self.apontar(None)?;
        let Some(a) = &self.arrasto else { return Ok(()) };
        // O destino sai das vagas de antes do arrasto, para não ficar tremendo enquanto as outras se mexem
        let mut novo = self.dados.clone();
        match a.peca {
            Peca::Fixado(de) => {
                let outros = self.vagas.iter().map(|v| &v.0).filter(|v| matches!(v.peca, Peca::Fixado(i) if i != de));
                mover(&mut novo.dock_fixados, de, posicao_em(outros, u));
            }
            Peca::Widget(de) if fora => novo.dock_widgets[de].lado = Grupo::Solto.nome().into(),
            Peca::Widget(de) => {
                let vagas: Vec<Vaga> = self.vagas.iter().map(|v| v.0.clone()).collect();
                let (grupo, posicao) = destino_do_widget(&vagas, &self.dados, de, u);
                soltar_widget(&mut novo.dock_widgets, de, grupo, posicao, &self.sumidos);
            }
            _ => {}
        }
        self.reservar(novo)
    }
    /// O mouse está em cima desta peça, no dock ou solta na tela?
    fn esta_em(&self, p: &Peca, u: f32, (mx, my): (i32, i32)) -> bool {
        match p {
            Peca::Widget(i) if self.dados.dock_widgets.get(*i).is_some_and(|w| w.solto()) => self.na_tela.iter().filter(|s| s.qual == *i && s.visivel()).any(|s| {
                let (x, y, w, h) = s.lugar();
                mx >= x && mx < x + w && my >= y && my < y + h
            }),
            _ => self.vagas.iter().any(|(v, _)| v.peca == *p && u_em(u, v)),
        }
    }
    fn faixa_para(&self, w: f32, h: f32, total: f32) -> Faixa {
        let f = Faixa::nova(self.forma.lado, w, h, total);
        if self.forma.colado {
            f.colada(total)
        } else {
            f
        }
    }
    /// Os outros abrem espaço, já como vão ficar.
    fn reservar(&mut self, novo: Dados) -> Result<()> {
        let Some(a) = &self.arrasto else { return Ok(()) };
        if novo != a.novo {
            let (vagas, total) = self.planejar(&novo);
            let faixa = self.faixa_para(self.faixa.w, self.faixa.h, total);
            for (v, chave) in vagas.iter().filter(|v| v.1 != a.chave) {
                if let Some(i) = self.itens.get(chave) {
                    let (x, y) = self.lugar_de(v, &faixa);
                    glide(&i.caixa, x, y, Some(MOLA))?;
                }
            }
            if let Some(a) = &mut self.arrasto {
                a.novo = novo;
            }
        }
        Ok(())
    }
    /// O mouse parou no meio do arrasto: se foi em cima de outro app, ele cresce para mostrar que vai receber.
    fn parou(&mut self) -> Result<()> {
        let (mx, my) = mouse();
        let (x, y) = ((mx - self.canto.0) as f32 / self.k, (my - self.canto.1) as f32 / self.k);
        let (u, d) = self.faixa.ponto(x, y);
        if let Some((Peca::Widget(de), fora)) = self.arrasto.as_ref().map(|a| (a.peca.clone(), a.fora)) {
            let l = &self.dados.dock_widgets;
            let serve = |j: &usize| *j != de && l[*j].solto() == fora && l[*j].empilhavel() && l[de].empilhavel();
            let alvo = (0..l.len()).filter(serve).map(Peca::Widget).find(|p| self.esta_em(p, u, (mx, my)));
            if alvo.is_some() {
                if !fora {
                    self.reservar(self.dados.clone())?;
                }
                self.apontar(alvo)?;
            }
            return Ok(());
        }
        let Some(Peca::Fixado(de)) = self.arrasto.as_ref().map(|a| a.peca.clone()) else {
            return Ok(());
        };
        if !(0.0..=RESERVA * 1.3).contains(&d) || self.dados.dock_fixados.get(de).is_none_or(|f| f.e_pasta()) {
            return Ok(());
        }
        let alvo = self.vagas.iter().find_map(|(v, _)| match v.peca {
            Peca::Fixado(j) if j != de && u_em(u, v) => Some(Peca::Fixado(j)),
            _ => None,
        });
        if alvo.is_some() {
            self.reservar(self.dados.clone())?; // cada um volta ao lugar, e o alvo fica embaixo do mouse
            self.apontar(alvo)?;
        }
        Ok(())
    }
    /// Troca o fixado que vai receber o que está na mão.
    fn apontar(&mut self, alvo: Option<Peca>) -> Result<()> {
        let Some(a) = &mut self.arrasto else { return Ok(()) };
        let antes = std::mem::replace(&mut a.junto, alvo.clone());
        if antes == alvo {
            return Ok(());
        }
        for (qual, tamanho) in [(antes, 1.0), (alvo, 1.22)] {
            if let Some(Peca::Widget(i)) = qual {
                if let Some(s) = self.na_tela.iter().find(|s| s.qual == i) {
                    s.erguer(tamanho > 1.0)?;
                    continue;
                }
            }
            let chave = self.vagas.iter().find(|v| qual.as_ref().is_some_and(|q| v.0.peca == *q)).map(|v| v.1.clone());
            if let Some(i) = chave.and_then(|c| self.itens.get(&c)) {
                scale(&i.pulo, None, tamanho, Some(Spring::new(26.0, 0.7)), Duration::ZERO)?;
            }
        }
        self.atualizar()
    }
    fn largar(&self, chave: &str) -> Result<()> {
        match self.itens.get(chave) {
            Some(i) => fade(&i.caixa, None, 1.0, Duration::from_millis(120), Duration::ZERO),
            None => Ok(()),
        }
    }
    /// O arrasto foi interrompido: tudo volta para onde estava.
    fn desistir(&mut self) -> Result<()> {
        self.desligar(JUNTAR);
        self.apontar(None)?;
        let Some(mut a) = self.arrasto.take() else { return Ok(()) };
        self.largar(&a.chave)?;
        if let Some(s) = a.solto.take_if(|s| s.chave == a.chave) {
            s.erguer(false)?;
            self.na_tela.push(s);
        }
        self.arrumar(true)?;
        self.agendar();
        Ok(())
    }
    fn soltar(&mut self) -> Result<()> {
        self.desligar(JUNTAR);
        let junto = self.arrasto.as_ref().and_then(|a| a.junto.clone());
        self.apontar(None)?;
        let Some(mut a) = self.arrasto.take() else { return Ok(()) };
        match (&a.peca, junto) {
            (Peca::Fixado(de), Some(Peca::Fixado(alvo))) => {
                a.novo = self.dados.clone();
                a.novo.juntar(*de, alvo);
            }
            (Peca::Widget(de), Some(Peca::Widget(alvo))) => {
                a.novo = self.dados.clone();
                empilhar(&mut a.novo.dock_widgets, *de, alvo);
                (a.solto, a.fora) = (None, false); // a janela dele some: agora está na do outro
            }
            _ => {}
        }
        if !a.fora {
            self.largar(&a.chave)?;
        }
        if let (Peca::Widget(i), Some(s)) = (&a.peca, a.solto.take()) {
            // Solto em cima do dock ele volta a ser uma peça de lá, e a janela dele some
            if let Some(w) = a.novo.dock_widgets.get_mut(*i).filter(|_| a.fora) {
                (w.x, w.y) = (s.lugar().0, s.lugar().1);
                if (w.x, w.y) == (0, 0) {
                    w.x = 1; // zero e zero é "sem lugar"
                }
                s.erguer(false)?;
                self.na_tela.push(s);
            }
        }
        if a.novo != self.dados {
            self.gravar(|d| (d.dock_fixados, d.dock_widgets) = (a.novo.dock_fixados.clone(), a.novo.dock_widgets.clone()));
            if a.novo.dock_widgets != self.dados.dock_widgets {
                self.largar(&a.chave)?; // não deu para gravar: a peça reaparece no dock
            }
        }
        self.arrumar(true)?;
        self.agendar();
        Ok(())
    }
    /// Muda a configuração no disco e aqui.
    fn gravar(&mut self, f: impl FnOnce(&mut Dados)) {
        if let Some(d) = util::mudar_config(f) {
            self.dados = d;
        }
    }
    fn mudar(&mut self, f: impl FnOnce(&mut Dados)) -> Result<()> {
        self.gravar(f);
        self.leitor.ler(&self.widgets(), false);
        self.arrumar(true)?;
        self.agendar();
        Ok(())
    }
    /// O que caiu no dock fica fixado onde caiu.
    /// O app bem embaixo deste ponto, que pode abrir o que for solto nele: o nome interno, o caminho e os argumentos.
    /// Na beirada, entre dois ícones, o que se solta é fixado.
    fn app_que_recebe(&self, x: i32, y: i32) -> Option<(String, String, String)> {
        let (v, chave, (px, py)) = self.peca_em(x, y)?;
        let no_meio = (8.0..=PECA - 8.0).contains(if self.forma.lado.em_pe() { &py } else { &px });
        if !matches!(v.peca, Peca::Fixado(_) | Peca::Aberto(_)) || self.pasta_em(&v.peca).is_some() || !no_meio {
            return None;
        }
        let argumentos = match v.peca {
            Peca::Fixado(i) => self.dados.dock_fixados.get(i)?.argumentos.clone(),
            _ => String::new(),
        };
        let caminho = self.caminho_de(&v.peca).filter(|c| nucleo::dock::e_programa(c))?;
        Some((chave.clone(), caminho, argumentos))
    }
    fn fixar(&mut self, itens: Vec<ItemDock>, (x, y): (i32, i32)) -> Result<()> {
        util::anotar(&format!("dock: soltaram {} item(ns)", itens.len()));
        let u = self.faixa.ponto(x as f32 / self.k, y as f32 / self.k).0;
        let fixados = self.vagas.iter().map(|v| &v.0).filter(|v| matches!(v.peca, Peca::Fixado(_)));
        let mut posicao = posicao_em(fixados, u);
        self.mudar(|d| {
            for i in itens.into_iter().filter(|i| !i.caminho.is_empty()) {
                if !d.dock_fixados.iter().any(|f| igual(&f.caminho, &i.caminho) && f.argumentos == i.argumentos) {
                    posicao = posicao.min(d.dock_fixados.len());
                    d.dock_fixados.insert(posicao, i);
                    posicao += 1;
                }
            }
        })
    }

    // ---------------------------------------------------------------- cliques

    fn pular(&self, chave: &str) -> Result<()> {
        match self.itens.get(chave) {
            Some(i) => hop(&i.pulo.cast::<Visual>()?, 13.0 * self.k, Duration::from_millis(520)),
            None => Ok(()),
        }
    }
    fn abrir(&mut self, p: &Peca, chave: &str) -> Result<()> {
        if self.pasta_em(p).is_some() {
            return self.clicar(p, chave, None);
        }
        let Some(caminho) = self.caminho_de(p) else { return Ok(()) };
        let argumentos = match p {
            Peca::Fixado(i) => self.dados.dock_fixados[*i].argumentos.clone(),
            _ => String::new(),
        };
        self.pular(chave)?;
        util::executar(&caminho, &argumentos, false);
        Ok(())
    }
    /// A pasta que esta peça é, pelo nome interno.
    fn pasta_em(&self, p: &Peca) -> Option<String> {
        let Peca::Fixado(i) = p else { return None };
        self.dados.dock_fixados.get(*i).filter(|f| f.e_pasta()).map(|f| f.caminho.clone())
    }
    /// A pasta de verdade que esta peça abre.
    fn do_disco(&self, p: &Peca) -> Option<String> {
        let Peca::Fixado(i) = p else { return None };
        let f = self.dados.dock_fixados.get(*i).filter(|f| !f.e_pasta() && f.argumentos.is_empty())?;
        let c = std::path::Path::new(&f.caminho);
        // Perguntar ao disco só pelo que pode ser uma pasta
        let pode = c.is_absolute() && !["exe", "lnk", "url"].iter().any(|e| c.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
        (pode && c.is_dir()).then(|| f.caminho.clone())
    }
    fn clicar(&mut self, p: &Peca, chave: &str, botao: Option<Botao>) -> Result<()> {
        if let (Some(pasta), Some(l)) = (self.pasta_em(p), self.lugar_na_tela(p)) {
            self.fechar_previa();
            enviar(Evento::AbrirPasta(pasta, l, self.forma.lado.em_pe()));
            return self.passar(None);
        }
        if let (Some(pasta), Some(l)) = (self.do_disco(p), self.lugar_na_tela(p)) {
            self.fechar_previa();
            enviar(Evento::AbrirArquivos(pasta, l, self.forma.lado.em_pe()));
            return self.passar(None);
        }
        match p {
            Peca::Separador => Ok(()),
            Peca::Bandeja => {
                if let Some(l) = self.lugar_na_tela(p) {
                    enviar(Evento::AbrirMinimizados(l));
                }
                Ok(())
            }
            Peca::Iniciar => {
                util::pedir(Comando::Iniciar);
                Ok(())
            }
            Peca::Widget(i) => {
                let tipo = self.dados.dock_widgets[*i].tipo.clone();
                self.clicar_widget(&tipo, chave, botao)
            }
            Peca::Loja(i) => {
                abertas::alternar(self.da_loja()[*i].h);
                self.fechar_previa();
                Ok(())
            }
            Peca::Fixado(_) | Peca::Aberto(_) => {
                self.janelas = abertas::listar();
                let caminho = self.caminho_de(p).unwrap_or_default();
                let abertas = self.janelas_de(&caminho);
                match abertas.as_slice() {
                    [] => self.abrir(p, chave),
                    [uma] => {
                        abertas::alternar(uma.h);
                        self.fechar_previa();
                        Ok(())
                    }
                    _ => match self.abrir_previa(chave) {
                        Ok(()) => Ok(()),
                        Err(_) => self.escolher_janela(p, chave, &caminho),
                    },
                }
            }
        }
    }
    /// Várias janelas do mesmo app e a prévia não abriu: mostra a lista.
    fn escolher_janela(&mut self, p: &Peca, chave: &str, caminho: &str) -> Result<()> {
        // O clique que fecha a lista também chega aqui; sem isto ela abriria de novo
        if self.fechou_lista.as_ref().is_some_and(|f| f.0 == chave && f.1.elapsed() < Duration::from_millis(300)) {
            return Ok(());
        }
        let frente = abertas::da_frente();
        let lista: Vec<(isize, String)> = self.janelas_de(caminho).iter().map(|j| (j.h, j.titulo.clone())).collect();
        let curto = |t: &str| {
            if t.chars().count() > 60 {
                t.chars().take(57).collect::<String>() + "..."
            } else {
                t.to_string()
            }
        };
        let mut itens: Vec<Item> = lista.iter().enumerate().map(|(i, (h, t))| Item::Texto(i + 10, curto(t), *h == frente)).collect();
        itens.extend([Item::Linha, Item::Opcao(1, "Abrir nova janela", true)]);
        self.passar(None)?;
        let escolha = menu(self.toque, mouse(), &itens, self.cores.claro);
        self.fechou_lista = Some((chave.to_string(), Instant::now()));
        match escolha {
            0 => {}
            1 => self.abrir(p, chave)?,
            n => abertas::ativar(lista[n - 10].0),
        }
        Ok(())
    }
    /// Onde está um widget, no dock ou solto, em pixels da tela.
    fn lugar_do_widget(&self, chave: &str) -> Option<[f32; 4]> {
        if let Some(s) = self.na_tela.iter().find(|s| s.chave == chave) {
            let (x, y, w, h) = s.lugar();
            return Some([x as f32, y as f32, w as f32, h as f32]);
        }
        let v = self.vaga(chave)?;
        let (x, y) = self.lugar_de(v, &self.faixa);
        let w = if self.forma.lado.em_pe() { PECA } else { v.tamanho };
        Some([self.canto.0 as f32 + x, self.canto.1 as f32 + y, w * self.k, PECA * self.k])
    }
    fn clicar_widget(&mut self, tipo: &str, chave: &str, botao: Option<Botao>) -> Result<()> {
        match tipo {
            "relogio" | "analogico" => {
                if let Some(l) = self.lugar_do_widget(chave) {
                    let solto = self.na_tela.iter().any(|s| s.chave == chave);
                    enviar(Evento::AbrirHorario(l, self.forma.lado.em_pe() && !solto));
                }
            }
            "tocando" => match botao {
                Some(Botao::Anterior) => midia::pedir(midia::Pedido::Anterior),
                Some(Botao::Tocar) => midia::pedir(midia::Pedido::TocarPausar),
                Some(Botao::Proxima) => midia::pedir(midia::Pedido::Proxima),
                None => {}
            },
            "pomodoro" => self.leitor.pomodoro(),
            "cronometro" => self.leitor.cronometro(),
            "volume" => som::alternar_mudo(),
            "desempenho" => self.leitor.alternar_desempenho(),
            "leve" => return self.mudar_leve(),
            "cpu" | "ram" | "sistema" => util::executar("taskmgr.exe", "", false),
            "internet" => util::executar(self.leitor.l.internet.onde_mexer(), "", false),
            "lixeira" => util::executar("shell:RecycleBinFolder", "", false),
            "escuro" => {
                self.leitor.l.escuro = !self.leitor.l.escuro;
                enviar(Evento::ModoEscuro);
            }
            "busca" => util::pedir(Comando::Pesquisar),
            "tarefas" => util::pedir(Comando::Tarefas),
            "notas" => util::pedir(Comando::Notas),
            "calendario" | "data" => util::pedir(Comando::Calendario),
            "tempo" => {
                crate::uso::gravar(); // o balão antigo lê do arquivo
                util::pedir(Comando::TempoDeTela);
            }
            "downloads" => util::pedir(Comando::Downloads),
            "capturas" => util::pedir(Comando::Capturas),
            "clima" => util::pedir(Comando::Clima),
            "gratis" => self.menu_das_ofertas(),
            "ar" => util::pedir(Comando::Ar),
            "fotos" if self.leitor.fotos.1.is_empty() => crate::fotos::escolher_pasta(),
            "fotos" => util::executar(&self.leitor.fotos.1, "", false),
            t => match (recepcao::procurar(t), de_endereco(t)) {
                (Some(m), _) => recepcao::abrir(m, mouse()),
                (None, Some((programa, _))) => util::executar(programa, "", false),
                _ => {}
            },
        }
        self.atualizar()?;
        self.agendar();
        Ok(())
    }
    /// Os jogos de graça e as promoções: escolher um abre a página dele na loja.
    fn menu_das_ofertas(&mut self) {
        let o = self.leitor.ofertas.clone();
        let mut itens = vec![Item::Opcao(0, "De graça na Epic", false)];
        let mut links = vec![];
        let mut por = |itens: &mut Vec<Item>, lista: &[Jogo]| {
            for j in lista {
                let nome: String = j.nome.chars().take(44).collect();
                itens.push(Item::Texto(10 + links.len(), format!("{nome}   {}", j.detalhe), false));
                links.push(j.link.clone());
            }
        };
        por(&mut itens, &o.gratis);
        if o.gratis.is_empty() {
            let recado = if self.leitor.l.gratis.is_some() { "Nenhum agora" } else { "Ainda procurando..." };
            itens.push(Item::Opcao(1, recado, false));
        }
        for (titulo, lista) in [("Os próximos", &o.logo), ("Promoções da Steam", &o.steam)] {
            if !lista.is_empty() {
                itens.extend([Item::Linha, Item::Opcao(0, titulo, false)]);
                por(&mut itens, lista);
            }
        }
        itens.extend([Item::Linha, Item::Opcao(2, "Abrir a página da Epic", true)]);
        match menu(self.toque, mouse(), &itens, self.cores.claro) {
            2 => util::executar(nucleo::gratis::EPIC, "", false),
            n => {
                if let Some(l) = n.checked_sub(10).and_then(|i| links.get(i)) {
                    util::executar(l, "", false);
                }
            }
        }
    }
    /// A rodinha em cima de um app mexe só no volume dele; a miniatura abre para mostrar.
    fn volume_do_app(&mut self, chave: &str, quanto: i32) -> Result<()> {
        self.perguntar_som(chave);
        // Ainda não se sabe, ou ele não está usando o som
        let Some((nivel, mudo)) = self.som.as_ref().and_then(|s| s.2) else { return Ok(()) };
        let novo = ((nivel + quanto as f32 / 120.0 * 0.05).clamp(0.0, 1.0), mudo && quanto < 0);
        if let Some(s) = &mut self.som {
            s.2 = Some(novo);
            s.1.pedir(Pedido::Nivel(novo.0));
            if novo.1 != mudo {
                s.1.pedir(Pedido::Mudo(novo.1));
            }
        }
        if !self.tem_janelas(chave) {
            return Ok(()); // tocando escondido: não há miniatura para mostrar
        }
        self.desligar(PREVIA_ABRIR);
        self.abrir_previa(chave)
    }
    fn mudar_leve(&mut self) -> Result<()> {
        self.gravar(|d| d.modo_leve = !d.modo_leve);
        self.leitor.l.leve = self.dados.modo_leve;
        self.atualizar()
    }

    // ---------------------------------------------------------------- menus

    fn menu(&mut self, alvo: Option<(Peca, String)>) -> Result<()> {
        match alvo {
            Some((p @ (Peca::Fixado(_) | Peca::Aberto(_)), chave)) => self.menu_do_app(&p, &chave),
            Some((Peca::Loja(i), _)) => {
                let h = self.da_loja()[i].h;
                if menu(self.toque, mouse(), &[Item::Opcao(1, "Fechar janela", true)], self.cores.claro) == 1 {
                    abertas::fechar(h);
                }
                Ok(())
            }
            Some((Peca::Widget(i), _)) => self.menu_do_widget(i),
            _ => {
                let tamanhos = TAMANHOS.iter().enumerate();
                let marcado = |t: f32| t == self.dados.fator();
                let downloads = crate::paineis::pasta_de_downloads();
                let ja_tem = self.dados.dock_fixados.iter().any(|f| igual(&f.caminho, &downloads));
                let mut ajustes = vec![
                    Item::Chave(6, "Botão dos programas minimizados", !self.dados.dock_sem_bandeja),
                    Item::Chave(7, "Número de avisos nos ícones", !self.dados.dock_sem_avisos),
                    Item::Chave(9, "Ícones de vidro", self.dados.dock_icones_de_vidro),
                    Item::Chave(8, "Pasta Downloads no dock", ja_tem),
                    Item::Linha,
                    Item::Grupo("Tamanho", tamanhos.map(|(i, t)| Item::Texto(20 + i, t.1.into(), marcado(t.2))).collect()),
                ];
                ajustes.extend(crate::monitores::itens(false));
                let itens = [
                    Item::Botao(1, "Widgets", '\u{E8A9}', false),
                    Item::Botao(2, "Jogos", '\u{E7FC}', false),
                    Item::Botao(5, "Modo escuro", '\u{E708}', crate::tema::escuro()),
                    Item::Botao(3, "Tarefas", '\u{E9D9}', false),
                    Item::Linha,
                    Item::Grupo("Ajustes do dock", ajustes),
                    Item::Opcao(4, "Central de Personalização...", true),
                ];
                match menu(self.toque, mouse(), &itens, self.cores.claro) {
                    1 => util::pedir(Comando::CentralWidgets),
                    2 => util::pedir(Comando::Jogos),
                    3 => util::executar("taskmgr.exe", "", false),
                    4 => util::pedir(Comando::Central),
                    5 => enviar(Evento::ModoEscuro),
                    9 => util::mudar_json(|v| v["DockIconesDeVidro"] = (!self.dados.dock_icones_de_vidro).into()),
                    6 => return self.mudar(|d| d.dock_sem_bandeja = !d.dock_sem_bandeja),
                    7 => {
                        self.mudar(|d| d.dock_sem_avisos = !d.dock_sem_avisos)?;
                        avisos::ligar(self.quer_avisos());
                        return self.atualizar();
                    }
                    8 if ja_tem => return self.mudar(|d| d.dock_fixados.retain(|f| !igual(&f.caminho, &downloads))),
                    8 => {
                        let nova = ItemDock {
                            nome: "Downloads".into(),
                            caminho: downloads.clone(),
                            ..Default::default()
                        };
                        return self.mudar(|d| d.dock_fixados.push(nova));
                    }
                    // Quem refaz o dock é o vigia da configuração
                    n @ 20..=23 => util::mudar_json(|v| v["DockTamanho"] = TAMANHOS[n - 20].0.into()),
                    n => drop(crate::monitores::escolher(n)),
                }
                Ok(())
            }
        }
    }
    fn menu_do_app(&mut self, p: &Peca, chave: &str) -> Result<()> {
        if let Some(pasta) = self.pasta_em(p) {
            let itens = [
                Item::Opcao(1, "Abrir", true),
                Item::Linha,
                Item::Opcao(2, "Desfazer a pasta", true),
                Item::Opcao(3, "Desafixar tudo", true),
            ];
            return match menu(self.toque, mouse(), &itens, self.cores.claro) {
                1 => self.clicar(p, chave, None),
                2 => self.mudar(|d| d.desfazer_pasta(&pasta)),
                3 => self.mudar(|d| d.dock_fixados.retain(|f| f.caminho != pasta)),
                _ => Ok(()),
            };
        }
        let caminho = self.caminho_de(p).unwrap_or_default();
        let abre = if self.do_disco(p).is_some() { "Abrir no Explorador" } else { "Abrir nova janela" };
        let mut itens = vec![Item::Opcao(1, abre, true)];
        match p {
            Peca::Fixado(_) => itens.push(Item::Opcao(2, "Desafixar do dock", true)),
            _ => itens.push(Item::Opcao(3, "Fixar no dock", true)),
        }
        if !self.janelas_de(&caminho).is_empty() {
            itens.extend([Item::Linha, Item::Opcao(4, "Fechar", true)]);
        }
        let extras = Extras::de(&caminho, self.janelas_de(&caminho).first().map_or(0, |j| j.h));
        extras.por(&mut itens);
        match menu(self.toque, mouse(), &itens, self.cores.claro) {
            1 => self.abrir(p, chave)?,
            2 => {
                if let Peca::Fixado(i) = p {
                    let item = self.dados.dock_fixados[*i].clone();
                    self.mudar(|d| d.desafixar(&item.caminho, Some(&item.argumentos)))?;
                }
            }
            3 => {
                let novo = ItemDock {
                    nome: programas::nome_do_arquivo(&caminho),
                    caminho,
                    ..Default::default()
                };
                self.mudar(|d| d.dock_fixados.push(novo))?;
            }
            4 => abertas::listar().iter().filter(|j| igual(&j.caminho, &caminho)).for_each(|j| abertas::fechar(j.h)),
            n => extras.escolher(n),
        }
        Ok(())
    }
    fn menu_do_widget(&mut self, i: usize) -> Result<()> {
        let w = self.dados.dock_widgets[i].clone();
        let mut itens = vec![];
        let app = recepcao::procurar(&w.tipo);
        if let Some(m) = &app {
            itens.extend([
                Item::Opcao(20, "Abrir", true),
                Item::Opcao(21, "Menu do programa...", !m.calado),
                Item::Opcao(22, "Fechar o programa", recepcao::da_para_encerrar(m)),
                Item::Linha,
            ]);
        }
        if w.tipo == "lixeira" {
            itens.extend([Item::Opcao(1, "Esvaziar a Lixeira", true), Item::Linha]);
        }
        if !self.forma.lado.em_pe() || w.solto() {
            let tamanhos = [("P", "Pequeno"), ("M", "Médio"), ("G", "Grande"), ("X", "Bloco grande")];
            let quantos = if w.solto() && tem_bloco(&w.tipo) { 4 } else { 3 };
            let opcoes = tamanhos[..quantos].iter().enumerate().map(|(n, t)| Item::Texto(10 + n, t.1.into(), w.tamanho == t.0));
            itens.push(Item::Grupo("Tamanho", opcoes.collect()));
        }
        if w.tipo == "fotos" {
            itens.extend([Item::Opcao(23, "Próxima foto", true), Item::Opcao(24, "Escolher a pasta...", true)]);
        }
        let caras = VISUAIS.iter().enumerate().map(|(n, v)| Item::Texto(30 + n, v.1.into(), w.visual == v.0));
        itens.push(Item::Grupo("Aparência", caras.collect()));
        if w.empilhavel() {
            let outros = self.dados.dock_widgets.iter().enumerate().filter(|(j, o)| *j != i && o.empilhavel());
            let mut pilha: Vec<Item> = outros
                .map(|(j, o)| Item::Texto(60 + j, nome_do_widget(&o.tipo).unwrap_or_default().into(), false))
                .collect();
            if !w.outros.is_empty() {
                pilha.insert(0, Item::Opcao(8, "Tirar este da pilha", true));
                pilha.insert(1, Item::Linha);
            }
            if !pilha.is_empty() {
                itens.push(Item::Grupo("Empilhar com", pilha));
            }
        }
        let (antes, depois) = (vizinho(&self.dados.dock_widgets, i, false), vizinho(&self.dados.dock_widgets, i, true));
        let grupo = w.grupo();
        itens.push(Item::Chave(7, "Sempre à mostra, fora do dock", w.solto()));
        if !w.solto() {
            let do_outro_lado = if grupo == Grupo::Antes {
                "Passar para a direita dos apps"
            } else {
                "Passar para a esquerda dos apps"
            };
            itens.extend([
                Item::Opcao(2, "Mover para antes", antes.is_some()),
                Item::Opcao(3, "Mover para depois", depois.is_some()),
                Item::Opcao(4, do_outro_lado, true),
            ]);
        }
        itens.extend([Item::Opcao(5, "Remover", true), Item::Linha, Item::Opcao(6, "Widgets...", true)]);
        let escolha = menu(self.toque, mouse(), &itens, self.cores.claro);
        // Enquanto o menu estava aberto a Central pode ter mexido na lista
        let vale = move |d: &Dados| d.dock_widgets.get(i) == Some(&w);
        let trocar = |com: Option<usize>| {
            let vale = vale.clone();
            move |d: &mut Dados| {
                if let Some(com) = com.filter(|c| vale(d) && *c < d.dock_widgets.len()) {
                    d.dock_widgets.swap(i, com);
                }
            }
        };
        match escolha {
            1 => {
                // O próprio Windows pergunta antes de esvaziar
                std::thread::spawn(|| {
                    let _ = unsafe { SHEmptyRecycleBinW(None, None, 0) };
                    leitor::ler_lixeira();
                });
                Ok(())
            }
            2 => self.mudar(trocar(antes)),
            3 => self.mudar(trocar(depois)),
            4 | 7 => self.mudar(|d| {
                if vale(d) {
                    let novo = match grupo {
                        Grupo::Solto => Grupo::Depois,
                        _ if escolha == 7 => Grupo::Solto,
                        Grupo::Antes => Grupo::Depois,
                        Grupo::Depois => Grupo::Antes,
                    };
                    d.dock_widgets[i].lado = novo.nome().into();
                }
            }),
            5 => self.mudar(|d| {
                if vale(d) && !d.dock_widgets[i].tirar_da_pilha() {
                    d.dock_widgets.remove(i);
                }
            }),
            6 => {
                util::pedir(Comando::CentralWidgets);
                Ok(())
            }
            8 => self.mudar(|d| {
                if vale(d) {
                    separar(&mut d.dock_widgets, i);
                }
            }),
            23 => {
                self.leitor.outra_foto();
                Ok(())
            }
            24 => {
                crate::fotos::escolher_pasta();
                Ok(())
            }
            n if (30..30 + VISUAIS.len()).contains(&n) => self.mudar(|d| {
                if vale(d) {
                    d.dock_widgets[i].visual = VISUAIS[n - 30].0.into();
                }
            }),
            n if n >= 60 => self.mudar(|d| {
                if vale(d) {
                    empilhar(&mut d.dock_widgets, n - 60, i);
                }
            }),
            n @ 10..=13 => self.mudar(|d| {
                if vale(d) {
                    d.dock_widgets[i].tamanho = ["P", "M", "G", "X"][n - 10].into();
                }
            }),
            n => {
                match (n, app) {
                    (20, Some(m)) => recepcao::abrir(m, mouse()),
                    (21, Some(m)) => recepcao::menu_dele(&m, self.toque, mouse()),
                    (22, Some(m)) => recepcao::encerrar(&m),
                    _ => {}
                }
                Ok(())
            }
        }
    }
}
impl Drop for Dock {
    fn drop(&mut self) {
        soltar::recusar(self.toque);
        unsafe {
            let _ = DeregisterShellHookWindow(self.toque);
        }
        reserva::devolver(self.toque);
        destruir((self.vista, self.toque));
        self.gfx.trim();
    }
}
