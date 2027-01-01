//! Uma imagem solta na ilha para virar papel de parede: aparece na tela inteira, com as opções embaixo. É outra cópia do
//! programa (`--papel`), que fecha no fim, e com ela vai embora a memória da imagem.
use crate::midia::Capa;
use crate::{icones, janelas, modos, util, vigia};
use nucleo::cores::{cores, Cores};
use nucleo::nitidez::{self, Jeito};
use smooth_compose::glass::fade;
use smooth_compose::{Align, Bitmap, Gfx, Layer, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector3;

const PEDIDO: &str = "--papel";
/// O arquivo, entre aspas na linha de comando, não pode ter aspas; os nomes do Windows nunca têm.
pub fn receber(arquivos: Vec<String>) -> bool {
    let imagem = arquivos.into_iter().find(|a| nucleo::espiar::jeito(a) == nucleo::espiar::Jeito::Imagem);
    let Some(a) = imagem else { return false };
    vigia::outra_copia_com(format!("{PEDIDO} \"{a}\""), NORMAL_PRIORITY_CLASS);
    true
}
/// As que os modos e o Windows ainda usam ficam; as outras são cópias antigas.
fn guardar_em() -> PathBuf {
    let pasta = util::pasta().join("papeis");
    let _ = std::fs::create_dir_all(&pasta);
    let json = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let mut antigas: Vec<_> = std::fs::read_dir(&pasta).into_iter().flatten().flatten().map(|e| e.path()).collect();
    antigas.sort();
    antigas.pop(); // a que está na tela
    for a in antigas {
        let nome = a.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !json.contains(&nome) {
            let _ = std::fs::remove_file(a);
        }
    }
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    pasta.join(format!("papel-{agora}"))
}

/// O trabalho demorado avisa por aqui.
const CHEGOU: u32 = WM_APP + 1;
/// Quanto da melhora já foi feito, em milésimos.
static ANDOU: AtomicU32 = AtomicU32::new(0);
enum Veio {
    Aberta(Option<Capa>),
    Melhorada(Jeito, Option<Capa>),
    Pronto(bool),
}
thread_local!(static FILA: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(vec![]) });
unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE | WM_LBUTTONUP | WM_KEYDOWN | WM_TIMER | CHEGOU | WM_CLOSE => FILA.with_borrow_mut(|f| f.push((m, w, l))),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
#[derive(Clone, Copy, PartialEq)]
enum Botao {
    Preencher,
    Inteira,
    Nitida,
    Desenho,
    Foto,
    Cancelar,
    Aplicar,
}
const PAINEL: (f32, f32) = (760.0, 64.0);
fn botoes() -> [(Botao, Rect, &'static str); 7] {
    use Botao::*;
    let b = |x: f32, w: f32| rect(x, 14.0, w, 36.0);
    [
        (Preencher, b(14.0, 92.0), "Preencher"),
        (Inteira, b(108.0, 78.0), "Inteira"),
        (Nitida, b(204.0, 132.0), "Imagem nítida"),
        (Desenho, b(354.0, 84.0), "Desenho"),
        (Foto, b(440.0, 62.0), "Foto"),
        (Cancelar, b(540.0, 92.0), "Cancelar"),
        (Aplicar, b(640.0, 106.0), "Aplicar"),
    ]
}
struct Papel {
    h: HWND,
    cena: Layer,
    painel: Layer,
    cores: Cores,
    k: f32,
    tamanho: (f32, f32),
    arquivo: String,
    envia: Sender<Veio>,
    chega: Receiver<Veio>,
    original: Option<Rc<Bitmap>>,
    /// Com que jeito foi melhorada, e o resultado.
    melhor: Option<(Jeito, Rc<Bitmap>)>,
    falhou: bool,
    jeito: Jeito,
    preencher: bool,
    nitida: bool,
    trabalhando: bool,
    aplicando: bool,
    sobre: Option<Botao>,
}
pub fn ser(argumentos: &[String]) -> bool {
    let Some(i) = argumentos.iter().position(|a| a == PEDIDO) else { return false };
    let Some(arquivo) = argumentos.get(i + 1) else { return true };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Err(e) = rodar(arquivo.clone()) {
            util::anotar(&format!("papel de parede: {e}"));
        }
    }
    true
}
unsafe fn rodar(arquivo: String) -> Result<()> {
    let _fila = CreateDispatcherQueueController(DispatcherQueueOptions {
        dwSize: size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_STA,
    })?;
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let instancia = GetModuleHandleW(None)?;
    let classe = w!("Ilha.Papel");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(self::janela),
        hInstance: instancia.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: classe,
        ..Default::default()
    });
    let tela = janelas::tela_em(janelas::mouse()).0;
    let (l, t, r, b) = tela.area;
    let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
    let h = CreateWindowExW(
        ex,
        classe,
        w!("Papel de parede"),
        WS_POPUP,
        l,
        t,
        r - l,
        b - t,
        None,
        None,
        Some(instancia.into()),
        None,
    )?;
    let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &BOOL(1) as *const _ as _, 4);
    let gfx = Gfx::new()?;
    let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
    let raiz = gfx.compositor.CreateContainerVisual()?;
    alvo.SetRoot(&raiz)?;
    let (cena, painel) = (gfx.layer()?, gfx.layer()?);
    raiz.Children()?.InsertAtTop(&cena.visual)?;
    raiz.Children()?.InsertAtTop(&painel.visual)?;
    let k = tela.escala;
    let (w, a) = ((r - l) as f32 / k, (b - t) as f32 / k);
    painel.visual.SetOffset(Vector3 {
        X: ((w - PAINEL.0) / 2.0 * k).round(),
        Y: ((a - PAINEL.1 - 96.0) * k).round(),
        Z: 0.0,
    })?;
    let (envia, chega) = channel();
    let mut p = Papel {
        h,
        cena,
        painel,
        cores: cores(&crate::ler_config().unwrap_or_default(), crate::sistema()),
        k,
        tamanho: (w, a),
        arquivo,
        envia,
        chega,
        original: None,
        melhor: None,
        falhou: false,
        jeito: Jeito::Foto,
        preencher: true,
        nitida: false,
        trabalhando: false,
        aplicando: false,
        sobre: None,
    };
    p.pintar()?;
    p.pintar_painel()?;
    fade(&raiz, Some(0.0), 1.0, Duration::from_millis(180), Duration::ZERO)?;
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    let de = p.arquivo.clone();
    p.fazer(move || Veio::Aberta(abrir(&de, 4096).ok()));
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        DispatchMessageW(&m);
        for (m, w, l) in FILA.take() {
            p.tratar(m, w, l)?;
        }
    }
    Ok(())
}
impl Papel {
    /// Em outra thread, com a tela ainda respondendo.
    fn fazer(&self, f: impl FnOnce() -> Veio + Send + 'static) {
        let (envia, h) = (self.envia.clone(), self.h.0 as isize);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let _ = envia.send(f());
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), CHEGOU, WPARAM(0), LPARAM(0)) };
        });
    }
    fn a_mostra(&self) -> Option<&Rc<Bitmap>> {
        let melhor = self.melhor.as_ref().filter(|m| self.nitida && m.0 == self.jeito).map(|m| &m.1);
        melhor.or(self.original.as_ref())
    }
    fn pintar(&self) -> Result<()> {
        let (w, h) = self.tamanho;
        self.cena.paint(w, h, self.k, |p| {
            let tudo = rect(0.0, 0.0, w, h);
            p.fill(tudo, 0.0, Color::BLACK);
            match self.a_mostra() {
                Some(b) if self.preencher => p.image(b, tudo, 0.0, 1.0),
                Some(b) => p.image_fit(b, tudo, 1.0),
                None => {
                    let t = if self.falhou { "Não consegui abrir esta imagem." } else { "Abrindo..." };
                    p.text(t, tudo, texto(18.0, 400, Color::WHITE.alpha(0.7)));
                }
            }
        })
    }
    fn pintar_painel(&self) -> Result<()> {
        let c = &self.cores;
        let (w, h) = PAINEL;
        self.painel.paint(w, h, self.k, |p| {
            let tudo = rect(0.0, 0.0, w, h);
            p.fill(tudo, 22.0, c.solido.alpha(0.94));
            p.stroke(tudo, 22.0, 1.0, c.contorno);
            for (b, r, nome) in botoes() {
                let ligado = match b {
                    Botao::Preencher => self.preencher,
                    Botao::Inteira => !self.preencher,
                    Botao::Nitida => self.nitida,
                    Botao::Desenho => self.nitida && self.jeito == Jeito::Desenho,
                    Botao::Foto => self.nitida && self.jeito == Jeito::Foto,
                    Botao::Aplicar => true,
                    Botao::Cancelar => false,
                };
                let apagado = matches!(b, Botao::Desenho | Botao::Foto) && !self.nitida || b == Botao::Aplicar && !self.da_para_aplicar();
                let fundo = match (ligado && !apagado, self.sobre == Some(b) && !apagado) {
                    (true, _) => c.destaque,
                    (_, true) => c.sobre_forte,
                    _ => c.sobre,
                };
                p.fill(r, 18.0, fundo);
                if b == Botao::Nitida && self.trabalhando {
                    // Quanto falta, dentro do próprio botão
                    let parte = ANDOU.load(Relaxed) as f32 / 1000.0;
                    p.fill(r, 18.0, c.sobre_forte);
                    p.fill(rect(r.x, r.y, (r.w * parte).max(r.h), r.h), 18.0, c.destaque);
                }
                let claro = ligado && !apagado && c.destaque.contrast(Color::WHITE) < 2.4;
                let cor = match ligado && !apagado {
                    true if claro => Color::BLACK,
                    true => Color::WHITE,
                    false => c.texto.alpha(if apagado { 0.4 } else { 1.0 }),
                };
                let nome = match b {
                    Botao::Aplicar if self.aplicando => "Aplicando...",
                    Botao::Nitida if self.trabalhando => "Melhorando...",
                    _ => nome,
                };
                p.text(nome, r, texto(13.0, 600, cor));
            }
        })
    }
    fn da_para_aplicar(&self) -> bool {
        self.original.is_some() && !self.trabalhando && !self.aplicando
    }
    /// Se ainda não há uma versão nítida deste jeito, faz.
    fn melhorar(&mut self) {
        let Some(o) = self.original.clone().filter(|_| self.nitida && !self.trabalhando) else {
            return;
        };
        if self.melhor.as_ref().is_some_and(|m| m.0 == self.jeito) {
            return;
        }
        self.melhor = None;
        self.trabalhando = true;
        ANDOU.store(0, Relaxed);
        let (jeito, h) = (self.jeito, self.h.0 as isize);
        let tela = ((self.tamanho.0 * self.k) as u32, (self.tamanho.1 * self.k) as u32);
        let para = nitidez::tamanho((o.w, o.h), tela);
        let (bytes, de) = (o.bgra.clone(), (o.w, o.h));
        drop(o);
        unsafe { SetTimer(Some(self.h), 1, 120, None) };
        self.fazer(move || {
            let r = nitidez::melhorar(&bytes, de, para, jeito, |parte| {
                ANDOU.store((parte * 1000.0) as u32, Relaxed);
                unsafe { IsWindow(Some(HWND(h as _))) }.as_bool() // cancelaram: para na hora
            });
            Veio::Melhorada(jeito, r.map(|pixels| Capa { w: para.0, h: para.1, pixels }))
        });
    }
    fn aplicar(&mut self) {
        let Some(b) = self.a_mostra().cloned().filter(|_| self.da_para_aplicar()) else {
            return;
        };
        self.aplicando = true;
        let (arquivo, preencher, mudou) = (self.arquivo.clone(), self.preencher, !self.original.as_ref().is_some_and(|o| Rc::ptr_eq(o, &b)));
        let imagem = mudou.then(|| Capa {
            w: b.w,
            h: b.h,
            pixels: b.bgra.clone(),
        });
        self.fazer(move || Veio::Pronto(unsafe { gravar(&arquivo, imagem, preencher) }.is_ok()));
    }
    fn tratar(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        let ponto = ((l.0 & 0xFFFF) as i16 as f32 / self.k, (l.0 >> 16 & 0xFFFF) as i16 as f32 / self.k);
        let canto = ((self.tamanho.0 - PAINEL.0) / 2.0, self.tamanho.1 - PAINEL.1 - 96.0);
        let em = || {
            let achado = botoes().into_iter().find(|b| b.1.contains(ponto.0 - canto.0, ponto.1 - canto.1));
            achado.map(|b| b.0)
        };
        match m {
            WM_MOUSEMOVE => {
                let s = em();
                if std::mem::replace(&mut self.sobre, s) != s {
                    self.pintar_painel()?;
                }
            }
            WM_LBUTTONUP => match em() {
                Some(Botao::Cancelar) => self.sair(),
                Some(Botao::Aplicar) => self.aplicar(),
                Some(b) if !self.aplicando => {
                    match b {
                        Botao::Preencher => self.preencher = true,
                        Botao::Inteira => self.preencher = false,
                        Botao::Nitida => self.nitida = !self.nitida,
                        // Trocar no meio do trabalho deixaria o botão mentindo
                        Botao::Desenho if self.nitida && !self.trabalhando => self.jeito = Jeito::Desenho,
                        Botao::Foto if self.nitida && !self.trabalhando => self.jeito = Jeito::Foto,
                        _ => {}
                    }
                    self.melhorar();
                    self.pintar()?;
                }
                _ => {}
            },
            WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => self.sair(),
            WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => self.aplicar(),
            WM_CLOSE => self.sair(),
            CHEGOU => {
                while let Ok(v) = self.chega.try_recv() {
                    match v {
                        Veio::Aberta(c) => {
                            self.falhou = c.is_none();
                            self.jeito = c.as_ref().map_or(Jeito::Foto, parece);
                            self.original = c.map(|c| Bitmap::new(c.w, c.h, c.pixels));
                            self.melhorar();
                        }
                        Veio::Melhorada(j, c) => {
                            self.trabalhando = false;
                            self.nitida &= c.is_some();
                            self.melhor = c.map(|c| (j, Bitmap::new(c.w, c.h, c.pixels)));
                            let _ = unsafe { KillTimer(Some(self.h), 1) };
                        }
                        Veio::Pronto(true) => self.sair(),
                        Veio::Pronto(false) => self.aplicando = false,
                    }
                }
                self.pintar()?;
            }
            _ => {}
        }
        if m != WM_MOUSEMOVE {
            self.pintar_painel()?;
        }
        Ok(())
    }
    fn sair(&self) {
        unsafe {
            let _ = DestroyWindow(self.h);
            PostQuitMessage(0);
        }
    }
}
fn texto(size: f32, weight: u16, color: Color) -> TextStyle {
    TextStyle {
        size,
        weight,
        align: Align::Center,
        color,
        wrap: false,
    }
}
/// Um palpite, que a pessoa pode trocar: desenho tem muitos pontos iguais ao vizinho.
fn parece(c: &Capa) -> Jeito {
    let p = c.pixels.as_chunks::<4>().0;
    let perto = |a: &[u8; 4], b: &[u8; 4]| (0..3).all(|i| a[i].abs_diff(b[i]) <= 2);
    let (iguais, vistos) = p.windows(2).step_by(37).fold((0usize, 0usize), |n, v| (n.0 + perto(&v[0], &v[1]) as usize, n.1 + 1));
    if iguais * 100 > vistos * 62 {
        Jeito::Desenho
    } else {
        Jeito::Foto
    }
}
fn abrir(arquivo: &str, maior: u32) -> Result<Capa> {
    unsafe { crate::espiar::imagem(&HSTRING::from(arquivo), (maior, maior)) }
}
/// `imagem`: a melhorada. Sem ela, o próprio arquivo serve, copiado para não sumir se a pessoa o apagar.
unsafe fn gravar(arquivo: &str, imagem: Option<Capa>, preencher: bool) -> Result<()> {
    let base = guardar_em();
    let fim = Path::new(arquivo).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // O Windows só aceita estes como papel de parede
    let direto = matches!(fim.as_str(), "jpg" | "jpeg" | "png" | "bmp");
    let destino = match (imagem, direto) {
        (None, true) => {
            let d = base.with_extension(&fim);
            std::fs::copy(arquivo, &d).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            d
        }
        (i, _) => {
            let i = i.map_or_else(|| abrir(arquivo, 4096), Ok)?;
            let d = base.with_extension("png");
            em_png(&d, &i)?;
            d
        }
    };
    for (nome, valor) in [(w!("WallpaperStyle"), if preencher { w!("10") } else { w!("6") }), (w!("TileWallpaper"), w!("0"))] {
        let bytes = (valor.len() as u32 + 1) * 2;
        RegSetKeyValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop"), nome, REG_SZ.0, Some(valor.as_ptr() as _), bytes).ok()?;
    }
    modos::por_papel_agora(&destino.to_string_lossy());
    Ok(())
}
pub unsafe fn em_png(destino: &Path, c: &Capa) -> Result<()> {
    let fabrica = icones::fabrica()?;
    let s = fabrica.CreateStream()?;
    s.InitializeFromFilename(&HSTRING::from(destino), GENERIC_WRITE.0)?;
    let e = fabrica.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    e.Initialize(&s, WICBitmapEncoderNoCache)?;
    let mut quadro = None;
    e.CreateNewFrame(&mut quadro, std::ptr::null_mut())?;
    let q = quadro.ok_or(Error::from(E_FAIL))?;
    q.Initialize(None)?;
    q.SetSize(c.w, c.h)?;
    // Sem transparência: 24 bits
    let de = fabrica.CreateBitmapFromMemory(c.w, c.h, &GUID_WICPixelFormat32bppBGR, c.w * 4, &c.pixels)?;
    let mut formato = GUID_WICPixelFormat24bppBGR;
    q.SetPixelFormat(&mut formato)?;
    q.WriteSource(&WICConvertBitmapSource(&formato, &de)?, std::ptr::null())?;
    q.Commit()?;
    e.Commit()
}
