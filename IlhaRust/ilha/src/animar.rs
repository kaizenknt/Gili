//! O movimento das janelas, diferente em cada estilo: um efeito quando uma janela abre ou volta, e a viagem dela
//! até o dock ou a barra quando minimiza. Quem move é o compositor; aqui só se diz de onde e para onde.
//! O programa que está abrindo não espera por nada disto: o efeito passa por cima da janela, que já está pronta.
use crate::evento::NoQuadro;
use crate::janelas::tela_em;
use crate::mosaico::visivel;
use crate::quadro::{Quadro, Qual};
use crate::voo::{self, Voo};
use crate::{abertas, util};
use nucleo::estilo::{Entrada, Movimento, Saida};
use smooth_compose::glass::{span, ui_color};
use smooth_compose::Gfx;
use smooth_shapes::color::{rgb, Color};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const FIM: usize = 1;
/// x, y, largura e altura, em pixels da tela.
pub type Lugar = [f32; 4];

pub struct Animador {
    pub m: Movimento,
    /// Quantas entradas e saídas já houve; só as primeiras vão para o registro.
    contadas: (u32, u32),
    pub cor: Color,
    gfx: Rc<Gfx>,
    q: Quadro,
    voo: Option<Voo>,
    /// As janelas que já apareceram: o efeito de abrir é uma vez só.
    vistas: HashSet<isize>,
    /// Onde cada uma estava antes de minimizar.
    lugares: HashMap<isize, (Lugar, bool)>,
}

/// O Windows anima ao minimizar, e deixamos a nossa no lugar?
static TROCAMOS: AtomicBool = AtomicBool::new(false);

fn animacao_do_windows(sim: bool) {
    let mut a = ANIMATIONINFO {
        cbSize: size_of::<ANIMATIONINFO>() as u32,
        iMinAnimate: sim as i32,
    };
    unsafe {
        // Sem gravar: ao reiniciar, o Windows volta sozinho ao que a pessoa escolheu
        let _ = SystemParametersInfoW(SPI_SETANIMATION, a.cbSize, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
}
/// Ao fechar, mesmo por erro.
pub fn devolver() {
    if TROCAMOS.swap(false, SeqCst) {
        animacao_do_windows(minimiza_animado());
    }
}
/// O mesmo, feito pelo vigia no lugar de uma ilha encerrada.
pub fn devolver_de_outro() {
    animacao_do_windows(minimiza_animado());
}
/// O que a pessoa escolheu no Windows para minimizar e maximizar.
fn minimiza_animado() -> bool {
    util::ler_texto(r"Control Panel\Desktop\WindowMetrics", "MinAnimate").as_deref() != Some("0")
}
fn efeitos_do_windows() -> bool {
    let mut sim = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut sim as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    sim.as_bool()
}

/// Uma janela de programa, à mostra e de tamanho normal? O título pode ainda não ter chegado.
fn vale(h: isize) -> bool {
    let j = HWND(h as _);
    unsafe {
        let estilo = GetWindowLongPtrW(j, GWL_STYLE) as u32;
        if !IsWindowVisible(j).as_bool() || IsIconic(j).as_bool() || estilo & WS_CAPTION.0 != WS_CAPTION.0 {
            return false;
        }
    }
    let r = visivel(h);
    r.right - r.left >= 160 && r.bottom - r.top >= 90 && abertas::e_de_programa(j)
}
fn lugar_de(h: isize) -> Lugar {
    let r = visivel(h);
    [r.left, r.top, r.right - r.left, r.bottom - r.top].map(|v| v as f32)
}
/// Onde a janela minimizada ficaria ao voltar.
pub fn onde_estava(h: isize) -> Option<(Lugar, bool)> {
    let mut p = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(HWND(h as _), &mut p).ok()? };
    let r = p.rcNormalPosition;
    let (tela, livre) = tela_em(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    if p.flags.contains(WPF_RESTORETOMAXIMIZED) {
        return Some(([livre.0, livre.1, livre.2 - livre.0, livre.3 - livre.1].map(|v| v as f32), true));
    }
    // Este retângulo conta a partir da área livre, não do canto da tela
    let (dx, dy) = (livre.0 - tela.area.0, livre.1 - tela.area.1);
    Some(([r.left + dx, r.top + dy, r.right - r.left, r.bottom - r.top].map(|v| v as f32), false))
}

impl Animador {
    pub fn novo(gfx: &Rc<Gfx>, m: Movimento, cor: Color) -> Result<Animador> {
        let q = Quadro::novo(gfx, Qual::Efeitos)?;
        let voa = m.saida != Saida::Contornos;
        TROCAMOS.store(true, SeqCst);
        crate::vigia::chamar();
        animacao_do_windows(false);
        // Para saber, pelo registro, se elas estão mesmo rodando
        util::anotar(&format!(
            "animações: abrir {:?}, minimizar {:?}, {} ms (no Windows: efeitos {}, minimizar {})",
            m.entrada,
            m.saida,
            m.ms,
            efeitos_do_windows(),
            minimiza_animado()
        ));
        Ok(Animador {
            m,
            contadas: (0, 0),
            cor,
            gfx: gfx.clone(),
            q,
            voo: voa.then(Voo::novo),
            vistas: abertas::listar().iter().map(|j| j.h).collect(),
            lugares: HashMap::new(),
        })
    }
    pub fn serve(&self, gfx: &Gfx, m: Movimento, cor: Color) -> bool {
        (self.m, self.cor) == (m, cor) && self.q.serve(gfx)
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<()> {
        if let NoQuadro::Alarme(FIM) = e {
            self.q.desligar(FIM);
            self.q.mostrar(false);
            self.q.raiz.Children()?.RemoveAll()?;
        }
        Ok(())
    }
    /// A janela em uso mudou de lugar ou de tamanho. Devolve se acabou de ser maximizada ou voltou ao normal.
    pub fn anotar(&mut self, h: isize) -> bool {
        if h == 0 || !self.vistas.contains(&h) || !vale(h) {
            return false;
        }
        if self.lugares.len() > 80 {
            let vivas = |h: &isize| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool();
            self.lugares.retain(|h, _| vivas(h));
            self.vistas.retain(vivas);
        }
        let zoom = unsafe { IsZoomed(HWND(h as _)) }.as_bool();
        self.lugares.insert(h, (lugar_de(h), zoom)).is_some_and(|antes| antes.1 != zoom)
    }
    /// Uma janela apareceu ou veio para a frente. Só conta a primeira vez.
    pub fn conheceu(&mut self, h: isize, botao: Option<Lugar>) -> Result<()> {
        if self.vistas.contains(&h) || !vale(h) {
            return Ok(());
        }
        self.vistas.insert(h);
        self.anotar(h);
        self.entrar(h, botao)
    }
    pub fn fechou(&mut self, h: isize) {
        self.vistas.remove(&h);
        self.lugares.remove(&h);
    }
    /// O efeito em volta da janela, que já está no lugar dela.
    pub fn entrar(&mut self, h: isize, botao: Option<Lugar>) -> Result<()> {
        let Some(qual) = self.m.entrada.filter(|_| vale(h)) else { return Ok(()) };
        self.contadas.0 += 1;
        if self.contadas.0 <= 3 {
            util::anotar(&format!("animação de abrir {qual:?} em {:?}", lugar_de(h)));
        }
        let r = lugar_de(h);
        let reta = crate::molduras::reta() || unsafe { IsZoomed(HWND(h as _)) }.as_bool();
        self.tocar(r, |s, p, raio| match qual {
            // Do botão na barra; sem ele, do meio da janela
            Entrada::Contornos => s.contornos(botao.map_or([p[0] + p[2] / 2.0, p[1] + p[3] / 2.0, 1.0, 1.0], |b| s.aqui(b)), p),
            Entrada::Onda => s.onda(p, if reta { 0.0 } else { raio }),
            Entrada::Varredura => s.varredura(p),
            Entrada::Mira => s.mira(p),
            Entrada::Reflexo => s.reflexo(p),
            Entrada::Cortina => s.cortina(p),
            Entrada::Nevoa => s.nevoa(p, if reta { 0.0 } else { raio }),
            Entrada::Traco => s.traco(p, if reta { 0.0 } else { raio }),
        })
    }
    /// A janela foi minimizada: vai até `para`, o ícone dela.
    pub fn sair(&mut self, h: isize, para: Lugar) -> Result<()> {
        let Some((de, _)) = self.lugares.get(&h).copied().or_else(|| onde_estava(h)) else {
            return Ok(());
        };
        if de[2] < 120.0 || de[3] < 60.0 {
            return Ok(());
        }
        self.contadas.1 += 1;
        if self.contadas.1 <= 3 {
            util::anotar(&format!("animação de minimizar {:?} de {de:?} para {para:?}", self.m.saida));
        }
        match &self.voo {
            Some(v) => {
                v.voar(voo::Pedido {
                    janela: h,
                    de,
                    para,
                    saida: self.m.saida,
                    ms: self.m.ms,
                });
                Ok(())
            }
            None => self.tocar(de, |s, p, _| s.contornos(p, s.aqui(para))),
        }
    }
    /// Prepara a camada no monitor da janela e deixa `f` montar o efeito nela.
    fn tocar(&mut self, r: Lugar, f: impl FnOnce(&Cena, Lugar, f32) -> Result<()>) -> Result<()> {
        let tela = tela_em(((r[0] + r[2] / 2.0) as i32, (r[1] + r[3] / 2.0) as i32)).0;
        let (l, t, d, b) = tela.area;
        self.q.colocar(l, t, d - l, b - t)?;
        self.q.raiz.Children()?.RemoveAll()?;
        let s = Cena {
            c: &self.gfx.compositor,
            raiz: &self.q.raiz,
            canto: (l as f32, t as f32),
            tamanho: Vector2 {
                X: (d - l) as f32,
                Y: (b - t) as f32,
            },
            k: tela.escala,
            tempo: Duration::from_millis(self.m.ms as u64),
            cor: self.cor,
        };
        f(&s, s.aqui(r), 8.0 * tela.escala)?;
        unsafe {
            // Por cima da janela nova, mesmo se ela também for "sempre visível"
            let _ = SetWindowPos(self.q.janela, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.q.mostrar(true);
        self.q.alarme(FIM, self.m.ms * 2 + 60);
        Ok(())
    }
}
impl Drop for Animador {
    fn drop(&mut self) {
        devolver();
    }
}

// ---------------------------------------------------------------- os efeitos

struct Cena<'a> {
    c: &'a Compositor,
    raiz: &'a ContainerVisual,
    canto: (f32, f32),
    tamanho: Vector2,
    k: f32,
    tempo: Duration,
    cor: Color,
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}
const NADA: Duration = Duration::ZERO;

impl Cena<'_> {
    /// Da tela para esta camada.
    fn aqui(&self, r: Lugar) -> Lugar {
        [r[0] - self.canto.0, r[1] - self.canto.1, r[2], r[3]]
    }
    fn ritmo(&self) -> Result<CubicBezierEasingFunction> {
        self.c.CreateCubicBezierEasingFunction(v2(0.2, 0.8), v2(0.2, 1.0))
    }
    /// Leva um número por estes pontos: (parte do tempo, valor).
    fn numero(&self, o: &impl Interface, nome: &HSTRING, pontos: &[(f32, f32)], depois: Duration) -> Result<()> {
        let (a, ritmo) = (self.c.CreateScalarKeyFrameAnimation()?, self.ritmo()?);
        for (t, v) in pontos {
            a.InsertKeyFrameWithEasingFunction(*t, *v, &ritmo)?;
        }
        a.SetDuration(span(self.tempo))?;
        a.SetDelayTime(span(depois))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        o.cast::<CompositionObject>()?.StartAnimation(nome, &a)
    }
    fn par(&self, o: &impl Interface, nome: &HSTRING, de: Vector2, ate: Vector2, depois: Duration) -> Result<()> {
        let a = self.c.CreateVector2KeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, de)?;
        a.InsertKeyFrameWithEasingFunction(1.0, ate, &self.ritmo()?)?;
        a.SetDuration(span(self.tempo))?;
        a.SetDelayTime(span(depois))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        o.cast::<CompositionObject>()?.StartAnimation(nome, &a)
    }
    /// Uma folha de cor lisa.
    fn folha(&self, em: &ContainerVisual, r: Lugar, cor: Color) -> Result<SpriteVisual> {
        let f = self.c.CreateSpriteVisual()?;
        f.SetBrush(&self.c.CreateColorBrushWithColor(ui_color(cor))?)?;
        f.SetOffset(v3(r[0], r[1]))?;
        f.SetSize(v2(r[2], r[3]))?;
        em.Children()?.InsertAtTop(&f)?;
        Ok(f)
    }
    /// Uma caixa que corta o que passa dela.
    fn caixa(&self, r: Lugar) -> Result<ContainerVisual> {
        let v = self.c.CreateContainerVisual()?;
        v.SetOffset(v3(r[0], r[1]))?;
        v.SetSize(v2(r[2], r[3]))?;
        v.SetClip(&self.c.CreateInsetClip()?)?;
        self.raiz.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }
    /// Um contorno do tamanho de `r`.
    fn contorno(&self, r: Lugar, raio: f32, grosso: f32, cor: Color) -> Result<(ShapeVisual, CompositionRoundedRectangleGeometry)> {
        let g = self.c.CreateRoundedRectangleGeometry()?;
        g.SetOffset(v2(r[0], r[1]))?;
        g.SetSize(v2(r[2], r[3]))?;
        g.SetCornerRadius(v2(raio, raio))?;
        let forma = self.c.CreateSpriteShapeWithGeometry(&g)?;
        forma.SetStrokeThickness(grosso)?;
        forma.SetStrokeBrush(&self.c.CreateColorBrushWithColor(ui_color(cor))?)?;
        let v = self.c.CreateShapeVisual()?;
        v.SetSize(self.tamanho)?;
        v.Shapes()?.Append(&forma)?;
        self.raiz.Children()?.InsertAtTop(&v)?;
        Ok((v, g))
    }
    fn degrade(&self, pontos: &[(f32, Color)], de: Vector2, ate: Vector2) -> Result<CompositionLinearGradientBrush> {
        let b = self.c.CreateLinearGradientBrush()?;
        b.SetStartPoint(de)?;
        b.SetEndPoint(ate)?;
        for (t, cor) in pontos {
            b.ColorStops()?.Append(&self.c.CreateColorGradientStopWithOffsetAndColor(*t, ui_color(*cor))?)?;
        }
        Ok(b)
    }

    fn contornos(&self, de: Lugar, ate: Lugar) -> Result<()> {
        for (i, forca) in [1.0, 0.7, 0.45, 0.25].into_iter().enumerate() {
            let depois = self.tempo.mul_f32(0.14 * i as f32);
            // Claro e escuro lado a lado: aparece em qualquer fundo
            for (cor, d) in [(rgb(0x101010), 1.0), (self.cor, 0.0)] {
                let d = d * self.k;
                let (v, g) = self.contorno(de, 0.0, 2.0 * self.k, cor)?;
                self.par(&g, h!("Offset"), v2(de[0] + d, de[1] + d), v2(ate[0] + d, ate[1] + d), depois)?;
                self.par(&g, h!("Size"), v2(de[2], de[3]), v2(ate[2], ate[3]), depois)?;
                self.numero(&v, h!("Opacity"), &[(0.0, forca), (0.8, forca), (1.0, 0.0)], depois)?;
            }
        }
        Ok(())
    }
    fn onda(&self, r: Lugar, raio: f32) -> Result<()> {
        for (i, (longe, forca, grosso)) in [(26.0, 0.95, 4.0), (52.0, 0.6, 3.0)].into_iter().enumerate() {
            let depois = self.tempo.mul_f32(0.18 * i as f32);
            let q = longe * self.k;
            let (v, g) = self.contorno(r, raio, grosso * self.k, self.cor)?;
            self.par(&g, h!("Offset"), v2(r[0], r[1]), v2(r[0] - q, r[1] - q), depois)?;
            self.par(&g, h!("Size"), v2(r[2], r[3]), v2(r[2] + q * 2.0, r[3] + q * 2.0), depois)?;
            self.par(&g, h!("CornerRadius"), v2(raio, raio), v2(raio + q, raio + q), depois)?;
            self.numero(&v, h!("Opacity"), &[(0.0, forca), (1.0, 0.0)], depois)?;
        }
        Ok(())
    }
    fn varredura(&self, r: Lugar) -> Result<()> {
        let v = self.caixa(r)?;
        // Embaixo da linha a tela ainda está "apagada"
        let escuro = self.folha(&v, [0.0, 0.0, r[2], r[3]], Color::BLACK.alpha(0.88))?;
        self.numero(&escuro, h!("Offset.Y"), &[(0.0, 0.0), (1.0, r[3])], NADA)?;
        let brilho = self.folha(&v, [0.0, 0.0, r[2], 60.0 * self.k], self.cor)?;
        brilho.SetBrush(&self.degrade(&[(0.0, self.cor.alpha(0.0)), (1.0, self.cor.alpha(0.35))], v2(0.0, 0.0), v2(0.0, 1.0))?)?;
        self.numero(&brilho, h!("Offset.Y"), &[(0.0, -60.0 * self.k), (1.0, r[3] - 60.0 * self.k)], NADA)?;
        let linha = self.folha(&v, [0.0, 0.0, r[2], 2.0 * self.k], self.cor)?;
        self.numero(&linha, h!("Offset.Y"), &[(0.0, 0.0), (1.0, r[3])], NADA)?;
        self.numero(&v, h!("Opacity"), &[(0.0, 1.0), (0.85, 1.0), (1.0, 0.0)], NADA)
    }
    fn mira(&self, r: Lugar) -> Result<()> {
        let (braco, g, longe) = ((r[2].min(r[3]) * 0.14).min(46.0 * self.k), 3.0 * self.k, 44.0 * self.k);
        for (sx, sy) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let v = self.c.CreateContainerVisual()?;
            self.raiz.Children()?.InsertAtTop(&v)?;
            // Cada canto é um "L" virado para dentro
            self.folha(&v, [-sx * braco, -sy * g, braco, g], self.cor)?;
            self.folha(&v, [-sx * g, -sy * braco, g, braco], self.cor)?;
            let (x, y) = (r[0] + r[2] * sx, r[1] + r[3] * sy);
            let fora = |s: f32| if s > 0.0 { longe } else { -longe };
            self.numero(&v, h!("Offset.X"), &[(0.0, x + fora(sx)), (0.7, x), (1.0, x)], NADA)?;
            self.numero(&v, h!("Offset.Y"), &[(0.0, y + fora(sy)), (0.7, y), (1.0, y)], NADA)?;
            self.numero(&v, h!("Opacity"), &[(0.0, 0.0), (0.25, 1.0), (0.75, 1.0), (1.0, 0.0)], NADA)?;
        }
        Ok(())
    }
    fn reflexo(&self, r: Lugar) -> Result<()> {
        let v = self.caixa(r)?;
        let w = (r[2] * 0.35).max(120.0 * self.k);
        let luz = self.folha(&v, [0.0, -r[3] * 0.25, w, r[3] * 1.5], self.cor)?;
        let nada = self.cor.alpha(0.0);
        luz.SetBrush(&self.degrade(&[(0.0, nada), (0.5, self.cor.alpha(0.42)), (1.0, nada)], v2(0.0, 0.0), v2(1.0, 0.0))?)?;
        luz.SetCenterPoint(v3(w / 2.0, r[3] * 0.75))?;
        luz.SetRotationAngleInDegrees(18.0)?;
        self.numero(&luz, h!("Offset.X"), &[(0.0, -w * 1.6), (1.0, r[2] + w * 0.6)], NADA)
    }
    fn cortina(&self, r: Lugar) -> Result<()> {
        let v = self.caixa(r)?;
        let f = self.folha(&v, [0.0, 0.0, r[2], r[3]], self.cor)?;
        self.numero(&f, h!("Offset.X"), &[(0.0, 0.0), (1.0, -r[2])], NADA)?;
        self.numero(&f, h!("Opacity"), &[(0.0, 0.95), (1.0, 0.6)], NADA)
    }
    fn nevoa(&self, r: Lugar, raio: f32) -> Result<()> {
        let v = self.caixa(r)?;
        let f = self.folha(&v, [0.0, 0.0, r[2], r[3]], self.cor)?;
        self.numero(&f, h!("Opacity"), &[(0.0, 0.85), (1.0, 0.0)], NADA)?;
        let q = 22.0 * self.k;
        let (c, g) = self.contorno(r, raio, 3.0 * self.k, self.cor)?;
        self.par(&g, h!("Offset"), v2(r[0], r[1]), v2(r[0] - q, r[1] - q), NADA)?;
        self.par(&g, h!("Size"), v2(r[2], r[3]), v2(r[2] + q * 2.0, r[3] + q * 2.0), NADA)?;
        self.numero(&c, h!("Opacity"), &[(0.0, 0.8), (1.0, 0.0)], NADA)
    }
    fn traco(&self, r: Lugar, raio: f32) -> Result<()> {
        let (v, g) = self.contorno(r, raio, 3.0 * self.k, self.cor)?;
        self.numero(&g, h!("TrimEnd"), &[(0.0, 0.0), (0.8, 1.0), (1.0, 1.0)], NADA)?;
        self.numero(&v, h!("Opacity"), &[(0.0, 1.0), (0.7, 1.0), (1.0, 0.0)], NADA)
    }
}
