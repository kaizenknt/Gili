//! Uma captura com setas, texto, números e borrão por cima. É outra cópia do programa (`--anotar`), que fecha no fim e
//! leva com ela a memória da imagem. Sem arquivo, fotografa a tela e a pessoa escolhe o pedaço.
use crate::folha::{self, Aviso, Folha};
use crate::midia::Capa;
use crate::{capturas, espiar, papel, recorte, util, vigia};
use nucleo::anotar::*;
use smooth_compose::{Align, Bitmap, Layer, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_DIB;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{IDC_ARROW, IDC_CROSS, IDC_IBEAM};
use windows_numerics::Vector3;

const PEDIDO: &str = "--anotar";
/// Abre com uma imagem, ou com a tela de agora.
pub fn abrir(arquivo: Option<&str>) {
    let qual = arquivo.map_or(String::new(), |a| format!(" \"{a}\""));
    vigia::outra_copia_com(format!("{PEDIDO}{qual}"), NORMAL_PRIORITY_CLASS);
}
pub fn ser(argumentos: &[String]) -> bool {
    let Some(i) = argumentos.iter().position(|a| a == PEDIDO) else { return false };
    folha::preparar();
    if let Err(e) = rodar(argumentos.get(i + 1)) {
        util::anotar(&format!("anotar captura: {e}"));
    }
    true
}

enum Nota {
    Seta(Ponto, Ponto),
    Caixa(Ponto, Ponto),
    Caneta(Vec<Ponto>),
    Marca(Vec<Ponto>),
    Texto(Ponto, String),
    Numero(Ponto, usize),
    Borrao(Ponto, Ponto),
}
const LETRA: f32 = 22.0;
const LADO: f32 = 12.0;
struct Anotar {
    f: Folha,
    tinta: Layer,
    barra: Layer,
    imagem: Rc<Bitmap>,
    pixels: Capa,
    /// Onde a imagem aparece na tela.
    na_tela: Rect,
    /// O pedaço escolhido, também na tela.
    area: Option<Rect>,
    notas: Vec<(Nota, Color)>,
    ferramenta: usize,
    cor: usize,
    /// Onde o botão do mouse desceu, escolhendo o pedaço ou riscando.
    de: Option<Ponto>,
    /// Ainda sem o pedaço escolhido.
    escolhendo: bool,
    /// Escrevendo no último texto.
    escrevendo: bool,
    sobre: Option<Botao>,
}
fn rodar(arquivo: Option<&String>) -> Result<()> {
    let f = Folha::nova(w!("Anotar captura"))?;
    let (w, h) = f.tamanho;
    let tudo = rect(0.0, 0.0, w, h);
    let pixels = match arquivo {
        Some(a) => unsafe { espiar::imagem(&HSTRING::from(a), (8192, 8192))? },
        None => {
            let (l, t, r, b) = f.tela.area;
            let px = (r - l, b - t);
            Capa {
                w: px.0 as u32,
                h: px.1 as u32,
                pixels: unsafe { recorte::fotografar((l, t, px.0, px.1), px)? },
            }
        }
    };
    let imagem = Bitmap::new(pixels.w, pixels.h, pixels.pixels.clone());
    let na_tela = match arquivo {
        Some(_) => {
            let k = (w * 0.84 / pixels.w as f32).min(h * 0.78 / pixels.h as f32).min(1.0 / f.k);
            tudo.center(pixels.w as f32 * k, pixels.h as f32 * k)
        }
        None => tudo,
    };
    let fundo = f.camada()?;
    fundo.paint(w, h, f.k, |p| {
        p.fill(tudo, 0.0, Color::BLACK);
        p.image_fit(&imagem, na_tela, 1.0);
    })?;
    let (tinta, barra) = (f.camada()?, f.camada()?);
    let mut a = Anotar {
        f,
        tinta,
        barra,
        imagem,
        pixels,
        na_tela,
        area: arquivo.map(|_| na_tela),
        notas: vec![],
        ferramenta: 0,
        cor: 0,
        de: None,
        escolhendo: arquivo.is_none(),
        escrevendo: false,
        sobre: None,
    };
    a.pintar()?;
    a.pintar_barra()?;
    a.f.mostrar(if arquivo.is_some() { 160 } else { 0 })?;
    a.f.cursor(IDC_CROSS);
    folha::rodar(|e| a.tratar(e))
}
fn texto(size: f32, weight: u16, align: Align, color: Color) -> TextStyle {
    TextStyle {
        size,
        weight,
        align,
        color,
        wrap: false,
    }
}
impl Anotar {
    /// A cor média da imagem num pedaço da tela.
    fn media(&self, r: Rect) -> Color {
        let k = self.pixels.w as f32 / self.na_tela.w;
        let em = |v: f32, d: f32, max: u32| (((v - d) * k).max(0.0) as u32).min(max - 1) as usize;
        let mut s = [0u32; 3];
        for i in 0..16 {
            let (x, y) = (r.x + r.w * ((i % 4) as f32 + 0.5) / 4.0, r.y + r.h * ((i / 4) as f32 + 0.5) / 4.0);
            let o = (em(y, self.na_tela.y, self.pixels.h) * self.pixels.w as usize + em(x, self.na_tela.x, self.pixels.w)) * 4;
            (0..3).for_each(|c| s[c] += self.pixels.pixels[o + c] as u32);
        }
        rgb(((s[2] / 16) << 16) | ((s[1] / 16) << 8) | (s[0] / 16))
    }
    fn desenhar(&self, p: &mut Painter) {
        for (i, (n, cor)) in self.notas.iter().enumerate() {
            match n {
                Nota::Borrao(a, b) => {
                    for q in quadradinhos(entre(*a, *b), LADO) {
                        p.fill(q, 0.0, self.media(q));
                    }
                }
                Nota::Marca(l) => p.line(l, 18.0, cor.alpha(0.38)),
                Nota::Caneta(l) => p.line(l, 4.0, *cor),
                Nota::Caixa(a, b) => p.stroke(entre(*a, *b), 5.0, 4.0, *cor),
                Nota::Seta(a, b) => {
                    let (haste, ponta) = seta(*a, *b, 5.0);
                    p.line(&haste, 5.0, *cor);
                    p.shape(&ponta, *cor);
                }
                Nota::Numero(c, n) => {
                    p.circle(c.0, c.1, 15.0, *cor);
                    let letra = if cor.contrast(Color::WHITE) < 2.0 { Color::BLACK } else { Color::WHITE };
                    p.text(&n.to_string(), rect(c.0 - 15.0, c.1 - 15.0, 30.0, 30.0), texto(16.0, 700, Align::Center, letra));
                }
                Nota::Texto(o, t) => {
                    let (largura, alta) = (p.measure(t, LETRA, 600), LETRA * 1.4);
                    // Um fundo discreto deixa ler em cima de qualquer coisa
                    p.fill(rect(o.0 - 7.0, o.1 - 2.0, largura + 14.0, alta + 4.0), 7.0, rgb(0x1C1C1E).alpha(0.86));
                    p.text(t, rect(o.0, o.1, largura + 40.0, alta), texto(LETRA, 600, Align::Left, *cor));
                    if self.escrevendo && i + 1 == self.notas.len() {
                        p.fill(rect(o.0 + largura + 1.0, o.1 + 4.0, 2.0, alta - 8.0), 1.0, *cor);
                    }
                }
            }
        }
    }
    fn pintar(&self) -> Result<()> {
        let (w, h) = self.f.tamanho;
        self.tinta.paint(w, h, self.f.k, |p| {
            let a = self.area.unwrap_or_default();
            if self.area.is_some() {
                p.clip(a);
                self.desenhar(p);
                p.unclip();
            }
            let escuro = Color::BLACK.alpha(if self.area.is_some() { 0.5 } else { 0.28 });
            for r in [
                rect(0.0, 0.0, w, a.y),
                rect(0.0, a.bottom(), w, h - a.bottom()),
                rect(0.0, a.y, a.x, a.h),
                rect(a.right(), a.y, w - a.right(), a.h),
            ] {
                p.fill(r, 0.0, escuro);
            }
            if self.area.is_some() {
                p.stroke(a.inset(-1.5, -1.5), 0.0, 1.5, Color::WHITE.alpha(0.9));
            } else {
                let r = rect(w / 2.0 - 190.0, 40.0, 380.0, 42.0);
                p.fill(r, 21.0, rgb(0x1C1C1E));
                p.stroke(r, 21.0, 1.0, Color::WHITE.alpha(0.2));
                p.text("Arraste para escolher, ou clique para a tela toda", r, texto(14.0, 400, Align::Center, Color::WHITE));
            }
        })
    }
    fn pintar_barra(&self) -> Result<()> {
        // Enquanto se escolhe o pedaço, ela não atrapalha
        let Some(a) = self.area.filter(|_| !self.escolhendo) else {
            return self.barra.visual.SetOpacity(0.0);
        };
        let (l, w) = barra();
        let (x, y) = lugar_da_barra(a, w, self.f.tamanho);
        self.barra.visual.SetOpacity(1.0)?;
        self.barra.visual.SetOffset(Vector3 {
            X: (x * self.f.k).round(),
            Y: (y * self.f.k).round(),
            Z: 0.0,
        })?;
        self.barra.paint(w, ALTURA, self.f.k, |p| {
            let tudo = rect(0.0, 0.0, w, ALTURA);
            p.fill(tudo, 16.0, rgb(0x1C1C1E).alpha(0.97));
            p.stroke(tudo, 16.0, 1.0, Color::WHITE.alpha(0.16));
            for (b, r) in &l {
                let aqui = self.sobre == Some(*b);
                let fundo = |cor: Color| p.fill(*r, 11.0, cor);
                let claro = Color::WHITE.alpha(if aqui { 0.14 } else { 0.0 });
                match b {
                    Botao::Ferramenta(i) => {
                        let sim = *i == self.ferramenta;
                        fundo(if sim { rgb(0x0A84FF) } else { claro });
                        p.icon(FERRAMENTAS[*i].1, *r, 16.0, Color::WHITE);
                    }
                    Botao::Cor(i) => {
                        if *i == self.cor {
                            p.circle(r.cx(), r.cy(), 11.0, Color::WHITE);
                            p.circle(r.cx(), r.cy(), 9.0, rgb(0x1C1C1E));
                        }
                        p.circle(r.cx(), r.cy(), if aqui { 8.0 } else { 7.0 }, rgb(CORES[*i]));
                    }
                    Botao::Desfazer | Botao::Fechar => {
                        fundo(claro);
                        let icone = if *b == Botao::Fechar { '\u{E8BB}' } else { '\u{E7A7}' };
                        let apagado = *b == Botao::Desfazer && self.notas.is_empty();
                        p.icon(
                            icone,
                            *r,
                            if *b == Botao::Fechar { 12.0 } else { 15.0 },
                            Color::WHITE.alpha(if apagado { 0.35 } else { 1.0 }),
                        );
                    }
                    Botao::Salvar => {
                        fundo(Color::WHITE.alpha(if aqui { 0.22 } else { 0.12 }));
                        p.text("Salvar", *r, texto(13.0, 600, Align::Center, Color::WHITE));
                    }
                    Botao::Copiar => {
                        fundo(rgb(if aqui { 0x3399FF } else { 0x0A84FF }));
                        p.text("Copiar", *r, texto(13.0, 600, Align::Center, Color::WHITE));
                    }
                }
            }
        })
    }
    fn botao_em(&self, x: f32, y: f32) -> Option<Botao> {
        let (l, w) = barra();
        let (bx, by) = lugar_da_barra(self.area?, w, self.f.tamanho);
        if !rect(bx, by, w, ALTURA).contains(x, y) {
            return None;
        }
        // Entre um botão e outro ainda é a barra: não se risca por baixo dela
        Some(l.iter().find(|b| b.1.contains(x - bx, y - by)).map_or(Botao::Cor(self.cor), |b| b.0))
    }
    /// O texto acabou; vazio, some.
    fn parar_de_escrever(&mut self) {
        if std::mem::take(&mut self.escrevendo) && matches!(self.notas.last(), Some((Nota::Texto(_, t), _)) if t.trim().is_empty()) {
            self.notas.pop();
        }
    }
    fn tratar(&mut self, e: Aviso) -> Result<bool> {
        let cor = rgb(CORES[self.cor]);
        match e {
            Aviso::Mexeu(x, y) => {
                match self.de {
                    Some(de) if self.escolhendo => self.area = Some(entre(de, (x, y))),
                    Some(_) => match self.notas.last_mut().map(|n| &mut n.0) {
                        Some(Nota::Seta(_, b) | Nota::Caixa(_, b) | Nota::Borrao(_, b)) => *b = (x, y),
                        Some(Nota::Caneta(l) | Nota::Marca(l)) => l.push((x, y)),
                        Some(Nota::Numero(o, _) | Nota::Texto(o, _)) => *o = (x, y),
                        None => {}
                    },
                    None => {
                        let s = self.botao_em(x, y);
                        if std::mem::replace(&mut self.sobre, s) != s {
                            self.f.cursor(match s {
                                Some(_) => IDC_ARROW,
                                None if FERRAMENTAS[self.ferramenta].0 == Ferramenta::Texto && !self.escolhendo => IDC_IBEAM,
                                None => IDC_CROSS,
                            });
                            self.pintar_barra()?;
                        }
                        return Ok(true);
                    }
                }
                self.pintar()?;
            }
            Aviso::Apertou(x, y) => {
                if self.escolhendo {
                    self.de = Some((x, y));
                    return Ok(true);
                }
                if let Some(b) = self.botao_em(x, y) {
                    return self.clicar(b);
                }
                self.parar_de_escrever();
                let o = (x, y);
                let n = match FERRAMENTAS[self.ferramenta].0 {
                    Ferramenta::Seta => Nota::Seta(o, o),
                    Ferramenta::Caixa => Nota::Caixa(o, o),
                    Ferramenta::Caneta => Nota::Caneta(vec![o]),
                    Ferramenta::Marca => Nota::Marca(vec![o]),
                    Ferramenta::Borrao => Nota::Borrao(o, o),
                    Ferramenta::Numero => {
                        let n = self.notas.iter().filter(|n| matches!(n.0, Nota::Numero(..))).count();
                        Nota::Numero(o, n + 1)
                    }
                    Ferramenta::Texto => {
                        self.escrevendo = true;
                        Nota::Texto((x, y - LETRA * 0.7), String::new())
                    }
                };
                self.notas.push((n, cor));
                self.de = Some(o);
                self.pintar()?;
                self.pintar_barra()?;
            }
            Aviso::Soltou(..) => {
                let Some(de) = self.de.take() else { return Ok(true) };
                if std::mem::take(&mut self.escolhendo) {
                    // Um clique sem arrastar é a tela toda
                    let a = self.area.filter(|a| a.w >= 8.0 && a.h >= 8.0).unwrap_or(self.na_tela);
                    self.area = Some(a);
                } else {
                    // Um clique sem arrastar não deixa nada
                    let perto = |b: &Ponto| (b.0 - de.0).abs().max((b.1 - de.1).abs()) < 3.0;
                    let nada = match self.notas.last().map(|n| &n.0) {
                        Some(Nota::Seta(_, b) | Nota::Caixa(_, b) | Nota::Borrao(_, b)) => perto(b),
                        _ => false,
                    };
                    if nada {
                        self.notas.pop();
                    }
                }
                self.pintar()?;
                self.pintar_barra()?;
            }
            Aviso::Letra(c) if self.escrevendo => {
                if let Some((Nota::Texto(_, t), _)) = self.notas.last_mut() {
                    match c {
                        '\u{8}' => drop(t.pop()),
                        c if !c.is_control() && t.chars().count() < 120 => t.push(c),
                        _ => {}
                    }
                }
                self.pintar()?;
            }
            Aviso::Tecla(t) => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                match VIRTUAL_KEY(t) {
                    VK_ESCAPE | VK_RETURN if self.escrevendo => {
                        self.parar_de_escrever();
                        self.pintar()?;
                    }
                    VK_ESCAPE => return Ok(false),
                    _ if self.escolhendo => {}
                    VK_RETURN => return self.clicar(Botao::Copiar),
                    VK_C if ctrl => return self.clicar(Botao::Copiar),
                    VK_S if ctrl => return self.clicar(Botao::Salvar),
                    VK_Z if ctrl => return self.clicar(Botao::Desfazer),
                    _ => {}
                }
            }
            Aviso::Direito => return self.clicar(if self.notas.is_empty() { Botao::Fechar } else { Botao::Desfazer }),
            Aviso::Fechar => return Ok(false),
            _ => {}
        }
        Ok(true)
    }
    fn clicar(&mut self, b: Botao) -> Result<bool> {
        match b {
            Botao::Ferramenta(i) => {
                self.parar_de_escrever();
                self.ferramenta = i;
            }
            Botao::Cor(i) => {
                self.cor = i;
                if let Some(n) = self.notas.last_mut().filter(|_| self.escrevendo) {
                    n.1 = rgb(CORES[i]);
                }
            }
            Botao::Desfazer => {
                self.escrevendo = false;
                self.notas.pop();
            }
            Botao::Fechar => return Ok(false),
            Botao::Copiar | Botao::Salvar => {
                self.parar_de_escrever();
                let c = self.pronta()?;
                self.f.esconder(); // o resto pode levar um instante
                let r = if b == Botao::Salvar { salvar(&c) } else { unsafe { copiar(self.f.h, &c) } };
                if let Err(e) = r {
                    util::anotar(&format!("captura anotada: {e}"));
                }
                return Ok(false);
            }
        }
        self.pintar()?;
        self.pintar_barra()?;
        Ok(true)
    }
    /// O pedaço escolhido com as notas, no tamanho de verdade da imagem.
    fn pronta(&self) -> Result<Capa> {
        let a = self.area.unwrap_or(self.na_tela);
        let k = self.pixels.w as f32 / self.na_tela.w;
        let (w, h) = (((a.w * k).round() as u32).max(1), ((a.h * k).round() as u32).max(1));
        let (tw, th) = self.f.tamanho;
        let pixels = self.f.gfx.offscreen(w, h, k, |p| {
            p.inner(rect(-a.x, -a.y, tw, th), |p| {
                p.image_fit(&self.imagem, self.na_tela, 1.0);
                self.desenhar(p);
            });
        })?;
        Ok(Capa { w, h, pixels })
    }
}
/// Na pasta de capturas do Windows: a ilha percebe a imagem nova e a mostra, pronta para arrastar.
fn salvar(c: &Capa) -> Result<()> {
    let t = unsafe { GetLocalTime() };
    let nome = format!(
        "Captura anotada {:04}-{:02}-{:02} {:02}{:02}{:02}.png",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let pasta = capturas::pasta().ok_or(Error::from(E_FAIL))?;
    unsafe { papel::em_png(&pasta.join(nome), c) }
}
/// Nos dois formatos que os programas pedem: PNG e a imagem simples do Windows.
unsafe fn copiar(dona: HWND, c: &Capa) -> Result<()> {
    let arquivo = util::pasta().join("captura-anotada.png");
    papel::em_png(&arquivo, c)?;
    let png = std::fs::read(&arquivo).map_err(|e| Error::new(E_FAIL, e.to_string()));
    let _ = std::fs::remove_file(&arquivo);
    let png = png?;
    let cabeca = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: c.w as i32,
        biHeight: c.h as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: c.w * c.h * 4,
        ..Default::default()
    };
    let mut dib = std::slice::from_raw_parts(&cabeca as *const _ as *const u8, size_of::<BITMAPINFOHEADER>()).to_vec();
    // De baixo para cima, como todo programa entende
    c.pixels.chunks_exact(c.w as usize * 4).rev().for_each(|l| dib.extend_from_slice(l));
    let abriu = (0..8).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        OpenClipboard(Some(dona)).is_ok()
    });
    if !abriu {
        return Err(Error::from_thread());
    }
    let r = EmptyClipboard().and_then(|_| {
        por(RegisterClipboardFormatW(w!("PNG")), &png)?;
        por(CF_DIB.0 as u32, &dib)
    });
    let _ = CloseClipboard();
    r
}
unsafe fn por(formato: u32, b: &[u8]) -> Result<()> {
    let g = GlobalAlloc(GMEM_MOVEABLE, b.len())?;
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        return Err(Error::from_thread());
    }
    std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
    let _ = GlobalUnlock(g);
    // Se deu certo a memória passa a ser do Windows
    SetClipboardData(formato, Some(HANDLE(g.0))).map(drop)
}
