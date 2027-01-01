//! A janela dos painéis (mixer, jogos, balões dos widgets). Só existe enquanto está aberta.
use crate::campo::Campo;
use crate::evento::{enviar, Evento, NoPainel};
use crate::vivo::{Disco, Jeito, Letra};
use nucleo::cores::Cores;
use nucleo::painel::*;
use nucleo::texto;
use smooth_compose::glass::{fade, go};
use smooth_compose::play::bloom;
use smooth_compose::{Align, Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Painter, Shape, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// O alarme das chaves que estão deslizando, e quanto elas demoram.
const MEXENDO: usize = 2;
const DESLIZE: Duration = Duration::from_millis(210);

/// Com que nome a capa da música e o fundo tirado dela vêm entre os ícones.
pub const CAPA: &str = "musica:capa";
pub const AMBIENTE: &str = "musica:ambiente";

thread_local!(static DENTRO: Cell<bool> = const { Cell::new(false) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |e| enviar(Evento::NoPainel(e));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !DENTRO.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            avisar(NoPainel::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            DENTRO.set(false);
            avisar(NoPainel::MouseSaiu);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h); // o deslizador continua com o mouse fora do painel
            avisar(NoPainel::Apertou(x, y));
        }
        WM_LBUTTONUP => {
            avisar(NoPainel::Soltou(x, y));
            let _ = ReleaseCapture();
        }
        WM_MOUSEWHEEL => avisar(NoPainel::Roda((w.0 >> 16) as u16 as i16 as i32)),
        WM_TIMER => avisar(if w.0 == MEXENDO { NoPainel::Passo } else { NoPainel::Conferir }),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// Da música, só o tempo andou: basta a faixa dele.
fn so_o_andamento(nova: &Pintada, velha: &Pintada) -> Option<Rect> {
    let (Linha::Musica { tempo: Some(_), letra, .. }, Linha::Musica { tempo: t @ Some(_), .. }) = (&nova.linha, &velha.linha) else {
        return None;
    };
    let mut igual = nova.linha.clone();
    if let Linha::Musica { tempo, .. } = &mut igual {
        *tempo = *t;
    }
    let faixa = musica(nova.lugar, true, letra.is_some()).andamento?;
    (igual == velha.linha && nova.lugar == velha.lugar && nova.marcas == velha.marcas).then_some(faixa)
}

#[derive(Clone, Copy)]
struct Tinta {
    claro: bool,
    fundo: Color,
    texto: Color,
    sutil: Color,
    cartao: Color,
    trilho: Color,
    destaque: Color,
}
pub struct Painel {
    gfx: Rc<Gfx>,
    janela: HWND,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    camada: Layer,
    letra: Letra,
    /// Quanto da linha já foi cantado: quem diz é a ilha.
    pub cantada: Option<crate::vivo::Canto>,
    disco: Disco,
    /// A capa gira como um disco, em vez de ficar parada com os cantos redondos.
    pub com_disco: bool,
    /// De onde o painel cresceu, e para onde volta: a ilha, na janela dele.
    saiu_de: Option<Shape>,
    k: f32,
    largura: f32,
    /// Canto na tela e tamanho em pixels.
    canto: (i32, i32),
    tamanho: (i32, i32),
    /// Abriu acima do mouse: ao mudar de altura, quem fica parado é a base.
    preso_embaixo: bool,
    tinta: Tinta,
    pub linhas: Vec<Linha>,
    pintadas: Vec<Pintada>,
    lugares: Vec<Rect>,
    sobre: Option<u32>,
    apertado: Option<u32>,
    pub campo: Option<Campo>,
    soltou: bool,
    /// De onde e desde quando cada chave ou escolha está se mexendo.
    mexendo: HashMap<u32, (f32, Instant)>,
    brilho: Option<ContainerVisual>,
    pub parado: bool,
}
/// O que já está pintado numa linha: igual, ela não é pintada de novo.
#[derive(PartialEq)]
struct Pintada {
    linha: Linha,
    lugar: Rect,
    /// Cada parte que se clica: o mouse nela, e o movimento em que está. E as imagens usadas.
    marcas: Vec<(u32, u8, i64)>,
}
/// O que o mouse fez que interessa a quem montou o painel.
pub enum Feito {
    Clicou(u32),
    /// O deslizador, e o nível de 0 a 1.
    Deslizou(u32, f32),
    /// O andamento da música está na mão, neste ponto; e onde foi solto.
    Arrastando(f32),
    Pular(f32),
}

impl Painel {
    /// `onde`: dado o tamanho em pixels, o canto na tela e se fica preso pela base.
    pub fn novo(
        gfx: &Rc<Gfx>,
        c: &Cores,
        transparente: bool,
        k: f32,
        largura: f32,
        linhas: Vec<Linha>,
        onde: impl FnOnce((i32, i32)) -> ((i32, i32), bool),
    ) -> Result<Painel> {
        let neutro = if c.claro { rgb(0xF7F7F9) } else { rgb(0x1E1E21) };
        // Nas paletas o fundo é o da paleta; preto ou branco puro ficaria duro num painel grande
        let base = if c.solido == Color::BLACK || c.solido == Color::WHITE { neutro } else { c.solido };
        let tinta = Tinta {
            claro: c.claro,
            fundo: base.alpha(if transparente { 0.86 } else { 1.0 }),
            texto: c.texto,
            sutil: c.texto.alpha(0.62),
            cartao: c.texto.alpha(0.07),
            trilho: c.texto.alpha(0.22),
            destaque: c.destaque,
        };
        let (lugares, altura) = dispor(&linhas, largura);
        let tamanho = ((largura * k).ceil() as i32, (altura * k).ceil() as i32);
        let (canto, preso_embaixo) = onde(tamanho);
        let (w, h) = (tamanho.0 as f32, tamanho.1 as f32);
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Painel");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let j = CreateWindowExW(
                ex,
                classe,
                w!("Painel"),
                WS_POPUP,
                canto.0,
                canto.1,
                tamanho.0,
                tamanho.1,
                None,
                None,
                Some(instancia.into()),
                None,
            )?;
            DENTRO.set(false);
            let sim = BOOL(1);
            for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK] {
                let _ = DwmSetWindowAttribute(j, atributo, &sim as *const _ as _, 4);
            }
            let partes = || -> Result<_> {
                let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(j, true)?;
                let vidro = Glass::new(gfx, (w, h))?;
                let camada = gfx.layer()?;
                vidro.content.Children()?.InsertAtTop(&camada.visual)?;
                let (disco, letra) = (Disco::novo(gfx, &vidro.content)?, Letra::nova(gfx, &vidro.content)?);
                alvo.SetRoot(&vidro.root)?;
                let mut p = Palette::new(!tinta.claro, tinta.destaque, 0.5);
                p.tint = (tinta.fundo, tinta.fundo);
                p.solid = base;
                p.rim = tinta.texto.alpha(0.16);
                let fundo = if transparente { Backdrop::Live } else { Backdrop::Solid };
                vidro.style(&GlassStyle::new(gfx, fundo, k, 0.0)?, &p)?;
                Ok((alvo, vidro, camada, disco, letra))
            };
            let (alvo, vidro, camada, disco, letra) = partes().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            let p = Painel {
                gfx: gfx.clone(),
                janela: j,
                _alvo: alvo,
                vidro,
                camada,
                letra,
                cantada: None,
                disco,
                com_disco: false,
                saiu_de: None,
                k,
                largura,
                canto,
                tamanho,
                preso_embaixo,
                tinta,
                linhas,
                pintadas: vec![],
                lugares,
                sobre: None,
                apertado: None,
                campo: None,
                soltou: false,
                mexendo: HashMap::new(),
                brilho: None,
                parado: false,
            };
            p.forma()?;
            Ok(p)
        }
    }
    /// Depois de pintado: aparece e passa a conferir cliques fora. `ilha`: a largura, a altura e o raio dela em pixels, se
    /// o painel abre no lugar da ilha; aí é ela que cresce até virar o painel.
    pub fn mostrar(&mut self, ilha: Option<(f32, f32, f32)>) -> Result<()> {
        let ilha = ilha.filter(|_| !self.parado);
        self.vidro.show()?;
        if let Some((w, h, radius)) = ilha {
            let (w, h) = (w.min(self.tamanho.0 as f32), h.min(self.tamanho.1 as f32));
            let de = Shape {
                rect: rect((self.tamanho.0 as f32 - w) / 2.0, 0.0, w, h),
                radius,
            };
            self.vidro.move_to(de, None)?;
            // Sem passar do ponto: fora da janela não há onde desenhar
            self.vidro.move_to(self.inteira(), Some(Spring::new(19.0, 1.0)))?;
            fade(&self.vidro.content, Some(0.0), 1.0, Duration::from_millis(240), Duration::from_millis(60))?;
            self.saiu_de = Some(de);
        } else {
            fade(&self.vidro.root, Some(0.0), 1.0, Duration::from_millis(110), Duration::ZERO)?;
            let de = if self.preso_embaixo { 10.0 } else { -10.0 } * self.k;
            go(&self.vidro.root, h!("Offset.Y"), Some(de), 0.0, Some(Spring::new(28.0, 1.0)), Duration::ZERO)?;
        }
        unsafe {
            let _ = ShowWindow(self.janela, SW_SHOWNOACTIVATE);
            SetTimer(Some(self.janela), 1, 50, None);
        }
        Ok(())
    }
    fn inteira(&self) -> Shape {
        Shape {
            rect: rect(0.0, 0.0, self.tamanho.0 as f32, self.tamanho.1 as f32),
            radius: 16.0 * self.k,
        }
    }
    fn forma(&self) -> Result<()> {
        self.vidro.move_to(self.inteira(), None)
    }
    /// O campo de escrever, no lugar da linha `Campo`.
    pub fn abrir_campo(&mut self, varias: bool, inicial: &str, dica: PCWSTR) -> Result<()> {
        if let Some(lugar) = self.lugar_do_campo() {
            let t = self.tinta;
            // O campo não é transparente: usa a cor do cartão já misturada com a do painel
            let fundo = t.fundo.alpha(1.0).mix(t.texto.alpha(1.0), 0.08);
            self.campo = Some(Campo::novo(lugar, self.k, varias, inicial, dica, (t.texto.alpha(1.0), fundo, t.claro))?);
        }
        Ok(())
    }
    fn lugar_do_campo(&self) -> Option<(i32, i32, i32, i32)> {
        let i = self.linhas.iter().position(|l| matches!(l, Linha::Campo(_)))?;
        let r = self.lugares[i].scale(self.k);
        let h = r.h - 6.0 * self.k;
        Some((self.canto.0 + r.x as i32, self.canto.1 + r.y as i32, r.w as i32, h as i32))
    }
    /// Troca o conteúdo; se a altura mudou, a janela acompanha.
    pub fn trocar(&mut self, linhas: Vec<Linha>, icones: &HashMap<String, Option<Rc<Bitmap>>>) -> Result<()> {
        self.notar(&linhas);
        let (lugares, altura) = dispor(&linhas, self.largura);
        (self.linhas, self.lugares) = (linhas, lugares);
        let h = (altura * self.k).ceil() as i32;
        if h != self.tamanho.1 {
            if self.preso_embaixo {
                self.canto.1 += self.tamanho.1 - h;
            }
            self.tamanho.1 = h;
            let (x, y) = self.canto;
            let cresceu = h as f32 > self.vidro.target().rect.h;
            unsafe { SetWindowPos(self.janela, None, x, y, self.tamanho.0, h, SWP_NOACTIVATE | SWP_NOZORDER)? };
            self.vidro.resize_overlay(self.tamanho.0 as f32, h as f32)?;
            // No lugar da ilha ele continua crescendo de onde está, sem pular
            let mola = (cresceu && self.saiu_de.is_some()).then(|| Spring::new(24.0, 1.0));
            self.vidro.move_to(self.inteira(), mola)?;
            if let (Some(c), Some(l)) = (&self.campo, self.lugar_do_campo()) {
                c.colocar(l);
            }
        }
        self.pintar(icones)
    }

    /// O que vai trocar de lado começa a deslizar de onde está.
    fn notar(&mut self, novas: &[Linha]) {
        if self.parado {
            return;
        }
        let agora = Instant::now();
        let mut saem = vec![];
        for (a, b) in self.linhas.iter().zip(novas) {
            match (a, b) {
                (Linha::Chave { id, ligada, .. }, Linha::Chave { id: i, ligada: l, .. }) if id == i && ligada != l => saem.push((*id, *ligada as u8 as f32)),
                (Linha::Escolha { id, marcada, .. }, Linha::Escolha { id: i, marcada: m, .. }) if id == i && marcada != m => saem.push((*id, *marcada as f32)),
                (Linha::Ligas(a), Linha::Ligas(b)) => {
                    let mudou = a.iter().filter(|x| b.iter().any(|y| y.0 == x.0 && y.3 != x.3));
                    saem.extend(mudou.map(|x| (x.0, x.3 as u8 as f32)));
                }
                _ => {}
            }
        }
        if !saem.is_empty() {
            self.mexendo.extend(saem.into_iter().map(|(id, de)| (id, (de, agora))));
            unsafe { SetTimer(Some(self.janela), MEXENDO, 10, None) };
        }
    }
    /// Mais um quadro do que está deslizando.
    pub fn passo(&mut self, icones: &HashMap<String, Option<Rc<Bitmap>>>) -> Result<()> {
        self.mexendo.retain(|_, m| m.1.elapsed() < DESLIZE);
        if self.mexendo.is_empty() {
            let _ = unsafe { KillTimer(Some(self.janela), MEXENDO) };
        }
        self.pintar(icones)
    }
    /// Onde a peça está agora, a caminho de `para`.
    fn agora(&self, id: u32, para: f32) -> f32 {
        let Some((de, quando)) = self.mexendo.get(&id) else { return para };
        let t = (quando.elapsed().as_secs_f32() / DESLIZE.as_secs_f32()).min(1.0);
        de + (para - de) * (1.0 - (1.0 - t).powi(3))
    }
    /// Uma luz que se abre de onde clicaram.
    fn brilhar(&mut self, id: u32, x: i32, y: i32) -> Result<()> {
        let (px, py) = self.ponto(x, y);
        let Some((_, r)) = alvo(&self.linhas, &self.lugares, px, py).filter(|a| a.0 == id && !self.parado) else {
            return Ok(());
        };
        let pecas = self.vidro.content.Children()?;
        if let Some(b) = self.brilho.take() {
            pecas.Remove(&b)?;
        }
        let b = bloom(
            &self.gfx,
            r.scale(self.k),
            10.0 * self.k,
            (x as f32, y as f32),
            self.tinta.texto.alpha(0.30),
            Duration::from_millis(420),
        )?;
        pecas.InsertAtTop(&b)?;
        self.brilho = Some(b);
        Ok(())
    }
    /// Começa a sumir, já sem receber nada. Quem chamou guarda por um instante e depois solta.
    pub fn despedir(&mut self) -> Result<()> {
        self.campo = None;
        unsafe {
            for a in [1, MEXENDO] {
                let _ = KillTimer(Some(self.janela), a);
            }
            let _ = EnableWindow(self.janela, false);
        }
        if let Some(ilha) = self.saiu_de {
            // Encolhe de volta para o tamanho dela
            self.vidro.move_to(ilha, Some(Spring::new(36.0, 1.0)))?;
            fade(&self.vidro.content, None, 0.0, Duration::from_millis(80), Duration::ZERO)?;
            return fade(&self.vidro.root, None, 0.0, Duration::from_millis(80), Duration::from_millis(60));
        }
        fade(&self.vidro.root, None, 0.0, Duration::from_millis(110), Duration::ZERO)?;
        let para = if self.preso_embaixo { 8.0 } else { -8.0 } * self.k;
        go(&self.vidro.root, h!("Offset.Y"), None, para, Some(Spring::new(28.0, 1.0)), Duration::ZERO)
    }

    // ---------------------------------------------------------------- mouse

    fn ponto(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.k, y as f32 / self.k)
    }
    fn deslize(&self, id: u32, x: i32) -> Option<Feito> {
        let e_ele = |l: &Linha| matches!(l, Linha::Volume { id: i, .. } if *i == id);
        let i = self.linhas.iter().position(e_ele)?;
        Some(Feito::Deslizou(id, nivel_em(self.lugares[i], self.ponto(x, 0).0)))
    }
    /// Se é o andamento da música, em que parte dela está o mouse.
    fn no_andamento(&self, id: u32, x: i32) -> Option<f32> {
        self.linhas.iter().zip(&self.lugares).find_map(|(l, r)| match l {
            Linha::Musica {
                id: i, letra, tempo: Some(_), ..
            } if i + 3 == id => {
                let a = musica(*r, true, letra.is_some()).andamento?;
                Some(parte_em(a, self.ponto(x, 0).0))
            }
            _ => None,
        })
    }
    fn arraste(&self, id: u32, x: i32) -> Option<Feito> {
        self.no_andamento(id, x).map(Feito::Arrastando).or_else(|| self.deslize(id, x))
    }
    /// Devolve o que aconteceu e se é preciso pintar de novo.
    pub fn tratar(&mut self, e: &NoPainel) -> (Option<Feito>, bool) {
        let antes = (self.sobre, self.apertado);
        let em = |x, y| {
            let (x, y) = self.ponto(x, y);
            alvo(&self.linhas, &self.lugares, x, y).map(|a| a.0)
        };
        let feito = match *e {
            NoPainel::MouseMexeu(x, y) => match self.apertado.and_then(|id| self.arraste(id, x)) {
                Some(f) => Some(f),
                None => {
                    self.sobre = em(x, y);
                    None
                }
            },
            NoPainel::MouseSaiu => {
                self.sobre = None;
                None
            }
            NoPainel::Apertou(x, y) => {
                self.apertado = em(x, y);
                self.apertado.and_then(|id| self.arraste(id, x))
            }
            NoPainel::Soltou(x, y) => {
                let (era, agora) = (self.apertado, em(x, y));
                self.apertado = None;
                self.sobre = agora;
                if let Some(parte) = era.and_then(|id| self.no_andamento(id, x)) {
                    return (Some(Feito::Pular(parte)), true);
                }
                let clicou = era.filter(|id| Some(*id) == agora && self.deslize(*id, x).is_none());
                if let Some(id) = clicou {
                    let _ = self.brilhar(id, x, y); // sem a luz, o clique vale do mesmo jeito
                }
                clicou.map(Feito::Clicou)
            }
            _ => None,
        };
        (feito, antes != (self.sobre, self.apertado))
    }
    /// Clicaram em outro lugar da tela?
    pub fn clicou_fora(&mut self) -> bool {
        let apertado = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|t| unsafe { GetAsyncKeyState(t.0 as i32) } < 0);
        if !apertado {
            self.soltou = true;
            return false;
        }
        let (x, y) = crate::janelas::mouse();
        let (l, t) = self.canto;
        let dentro = x >= l && x < l + self.tamanho.0 && y >= t && y < t + self.tamanho.1;
        self.soltou && !dentro && self.apertado.is_none()
    }

    // ---------------------------------------------------------------- desenho

    pub fn pintar(&mut self, icones: &HashMap<String, Option<Rc<Bitmap>>>) -> Result<()> {
        self.dar_vida(icones)?;
        let (w, h) = (self.largura, self.tamanho.1 as f32 / self.k);
        let novas: Vec<Pintada> = self.linhas.iter().zip(&self.lugares).map(|(l, r)| self.como_esta(l, *r, icones)).collect();
        let velhas = std::mem::replace(&mut self.pintadas, novas);
        // Uma faixa para cada linha que mudou, com folga para o que passa um pouco dela
        const FOLGA: f32 = 3.0;
        let mut faixas = vec![];
        for (nova, velha) in self.pintadas.iter().zip(&velhas) {
            if nova != velha {
                let r = so_o_andamento(nova, velha).unwrap_or(nova.lugar);
                faixas.push((r.y - FOLGA, r.h + FOLGA * 2.0));
            }
        }
        let mesmas = velhas.len() == self.pintadas.len() && velhas.iter().zip(&self.pintadas).all(|(a, b)| a.lugar == b.lugar);
        let parte = faixas.iter().map(|f| f.1).sum::<f32>() / h.max(1.0);
        if mesmas && parte < 0.7 {
            let pintou = self.camada.repaint(w, h, self.k, &faixas, |p| {
                let visto = p.seen();
                for (l, r) in self.linhas.iter().zip(&self.lugares) {
                    if r.y - FOLGA < visto.bottom() && r.bottom() + FOLGA > visto.y {
                        self.linha(p, l, *r, icones);
                    }
                }
            })?;
            if pintou {
                return Ok(());
            }
        }
        self.camada.paint(w, h, self.k, |p| {
            for (l, r) in self.linhas.iter().zip(&self.lugares) {
                self.linha(p, l, *r, icones);
            }
        })
    }
    fn como_esta(&self, l: &Linha, lugar: Rect, icones: &HashMap<String, Option<Rc<Bitmap>>>) -> Pintada {
        let mut linha = l.clone();
        let em_uso = |nome: &str| icones.get(nome).and_then(|i| i.as_ref()).map_or(0, |i| Rc::as_ptr(i) as i64);
        let mut marcas: Vec<(u32, u8, i64)> = partes(l, lugar)
            .into_iter()
            .map(|(id, _)| {
                let mouse = (self.sobre == Some(id)) as u8 | ((self.apertado == Some(id)) as u8) << 1;
                (id, mouse, self.mexendo.get(&id).map_or(-1, |m| m.1.elapsed().as_micros() as i64))
            })
            .collect();
        match &mut linha {
            Linha::Volume { caminho, .. } | Linha::Programa { caminho, .. } => marcas.push((0, 0, em_uso(caminho))),
            Linha::Musica { letra, .. } => {
                // A letra é pintada por ela mesma: aqui só importa se há uma
                *letra = letra.as_ref().map(|_| Default::default());
                marcas.extend([(0, self.com_disco as u8, em_uso(CAPA)), (1, 0, em_uso(AMBIENTE))]);
            }
            _ => {}
        }
        Pintada { linha, lugar, marcas }
    }
    /// A letra e o disco, que se mexem por cima do desenho.
    fn dar_vida(&mut self, icones: &HashMap<String, Option<Rc<Bitmap>>>) -> Result<()> {
        let achada = self.linhas.iter().zip(&self.lugares).find_map(|(l, r)| match l {
            Linha::Musica { tocando, tempo, letra, .. } => Some((*tocando, letra, musica(*r, tempo.is_some(), letra.is_some()))),
            _ => None,
        });
        let Some((tocando, letra, m)) = achada else {
            self.disco.esconder()?;
            return self.letra.esconder();
        };
        match (letra, m.letra) {
            (Some(l), Some(onde)) => {
                let j = Jeito {
                    onde,
                    k: self.k,
                    duas: true,
                    cor: self.tinta.texto,
                    sutil: self.tinta.sutil,
                };
                self.letra.mostrar(j, l, &self.cantada, !self.parado)?;
            }
            _ => self.letra.esconder()?,
        }
        match icones.get(CAPA).and_then(|c| c.as_ref()).filter(|_| self.com_disco) {
            Some(c) => self.disco.mostrar(m.capa, self.k, c, tocando && !self.parado),
            None => self.disco.esconder(),
        }
    }
    /// O sol anda da esquerda para a direita durante o dia; à noite, a lua faz o mesmo caminho.
    fn ceu(&self, p: &Painter, c: Rect, minuto: u32, sol: (u32, u32), sobre: bool) {
        use nucleo::ceu;
        let (topo, base) = ceu::cores(minuto, sol);
        p.fill_gradient(c, 14.0, &[(0.0, topo), (1.0, base)], false);
        let (dia, parte) = ceu::astro(minuto, sol);
        if !dia {
            // Sempre as mesmas estrelas, longe do relógio
            for (x, y, r) in [
                (0.47, 0.16, 1.0),
                (0.55, 0.40, 0.8),
                (0.63, 0.12, 1.2),
                (0.70, 0.52, 0.8),
                (0.78, 0.22, 0.9),
                (0.86, 0.44, 1.1),
                (0.94, 0.14, 0.9),
            ] {
                p.circle(c.x + c.w * x, c.y + c.h * y, r, Color::WHITE.alpha(0.7));
            }
        }
        let (x0, x1) = (c.x + c.w * 0.50, c.right() - 26.0);
        let (chao, alto) = (c.bottom() - 48.0, 46.0);
        let em = |t: f32| (x0 + (x1 - x0) * t, chao - alto * 4.0 * t * (1.0 - t));
        for i in 0..=22 {
            let t = i as f32 / 22.0;
            let (x, y) = em(t);
            p.circle(x, y, 1.1, Color::WHITE.alpha(if t <= parte { 0.75 } else { 0.28 }));
        }
        p.fill(rect(x0 - 10.0, chao + 7.0, x1 - x0 + 20.0, 1.0), 0.0, Color::WHITE.alpha(0.3));
        let (x, y) = em(parte);
        if dia {
            for (r, a) in [(19.0, 0.10), (14.0, 0.18)] {
                p.circle(x, y, r, rgb(0xFFE08A).alpha(a));
            }
            p.circle(x, y, 9.0, rgb(0xFFD15C));
        } else {
            p.circle(x, y, 13.0, Color::WHITE.alpha(0.10));
            p.circle(x, y, 8.0, rgb(0xE9ECF5));
            p.circle(x - 2.5, y - 1.5, 1.6, rgb(0xC6CCDD));
            p.circle(x + 2.5, y + 2.0, 1.2, rgb(0xC6CCDD));
        }
        let estilo = |align| TextStyle {
            size: 10.0,
            weight: 400,
            align,
            color: Color::WHITE.alpha(0.75),
            wrap: false,
        };
        let (de, ate) = if dia { (sol.0, sol.1) } else { (sol.1, sol.0) };
        p.text(&ceu::hora(de), rect(x0 - 10.0, chao + 8.0, 50.0, 14.0), estilo(Align::Left));
        p.text(&ceu::hora(ate), rect(x1 - 40.0, chao + 8.0, 50.0, 14.0), estilo(Align::Right));
        if sobre {
            p.fill(c, 14.0, Color::WHITE.alpha(0.06));
        }
    }
    fn fundo_de(&self, id: u32, parado: Color) -> Color {
        match (self.apertado == Some(id), self.sobre == Some(id)) {
            (true, _) => self.tinta.trilho,
            (_, true) => self.tinta.texto.alpha(0.13),
            _ => parado,
        }
    }
    fn linha(&self, p: &Painter, l: &Linha, r: Rect, icones: &HashMap<String, Option<Rc<Bitmap>>>) {
        let t = self.tinta;
        let estilo = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        let nada = Color::BLACK.alpha(0.0);
        match l {
            Linha::Titulo(s, botao) => {
                p.text(s, rect(r.x + 2.0, r.y, r.w - 34.0, 24.0), estilo(15.0, 600, Align::Left, t.texto));
                if let Some((id, glifo)) = botao {
                    let b = botao_do_titulo(r);
                    p.fill(b, 8.0, self.fundo_de(*id, nada));
                    p.icon(*glifo, b, 14.0, t.sutil);
                }
            }
            Linha::Nota(s, _) => p.text(
                s,
                rect(r.x + 2.0, r.y, r.w - 4.0, r.h - 4.0),
                TextStyle {
                    wrap: true,
                    ..estilo(12.0, 400, Align::Left, t.sutil)
                },
            ),
            Linha::Chave { id, titulo, detalhe, ligada } => {
                let c = rect(r.x, r.y, r.w, r.h - 6.0);
                p.fill(c, 10.0, self.fundo_de(*id, t.cartao));
                let largura = c.w - 24.0 - 48.0;
                p.text(titulo, rect(c.x + 12.0, c.y + 5.0, largura, 19.0), estilo(13.0, 400, Align::Left, t.texto));
                p.text(detalhe, rect(c.x + 12.0, c.y + 23.0, largura, 16.0), estilo(11.0, 400, Align::Left, t.sutil));
                let b = rect(c.right() - 52.0, c.cy() - 11.0, 40.0, 22.0);
                let em = self.agora(*id, *ligada as u8 as f32);
                p.fill(b, 11.0, t.trilho.mix(t.destaque, em));
                p.circle(b.x + 11.0 + (b.w - 22.0) * em, b.cy(), 8.0, Color::WHITE);
            }
            Linha::Escolha { id, opcoes, marcada } => {
                let c = colunas(r, opcoes.len());
                for (i, c) in c.iter().enumerate() {
                    p.fill(*c, 8.0, self.fundo_de(id + i as u32, t.cartao));
                }
                // A marca desliza de uma opção para a outra
                let em = self.agora(*id, *marcada as f32);
                if let (Some(a), Some(b)) = (c.get(em.floor() as usize), c.get(em.ceil() as usize)) {
                    let f = em.fract();
                    p.fill(rect(a.x + (b.x - a.x) * f, a.y, a.w + (b.w - a.w) * f, a.h), 8.0, t.destaque);
                }
                for (i, (o, c)) in opcoes.iter().zip(&c).enumerate() {
                    let perto = (1.0 - (em - i as f32).abs()).clamp(0.0, 1.0);
                    p.text(o, *c, estilo(12.0, 400, Align::Center, t.texto.mix(Color::WHITE, perto)));
                }
            }
            Linha::Graus { id, graus, detalhe, aceso } => {
                let c = rect(r.x, r.y, r.w, r.h - 8.0);
                p.fill(c, 14.0, t.cartao);
                for (i, (b, glifo)) in menos_e_mais(r).into_iter().zip(['\u{E738}', '\u{E710}']).enumerate() {
                    p.fill(b, 22.0, self.fundo_de(id + i as u32, t.cartao));
                    p.icon(glifo, b, 16.0, t.texto);
                }
                let cor = if *aceso { t.texto } else { t.sutil };
                p.text(graus, rect(c.x + 70.0, c.y + 12.0, c.w - 140.0, 42.0), estilo(34.0, 600, Align::Center, cor));
                p.text(detalhe, rect(c.x + 70.0, c.y + 58.0, c.w - 140.0, 16.0), estilo(11.0, 400, Align::Center, t.sutil));
            }
            Linha::Botoes(botoes) => {
                for ((id, glifo, s), c) in botoes.iter().zip(colunas(r, botoes.len())) {
                    p.fill(c, 8.0, self.fundo_de(*id, t.cartao));
                    let w = p.measure(s, 12.0, 400).min(c.w - 34.0);
                    let x = c.cx() - (w + 20.0) / 2.0;
                    p.icon(*glifo, rect(x, c.y, 14.0, c.h), 13.0, t.texto);
                    p.text(s, rect(x + 20.0, c.y, w + 1.0, c.h), estilo(12.0, 400, Align::Left, t.texto));
                }
            }
            Linha::Volume {
                id,
                caminho,
                glifo,
                nome,
                nivel,
                mudo,
                seta,
            } => {
                let b = partes(l, r)[0].1;
                p.fill(b, 9.0, self.fundo_de(id + 1, nada));
                let forca = if *mudo { 0.35 } else { 1.0 };
                match icones.get(caminho).and_then(|i| i.as_ref()) {
                    Some(i) => p.image_fit(i, b.inset(5.0, 5.0), forca),
                    None => p.icon(if *mudo { '\u{E74F}' } else { *glifo }, b, 17.0, t.texto.alpha(forca)),
                }
                let livre = r.w - 44.0 - if seta.is_some() { 66.0 } else { 0.0 };
                let na_seta = seta.is_some_and(|s| self.sobre == Some(s.0));
                p.text(
                    nome,
                    rect(r.x + 44.0, r.y + 2.0, livre, 18.0),
                    estilo(12.0, 400, Align::Left, if na_seta { t.texto } else { t.sutil }),
                );
                if let Some((_, aberta)) = seta {
                    let glifo = if *aberta { '\u{E70E}' } else { '\u{E70D}' };
                    let cor = if na_seta { t.texto } else { t.sutil };
                    if nome.is_empty() {
                        p.icon(glifo, partes(l, r)[2].1, 10.0, cor);
                    } else {
                        let x = r.x + 44.0 + p.measure(nome, 12.0, 400).min(livre) + 5.0;
                        p.icon(glifo, rect(x, r.y + 4.0, 12.0, 14.0), 9.0, cor);
                    }
                }
                let q = trilha(r);
                p.fill(q, 2.5, t.trilho);
                let cheio = q.w * nivel;
                p.fill(rect(q.x, q.y, cheio.max(q.h), q.h), 2.5, if *mudo { t.sutil } else { t.destaque });
                let grande = self.sobre == Some(*id) || self.apertado == Some(*id);
                p.circle(q.x + cheio, q.cy(), if grande { 8.0 } else { 6.5 }, Color::WHITE);
                p.circle(q.x + cheio, q.cy(), if grande { 4.0 } else { 3.0 }, t.destaque);
                let porcento = format!("{:.0}%", nivel * 100.0);
                p.text(&porcento, rect(q.right() + 6.0, q.cy() - 10.0, 44.0, 20.0), estilo(12.0, 400, Align::Right, t.texto));
            }
            Linha::Item { id, texto, direita, destaque } => {
                let c = rect(r.x, r.y, r.w, r.h - 2.0);
                p.fill(c, 8.0, self.fundo_de(*id, nada));
                let lado = if direita.is_empty() { 0.0 } else { p.measure(direita, 11.0, 400).ceil() + 8.0 };
                let (peso, cor) = if *destaque { (600, t.destaque) } else { (400, t.texto) };
                p.text(texto, rect(c.x + 10.0, c.y, c.w - 20.0 - lado, c.h), estilo(13.0, peso, Align::Left, cor));
                p.text(direita, rect(c.right() - 10.0 - lado, c.y, lado, c.h), estilo(11.0, 400, Align::Right, t.sutil));
            }
            Linha::Programa {
                caminho,
                nome,
                detalhe,
                alerta,
                botao,
                ..
            } => {
                match icones.get(caminho).and_then(|i| i.as_ref()) {
                    Some(i) => p.image_fit(i, rect(r.x + 4.0, r.y + 8.0, 30.0, 30.0), 1.0),
                    None => p.icon('\u{E737}', rect(r.x + 4.0, r.y + 8.0, 30.0, 30.0), 18.0, t.sutil),
                }
                let largura = r.w - 46.0 - if botao.is_empty() { 4.0 } else { 88.0 };
                p.text(nome, rect(r.x + 46.0, r.y + 4.0, largura, 20.0), estilo(13.0, 600, Align::Left, t.texto));
                let cor = if *alerta { rgb(0xFF9F0A) } else { t.sutil };
                p.text(detalhe, rect(r.x + 46.0, r.y + 23.0, largura, 18.0), estilo(11.5, 400, Align::Left, cor));
                if let Some((id, b)) = partes(l, r).first() {
                    p.fill(*b, 10.0, self.fundo_de(*id, t.cartao));
                    p.text(botao, *b, estilo(12.5, 600, Align::Center, t.texto));
                }
            }
            Linha::Tarefa { id, texto, feita } => {
                let c = rect(r.x, r.y, r.w, r.h - 2.0);
                p.fill(c, 8.0, self.fundo_de(*id, nada));
                let q = rect(c.x + 8.0, c.cy() - 9.0, 18.0, 18.0);
                if *feita {
                    p.fill(q, 5.0, t.destaque);
                    p.icon('\u{E73E}', q, 11.0, Color::WHITE);
                } else {
                    p.stroke(q, 5.0, 1.5, t.sutil);
                }
                p.text(
                    texto,
                    rect(c.x + 36.0, c.y, c.w - 44.0, c.h),
                    estilo(13.0, 400, Align::Left, if *feita { t.sutil } else { t.texto }),
                );
            }
            Linha::Uso { nome, tempo, parte } => {
                p.text(nome, rect(r.x + 2.0, r.y, r.w - 70.0, 20.0), estilo(13.0, 400, Align::Left, t.texto));
                p.text(tempo, rect(r.right() - 66.0, r.y, 64.0, 20.0), estilo(12.0, 400, Align::Right, t.sutil));
                p.fill(rect(r.x + 2.0, r.y + 22.0, ((r.w - 4.0) * parte).max(4.0), 4.0), 2.0, t.destaque);
            }
            Linha::Ceu { id, minuto, sol, data, clima } => {
                let c = rect(r.x, r.y, r.w, r.h - 8.0);
                self.ceu(p, c, *minuto, *sol, self.sobre == Some(*id));
                let claro = Color::WHITE.alpha(0.82);
                p.text(
                    &nucleo::ceu::hora(*minuto),
                    rect(c.x + 14.0, c.y + 8.0, 150.0, 44.0),
                    estilo(34.0, 600, Align::Left, Color::WHITE),
                );
                p.text(data, rect(c.x + 15.0, c.y + 50.0, c.w * 0.5, 18.0), estilo(12.0, 400, Align::Left, claro));
                let (desenho, graus, resto) = clima;
                let y = c.bottom() - 28.0;
                let mut x = c.x + 15.0;
                for (t, size, weight) in [(desenho, 15.0, 400), (graus, 14.0, 600), (resto, 12.0, 400)] {
                    if !t.is_empty() {
                        let w = (p.measure(t, size, weight) + 2.0).min(c.right() - 12.0 - x);
                        p.text(
                            t,
                            rect(x, y, w, 20.0),
                            estilo(size, weight, Align::Left, if weight == 600 { Color::WHITE } else { claro }),
                        );
                        x += w + 6.0;
                    }
                }
            }
            Linha::Ligas(botoes) => {
                for ((id, glifo, s, ligado), c) in botoes.iter().zip(colunas(r, botoes.len())) {
                    let em = self.agora(*id, *ligado as u8 as f32);
                    let cor = t.texto.mix(Color::WHITE, em);
                    p.fill(c, 12.0, self.fundo_de(*id, t.cartao).mix(t.destaque, em));
                    if *ligado && self.sobre == Some(*id) {
                        p.fill(c, 12.0, Color::WHITE.alpha(0.12));
                    }
                    p.icon(*glifo, rect(c.x, c.y + 9.0, c.w, 22.0), 17.0, cor);
                    p.text(s, rect(c.x + 4.0, c.y + 35.0, c.w - 8.0, 18.0), estilo(12.0, 400, Align::Center, cor));
                }
            }
            Linha::Musica {
                id,
                titulo,
                artista,
                tocando,
                tempo,
                letra,
            } => {
                let m = musica(r, tempo.is_some(), letra.is_some());
                let c = rect(r.x, r.y, r.w, r.h - 8.0);
                p.fill(c, 14.0, t.cartao);
                if let Some(a) = icones.get(AMBIENTE).and_then(|a| a.as_ref()) {
                    p.image(a, c, 14.0, if t.claro { 0.30 } else { 0.42 });
                }
                match icones.get(CAPA).and_then(|a| a.as_ref()) {
                    Some(_) if self.com_disco => {}
                    Some(b) => p.image(b, m.capa, 11.0, 1.0),
                    None => {
                        p.fill(m.capa, 11.0, t.trilho);
                        p.icon('\u{E8D6}', m.capa, 22.0, t.sutil);
                    }
                }
                p.text(titulo, m.titulo, estilo(15.0, 600, Align::Left, t.texto));
                p.text(artista, m.artista, estilo(13.0, 400, Align::Left, t.sutil));
                if let (Some((ms, total)), Some(a)) = (tempo, m.andamento) {
                    let grande = self.sobre == Some(id + 3) || self.apertado == Some(id + 3);
                    let h = if grande { 6.0 } else { 4.0 };
                    let cheio = a.w * *ms as f32 / (*total).max(1) as f32;
                    p.fill(rect(a.x, a.cy() - h / 2.0, a.w, h), h / 2.0, t.trilho);
                    p.fill(rect(a.x, a.cy() - h / 2.0, cheio.max(h), h), h / 2.0, t.destaque);
                    if grande {
                        p.circle(a.x + cheio, a.cy(), 6.0, Color::WHITE);
                    }
                    p.text(&texto::faixa(*ms), rect(a.x - 46.0, a.y, 40.0, a.h), estilo(11.0, 400, Align::Right, t.sutil));
                    p.text(&texto::faixa(*total), rect(a.right() + 6.0, a.y, 40.0, a.h), estilo(11.0, 400, Align::Left, t.sutil));
                }
                let glifos = [('\u{E892}', 16.0), (if *tocando { '\u{E769}' } else { '\u{E768}' }, 21.0), ('\u{E893}', 16.0)];
                for (i, (b, (g, tamanho))) in m.botoes.into_iter().zip(glifos).enumerate() {
                    p.fill(b, b.h / 2.0, self.fundo_de(id + i as u32, nada));
                    p.icon(g, b, tamanho, t.texto);
                }
            }
            Linha::Atalhos(itens) => {
                for ((id, glifo, s, aceso), (_, c)) in itens.iter().zip(partes(l, r)) {
                    let sobre = self.sobre == Some(*id) || self.apertado == Some(*id);
                    let bola = rect(c.cx() - 17.0, c.y, 34.0, 34.0);
                    p.fill(bola, 17.0, if *aceso { t.destaque } else { self.fundo_de(*id, t.cartao) });
                    p.icon(*glifo, bola, 15.0, if *aceso { Color::WHITE } else { t.texto });
                    let cor = if sobre { t.texto } else { t.sutil };
                    p.text(s, rect(c.x - 3.0, c.y + 36.0, c.w + 6.0, 16.0), estilo(10.5, 400, Align::Center, cor));
                }
            }
            Linha::Bloco { id, nome, ligado } => {
                let c = rect(r.x, r.y, r.w, r.h - 2.0);
                p.fill(c, 9.0, self.fundo_de(*id, t.cartao));
                let q = rect(c.x + 10.0, c.cy() - 9.0, 18.0, 18.0);
                if *ligado {
                    p.fill(q, 9.0, t.destaque);
                    p.icon('\u{E73E}', q, 10.0, Color::WHITE);
                } else {
                    p.stroke(q, 9.0, 1.5, t.sutil);
                }
                let cor = if *ligado { t.texto } else { t.sutil };
                p.text(nome, rect(c.x + 38.0, c.y, c.w - 106.0, c.h), estilo(13.0, 400, Align::Left, cor));
                for ((i, b), glifo) in partes(l, r).into_iter().zip(['\u{E70E}', '\u{E70D}']) {
                    p.fill(b, 8.0, self.fundo_de(i, nada));
                    p.icon(glifo, b, 11.0, if self.sobre == Some(i) { t.texto } else { t.sutil });
                }
            }
            Linha::Rodape(itens) => {
                for ((id, glifo), (_, c)) in itens.iter().zip(partes(l, r)) {
                    p.fill(c, 8.0, self.fundo_de(*id, nada));
                    p.icon(*glifo, c, 12.0, if self.sobre == Some(*id) { t.texto } else { t.sutil });
                }
            }
            Linha::Disco { id, nome, livre } => {
                let [(ejeta, b), (_, c)] = partes(l, r)[..] else { return };
                p.fill(c, 9.0, self.fundo_de(*id, nada));
                p.icon('\u{E88E}', rect(c.x + 8.0, c.y, 22.0, c.h), 15.0, t.texto);
                p.text(nome, rect(c.x + 44.0, c.y, c.w - 150.0, c.h), estilo(13.0, 400, Align::Left, t.texto));
                p.text(livre, rect(c.right() - 104.0, c.y, 62.0, c.h), estilo(12.0, 400, Align::Right, t.sutil));
                p.fill(b, 8.0, self.fundo_de(ejeta, nada));
                p.icon('\u{F847}', b, 13.0, if self.sobre == Some(ejeta) { t.texto } else { t.sutil });
            }
            Linha::Qr(q) => {
                // Sempre preto no branco: é como as câmeras leem melhor
                let fundo = rect(r.cx() - QR / 2.0, r.y, QR, QR);
                p.fill(fundo, 14.0, Color::WHITE);
                let modulo = QR / (q.lado + 8) as f32; // quatro de margem de cada lado
                let (x0, y0) = (fundo.x + modulo * 4.0, fundo.y + modulo * 4.0);
                for y in 0..q.lado {
                    let mut x = 0;
                    while x < q.lado {
                        let n = (x..q.lado).take_while(|x| q.escuro(*x, y)).count();
                        if n > 0 {
                            // Uma fileira de cada vez, e com uma sobra que cobre a emenda entre elas
                            p.fill(
                                rect(x0 + x as f32 * modulo, y0 + y as f32 * modulo, n as f32 * modulo, modulo + 0.3),
                                0.0,
                                Color::BLACK,
                            );
                        }
                        x += n.max(1);
                    }
                }
            }
            Linha::Campo(_) => {}
            Linha::Risco => p.fill(rect(r.x, r.y + 5.0, r.w, 1.0), 0.0, t.texto.alpha(0.12)),
            Linha::Mes { id, ano, mes, hoje } => {
                p.text(
                    &texto::mes_e_ano(*mes, *ano),
                    rect(r.x + 2.0, r.y, r.w - 66.0, 28.0),
                    estilo(15.0, 600, Align::Left, t.texto),
                );
                for ((i, s), glifo) in partes(l, r).into_iter().zip(['\u{E76B}', '\u{E76C}']) {
                    p.fill(s, 8.0, self.fundo_de(i, nada));
                    p.icon(glifo, s, 12.0, t.texto);
                }
                debug_assert!(*id > 0);
                let w = r.w / 7.0;
                for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() {
                    p.text(d, rect(r.x + i as f32 * w, r.y + 32.0, w, 18.0), estilo(11.0, 600, Align::Center, t.sutil));
                }
                let primeiro = dia_da_semana(*ano, *mes, 1);
                for dia in 1..=dias_do_mes(*ano, *mes) {
                    let i = primeiro + dia - 1;
                    let c = rect(r.x + (i % 7) as f32 * w, r.y + 52.0 + (i / 7) as f32 * DIA, w, DIA);
                    let e_hoje = *hoje == Some(dia);
                    if e_hoje {
                        p.circle(c.cx(), c.cy(), 13.0, t.destaque);
                    }
                    let cor = match (e_hoje, i % 7) {
                        (true, _) => Color::WHITE,
                        (_, 0) => t.sutil,
                        _ => t.texto,
                    };
                    p.text(&dia.to_string(), c, estilo(13.0, if e_hoje { 600 } else { 400 }, Align::Center, cor));
                }
            }
        }
    }
}
impl Drop for Painel {
    fn drop(&mut self) {
        self.campo = None;
        unsafe {
            let _ = DestroyWindow(self.janela);
        }
    }
}
