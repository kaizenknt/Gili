//! Os avisos por ler de cada programa, para o selo no ícone do dock. Vêm de três lugares:
//! - o desenho que o programa manda pôr em cima do botão dele na barra de tarefas (Discord, Teams...);
//! - o número que os apps da Loja registram na central de notificações do Windows (WhatsApp...);
//! - sem nenhum dos dois, quantas notificações chegaram desde a última vez que a pessoa olhou o programa.
//!
//! Do banco de notificações do Windows lê-se de quem é e quando chegou. O texto só é lido se a pessoa quer os avisos
//! na ilha, só o dos que acabaram de chegar, e vai direto para a tela: não é gravado nem anotado em lugar nenhum.
use crate::evento::{enviar, Evento};
use crate::midia::Capa;
use crate::util;
use nucleo::avisos::{e_dele, no_xml, Andamento, Selo};
use nucleo::dock::igual;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Desenho {
    janela: isize,
    caminho: String,
    /// 0 quando o programa tirou.
    icone: isize,
    serie: u32,
}
#[derive(Default)]
struct Tudo {
    desenhos: Vec<Desenho>,
    /// A janela, o programa dela e quanto falta para ele terminar uma cópia ou um download.
    andamentos: Vec<(isize, String, Andamento)>,
    /// De quem é, e o selo que ele pediu.
    pedidos: Vec<(String, Selo)>,
    /// De quem é cada notificação e quando chegou.
    chegadas: Vec<(String, i64)>,
    /// O programa em uso, e quando cada um deixou de ser.
    na_frente: String,
    olhados: Vec<(String, i64)>,
    comeco: i64,
}
static TUDO: Mutex<Option<Tudo>> = Mutex::new(None);
static SERIE: AtomicU32 = AtomicU32::new(1);
static LIGADO: AtomicBool = AtomicBool::new(false);
static VIGIANDO: AtomicBool = AtomicBool::new(false);
/// Contar à ilha o que chega?
static MOSTRAR: AtomicBool = AtomicBool::new(false);
/// Em jogo ninguém vê os avisos: olha bem menos.
static EM_JOGO: AtomicBool = AtomicBool::new(false);

pub fn descansar(sim: bool) {
    EM_JOGO.store(sim, SeqCst);
}

pub fn mostrar(sim: bool) {
    MOSTRAR.store(sim, SeqCst);
}
/// Este aviso é do programa que a pessoa está usando agora?
pub fn em_uso(quem: &str) -> bool {
    tudo().as_ref().is_some_and(|t| e_dele(quem, &t.na_frente))
}

fn tudo() -> MutexGuard<'static, Option<Tudo>> {
    TUDO.lock().unwrap_or_else(|x| x.into_inner())
}
fn agora() -> i64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

/// Só enquanto há um dock que os mostre.
pub fn ligar(sim: bool) {
    if LIGADO.swap(sim, SeqCst) == sim {
        return;
    }
    if sim {
        tudo().get_or_insert_with(|| Tudo {
            comeco: agora(),
            ..Default::default()
        });
        if !VIGIANDO.swap(true, SeqCst) {
            std::thread::spawn(|| {
                if let Err(e) = unsafe { vigiar() } {
                    util::anotar(&format!("avisos dos programas: {e}"));
                }
                VIGIANDO.store(false, SeqCst);
            });
        }
    }
}
/// A pessoa foi para outra janela: o que já chegou para ela, e para a anterior, está visto.
pub fn olhou(h: isize) {
    if !LIGADO.load(SeqCst) {
        return;
    }
    let caminho = crate::abertas::de_quem(h);
    let mut t = tudo();
    let Some(t) = t.as_mut().filter(|t| t.na_frente != caminho) else { return };
    let antes = std::mem::replace(&mut t.na_frente, caminho.clone());
    for c in [antes, caminho] {
        t.olhados.retain(|o| o.0 != c);
        if !c.is_empty() {
            t.olhados.push((c, agora()));
        }
    }
    let excesso = t.olhados.len().saturating_sub(60);
    t.olhados.drain(..excesso);
    enviar(Evento::Avisos);
}
/// O selo de um programa. `titulos`: os das janelas dele.
pub fn selo<'a>(caminho: &str, titulos: impl Iterator<Item = &'a str>) -> Selo {
    let mut t = tudo();
    let Some(t) = t.as_mut().filter(|_| LIGADO.load(SeqCst)) else {
        return Selo::Nenhum;
    };
    // O desenho é o mais exato, e quem já mandou um avisa também quando ele deve sumir
    t.desenhos.retain(|d| unsafe { IsWindow(Some(HWND(d.janela as _))) }.as_bool() || largar(d.icone));
    let mut dele = t.desenhos.iter().filter(|d| igual(&d.caminho, caminho)).peekable();
    if dele.peek().is_some() {
        return dele.find(|d| d.icone != 0).map_or(Selo::Nenhum, |d| Selo::Desenho(d.serie));
    }
    let navegador = nucleo::avisos::e_navegador(caminho);
    if let Some(n) = titulos.filter_map(nucleo::avisos::no_titulo).max().filter(|_| !navegador) {
        return Selo::Numero(n);
    }
    if let Some(p) = t.pedidos.iter().find(|p| e_dele(&p.0, caminho)) {
        return p.1;
    }
    if navegador || igual(&t.na_frente, caminho) {
        return Selo::Nenhum;
    }
    let desde = t.olhados.iter().find(|o| igual(&o.0, caminho)).map_or(t.comeco, |o| o.1);
    Selo::numero(t.chegadas.iter().filter(|c| c.1 > desde && e_dele(&c.0, caminho)).count() as u32)
}
/// Quanto falta para um programa terminar o que está fazendo.
pub fn andamento(caminho: &str) -> Option<Andamento> {
    let mut t = tudo();
    let t = t.as_mut().filter(|_| LIGADO.load(SeqCst))?;
    t.andamentos.retain(|a| unsafe { IsWindow(Some(HWND(a.0 as _))) }.as_bool());
    // Com duas cópias ao mesmo tempo, a que falta mais
    let dele = t.andamentos.iter().filter(|a| igual(&a.1, caminho)).filter_map(|a| a.2.a_mostra());
    dele.min_by_key(|a| a.parte)
}
fn largar(icone: isize) -> bool {
    if icone != 0 {
        let _ = unsafe { DestroyIcon(HICON(icone as _)) };
    }
    false
}
/// A imagem de `Selo::Desenho`.
pub fn imagem(serie: u32) -> Option<Capa> {
    let t = tudo(); // enquanto isso ninguém a apaga
    let d = t.as_ref()?.desenhos.iter().find(|d| d.serie == serie && d.icone != 0)?;
    unsafe {
        let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        crate::icones::pixels(&fabrica.CreateBitmapFromHICON(HICON(d.icone as _)).ok()?.cast().ok()?).ok()
    }
}

// ---------------------------------------------------------------- o que os programas mandam para a barra

/// A lista de botões da barra do Windows: tudo o que chega aqui também vai para ela.
static VERDADEIRA: AtomicIsize = AtomicIsize::new(0);
const NOME: PCWSTR = w!("TaskbandHWND");

unsafe extern "system" fn lista(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    const POR_DESENHO: u32 = WM_USER + 79;
    // SetProgressValue e SetProgressState
    const ANDOU: u32 = WM_USER + 64;
    const ESTADO: u32 = WM_USER + 65;
    if !(WM_USER..WM_APP).contains(&m) {
        return DefWindowProcW(h, m, w, l);
    }
    if (m == ANDOU || m == ESTADO) && LIGADO.load(SeqCst) {
        guardar_andamento(w.0 as isize, |a| if m == ANDOU { a.andou(l.0) } else { a.estado(l.0) });
    }
    if m == POR_DESENHO && LIGADO.load(SeqCst) {
        guardar(w.0 as isize, l.0);
    }
    let mut r = 0usize;
    let mut v = HWND(VERDADEIRA.load(SeqCst) as _);
    if !IsWindow(Some(v)).as_bool() {
        v = da_verdadeira(); // o Explorador reiniciou
        VERDADEIRA.store(v.0 as isize, SeqCst);
    }
    if IsWindow(Some(v)).as_bool() {
        SendMessageTimeoutW(v, m, w, l, SMTO_ABORTIFHUNG, 1000, Some(&mut r));
    }
    LRESULT(r as isize)
}
fn da_verdadeira() -> HWND {
    crate::recepcao::barra_verdadeira().map_or(HWND::default(), |v| HWND(unsafe { GetPropW(v, NOME) }.0))
}
fn guardar_andamento(janela: isize, muda: impl Fn(&mut Andamento)) {
    let mut t = tudo();
    let Some(t) = t.as_mut() else { return };
    let i = t.andamentos.iter().position(|a| a.0 == janela);
    let antes = i.map(|i| t.andamentos[i].2).unwrap_or_default();
    let mut agora = antes;
    muda(&mut agora);
    // Um programa pode mandar dezenas por segundo: só o que muda o desenho vai adiante
    if agora == antes {
        return;
    }
    match i {
        Some(i) if agora == Andamento::default() => drop(t.andamentos.swap_remove(i)),
        Some(i) => t.andamentos[i].2 = agora,
        None => t.andamentos.push((janela, crate::abertas::de_quem(janela), agora)),
    }
    enviar(Evento::Avisos);
}
fn guardar(janela: isize, icone: isize) {
    // O original é do programa e pode sumir assim que ele receber a resposta
    let copia = if icone == 0 { None } else { unsafe { CopyIcon(HICON(icone as _)) }.ok() };
    let copia = copia.map_or(0, |i| i.0 as isize);
    let caminho = crate::abertas::de_quem(janela);
    static CONTADOS: AtomicU32 = AtomicU32::new(0);
    if CONTADOS.fetch_add(1, SeqCst) < 5 {
        let nome = crate::programas::sem_extensao(&caminho);
        util::anotar(&format!("aviso no ícone: {nome} {}", if copia == 0 { "tirou" } else { "mandou um desenho" }));
    }
    if let Some(t) = tudo().as_mut() {
        t.desenhos.retain(|d| d.janela != janela || largar(d.icone));
        t.desenhos.push(Desenho {
            janela,
            caminho,
            icone: copia,
            serie: SERIE.fetch_add(1, SeqCst),
        });
    }
    enviar(Evento::Avisos);
}
/// Os programas perguntam à barra onde fica a lista de botões. `barra`: a nossa, que eles acham primeiro.
pub unsafe fn receber(instancia: HINSTANCE, barra: HWND) {
    VERDADEIRA.store(da_verdadeira().0 as isize, SeqCst);
    let classe = w!("Ilha.Lista");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(lista),
        hInstance: instancia,
        lpszClassName: classe,
        ..Default::default()
    });
    let nossa = CreateWindowExW(WS_EX_TOOLWINDOW, classe, None, WS_POPUP, 0, 0, 0, 0, Some(barra), None, Some(instancia), None);
    if let Ok(n) = nossa {
        let _ = SetPropW(barra, NOME, Some(HANDLE(n.0)));
    }
}

// ---------------------------------------------------------------- a central de notificações

// As assinaturas são as públicas do SQLite
type Funcao = unsafe extern "system" fn() -> isize;
type Preparar = unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type Simples = unsafe extern "system" fn(*mut c_void) -> c_int;
type Numero = unsafe extern "system" fn(*mut c_void, c_int) -> i64;
type Texto = unsafe extern "system" fn(*mut c_void, c_int) -> *const c_char;
type Abrir = unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Esperar = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;

/// O leitor de bancos de dados que já vem no Windows.
struct Banco {
    preparar: Preparar,
    passo: Simples,
    numero: Numero,
    texto: Texto,
    fim: Simples,
    fechar: Simples,
    ligacao: *mut c_void,
}
impl Banco {
    unsafe fn abrir(arquivo: &str) -> Option<Banco> {
        const SO_LER: c_int = 1;
        let dll = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = |nome: PCSTR| GetProcAddress(dll, nome);
        let abrir: Abrir = std::mem::transmute::<Funcao, Abrir>(f(s!("sqlite3_open_v2"))?);
        let esperar: Esperar = std::mem::transmute::<Funcao, Esperar>(f(s!("sqlite3_busy_timeout"))?);
        let mut b = Banco {
            preparar: std::mem::transmute::<Funcao, Preparar>(f(s!("sqlite3_prepare_v2"))?),
            passo: std::mem::transmute::<Funcao, Simples>(f(s!("sqlite3_step"))?),
            numero: std::mem::transmute::<Funcao, Numero>(f(s!("sqlite3_column_int64"))?),
            texto: std::mem::transmute::<Funcao, Texto>(f(s!("sqlite3_column_text"))?),
            fim: std::mem::transmute::<Funcao, Simples>(f(s!("sqlite3_finalize"))?),
            fechar: std::mem::transmute::<Funcao, Simples>(f(s!("sqlite3_close"))?),
            ligacao: std::ptr::null_mut(),
        };
        let nome = CString::new(arquivo).ok()?;
        let r = abrir(nome.as_ptr(), &mut b.ligacao, SO_LER, std::ptr::null());
        if r != 0 {
            return None; // o Drop fecha
        }
        esperar(b.ligacao, 200);
        Some(b)
    }
    /// Chama `cada` a cada linha. Falso se o banco não respondeu até o fim.
    unsafe fn ler(&self, pergunta: &CStr, mut cada: impl FnMut(&Banco, *mut c_void)) -> bool {
        const LINHA: c_int = 100;
        const ACABOU: c_int = 101;
        let mut p = std::ptr::null_mut();
        if (self.preparar)(self.ligacao, pergunta.as_ptr(), -1, &mut p, std::ptr::null_mut()) != 0 {
            return false;
        }
        let r = loop {
            match (self.passo)(p) {
                LINHA => cada(self, p),
                r => break r,
            }
        };
        (self.fim)(p);
        r == ACABOU
    }
    unsafe fn escrito(&self, p: *mut c_void, coluna: c_int) -> String {
        let t = (self.texto)(p, coluna);
        if t.is_null() {
            String::new()
        } else {
            CStr::from_ptr(t).to_string_lossy().into_owned()
        }
    }
}
impl Drop for Banco {
    fn drop(&mut self) {
        if !self.ligacao.is_null() {
            unsafe { (self.fechar)(self.ligacao) };
        }
    }
}

unsafe fn vigiar() -> Result<()> {
    let onde = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Notifications\wpndatabase.db");
    let nao_deu = || Error::new(E_FAIL, "não consegui ler a central de notificações");
    let banco = Banco::abrir(&onde.to_string_lossy()).ok_or_else(nao_deu)?;
    let mut versao = -1;
    let mut falhas = 0;
    let mut anotado = false;
    let mut mostrado = agora();
    while LIGADO.load(SeqCst) {
        // Uma pergunta que não lê nada do disco: só diz se alguém mudou o banco
        let mut nova = -1;
        banco.ler(c"PRAGMA data_version", |b, p| nova = (b.numero)(p, 0));
        if nova != versao || nova == -1 {
            if nova != -1 && reler(&banco) {
                versao = nova;
                falhas = 0;
                contar(&banco, &mut mostrado);
                if !std::mem::replace(&mut anotado, true) {
                    let t = tudo();
                    let pedidos = t.as_ref().map_or(0, |t| t.pedidos.len());
                    util::anotar(&format!("avisos dos programas: lendo; {pedidos} apps têm selo próprio"));
                }
            } else {
                falhas += 1;
                if falhas > 20 {
                    return Err(nao_deu());
                }
            }
        }
        let ms = match (EM_JOGO.load(SeqCst), MOSTRAR.load(SeqCst)) {
            (true, _) => 5000,
            (_, true) => 800,
            _ => 1500,
        };
        std::thread::sleep(Duration::from_millis(ms));
    }
    Ok(())
}
/// O aviso mais novo que ainda não foi para a ilha. Em jogo, todos: eles só são contados.
unsafe fn contar(banco: &Banco, mostrado: &mut i64) {
    if !MOSTRAR.load(SeqCst) {
        *mostrado = agora();
        return;
    }
    let mut novos = vec![];
    banco.ler(
        c"SELECT h.PrimaryId, n.ArrivalTime, CAST(n.Payload AS TEXT), n.Tag FROM Notification n JOIN NotificationHandler h ON n.HandlerId = h.RecordId WHERE n.Type = 'toast' ORDER BY n.ArrivalTime DESC LIMIT 20",
        |b, p| {
            let quando = (b.numero)(p, 1);
            if quando > *mostrado && (novos.is_empty() || EM_JOGO.load(SeqCst)) {
                novos.push((quando, b.escrito(p, 0), b.escrito(p, 2), b.escrito(p, 3)));
            }
        },
    );
    for (quando, quem, xml, nome) in novos.into_iter().rev() {
        *mostrado = quando;
        if let Some((titulo, texto)) = nucleo::avisos::textos(&xml) {
            let resposta = nucleo::avisos::resposta(&xml).filter(|_| crate::responder::aceita(&quem));
            let clique = nucleo::avisos::clique(&xml, &nome);
            enviar(Evento::Notificacao {
                quem,
                titulo,
                texto,
                resposta,
                clique,
            });
        }
    }
}
unsafe fn reler(banco: &Banco) -> bool {
    let comeco = tudo().as_ref().map_or(0, |t| t.comeco);
    let (mut pedidos, mut chegadas) = (vec![], vec![]);
    let certo = banco.ler(
        c"SELECT h.PrimaryId, CAST(n.Payload AS TEXT) FROM Notification n JOIN NotificationHandler h ON n.HandlerId = h.RecordId WHERE n.Type = 'badge' ORDER BY n.ArrivalTime",
        |b, p| {
            let (quem, xml) = (b.escrito(p, 0), b.escrito(p, 1));
            if let Some(s) = no_xml(&xml) {
                pedidos.retain(|x: &(String, Selo)| x.0 != quem); // vale o mais novo
                pedidos.push((quem, s));
            }
        },
    ) && CString::new(format!(
        "SELECT h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON n.HandlerId = h.RecordId WHERE n.Type = 'toast' AND n.ArrivalTime > {comeco}"
    ))
    .is_ok_and(|q| banco.ler(&q, |b, p| chegadas.push((b.escrito(p, 0), (b.numero)(p, 1)))));
    if certo {
        if let Some(t) = tudo().as_mut() {
            (t.pedidos, t.chegadas) = (pedidos, chegadas);
        }
        enviar(Evento::Avisos);
    }
    certo
}
