//! Os nossos menus do botão direito, com a cara do estilo, no lugar dos do Windows. Funcionam como os dele: quem
//! chama espera a escolha, as setas andam, e clicar fora fecha.
use crate::janelas::{tela_em, Item};
use crate::tarefas::relevo;
use nucleo::iniciar::Visual;
use nucleo::opcoes::*;
use smooth_compose::glass::{fade, go, put};
use smooth_compose::{Align, Backdrop, Gfx, Glass, GlassStyle, Layer, Painter, Shape, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// Quanto o mouse precisa parar num grupo para ele abrir.
const PARADA: Duration = Duration::from_millis(130);
/// Em volta do menu, para a sombra.
const SOMBRA: f32 = 30.0;
const LETRA: f32 = 13.0;

/// As cores de agora. Quem muda de estilo avisa.
#[derive(Clone)]
pub struct Roupa {
    pub gfx: Rc<Gfx>,
    pub v: Visual,
    pub retro: bool,
    pub destaque: Color,
    pub claro: bool,
    pub transparente: bool,
    /// Sem movimentos.
    pub parado: bool,
}
thread_local! {
    static ROUPA: RefCell<Option<Roupa>> = const { RefCell::new(None) };
    static FILA: RefCell<VecDeque<(isize, Toque)>> = const { RefCell::new(VecDeque::new()) };
    static ABERTO: Cell<bool> = const { Cell::new(false) };
}
pub fn vestir(r: Roupa) {
    ROUPA.with(|x| *x.borrow_mut() = Some(r));
}

#[derive(Clone, Copy)]
enum Toque {
    Mexeu(i32, i32),
    Soltou(i32, i32),
    Conferir,
}
unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |t| FILA.with(|f| f.borrow_mut().push_back((h.0 as isize, t)));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => avisar(Toque::Mexeu(x, y)),
        // O botão direito também escolhe, como nos menus do Windows
        WM_LBUTTONUP | WM_RBUTTONUP => avisar(Toque::Soltou(x, y)),
        WM_TIMER => avisar(Toque::Conferir),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

fn tipo(i: &Item) -> Tipo {
    match i {
        Item::Opcao(0, _, false) => Tipo::Titulo,
        Item::Opcao(_, _, false) => Tipo::Apagada,
        Item::Opcao(..) | Item::Texto(..) | Item::Chave(..) => Tipo::Opcao,
        Item::Grupo(..) => Tipo::Grupo,
        Item::Botao(..) => Tipo::Botao,
        Item::Linha => Tipo::Linha,
    }
}
fn nome(i: &Item) -> &str {
    match i {
        Item::Opcao(_, t, _) | Item::Chave(_, t, _) | Item::Grupo(t, _) | Item::Botao(_, t, ..) => t,
        Item::Texto(_, t, _) => t,
        Item::Linha => "",
    }
}

struct Nivel<'a> {
    janela: HWND,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    realce: Layer,
    camada: Layer,
    itens: Vec<&'a Item>,
    tipos: Vec<Tipo>,
    lugares: Vec<Rect>,
    com_desenho: bool,
    k: f32,
    tamanho: (f32, f32),
    /// O menu na tela, em pixels, sem a sombra.
    lugar: (i32, i32, i32, i32),
    sobre: Option<usize>,
    /// A opção do menu de antes que abriu este.
    pai: usize,
}
impl<'a> Nivel<'a> {
    /// `linha`: a linha do grupo, para abrir do lado dela.
    fn novo(g: &Roupa, itens: &'a [Item], ponto: (i32, i32), linha: Option<(i32, i32, i32, i32)>) -> Result<Nivel<'a>> {
        let todos: Vec<Tipo> = itens.iter().map(tipo).collect();
        let itens: Vec<&Item> = itens.iter().enumerate().filter(|(i, _)| !sobra(&todos, *i)).map(|i| i.1).collect();
        let tipos: Vec<Tipo> = itens.iter().map(|i| tipo(i)).collect();
        let com_desenho = itens.iter().any(|i| glifo(nome(i)).is_some());
        let mede = |t: &str, tam, peso| g.gfx.shared.measure(t, tam, peso, None).0;
        let largura = itens
            .iter()
            .filter(|i| tipo(i) != Tipo::Botao)
            .map(|i| {
                let (n, atalho) = separar(nome(i));
                let direita = match i {
                    Item::Chave(..) => 46.0,
                    Item::Texto(_, _, true) | Item::Grupo(..) => 26.0,
                    _ => atalho.map_or(0.0, |a| mede(a, 11.0, 400) + 22.0),
                };
                mede(n, LETRA, 400) + direita
            })
            .fold(0.0, f32::max);
        let largura = (largura + MARGEM * 2.0 + 24.0 + if com_desenho { 28.0 } else { 0.0 }).clamp(MENOR, MAIOR).ceil();
        let largura = if tipos.contains(&Tipo::Botao) { largura.max(COM_BOTOES) } else { largura };
        let (lugares, altura) = dispor(&tipos, largura);
        let (tela, area) = tela_em(ponto);
        // Mais opções do que cabem na tela: tudo encolhe um pouco
        let k = tela.escala * ((area.3 - area.1) as f32 / tela.escala / (altura + 8.0)).min(1.0);
        let (w, h) = ((largura * k).ceil() as i32, (altura * k).ceil() as i32);
        let (canto, sobe) = match linha {
            Some(l) => (ao_lado(l, (w, h), area, (3.0 * k) as i32), false),
            None => canto(ponto, (w, h), area),
        };
        let borda = if g.retro { 0 } else { (SOMBRA * k) as i32 };
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Menu");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let (jx, jy, jw, jh) = (canto.0 - borda, canto.1 - borda, w + borda * 2, h + borda * 2);
            let j = CreateWindowExW(ex, classe, w!("Menu"), WS_POPUP, jx, jy, jw, jh, None, None, Some(instancia.into()), None)?;
            let montar = || -> Result<_> {
                let sim = BOOL(1);
                for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK, DWMWA_TRANSITIONS_FORCEDISABLED] {
                    let _ = DwmSetWindowAttribute(j, atributo, &sim as *const _ as _, 4);
                }
                let alvo = g.gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(j, true)?;
                let vidro = Glass::new(&g.gfx, (jw as f32, jh as f32))?;
                let (realce, camada) = (g.gfx.layer()?, g.gfx.layer()?);
                for c in [&realce, &camada] {
                    vidro.content.Children()?.InsertAtTop(&c.visual)?;
                    c.visual.SetOffset(windows_numerics::Vector3 {
                        X: borda as f32,
                        Y: borda as f32,
                        Z: 0.0,
                    })?;
                }
                realce.visual.SetOpacity(0.0)?;
                alvo.SetRoot(&vidro.root)?;
                let ao_vivo = g.v.grade && g.transparente;
                let fundo = g.v.fundo.alpha(if ao_vivo { 0.78 } else { 1.0 });
                let mut p = Palette::new(!g.claro, g.destaque, 0.5);
                p.tint = (fundo, fundo);
                p.solid = fundo.alpha(1.0);
                p.rim = if g.retro { Color::BLACK.alpha(0.0) } else { g.v.borda };
                let tras = if ao_vivo { Backdrop::Live } else { Backdrop::Solid };
                vidro.style(&GlassStyle::new(&g.gfx, tras, k, if g.retro { 0.0 } else { 0.55 })?, &p)?;
                Ok((alvo, vidro, realce, camada))
            };
            let (alvo, vidro, realce, camada) = montar().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            let n = Nivel {
                janela: j,
                _alvo: alvo,
                vidro,
                realce,
                camada,
                itens,
                tipos,
                lugares,
                com_desenho,
                k,
                tamanho: (largura, altura),
                lugar: (canto.0, canto.1, canto.0 + w, canto.1 + h),
                sobre: None,
                pai: 0,
            };
            n.realce.paint(largura - MARGEM * 2.0, ALTURA, k, |p| {
                p.fill(rect(0.0, 0.0, largura - MARGEM * 2.0, ALTURA), n.raio(g) * 0.6, g.v.realce);
            })?;
            n.pintar(g)?;
            n.surgir(g, borda as f32, sobe)?;
            let _ = ShowWindow(j, SW_SHOWNOACTIVATE);
            Ok(n)
        }
    }
    fn raio(&self, g: &Roupa) -> f32 {
        if g.v.grade {
            14.0
        } else {
            g.v.raio.min(8.0)
        }
    }
    /// Desenrola a partir do lado em que foi chamado, e as opções chegam um instante depois.
    fn surgir(&self, g: &Roupa, borda: f32, sobe: bool) -> Result<()> {
        let (w, h) = ((self.lugar.2 - self.lugar.0) as f32, (self.lugar.3 - self.lugar.1) as f32);
        let raio = self.raio(g) * self.k;
        let cheio = Shape {
            rect: rect(borda, borda, w, h),
            radius: raio,
        };
        self.vidro.show()?;
        if g.retro || g.parado {
            return self.vidro.move_to(cheio, None);
        }
        let menor = h * 0.35;
        self.vidro.move_to(
            Shape {
                rect: rect(borda, if sobe { borda + h - menor } else { borda }, w, menor),
                radius: raio,
            },
            None,
        )?;
        self.vidro.move_to(cheio, Some(Spring::new(30.0, 1.0)))?;
        fade(&self.vidro.root, Some(0.0), 1.0, Duration::from_millis(100), Duration::ZERO)?;
        let de = if sobe { 14.0 } else { -14.0 } * self.k;
        fade(&self.camada.visual, Some(0.0), 1.0, Duration::from_millis(170), Duration::from_millis(25))?;
        go(
            &self.camada.visual,
            h!("Offset.Y"),
            Some(borda + de),
            borda,
            Some(Spring::new(26.0, 0.9)),
            Duration::ZERO,
        )
    }
    fn borda(&self) -> i32 {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.janela, &mut r) };
        self.lugar.0 - r.left
    }
    fn contem(&self, (x, y): (i32, i32)) -> bool {
        let l = self.lugar;
        x >= l.0 && x < l.2 && y >= l.1 && y < l.3
    }
    /// O ponto é da janela, em pixels.
    fn em(&self, x: i32, y: i32) -> Option<usize> {
        let b = self.borda();
        let (x, y) = ((x - b) as f32 / self.k, (y - b) as f32 / self.k);
        self.lugares.iter().position(|r| r.contains(x, y)).filter(|i| self.tipos[*i].escolhe())
    }
    fn linha_na_tela(&self, i: usize) -> (i32, i32, i32, i32) {
        let r = self.lugares[i].scale(self.k);
        (
            self.lugar.0,
            self.lugar.1 + r.y as i32 - (MARGEM * self.k) as i32,
            self.lugar.2,
            self.lugar.1 + r.bottom() as i32,
        )
    }
    /// O realce desliza de uma opção para a outra.
    fn passar(&mut self, para: Option<usize>, g: &Roupa) -> Result<()> {
        if self.sobre == para {
            return Ok(());
        }
        let antes = std::mem::replace(&mut self.sobre, para);
        let v = &self.realce.visual;
        let rapido = Duration::from_millis(if g.retro || g.parado { 0 } else { 90 });
        match para.filter(|i| self.tipos[*i] != Tipo::Botao) {
            Some(i) => {
                let b = self.borda() as f32;
                let r = self.lugares[i].scale(self.k);
                put(v, h!("Offset.X"), b + r.x)?;
                let mola = (antes.is_some_and(|a| self.tipos[a] != Tipo::Botao) && !rapido.is_zero()).then(|| Spring::new(42.0, 0.86));
                go(v, h!("Offset.Y"), None, b + r.y, mola, Duration::ZERO)?;
                fade(v, None, 1.0, rapido, Duration::ZERO)?;
            }
            None => fade(v, None, 0.0, rapido, Duration::ZERO)?,
        }
        self.pintar(g)
    }
    fn pintar(&self, g: &Roupa) -> Result<()> {
        let (w, h) = self.tamanho;
        self.camada.paint(w, h, self.k, |p| {
            if g.retro {
                relevo(p, rect(0.0, 0.0, w, h), false);
                // O relevo é opaco e cobre o realce de baixo: aqui ele vai junto
                if let Some(i) = self.sobre.filter(|i| self.tipos[*i] != Tipo::Botao) {
                    p.fill(self.lugares[i], 0.0, g.v.realce);
                }
            }
            for (n, (i, r)) in self.itens.iter().zip(&self.lugares).enumerate() {
                self.linha(p, g, n, i, *r);
            }
        })
    }
    fn linha(&self, p: &Painter, g: &Roupa, n: usize, item: &Item, r: Rect) {
        let (v, aqui) = (&g.v, self.sobre == Some(n));
        let cor = match self.tipos[n] {
            Tipo::Apagada => v.texto.alpha(0.38),
            _ if aqui => v.texto_realce,
            _ => v.texto,
        };
        let estilo = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        if let Item::Botao(_, texto, desenho, aceso) = item {
            let raio = if v.grade { 11.0 } else { v.raio.min(8.0) };
            let (fundo, tinta) = match (*aceso, aqui) {
                (true, _) => (g.destaque, Color::WHITE),
                (_, true) => (v.realce, v.texto_realce),
                _ => (v.texto.alpha(0.06), v.texto),
            };
            p.fill(r, raio, fundo);
            if *aceso && aqui {
                p.fill(r, raio, Color::WHITE.alpha(0.14));
            }
            p.icon(
                *desenho,
                rect(r.x, r.y + 10.0, r.w, 22.0),
                18.0,
                if aqui && v.grade && !*aceso { g.destaque } else { tinta },
            );
            let size = (11.0 * (r.w - 6.0) / p.measure(texto, 11.0, 400).max(1.0)).clamp(9.5, 11.0);
            return p.text(texto, rect(r.x + 2.0, r.y + 36.0, r.w - 4.0, 18.0), estilo(size, 400, Align::Center, tinta));
        }
        let recuo = if self.com_desenho { 38.0 } else { 12.0 };
        match self.tipos[n] {
            Tipo::Linha => return p.fill(rect(r.x + 8.0, r.cy(), r.w - 16.0, 1.0), 0.0, v.texto.alpha(0.13)),
            Tipo::Titulo => {
                return p.text(
                    nome(item),
                    rect(r.x + 12.0, r.y + 4.0, r.w - 24.0, 20.0),
                    estilo(11.0, 600, Align::Left, v.texto.alpha(0.55)),
                );
            }
            _ => {}
        }
        let (texto, atalho) = separar(nome(item));
        if let Some(gl) = glifo(texto) {
            // Nos estilos com a cor sólida atrás, o desenho acompanha a letra
            let tinta = if aqui && v.grade {
                g.destaque
            } else {
                cor.alpha(cor.a * if aqui { 1.0 } else { 0.8 })
            };
            p.icon(gl, rect(r.x + 11.0, r.y, 18.0, r.h), 15.0, tinta);
        }
        let mut fim = r.right() - 12.0;
        match item {
            Item::Chave(_, _, ligada) => {
                let t = rect(r.right() - 42.0, r.cy() - 9.0, 32.0, 18.0);
                p.fill(t, 9.0, if *ligada { g.destaque } else { v.texto.alpha(0.24) });
                p.circle(if *ligada { t.right() - 9.0 } else { t.x + 9.0 }, t.cy(), 6.5, Color::WHITE);
                fim = t.x - 8.0;
            }
            Item::Texto(_, _, true) => {
                let c = rect(r.right() - 27.0, r.cy() - 8.0, 16.0, 16.0);
                p.icon('\u{E73E}', c, 12.0, if aqui && !v.grade { cor } else { g.destaque });
                fim = c.x - 6.0;
            }
            Item::Grupo(..) => {
                p.icon('\u{E76C}', rect(r.right() - 24.0, r.y, 12.0, r.h), 9.0, cor.alpha(cor.a * 0.7));
                fim -= 18.0;
            }
            _ => {}
        }
        if let Some(a) = atalho {
            let w = p.measure(a, 11.0, 400).ceil() + 12.0;
            let c = rect(fim - w + 3.0, r.cy() - 9.0, w, 18.0);
            p.fill(c, 5.0, cor.alpha(cor.a * 0.10));
            p.text(a, c, estilo(11.0, 400, Align::Center, cor.alpha(cor.a * 0.7)));
            fim = c.x - 6.0;
        }
        p.text(texto, rect(r.x + recuo, r.y, fim - r.x - recuo, r.h), estilo(LETRA, 400, Align::Left, cor));
    }
}
impl Drop for Nivel<'_> {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.janela) };
    }
}

fn por_cima(j: HWND) {
    let _ = unsafe { SetWindowPos(j, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

/// O que fazer depois de uma tecla ou de um clique.
enum Passo {
    Nada,
    Abrir(usize, usize),
    Escolheu(usize),
    Fechar,
}

/// Mostra o menu e espera. 0 quando nada foi escolhido. `None` se não deu para abrir o nosso.
pub fn escolher(dona: HWND, ponto: (i32, i32), itens: &[Item]) -> Option<usize> {
    let g = ROUPA.with(|r| r.borrow().clone())?;
    if ABERTO.replace(true) {
        return Some(0);
    }
    let r = crate::quadro::com_letra(&g.gfx, g.v.fonte, || esperar(&g, dona, ponto, itens));
    ABERTO.set(false);
    FILA.with(|f| f.borrow_mut().clear());
    match r {
        Ok(n) => Some(n),
        Err(e) => {
            crate::util::anotar(&format!("menu: {e}"));
            None
        }
    }
}
fn esperar(g: &Roupa, dona: HWND, ponto: (i32, i32), itens: &[Item]) -> Result<usize> {
    // As teclas chegam à janela que está na frente; as do menu nunca ficam lá. Antes de o menu existir: vir para a frente
    // põe a dona por cima de tudo, e ela taparia o menu
    let _ = unsafe { SetForegroundWindow(dona) };
    let mut pilha = vec![Nivel::novo(g, itens, ponto, None)?];
    unsafe {
        SetTimer(Some(pilha[0].janela), 1, 25, None);
    }
    let mut soltou = false;
    // O mouse parou aqui: a opção, e desde quando
    let mut parado: Option<(usize, Option<usize>, Instant)> = None;
    let mut ultimo = crate::janelas::mouse();
    let mut m = MSG::default();
    loop {
        if unsafe { GetMessageW(&mut m, None, 0, 0) }.0 <= 0 {
            unsafe { PostQuitMessage(m.wParam.0 as i32) };
            return Ok(0);
        }
        let mut passo = Passo::Nada;
        match m.message {
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                passo = teclar(&mut pilha, VIRTUAL_KEY(m.wParam.0 as u16), g)?;
                parado = None;
            }
            WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR => {}
            _ => unsafe {
                DispatchMessageW(&m);
            },
        }
        while let Some((de, t)) = FILA.with(|f| f.borrow_mut().pop_front()) {
            let Some(n) = pilha.iter().position(|p| p.janela.0 as isize == de) else { continue };
            match t {
                Toque::Mexeu(x, y) => {
                    // O Windows avisa também quando é a janela que aparece embaixo do mouse
                    if std::mem::replace(&mut ultimo, crate::janelas::mouse()) == ultimo && pilha[n].sobre.is_none() && n > 0 {
                        continue;
                    }
                    let i = pilha[n].em(x, y);
                    if n > 0 {
                        // No caminho até aqui o mouse passou por outras opções do menu de antes
                        let pai = pilha[n].pai;
                        pilha[n - 1].passar(Some(pai), g)?;
                    }
                    if i.is_some() || n + 1 == pilha.len() {
                        pilha[n].passar(i, g)?;
                    }
                    if parado.is_none_or(|p| (p.0, p.1) != (n, i)) {
                        parado = Some((n, i, Instant::now()));
                    }
                }
                Toque::Soltou(x, y) => {
                    if let Some(i) = pilha[n].em(x, y).filter(|_| soltou) {
                        passo = usar(&pilha, n, i);
                    }
                }
                Toque::Conferir => {
                    let apertado = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|t| unsafe { GetAsyncKeyState(t.0 as i32) } < 0);
                    let dentro = pilha.iter().any(|p| p.contem(crate::janelas::mouse()));
                    if !apertado {
                        // O clique que abriu o menu também pode trazer a dona para a frente, um instante depois
                        if !std::mem::replace(&mut soltou, true) {
                            pilha.iter().for_each(|p| por_cima(p.janela));
                        }
                    } else if soltou && !dentro {
                        return Ok(0);
                    }
                    let Some((n, Some(i), _)) = parado.filter(|p| p.2.elapsed() >= PARADA && p.0 < pilha.len()) else {
                        continue;
                    };
                    parado = None;
                    if pilha[n].tipos[i] == Tipo::Grupo {
                        passo = Passo::Abrir(n, i);
                    } else {
                        pilha.truncate(n + 1); // saiu do grupo que estava aberto
                    }
                }
            }
        }
        match passo {
            Passo::Nada => {}
            Passo::Fechar => return Ok(0),
            Passo::Escolheu(id) => return Ok(id),
            Passo::Abrir(n, i) => abrir(&mut pilha, n, i, g)?,
        }
    }
}
fn abrir<'a>(pilha: &mut Vec<Nivel<'a>>, n: usize, i: usize, g: &Roupa) -> Result<()> {
    let Item::Grupo(_, dentro) = pilha[n].itens[i] else { return Ok(()) };
    let linha = pilha[n].linha_na_tela(i);
    // Já é este que está aberto?
    if pilha
        .get(n + 1)
        .is_some_and(|p| dentro.first().zip(p.itens.first()).is_some_and(|(a, b)| std::ptr::eq(a, *b)))
    {
        return Ok(());
    }
    pilha.truncate(n + 1);
    pilha[n].passar(Some(i), g)?;
    let mut novo = Nivel::novo(g, dentro, (linha.0 + 1, linha.1 + 1), Some(linha))?;
    novo.pai = i;
    pilha.push(novo);
    Ok(())
}
fn usar(pilha: &[Nivel], n: usize, i: usize) -> Passo {
    match pilha[n].itens[i] {
        Item::Grupo(..) => Passo::Abrir(n, i),
        Item::Opcao(id, ..) | Item::Texto(id, ..) | Item::Chave(id, ..) | Item::Botao(id, ..) => Passo::Escolheu(*id),
        Item::Linha => Passo::Nada,
    }
}
fn teclar(pilha: &mut Vec<Nivel>, t: VIRTUAL_KEY, g: &Roupa) -> Result<Passo> {
    let n = pilha.len() - 1;
    let sobre = pilha[n].sobre;
    match t {
        VK_DOWN | VK_UP => {
            let para = descer(&pilha[n].tipos, sobre, if t == VK_DOWN { 1 } else { -1 });
            pilha[n].passar(para, g)?;
        }
        VK_LEFT | VK_RIGHT if sobre.is_some_and(|i| pilha[n].tipos[i] == Tipo::Botao) => {
            let para = andar(&pilha[n].tipos, sobre, if t == VK_RIGHT { 1 } else { -1 });
            pilha[n].passar(para, g)?;
        }
        VK_RIGHT => {
            if let Some(i) = sobre.filter(|i| pilha[n].tipos[*i] == Tipo::Grupo) {
                abrir(pilha, n, i, g)?;
                let ultimo = pilha.len() - 1;
                let primeira = andar(&pilha[ultimo].tipos, None, 1);
                pilha[ultimo].passar(primeira, g)?;
            }
        }
        VK_RETURN | VK_SPACE => {
            if let Some(i) = sobre {
                return Ok(usar(pilha, n, i));
            }
        }
        VK_LEFT if n > 0 => drop(pilha.pop()),
        VK_ESCAPE if n > 0 => drop(pilha.pop()),
        VK_ESCAPE | VK_MENU | VK_F10 => return Ok(Passo::Fechar),
        _ => {}
    }
    Ok(Passo::Nada)
}
