//! A cor da barra de título, do texto, da borda e o formato dos cantos das janelas de todos os programas.
//! Usa o ajuste por janela do próprio Windows, e tudo volta ao normal quando o estilo sai ou o programa fecha.
use crate::abertas;
use nucleo::estilo::Moldura;
use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Estado {
    moldura: Option<Moldura>,
    frente: isize,
    mexidas: Option<HashSet<isize>>,
}
static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    moldura: None,
    frente: 0,
    mexidas: None,
});

fn por(h: isize, qual: DWMWINDOWATTRIBUTE, v: u32) {
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(h as _), qual, &v as *const u32 as *const c_void, 4);
    }
}
fn existe(h: isize) -> bool {
    unsafe { IsWindow(Some(HWND(h as _))) }.as_bool()
}
/// "0xRRGGBB" no formato do Windows, que é ao contrário.
fn cor(v: u32) -> u32 {
    (v & 0xFF) << 16 | (v & 0xFF00) | v >> 16 & 0xFF
}
impl Estado {
    fn vestir(&mut self, h: isize, ativa: bool) {
        let Some(m) = self.moldura else { return };
        let (titulo, texto) = if ativa { (m.titulo, m.texto) } else { (m.titulo_parado, m.texto_parado) };
        por(h, DWMWA_CAPTION_COLOR, cor(titulo));
        por(h, DWMWA_TEXT_COLOR, cor(texto));
        por(h, DWMWA_BORDER_COLOR, cor(m.borda));
        por(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            if m.reta { DWMWCP_DONOTROUND.0 as u32 } else { DWMWCP_DEFAULT.0 as u32 },
        );
        let mexidas = self.mexidas.get_or_insert_default();
        mexidas.insert(h);
        if mexidas.len() > 200 {
            mexidas.retain(|h| existe(*h)); // esquece as que já fecharam
        }
    }
    fn despir(&mut self) {
        self.mexidas.take().into_iter().flatten().filter(|h| existe(*h)).for_each(como_no_windows);
    }
}
fn como_no_windows(h: isize) {
    const PADRAO: u32 = 0xFFFFFFFF;
    for q in [DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_BORDER_COLOR] {
        por(h, q, PADRAO);
    }
    por(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT.0 as u32);
}
/// O vigia não sabe em quais a ilha encerrada mexeu: passa por todas as que estão abertas.
pub fn devolver_de_outro() {
    abertas::listar().iter().for_each(|j| como_no_windows(j.h));
}
/// As molduras do estilo de agora; `None` devolve as do Windows.
pub fn usar(m: Option<Moldura>) {
    let mut e = ESTADO.lock().unwrap_or_else(|x| x.into_inner());
    if e.moldura == m {
        return;
    }
    e.despir();
    e.moldura = m;
    if m.is_some() {
        crate::vigia::chamar();
        e.frente = abertas::da_frente();
        let frente = e.frente;
        abertas::listar().iter().for_each(|j| e.vestir(j.h, j.h == frente));
    }
}
/// As janelas estão com os cantos retos?
pub fn reta() -> bool {
    ESTADO.lock().unwrap_or_else(|x| x.into_inner()).moldura.is_some_and(|m| m.reta)
}
/// Outra janela veio para a frente.
pub fn trocou(h: isize) {
    let mut e = ESTADO.lock().unwrap_or_else(|x| x.into_inner());
    if e.moldura.is_none() || h == 0 || h == e.frente {
        return;
    }
    let antes = std::mem::replace(&mut e.frente, h);
    if e.mexidas.as_ref().is_some_and(|m| m.contains(&antes)) && existe(antes) {
        e.vestir(antes, false);
    }
    // Menus, dicas e janelas sem moldura ficam como são
    let estilo = unsafe { GetWindowLongPtrW(HWND(h as _), GWL_STYLE) } as u32;
    if estilo & WS_CAPTION.0 == WS_CAPTION.0 {
        e.vestir(h, true);
    }
}
/// Ao fechar, mesmo por erro. Se a trava está ocupada por quem travou, não espera.
pub fn devolver() {
    if let Ok(mut e) = ESTADO.try_lock() {
        e.despir();
        e.moldura = None;
    }
}
