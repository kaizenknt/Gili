//! Ver um arquivo sem abrir: Espaço no Explorador ou na área de trabalho. Quem mostra é outra cópia deste programa
//! (`--espiar`), que só existe enquanto a janela está aberta: a ilha não guarda nada disso na memória.
//! A tecla passa pelo gancho que já existe (som.rs, tecla.rs). O Explorador continua com o teclado, então as setas
//! andam pelos arquivos e a janela acompanha.
use crate::midia::Capa;
use crate::{icones, janelas, util, vigia};
use nucleo::cores::{cores, Cores};
use nucleo::espiar::*;
use smooth_compose::glass::{fade, go};
use smooth_compose::painter::Shared;
use smooth_compose::{Align, Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// Na outra cópia: a janela já foi mostrada.
static APARECEU: AtomicBool = AtomicBool::new(false);
const PEDIDO: &str = "--espiar";
const CLASSE: PCWSTR = w!("Ilha.Espiar");
/// Pedidos da ilha para a janela.
const FECHAR: u32 = WM_APP + 1;
const SEGUIR: u32 = WM_APP + 2;
/// O leitor terminou algo.
const CHEGOU: u32 = WM_APP + 3;
const CABECALHO: f32 = 52.0;
const LINHA: f32 = 19.0;
const LINHA_DA_LISTA: f32 = 28.0;

// ---------------------------------------------------------------- na ilha: a tecla

/// A pessoa quer, e não há jogo em tela cheia.
static LIGADO: AtomicBool = AtomicBool::new(false);
/// Abrimos uma, que talvez ainda esteja ali.
static ABRIU: AtomicBool = AtomicBool::new(false);
/// O Espaço que engolimos ao descer também não pode chegar ao subir.
static ENGOLIDO: AtomicBool = AtomicBool::new(false);

pub fn assumir(sim: bool) {
    LIGADO.store(sim, SeqCst);
}
fn aberta() -> Option<HWND> {
    unsafe { FindWindowW(CLASSE, None).ok() }
}
/// Chamado pelo gancho do teclado, que não pode demorar: para quase toda tecla, a resposta sai na primeira linha.
pub fn olhar(tecla: VIRTUAL_KEY, desceu: bool) -> bool {
    let da_janela = matches!(tecla, VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT) && ABRIU.load(SeqCst);
    if tecla != VK_SPACE && !da_janela {
        return false;
    }
    if tecla == VK_SPACE && !desceu {
        return ENGOLIDO.swap(false, SeqCst);
    }
    if !desceu || !LIGADO.load(SeqCst) {
        return false;
    }
    if da_janela {
        let Some(h) = aberta() else {
            ABRIU.store(false, SeqCst);
            return false;
        };
        let dizer = |m| {
            let _ = unsafe { PostMessageW(Some(h), m, WPARAM(0), LPARAM(0)) };
        };
        if tecla == VK_ESCAPE {
            dizer(FECHAR);
            return true;
        }
        dizer(SEGUIR);
        return false;
    }
    if ENGOLIDO.load(SeqCst) {
        return true; // continua apertado
    }
    let Some(dono) = lista_de_arquivos() else { return false };
    ENGOLIDO.store(true, SeqCst);
    match aberta() {
        Some(h) => {
            let _ = unsafe { PostMessageW(Some(h), FECHAR, WPARAM(0), LPARAM(0)) };
        }
        None => {
            ABRIU.store(true, SeqCst);
            vigia::outra_copia_com(format!("{PEDIDO} {}", dono.0 as isize), NORMAL_PRIORITY_CLASS);
        }
    }
    true
}
/// A janela da frente, se o teclado está numa lista de arquivos do Explorador: nunca ao mudar um nome, na barra de
/// endereço ou na pesquisa, que são outros campos.
fn lista_de_arquivos() -> Option<HWND> {
    unsafe {
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|t| GetAsyncKeyState(t.0 as i32) < 0) {
            return None;
        }
        let h = GetForegroundWindow();
        if !matches!(janelas::classe(h).as_str(), "CabinetWClass" | "Progman" | "WorkerW") {
            return None;
        }
        let mut g = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g).ok()?;
        (janelas::classe(GetParent(g.hwndFocus).ok()?) == "SHELLDLL_DefView").then_some(h)
    }
}

// ---------------------------------------------------------------- na outra cópia: qual arquivo

/// O arquivo selecionado naquela janela do Explorador, na aba que está à mostra.
unsafe fn selecionado(dono: HWND) -> Result<String> {
    let todas: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let na_mesa = janelas::classe(dono) != "CabinetWClass";
    let da_janela = |d: IDispatch| -> Result<IShellBrowser> { d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser) };
    let navegador = if na_mesa {
        let mut h = 0;
        da_janela(todas.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?)?
    } else {
        let aba = FindWindowExW(Some(dono), None, w!("ShellTabWindowClass"), None).unwrap_or(dono);
        let mut achado = None;
        for i in 0..todas.Count()? {
            let Ok(b) = todas.Item(&VARIANT::from(i)).and_then(da_janela) else { continue };
            if b.GetWindow().is_ok_and(|h| h == aba || h == dono) {
                achado = Some(b);
                break;
            }
        }
        achado.ok_or(Error::from(E_FAIL))?
    };
    let vista: IFolderView2 = navegador.QueryActiveShellView()?.cast()?;
    let item = vista.GetSelection(false)?.GetItemAt(0)?;
    let nome = item.GetDisplayName(SIGDN_FILESYSPATH)?;
    let r = nome.to_string();
    CoTaskMemFree(Some(nome.0 as _));
    Ok(r?)
}

// ---------------------------------------------------------------- o leitor, em outra thread

enum Pede {
    /// O arquivo e o maior tamanho que cabe, em pixels.
    Abrir(String, (u32, u32)),
    Pagina(u32, u32),
}
enum Conteudo {
    Imagem(Capa),
    /// O tamanho de cada página, em pontos.
    Pdf(Vec<(f32, f32)>),
    Texto(String),
    Lista(Vec<Dentro>, usize),
    /// Só o ícone, com o que se sabe dele.
    Cartao(Option<Capa>),
}
struct Aberto {
    arquivo: String,
    detalhe: String,
    data: String,
    conteudo: Conteudo,
}
enum Traz {
    Aberto(Box<Aberto>),
    Pagina(String, u32, Capa),
}
fn leitor(recebe: Receiver<Pede>, envia: Sender<Traz>, janela: isize) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut pdf: Option<(String, PdfDocument)> = None;
    while let Ok(p) = recebe.recv() {
        let r = match p {
            Pede::Abrir(arquivo, cabe) => {
                pdf = None;
                let a = unsafe { abrir(&arquivo, cabe, &mut pdf) };
                Traz::Aberto(Box::new(a))
            }
            Pede::Pagina(n, largura) => {
                let Some((arquivo, d)) = &pdf else { continue };
                match pagina(d, n, largura) {
                    Ok(c) => Traz::Pagina(arquivo.clone(), n, c),
                    Err(_) => continue,
                }
            }
        };
        if envia.send(r).is_err() {
            return;
        }
        let _ = unsafe { PostMessageW(Some(HWND(janela as _)), CHEGOU, WPARAM(0), LPARAM(0)) };
    }
}
unsafe fn abrir(arquivo: &str, cabe: (u32, u32), pdf: &mut Option<(String, PdfDocument)>) -> Aberto {
    let nome = HSTRING::from(arquivo);
    let mut f = WIN32_FILE_ATTRIBUTE_DATA::default();
    let sabe = GetFileAttributesExW(&nome, GetFileExInfoStandard, &mut f as *mut _ as _).is_ok();
    let pasta = sabe && f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    // Está só na nuvem (OneDrive): ler baixaria o arquivo inteiro
    let longe = f.dwFileAttributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0;
    let bytes = (f.nFileSizeHigh as u64) << 32 | f.nFileSizeLow as u64;
    let mut i = SHFILEINFOW::default();
    SHGetFileInfoW(&nome, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME);
    let tipo = String::from_utf16_lossy(&i.szTypeName[..i.szTypeName.iter().position(|c| *c == 0).unwrap_or(0)]);
    let conteudo = match jeito(arquivo) {
        _ if pasta => pasta_por_dentro(arquivo),
        _ if longe => None,
        Jeito::Imagem => imagem(&nome, cabe).ok().map(Conteudo::Imagem),
        Jeito::Pdf => folhas(&nome).ok().map(|(d, l)| {
            *pdf = Some((arquivo.into(), d));
            Conteudo::Pdf(l)
        }),
        Jeito::Texto => ler_texto(arquivo),
        Jeito::Zip => zip_por_dentro(arquivo),
        Jeito::Outro => None,
    };
    let conteudo = conteudo.unwrap_or_else(|| match miniatura(&nome, cabe) {
        Ok(c) if !longe => Conteudo::Imagem(c),
        _ => Conteudo::Cartao(icones::ler(arquivo, 256, 0).ok()),
    });
    let quantos = match &conteudo {
        Conteudo::Pdf(l) if l.len() == 1 => "1 página".into(),
        Conteudo::Pdf(l) => format!("{} páginas", l.len()),
        Conteudo::Lista(_, n) if *n == 1 => "1 item".into(),
        Conteudo::Lista(_, n) => format!("{n} itens"),
        _ => String::new(),
    };
    let peso = if pasta || !sabe { String::new() } else { nucleo::converter::tamanho(bytes) };
    let partes: Vec<String> = [tipo, peso, quantos].into_iter().filter(|p| !p.is_empty()).collect();
    Aberto {
        arquivo: arquivo.into(),
        detalhe: partes.join("  ·  "),
        data: if sabe { data(&f.ftLastWriteTime) } else { String::new() },
        conteudo,
    }
}
unsafe fn data(t: &FILETIME) -> String {
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    if FileTimeToSystemTime(t, &mut u).is_err() || SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() {
        return String::new();
    }
    format!("Modificado em {:02}/{:02}/{} às {:02}:{:02}", l.wDay, l.wMonth, l.wYear, l.wHour, l.wMinute)
}
pub unsafe fn imagem(nome: &HSTRING, cabe: (u32, u32)) -> Result<Capa> {
    let fabrica = icones::fabrica()?;
    let d = fabrica.CreateDecoderFromFilename(nome, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
    // Um .ico guarda vários tamanhos: vale o maior
    let mut quadro = d.GetFrame(0)?;
    if nome.to_string_lossy().to_lowercase().ends_with(".ico") {
        let lado = |q: &IWICBitmapFrameDecode| {
            let (mut w, mut h) = (0, 0);
            let _ = q.GetSize(&mut w, &mut h);
            w
        };
        quadro = (0..d.GetFrameCount()?).filter_map(|i| d.GetFrame(i).ok()).max_by_key(lado).unwrap_or(quadro);
    }
    let (mut w, mut h) = (0, 0);
    quadro.GetSize(&mut w, &mut h)?;
    // Fotos de celular vêm deitadas, com uma anotação de como girar
    let girar = match orientacao(&quadro) {
        3 => WICBitmapTransformRotate180,
        6 => WICBitmapTransformRotate90,
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    };
    let (mw, mh) = if girar == WICBitmapTransformRotate90 || girar == WICBitmapTransformRotate270 {
        (cabe.1, cabe.0)
    } else {
        cabe
    };
    let k = (mw as f64 / w.max(1) as f64).min(mh as f64 / h.max(1) as f64).min(1.0);
    let lado = |v: u32| ((v as f64 * k) as u32).max(1);
    let menor = fabrica.CreateBitmapScaler()?;
    menor.Initialize(&quadro, lado(w), lado(h), WICBitmapInterpolationModeFant)?;
    if girar == WICBitmapTransformRotate0 {
        return icones::pixels(&menor.cast()?);
    }
    // Girar lê a imagem fora de ordem: pronta na memória, é rápido
    let pronta = fabrica.CreateBitmapFromSource(&menor, WICBitmapCacheOnLoad)?;
    let g = fabrica.CreateBitmapFlipRotator()?;
    g.Initialize(&pronta, girar)?;
    icones::pixels(&g.cast()?)
}
unsafe fn orientacao(q: &IWICBitmapFrameDecode) -> u16 {
    let ler = || -> Result<u16> {
        let mut v = PROPVARIANT::default();
        q.GetMetadataQueryReader()?.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v)?;
        u16::try_from(&v)
    };
    ler().unwrap_or(1)
}
/// A que o Windows faz para vídeos, documentos e o que mais tiver quem desenhe; nunca o ícone.
unsafe fn miniatura(nome: &HSTRING, cabe: (u32, u32)) -> Result<Capa> {
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(nome, None)?;
    let lado = cabe.0.min(cabe.1).min(1024) as i32;
    let b = item.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)?;
    let fabrica = icones::fabrica()?;
    let imagem = fabrica.CreateBitmapFromHBITMAP(b, HPALETTE::default(), WICBitmapUsePremultipliedAlpha);
    let _ = DeleteObject(b.into());
    icones::ate(&fabrica, &imagem?.cast()?, cabe.0.min(cabe.1))
}
fn folhas(nome: &HSTRING) -> Result<(PdfDocument, Vec<(f32, f32)>)> {
    let d = PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(nome)?.join()?)?.join()?;
    let uma = |n| -> Result<(f32, f32)> {
        let t = d.GetPage(n)?.Size()?;
        Ok((t.Width.max(1.0), t.Height.max(1.0)))
    };
    let l = (0..d.PageCount()?).map(uma).collect::<Result<Vec<_>>>()?;
    if l.is_empty() {
        return Err(E_FAIL.into());
    }
    Ok((d, l))
}
fn pagina(d: &PdfDocument, n: u32, largura: u32) -> Result<Capa> {
    let p = d.GetPage(n)?;
    let o = PdfPageRenderOptions::new()?;
    o.SetDestinationWidth(largura)?;
    let s = InMemoryRandomAccessStream::new()?;
    p.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
    let t = s.Size()? as u32;
    let l = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    l.LoadAsync(t)?.join()?;
    let mut b = vec![0; t as usize];
    l.ReadBytes(&mut b)?;
    unsafe {
        let fabrica = icones::fabrica()?;
        let e = fabrica.CreateStream()?;
        e.InitializeFromMemory(&b)?;
        let q = fabrica.CreateDecoderFromStream(&e, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        icones::pixels(&q.cast()?)
    }
}
fn ler_texto(arquivo: &str) -> Option<Conteudo> {
    let mut b = vec![];
    std::fs::File::open(arquivo).ok()?.take(1 << 20).read_to_end(&mut b).ok()?;
    texto(&b).map(Conteudo::Texto)
}
fn zip_por_dentro(arquivo: &str) -> Option<Conteudo> {
    let mut f = std::fs::File::open(arquivo).ok()?;
    let total = f.metadata().ok()?.len();
    let mut ler = |de: u64, quanto: usize| {
        let mut b = vec![];
        f.seek(SeekFrom::Start(de)).ok()?;
        (&mut f).take(quanto as u64).read_to_end(&mut b).ok()?;
        Some(b)
    };
    let (onde, ocupa, quantos) = indice_do_zip(&ler(total.saturating_sub(66_000), 66_000)?)?;
    let itens = itens_do_zip(&ler(onde, ocupa.min(8 << 20))?, MUITOS);
    Some(Conteudo::Lista(itens, quantos))
}
const MUITOS: usize = 2000;
fn pasta_por_dentro(c: &str) -> Option<Conteudo> {
    let mut l: Vec<Dentro> = std::fs::read_dir(c)
        .ok()?
        .flatten()
        .take(MUITOS)
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some(Dentro {
                nome: e.file_name().to_string_lossy().into_owned(),
                tamanho: m.len(),
                pasta: m.is_dir(),
            })
        })
        .collect();
    l.sort_by_key(|d| (!d.pasta, d.nome.to_lowercase()));
    let n = l.len();
    Some(Conteudo::Lista(l, n))
}

// ---------------------------------------------------------------- a janela

enum Aqui {
    Fechar,
    Seguir,
    Chegou,
    Roda(i32),
    Mouse(Option<(i32, i32)>),
    Clicou,
    Alarme(usize),
}
thread_local!(static FILA: RefCell<Vec<Aqui>> = const { RefCell::new(vec![]) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let por = |a| FILA.with_borrow_mut(|f| f.push(a));
    let ponto = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        FECHAR | WM_CLOSE => por(Aqui::Fechar),
        SEGUIR => por(Aqui::Seguir),
        CHEGOU => por(Aqui::Chegou),
        WM_MOUSEWHEEL => por(Aqui::Roda((w.0 >> 16) as u16 as i16 as i32)),
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
            por(Aqui::Mouse(Some(ponto)));
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE => por(Aqui::Mouse(None)),
        WM_LBUTTONUP => por(Aqui::Clicou),
        WM_TIMER => por(Aqui::Alarme(w.0)),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
/// Conferir se o Explorador continua na frente, olhar a seleção depois de uma seta, e sair quando o efeito acabar.
const CONFERIR: usize = 1;
const OLHAR: usize = 2;
const SAIR: usize = 3;

/// O que está desenhado.
enum Mostra {
    Imagem(Rc<Bitmap>),
    Pdf(Vec<(f32, f32)>),
    Texto(Vec<String>),
    Lista(Vec<Dentro>),
    Cartao(Option<Rc<Bitmap>>),
}
struct Espiar {
    h: HWND,
    dono: HWND,
    gfx: Rc<Gfx>,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    camada: Layer,
    cores: Cores,
    k: f32,
    /// O monitor, sem a barra de tarefas, em pixels.
    livre: RECT,
    tamanho: (f32, f32),
    pede: Sender<Pede>,
    chega: Receiver<Traz>,
    arquivo: String,
    detalhe: String,
    data: String,
    mostra: Mostra,
    paginas: HashMap<u32, Option<Rc<Bitmap>>>,
    rolagem: f32,
    /// O botão embaixo do mouse: 1, abrir; 2, fechar.
    sobre: u8,
    visivel: bool,
    saindo: bool,
}

/// Se é esta a cópia que mostra um arquivo, faz o serviço inteiro. Devolve se era.
pub fn ser(argumentos: &[String]) -> bool {
    let Some(i) = argumentos.iter().position(|a| a == PEDIDO) else { return false };
    let Some(dono) = argumentos.get(i + 1).and_then(|h| h.parse::<isize>().ok()) else {
        return true;
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Err(e) = rodar(HWND(dono as _)) {
            util::anotar(&format!("ver com Espaço: {e}"));
        }
    }
    true
}
unsafe fn rodar(dono: HWND) -> Result<()> {
    let _fila = CreateDispatcherQueueController(DispatcherQueueOptions {
        dwSize: size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_STA,
    })?;
    let _ = OleInitialize(None);
    // Com o Explorador travado, a pergunta sobre a seleção nunca volta
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(10));
        if !APARECEU.load(SeqCst) {
            std::process::exit(0);
        }
    });
    let Ok(arquivo) = selecionado(dono) else { return Ok(()) }; // nada selecionado, ou algo que não é arquivo
    let mut e = Espiar::novo(dono)?;
    e.pedir(arquivo);
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        DispatchMessageW(&m);
        for a in FILA.take() {
            e.tratar(a)?;
        }
    }
    Ok(())
}
fn letra_de_codigo(s: &Shared) -> &'static str {
    if s.has_family("Cascadia Mono") {
        "Cascadia Mono"
    } else {
        "Consolas"
    }
}
impl Espiar {
    unsafe fn novo(dono: HWND) -> Result<Espiar> {
        let instancia = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(self::janela),
            hInstance: instancia.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASSE,
            ..Default::default()
        });
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // Na área de trabalho a janela é de todos os monitores: vale o do mouse
        let (x, y) = janelas::mouse();
        let monitor = match janelas::classe(dono).as_str() {
            "CabinetWClass" => MonitorFromWindow(dono, MONITOR_DEFAULTTONEAREST),
            _ => MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
        };
        let _ = GetMonitorInfoW(monitor, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let h = CreateWindowExW(
            ex,
            CLASSE,
            w!("Ver o arquivo"),
            WS_POPUP,
            mi.rcWork.left,
            mi.rcWork.top,
            10,
            10,
            None,
            None,
            Some(instancia.into()),
            None,
        )?;
        for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK] {
            let _ = DwmSetWindowAttribute(h, atributo, &BOOL(1) as *const _ as _, 4);
        }
        let cfg = crate::ler_config().unwrap_or_default();
        let cores = cores(&cfg, crate::sistema());
        let gfx = Gfx::new()?;
        let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
        let vidro = Glass::new(&gfx, (10.0, 10.0))?;
        let camada = gfx.layer()?;
        vidro.content.Children()?.InsertAtTop(&camada.visual)?;
        alvo.SetRoot(&vidro.root)?;
        let k = dx as f32 / 96.0;
        // Aqui o que importa é ler: o fundo é sempre cheio, na cor da ilha
        let mut p = Palette::new(!cores.claro, cores.destaque, 0.5);
        p.tint = (cores.solido, cores.solido);
        p.solid = cores.solido;
        p.rim = cores.contorno;
        vidro.style(&GlassStyle::new(&gfx, Backdrop::Solid, k, 0.0)?, &p)?;
        let (pede, recebe) = channel();
        let (envia, chega) = channel();
        let numero = h.0 as isize;
        std::thread::spawn(move || leitor(recebe, envia, numero));
        SetTimer(Some(h), CONFERIR, 350, None);
        Ok(Espiar {
            h,
            dono,
            gfx,
            _alvo: alvo,
            vidro,
            camada,
            cores,
            k,
            livre: mi.rcWork,
            tamanho: (0.0, 0.0),
            pede,
            chega,
            arquivo: String::new(),
            detalhe: String::new(),
            data: String::new(),
            mostra: Mostra::Cartao(None),
            paginas: HashMap::new(),
            rolagem: 0.0,
            sobre: 0,
            visivel: false,
            saindo: false,
        })
    }
    /// O maior tamanho do conteúdo, sem o cabeçalho.
    fn cabe(&self) -> (f32, f32) {
        let (w, h) = ((self.livre.right - self.livre.left) as f32, (self.livre.bottom - self.livre.top) as f32);
        ((w * 0.72 / self.k).floor(), (h * 0.84 / self.k - CABECALHO).floor())
    }
    fn pedir(&mut self, arquivo: String) {
        if arquivo == self.arquivo {
            return;
        }
        self.arquivo = arquivo.clone();
        let (w, h) = self.cabe();
        let _ = self.pede.send(Pede::Abrir(arquivo, ((w * self.k) as u32, (h * self.k) as u32)));
    }
    unsafe fn tratar(&mut self, a: Aqui) -> Result<()> {
        if self.saindo && !matches!(a, Aqui::Alarme(SAIR)) {
            return Ok(());
        }
        match a {
            Aqui::Fechar => return self.sair(),
            Aqui::Seguir => {
                // A seleção muda logo depois da seta; com ela segurada, só a última conta
                SetTimer(Some(self.h), OLHAR, 90, None);
            }
            Aqui::Alarme(OLHAR) => {
                let _ = KillTimer(Some(self.h), OLHAR);
                if let Ok(a) = selecionado(self.dono) {
                    self.pedir(a);
                }
            }
            Aqui::Alarme(CONFERIR) => {
                let frente = GetForegroundWindow();
                if frente != self.dono && frente != self.h {
                    return self.sair();
                }
            }
            Aqui::Alarme(_) => {
                let _ = DestroyWindow(self.h);
                PostQuitMessage(0);
            }
            Aqui::Chegou => {
                while let Ok(t) = self.chega.try_recv() {
                    match t {
                        Traz::Aberto(a) if a.arquivo == self.arquivo => self.abriu(*a)?,
                        Traz::Pagina(de, n, c) if de == self.arquivo => {
                            self.paginas.insert(n, Some(Bitmap::new(c.w, c.h, c.pixels)));
                            self.pintar()?;
                        }
                        _ => {} // de um arquivo por onde as setas já passaram
                    }
                }
            }
            Aqui::Roda(q) => {
                let antes = self.rolagem;
                self.rolagem = (self.rolagem - q as f32 / 120.0 * 90.0).clamp(0.0, self.rola_ate());
                if self.rolagem != antes {
                    self.pintar()?;
                }
            }
            Aqui::Mouse(p) => {
                let em = p.map(|(x, y)| (x as f32 / self.k, y as f32 / self.k));
                let no = |r: Rect| em.is_some_and(|(x, y)| r.contains(x, y));
                let sobre = if no(self.botao_abrir()) {
                    1
                } else if no(self.botao_fechar()) {
                    2
                } else {
                    0
                };
                if std::mem::replace(&mut self.sobre, sobre) != sobre {
                    self.pintar()?;
                }
            }
            Aqui::Clicou => match self.sobre {
                1 => {
                    util::executar(&self.arquivo, "", false);
                    util::esperar_aberturas();
                    return self.sair();
                }
                2 => return self.sair(),
                _ => {}
            },
        }
        Ok(())
    }
    unsafe fn sair(&mut self) -> Result<()> {
        self.saindo = true;
        fade(&self.vidro.root, None, 0.0, Duration::from_millis(110), Duration::ZERO)?;
        SetTimer(Some(self.h), SAIR, 130, None);
        Ok(())
    }
    unsafe fn abriu(&mut self, a: Aberto) -> Result<()> {
        let (mw, mh) = self.cabe();
        (self.detalhe, self.data, self.rolagem) = (a.detalhe, a.data, 0.0);
        self.paginas.clear();
        let (mostra, (w, h)) = match a.conteudo {
            Conteudo::Imagem(c) => {
                let t = caber((c.w as f32 / self.k, c.h as f32 / self.k), (mw, mh));
                (Mostra::Imagem(Bitmap::new(c.w, c.h, c.pixels)), t)
            }
            Conteudo::Pdf(l) => {
                let w = mw.min(820.0);
                let uma = (w - 24.0) * l[0].1 / l[0].0 + 24.0;
                (Mostra::Pdf(l), (w, uma.clamp(300.0, mh.max(300.0))))
            }
            Conteudo::Texto(t) => {
                let w = mw.min(900.0);
                let l = linhas(&t, ((w - 40.0) / self.letra()) as usize, 20_000);
                let h = (l.len() as f32 * LINHA + 28.0).clamp(180.0, mh.max(180.0));
                (Mostra::Texto(l), (w, h))
            }
            Conteudo::Lista(l, _) => {
                let h = (l.len() as f32 * LINHA_DA_LISTA + 24.0).clamp(160.0, mh.clamp(160.0, 620.0));
                (Mostra::Lista(l), (560.0, h))
            }
            Conteudo::Cartao(i) => (Mostra::Cartao(i.map(|c| Bitmap::new(c.w, c.h, c.pixels))), (440.0, 250.0)),
        };
        self.mostra = mostra;
        self.tamanho = (w.round(), (h + CABECALHO).round());
        let (pw, ph) = ((self.tamanho.0 * self.k).ceil(), (self.tamanho.1 * self.k).ceil());
        let r = self.livre;
        let (x, y) = (r.left + (r.right - r.left - pw as i32) / 2, r.top + (r.bottom - r.top - ph as i32) / 2);
        self.vidro.resize_overlay(pw, ph)?;
        let forma = Shape {
            rect: rect(0.0, 0.0, pw, ph),
            radius: 14.0 * self.k,
        };
        self.vidro.move_to(forma, None)?;
        self.pintar()?;
        SetWindowPos(self.h, Some(HWND_TOPMOST), x, y, pw as i32, ph as i32, SWP_NOACTIVATE)?;
        APARECEU.store(true, SeqCst);
        if !std::mem::replace(&mut self.visivel, true) {
            self.vidro.show()?;
            fade(&self.vidro.root, Some(0.0), 1.0, Duration::from_millis(120), Duration::ZERO)?;
            go(
                &self.vidro.root,
                h!("Offset.Y"),
                Some(14.0 * self.k),
                0.0,
                Some(Spring::new(26.0, 1.0)),
                Duration::ZERO,
            )?;
            let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }
    /// A largura de uma letra do texto, que é das que têm todas a mesma.
    fn letra(&self) -> f32 {
        let s = &self.gfx.shared;
        s.set_family(letra_de_codigo(s));
        let w = s.measure("MMMMMMMMMM", 13.0, 400, None).0 / 10.0;
        s.set_family("");
        w.max(4.0)
    }
    fn botao_fechar(&self) -> Rect {
        rect(self.tamanho.0 - 44.0, 10.0, 32.0, 32.0)
    }
    fn botao_abrir(&self) -> Rect {
        rect(self.tamanho.0 - 44.0 - 8.0 - 72.0, 10.0, 72.0, 32.0)
    }
    /// Onde cada página fica, sem contar a rolagem.
    fn lugar_das_paginas(&self, l: &[(f32, f32)]) -> Vec<Rect> {
        let w = self.tamanho.0 - 24.0;
        let mut y = 12.0;
        l.iter()
            .map(|(pw, ph)| {
                let r = rect(12.0, y, w, w * ph / pw);
                y = r.bottom() + 12.0;
                r
            })
            .collect()
    }
    fn rola_ate(&self) -> f32 {
        let todo = match &self.mostra {
            Mostra::Pdf(l) => self.lugar_das_paginas(l).last().map_or(0.0, |r| r.bottom() + 12.0),
            Mostra::Texto(l) => l.len() as f32 * LINHA + 28.0,
            Mostra::Lista(l) => l.len() as f32 * LINHA_DA_LISTA + 24.0,
            _ => 0.0,
        };
        (todo - (self.tamanho.1 - CABECALHO)).max(0.0)
    }
    /// Pede as páginas à mostra e as vizinhas; as distantes saem da memória.
    fn paginas_a_mostra(&mut self) {
        let Mostra::Pdf(l) = &self.mostra else { return };
        let (de, ate) = (self.rolagem - 400.0, self.rolagem + self.tamanho.1 + 400.0);
        let perto: Vec<u32> = self
            .lugar_das_paginas(l)
            .iter()
            .enumerate()
            .filter(|(_, r)| r.bottom() > de && r.y < ate)
            .map(|(i, _)| i as u32)
            .collect();
        self.paginas.retain(|n, _| perto.contains(n));
        let largura = ((self.tamanho.0 - 24.0) * self.k) as u32;
        for n in perto {
            if let std::collections::hash_map::Entry::Vacant(v) = self.paginas.entry(n) {
                v.insert(None);
                let _ = self.pede.send(Pede::Pagina(n, largura));
            }
        }
    }
    fn pintar(&mut self) -> Result<()> {
        self.paginas_a_mostra();
        let c = &self.cores;
        let (w, h) = self.tamanho;
        let estilo = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        let e = |size, weight, color| estilo(size, weight, Align::Left, color);
        self.camada.paint(w, h, self.k, |p| {
            let nome = self.arquivo.rsplit('\\').next().unwrap_or(&self.arquivo);
            let largura = self.botao_abrir().x - 32.0;
            p.text(nome, rect(18.0, 8.0, largura, 20.0), e(14.0, 600, c.texto));
            p.text(&self.detalhe, rect(18.0, 27.0, largura, 17.0), e(12.0, 400, c.sutil));
            let (abrir, fechar) = (self.botao_abrir(), self.botao_fechar());
            p.fill(abrir, 10.0, if self.sobre == 1 { c.sobre_forte } else { c.sobre });
            p.text("Abrir", abrir, estilo(13.0, 600, Align::Center, c.texto));
            if self.sobre == 2 {
                p.fill(fechar, 10.0, c.sobre_forte);
            }
            p.icon('\u{E8BB}', fechar, 11.0, c.texto);

            let area = rect(0.0, CABECALHO, w, h - CABECALHO);
            p.clip(area);
            let topo = CABECALHO - self.rolagem;
            match &self.mostra {
                Mostra::Imagem(b) => {
                    // Nunca maior que o tamanho de verdade: esticada, perderia a nitidez
                    let (iw, ih) = (b.w as f32 / self.k, b.h as f32 / self.k);
                    p.image_fit(b, area.center(iw.min(area.w), ih.min(area.h)), 1.0);
                }
                Mostra::Pdf(l) => {
                    for (i, r) in self.lugar_das_paginas(l).into_iter().enumerate() {
                        let r = rect(r.x, r.y + topo, r.w, r.h);
                        if !p.sees(r) {
                            continue;
                        }
                        p.fill(r, 4.0, Color::WHITE);
                        if let Some(Some(b)) = self.paginas.get(&(i as u32)) {
                            p.image(b, r, 4.0, 1.0);
                        }
                    }
                }
                Mostra::Texto(l) => {
                    p.shared().set_family(letra_de_codigo(p.shared()));
                    let de = ((self.rolagem - 14.0) / LINHA).max(0.0) as usize;
                    for (i, t) in l.iter().enumerate().skip(de).take((area.h / LINHA) as usize + 2) {
                        p.text(t, rect(20.0, topo + 14.0 + i as f32 * LINHA, w - 24.0, LINHA), e(13.0, 400, c.texto));
                    }
                    p.shared().set_family("");
                }
                Mostra::Lista(l) => {
                    let de = ((self.rolagem - 12.0) / LINHA_DA_LISTA).max(0.0) as usize;
                    for (i, d) in l.iter().enumerate().skip(de).take((area.h / LINHA_DA_LISTA) as usize + 2) {
                        let y = topo + 12.0 + i as f32 * LINHA_DA_LISTA;
                        p.icon(
                            if d.pasta { '\u{E8B7}' } else { '\u{E8A5}' },
                            rect(18.0, y, 20.0, LINHA_DA_LISTA),
                            15.0,
                            if d.pasta { c.destaque } else { c.sutil },
                        );
                        p.text(&d.nome, rect(48.0, y, w - 48.0 - 100.0, LINHA_DA_LISTA), e(13.0, 400, c.texto));
                        if !d.pasta {
                            p.text(
                                &nucleo::converter::tamanho(d.tamanho),
                                rect(w - 98.0, y, 80.0, LINHA_DA_LISTA),
                                estilo(12.0, 400, Align::Right, c.sutil),
                            );
                        }
                    }
                    if l.is_empty() {
                        p.text("Vazia", area, estilo(14.0, 400, Align::Center, c.sutil));
                    }
                }
                Mostra::Cartao(i) => {
                    let r = rect(28.0, CABECALHO + 40.0, 128.0, 128.0);
                    match i {
                        Some(b) => p.image_fit(b, r, 1.0),
                        None => p.icon('\u{E8A5}', r, 72.0, c.sutil),
                    }
                    let texto = rect(184.0, CABECALHO + 74.0, w - 184.0 - 20.0, 20.0);
                    p.text("Sem prévia para este tipo", texto, e(14.0, 600, c.texto));
                    p.text(&self.data, rect(texto.x, texto.y + 24.0, texto.w, 20.0), e(12.5, 400, c.sutil));
                }
            }
            // Onde está a rolagem
            let ate = self.rola_ate();
            if ate > 0.0 {
                let tudo = area.h + ate;
                let t = (area.h * area.h / tudo).max(28.0);
                let y = area.y + 4.0 + (area.h - 8.0 - t) * (self.rolagem / ate);
                p.fill(rect(w - 8.0, y, 4.0, t), 2.0, c.sutil.alpha(0.5));
            }
            p.unclip();
        })
    }
}
