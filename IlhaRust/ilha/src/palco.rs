//! A tela da música: a capa grande, que inclina com o mouse, um fundo que se mexe com as cores dela e a letra inteira, que
//! sobe e acende conforme é cantada. Fica no lugar de uma janela comum, com a ilha e o dock por cima. Só existe enquanto
//! está aberta, e quem mexe tudo é o compositor.
use crate::evento::NoQuadro;
use crate::janelas::Tela;
use crate::midia::{self, Pedido, Tempo};
use crate::quadro::{Quadro, Qual};
use crate::vivo::Canto;
use nucleo::letra::Linha;
use nucleo::texto::faixa as tempo_de_musica;
use smooth_compose::glass::{fade, go, ui_color};
use smooth_compose::parts::glide;
use smooth_compose::{Align, Bitmap, Gfx, Layer, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Foundation::TimeSpan;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::UI::Composition::*;
use windows_numerics::{Matrix4x4, Vector2, Vector3};

const PASSO: usize = 1;
const LETRA: f32 = 27.0;
const ALTURA: f32 = 37.0;
/// Entre um verso e o seguinte.
const VAO: f32 = 17.0;
/// Embaixo da capa: o nome, o andamento e os botões.
const BARRA: f32 = 150.0;
const MACIA: Spring = Spring::new(8.0, 1.0);

pub enum Pediu {
    Nada,
    Fechar,
    /// Ir para este ponto da música, em milissegundos.
    IrPara(u64),
}
#[derive(Clone, Copy, PartialEq)]
enum Alvo {
    Fechar,
    Botao(usize),
    Andamento,
    Verso(usize),
}
/// Onde um verso fica na coluna da letra, e as linhas em que ele se quebra.
struct Lugar {
    y: f32,
    linhas: Vec<String>,
}
/// Um verso à mostra.
struct Verso {
    caixa: ContainerVisual,
    _apagadas: Vec<Layer>,
    acesas: Vec<(Layer, InsetClip)>,
}
pub struct Palco {
    q: Quadro,
    gfx: Rc<Gfx>,
    pub tela: Tela,
    k: f32,
    tamanho: (f32, f32),
    lado: f32,
    fundo: ContainerVisual,
    fundos: [Layer; 2],
    /// A capa e o que fica embaixo dela: juntas vão para o meio quando não há letra.
    coluna: ContainerVisual,
    giros: [ContainerVisual; 2],
    capa: Layer,
    barra: Layer,
    fechar: Layer,
    versos: ContainerVisual,
    lugares: Vec<Lugar>,
    vivos: HashMap<usize, Verso>,
    letra: Vec<Linha>,
    atual: Option<usize>,
    titulo: String,
    artista: String,
    tocando: bool,
    tempo: Option<Tempo>,
    sobre: Option<Alvo>,
    apertou: Option<Alvo>,
    leve: bool,
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}
fn estilo(size: f32, weight: u16, align: Align, color: Color) -> TextStyle {
    TextStyle {
        size,
        weight,
        align,
        color,
        wrap: false,
    }
}
/// O verso em linhas que cabem na largura, sem partir palavra.
fn quebrar(gfx: &Gfx, texto: &str, largura: f32) -> Vec<String> {
    let mede = |t: &str| gfx.shared.measure(t, LETRA, 700, None).0;
    let mut l: Vec<String> = vec![];
    for p in texto.split_whitespace() {
        match l.last_mut() {
            Some(u) if mede(&format!("{u} {p}")) <= largura => {
                u.push(' ');
                u.push_str(p);
            }
            _ => l.push(p.to_string()),
        }
    }
    l.truncate(4);
    l
}
/// Uma linha pintada no lugar dela dentro do verso, e a largura em pixels.
fn linha_de_letra(gfx: &Rc<Gfx>, linha: &str, qual: usize, forca: f32, k: f32) -> Result<(Layer, f32)> {
    let w = gfx.shared.measure(linha, LETRA, 700, None).0.ceil();
    let camada = gfx.layer()?;
    camada.paint(w, ALTURA, k, |p| {
        p.text(linha, rect(0.0, 0.0, w + 20.0, ALTURA), estilo(LETRA, 700, Align::Left, Color::WHITE.alpha(forca)))
    })?;
    camada.visual.SetOffset(v3(0.0, (qual as f32 * ALTURA * k).round()))?;
    Ok((camada, w * k))
}
impl Palco {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, leve: bool) -> Result<Palco> {
        let c = &gfx.compositor;
        let q = Quadro::novo(gfx, Qual::Palco)?;
        let (l, t, r, b) = tela.area;
        q.colocar(l, t, r - l, b - t)?;
        let k = tela.escala;
        let (pw, ph) = ((r - l) as f32, (b - t) as f32);
        let (w, h) = (pw / k, ph / k);
        let lado = (h * 0.44).min(w * 0.28).clamp(180.0, 460.0).round();

        let base = c.CreateSpriteVisual()?;
        base.SetSize(Vector2 { X: pw, Y: ph })?;
        base.SetBrush(&c.CreateColorBrushWithColor(ui_color(Color::BLACK))?)?;
        q.raiz.Children()?.InsertAtTop(&base)?;
        let fundo = c.CreateContainerVisual()?;
        fundo.SetSize(Vector2 { X: pw, Y: ph })?;
        fundo.SetClip(&c.CreateInsetClip()?)?;
        q.raiz.Children()?.InsertAtTop(&fundo)?;
        let fundos = [gfx.layer()?, gfx.layer()?];
        for f in &fundos {
            fundo.Children()?.InsertAtTop(&f.visual)?;
        }
        // Escurece um pouco, e mais embaixo: a letra branca se lê em cima de qualquer capa
        let sombra = c.CreateSpriteVisual()?;
        sombra.SetSize(Vector2 { X: pw, Y: ph })?;
        let pincel = c.CreateLinearGradientBrush()?;
        pincel.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (onde, forca) in [(0.0, 0.34), (0.5, 0.30), (1.0, 0.62)] {
            let parada = c.CreateColorGradientStopWithOffsetAndColor(onde, ui_color(Color::BLACK.alpha(forca)))?;
            pincel.ColorStops()?.Append(&parada)?;
        }
        sombra.SetBrush(&pincel)?;
        q.raiz.Children()?.InsertAtTop(&sombra)?;

        let coluna = c.CreateContainerVisual()?;
        let plano = c.CreateContainerVisual()?;
        let lp = lado * k;
        plano.SetSize(Vector2 { X: lp, Y: lp })?;
        // A perspectiva, vista do meio da capa
        let (longe, meio) = (lp * 2.6, lp / 2.0);
        plano.SetTransformMatrix(Matrix4x4 {
            M11: 1.0,
            M22: 1.0,
            M33: 1.0,
            M31: -meio / longe,
            M32: -meio / longe,
            M34: -1.0 / longe,
            M44: 1.0,
            ..Default::default()
        })?;
        let giros = [c.CreateContainerVisual()?, c.CreateContainerVisual()?];
        for (g, eixo) in giros.iter().zip([v3(1.0, 0.0), v3(0.0, 1.0)]) {
            g.SetSize(Vector2 { X: lp, Y: lp })?;
            g.SetCenterPoint(v3(meio, meio))?;
            g.SetRotationAxis(eixo)?;
        }
        let (capa, barra, fechar) = (gfx.layer()?, gfx.layer()?, gfx.layer()?);
        giros[1].Children()?.InsertAtTop(&capa.visual)?;
        giros[0].Children()?.InsertAtTop(&giros[1])?;
        plano.Children()?.InsertAtTop(&giros[0])?;
        coluna.Children()?.InsertAtTop(&plano)?;
        barra.visual.SetOffset(v3(0.0, ((lado + 22.0) * k).round()))?;
        coluna.Children()?.InsertAtTop(&barra.visual)?;
        q.raiz.Children()?.InsertAtTop(&coluna)?;

        let janela = c.CreateContainerVisual()?;
        janela.SetSize(Vector2 { X: pw, Y: ph })?;
        let versos = c.CreateContainerVisual()?;
        janela.Children()?.InsertAtTop(&versos)?;
        q.raiz.Children()?.InsertAtTop(&janela)?;
        fechar.visual.SetOffset(v3(((w - 60.0) * k).round(), (20.0 * k).round()))?;
        q.raiz.Children()?.InsertAtTop(&fechar.visual)?;
        let p = Palco {
            q,
            gfx: gfx.clone(),
            tela,
            k,
            tamanho: (w, h),
            lado,
            fundo,
            fundos,
            coluna,
            giros,
            capa,
            barra,
            fechar,
            versos,
            lugares: vec![],
            vivos: HashMap::new(),
            letra: vec![],
            atual: None,
            titulo: String::new(),
            artista: String::new(),
            tocando: false,
            tempo: None,
            sobre: None,
            apertou: None,
            leve,
        };
        p.arrumar_coluna(false)?;
        p.pintar_fechar()?;
        Ok(p)
    }
    /// Depois de ter o que mostrar.
    pub fn aparecer(&self) -> Result<()> {
        fade(&self.q.raiz, Some(0.0), 1.0, Duration::from_millis(260), Duration::ZERO)?;
        self.q.mostrar(true);
        self.q.focar();
        Ok(())
    }
    pub fn despedir(&self) -> Result<()> {
        self.q.despedir(0.0)
    }
    fn com_letra(&self) -> bool {
        !self.lugares.is_empty()
    }
    /// O canto da coluna da capa e o da letra, que tem também a largura.
    fn colunas(&self) -> ((f32, f32), (f32, f32)) {
        let (w, h) = self.tamanho;
        let y = (h - self.lado - 22.0 - BARRA) / 2.0;
        let x = if self.com_letra() { w * 0.28 } else { w * 0.5 } - self.lado / 2.0;
        ((x, y), (w * 0.28 + self.lado / 2.0 + w * 0.06, w * 0.96 - (w * 0.28 + self.lado / 2.0 + w * 0.06)))
    }
    fn arrumar_coluna(&self, animar: bool) -> Result<()> {
        let (x, y) = self.colunas().0;
        glide(&self.coluna, (x * self.k).round(), (y * self.k).round(), (animar && !self.leve).then_some(MACIA))
    }

    // ---------------------------------------------------------------- o que toca

    /// Devolve se é outra música.
    pub fn musica(&mut self, titulo: &str, artista: &str, tocando: bool) -> Result<bool> {
        let outra = (titulo, artista) != (&self.titulo, &self.artista);
        if !outra && tocando == self.tocando {
            return Ok(false);
        }
        (self.titulo, self.artista, self.tocando) = (titulo.into(), artista.into(), tocando);
        self.pintar_barra()?;
        Ok(outra)
    }
    /// A capa, e ela em poucos pontos para o fundo.
    pub fn imagem(&mut self, capa: Option<&Rc<Bitmap>>, ambiente: Option<&Rc<Bitmap>>, outra: bool) -> Result<()> {
        let (lado, k) = (self.lado, self.k);
        self.capa.paint(lado, lado, k, |p| {
            let r = rect(0.0, 0.0, lado, lado);
            match capa {
                Some(c) => p.image(c, r, 14.0, 1.0),
                None => {
                    p.fill(r, 14.0, Color::WHITE.alpha(0.10));
                    p.icon('\u{E8D6}', r, lado * 0.3, Color::WHITE.alpha(0.5));
                }
            }
            p.stroke(r, 14.0, 1.0, Color::WHITE.alpha(0.16));
        })?;
        let (pw, ph) = (self.tamanho.0 * k, self.tamanho.1 * k);
        // Maior que a tela em qualquer ângulo
        let diagonal = (pw * pw + ph * ph).sqrt();
        for (i, f) in self.fundos.iter().enumerate() {
            // Poucos pontos, esticados pela placa de vídeo: desfocado de graça
            f.paint(48.0, 48.0, 1.0, |p| {
                if let Some(a) = ambiente {
                    p.image(a, rect(0.0, 0.0, 48.0, 48.0), 0.0, 1.0);
                }
            })?;
            f.stretch()?;
            let (lado, v) = (diagonal * [1.05, 1.5][i], &f.visual);
            v.SetSize(Vector2 { X: lado, Y: lado })?;
            v.SetOffset(v3((pw - lado) / 2.0, (ph - lado) / 2.0))?;
            v.SetCenterPoint(v3(lado / 2.0, lado / 2.0))?;
            if i == 1 {
                v.SetOpacity(0.5)?;
            }
        }
        self.mexer_fundo()?;
        if !outra {
            return Ok(()); // a mesma, só maior
        }
        fade(&self.fundo, Some(0.35), 1.0, Duration::from_millis(900), Duration::ZERO)?;
        if !self.leve {
            // A capa nova chega virando
            go(
                &self.giros[1],
                h!("RotationAngleInDegrees"),
                Some(-75.0),
                0.0,
                Some(Spring::new(9.0, 0.75)),
                Duration::ZERO,
            )?;
        }
        Ok(())
    }
    /// Os dois fundos giram devagar, um para cada lado. Parada a música, param também.
    fn mexer_fundo(&self) -> Result<()> {
        let c = &self.gfx.compositor;
        for (i, f) in self.fundos.iter().enumerate() {
            if self.leve {
                continue;
            }
            let a = c.CreateScalarKeyFrameAnimation()?;
            let volta = [h!("this.StartingValue + 360"), h!("this.StartingValue - 360")][i];
            a.InsertExpressionKeyFrameWithEasingFunction(1.0, volta, &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(TimeSpan {
                Duration: [70, 110][i] * 10_000_000,
            })?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            f.visual.StartAnimation(h!("RotationAngleInDegrees"), &a)?;
        }
        Ok(())
    }
    pub fn tempo(&mut self, t: Option<Tempo>) -> Result<()> {
        self.tempo = t;
        match t.is_some_and(|t| t.tocando) {
            true => self.q.alarme(PASSO, 500),
            false => self.q.desligar(PASSO),
        }
        self.pintar_barra()
    }
    /// A letra de outra música, ou nenhuma.
    pub fn letra(&mut self, l: &[Linha]) -> Result<()> {
        if self.letra == l {
            return Ok(());
        }
        let tinha = self.com_letra();
        self.letra = l.to_vec();
        self.versos.Children()?.RemoveAll()?;
        self.vivos.clear();
        self.atual = None;
        let largura = self.colunas().1 .1;
        let mut y = 0.0;
        self.lugares = l
            .iter()
            .map(|l| {
                let linhas = quebrar(&self.gfx, if l.texto.is_empty() { "\u{266A}" } else { &l.texto }, largura);
                let lugar = Lugar { y, linhas };
                y += lugar.linhas.len() as f32 * ALTURA + VAO;
                lugar
            })
            .collect();
        if tinha != self.com_letra() {
            self.arrumar_coluna(true)?;
        }
        self.rolar(false)
    }
    /// O verso sendo cantado em `ms`, e o ritmo dele; sem ritmo, acende inteiro.
    pub fn cantar(&mut self, ms: u64, canto: &Option<Canto>) -> Result<()> {
        if !self.com_letra() {
            return Ok(());
        }
        let atual = self.letra.partition_point(|l| l.ms <= ms).checked_sub(1);
        if atual != self.atual {
            self.atual = atual;
            self.rolar(true)?;
        }
        let (Some(i), Some(v)) = (atual, atual.and_then(|i| self.vivos.get(&i))) else {
            return Ok(());
        };
        let linhas = &self.lugares[i].linhas;
        // O texto de verdade tem um espaço entre uma linha da tela e a seguinte
        let total = (linhas.iter().map(|l| l.chars().count() + 1).sum::<usize>() - 1).max(1) as f32;
        let mut antes = 0;
        for (linha, (_, corte)) in linhas.iter().zip(&v.acesas) {
            let letras = linha.chars().count();
            let (de, ate) = (antes as f32, (antes + letras) as f32);
            antes += letras + 1;
            let mede = |n: usize| {
                let parte: String = linha.chars().take(n).collect();
                self.gfx.shared.measure(&parte, LETRA, 700, None).0
            };
            let inteira = mede(letras);
            let falta = |parte: f32| (inteira - mede((parte * total - de).clamp(0.0, letras as f32).round() as usize)).max(0.0) * self.k;
            match canto {
                Some(c) => c.descobrir(&self.gfx, corte, &[de / total, ate / total], falta)?,
                None => {
                    corte.StopAnimation(h!("RightInset"))?;
                    corte.SetRightInset(0.0)?;
                }
            }
        }
        Ok(())
    }
    /// Traz o verso de agora para o meio. Só os que aparecem existem.
    fn rolar(&mut self, animar: bool) -> Result<()> {
        if !self.com_letra() {
            return Ok(());
        }
        let (k, h) = (self.k, self.tamanho.1);
        let i = self.atual.unwrap_or(0);
        let (de, ate) = (i.saturating_sub(4), (i + 7).min(self.lugares.len()));
        let saem: Vec<usize> = self.vivos.keys().copied().filter(|n| !(de..ate).contains(n)).collect();
        for n in saem {
            if let Some(v) = self.vivos.remove(&n) {
                self.versos.Children()?.Remove(&v.caixa)?;
            }
        }
        for n in de..ate {
            if !self.vivos.contains_key(&n) {
                let v = self.verso(n)?;
                self.versos.Children()?.InsertAtTop(&v.caixa)?;
                self.vivos.insert(n, v);
            }
        }
        for (n, v) in &self.vivos {
            let forca = match n.abs_diff(i) {
                0 => 1.0,
                1 => 0.80,
                2 => 0.58,
                3 => 0.38,
                _ => 0.18,
            };
            fade(&v.caixa, None, forca, Duration::from_millis(if animar { 350 } else { 0 }), Duration::ZERO)?;
        }
        self.acender(i)?;
        let l = &self.lugares[i];
        let y = h * 0.46 - l.y - l.linhas.len() as f32 * ALTURA / 2.0;
        let x = self.colunas().1 .0;
        glide(&self.versos, (x * k).round(), (y * k).round(), (animar && !self.leve).then_some(MACIA))
    }
    /// A letra acesa só existe no verso de agora e no seguinte, que já fica pronto: nos outros seria memória à toa.
    fn acender(&mut self, i: usize) -> Result<()> {
        let (c, k) = (&self.gfx.compositor, self.k);
        for (n, v) in &mut self.vivos {
            if !(i..=i + 1).contains(n) {
                for (a, _) in v.acesas.drain(..) {
                    v.caixa.Children()?.Remove(&a.visual)?;
                }
                continue;
            }
            if v.acesas.is_empty() {
                for (j, linha) in self.lugares[*n].linhas.iter().enumerate() {
                    let (camada, w) = linha_de_letra(&self.gfx, linha, j, 1.0, k)?;
                    let corte = c.CreateInsetClip()?;
                    corte.SetRightInset(w)?;
                    camada.visual.SetClip(&corte)?;
                    v.caixa.Children()?.InsertAtTop(&camada.visual)?;
                    v.acesas.push((camada, corte));
                }
            }
            for (a, _) in &v.acesas {
                a.visual.SetIsVisible(Some(*n) == self.atual)?;
            }
        }
        Ok(())
    }
    fn verso(&self, n: usize) -> Result<Verso> {
        let (c, k, l) = (&self.gfx.compositor, self.k, &self.lugares[n]);
        let caixa = c.CreateContainerVisual()?;
        caixa.SetOffset(v3(0.0, (l.y * k).round()))?;
        let mut apagadas = vec![];
        for (i, linha) in l.linhas.iter().enumerate() {
            let (camada, _) = linha_de_letra(&self.gfx, linha, i, 0.44, k)?;
            caixa.Children()?.InsertAtTop(&camada.visual)?;
            apagadas.push(camada);
        }
        Ok(Verso {
            caixa,
            _apagadas: apagadas,
            acesas: vec![],
        })
    }

    // ---------------------------------------------------------------- desenho

    fn botoes(&self) -> [Rect; 3] {
        let m = self.lado / 2.0;
        [rect(m - 78.0, 98.0, 44.0, 44.0), rect(m - 26.0, 94.0, 52.0, 52.0), rect(m + 34.0, 98.0, 44.0, 44.0)]
    }
    fn trilha(&self) -> Rect {
        rect(0.0, 58.0, self.lado, 5.0)
    }
    fn pintar_barra(&self) -> Result<()> {
        self.barra.paint(self.lado, BARRA, self.k, |p| self.desenhar_barra(p))
    }
    fn desenhar_barra(&self, p: &smooth_compose::Painter) {
        let w = self.lado;
        let sutil = Color::WHITE.alpha(0.66);
        p.text(&self.titulo, rect(0.0, 0.0, w, 28.0), estilo(19.0, 700, Align::Left, Color::WHITE));
        p.text(&self.artista, rect(0.0, 27.0, w, 22.0), estilo(14.0, 400, Align::Left, sutil));
        if let Some(t) = self.tempo.filter(|t| t.total > 0) {
            let (r, ms) = (self.trilha(), t.agora());
            p.fill(r, 2.5, Color::WHITE.alpha(0.24));
            p.fill(rect(r.x, r.y, (r.w * ms as f32 / t.total as f32).clamp(5.0, r.w), r.h), 2.5, Color::WHITE);
            p.text(&tempo_de_musica(ms), rect(0.0, 66.0, 80.0, 18.0), estilo(11.5, 400, Align::Left, sutil));
            let resta = format!("-{}", tempo_de_musica(t.total.saturating_sub(ms)));
            p.text(&resta, rect(w - 80.0, 66.0, 80.0, 18.0), estilo(11.5, 400, Align::Right, sutil));
        }
        let glifos = ['\u{E892}', if self.tocando { '\u{E769}' } else { '\u{E768}' }, '\u{E893}'];
        for (i, (r, g)) in self.botoes().into_iter().zip(glifos).enumerate() {
            let aceso = self.sobre == Some(Alvo::Botao(i));
            if aceso || i == 1 {
                p.fill(r, r.h / 2.0, Color::WHITE.alpha(if aceso { 0.26 } else { 0.14 }));
            }
            p.icon(g, r, if i == 1 { 22.0 } else { 17.0 }, Color::WHITE);
        }
    }
    fn pintar_fechar(&self) -> Result<()> {
        let aceso = self.sobre == Some(Alvo::Fechar);
        self.fechar.paint(40.0, 40.0, self.k, |p| {
            p.fill(rect(0.0, 0.0, 40.0, 40.0), 20.0, Color::WHITE.alpha(if aceso { 0.26 } else { 0.12 }));
            p.icon('\u{E8BB}', rect(0.0, 0.0, 40.0, 40.0), 12.0, Color::WHITE);
        })
    }

    // ---------------------------------------------------------------- mouse e teclado

    fn em(&self, x: f32, y: f32) -> Option<Alvo> {
        let (w, h) = self.tamanho;
        if rect(w - 60.0, 20.0, 40.0, 40.0).contains(x, y) {
            return Some(Alvo::Fechar);
        }
        let ((cx, cy), (lx, lw)) = self.colunas();
        let (bx, by) = (x - cx, y - cy - self.lado - 22.0);
        if let Some(i) = self.botoes().iter().position(|r| r.contains(bx, by)) {
            return Some(Alvo::Botao(i));
        }
        let t = self.trilha();
        if self.tempo.is_some() && rect(t.x, t.y - 9.0, t.w, t.h + 18.0).contains(bx, by) {
            return Some(Alvo::Andamento);
        }
        if !self.com_letra() || !(lx..lx + lw).contains(&x) {
            return None;
        }
        let a = &self.lugares[self.atual.unwrap_or(0)];
        let dentro = y - (h * 0.46 - a.y - a.linhas.len() as f32 * ALTURA / 2.0);
        self.lugares
            .iter()
            .position(|l| dentro >= l.y && dentro < l.y + l.linhas.len() as f32 * ALTURA)
            .filter(|i| self.vivos.contains_key(i))
            .map(Alvo::Verso)
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<Pediu> {
        let k = self.k;
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let (x, y) = (x as f32 / k, y as f32 / k);
                if !self.leve {
                    // A capa olha para o mouse
                    let ((cx, cy), _) = self.colunas();
                    let (dx, dy) = (
                        ((x - cx - self.lado / 2.0) / (self.tamanho.0 * 0.5)).clamp(-1.0, 1.0),
                        ((y - cy - self.lado / 2.0) / (self.tamanho.1 * 0.5)).clamp(-1.0, 1.0),
                    );
                    for (g, angulo) in self.giros.iter().zip([-dy * 13.0, dx * 16.0]) {
                        go(g, h!("RotationAngleInDegrees"), None, angulo, Some(Spring::new(11.0, 0.9)), Duration::ZERO)?;
                    }
                }
                let s = self.em(x, y);
                let era = std::mem::replace(&mut self.sobre, s);
                if era != s {
                    let da_barra = |a: Option<Alvo>| matches!(a, Some(Alvo::Botao(_)));
                    if da_barra(era) || da_barra(s) {
                        self.pintar_barra()?;
                    }
                    if [era, s].contains(&Some(Alvo::Fechar)) {
                        self.pintar_fechar()?;
                    }
                }
            }
            NoQuadro::MouseSaiu => {
                self.sobre = None;
                self.pintar_barra()?;
                self.pintar_fechar()?;
            }
            NoQuadro::Apertou(x, y) => self.apertou = self.em(x as f32 / k, y as f32 / k),
            NoQuadro::Soltou(x, y) => {
                let a = self.em(x as f32 / k, y as f32 / k);
                if self.apertou.take() != a {
                    return Ok(Pediu::Nada);
                }
                match a {
                    Some(Alvo::Fechar) => return Ok(Pediu::Fechar),
                    Some(Alvo::Botao(i)) => midia::pedir([Pedido::Anterior, Pedido::TocarPausar, Pedido::Proxima].into_iter().nth(i).unwrap_or(Pedido::Mudou)),
                    Some(Alvo::Andamento) => {
                        let parte = ((x as f32 / k - self.colunas().0 .0) / self.lado).clamp(0.0, 1.0);
                        let total = self.tempo.map_or(0, |t| t.total);
                        return Ok(Pediu::IrPara((total as f32 * parte) as u64));
                    }
                    Some(Alvo::Verso(i)) => return Ok(Pediu::IrPara(self.letra[i].ms)),
                    None => {}
                }
            }
            NoQuadro::Roda(q) => crate::som::mudar(q as f32 / 120.0 * 0.04),
            NoQuadro::Tecla(t) => match VIRTUAL_KEY(t) {
                VK_ESCAPE => return Ok(Pediu::Fechar),
                VK_SPACE => midia::pedir(Pedido::TocarPausar),
                VK_LEFT => midia::pedir(Pedido::Anterior),
                VK_RIGHT => midia::pedir(Pedido::Proxima),
                _ => {}
            },
            NoQuadro::Alarme(PASSO) => {
                // Só a faixa do andamento, e não a barra inteira
                if !self.barra.repaint(self.lado, BARRA, k, &[(56.0, 30.0)], |p| self.desenhar_barra(p))? {
                    self.pintar_barra()?;
                }
            }
            _ => {}
        }
        Ok(Pediu::Nada)
    }
}
