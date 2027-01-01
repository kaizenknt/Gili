//! Uma janela por cima de tudo, no monitor do mouse, para uma cópia do programa que faz um serviço só e fecha.
use crate::janelas;
use smooth_compose::glass::fade;
use smooth_compose::{Gfx, Layer};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// Os pontos são em unidades da tela, já sem a escala.
pub enum Aviso {
    Mexeu(f32, f32),
    Apertou(f32, f32),
    Soltou(f32, f32),
    Direito,
    Roda(i32),
    Tecla(u16),
    Letra(char),
    Tempo,
    /// Um trabalho de outra thread terminou.
    Chegou,
    Fechar,
}
const CHEGOU: u32 = WM_APP + 1;
thread_local! {
    static FILA: RefCell<Vec<Aviso>> = const { RefCell::new(vec![]) };
    static ESCALA: Cell<f32> = const { Cell::new(1.0) };
}
unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let k = ESCALA.get();
    let (x, y) = ((l.0 & 0xFFFF) as i16 as f32 / k, (l.0 >> 16 & 0xFFFF) as i16 as f32 / k);
    let a = match m {
        WM_MOUSEMOVE => Aviso::Mexeu(x, y),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            Aviso::Apertou(x, y)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            Aviso::Soltou(x, y)
        }
        WM_RBUTTONUP => Aviso::Direito,
        WM_MOUSEWHEEL => Aviso::Roda((w.0 >> 16) as u16 as i16 as i32),
        WM_KEYDOWN => Aviso::Tecla(w.0 as u16),
        WM_CHAR => match char::from_u32(w.0 as u32) {
            Some(c) => Aviso::Letra(c),
            None => return LRESULT(0),
        },
        WM_TIMER => Aviso::Tempo,
        CHEGOU => Aviso::Chegou,
        WM_CLOSE => Aviso::Fechar,
        _ => return DefWindowProcW(h, m, w, l),
    };
    FILA.with_borrow_mut(|f| match (f.last_mut(), &a) {
        // Só importa onde o mouse está, e não por onde passou enquanto se desenhava
        (Some(u @ Aviso::Mexeu(..)), Aviso::Mexeu(..)) => *u = a,
        _ => f.push(a),
    });
    LRESULT(0)
}
/// Chamar antes de qualquer coisa, na cópia que faz o serviço.
pub fn preparar() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}
/// Avisa a janela, de qualquer thread. `h`: o número dela.
pub fn chegou(h: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(h as _)), CHEGOU, WPARAM(0), LPARAM(0)) };
}
pub struct Folha {
    pub h: HWND,
    pub gfx: Rc<Gfx>,
    pub raiz: ContainerVisual,
    _alvo: DesktopWindowTarget,
    _fila: windows::System::DispatcherQueueController,
    pub tela: janelas::Tela,
    pub k: f32,
    pub tamanho: (f32, f32),
}
impl Folha {
    /// Nasce escondida.
    pub fn nova(nome: PCWSTR) -> Result<Folha> {
        unsafe {
            let _fila = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?;
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Folha");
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
            let h = CreateWindowExW(ex, classe, nome, WS_POPUP, l, t, r - l, b - t, None, None, Some(instancia.into()), None)?;
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &BOOL(1) as *const _ as _, 4);
            ESCALA.set(tela.escala);
            let gfx = Gfx::new()?;
            let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
            let raiz = gfx.compositor.CreateContainerVisual()?;
            alvo.SetRoot(&raiz)?;
            let k = tela.escala;
            Ok(Folha {
                h,
                gfx,
                raiz,
                _alvo: alvo,
                _fila,
                tela,
                k,
                tamanho: ((r - l) as f32 / k, (b - t) as f32 / k),
            })
        }
    }
    /// Uma camada nova, por cima das outras.
    pub fn camada(&self) -> Result<Layer> {
        let c = self.gfx.layer()?;
        self.raiz.Children()?.InsertAtTop(&c.visual)?;
        Ok(c)
    }
    pub fn mostrar(&self, ms: u64) -> Result<()> {
        if ms > 0 {
            fade(&self.raiz, Some(0.0), 1.0, Duration::from_millis(ms), Duration::ZERO)?;
        }
        unsafe {
            let _ = ShowWindow(self.h, SW_SHOW);
            let _ = SetForegroundWindow(self.h);
        }
        Ok(())
    }
    pub fn esconder(&self) {
        let _ = unsafe { ShowWindow(self.h, SW_HIDE) };
    }
    pub fn cursor(&self, qual: PCWSTR) {
        unsafe {
            if let Ok(c) = LoadCursorW(None, qual) {
                SetClassLongPtrW(self.h, GCLP_HCURSOR, c.0 as isize);
                SetCursor(Some(c));
            }
        }
    }
}
/// Até `f` devolver falso.
pub fn rodar(mut f: impl FnMut(Aviso) -> Result<bool>) -> Result<()> {
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        for a in FILA.take() {
            if !f(a)? {
                return Ok(());
            }
        }
    }
    Ok(())
}
