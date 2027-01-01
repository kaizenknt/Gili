//! Copiar um texto que está na tela, mesmo dentro de uma imagem ou de um vídeo, e pegar a cor de um ponto.
//! Quem lê as letras é o reconhecedor do próprio Windows: nada sai do PC.
use crate::evento::{enviar, Evento, NoQuadro};
use crate::janelas::{mouse, tela_em};
use crate::quadro::{Quadro, Qual};
use smooth_compose::glass::ui_color;
use smooth_compose::{Align, Gfx, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::rect;
use std::rc::Rc;
use windows::core::*;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::SpriteVisual;
use windows_numerics::{Vector2, Vector3};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Oque {
    Texto,
    Cor,
}
pub struct Recorte {
    q: Quadro,
    oque: Oque,
    k: f32,
    /// O escuro em volta da escolha: em cima, embaixo, à esquerda e à direita.
    volta: [SpriteVisual; 4],
    de: Option<(i32, i32)>,
}
const ETIQUETA: (f32, f32) = (250.0, 34.0);

impl Recorte {
    pub fn novo(gfx: &Rc<Gfx>, oque: Oque) -> Result<Recorte> {
        let q = Quadro::novo(gfx, Qual::Recorte)?;
        let m = |i| unsafe { GetSystemMetrics(i) };
        let (x, y) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
        let (w, h) = (m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
        q.colocar(x, y, w, h)?;
        // Para a cor não se escurece nada: só o bastante para a janela receber o clique
        let escuro = Color::BLACK.alpha(if oque == Oque::Texto { 0.34 } else { 0.004 });
        let pincel = gfx.compositor.CreateColorBrushWithColor(ui_color(escuro))?;
        let folha = || -> Result<SpriteVisual> {
            let f = gfx.compositor.CreateSpriteVisual()?;
            f.SetBrush(&pincel)?;
            q.raiz.Children()?.InsertAtBottom(&f)?;
            Ok(f)
        };
        let volta = [folha()?, folha()?, folha()?, folha()?];
        let r = Recorte {
            q,
            oque,
            k: tela_em(mouse()).0.escala,
            volta,
            de: None,
        };
        r.cercar((0, 0, 0, 0))?;
        r.etiqueta()?;
        r.q.mostrar(true);
        r.q.focar();
        Ok(r)
    }
    /// Escurece tudo menos este retângulo.
    fn cercar(&self, (l, t, r, b): (i32, i32, i32, i32)) -> Result<()> {
        let (_, _, w, h) = self.q.lugar.get();
        let lados = [(0, 0, w, t), (0, b, w, h), (0, t, l, b), (r, t, w, b)];
        for (f, (l, t, r, b)) in self.volta.iter().zip(lados) {
            f.SetOffset(Vector3 {
                X: l as f32,
                Y: t as f32,
                Z: 0.0,
            })?;
            f.SetSize(Vector2 {
                X: (r - l).max(0) as f32,
                Y: (b - t).max(0) as f32,
            })?;
        }
        Ok(())
    }
    /// O que fazer, ou a cor embaixo do mouse, do lado dele.
    fn etiqueta(&self) -> Result<()> {
        let (w, h) = if self.oque == Oque::Texto { ETIQUETA } else { (112.0, 34.0) };
        let m = mouse();
        let cor = (self.oque == Oque::Cor).then(|| cor_em(m));
        self.q.camada.paint(w, h, self.k, |p| {
            p.fill(rect(0.0, 0.0, w, h), 10.0, rgb(0x1C1C1E));
            p.stroke(rect(0.0, 0.0, w, h), 10.0, 1.0, Color::WHITE.alpha(0.2));
            let estilo = TextStyle {
                size: 13.0,
                weight: 400,
                align: Align::Left,
                color: Color::WHITE,
                wrap: false,
            };
            match cor {
                Some(c) => {
                    p.fill(rect(9.0, 8.0, 18.0, 18.0), 5.0, rgb(c));
                    p.stroke(rect(9.0, 8.0, 18.0, 18.0), 5.0, 1.0, Color::WHITE.alpha(0.4));
                    p.text(&escrita(c), rect(35.0, 0.0, w - 38.0, h), estilo);
                }
                None => p.text("Arraste em volta do texto", rect(0.0, 0.0, w, h), TextStyle { align: Align::Center, ..estilo }),
            }
        })?;
        // Do lado do mouse, e do outro quando não cabe
        let (x, y, ..) = self.q.lugar.get();
        let tela = tela_em(m).0.area;
        let (w, h, folga) = ((w * self.k) as i32, (h * self.k) as i32, (18.0 * self.k) as i32);
        let ex = if m.0 + folga + w > tela.2 { m.0 - folga - w } else { m.0 + folga };
        let ey = if m.1 + folga + h > tela.3 { m.1 - folga - h } else { m.1 + folga };
        self.q.camada.visual.SetOffset(Vector3 {
            X: (ex - x) as f32,
            Y: (ey - y) as f32,
            Z: 0.0,
        })
    }
    fn escolha(&self, (x, y): (i32, i32)) -> Option<(i32, i32, i32, i32)> {
        let de = self.de?;
        Some((de.0.min(x), de.1.min(y), de.0.max(x), de.1.max(y)))
    }
    /// Devolve se acabou. A resposta chega depois, como `Evento::Recortou`.
    pub fn tratar(&mut self, e: NoQuadro) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                match self.escolha((x, y)) {
                    Some(r) => self.cercar(r)?,
                    None => self.etiqueta()?,
                };
            }
            NoQuadro::Apertou(x, y) => {
                self.de = Some((x, y));
                if self.oque == Oque::Texto {
                    self.q.camada.visual.SetOpacity(0.0)?;
                }
            }
            NoQuadro::Soltou(x, y) => {
                let Some(r) = self.escolha((x, y)) else { return Ok(false) };
                let (ox, oy, ..) = self.q.lugar.get();
                if self.oque == Oque::Texto && (r.2 - r.0 < 8 || r.3 - r.1 < 8) {
                    // Um clique sem arrastar: continua esperando
                    self.de = None;
                    self.q.camada.visual.SetOpacity(1.0)?;
                    self.cercar((0, 0, 0, 0))?;
                    return Ok(false);
                }
                self.q.mostrar(false);
                let area = (r.0 + ox, r.1 + oy, r.2 + ox, r.3 + oy);
                let (oque, ponto) = (self.oque, (x + ox, y + oy));
                std::thread::spawn(move || {
                    sair_da_tela();
                    let achado = match oque {
                        Oque::Cor => Ok(escrita(cor_em(ponto))),
                        Oque::Texto => unsafe { ler(area) },
                    };
                    let achado = achado.unwrap_or_else(|e| {
                        crate::util::anotar(&format!("ler a tela: {e}"));
                        String::new()
                    });
                    enviar(Evento::Recortou(oque, achado));
                });
                return Ok(true);
            }
            NoQuadro::Tecla(t) if t == VK_ESCAPE.0 => return Ok(true),
            NoQuadro::Menu(..) | NoQuadro::Perdeu => return Ok(true),
            _ => {}
        }
        Ok(false)
    }
}
/// Espera o Windows mostrar a tela já sem a nossa janela.
fn sair_da_tela() {
    for _ in 0..3 {
        let _ = unsafe { DwmFlush() };
    }
}
fn escrita(c: u32) -> String {
    format!("#{c:06X}")
}
/// Em 0xRRGGBB.
fn cor_em((x, y): (i32, i32)) -> u32 {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        if c == CLR_INVALID {
            return 0;
        }
        (c & 0xFF) << 16 | (c & 0xFF00) | c >> 16 & 0xFF
    }
}

unsafe fn ler((l, t, r, b): (i32, i32, i32, i32)) -> Result<String> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let Ok(leitor) = OcrEngine::TryCreateFromUserProfileLanguages() else {
        // Sem o reconhecimento de texto do idioma da pessoa
        return Ok(SEM_IDIOMA.into());
    };
    // Letra pequena de tela é lida melhor no dobro do tamanho; muito baixa, no triplo
    let (w, h) = (r - l, b - t);
    let maior = OcrEngine::MaxImageDimension()? as f32;
    let vezes = (if h < 40 { 3.0f32 } else { 2.0 }).min(maior / w.max(h) as f32);
    let (dw, dh) = (((w as f32 * vezes) as i32).max(1), ((h as f32 * vezes) as i32).max(1));
    let pixels = fotografar((l, t, w, h), (dw, dh))?;
    let escreve = DataWriter::new()?;
    escreve.WriteBytes(&pixels)?;
    let imagem = SoftwareBitmap::CreateCopyFromBuffer(&escreve.DetachBuffer()?, BitmapPixelFormat::Bgra8, dw, dh)?;
    let linhas = leitor.RecognizeAsync(&imagem)?.join()?.Lines()?;
    let mut texto = vec![];
    for l in linhas {
        texto.push(l.Text()?.to_string());
    }
    Ok(texto.join("\r\n"))
}
pub const SEM_IDIOMA: &str = "\u{0}";

pub unsafe fn fotografar((x, y, w, h): (i32, i32, i32, i32), (dw, dh): (i32, i32)) -> Result<Vec<u8>> {
    let tela = GetDC(None);
    let dc = CreateCompatibleDC(Some(tela));
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: dw,
            biHeight: -dh, // de cima para baixo
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let r = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|b| {
        let antes = SelectObject(dc, b.into());
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        let copiou = StretchBlt(dc, 0, 0, dw, dh, Some(tela), x, y, w, h, SRCCOPY).ok();
        let _ = GdiFlush();
        let mut pixels = copiou.map(|_| std::slice::from_raw_parts(bits as *const u8, (dw * dh * 4) as usize).to_vec());
        if let Ok(p) = &mut pixels {
            p.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        SelectObject(dc, antes);
        let _ = DeleteObject(b.into());
        pixels
    });
    let _ = DeleteDC(dc);
    ReleaseDC(None, tela);
    r
}
