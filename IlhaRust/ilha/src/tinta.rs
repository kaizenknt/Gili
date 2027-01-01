//! A cor da música em cima do papel de parede, embaixo das janelas: uma cor meio transparente em cada monitor. Não tem
//! imagem nenhuma, então não ocupa memória de vídeo; quem troca de cor aos poucos é o compositor.
use crate::janelas;
use crate::quadro::{Quadro, Qual};
use smooth_compose::glass::{fade, recolor};
use smooth_compose::Gfx;
use smooth_shapes::color::Color;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::UI::Composition::CompositionColorGradientStop;
use windows_numerics::Vector2;

pub const TROCA: Duration = Duration::from_millis(900);

pub struct Tinta {
    telas: Vec<(Quadro, [CompositionColorGradientStop; 2])>,
    areas: Vec<(i32, i32, i32, i32)>,
}
fn cores(c: Color) -> [Color; 2] {
    [c.alpha(0.10), c.alpha(0.46)]
}
impl Tinta {
    pub fn nova(gfx: &Rc<Gfx>, cor: Color) -> Result<Tinta> {
        let c = &gfx.compositor;
        let areas: Vec<_> = janelas::telas().iter().map(|t| t.area).collect();
        let telas = areas.iter().map(|(l, t, r, b)| {
            let q = Quadro::novo(gfx, Qual::Tinta)?;
            let (w, h) = (r - l, b - t);
            q.colocar(*l, *t, w, h)?;
            let pincel = c.CreateLinearGradientBrush()?;
            pincel.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            pincel.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            let [de, ate] = cores(cor).map(smooth_compose::glass::ui_color);
            let paradas = [
                c.CreateColorGradientStopWithOffsetAndColor(0.0, de)?,
                c.CreateColorGradientStopWithOffsetAndColor(1.0, ate)?,
            ];
            for p in &paradas {
                pincel.ColorStops()?.Append(p)?;
            }
            let v = c.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            v.SetBrush(&pincel)?;
            q.raiz.Children()?.InsertAtTop(&v)?;
            fade(&q.raiz, Some(0.0), 1.0, TROCA, Duration::ZERO)?;
            q.mostrar(true);
            Ok((q, paradas))
        });
        Ok(Tinta {
            telas: telas.collect::<Result<_>>()?,
            areas,
        })
    }
    pub fn serve(&self, gfx: &Gfx) -> bool {
        self.telas.iter().all(|t| t.0.serve(gfx)) && janelas::telas().iter().map(|t| t.area).eq(self.areas.iter().copied())
    }
    pub fn cor(&self, gfx: &Gfx, c: Color) -> Result<()> {
        let pares = self.telas.iter().flat_map(|t| t.1.iter().zip(cores(c)));
        pares.into_iter().try_for_each(|(p, c)| recolor(gfx, p, c, TROCA))
    }
    pub fn janelas(&self) -> Vec<HWND> {
        self.telas.iter().map(|t| t.0.janela).collect()
    }
}
