//! A imagem de uma janela minimizada indo até o ícone dela. Roda numa thread só dela, que dorme entre um voo e outro.
use crate::janelas::tela_em;
use nucleo::estilo::{caminho, Saida};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Matrix3x2;

pub struct Pedido {
    pub janela: isize,
    /// Onde estava e para onde vai, em pixels da tela.
    pub de: [f32; 4],
    pub para: [f32; 4],
    pub saida: Saida,
    pub ms: u32,
}
/// A janela da thread, e o pedido que ela ainda não pegou. Um novo toma o lugar do anterior.
#[derive(Default)]
struct Caixa {
    thread: AtomicIsize,
    pedido: Mutex<Option<Pedido>>,
    fechar: AtomicBool,
}
pub struct Voo(Arc<Caixa>);

const CHEGOU: u32 = WM_APP + 1;

impl Voo {
    pub fn novo() -> Voo {
        let caixa = Arc::new(Caixa::default());
        let dela = caixa.clone();
        std::thread::spawn(move || {
            if let Err(e) = unsafe { rodar(&dela) } {
                crate::util::anotar(&format!("animação de minimizar: {e}"));
            }
            dela.thread.store(0, SeqCst);
        });
        Voo(caixa)
    }
    pub fn voar(&self, p: Pedido) {
        *self.0.pedido.lock().unwrap_or_else(|x| x.into_inner()) = Some(p);
        self.avisar(CHEGOU);
    }
    fn avisar(&self, m: u32) {
        let h = self.0.thread.load(SeqCst);
        if h != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(0)) };
        }
    }
}
impl Drop for Voo {
    fn drop(&mut self) {
        self.0.fechar.store(true, SeqCst);
        self.avisar(WM_CLOSE);
    }
}
unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// Uma janela por cima de tudo, em que os cliques não param, para imagens vivas de outras janelas.
pub struct Palco {
    pub janela: HWND,
    dev: IDCompositionDesktopDevice,
    raiz: IDCompositionVisual2,
    _alvo: IDCompositionTarget,
}
impl Palco {
    pub unsafe fn novo(nome: PCWSTR) -> Result<Palco> {
        let instancia = GetModuleHandleW(None)?;
        let classe = w!("Ilha.Voo");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(janela),
            hInstance: instancia.into(),
            lpszClassName: classe,
            ..Default::default()
        });
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let h = CreateWindowExW(ex, classe, nome, WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None)?;
        let partes = || -> Result<Palco> {
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
            let sim = BOOL(1);
            for a in [DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_EXCLUDED_FROM_PEEK] {
                let _ = DwmSetWindowAttribute(h, a, &sim as *const _ as _, 4);
            }
            let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let alvo = dev.CreateTargetForHwnd(h, true)?;
            let raiz = dev.CreateVisual()?;
            alvo.SetRoot(&raiz)?;
            Ok(Palco {
                janela: h,
                dev,
                raiz,
                _alvo: alvo,
            })
        };
        partes().inspect_err(|_| {
            let _ = DestroyWindow(h);
        })
    }
}
unsafe fn rodar(caixa: &Caixa) -> Result<()> {
    let palco = Palco::novo(w!("Animação de minimizar"))?;
    let h = palco.janela;
    caixa.thread.store(h.0 as isize, SeqCst);
    if caixa.fechar.load(SeqCst) {
        let _ = DestroyWindow(h);
        return Ok(()); // mudou de estilo antes de a thread nascer
    }
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        DispatchMessageW(&m);
        while let Some(p) = pegar(caixa) {
            if !palco.voar(&p, caixa) {
                return Ok(());
            }
        }
    }
    Ok(())
}
fn pegar(caixa: &Caixa) -> Option<Pedido> {
    caixa.pedido.lock().unwrap_or_else(|x| x.into_inner()).take()
}

/// A imagem viva da janela, que se pode esticar para um lado só. Não está na documentação do Windows,
/// mas é do que o Alt+Tab dele é feito; sem ela, a imagem comum serve, só que sem afinar.
type Compartilhada = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
fn compartilhada() -> Option<Compartilhada> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Compartilhada>(f))
    }
}
pub struct Imagem {
    id: isize,
    folha: Option<IDCompositionVisual2>,
    pub tamanho: (f32, f32),
}
impl Palco {
    pub unsafe fn imagem(&self, h: isize) -> Option<Imagem> {
        let de = HWND(h as _);
        let id = DwmRegisterThumbnail(self.janela, de).ok()?;
        let t = DwmQueryThumbnailSourceSize(id).unwrap_or_default();
        if t.cx <= 0 || t.cy <= 0 {
            let _ = DwmUnregisterThumbnail(id);
            return None;
        }
        let tamanho = (t.cx as f32, t.cy as f32);
        let inteira = RECT {
            left: 0,
            top: 0,
            right: t.cx,
            bottom: t.cy,
        };
        if let Some(f) = compartilhada() {
            const EM_3D: u32 = 0x400_0000;
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | EM_3D,
                rcDestination: inteira,
                rcSource: inteira,
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            let (mut v, mut outra) = (std::ptr::null_mut(), 0isize);
            if f(self.janela, de, 2, &p, self.dev.as_raw(), &mut v, &mut outra).is_ok() && !v.is_null() {
                let v = IUnknown::from_raw(v);
                let folha = (|| -> Result<_> {
                    let folha = self.dev.CreateVisual()?;
                    folha.AddVisual(&v.cast::<IDCompositionVisual2>()?, false, None)?;
                    self.raiz.AddVisual(&folha, false, None)?;
                    Ok(folha)
                })();
                if let Ok(folha) = folha {
                    let _ = DwmUnregisterThumbnail(id);
                    return Some(Imagem {
                        id: outra,
                        folha: Some(folha),
                        tamanho,
                    });
                }
                let _ = DwmUnregisterThumbnail(outra);
            }
        }
        Some(Imagem { id, folha: None, tamanho })
    }
    /// `[x, y, largura, altura]` a partir do canto da janela do palco.
    pub unsafe fn por(&self, i: &Imagem, [x, y, w, h]: [f32; 4], forca: f32) {
        let (iw, ih) = i.tamanho;
        match &i.folha {
            Some(f) => {
                let _ = f.SetTransform2(&Matrix3x2 {
                    M11: w / iw,
                    M12: 0.0,
                    M21: 0.0,
                    M22: h / ih,
                    M31: x,
                    M32: y,
                });
                if let Ok(f) = f.cast::<IDCompositionVisual3>() {
                    let _ = f.SetOpacity2(forca);
                }
                let _ = self.dev.Commit();
            }
            None => {
                let k = (w / iw).min(h / ih);
                let (lw, lh) = (iw * k, ih * k);
                let (l, t) = (x + (w - lw) / 2.0, y + (h - lh) / 2.0);
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY,
                    rcDestination: RECT {
                        left: l as i32,
                        top: t as i32,
                        right: (l + lw) as i32,
                        bottom: (t + lh) as i32,
                    },
                    opacity: (forca * 255.0) as u8,
                    fVisible: true.into(),
                    ..Default::default()
                };
                let _ = DwmUpdateThumbnailProperties(i.id, &p);
            }
        }
    }
    /// Falso quando é para a thread terminar.
    unsafe fn voar(&self, p: &Pedido, caixa: &Caixa) -> bool {
        let meio = ((p.de[0] + p.de[2] / 2.0) as i32, (p.de[1] + p.de[3] / 2.0) as i32);
        let (l, t, r, b) = tela_em(meio).0.area;
        let _ = SetWindowPos(self.janela, Some(HWND_TOPMOST), l, t, r - l, b - t, SWP_NOACTIVATE);
        let Some(i) = self.imagem(p.janela) else {
            crate::util::anotar("animação de minimizar: o Windows não deu a imagem da janela");
            return true;
        };
        let aqui = |r: [f32; 4]| [r[0] - l as f32, r[1] - t as f32, r[2], r[3]];
        let (de, para) = (aqui(p.de), aqui(p.para));
        self.por(&i, de, 1.0);
        let _ = ShowWindow(self.janela, SW_SHOWNOACTIVATE);
        let (inicio, total) = (Instant::now(), p.ms as f32 / 1000.0);
        let mut continua = true;
        loop {
            let q = inicio.elapsed().as_secs_f32() / total;
            // Outra janela foi minimizada, ou esta já voltou: não faz ninguém esperar
            let outra = caixa.pedido.lock().unwrap_or_else(|x| x.into_inner()).is_some();
            // (o aviso chega um instante antes de ela constar como minimizada)
            let voltou = inicio.elapsed() > Duration::from_millis(60) && !IsIconic(HWND(p.janela as _)).as_bool();
            if q >= 1.0 || outra || voltou {
                break;
            }
            let (onde, forca) = caminho(p.saida, de, para, q);
            self.por(&i, onde, forca);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    continua = false;
                }
                DispatchMessageW(&m);
            }
            if !continua {
                break;
            }
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        let _ = ShowWindow(self.janela, SW_HIDE);
        self.tirar(&i);
        continua
    }
    pub unsafe fn tirar(&self, i: &Imagem) {
        if let Some(f) = &i.folha {
            let _ = self.raiz.RemoveVisual(f);
        }
        let _ = DwmUnregisterThumbnail(i.id);
        let _ = self.dev.Commit();
    }
}
