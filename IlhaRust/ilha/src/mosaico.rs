//! Arruma as janelas lado a lado sozinho, nos estilos com mosaico. Só trabalha quando uma janela
//! abre, fecha, minimiza ou termina de ser arrastada.
use crate::abertas;
use crate::janelas::{tela_em, Tela};
use nucleo::mosaico::{acertar, lugares, teclar, Tecla};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Mosaico {
    ordem: Vec<isize>,
    pausado: bool,
}
fn retangulo(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut r);
    }
    r
}
/// A parte da janela que se vê: o Windows põe uma borda invisível em volta.
pub fn visivel(h: isize) -> RECT {
    let (h, mut v) = (HWND(h as _), RECT::default());
    match unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut v as *mut _ as _, size_of::<RECT>() as u32) } {
        Ok(()) if v.right > v.left => v,
        _ => retangulo(h),
    }
}
fn entra(h: isize, tela: &Tela) -> bool {
    let j = HWND(h as _);
    unsafe {
        if IsIconic(j).as_bool() || IsZoomed(j).as_bool() || GetWindowLongPtrW(j, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 {
            return false;
        }
    }
    let r = retangulo(j);
    tela_em(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).0.area == tela.area
}
pub fn posicionar(h: isize, (x, y, w, a): (i32, i32, i32, i32)) {
    let j = HWND(h as _);
    let (r, v) = (retangulo(j), visivel(h));
    let (l, t, d, b) = (v.left - r.left, v.top - r.top, r.right - v.right, r.bottom - v.bottom);
    let (x, y, w, a) = (x - l, y - t, w + l + d, a + t + b);
    if (r.left, r.top, r.right - r.left, r.bottom - r.top) != (x, y, w, a) {
        unsafe {
            let _ = SetWindowPos(j, None, x, y, w, a, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
impl Mosaico {
    pub fn organizar(&mut self, tela: &Tela) {
        if self.pausado {
            return;
        }
        let area = tela_em(((tela.area.0 + tela.area.2) / 2, (tela.area.1 + tela.area.3) / 2)).1;
        let abertas: Vec<isize> = abertas::listar().iter().map(|j| j.h).filter(|h| entra(*h, tela)).collect();
        acertar(&mut self.ordem, &abertas);
        for (h, l) in self.ordem.iter().zip(lugares(self.ordem.len(), area)) {
            posicionar(*h, l);
        }
    }
    pub fn tecla(&mut self, t: Tecla, tela: &Tela) {
        if t == Tecla::Pausa {
            self.pausado = !self.pausado;
        } else if let Some(h) = teclar(&mut self.ordem, abertas::da_frente(), t) {
            return abertas::ativar(h);
        }
        self.organizar(tela);
    }
}
