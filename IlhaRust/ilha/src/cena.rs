//! O que está na tela: o vidro, os três painéis de conteúdo e as peças que se mexem sozinhas.
//! Quem anima é o compositor do Windows; o programa só diz onde cada coisa termina.
use crate::desenho::{direita_da_compacta, lugar_da_capa, lugar_da_letra, pintar, trilha_do_volume, Dados, Sobre, CAPTANDO};
use crate::vivo::{Disco, Jeito, Letra};
use nucleo::cores::Cores;
use nucleo::estado::Vista;
use nucleo::estado::ANDAMENTO;
use smooth_compose::glass::{fade, go, scale, ui_color};
use smooth_compose::play::bloom;
use smooth_compose::pulse::ROUND;
use smooth_compose::{Backdrop, Beat, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// Área das janelas, com folga para a ilha aberta no maior tamanho e a sombra dela.
pub const LARGURA: f32 = 560.0;
pub const ALTURA: f32 = 460.0;

/// Quantas vezes cada barra sobe e desce numa volta do relógio de todos (pulse.rs).
const BARRAS: [u32; 4] = [429, 581, 346, 486];

struct Painel {
    caixa: ContainerVisual,
    camada: Layer,
}

pub struct Cena {
    gfx: Rc<Gfx>,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    /// Compacto, aberto e aviso.
    paineis: [Painel; 3],
    aberto: Option<usize>,
    /// A letra e a capa que gira, no compacto e no aberto.
    letras: [Letra; 2],
    discos: [Disco; 2],
    equalizador: ContainerVisual,
    barras: Vec<SpriteVisual>,
    batendo: Option<Beat>,
    /// Como as barras estão: em que vista, se aparecem e se mexem.
    barras_em: Option<(Vista, bool, bool)>,
    cheio: SpriteVisual,
    /// Pixels por unidade: a escala da tela vezes o tamanho escolhido.
    k: f32,
    escala: f32,
    topo: f32,
    mola: Spring,
    brilho: Option<(usize, ContainerVisual)>,
    destaque: Cell<Color>,
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

impl Cena {
    pub fn nova(gfx: &Rc<Gfx>, janela: HWND, escala: f32, fator: f32, topo: f32) -> Result<Cena> {
        let c = &gfx.compositor;
        let k = escala * fator;
        let alvo = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(janela, true)? };
        let vidro = Glass::new(gfx, (LARGURA * escala, ALTURA * escala))?;
        vidro.set_anchor(0.5, 0.0)?; // cresce para baixo e para os lados, presa no meio do topo
        alvo.SetRoot(&vidro.root)?;

        let painel = || -> Result<Painel> {
            let p = Painel {
                caixa: c.CreateContainerVisual()?,
                camada: gfx.layer()?,
            };
            p.caixa.Children()?.InsertAtTop(&p.camada.visual)?;
            p.caixa.SetOpacity(0.0)?;
            vidro.content.Children()?.InsertAtTop(&p.caixa)?;
            Ok(p)
        };
        let paineis = [painel()?, painel()?, painel()?];

        let discos = [Disco::novo(gfx, &paineis[0].caixa)?, Disco::novo(gfx, &paineis[1].caixa)?];
        let letras = [Letra::nova(gfx, &paineis[0].caixa)?, Letra::nova(gfx, &paineis[1].caixa)?];

        // As barrinhas da música: quatro peças que o compositor estica e encolhe
        let equalizador = c.CreateContainerVisual()?;
        let mut barras = vec![];
        for i in 0..BARRAS.len() {
            let b = c.CreateSpriteVisual()?;
            b.SetSize(v2(3.0 * k, 14.0 * k))?;
            b.SetOffset(v3((i as f32 * 5.0 + 1.0) * k, 0.0))?;
            b.SetCenterPoint(v3(0.0, 14.0 * k))?;
            b.SetClip(&redondo(c, 3.0 * k, 14.0 * k, 1.5 * k)?)?;
            equalizador.Children()?.InsertAtTop(&b)?;
            barras.push(b);
        }
        equalizador.SetIsVisible(false)?;
        paineis[0].caixa.Children()?.InsertAtTop(&equalizador)?;

        // A parte cheia do volume desliza por baixo de um recorte redondo
        let r = trilha_do_volume().scale(k);
        let recorte = c.CreateContainerVisual()?;
        recorte.SetSize(v2(r.w, r.h))?;
        recorte.SetOffset(v3(r.x, r.y))?;
        recorte.SetClip(&redondo(c, r.w, r.h, r.h / 2.0)?)?;
        let cheio = c.CreateSpriteVisual()?;
        cheio.SetSize(v2(r.w, r.h))?;
        cheio.SetOffset(v3(-r.w, 0.0))?;
        recorte.Children()?.InsertAtTop(&cheio)?;
        recorte.SetIsVisible(false)?;
        paineis[2].caixa.Children()?.InsertAtTop(&recorte)?;

        Ok(Cena {
            gfx: gfx.clone(),
            _alvo: alvo,
            vidro,
            paineis,
            aberto: None,
            letras,
            discos,
            equalizador,
            barras,
            batendo: None,
            barras_em: None,
            cheio,
            k,
            escala,
            topo,
            mola: Spring::new(17.0, 0.72),
            brilho: None,
            destaque: Cell::new(Color::WHITE),
        })
    }

    fn paleta(c: &Cores) -> Palette {
        let mut p = Palette::new(!c.claro, c.destaque, 0.5);
        p.tint = c.fundo;
        p.solid = c.solido;
        p.rim = c.contorno;
        p
    }
    /// As mesmas peças em outra cor, aos poucos.
    pub fn recolorir(&self, c: &Cores) -> Result<()> {
        self.vidro.recolor(&Self::paleta(c), crate::tinta::TROCA)?;
        self.destacar(c)
    }
    pub fn cores(&self, c: &Cores) -> Result<()> {
        let p = Self::paleta(c);
        let fundo = if c.vidro { Backdrop::Live } else { Backdrop::Solid };
        self.vidro
            .style(&GlassStyle::new(&self.gfx, fundo, self.escala, if c.claro { 0.55 } else { 0.85 })?, &p)?;
        self.destacar(c)
    }
    fn destacar(&self, c: &Cores) -> Result<()> {
        self.destaque.set(c.destaque);
        let destaque = self.gfx.compositor.CreateColorBrushWithColor(ui_color(c.destaque))?;
        self.barras.iter().chain([&self.cheio]).try_for_each(|b| b.SetBrush(&destaque))
    }
    /// As barrinhas da música na cor da capa; `None`: na de destaque.
    pub fn cor_da_musica(&self, cor: Option<Color>) -> Result<()> {
        let p = self.gfx.compositor.CreateColorBrushWithColor(ui_color(cor.unwrap_or(self.destaque.get())))?;
        self.barras.iter().try_for_each(|b| b.SetBrush(&p))
    }
    /// Uma luz que se abre de onde clicaram, dentro do botão.
    pub fn brilhar(&mut self, v: Vista, botao: Rect, raio: f32, (x, y): (f32, f32), cor: Color) -> Result<()> {
        if let Some((i, b)) = self.brilho.take() {
            self.paineis[i].caixa.Children()?.Remove(&b)?;
        }
        let b = bloom(
            &self.gfx,
            botao.scale(self.k),
            raio * self.k,
            (x * self.k, y * self.k),
            cor,
            Duration::from_millis(420),
        )?;
        let i = painel_de(v);
        self.paineis[i].caixa.Children()?.InsertAtTop(&b)?;
        self.brilho = Some((i, b));
        Ok(())
    }
    pub fn animacao(&mut self, nome: &str) {
        self.mola = match nome {
            "Suave" => Spring::new(14.0, 1.0),
            "Rapida" => Spring::new(28.0, 0.95),
            _ => Spring::new(17.0, 0.72), // passa um pouco do ponto e volta
        };
    }

    /// Onde a ilha fica nesta vista, em pixels da janela.
    pub fn lugar(&self, v: Vista) -> (Rect, f32) {
        let (w, h, raio) = v.tamanho();
        let (w, h) = ((w * self.k).round(), (h * self.k).round());
        (
            rect((LARGURA * self.escala / 2.0 - w / 2.0).round(), (self.topo * self.escala).round(), w, h),
            raio * self.k,
        )
    }
    /// Um ponto da janela, em unidades da ilha.
    pub fn ponto(&self, v: Vista, x: i32, y: i32) -> (f32, f32) {
        let r = self.lugar(v).0;
        ((x as f32 - r.x) / self.k, (y as f32 - r.y) / self.k)
    }

    pub fn esconder(&mut self) -> Result<()> {
        // O que não se vê não gira
        self.discos.iter_mut().try_for_each(|d| d.esconder())?;
        self.vidro.pop_out(Duration::from_millis(160))
    }
    /// Termina o que ficou combinado (sumir de vez depois de apagar).
    pub fn concluir(&self) -> Result<()> {
        self.vidro.tick(Instant::now() + Duration::from_millis(40)).map(drop)
    }

    /// Vai para uma vista: a forma anda na mola e o conteúdo troca por cima.
    pub fn ir(&mut self, v: Vista, d: &Dados, c: &Cores, sobre: Sobre) -> Result<()> {
        let (r, raio) = self.lugar(v);
        let forma = Shape { rect: r, radius: raio };
        if self.vidro.visible() {
            self.vidro.move_to(forma, Some(self.mola))?;
        } else {
            self.vidro.move_to(forma, None)?;
            self.vidro.pop_in((r.cx(), r.y), Duration::from_millis(200))?;
        }
        self.pintar(v, d, c, sobre)?;
        let novo = painel_de(v);
        if self.aberto != Some(novo) {
            let primeiro = self.aberto.is_none();
            if let Some(velho) = self.aberto.replace(novo) {
                if let Some(d) = self.discos.get_mut(velho) {
                    d.esconder()?;
                }
                fade(&self.paineis[velho].caixa, None, 0.0, Duration::from_millis(80), Duration::ZERO)?;
            }
            let espera = if primeiro { 0 } else { 70 };
            // O conteúdo chega crescendo um pouco, junto com a forma
            let caixa = &self.paineis[novo].caixa;
            let (w, _, _) = v.tamanho();
            caixa.SetCenterPoint(v3(w * self.k / 2.0, 0.0))?;
            let de = if primeiro { 1.0 } else { 0.9 };
            scale(caixa, Some(de), 1.0, Some(Spring::new(self.mola.omega * 1.25, 0.9)), Duration::ZERO)?;
            fade(&self.paineis[novo].caixa, Some(0.0), 1.0, Duration::from_millis(190), Duration::from_millis(espera))?;
        }
        Ok(())
    }
    /// O que a ilha fechada mostra mudou de lugar: aparece de novo, em vez de pular.
    pub fn renovar(&self) -> Result<()> {
        let caixa = &self.paineis[0].caixa;
        scale(caixa, Some(0.88), 1.0, Some(self.mola), Duration::ZERO)?;
        fade(caixa, Some(0.0), 1.0, Duration::from_millis(260), Duration::from_millis(60))
    }
    /// Só refaz o desenho da vista atual.
    pub fn pintar(&mut self, v: Vista, d: &Dados, c: &Cores, sobre: Sobre) -> Result<()> {
        let (w, h, _) = v.tamanho();
        let qual = painel_de(v);
        let p = &self.paineis[qual];
        self.vidro.pin(&p.caixa, w * self.k, h * self.k)?;
        p.camada.paint(w, h, self.k, |t| pintar(t, v, d, c, sobre))?;
        self.cantar(v, d, c)?;
        match (lugar_da_capa(v), &d.capa) {
            (Some((onde, _)), Some(capa)) if d.disco && qual < 2 => self.discos[qual].mostrar(onde, self.k, capa, d.tocando && !d.leve),
            _ => self.discos.get_mut(qual).map_or(Ok(()), |d| d.esconder()),
        }
    }
    /// Só o andamento da música: uma faixa fina, e não a ilha inteira de novo a cada segundo.
    pub fn andar(&mut self, v: Vista, d: &Dados, c: &Cores, sobre: Sobre) -> Result<()> {
        let (w, h, _) = v.tamanho();
        let faixa = [(ANDAMENTO.0, ANDAMENTO.1)];
        if !self.paineis[painel_de(v)].camada.repaint(w, h, self.k, &faixa, |t| pintar(t, v, d, c, sobre))? {
            return self.pintar(v, d, c, sobre);
        }
        Ok(())
    }
    /// Só a barrinha do microfone, várias vezes por segundo.
    pub fn captar(&mut self, d: &Dados, c: &Cores, sobre: Sobre) -> Result<()> {
        let v = Vista::Chamada;
        let (w, h, _) = v.tamanho();
        if !self.paineis[painel_de(v)].camada.repaint(w, h, self.k, &[CAPTANDO], |t| pintar(t, v, d, c, sobre))? {
            return self.pintar(v, d, c, sobre);
        }
        Ok(())
    }
    /// Só a letra, que é uma peça à parte.
    pub fn cantar(&mut self, v: Vista, d: &Dados, c: &Cores) -> Result<()> {
        let qual = painel_de(v);
        let Some(letra) = self.letras.get_mut(qual) else { return Ok(()) };
        match lugar_da_letra(v) {
            Some((onde, duas)) => {
                let j = Jeito {
                    onde,
                    k: self.k,
                    duas,
                    cor: c.texto,
                    sutil: c.sutil,
                };
                letra.mostrar(j, &d.letra, &d.canto, !d.leve)?;
            }
            None => letra.esconder()?,
        }
        Ok(())
    }

    pub fn equalizador(&mut self, v: Vista, mostrar: bool, mexer: bool) -> Result<()> {
        if self.barras_em.replace((v, mostrar, mexer)) == Some((v, mostrar, mexer)) {
            return Ok(());
        }
        self.equalizador.SetIsVisible(mostrar)?;
        // Um novo antes de largar o velho: o relógio não para no meio
        self.batendo = (mostrar && mexer).then(|| self.gfx.beat()).transpose()?;
        if !mostrar {
            return self.barras.iter().try_for_each(|b| b.StopAnimation(h!("Scale.Y")));
        }
        self.equalizador.SetOffset(v3((direita_da_compacta(v).0 - 20.0) * self.k, 10.0 * self.k))?;
        for (b, vezes) in self.barras.iter().zip(BARRAS) {
            if !mexer {
                b.StopAnimation(h!("Scale.Y"))?;
                b.SetScale(Vector3 { X: 1.0, Y: 0.4, Z: 1.0 })?;
                continue;
            }
            let a = format!("0.625 - 0.375 * Cos(p.t * {:.6})", vezes as f32 * std::f32::consts::TAU / ROUND as f32);
            b.StartAnimation(h!("Scale.Y"), &self.gfx.on_beat(&a)?)?;
        }
        Ok(())
    }
    /// `None` quando o aviso na tela não é o de volume.
    pub fn volume(&self, nivel: Option<f32>) -> Result<()> {
        self.cheio.Parent()?.SetIsVisible(nivel.is_some())?;
        let Some(n) = nivel else { return Ok(()) };
        let w = trilha_do_volume().w * self.k;
        go(
            &self.cheio,
            h!("Offset.X"),
            None,
            -w * (1.0 - n.clamp(0.0, 1.0)),
            Some(Spring::new(30.0, 1.0)),
            Duration::ZERO,
        )
    }
    /// Cede um pouco sob o clique.
    pub fn apertar(&self, sim: bool) -> Result<()> {
        self.vidro.press(sim, Some(if sim { Spring::new(32.0, 1.0) } else { Spring::new(25.0, 0.45) }))
    }
}

fn painel_de(v: Vista) -> usize {
    match v {
        Vista::Escondida | Vista::Compacta { .. } => 0,
        Vista::Aviso(_) => 2,
        _ => 1,
    }
}

fn redondo(c: &Compositor, w: f32, h: f32, raio: f32) -> Result<CompositionGeometricClip> {
    let g = c.CreateRoundedRectangleGeometry()?;
    g.SetSize(v2(w, h))?;
    g.SetCornerRadius(v2(raio, raio))?;
    c.CreateGeometricClipWithGeometry(&g)
}
