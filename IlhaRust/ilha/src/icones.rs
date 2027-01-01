//! Os ícones dos programas, lidos em outra thread: abrir um arquivo num disco lento não trava o dock.
use crate::ajudante::Ajudante;
use crate::evento::{enviar, Evento};
use crate::midia::Capa;
use smooth_compose::Bitmap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Pedido = (String, u32, isize, u32);
/// Os pedidos da pesquisa valem só enquanto ela é a mesma: a cada letra os resultados mudam.
static VEZ: AtomicU32 = AtomicU32::new(1);
pub fn desistir() {
    VEZ.fetch_add(1, SeqCst);
}
/// Começo do nome quando só a janela sabe o ícone; depois vem o número dela.
pub const DA_JANELA: &str = "janela:";
/// Começo do nome quando se quer ver o conteúdo do arquivo (a foto, a primeira página), e não só o tipo dele.
pub const MINIATURA: &str = "mini:";

pub fn pedir(caminho: String, tamanho: u32) {
    pedir_com_janela(caminho, tamanho, 0);
}
/// Como `pedir`, mas quem pediu pode desistir.
pub fn pedir_por_agora(caminho: String, tamanho: u32) {
    enfileirar((caminho, tamanho, 0, VEZ.load(SeqCst)));
}
/// A resposta chega como `Evento::Icone`; `None` quando não há ícone. `janela`: uma do programa, para o caso de
/// o arquivo dele não ter um; 0 se nenhuma está aberta.
pub fn pedir_com_janela(caminho: String, tamanho: u32, janela: isize) {
    enfileirar((caminho, tamanho, janela, 0));
}
fn enfileirar(pedido: Pedido) {
    let mut fila = FILA.lock().unwrap_or_else(|x| x.into_inner());
    let Some(pedido) = (match &*fila {
        Some(f) => f.send(pedido).err().map(|e| e.0),
        None => Some(pedido),
    }) else {
        return;
    };
    let (envia, recebe) = channel();
    let _ = envia.send(pedido);
    *fila = Some(envia);
    drop(fila);
    thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut ajudante = None;
        while let Some((caminho, tamanho, janela, vez)) = proximo(&recebe) {
            if vez != 0 && vez != VEZ.load(SeqCst) {
                continue;
            }
            let imagem = perguntar(&mut ajudante, &caminho, tamanho, janela);
            enviar(Evento::Icone(caminho, imagem));
        }
        if com {
            CoUninitialize();
        }
    });
}
/// Pelo ajudante; se ele não abre, aqui mesmo. Se ele caiu com este arquivo, este fica sem imagem e o próximo tem outro.
unsafe fn perguntar(ajudante: &mut Option<Ajudante>, caminho: &str, tamanho: u32, janela: isize) -> Option<Capa> {
    if ajudante.is_none() {
        *ajudante = Ajudante::novo().ok();
    }
    let Some(a) = ajudante else {
        return ler(caminho, tamanho, janela).ok();
    };
    a.icone(caminho, tamanho, janela).unwrap_or_else(|e| {
        crate::util::anotar(&format!("ajudante caiu em {caminho}: {e}"));
        *ajudante = None;
        None
    })
}
/// Quem lê os ícones, enquanto houver o que ler.
static FILA: Mutex<Option<Sender<Pedido>>> = Mutex::new(None);
/// Depois de um tempo sem pedidos a thread termina, e com ela o que o Windows guardou para ela.
fn proximo(recebe: &Receiver<Pedido>) -> Option<Pedido> {
    if let Ok(p) = recebe.recv_timeout(Duration::from_secs(10)) {
        return Some(p);
    }
    let mut fila = FILA.lock().unwrap_or_else(|x| x.into_inner());
    // Um pedido pode ter entrado neste instante
    let ultimo = recebe.try_recv().ok();
    if ultimo.is_none() {
        *fila = None;
    }
    ultimo
}

/// De que tamanho pedir um ícone que aparece com `lado` unidades numa tela de escala `k`. Maior que isso só gastaria
/// memória: ele seria encolhido a cada pintura.
pub fn para(lado: f32, k: f32) -> u32 {
    let precisa = (lado * k).ceil() as u32;
    [48, 64, 96, 128].into_iter().find(|t| *t >= precisa).unwrap_or(256)
}
/// O mesmo ícone pode ter sido pedido em dois tamanhos: fica o maior.
pub fn melhor(nova: &Option<Rc<Bitmap>>, atual: &Option<Rc<Bitmap>>) -> bool {
    match (nova, atual) {
        (Some(n), Some(a)) => n.w > a.w,
        (n, None) => n.is_some(),
        _ => false,
    }
}
/// A miniatura de um arquivo, já, para quem está numa thread própria.
pub fn agora(arquivo: &str, tamanho: u32) -> Option<Capa> {
    Ajudante::novo().ok()?.icone(&format!("{MINIATURA}{arquivo}"), tamanho, 0).ok()?
}
pub unsafe fn fabrica() -> Result<IWICImagingFactory> {
    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
}
/// O trabalho em si, feito dentro do ajudante.
pub unsafe fn ler(caminho: &str, tamanho: u32, janela: isize) -> Result<Capa> {
    if let Some(arquivo) = caminho.strip_prefix(MINIATURA) {
        return do_windows(&fabrica()?, arquivo, tamanho, SIIGBF_BIGGERSIZEOK);
    }
    let baixo = caminho.to_lowercase();
    if baixo.ends_with(".jpg") || baixo.ends_with(".png") {
        return crate::capturas::reduzir(std::path::Path::new(caminho)); // a capa de um jogo
    }
    let fabrica = fabrica()?;
    if let Some(h) = caminho.strip_prefix(DA_JANELA).and_then(|h| h.parse().ok()) {
        return da_janela(&fabrica, h);
    }
    if let Some(c) = crate::icone_direto::icone(caminho, tamanho) {
        return Ok(c);
    }
    if !baixo.starts_with("shell:") {
        // O arquivo não tem ícone: o da janela é melhor que o genérico do Windows
        if let Ok(c) = da_janela(&fabrica, janela) {
            return Ok(c);
        }
    }
    // Apps da Loja, pastas, atalhos e o resto
    do_windows(&fabrica, caminho, tamanho, SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY).or_else(|_| da_janela(&fabrica, janela))
}
/// O ícone que a própria janela usa.
unsafe fn da_janela(fabrica: &IWICImagingFactory, janela: isize) -> Result<Capa> {
    let h = HWND(janela as _);
    if janela == 0 {
        return Err(E_FAIL.into());
    }
    let mut icone = 0usize;
    // Grande, pequeno do sistema e pequeno; um programa travado não segura a fila
    for qual in [1, 2, 0] {
        if icone == 0 {
            SendMessageTimeoutW(h, WM_GETICON, WPARAM(qual), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut icone));
        }
    }
    for qual in [GCLP_HICON, GCLP_HICONSM] {
        if icone == 0 {
            icone = GetClassLongPtrW(h, qual);
        }
    }
    if icone == 0 {
        return Err(E_FAIL.into());
    }
    pixels(&fabrica.CreateBitmapFromHICON(HICON(icone as _))?.cast()?)
}
unsafe fn do_windows(fabrica: &IWICImagingFactory, caminho: &str, tamanho: u32, jeito: SIIGBF) -> Result<Capa> {
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(caminho), None)?;
    let lado = tamanho as i32;
    let bitmap = item.GetImage(SIZE { cx: lado, cy: lado }, jeito)?;
    let imagem = fabrica.CreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), WICBitmapUsePremultipliedAlpha);
    let _ = DeleteObject(bitmap.into());
    ate(fabrica, &imagem?.cast()?, tamanho)
}
/// Os pixels, com a imagem reduzida se um lado dela passa de `tamanho`: cada uma fica na memória.
pub unsafe fn ate(fabrica: &IWICImagingFactory, imagem: &IWICBitmapSource, tamanho: u32) -> Result<Capa> {
    let (mut w, mut h) = (0, 0);
    imagem.GetSize(&mut w, &mut h)?;
    if w.max(h) <= tamanho {
        return pixels(imagem);
    }
    let menor = fabrica.CreateBitmapScaler()?;
    let lado = |a: u32| (a * tamanho / w.max(h)).max(1);
    menor.Initialize(imagem, lado(w), lado(h), WICBitmapInterpolationModeFant)?;
    pixels(&menor.cast()?)
}
/// Pixels BGRA já multiplicados pela transparência.
pub unsafe fn pixels(imagem: &IWICBitmapSource) -> Result<Capa> {
    let imagem = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, imagem)?;
    let (mut w, mut h) = (0, 0);
    imagem.GetSize(&mut w, &mut h)?;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    imagem.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
    Ok(Capa { w, h, pixels })
}

/// Uma imagem que veio da internet, reduzida para `largura`.
pub unsafe fn reduzida(bytes: &[u8], largura: u32) -> Result<Capa> {
    let f = fabrica()?;
    let s = f.CreateStream()?;
    s.InitializeFromMemory(bytes)?;
    let q = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    q.GetSize(&mut w, &mut h)?;
    let k = (largura as f32 / w.max(1) as f32).min(1.0);
    let lado = |v: u32| ((v as f32 * k) as u32).max(1);
    let menor = f.CreateBitmapScaler()?;
    menor.Initialize(&q, lado(w), lado(h), WICBitmapInterpolationModeFant)?;
    pixels(&menor.cast()?)
}
