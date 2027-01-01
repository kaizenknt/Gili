//! Um widget solto na tela: tirado do dock, fica onde a pessoa largou, sempre à mostra. Cada um tem a própria janela.
//! Quem sabe o que ele mostra e o que fazer com os cliques é o dock.
use crate::evento::{enviar, Evento, NoDock, NoSolto};
use smooth_compose::glass::{fade, go, scale};
use smooth_compose::play::light;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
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
use windows::UI::Composition::{ContainerVisual, SpriteVisual};
use windows_numerics::{Matrix4x4, Vector2, Vector3};

/// O raio da luz que segue o mouse, em pixels.
const LUZ: f32 = 150.0;
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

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
    /// Dá a perspectiva ao que está dentro; e os dois eixos em que ele inclina.
    plano: ContainerVisual,
    giros: [ContainerVisual; 2],
    luz: SpriteVisual,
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
                let c = &gfx.compositor;
                let (plano, giros) = (c.CreateContainerVisual()?, [c.CreateContainerVisual()?, c.CreateContainerVisual()?]);
                for (g, eixo) in giros.iter().zip([v3(1.0, 0.0), v3(0.0, 1.0)]) {
                    g.SetRotationAxis(eixo)?;
                }
                let luz = c.CreateSpriteVisual()?;
                luz.SetBrush(&light(c, Color::WHITE.alpha(0.17))?)?;
                luz.SetSize(Vector2 { X: LUZ * 2.0, Y: LUZ * 2.0 })?;
                luz.SetOpacity(0.0)?;
                vidro.content.Children()?.InsertAtTop(&luz)?;
                giros[1].Children()?.InsertAtTop(&vidro.root)?;
                giros[0].Children()?.InsertAtTop(&giros[1])?;
                plano.Children()?.InsertAtTop(&giros[0])?;
                alvo.SetRoot(&plano)?;
                Ok((alvo, vidro, desenho, plano, giros, luz))
            };
            let (alvo, vidro, desenho, plano, giros, luz) = partes().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            Ok(Solto {
                janela: j,
                _alvo: alvo,
                vidro,
                plano,
                giros,
                luz,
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
        for v in std::iter::once(&self.plano).chain(&self.giros) {
            v.SetSize(Vector2 { X: lw, Y: lh })?;
            v.SetCenterPoint(v3(lw / 2.0, lh / 2.0))?;
        }
        // Visto do meio, de uma distância de três vezes o lado maior
        let longe = lw.max(lh) * 3.0;
        self.plano.SetTransformMatrix(Matrix4x4 {
            M11: 1.0,
            M22: 1.0,
            M33: 1.0,
            M31: -lw / 2.0 / longe,
            M32: -lh / 2.0 / longe,
            M34: -1.0 / longe,
            M44: 1.0,
            ..Default::default()
        })?;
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
    /// Olha para o mouse, que está neste ponto dela; `None` quando ele saiu: volta a ficar reto.
    pub fn olhar(&self, mouse: Option<(i32, i32)>) -> Result<()> {
        let (w, h) = (self.lugar.2.max(1) as f32, self.lugar.3.max(1) as f32);
        let (dx, dy) = mouse.map_or((0.0, 0.0), |(x, y)| {
            ((x as f32 / w * 2.0 - 1.0).clamp(-1.0, 1.0), (y as f32 / h * 2.0 - 1.0).clamp(-1.0, 1.0))
        });
        // Um comprido gira menos no lado comprido, para a beirada não sair da janela
        let solta = Some(Spring::new(11.0, 0.85));
        for (g, angulo) in self.giros.iter().zip([-dy * 7.0 * (w / h).min(1.0), dx * 7.0 * (h / w).min(1.0)]) {
            go(g, h!("RotationAngleInDegrees"), None, angulo, solta, Duration::ZERO)?;
        }
        let tamanho = if mouse.is_some() { 0.965 } else { 1.0 };
        scale(&self.giros[0], None, tamanho, solta, Duration::ZERO)?;
        if let Some((x, y)) = mouse {
            self.luz.SetOffset(v3(x as f32 - LUZ, y as f32 - LUZ))?;
        }
        fade(&self.luz, None, if mouse.is_some() { 1.0 } else { 0.0 }, Duration::from_millis(220), Duration::ZERO)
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
