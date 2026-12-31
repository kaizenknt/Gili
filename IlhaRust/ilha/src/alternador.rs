//! O nosso Alt+Tab, com as janelas ao vivo e a cara do estilo. Quem segura as teclas é tecla.rs; soltar o Alt escolhe.
//! Em tela cheia e quando a janela da frente é de administrador, o Alt+Tab é o do Windows.
use crate::abertas::{self, Janela};
use crate::apps::Guardados;
use crate::evento::NoQuadro;
use crate::janelas::{mouse, tela_em};
use crate::mosaico::visivel;
use crate::quadro::{com_letra, Quadro, Qual};
use crate::{animar, tarefas};
use nucleo::alternador::*;
use nucleo::iniciar::{procurar, vizinho, App, Seta, Visual};
use smooth_compose::glass::{fade, span};
use smooth_compose::parts::Frame;
use smooth_compose::{Align, Gfx, Layer, Pose, TextStyle, Thumbs};
use smooth_motion::Spring;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
use windows::UI::Composition::ContainerVisual;
use windows_numerics::{Vector2, Vector3};

const SUMIR: usize = 1;
const CONFERIR: usize = 2;
const PINTAR: usize = 3;
const SUMIU: usize = 4;
/// Num toque rápido a janela troca na hora, e o painel ainda fica até completar este tempo, para dar para ver.
const VISTO: Duration = Duration::from_millis(300);
const ENTRADA: Duration = Duration::from_millis(90);
const ANDAR: Duration = Duration::from_millis(190);
/// Nenhuma janela combina com o que foi digitado: até tantos programas instalados, e a altura de cada um.
const SUGESTOES: usize = 5;
const SUGESTAO: f32 = 44.0;
const SAIDA: Duration = Duration::from_millis(130);

/// O painel fica pronto entre um Alt+Tab e outro: criar a janela e as imagens a cada vez é o que o deixava aos trancos.
/// Quem o joga fora, depois de um tempo parado, é main.rs.
pub struct Alternador {
    q: Quadro,
    gfx: Rc<Gfx>,
    v: Visual,
    retro: bool,
    modo: Modo,
    k: f32,
    aberto: bool,
    /// Quando abriu ou fechou pela última vez.
    desde: Instant,
    /// Todas, e as que combinam com o que foi digitado.
    todas: Vec<Janela>,
    janelas: Vec<Janela>,
    filtro: String,
    /// Programas para abrir, quando nenhuma janela combina.
    programas: Vec<App>,
    lugares: Vec<Rect>,
    tamanho: (f32, f32),
    escolhida: usize,
    imagens: Thumbs,
    formas: Vec<f32>,
    /// O meio do painel na tela e o quanto ele pode ocupar.
    meio: (i32, i32),
    cabe: (f32, f32),
    moldura: Option<Moldura>,
    /// O ícone e o nome de cada janela, uma faixa para cada. Uma imagem só, do tamanho do painel, gastaria vários MB
    /// a cada Alt+Tab.
    faixas: Vec<Faixa>,
    /// Onde ficam as faixas.
    trilho: ContainerVisual,
}
pub enum Escolha {
    Janela(isize),
    App(App),
}
/// O fundo e a marca que desliza, para painéis até este tamanho.
struct Moldura {
    ate: (f32, f32),
    fundo: Fundo,
    realce: Frame,
}
/// O que o compositor sabe desenhar sozinho não precisa de imagem; o relevo do Retrô ele não sabe.
enum Fundo {
    Formas(Frame, Frame),
    Pintado(Layer),
}
struct Faixa {
    h: isize,
    camada: Layer,
    /// Se estava escolhida, se já tinha ícone, o tamanho e o nome. Igual, não pinta de novo.
    pintada: Option<(bool, bool, (f32, f32), String)>,
    /// Onde está, e se aparece. `None`: nunca foi colocada.
    onde: Option<((f32, f32), bool)>,
}
#[derive(PartialEq)]
pub enum Depois {
    Nada,
    Escolher,
    Fechar,
}

/// Largura dividida pela altura.
fn forma(h: isize) -> f32 {
    if unsafe { IsIconic(HWND(h as _)) }.as_bool() {
        if let Some(([_, _, w, a], _)) = animar::onde_estava(h) {
            return w / a.max(1.0);
        }
    }
    let r = visivel(h);
    (r.right - r.left) as f32 / (r.bottom - r.top).max(1) as f32
}

impl Alternador {
    pub fn novo(gfx: &Rc<Gfx>, v: Visual, retro: bool, modo: Modo) -> Result<Alternador> {
        let q = Quadro::novo(gfx, Qual::Alternador)?;
        let trilho = gfx.compositor.CreateContainerVisual()?;
        q.raiz.Children()?.InsertAtTop(&trilho)?;
        Ok(Alternador {
            imagens: Thumbs::new(q.janela.0 as isize),
            q,
            gfx: gfx.clone(),
            v,
            retro,
            modo,
            trilho,
            programas: vec![],
            todas: vec![],
            filtro: String::new(),
            k: 1.0,
            aberto: false,
            desde: Instant::now(),
            janelas: vec![],
            lugares: vec![],
            tamanho: (0.0, 0.0),
            escolhida: 0,
            formas: vec![],
            meio: (0, 0),
            cabe: (0.0, 0.0),
            moldura: None,
            faixas: vec![],
        })
    }
    /// Ainda é o do estilo de agora?
    pub fn serve(&self, gfx: &Gfx, v: &Visual, retro: bool, modo: Modo) -> bool {
        self.q.serve(gfx) && self.v == *v && (self.retro, self.modo) == (retro, modo)
    }
    pub fn aberto(&self) -> bool {
        self.aberto
    }
    /// Fechado há tempo bastante para não valer mais a memória que ocupa?
    pub fn esquecido(&self) -> bool {
        !self.aberto && self.desde.elapsed() > Duration::from_secs(15)
    }
    /// Falso se não há janela para escolher.
    pub fn abrir(&mut self, passo: i32, g: &mut Guardados) -> Result<bool> {
        self.todas = abertas::listar();
        self.janelas = self.todas.clone();
        self.filtro.clear();
        self.programas.clear();
        if self.janelas.is_empty() {
            return Ok(false);
        }
        let frente = abertas::da_frente();
        let na_frente = self.janelas[0].h == frente;
        let onde = if na_frente {
            let r = visivel(frente);
            ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
        } else {
            mouse()
        };
        let (tela, area) = tela_em(onde);
        let k = tela.escala;
        if self.k != k {
            self.k = k;
            self.faixas.iter_mut().for_each(|f| f.pintada = None);
        }
        self.cabe = ((area.2 - area.0) as f32 / k * 0.86, (area.3 - area.1) as f32 / k * 0.86);
        self.meio = ((area.0 + area.2) / 2, (area.1 + area.3) / 2);
        self.escolhida = primeira(self.janelas.len(), passo, na_frente);
        self.montar();
        self.emoldurar()?;
        self.enfileirar()?;
        // Reaberto antes de sumir, a marca desliza de onde estava; senão já nasce no lugar
        let ja_estava = self.q.visivel();
        for a in [SUMIR, SUMIU] {
            self.q.desligar(a);
        }
        self.ajustar(g, ja_estava)?;
        (self.aberto, self.desde) = (true, Instant::now());
        unsafe {
            // Um painel aberto depois pode ter ficado por cima
            let _ = SetWindowPos(self.q.janela, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.q.mostrar(true);
        let de = if ja_estava { 1.0 } else { 0.0 };
        fade(&self.q.raiz, (!ja_estava).then_some(0.0), 1.0, ENTRADA, Duration::ZERO)?;
        self.imagens.fade(de, 1.0, ENTRADA);
        self.q.alarme(CONFERIR, 60);
        Ok(true)
    }
    fn montar(&mut self) {
        self.formas = self.janelas.iter().map(|j| forma(j.h)).collect();
        (self.lugares, self.tamanho) = montar(self.modo, &self.formas, self.cabe, !self.filtro.is_empty(), self.escolhida);
        if self.janelas.is_empty() && !self.programas.is_empty() {
            let n = self.programas.len() as f32;
            self.tamanho = (460.0, MARGEM * 2.0 + FILTRO + 24.0 + n * SUGESTAO);
            self.lugares = (0..self.programas.len())
                .map(|i| rect(MARGEM, MARGEM + FILTRO + 24.0 + i as f32 * SUGESTAO, 460.0 - MARGEM * 2.0, SUGESTAO - 4.0))
                .collect();
        }
    }
    /// O fundo e a marca, que só são refeitos em um monitor de outro tamanho.
    fn emoldurar(&mut self) -> Result<()> {
        let ate = (self.cabe.0 * self.k, self.cabe.1 * self.k);
        if self.moldura.as_ref().is_some_and(|m| m.ate == ate) {
            return Ok(());
        }
        let (gfx, v, pecas) = (&self.gfx, &self.v, self.q.raiz.Children()?);
        if let Some(m) = self.moldura.take() {
            pecas.Remove(&m.realce.visual)?;
            match &m.fundo {
                Fundo::Pintado(c) => pecas.Remove(&c.visual)?,
                Fundo::Formas(cheio, borda) => {
                    pecas.Remove(&cheio.visual)?;
                    pecas.Remove(&borda.visual)?;
                }
            }
        }
        // De baixo para cima: o fundo, a marca que desliza e as letras
        let realce = Frame::new(gfx, ate, 0.0, v.realce)?;
        pecas.InsertAtBottom(&realce.visual)?;
        let fundo = if self.retro {
            let c = gfx.layer()?;
            pecas.InsertAtBottom(&c.visual)?;
            Fundo::Pintado(c)
        } else {
            let (cheio, borda) = (Frame::new(gfx, ate, 0.0, v.fundo)?, Frame::new(gfx, ate, self.k, v.borda)?);
            pecas.InsertAtBottom(&borda.visual)?;
            pecas.InsertAtBottom(&cheio.visual)?;
            Fundo::Formas(cheio, borda)
        };
        self.moldura = Some(Moldura { ate, fundo, realce });
        Ok(())
    }
    /// Uma faixa para cada janela, na ordem delas; as que já existiam vêm prontas.
    fn enfileirar(&mut self) -> Result<()> {
        let pecas = self.trilho.Children()?;
        let mut antigas = std::mem::take(&mut self.faixas);
        for j in &self.janelas {
            let f = match antigas.iter().position(|f| f.h == j.h) {
                Some(i) => antigas.swap_remove(i),
                None => {
                    let camada = self.gfx.layer()?;
                    pecas.InsertAtTop(&camada.visual)?;
                    Faixa {
                        h: j.h,
                        camada,
                        pintada: None,
                        onde: None,
                    }
                }
            };
            self.faixas.push(f);
        }
        for f in antigas {
            pecas.Remove(&f.camada.visual)?;
        }
        Ok(())
    }
    /// Tudo no lugar e do tamanho certo para as janelas de agora.
    fn ajustar(&mut self, g: &mut Guardados, deslizar: bool) -> Result<()> {
        let (w, h) = ((self.tamanho.0 * self.k).ceil() as i32, (self.tamanho.1 * self.k).ceil() as i32);
        self.q.colocar(self.meio.0 - w / 2, self.meio.1 - h / 2, w, h)?;
        self.pintar_fundo()?;
        self.pintar_filtro(g)?;
        self.por_imagens(deslizar);
        self.pintar(g, deslizar)?;
        Ok(())
    }
    pub fn quantas(&self) -> usize {
        self.janelas.len()
    }
    /// `None` quando nada combina com o que foi digitado.
    pub fn escolhida(&self) -> Option<Escolha> {
        let janela = self.janelas.get(self.escolhida).map(|j| Escolha::Janela(j.h));
        janela.or_else(|| self.programas.get(self.escolhida).cloned().map(Escolha::App))
    }
    /// Já não escuta ninguém. `ver`: num toque rápido, ainda fica um pouco à mostra; depois some aos poucos.
    pub fn fechar(&mut self, ver: bool) {
        let resta = if ver { VISTO.saturating_sub(self.desde.elapsed()) } else { Duration::ZERO };
        (self.aberto, self.desde) = (false, Instant::now());
        self.q.desligar(CONFERIR);
        self.q.desligar(PINTAR);
        self.q.alarme(SUMIR, (resta.as_millis() as u32).max(10));
    }
    fn por_imagens(&mut self, deslizar: bool) {
        if !self.modo.com_imagem() {
            return;
        }
        if self.modo == Modo::Carrossel {
            // Cada uma vai para o lugar dela e cresce ou encolhe no caminho, sem ser criada de novo
            let altura = altura_do_palco((self.cabe.0, self.cabe.1 - if self.filtro.is_empty() { 0.0 } else { FILTRO }));
            let uma = |((j, r), forma): ((&Janela, &Rect), &f32)| {
                let i = imagem(*r);
                let pose = Pose {
                    x: (i.cx() * self.k).round(),
                    y: (i.cy() * self.k).round(),
                    size: i.h / altura,
                    opacity: self.forca(*r),
                };
                (j.h, rect(0.0, 0.0, largura_cheia(*forma, altura), altura).scale(self.k), pose)
            };
            let l: Vec<_> = self.janelas.iter().zip(&self.lugares).zip(&self.formas).map(uma).collect();
            let raio = if self.v.raio > 0.0 { 9.0 * self.k } else { 0.0 };
            return self.imagens.stage(&l, raio, if deslizar { ANDAR } else { Duration::ZERO });
        }
        let l: Vec<_> = self.janelas.iter().zip(&self.lugares).map(|(j, r)| (j.h, imagem(*r).scale(self.k))).collect();
        let raio = if self.v.raio > 0.0 { 6.0 * self.k } else { 0.0 };
        self.imagens.show(&l, raio);
    }
    /// No carrossel: as do lado ficam mais apagadas, e as que não cabem somem.
    fn forca(&self, r: Rect) -> f32 {
        let maior = self.lugares.get(self.escolhida).map_or(r.h, |m| m.h);
        match () {
            _ if self.modo != Modo::Carrossel => 1.0,
            _ if !aparece(r, self.tamanho.0) => 0.0,
            _ if r.h < maior - 1.0 => 0.72,
            _ => 1.0,
        }
    }
    /// Outra foi escolhida: no carrossel, todas mudam de lugar.
    fn mudou(&mut self, g: &mut Guardados) -> Result<()> {
        if self.modo == Modo::Carrossel && !self.janelas.is_empty() {
            self.montar();
            self.por_imagens(true);
        } else if self.janelas.is_empty() {
            self.pintar_filtro(g)?;
        }
        self.pintar(g, true)
    }
    /// A lista de programas instalados chegou.
    pub fn chegaram_apps(&mut self, g: &mut Guardados) -> Result<()> {
        if self.filtro.is_empty() || !self.janelas.is_empty() {
            return Ok(());
        }
        self.filtrar(g)
    }
    /// Fecha a janela escolhida; as outras se juntam. Devolve se ainda sobrou alguma.
    pub fn fechar_escolhida(&mut self, g: &mut Guardados) -> Result<bool> {
        let i = self.escolhida;
        if i >= self.janelas.len() {
            return Ok(true);
        }
        let h = self.janelas.remove(i).h;
        abertas::fechar(h);
        self.todas.retain(|j| j.h != h);
        if self.todas.is_empty() {
            return Ok(false);
        }
        if self.janelas.is_empty() {
            self.filtro.clear();
            self.programas.clear();
            self.janelas = self.todas.clone();
        }
        self.escolhida = depois_de_fechar(i, i, self.janelas.len());
        self.montar();
        self.enfileirar()?;
        self.ajustar(g, true)?;
        Ok(true)
    }
    /// Digitou ou apagou: ficam as que combinam.
    fn filtrar(&mut self, g: &mut Guardados) -> Result<()> {
        let programa = |j: &Janela| crate::programas::sem_extensao(&j.caminho);
        self.janelas = self.todas.iter().filter(|j| combina(&self.filtro, &j.titulo, &programa(j))).cloned().collect();
        self.programas = vec![];
        if self.janelas.is_empty() {
            g.renovar(false); // se ainda não temos a lista, ela chega em `chegaram_apps`
            self.programas = procurar(&g.apps, &self.filtro);
            self.programas.truncate(SUGESTOES);
        }
        self.escolhida = 0;
        self.montar();
        self.enfileirar()?;
        self.ajustar(g, true)
    }
    pub fn andar(&mut self, passo: i32, g: &mut Guardados) -> Result<()> {
        self.escolhida = andar(self.escolhida, passo, self.lugares.len());
        self.mudou(g)
    }
    pub fn seta(&mut self, t: u16, g: &mut Guardados) -> Result<()> {
        let s = match VIRTUAL_KEY(t) {
            VK_LEFT => return self.andar(-1, g),
            VK_RIGHT => return self.andar(1, g),
            VK_UP => Seta::Cima,
            VK_BACK => {
                return if self.filtro.pop().is_some() { self.filtrar(g) } else { Ok(()) };
            }
            VK_SPACE if self.filtro.is_empty() => return Ok(()),
            VK_SPACE => {
                self.filtro.push(' ');
                return self.filtrar(g);
            }
            // Os números vão direto a uma janela, a não ser no meio do que está sendo digitado
            _ if (VK_A.0..=VK_Z.0).contains(&t) || (!self.filtro.is_empty() && (VK_0.0..=VK_9.0).contains(&t)) => {
                self.filtro.push((t as u8 as char).to_ascii_lowercase());
                return self.filtrar(g);
            }
            VK_0 => return Ok(()),
            _ if (VK_1.0..=VK_9.0).contains(&t) => {
                self.escolhida = ((t - VK_1.0) as usize).min(self.lugares.len().saturating_sub(1));
                return self.mudou(g);
            }
            _ => Seta::Baixo,
        };
        if self.modo == Modo::Carrossel && !self.janelas.is_empty() {
            return Ok(()); // é uma fila só: para cima e para baixo não levam a lugar nenhum
        }
        self.escolhida = vizinho(&self.lugares, Some(self.escolhida), s).unwrap_or(self.escolhida);
        self.mudou(g)
    }
    /// Um ícone chegou.
    pub fn sujar(&self) {
        if self.aberto {
            self.q.alarme(PINTAR, 30);
        }
    }
    fn em(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        self.lugares.iter().position(|r| r.contains(x, y) && self.forca(*r) > 0.0)
    }
    pub fn tratar(&mut self, e: NoQuadro, g: &mut Guardados) -> Result<Depois> {
        match e {
            NoQuadro::Alarme(SUMIR) => {
                self.q.desligar(SUMIR);
                if !self.aberto {
                    fade(&self.q.raiz, None, 0.0, SAIDA, Duration::ZERO)?;
                    self.imagens.fade(1.0, 0.0, SAIDA);
                    self.q.alarme(SUMIU, SAIDA.as_millis() as u32 + 20);
                }
            }
            NoQuadro::Alarme(SUMIU) => {
                self.q.desligar(SUMIU);
                if !self.aberto {
                    self.q.mostrar(false);
                    self.imagens.clear(); // escondidas, elas ainda dariam trabalho ao Windows
                }
            }
            _ if !self.aberto => {}
            NoQuadro::Alarme(PINTAR) => {
                self.q.desligar(PINTAR);
                if self.janelas.is_empty() {
                    self.pintar_filtro(g)?;
                }
                self.pintar(g, true)?;
            }
            // O aviso de que soltaram o Alt pode se perder (na tela de permissão do Windows, por exemplo)
            NoQuadro::Alarme(CONFERIR) if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 => return Ok(Depois::Escolher),
            // Passar o mouse não escolhe: ele se mexe sozinho durante um jogo. Só o clique vale
            NoQuadro::Soltou(x, y) => {
                if let Some(i) = self.em(x, y) {
                    self.escolhida = i;
                    return Ok(Depois::Escolher);
                }
            }
            NoQuadro::Menu(..) => return Ok(Depois::Fechar),
            NoQuadro::Roda(q) => self.andar(-q.signum(), g)?,
            _ => {}
        }
        Ok(Depois::Nada)
    }
    fn pintar_fundo(&self) -> Result<()> {
        let tudo = rect(0.0, 0.0, self.tamanho.0, self.tamanho.1);
        let Some(m) = &self.moldura else { return Ok(()) };
        match &m.fundo {
            Fundo::Pintado(c) => c.paint(tudo.w, tudo.h, self.k, |p| tarefas::relevo(p, tudo, false)),
            Fundo::Formas(cheio, borda) => {
                let (r, raio) = (tudo.scale(self.k), self.v.raio * self.k);
                cheio.go(r, raio, None, Duration::ZERO)?;
                borda.go(r, raio, None, Duration::ZERO)
            }
        }
    }
    /// Leva a faixa de uma janela ao lugar dela, na mesma curva e no mesmo tempo das imagens.
    fn levar_faixa(&mut self, i: usize, para: (f32, f32), forca: f32, deslizar: bool) -> Result<()> {
        let (v, chave) = (self.faixas[i].camada.visual.clone(), Some((para, forca > 0.0)));
        let antes = std::mem::replace(&mut self.faixas[i].onde, chave);
        if antes == chave && deslizar {
            return Ok(());
        }
        let tempo = if deslizar && antes.is_some() && self.modo == Modo::Carrossel {
            ANDAR
        } else {
            Duration::ZERO
        };
        fade(&v, None, if forca > 0.0 { 1.0 } else { 0.0 }, tempo, Duration::ZERO)?;
        let c = &self.gfx.compositor;
        let a = c.CreateVector3KeyFrameAnimation()?;
        let ponto = |x, y| Vector2 { X: x, Y: y };
        let curva = c.CreateCubicBezierEasingFunction(ponto(1.0 / 3.0, 2.0 / 3.0), ponto(2.0 / 3.0, 1.0))?;
        let ate = Vector3 { X: para.0, Y: para.1, Z: 0.0 };
        if tempo.is_zero() {
            a.InsertKeyFrame(0.0, ate)?;
        }
        a.InsertKeyFrameWithEasingFunction(1.0, ate, &curva)?;
        a.SetDuration(span(tempo.max(Duration::from_millis(1))))?;
        v.StartAnimation(h!("Offset"), &a)
    }
    fn pintar_filtro(&self, g: &mut Guardados) -> Result<()> {
        let c = &self.q.camada;
        let vazio = self.janelas.is_empty();
        c.visual.SetIsVisible(!self.filtro.is_empty())?;
        if self.filtro.is_empty() {
            return Ok(());
        }
        let v = &self.v;
        com_letra(&self.gfx, v.fonte, || {
            c.paint(self.tamanho.0, if vazio { self.tamanho.1 } else { MARGEM + FILTRO }, self.k, |p| {
                let estilo = |size, align, color| TextStyle {
                    size,
                    weight: 400,
                    align,
                    color,
                    wrap: false,
                };
                let r = rect(MARGEM, MARGEM - 4.0, self.tamanho.0 - MARGEM * 2.0, 32.0);
                p.fill(r, v.raio.min(10.0), v.texto.alpha(0.08));
                p.icon('\u{E721}', rect(r.x + 8.0, r.y, 18.0, r.h), 13.0, v.texto.alpha(0.6));
                p.text(&self.filtro, rect(r.x + 34.0, r.y, r.w - 44.0, r.h), estilo(14.0, Align::Left, v.texto));
                if vazio && !self.programas.is_empty() {
                    p.text(
                        "Nenhuma janela aberta. Solte o Alt para abrir:",
                        rect(MARGEM + 4.0, MARGEM + FILTRO - 2.0, r.w - 8.0, 20.0),
                        estilo(12.0, Align::Left, v.texto.alpha(0.6)),
                    );
                    for (i, (a, r)) in self.programas.iter().zip(&self.lugares).enumerate() {
                        let cor = if i == self.escolhida { v.texto_realce } else { v.texto };
                        if let Some(b) = g.icone(a.imagem(), 48) {
                            p.image_fit(&b, rect(r.x + 10.0, r.cy() - 12.0, 24.0, 24.0), 1.0);
                        }
                        p.text(&a.nome, rect(r.x + 46.0, r.y, r.w - 56.0, r.h), estilo(14.0, Align::Left, cor));
                    }
                } else if vazio {
                    let r = rect(MARGEM, FILTRO + MARGEM, self.tamanho.0 - MARGEM * 2.0, self.tamanho.1 - FILTRO - MARGEM * 2.0);
                    p.text("Nenhuma janela nem programa com esse nome", r, estilo(13.0, Align::Center, v.texto.alpha(0.6)));
                }
            })
        })
    }
    /// `deslizar`: a marca vai até a escolhida, em vez de já aparecer nela.
    fn pintar(&mut self, g: &mut Guardados, deslizar: bool) -> Result<()> {
        for i in 0..self.janelas.len() {
            let r = self.lugares[i];
            let lugar = r.scale(self.k);
            self.levar_faixa(i, (lugar.x.round(), lugar.y.round()), self.forca(r), deslizar)?;
        }
        let (v, modo) = (&self.v, self.modo);
        let mola = (!self.retro && deslizar).then(|| Spring::new(38.0, 0.88));
        if let Some(m) = &self.moldura {
            // Sem nenhuma, a marca some
            let onde = self.lugares.get(self.escolhida).map_or(rect(0.0, 0.0, 0.0, 0.0), |r| r.scale(self.k));
            m.realce.go(onde, v.raio.min(12.0) * self.k, mola, Duration::ZERO)?;
        }
        com_letra(&self.gfx, v.fonte, || {
            for (i, (j, r)) in self.janelas.iter().zip(&self.lugares).enumerate() {
                let aqui = i == self.escolhida;
                let grande = modo == Modo::Icones;
                let icone = g.icone(
                    if j.icone.is_empty() { &j.caminho } else { &j.icone },
                    crate::icones::para(if grande { 48.0 } else { 24.0 }, self.k),
                );
                let faixa = &mut self.faixas[i];
                let altura = if modo.com_imagem() { TITULO } else { r.h };
                let agora = Some((aqui, icone.is_some(), (r.w, altura), j.titulo.clone()));
                if faixa.pintada == agora {
                    continue;
                }
                faixa.camada.paint(r.w, altura, self.k, |p| {
                    let (q, nome) = match modo {
                        Modo::Icones => (rect(r.w / 2.0 - 24.0, 12.0, 48.0, 48.0), rect(8.0, 66.0, r.w - 16.0, 20.0)),
                        Modo::Lista => (rect(12.0, altura / 2.0 - 11.0, 22.0, 22.0), rect(46.0, 0.0, r.w - 58.0, altura)),
                        _ => {
                            let q = rect(BORDA + 1.0, 7.0, 16.0, 16.0);
                            (q, rect(q.right() + 7.0, 0.0, r.w - q.right() - 7.0 - BORDA, TITULO))
                        }
                    };
                    if let Some(b) = &icone {
                        p.image_fit(b, q, 1.0);
                    }
                    let estilo = TextStyle {
                        size: if modo == Modo::Lista { 13.0 } else { 12.0 },
                        weight: if aqui { 600 } else { 400 },
                        align: if grande { Align::Center } else { Align::Left },
                        color: if aqui { v.texto_realce } else { v.texto },
                        wrap: false,
                    };
                    p.text(&j.titulo, nome, estilo);
                })?;
                faixa.pintada = agora;
            }
            Ok(())
        })
    }
}
impl Drop for Alternador {
    fn drop(&mut self) {
        self.imagens.recover(); // antes da janela em que elas estão
    }
}
