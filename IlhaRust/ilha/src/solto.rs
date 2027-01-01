//! Um widget solto na tela: tirado do dock, fica onde a pessoa largou, sempre à mostra. Cada um tem a própria janela.
//! Quem sabe o que ele mostra e o que fazer com os cliques é o dock.
use crate::evento::{enviar, Evento, NoDock, NoSolto};
use smooth_compose::glass::fade;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_shapes::color::Palette;
use smooth_shapes::rect;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows_numerics::Vector3;

thread_local!(static DENTRO: Cell<isize> = const { Cell::new(0) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |e| enviar(Evento::Dock(NoDock::Solto(h.0 as isize, e)));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if DENTRO.replace(h.0 as isize) != h.0 as isize {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            avisar(NoSolto::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            if DENTRO.get() == h.0 as isize {
                DENTRO.set(0);
            }
            avisar(NoSolto::MouseSaiu);
        }
        WM_LBUTTONDOWN => {
            SetCapture(h); // o arrasto continua mesmo com o mouse na frente da janela
            avisar(NoSolto::Apertou(x, y));
        }
        WM_LBUTTONDBLCLK => {
            SetCapture(h);
            avisar(NoSolto::Duplo(x, y));
        }
        WM_LBUTTONUP => {
            avisar(NoSolto::Soltou(x, y));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => avisar(NoSolto::Cancelou),
        WM_RBUTTONUP => avisar(NoSolto::Menu),
        WM_MOUSEWHEEL => avisar(NoSolto::Roda((w.0 >> 16) as u16 as i16 as i32)),
        WM_DISPLAYCHANGE | WM_DPICHANGED => avisar(NoSolto::Tela),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

pub struct Solto<C> {
    pub janela: HWND,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    pub desenho: Layer,
    pub disco: Option<crate::vivo::DiscoBotao>,
    pub chave: String,
    /// Qual da lista de widgets.
    pub qual: usize,
    /// A aparência dele (`nucleo::dock::VISUAIS`), e se o vidro já está com ela.
    pub visual: String,
    /// Canto e tamanho na tela, em pixels, e quantos pixels tem uma unidade do dock.
    lugar: (i32, i32, i32, i32),
    pub k: f32,
    raio: f32,
    visivel: bool,
    /// O que está pintado. Igual, não pinta de novo.
    pub pintado: Option<C>,
}
impl<C> Solto<C> {
    /// Nasce escondido.
    pub fn novo(gfx: &Rc<Gfx>, chave: String, qual: usize, visual: String, roupa: &(GlassStyle, Palette)) -> Result<Solto<C>> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Solto");
            RegisterClassW(&WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let j = CreateWindowExW(ex, classe, w!("Widget"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None)?;
            let sim = BOOL(1);
            for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK, DWMWA_TRANSITIONS_FORCEDISABLED] {
                let _ = DwmSetWindowAttribute(j, atributo, &sim as *const _ as _, 4);
            }
            let partes = || -> Result<_> {
                let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(j, true)?;
                let vidro = Glass::new(gfx, (1.0, 1.0))?;
                let desenho = gfx.layer()?;
                vidro.content.Children()?.InsertAtTop(&desenho.visual)?;
                vidro.style(&roupa.0, &roupa.1)?;
                vidro.show()?;
                alvo.SetRoot(&vidro.root)?;
                Ok((alvo, vidro, desenho))
            };
            let (alvo, vidro, desenho) = partes().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            Ok(Solto {
                janela: j,
                _alvo: alvo,
                vidro,
                desenho,
                disco: None,
                chave,
                qual,
                visual,
                lugar: (0, 0, 1, 1),
                k: 0.0,
                raio: 0.0,
                visivel: false,
                pintado: None,
            })
        }
    }
    pub fn vestir(&mut self, roupa: &(GlassStyle, Palette)) -> Result<()> {
        self.pintado = None;
        self.vidro.style(&roupa.0, &roupa.1)
    }
    /// As mesmas roupas em outra cor.
    pub fn recolorir(&mut self, p: &Palette) -> Result<()> {
        self.pintado = None;
        self.vidro.recolor(p, crate::tinta::TROCA)
    }
    pub fn lugar(&self) -> (i32, i32, i32, i32) {
        self.lugar
    }
    /// `borda`: do canto da janela até o desenho, e `raio`, em unidades do dock.
    pub fn medir(&mut self, (w, h): (i32, i32), k: f32, borda: f32, raio: f32) -> Result<()> {
        if (self.lugar.2, self.lugar.3, self.k, self.raio) == (w, h, k, raio) {
            return Ok(());
        }
        if self.k != k {
            self.pintado = None;
        }
        (self.lugar.2, self.lugar.3, self.k, self.raio) = (w, h, k, raio);
        let (lw, lh) = (w as f32, h as f32);
        self.vidro.resize_overlay(lw, lh)?;
        self.vidro.move_to(
            Shape {
                rect: rect(0.0, 0.0, lw, lh),
                radius: raio * k,
            },
            None,
        )?;
        let b = (borda * k).round();
        self.desenho.visual.SetOffset(Vector3 { X: b, Y: b, Z: 0.0 })?;
        self.colocar();
        Ok(())
    }
    pub fn por(&mut self, x: i32, y: i32) {
        if (self.lugar.0, self.lugar.1) != (x, y) {
            (self.lugar.0, self.lugar.1) = (x, y);
            self.colocar();
        }
    }
    /// Sem mudar quem está na frente: um menu aberto não pode ir para trás dele.
    fn colocar(&self) {
        let (x, y, w, h) = self.lugar;
        let _ = unsafe { SetWindowPos(self.janela, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) };
    }
    pub fn mostrar(&mut self, sim: bool) -> Result<()> {
        if std::mem::replace(&mut self.visivel, sim) == sim {
            return Ok(());
        }
        if sim {
            fade(&self.vidro.root, Some(0.0), 1.0, Duration::from_millis(130), Duration::ZERO)?;
        }
        let _ = unsafe { ShowWindow(self.janela, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        Ok(())
    }
    pub fn visivel(&self) -> bool {
        self.visivel
    }
    /// Na mão de quem arrasta, um pouco transparente.
    pub fn erguer(&self, sim: bool) -> Result<()> {
        fade(&self.vidro.root, None, if sim { 0.86 } else { 1.0 }, Duration::from_millis(110), Duration::ZERO)
    }
}
impl<C> Drop for Solto<C> {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.janela) };
    }
}
