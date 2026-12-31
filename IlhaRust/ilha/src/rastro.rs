//! O rastro do mouse, numa thread só dele. Com o mouse parado ela dorme até o Windows avisar que ele mexeu;
//! mexendo, desenha no ritmo do monitor. A janela muda de lugar e de desenho numa chamada só: por isso não pisca.
use nucleo::rastro::{jeito, Rastro};
use smooth_shapes::color::Color;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lado da janela que acompanha o mouse, em pixels.
const LADO: i32 = 480;

pub struct RastroDoMouse {
    /// O que ele está desenhando: jeito, cor e escala.
    pub como: (String, Color, f32),
    janela: Arc<AtomicIsize>,
    parar: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
static PAUSADO: AtomicBool = AtomicBool::new(false);
/// A janela do rastro de agora, para acordá-lo.
static ATUAL: AtomicIsize = AtomicIsize::new(0);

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
/// Em tela cheia o rastro descansa.
pub fn pausar(sim: bool) {
    if PAUSADO.swap(sim, SeqCst) != sim {
        let h = HWND(ATUAL.load(SeqCst) as _);
        if !h.is_invalid() {
            let _ = unsafe { PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0)) };
        }
    }
}
impl RastroDoMouse {
    pub fn novo(nome: &str, cor: Color, escala: f32) -> Option<RastroDoMouse> {
        let qual = jeito(nome)?;
        let (alca, parar) = (Arc::new(AtomicIsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (janela, pare) = (alca.clone(), parar.clone());
        let thread = std::thread::spawn(move || {
            let rastro = Rastro::novo(qual, escala, mouse());
            if let Err(e) = unsafe { rodar(rastro, cor, &alca, &pare) } {
                crate::util::anotar(&format!("rastro do mouse: {e}"));
            }
            let _ = unsafe { avisar_movimento(HWND::default(), false) };
        });
        Some(RastroDoMouse {
            como: (nome.into(), cor, escala),
            janela,
            parar,
            thread: Some(thread),
        })
    }
}
impl Drop for RastroDoMouse {
    fn drop(&mut self) {
        self.parar.store(true, SeqCst);
        let h = HWND(self.janela.load(SeqCst) as _);
        if !h.is_invalid() {
            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        // O aviso de movimento é um só por programa: o próximo rastro começa depois que este largar
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
fn mouse() -> (f32, f32) {
    let (x, y) = crate::janelas::mouse();
    (x as f32, y as f32)
}
/// Pede (ou deixa de pedir) um aviso a cada movimento do mouse, esteja ele onde estiver.
unsafe fn avisar_movimento(h: HWND, sim: bool) -> Result<()> {
    let pedido = RAWINPUTDEVICE {
        usUsagePage: 1, // o mouse
        usUsage: 2,
        dwFlags: if sim { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if sim { h } else { HWND::default() },
    };
    RegisterRawInputDevices(&[pedido], size_of::<RAWINPUTDEVICE>() as u32)
}

unsafe fn rodar(mut rastro: Rastro, cor: Color, alca: &AtomicIsize, parar: &AtomicBool) -> Result<()> {
    let instancia = GetModuleHandleW(None)?;
    let classe = w!("Ilha.Rastro");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(janela),
        hInstance: instancia.into(),
        lpszClassName: classe,
        ..Default::default()
    });
    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    let h = CreateWindowExW(
        ex,
        classe,
        w!("Rastro do mouse"),
        WS_POPUP,
        0,
        0,
        LADO,
        LADO,
        None,
        None,
        Some(instancia.into()),
        None,
    )?;
    alca.store(h.0 as isize, SeqCst);
    ATUAL.store(h.0 as isize, SeqCst);
    let mut desenho = Desenho::novo()?;
    let mut m = MSG::default();
    while !parar.load(SeqCst) {
        // Dorme até o mouse mexer. Pausado, nem isso o acorda: num jogo o mouse avisa milhares de vezes por segundo
        avisar_movimento(h, !PAUSADO.load(SeqCst))?;
        loop {
            if GetMessageW(&mut m, None, 0, 0).0 <= 0 {
                return Ok(());
            }
            let mexeu = m.message == WM_INPUT && !PAUSADO.load(SeqCst);
            DispatchMessageW(&m);
            if m.message == WM_APP {
                avisar_movimento(h, !PAUSADO.load(SeqCst))?;
            }
            if mexeu {
                break;
            }
        }
        avisar_movimento(h, false)?;
        let mut antes = Instant::now();
        rastro.andar(mouse(), 0.0, LADO as f32);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        while !rastro.parado() && !PAUSADO.load(SeqCst) {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                DispatchMessageW(&m);
            }
            let dt = antes.elapsed();
            // Em monitores muito rápidos, um quadro sim e outro não já fica liso
            if dt >= Duration::from_millis(8) {
                antes = Instant::now();
                rastro.andar(mouse(), dt.as_secs_f32().min(0.1), LADO as f32);
                desenho.pintar(h, &rastro, cor)?;
            }
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        let _ = ShowWindow(h, SW_HIDE);
    }
    let _ = DestroyWindow(h);
    Ok(())
}

struct Desenho {
    dc: HDC,
    imagem: HBITMAP,
    antiga: HGDIOBJ,
    pixels: *mut u32,
}
impl Desenho {
    unsafe fn novo() -> Result<Desenho> {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: LADO,
                biHeight: -LADO, // de cima para baixo
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        let imagem = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0).inspect_err(|_| {
            let _ = DeleteDC(dc);
        })?;
        Ok(Desenho {
            dc,
            imagem,
            antiga: SelectObject(dc, imagem.into()),
            pixels: pixels as _,
        })
    }
    unsafe fn pintar(&mut self, h: HWND, r: &Rastro, cor: Color) -> Result<()> {
        let (x, y) = r.mouse();
        let canto = POINT {
            x: x as i32 - LADO / 2,
            y: y as i32 - LADO / 2,
        };
        // SAFETY: a imagem tem LADO × LADO pixels de 32 bits e vive tanto quanto `self`
        let pixels = std::slice::from_raw_parts_mut(self.pixels, (LADO * LADO) as usize);
        r.desenhar(pixels, LADO as usize, (canto.x as f32, canto.y as f32), cor);
        let mistura = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let tamanho = SIZE { cx: LADO, cy: LADO };
        UpdateLayeredWindow(
            h,
            None,
            Some(&canto),
            Some(&tamanho),
            Some(self.dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&mistura),
            ULW_ALPHA,
        )
    }
}
impl Drop for Desenho {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antiga);
            let _ = DeleteObject(self.imagem.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
