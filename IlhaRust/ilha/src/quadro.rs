//! Uma janela nossa pintada pelo compositor: as barras de tarefas, o menu Iniciar, o painel lateral,
//! o relógio na tela e a camada das animações. O que acontece nela chega como `Evento::Quadro`.
use crate::evento::{enviar, Evento, NoQuadro};
use crate::reserva;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Gfx, Layer};
use smooth_motion::Spring;
use smooth_shapes::color::{rgb, Color};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qual {
    Tarefas = 1,
    Lateral = 2,
    Iniciar = 3,
    Relogio = 4,
    Efeitos = 5,
    Medidor = 6,
    Minimizados = 7,
    Alternador = 8,
    Recorte = 9,
    Horario = 10,
    Pasta = 11,
    Tinta = 12,
    Palco = 13,
    Elenco = 14,
}
impl Qual {
    fn nome(self) -> PCWSTR {
        match self {
            Qual::Tarefas => w!("Barra de tarefas"),
            Qual::Lateral => w!("Painel lateral"),
            Qual::Iniciar => w!("Iniciar"),
            Qual::Relogio => w!("Relógio na tela"),
            Qual::Efeitos => w!("Animações"),
            Qual::Medidor => w!("Medidor do jogo"),
            Qual::Minimizados => w!("Programas minimizados"),
            Qual::Alternador => w!("Trocar de janela"),
            Qual::Recorte => w!("Escolher na tela"),
            Qual::Horario => w!("Relógio e calendário"),
            Qual::Pasta => w!("Pasta do dock"),
            Qual::Tinta => w!("Cor da música"),
            Qual::Palco => w!("Tela da música"),
            Qual::Elenco => w!("Palco"),
        }
    }
    /// Só para ver: os cliques passam direto.
    fn so_de_ver(self) -> bool {
        matches!(self, Qual::Relogio | Qual::Efeitos | Qual::Medidor | Qual::Tinta)
    }
    fn com_teclado(self) -> bool {
        matches!(self, Qual::Iniciar | Qual::Recorte | Qual::Palco)
    }
}

thread_local!(static DENTRO: Cell<isize> = const { Cell::new(0) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let qual = match GetWindowLongPtrW(h, GWLP_USERDATA) {
        1 => Qual::Tarefas,
        2 => Qual::Lateral,
        3 => Qual::Iniciar,
        4 => Qual::Relogio,
        5 => Qual::Efeitos,
        6 => Qual::Medidor,
        7 => Qual::Minimizados,
        8 => Qual::Alternador,
        9 => Qual::Recorte,
        10 => Qual::Horario,
        11 => Qual::Pasta,
        12 => Qual::Tinta,
        13 => Qual::Palco,
        14 => Qual::Elenco,
        _ => return DefWindowProcW(h, m, w, l), // ainda nascendo
    };
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |e| enviar(Evento::Quadro(qual, e));
    match m {
        WM_SETCURSOR if qual == Qual::Recorte => {
            SetCursor(LoadCursorW(None, IDC_CROSS).ok());
            return LRESULT(1);
        }
        WM_MOUSEACTIVATE if !qual.com_teclado() => return LRESULT(MA_NOACTIVATE as isize),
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
            avisar(NoQuadro::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            if DENTRO.get() == h.0 as isize {
                DENTRO.set(0);
            }
            avisar(NoQuadro::MouseSaiu);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => avisar(NoQuadro::Apertou(x, y)),
        WM_LBUTTONUP => avisar(NoQuadro::Soltou(x, y)),
        WM_MBUTTONUP => avisar(NoQuadro::Meio(x, y)),
        WM_RBUTTONUP => avisar(NoQuadro::Menu(x, y)),
        WM_MOUSEWHEEL => avisar(NoQuadro::Roda((w.0 >> 16) as u16 as i16 as i32)),
        WM_KEYDOWN => avisar(NoQuadro::Tecla(w.0 as u16)),
        WM_CHAR => match char::from_u32(w.0 as u32) {
            Some(c) => avisar(NoQuadro::Letra(c)),
            None => return DefWindowProcW(h, m, w, l),
        },
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => avisar(NoQuadro::Perdeu),
        WM_CLOSE => avisar(NoQuadro::Perdeu), // Alt+F4 fecha o menu, não o programa
        WM_TIMER => avisar(NoQuadro::Alarme(w.0)),
        WM_TIMECHANGE => avisar(NoQuadro::Hora),
        WM_POWERBROADCAST => {
            avisar(NoQuadro::Hora);
            return LRESULT(1);
        }
        _ if reserva::mudou_de_lugar(m, w) => avisar(NoQuadro::Lugar),
        _ if reserva::explorador_reiniciou(m) => avisar(NoQuadro::Registrar),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

pub struct Quadro {
    pub janela: HWND,
    _alvo: DesktopWindowTarget,
    pub raiz: ContainerVisual,
    pub camada: Layer,
    geracao: u64,
    /// Canto e tamanho na tela, em pixels.
    pub lugar: Cell<(i32, i32, i32, i32)>,
    visivel: Cell<bool>,
}
impl Quadro {
    /// Nasce escondido.
    pub fn novo(gfx: &Rc<Gfx>, qual: Qual) -> Result<Quadro> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Quadro");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let mut ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW;
            if !qual.com_teclado() {
                ex |= WS_EX_NOACTIVATE;
            }
            if !matches!(qual, Qual::Relogio | Qual::Tinta | Qual::Palco | Qual::Elenco) {
                ex |= WS_EX_TOPMOST; // estes ficam embaixo das janelas, ou no meio delas
            }
            if qual.so_de_ver() {
                ex |= WS_EX_TRANSPARENT | WS_EX_LAYERED;
            }
            let j = CreateWindowExW(ex, classe, qual.nome(), WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None)?;
            let partes = || -> Result<_> {
                if qual.so_de_ver() {
                    SetLayeredWindowAttributes(j, COLORREF(0), 255, LWA_ALPHA)?;
                }
                let sim = BOOL(1);
                let _ = DwmSetWindowAttribute(j, DWMWA_EXCLUDED_FROM_PEEK, &sim as *const _ as _, 4);
                // Aparece e some na hora: quem anima somos nós
                let _ = DwmSetWindowAttribute(j, DWMWA_TRANSITIONS_FORCEDISABLED, &sim as *const _ as _, 4);
                let alvo = gfx
                    .compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(j, !matches!(qual, Qual::Alternador | Qual::Elenco))?; // neles, esse lugar é das imagens
                let raiz = gfx.compositor.CreateContainerVisual()?;
                let camada = gfx.layer()?;
                raiz.Children()?.InsertAtTop(&camada.visual)?;
                alvo.SetRoot(&raiz)?;
                Ok((alvo, raiz, camada))
            };
            let (alvo, raiz, camada) = partes().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            SetWindowLongPtrW(j, GWLP_USERDATA, qual as isize);
            Ok(Quadro {
                janela: j,
                _alvo: alvo,
                raiz,
                camada,
                geracao: gfx.generation(),
                lugar: Cell::new((0, 0, 1, 1)),
                visivel: Cell::new(false),
            })
        }
    }
    /// A placa de vídeo ainda é a mesma de quando nasceu?
    pub fn serve(&self, gfx: &Gfx) -> bool {
        self.geracao == gfx.generation()
    }
    pub fn colocar(&self, x: i32, y: i32, w: i32, h: i32) -> Result<()> {
        if self.lugar.replace((x, y, w, h)) != (x, y, w, h) {
            unsafe { SetWindowPos(self.janela, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER)? };
        }
        Ok(())
    }
    pub fn mostrar(&self, sim: bool) {
        if self.visivel.replace(sim) != sim {
            unsafe {
                let _ = ShowWindow(self.janela, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }
    pub fn visivel(&self) -> bool {
        self.visivel.get()
    }
    /// O que ela disser daqui em diante não interessa.
    fn calar(&self) {
        unsafe {
            SetWindowLongPtrW(self.janela, GWLP_USERDATA, 0);
            let _ = EnableWindow(self.janela, false);
        }
    }
    /// Some aos poucos, já sem receber nada. `desce`: quanto, em pixels.
    pub fn despedir(&self, desce: f32) -> Result<()> {
        self.calar();
        fade(&self.raiz, None, 0.0, Duration::from_millis(110), Duration::ZERO)?;
        if desce == 0.0 {
            return Ok(());
        }
        go(&self.raiz, h!("Offset.Y"), None, desce, Some(Spring::new(26.0, 1.0)), Duration::ZERO)
    }
    pub fn alarme(&self, id: usize, ms: u32) {
        crate::janelas::alarme(self.janela, id, ms);
    }
    pub fn desligar(&self, id: usize) {
        let _ = unsafe { KillTimer(Some(self.janela), id) };
    }
    /// Vem para a frente com o teclado. O Windows só deixa quem "tem a vez": a janela em uso empresta a dela.
    pub fn focar(&self) {
        unsafe {
            let (deles, eu) = (GetWindowThreadProcessId(GetForegroundWindow(), None), GetCurrentThreadId());
            let ligou = deles != 0 && deles != eu && AttachThreadInput(eu, deles, true).as_bool();
            let _ = SetForegroundWindow(self.janela);
            let _ = SetFocus(Some(self.janela));
            if ligou {
                let _ = AttachThreadInput(eu, deles, false);
            }
        }
    }
    pub fn contem(&self, (x, y): (i32, i32)) -> bool {
        let (l, t, w, h) = self.lugar.get();
        x >= l && x < l + w && y >= t && y < t + h
    }
}
impl Drop for Quadro {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.janela, GWLP_USERDATA, 0); // o que ela disser ao fechar não é da próxima
            let _ = DestroyWindow(self.janela);
        }
    }
}

/// Faz algo com outra letra e depois volta à do sistema.
pub fn com_letra<T>(gfx: &Gfx, fonte: Option<&str>, f: impl FnOnce() -> T) -> T {
    let Some(fonte) = fonte else { return f() };
    gfx.shared.set_family(fonte);
    let r = f();
    gfx.shared.set_family("");
    r
}
/// De AARRGGBB.
pub fn argb(v: u32) -> Color {
    rgb(v & 0xFFFFFF).alpha((v >> 24) as f32 / 255.0)
}
