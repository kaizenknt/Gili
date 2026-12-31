//! O que se mexe sozinho por cima de um desenho: a letra da música, que desliza de uma linha para a outra, e a capa que
//! gira como um disco. Quem anima é o compositor do Windows; aqui só se diz quando.
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, Layer, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const TROCA: Duration = Duration::from_millis(300);
/// De uma linha à outra.
const LINHA: f32 = 22.0;

/// Como a letra é escrita. Mudou, é pintada de novo no mesmo lugar.
#[derive(Clone, Copy, PartialEq)]
pub struct Jeito {
    pub onde: Rect,
    pub k: f32,
    /// Também a próxima linha, embaixo e menor.
    pub duas: bool,
    pub cor: Color,
    pub sutil: Color,
}
pub struct Letra {
    caixa: ContainerVisual,
    camadas: [Layer; 2],
    /// Qual das duas está à mostra.
    qual: usize,
    mostra: Option<(Jeito, (String, String))>,
}
impl Letra {
    pub fn nova(gfx: &Rc<Gfx>, dentro: &ContainerVisual) -> Result<Letra> {
        let caixa = gfx.compositor.CreateContainerVisual()?;
        caixa.SetClip(&gfx.compositor.CreateInsetClip()?)?;
        caixa.SetIsVisible(false)?;
        let camadas = [gfx.layer()?, gfx.layer()?];
        for c in &camadas {
            caixa.Children()?.InsertAtTop(&c.visual)?;
        }
        dentro.Children()?.InsertAtTop(&caixa)?;
        Ok(Letra {
            caixa,
            camadas,
            qual: 0,
            mostra: None,
        })
    }
    pub fn esconder(&mut self) -> Result<()> {
        if self.mostra.take().is_some() {
            self.caixa.SetIsVisible(false)?;
        }
        Ok(())
    }
    /// `mexer`: a linha nova sobe para o lugar da que passou.
    pub fn mostrar(&mut self, j: Jeito, linhas: &(String, String), mexer: bool) -> Result<()> {
        let antes = self.mostra.replace((j, linhas.clone()));
        match &antes {
            Some(a) if *a == (j, linhas.clone()) => return Ok(()),
            None => self.caixa.SetIsVisible(true)?,
            _ => {}
        }
        let outra = antes.as_ref().is_some_and(|a| a.1 != *linhas);
        if antes.as_ref().is_none_or(|a| a.0 != j) {
            self.caixa.SetOffset(Vector3 {
                X: (j.onde.x * j.k).round(),
                Y: (j.onde.y * j.k).round(),
                Z: 0.0,
            })?;
            self.caixa.SetSize(Vector2 {
                X: (j.onde.w * j.k).ceil(),
                Y: (j.onde.h * j.k).ceil(),
            })?;
        }
        let deslizar = outra && mexer;
        if deslizar {
            self.qual = 1 - self.qual;
        }
        let (nova, velha) = (&self.camadas[self.qual], &self.camadas[1 - self.qual]);
        pintar(nova, j, linhas)?;
        if !deslizar {
            fade(&nova.visual, None, 1.0, Duration::ZERO, Duration::ZERO)?;
            go(&nova.visual, h!("Offset.Y"), None, 0.0, None, Duration::ZERO)?;
            return fade(&velha.visual, None, 0.0, Duration::ZERO, Duration::ZERO);
        }
        // A de baixo sobe para o lugar da de cima: o mesmo caminho para as duas, uma sumindo e a outra aparecendo
        let (passo, mola) = (if j.duas { LINHA } else { j.onde.h * 0.55 } * j.k, Some(Spring::new(15.0, 1.0)));
        go(&nova.visual, h!("Offset.Y"), Some(passo), 0.0, mola, Duration::ZERO)?;
        fade(&nova.visual, Some(0.0), 1.0, TROCA, Duration::ZERO)?;
        go(&velha.visual, h!("Offset.Y"), None, -passo, mola, Duration::ZERO)?;
        fade(&velha.visual, None, 0.0, TROCA, Duration::ZERO)
    }
}
fn pintar(c: &Layer, j: Jeito, (atual, depois): &(String, String)) -> Result<()> {
    let atual = if atual.is_empty() { "\u{266A}" } else { atual };
    let w = j.onde.w;
    c.paint(w, j.onde.h, j.k, |p| {
        let linhas = if j.duas {
            vec![
                (atual, rect(0.0, 0.0, w, LINHA), 14.0, 600, j.cor),
                (depois.as_str(), rect(0.0, LINHA, w, LINHA), 12.0, 400, j.sutil),
            ]
        } else {
            vec![(atual, rect(0.0, 0.0, w, j.onde.h), 12.5, 600, j.cor)]
        };
        for (texto, r, size, weight, color) in linhas {
            // As compridas encolhem um pouco antes de serem cortadas
            let size = (size * w / p.measure(texto, size, weight).max(1.0)).clamp(size * 0.8, size);
            let estilo = TextStyle {
                size,
                weight,
                align: Align::Center,
                color,
                wrap: false,
            };
            p.text(texto, r, estilo);
        }
    })
}

/// A capa redonda, com o furo no meio.
pub struct Disco {
    gfx: Rc<Gfx>,
    camada: Layer,
    mostra: Option<(Rect, f32, Rc<Bitmap>)>,
    girando: bool,
}
impl Disco {
    pub fn novo(gfx: &Rc<Gfx>, dentro: &ContainerVisual) -> Result<Disco> {
        let camada = gfx.layer()?;
        camada.visual.SetIsVisible(false)?;
        dentro.Children()?.InsertAtTop(&camada.visual)?;
        Ok(Disco {
            gfx: gfx.clone(),
            camada,
            mostra: None,
            girando: false,
        })
    }
    pub fn esconder(&mut self) -> Result<()> {
        if self.mostra.take().is_some() {
            self.camada.visual.SetIsVisible(false)?;
            self.girar(false)?;
        }
        Ok(())
    }
    pub fn mostrar(&mut self, onde: Rect, k: f32, capa: &Rc<Bitmap>, girar: bool) -> Result<()> {
        self.por(onde, k, capa)?;
        self.girar(girar)
    }
    fn por(&mut self, onde: Rect, k: f32, capa: &Rc<Bitmap>) -> Result<()> {
        let mesmo = |m: &(Rect, f32, Rc<Bitmap>)| m.0 == onde && m.1 == k && Rc::ptr_eq(&m.2, capa);
        if !self.mostra.as_ref().is_some_and(mesmo) {
            let (w, meio) = (onde.w, onde.w / 2.0);
            self.camada.paint(w, w, k, |p| {
                p.image(capa, rect(0.0, 0.0, w, w), meio, 1.0);
                p.arc(meio, meio, meio - 0.75, 1.5, 0.0, 1.0, Color::BLACK.alpha(0.35));
                p.circle(meio, meio, w * 0.13, Color::BLACK.alpha(0.55));
                p.circle(meio, meio, w * 0.055, Color::WHITE.alpha(0.85));
            })?;
            let v = &self.camada.visual;
            v.SetOffset(Vector3 {
                X: (onde.x * k).round(),
                Y: (onde.y * k).round(),
                Z: 0.0,
            })?;
            v.SetCenterPoint(Vector3 {
                X: meio * k,
                Y: meio * k,
                Z: 0.0,
            })?;
            v.SetIsVisible(true)?;
            self.mostra = Some((onde, k, capa.clone()));
        }
        Ok(())
    }
    pub fn girar(&mut self, sim: bool) -> Result<()> {
        if std::mem::replace(&mut self.girando, sim) == sim {
            return Ok(());
        }
        let v = &self.camada.visual;
        if !sim {
            return v.StopAnimation(h!("RotationAngleInDegrees")); // fica no ângulo em que estava
        }
        let c = &self.gfx.compositor;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertExpressionKeyFrameWithEasingFunction(1.0, h!("this.StartingValue + 360"), &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(TimeSpan { Duration: 9 * 10_000_000 })?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        v.StartAnimation(h!("RotationAngleInDegrees"), &a)
    }
}

/// O disco dentro de um widget, que também é o botão de tocar: o desenho do botão aparece parado ou com o mouse em cima.
pub struct DiscoBotao {
    disco: Disco,
    glifo: Layer,
    /// Onde, em que escala e qual desenho.
    pintado: Option<(Rect, f32, char)>,
    pub tocando: bool,
}
impl DiscoBotao {
    pub fn novo(gfx: &Rc<Gfx>, dentro: &Layer) -> Result<DiscoBotao> {
        let dentro: ContainerVisual = dentro.visual.cast()?;
        let disco = Disco::novo(gfx, &dentro)?;
        let glifo = gfx.layer()?;
        dentro.Children()?.InsertAtTop(&glifo.visual)?;
        Ok(DiscoBotao {
            disco,
            glifo,
            pintado: None,
            tocando: false,
        })
    }
    pub fn esconder(&mut self) -> Result<()> {
        self.tocando = false;
        self.glifo.visual.SetIsVisible(false)?;
        self.disco.esconder()
    }
    pub fn mostrar(&mut self, onde: Rect, k: f32, capa: &Rc<Bitmap>, tocando: bool, sobre: bool) -> Result<()> {
        self.tocando = tocando;
        self.disco.por(onde, k, capa)?;
        let quer = (onde, k, if tocando { '\u{E769}' } else { '\u{E768}' });
        if self.pintado != Some(quer) {
            let w = onde.w;
            self.glifo.paint(w, w, k, |p| {
                p.circle(w / 2.0, w / 2.0, w / 2.0, Color::BLACK.alpha(0.48));
                p.icon(quer.2, rect(0.0, 0.0, w, w), w * 0.4, Color::WHITE);
            })?;
            self.glifo.visual.SetOffset(Vector3 {
                X: (onde.x * k).round(),
                Y: (onde.y * k).round(),
                Z: 0.0,
            })?;
            self.pintado = Some(quer);
        }
        self.glifo.visual.SetIsVisible(sobre || !tocando)
    }
    pub fn girar(&mut self, sim: bool) -> Result<()> {
        self.disco.girar(sim && self.tocando)
    }
}
