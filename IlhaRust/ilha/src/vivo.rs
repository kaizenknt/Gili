//! O que se mexe sozinho por cima de um desenho: a letra da música, que desliza de uma linha para a outra, e a capa que
//! gira como um disco. Quem anima é o compositor do Windows; aqui só se diz quando.
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, Layer, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};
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
/// Quanto da linha já foi cantado, e como continua.
#[derive(Clone, Debug)]
pub struct Canto {
    /// Quando a linha começa: diz qual é.
    linha: u64,
    /// Em segundos desde o começo da linha, quanto dela, de 0 a 1.
    pontos: Vec<(f32, f32)>,
    em: f32,
    lido: Instant,
    tocando: bool,
}
impl Canto {
    pub fn novo(pontos: &[(u64, f32)], ms: u64, velocidade: f64, tocando: bool) -> Option<Canto> {
        let linha = pontos.first()?.0;
        let s = |t: u64| ((t as f64 - linha as f64) / 1000.0 / velocidade.max(0.1)) as f32;
        Some(Canto {
            linha,
            pontos: pontos.iter().map(|p| (s(p.0), p.1)).collect(),
            em: s(ms),
            lido: Instant::now(),
            tocando,
        })
    }
    fn agora(&self) -> f32 {
        self.em + if self.tocando { self.lido.elapsed().as_secs_f32() } else { 0.0 }
    }
    /// Descobre um pedaço de letra no ritmo dela. `falta`: quanto fica coberto à direita, em pixels, quando já se cantou
    /// uma parte (de 0 a 1); `quebras`: as partes em que essa conta muda de jeito, como o fim de uma linha da tela.
    pub fn descobrir(&self, gfx: &Gfx, corte: &InsetClip, quebras: &[f32], falta: impl Fn(f32) -> f32) -> Result<()> {
        let mut todos = self.pontos.clone();
        for q in quebras {
            if let Some(i) = self.pontos.windows(2).position(|p| p[0].1 < *q && *q < p[1].1) {
                let (a, b) = (self.pontos[i], self.pontos[i + 1]);
                todos.push((a.0 + (b.0 - a.0) * (q - a.1) / (b.1 - a.1), *q));
            }
        }
        todos.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pontos: Vec<(f32, f32)> = todos.iter().map(|p| (p.0, falta(p.1))).collect();
        let agora = self.agora();
        let i = pontos.partition_point(|p| p.0 <= agora);
        let de = match (i.checked_sub(1).map(|i| pontos[i]), pontos.get(i)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (agora - a.0) / (b.0 - a.0).max(0.001),
            (Some(a), None) => a.1,
            (None, b) => b.map_or(0.0, |b| b.1),
        };
        let resta = pontos.last().map_or(0.0, |p| p.0) - agora;
        if !self.tocando || resta < 0.03 {
            corte.StopAnimation(h!("RightInset"))?;
            return corte.SetRightInset(de);
        }
        let (a, reta) = (gfx.compositor.CreateScalarKeyFrameAnimation()?, gfx.compositor.CreateLinearEasingFunction()?);
        a.InsertKeyFrame(0.0, de)?;
        let mut antes = 0.0;
        for p in &pontos[i..] {
            // Dois pontos no mesmo instante: o compositor não aceita
            let quando = ((p.0 - agora) / resta).clamp(0.0, 1.0);
            if quando > antes {
                a.InsertKeyFrameWithEasingFunction(quando, p.1, &reta)?;
                antes = quando;
            }
        }
        a.SetDuration(TimeSpan {
            Duration: (resta * 10_000_000.0) as i64,
        })?;
        corte.StartAnimation(h!("RightInset"), &a)
    }
    /// Os dois estão no mesmo ponto: não precisa começar de novo.
    pub fn igual(&self, o: &Canto) -> bool {
        (self.linha, self.tocando) == (o.linha, o.tocando) && self.pontos.len() == o.pontos.len() && (self.agora() - o.agora()).abs() < 0.2
    }
}
fn mesmo_canto(a: &Option<Canto>, b: &Option<Canto>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.igual(b),
        (a, b) => a.is_none() && b.is_none(),
    }
}
/// Uma linha: a letra apagada, e por cima ela acesa, descoberta aos poucos.
struct Camada {
    base: Layer,
    acesa: Layer,
    corte: InsetClip,
}
impl Camada {
    fn nova(gfx: &Rc<Gfx>) -> Result<Camada> {
        let (base, acesa, corte) = (gfx.layer()?, gfx.layer()?, gfx.compositor.CreateInsetClip()?);
        acesa.visual.SetClip(&corte)?;
        acesa.visual.SetIsVisible(false)?;
        base.visual.Children()?.InsertAtTop(&acesa.visual)?;
        Ok(Camada { base, acesa, corte })
    }
    /// Descobre a linha no ritmo dela.
    fn cantar(&self, gfx: &Gfx, j: Jeito, texto: &str, canto: &Option<Canto>) -> Result<()> {
        self.acesa.visual.SetIsVisible(canto.is_some())?;
        let Some(c) = canto else { return Ok(()) };
        let size = tamanho(gfx, j, texto);
        let letras = texto.chars().count();
        let largura = |n: usize| {
            let parte: String = texto.chars().take(n).collect();
            gfx.shared.measure(&parte, size, 600, None).0
        };
        let (w, inteira) = (j.onde.w, largura(letras).min(j.onde.w));
        let falta = |parte: f32| {
            let feito = if parte >= 1.0 {
                inteira
            } else {
                largura((parte * letras as f32).round() as usize).min(inteira)
            };
            (w - (w - inteira) / 2.0 - feito).max(0.0) * j.k
        };
        c.descobrir(gfx, &self.corte, &[], falta)
    }
}
/// As linhas compridas encolhem um pouco antes de serem cortadas.
fn tamanho(gfx: &Gfx, j: Jeito, texto: &str) -> f32 {
    let size = if j.duas { 14.0 } else { 12.5 };
    (size * j.onde.w / gfx.shared.measure(texto, size, 600, None).0.max(1.0)).clamp(size * 0.8, size)
}
pub struct Letra {
    gfx: Rc<Gfx>,
    caixa: ContainerVisual,
    camadas: [Camada; 2],
    canto: Option<Canto>,
    /// Qual das duas está à mostra.
    qual: usize,
    mostra: Option<(Jeito, (String, String))>,
}
impl Letra {
    pub fn nova(gfx: &Rc<Gfx>, dentro: &ContainerVisual) -> Result<Letra> {
        let caixa = gfx.compositor.CreateContainerVisual()?;
        caixa.SetClip(&gfx.compositor.CreateInsetClip()?)?;
        caixa.SetIsVisible(false)?;
        let camadas = [Camada::nova(gfx)?, Camada::nova(gfx)?];
        for c in &camadas {
            caixa.Children()?.InsertAtTop(&c.base.visual)?;
        }
        dentro.Children()?.InsertAtTop(&caixa)?;
        Ok(Letra {
            gfx: gfx.clone(),
            caixa,
            camadas,
            canto: None,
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
    /// `canto`: o ritmo da linha; sem ele, ela aparece inteira acesa.
    pub fn mostrar(&mut self, j: Jeito, linhas: &(String, String), canto: &Option<Canto>, mexer: bool) -> Result<()> {
        let mesmo = mesmo_canto(&self.canto, canto);
        let trocou = self.canto.is_some() != canto.is_some();
        if !mesmo {
            self.canto = canto.clone();
        }
        let antes = self.mostra.replace((j, linhas.clone()));
        match &antes {
            Some(a) if *a == (j, linhas.clone()) && !trocou => {
                if mesmo {
                    return Ok(());
                }
                return self.camadas[self.qual].cantar(&self.gfx, j, &linhas.0, &self.canto);
            }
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
        let nova = &self.camadas[self.qual];
        pintar(&self.gfx, nova, j, linhas, self.canto.is_some())?;
        nova.cantar(&self.gfx, j, &linhas.0, &self.canto)?;
        let (nova, velha) = (&nova.base, &self.camadas[1 - self.qual].base);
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
fn pintar(gfx: &Gfx, c: &Camada, j: Jeito, (atual, depois): &(String, String), aos_poucos: bool) -> Result<()> {
    let atual = if atual.is_empty() { "\u{266A}" } else { atual };
    let (w, h) = (j.onde.w, if j.duas { LINHA } else { j.onde.h });
    let estilo = |size, weight, color| TextStyle {
        size,
        weight,
        align: Align::Center,
        color,
        wrap: false,
    };
    let size = tamanho(gfx, j, atual);
    c.base.paint(w, j.onde.h, j.k, |p| {
        let cor = if aos_poucos { j.cor.alpha(j.cor.a * 0.42) } else { j.cor };
        p.text(atual, rect(0.0, 0.0, w, h), estilo(size, 600, cor));
        if j.duas {
            let size = (12.0 * w / p.measure(depois, 12.0, 400).max(1.0)).clamp(9.6, 12.0);
            p.text(depois, rect(0.0, LINHA, w, LINHA), estilo(size, 400, j.sutil));
        }
    })?;
    if aos_poucos {
        c.acesa.paint(w, h, j.k, |p| p.text(atual, rect(0.0, 0.0, w, h), estilo(size, 600, j.cor)))?;
    }
    Ok(())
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
