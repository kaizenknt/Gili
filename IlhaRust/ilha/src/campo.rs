//! Um campo de escrever de verdade, do Windows, encaixado em cima de um painel.
//! Assim acentos, colar, desfazer e corretor funcionam como em qualquer programa.
use crate::evento::{enviar, Evento, NoPainel};
use smooth_shapes::color::Color;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Campo {
    janela: HWND,
    texto: HWND,
    fonte: HFONT,
    pincel: HBRUSH,
    folga: i32,
}
thread_local!(static CORES: Cell<(COLORREF, COLORREF, isize)> = const { Cell::new((COLORREF(0), COLORREF(0), 0)) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CTLCOLOREDIT => {
            let (texto, fundo, pincel) = CORES.get();
            let dc = HDC(w.0 as _);
            SetTextColor(dc, texto);
            SetBkColor(dc, fundo);
            LRESULT(pincel)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe extern "system" fn tecla(h: HWND, m: u32, w: WPARAM, l: LPARAM, varias: usize, _: usize) -> LRESULT {
    let enter = varias == 0 && w.0 == VK_RETURN.0 as usize;
    let esc = w.0 == VK_ESCAPE.0 as usize;
    match m {
        WM_KEYDOWN if enter => enviar(Evento::NoPainel(NoPainel::Enter)),
        WM_KEYDOWN if esc => enviar(Evento::NoPainel(NoPainel::Esc)),
        WM_CHAR if enter || esc => {} // senão o Windows apita
        _ => return DefSubclassProc(h, m, w, l),
    }
    LRESULT(0)
}

fn colorref(c: Color) -> COLORREF {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    COLORREF(q(c.r) | q(c.g) << 8 | q(c.b) << 16)
}

impl Campo {
    /// `lugar`: esquerda, topo, largura e altura na tela. `varias`: aceita mais de uma linha.
    pub fn novo(lugar: (i32, i32, i32, i32), escala: f32, varias: bool, inicial: &str, dica: PCWSTR, (texto, fundo, claro): (Color, Color, bool)) -> Result<Campo> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Campo");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_IBEAM)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let pincel = CreateSolidBrush(colorref(fundo));
            CORES.set((colorref(texto), colorref(fundo), pincel.0 as isize));
            let j = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                classe,
                w!("Campo"),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instancia.into()),
                None,
            )?;
            SetClassLongPtrW(j, GCLP_HBRBACKGROUND, pincel.0 as isize);
            let jeito = if varias {
                WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32) | WS_VSCROLL
            } else {
                WINDOW_STYLE(ES_AUTOHSCROLL as u32)
            };
            let t = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                &HSTRING::from(inicial),
                WS_CHILD | WS_VISIBLE | jeito,
                0,
                0,
                1,
                1,
                Some(j),
                None,
                Some(instancia.into()),
                None,
            )
            .inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            let altura = -(13.0 * escala).round() as i32;
            let fonte = CreateFontW(
                altura,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            SendMessageW(t, WM_SETFONT, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
            SendMessageW(t, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(dica.0 as isize)));
            if !claro {
                let _ = SetWindowTheme(t, w!("DarkMode_Explorer"), None); // barra de rolagem escura
            }
            let _ = SetWindowSubclass(t, Some(tecla), varias as usize, 0);
            let c = Campo {
                janela: j,
                texto: t,
                fonte,
                pincel,
                folga: (8.0 * escala) as i32,
            };
            c.colocar(lugar);
            let _ = ShowWindow(j, SW_SHOW);
            let _ = SetForegroundWindow(j);
            let _ = SetFocus(Some(t));
            // Nas notas o cursor vai para o fim; no resto, tudo já vem marcado para trocar
            let fim = inicial.encode_utf16().count();
            SendMessageW(t, EM_SETSEL, Some(WPARAM(if varias { fim } else { 0 })), Some(LPARAM(fim as isize)));
            Ok(c)
        }
    }
    pub fn colocar(&self, (x, y, w, h): (i32, i32, i32, i32)) {
        let f = self.folga;
        unsafe {
            let _ = SetWindowPos(self.janela, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            let _ = SetWindowPos(self.texto, None, f, f, w - 2 * f, h - 2 * f, SWP_NOACTIVATE | SWP_NOZORDER);
            // Os mesmos cantos redondos do painel
            SetWindowRgn(self.janela, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, f * 2, f * 2)), true);
        }
    }
    pub fn ler(&self) -> String {
        unsafe {
            let mut t = vec![0u16; GetWindowTextLengthW(self.texto).max(0) as usize + 1];
            let n = GetWindowTextW(self.texto, &mut t).max(0) as usize;
            String::from_utf16_lossy(&t[..n])
        }
    }
    pub fn limpar(&self) {
        let _ = unsafe { SetWindowTextW(self.texto, w!("")) };
    }
}
impl Drop for Campo {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.janela);
            let _ = DeleteObject(self.fonte.into());
            let _ = DeleteObject(self.pincel.into());
        }
    }
}
