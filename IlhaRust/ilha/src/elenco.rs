//! O Palco: a janela em uso grande no meio e as outras em miniatura, ao vivo, na lateral. Nenhuma janela é escondida nem
//! minimizada: uma cortina nossa, com o papel de parede, fica logo atrás da que está em uso e cobre as outras. Se o
//! programa fechar de repente, a cortina some e está tudo no lugar.
use crate::apps::Guardados;
use crate::evento::{enviar, Evento, NoQuadro};
use crate::janelas::{jogo_conhecido, tela_em, toma_a_tela, Tela};
use crate::midia::Capa;
use crate::mosaico::{posicionar, visivel};
use crate::quadro::{Quadro, Qual};
use crate::{abertas, espiar, util};
use nucleo::elenco::{caber, medidas, Medidas, Ordem, NOME};
use nucleo::estado::Area;
use smooth_compose::glass::fade;
use smooth_compose::{Align, Bitmap, Gfx, Layer, Pose, TextStyle, Thumbs};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetSysColor, COLOR_DESKTOP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector3;

const PARTIR: usize = 1;
const CHEGAR: usize = 2;
const POUSAR: usize = 3;
const DE_NOVO: usize = 4;
const PINTAR: usize = 5;
const VIAGEM: Duration = Duration::from_millis(270);
const TOQUE: Duration = Duration::from_millis(140);
const ENTRADA: Duration = Duration::from_millis(200);

pub enum Pediu {
    Nada,
    Sair,
    /// Botão direito, em cima desta miniatura.
    Menu(Option<isize>),
}
#[derive(Clone, Copy, PartialEq)]
enum Alvo {
    Janela(isize),
    Sair,
}
/// O nome embaixo de uma miniatura, e com o que foi pintado.
struct Nome {
    h: isize,
    camada: Layer,
    pintado: Option<(bool, String)>,
}
/// Uma janela indo para o palco e a outra tomando a vaga dela.
#[derive(Clone, Copy)]
struct Troca {
    entra: isize,
    sai: isize,
    vaga: Rect,
}
pub struct Elenco {
    q: Quadro,
    gfx: Rc<Gfx>,
    tela: Tela,
    livre: Area,
    k: f32,
    m: Medidas,
    fundo: Layer,
    sair: Layer,
    sair_pintado: Option<bool>,
    nomes: Vec<Nome>,
    imagens: Thumbs,
    ordem: Ordem,
    titulos: HashMap<isize, (String, String)>,
    /// Onde cada uma estava antes, para devolver.
    antes: HashMap<isize, WINDOWPLACEMENT>,
    /// Para pôr no lugar daqui a pouco, e se estava maximizada: o Windows leva um instante para encolhê-la.
    de_novo: Vec<(isize, bool)>,
    /// A altura de cada uma quando está no palco. Na lateral fica alguns pixels abaixo: o Chrome e os apps feitos com ele
    /// param de desenhar quando outra janela os cobre por inteiro, e a miniatura congelaria.
    alto: HashMap<isize, i32>,
    sobre: Option<Alvo>,
    apertou: Option<Alvo>,
    troca: Option<Troca>,
    papel: Option<SystemTime>,
    /// Só aparece com o papel de parede pintado.
    pronto: bool,
    visivel: bool,
    leve: bool,
    devolvidas: bool,
}
fn arquivo_do_papel() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
}
fn do_papel() -> Option<SystemTime> {
    std::fs::metadata(arquivo_do_papel()).and_then(|m| m.modified()).ok()
}
fn estica(h: isize) -> bool {
    unsafe { GetWindowLongPtrW(HWND(h as _), GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 }
}
fn tamanho(h: isize) -> (i32, i32) {
    let r = visivel(h);
    (r.right - r.left, r.bottom - r.top)
}
/// Entra no Palco? As que ficam sempre por cima já estão na frente da cortina.
fn entra(h: isize, area: Area) -> bool {
    if unsafe { IsIconic(HWND(h as _)) }.as_bool() || abertas::no_topo(h) || toma_a_tela(h, area) {
        return false;
    }
    let r = visivel(h);
    r.right > r.left && tela_em(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).0.area == area
}

impl Elenco {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, leve: bool) -> Result<Elenco> {
        let q = Quadro::novo(gfx, Qual::Elenco)?;
        let (l, t, r, b) = tela.area;
        q.colocar(l, t, r - l, b - t)?;
        unsafe {
            // Cobre o monitor, mas não é tela cheia: a barra de tarefas e os avisos continuam
            let _ = SetPropW(q.janela, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        }
        let (fundo, sair) = (gfx.layer()?, gfx.layer()?);
        q.raiz.Children()?.InsertAtTop(&fundo.visual)?;
        q.raiz.Children()?.InsertAtTop(&sair.visual)?;
        let livre = tela_em(((l + r) / 2, (t + b) / 2)).1;
        let mut e = Elenco {
            imagens: Thumbs::new(q.janela.0 as isize),
            q,
            gfx: gfx.clone(),
            tela,
            livre,
            k: tela.escala,
            m: medidas(livre, tela.escala),
            fundo,
            sair,
            sair_pintado: None,
            nomes: vec![],
            ordem: Ordem::default(),
            titulos: HashMap::new(),
            antes: HashMap::new(),
            de_novo: vec![],
            alto: HashMap::new(),
            sobre: None,
            apertou: None,
            troca: None,
            papel: None,
            pronto: false,
            visivel: false,
            leve,
            devolvidas: false,
        };
        e.ler_papel();
        Ok(e)
    }
    pub fn serve(&self, gfx: &Gfx, tela: Tela) -> bool {
        self.q.serve(gfx) && self.tela == tela
    }
    fn ler_papel(&mut self) {
        let agora = do_papel();
        if self.pronto && agora == self.papel {
            return;
        }
        self.papel = agora;
        let (l, t, r, b) = self.tela.area;
        let cabe = (((r - l) * 3 / 2) as u32, ((b - t) * 3 / 2) as u32);
        std::thread::spawn(move || {
            let imagem = || -> Option<Capa> {
                agora?;
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                    espiar::imagem(&HSTRING::from(arquivo_do_papel().as_path()), cabe).ok()
                }
            };
            enviar(Evento::FundoDoPalco(imagem()));
        });
    }
    /// A imagem do papel de parede chegou; sem ela, vale a cor da área de trabalho.
    pub fn chegou_papel(&mut self, c: Option<Capa>, g: &mut Guardados) -> Result<()> {
        let (l, t, r, b) = self.tela.area;
        let (w, h) = ((r - l) as f32, (b - t) as f32);
        let imagem = c.map(|c| Bitmap::new(c.w, c.h, c.pixels));
        self.fundo.paint(w, h, 1.0, |p| {
            let tudo = rect(0.0, 0.0, w, h);
            let cor = unsafe { GetSysColor(COLOR_DESKTOP) };
            p.fill(tudo, 0.0, rgb((cor & 0xFF) << 16 | cor & 0xFF00 | cor >> 16 & 0xFF));
            if let Some(i) = &imagem {
                p.image(i, tudo, 0.0, 1.0);
            }
        })?;
        self.pronto = true;
        self.conferir(true, g)
    }

    /// Alguma janela abriu, fechou ou veio para a frente. `pode`: falso com um jogo em tela cheia ou a tela apagada.
    pub fn conferir(&mut self, pode: bool, g: &mut Guardados) -> Result<()> {
        if self.troca.is_some() {
            return Ok(()); // no fim da troca, confere de novo
        }
        if !pode {
            return self.aparecer(false);
        }
        if toma_a_tela(abertas::da_frente(), self.tela.area) {
            return Ok(()); // um jogo ou vídeo em tela cheia: ele não é nosso, e já está na frente
        }
        let livre = tela_em(((self.tela.area.0 + self.tela.area.2) / 2, (self.tela.area.1 + self.tela.area.3) / 2)).1;
        if livre != self.livre {
            // O dock ou a barra tomou o lugar dela agora
            (self.livre, self.m) = (livre, medidas(livre, self.k));
            self.de_novo = self.antes.keys().map(|h| (*h, false)).collect();
        }
        let l: Vec<_> = abertas::listar().into_iter().filter(|j| entra(j.h, self.tela.area)).collect();
        let hs: Vec<isize> = l.iter().map(|j| j.h).collect();
        self.ordem.acertar(&hs);
        self.antes.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
        for h in &hs {
            if !self.antes.contains_key(h) {
                self.por_no_palco(*h);
            }
        }
        if !self.de_novo.is_empty() {
            self.q.alarme(DE_NOVO, 260);
        }
        self.titulos = l
            .into_iter()
            .map(|j| (j.h, (j.titulo, if j.icone.is_empty() { j.caminho } else { j.icone })))
            .collect();
        if hs.is_empty() || !self.pronto {
            return self.aparecer(false);
        }
        self.ler_papel();
        self.abrir_frestas();
        self.atras(self.ordem.cena);
        self.pintar(g)?;
        self.por_imagens(Duration::ZERO);
        self.aparecer(true)
    }
    /// Guarda onde a janela está e a leva para o lugar dela no palco, mesmo coberta: na troca, já está pronta.
    fn por_no_palco(&mut self, h: isize) {
        let j = HWND(h as _);
        let mut p = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        unsafe {
            if GetWindowPlacement(j, &mut p).is_err() {
                return;
            }
            self.antes.insert(h, p);
            if jogo_conhecido(&abertas::arquivo_de(h)) {
                return; // um jogo escolhe o próprio tamanho
            }
            if IsZoomed(j).as_bool() {
                let _ = ShowWindowAsync(j, SW_SHOWNOACTIVATE);
                self.de_novo.push((h, true));
                return;
            }
        }
        self.por(h, false);
    }
    fn por(&self, h: isize, era_cheia: bool) {
        let estica = estica(h);
        let t = if era_cheia && estica { (i32::MAX, i32::MAX) } else { tamanho(h) };
        posicionar(h, self.m.no_palco(t, estica));
    }
    /// Cada uma da lateral com uma fresta só dela, e a do palco no lugar exato.
    fn abrir_frestas(&mut self) {
        self.alto.retain(|h, _| self.antes.contains_key(h));
        let quantas = if self.leve { 0 } else { self.m.cabem() };
        let fila: Vec<_> = self.ordem.fila.iter().take(quantas).enumerate().map(|(i, h)| (*h, i as i32 + 1)).collect();
        for (h, i) in fila.into_iter().chain([(self.ordem.cena, 0)]) {
            self.descer(h, i);
        }
    }
    /// Confere onde a janela está de verdade: ao voltar de minimizada, o Windows pode ter desfeito a última mudança.
    fn descer(&mut self, h: isize, i: i32) {
        // A que ainda está encolhendo fica para a próxima vez
        if self.de_novo.iter().any(|d| d.0 == h) {
            return;
        }
        let (j, mut r) = (HWND(h as _), RECT::default());
        unsafe {
            if IsZoomed(j).as_bool() || IsIconic(j).as_bool() || GetWindowRect(j, &mut r).is_err() {
                return;
            }
            let passo = (4.0 * self.k).round() as i32;
            let numa_fresta = |alto: i32| (r.top - alto) % passo == 0 && (1..=12).contains(&((r.top - alto) / passo));
            // Fora das frestas, foi a pessoa que a arrastou: o lugar novo é que vale
            let alto = self.alto.get(&h).copied().filter(|a| numa_fresta(*a)).unwrap_or(r.top);
            self.alto.insert(h, alto);
            if r.top != alto + i * passo {
                let _ = SetWindowPos(
                    j,
                    None,
                    r.left,
                    alto + i * passo,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
    fn por_cima(&self) -> bool {
        abertas::no_topo(self.q.janela.0 as isize)
    }
    /// Na frente de todas as janelas, mas atrás do dock, da barra e da ilha.
    fn na_frente(&self) {
        const SO_ORDEM: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);
        unsafe {
            let por_cima = |h: HWND| GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            let (mut ultima, mut h) = (None, GetTopWindow(None).ok());
            for _ in 0..1000 {
                let Some(j) = h.filter(|j| por_cima(*j)) else { break };
                if j != self.q.janela {
                    ultima = Some(j);
                }
                h = GetWindow(j, GW_HWNDNEXT).ok();
            }
            let _ = SetWindowPos(self.q.janela, Some(ultima.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, SO_ORDEM);
            if !por_cima(self.q.janela) {
                let _ = SetWindowPos(self.q.janela, Some(HWND_TOPMOST), 0, 0, 0, 0, SO_ORDEM);
                if ultima.is_some() {
                    let _ = SetWindowPos(self.q.janela, ultima, 0, 0, 0, 0, SO_ORDEM);
                }
            }
        }
    }
    /// A cortina logo atrás da janela que está no palco: cobre as outras, e os avisos dela continuam na frente.
    fn atras(&self, h: isize) {
        let mais = if self.visivel { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW };
        let _ = unsafe { SetWindowPos(self.q.janela, Some(HWND(h as _)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | mais) };
    }
    fn aparecer(&mut self, sim: bool) -> Result<()> {
        if std::mem::replace(&mut self.visivel, sim) == sim {
            return Ok(());
        }
        self.q.mostrar(sim);
        if sim {
            self.atras(self.ordem.cena);
            fade(&self.q.raiz, Some(0.0), 1.0, ENTRADA, Duration::ZERO)?;
            self.imagens.fade(0.0, 1.0, ENTRADA);
        } else {
            self.imagens.clear(); // escondidas, ainda dariam trabalho ao Windows
        }
        Ok(())
    }
    /// As da lateral, com a vaga de cada uma; e o botão de sair.
    fn lateral(&self) -> (Vec<(isize, Rect)>, Rect) {
        let (vagas, sair) = self.m.vagas(self.ordem.fila.len());
        (self.ordem.fila.iter().copied().zip(vagas).collect(), sair)
    }
    /// Da tela para a cortina.
    fn aqui(&self, r: Rect) -> Rect {
        r.offset(-self.tela.area.0 as f32, -self.tela.area.1 as f32)
    }
    fn miniaturas(&self) -> Vec<(isize, Rect, Pose)> {
        let uma = |(h, vaga): (isize, Rect)| {
            let r = self.aqui(caber(vaga, tamanho(h)));
            let size = if self.sobre == Some(Alvo::Janela(h)) { 1.05 } else { 1.0 };
            let pose = Pose {
                x: r.cx(),
                y: r.cy(),
                size,
                opacity: 1.0,
            };
            (h, rect(0.0, 0.0, r.w, r.h), pose)
        };
        self.lateral().0.into_iter().map(uma).collect()
    }
    fn por_imagens(&mut self, tempo: Duration) {
        let l = self.miniaturas();
        self.imagens.stage(&l, 7.0 * self.k, tempo);
    }
    fn pintar(&mut self, g: &mut Guardados) -> Result<()> {
        let (fila, sair) = self.lateral();
        let filhos = self.q.raiz.Children()?;
        let mut velhos = std::mem::take(&mut self.nomes);
        for (h, vaga) in &fila {
            let mut n = match velhos.iter().position(|n| n.h == *h) {
                Some(i) => velhos.swap_remove(i),
                None => {
                    let camada = self.gfx.layer()?;
                    filhos.InsertAtTop(&camada.visual)?;
                    Nome { h: *h, camada, pintado: None }
                }
            };
            let (titulo, icone) = self.titulos.get(h).cloned().unwrap_or_default();
            let icone = g.icone(&icone, crate::icones::para(24.0, self.k));
            let agora = Some((icone.is_some(), titulo.clone()));
            let w = vaga.w / self.k;
            if n.pintado != agora {
                let largura = self.gfx.shared.measure(&titulo, 11.5, 500, None).0.ceil();
                let pilula = (largura + 34.0).min(w);
                n.camada.paint(w, NOME, self.k, |p| {
                    let r = rect(((w - pilula) / 2.0).round(), 4.0, pilula, NOME - 4.0);
                    p.fill(r, r.h / 2.0, Color::BLACK.alpha(0.5));
                    if let Some(b) = &icone {
                        p.image_fit(b, rect(r.x + 7.0, r.y + 4.0, 14.0, 14.0), 1.0);
                    }
                    p.text(&titulo, rect(r.x + 25.0, r.y, r.w - 32.0, r.h), texto(11.5));
                })?;
                n.pintado = agora;
            }
            let r = self.aqui(*vaga);
            n.camada.visual.SetOffset(Vector3 { X: r.x, Y: r.bottom(), Z: 0.0 })?;
            n.camada.visual.SetOpacity(1.0)?;
            self.nomes.push(n);
        }
        for n in velhos {
            filhos.Remove(&n.camada.visual)?;
        }
        let r = self.aqui(sair);
        self.sair.visual.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
        let aceso = self.sobre == Some(Alvo::Sair);
        if self.sair_pintado != Some(aceso) {
            let (w, h) = (r.w / self.k, r.h / self.k);
            self.sair.paint(w, h, self.k, |p| {
                p.fill(rect(0.0, 0.0, w, h), h / 2.0, Color::BLACK.alpha(if aceso { 0.72 } else { 0.42 }));
                p.icon('\u{E8BB}', rect(8.0, 0.0, 18.0, h), 9.0, Color::WHITE.alpha(0.9));
                p.text("Sair do Palco", rect(29.0, 0.0, w - 36.0, h), texto(12.0));
            })?;
            self.sair_pintado = Some(aceso);
        }
        Ok(())
    }

    // ---------------------------------------------------------------- a troca

    /// A janela da lateral vai para o palco. Enquanto as imagens viajam, a cortina fica na frente de tudo.
    fn trazer(&mut self, h: isize) -> Result<()> {
        let vaga = self.lateral().0.into_iter().find(|v| v.0 == h).map(|v| v.1);
        let Some(vaga) = vaga.filter(|_| !self.leve && self.troca.is_none()) else {
            abertas::ativar(h);
            return Ok(());
        };
        self.sobre = None;
        let t = Troca {
            entra: h,
            sai: self.ordem.cena,
            vaga,
        };
        self.troca = Some(t);
        self.descer(h, 0);
        // Primeiro as imagens grandes ficam prontas, ainda atrás da janela: sem isso, a troca piscaria
        let mut l = self.miniaturas();
        l.extend([self.inteira(t.sai, true, vaga), self.inteira(t.entra, false, vaga)]);
        self.estagio(l, Duration::ZERO);
        self.q.alarme(PARTIR, 45);
        Ok(())
    }
    /// A imagem do tamanho da janela, no lugar dela no palco ou encolhida na vaga.
    fn inteira(&self, h: isize, no_palco: bool, vaga: Rect) -> (isize, Rect, Pose) {
        let v = visivel(h);
        let r = self.aqui(rect(v.left as f32, v.top as f32, (v.right - v.left) as f32, (v.bottom - v.top) as f32));
        let onde = if no_palco { r } else { self.aqui(caber(vaga, tamanho(h))) };
        let pose = Pose {
            x: onde.cx(),
            y: onde.cy(),
            size: onde.w / r.w.max(1.0),
            opacity: 1.0,
        };
        (h, rect(0.0, 0.0, r.w, r.h), pose)
    }
    /// Uma janela pequena já tem na lateral o tamanho de verdade: uma imagem só basta.
    fn estagio(&mut self, mut l: Vec<(isize, Rect, Pose)>, tempo: Duration) {
        let mut i = 0;
        while i < l.len() {
            let a = l[i];
            let repetida = l[i + 1..].iter().any(|b| a.0 == b.0 && (a.1.w - b.1.w).abs() < 1.5 && (a.1.h - b.1.h).abs() < 1.5);
            if repetida {
                l.remove(i);
            } else {
                i += 1;
            }
        }
        self.imagens.stage(&l, 7.0 * self.k, tempo);
    }
    fn partir(&mut self) -> Result<()> {
        let Some(t) = self.troca else { return Ok(()) };
        self.na_frente();
        let mut l = self.miniaturas();
        l.retain(|m| m.0 != t.entra);
        l.extend([self.inteira(t.sai, false, t.vaga), self.inteira(t.entra, true, t.vaga)]);
        self.estagio(l, VIAGEM);
        if let Some(n) = self.nomes.iter().find(|n| n.h == t.entra) {
            fade(&n.camada.visual, None, 0.0, Duration::from_millis(90), Duration::ZERO)?;
        }
        self.q.alarme(CHEGAR, VIAGEM.as_millis() as u32 + 15);
        Ok(())
    }
    fn chegar(&mut self) {
        let Some(t) = self.troca else { return };
        abertas::ativar(t.entra);
        self.q.alarme(POUSAR, 60); // a cortina só desce com a janela já na frente das outras
    }

    pub fn tratar(&mut self, e: NoQuadro, g: &mut Guardados) -> Result<Pediu> {
        match e {
            NoQuadro::Alarme(PARTIR) => {
                self.q.desligar(PARTIR);
                self.partir()?;
            }
            NoQuadro::Alarme(CHEGAR) => {
                self.q.desligar(CHEGAR);
                self.chegar();
            }
            NoQuadro::Alarme(POUSAR) => {
                self.q.desligar(POUSAR);
                if let Some(t) = self.troca.take() {
                    self.atras(t.entra);
                    if self.por_cima() {
                        let _ = unsafe { SetWindowPos(self.q.janela, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                    }
                }
                self.conferir(true, g)?;
            }
            NoQuadro::Alarme(DE_NOVO) => {
                self.q.desligar(DE_NOVO);
                for (h, era_cheia) in std::mem::take(&mut self.de_novo) {
                    self.por(h, era_cheia);
                    self.alto.remove(&h);
                }
                self.abrir_frestas();
                if self.troca.is_none() {
                    self.por_imagens(Duration::ZERO);
                }
            }
            NoQuadro::Alarme(PINTAR) => {
                self.q.desligar(PINTAR);
                if self.troca.is_none() {
                    self.pintar(g)?;
                }
            }
            NoQuadro::MouseMexeu(x, y) => self.passar(self.em(x, y), g)?,
            NoQuadro::MouseSaiu => self.passar(None, g)?,
            NoQuadro::Apertou(x, y) => self.apertou = self.em(x, y),
            NoQuadro::Soltou(x, y) => {
                let alvo = self.em(x, y);
                if alvo.is_some() && alvo == self.apertou.take() {
                    match alvo {
                        Some(Alvo::Janela(h)) => self.trazer(h)?,
                        _ => return Ok(Pediu::Sair),
                    }
                }
            }
            NoQuadro::Meio(x, y) => {
                if let Some(Alvo::Janela(h)) = self.em(x, y) {
                    abertas::fechar(h);
                }
            }
            NoQuadro::Menu(x, y) => {
                let h = self.em(x, y).and_then(|a| if let Alvo::Janela(h) = a { Some(h) } else { None });
                return Ok(Pediu::Menu(h));
            }
            _ => {}
        }
        Ok(Pediu::Nada)
    }
    fn em(&self, x: i32, y: i32) -> Option<Alvo> {
        let (x, y) = ((x + self.tela.area.0) as f32, (y + self.tela.area.1) as f32);
        let (fila, sair) = self.lateral();
        let nome = NOME * self.k;
        let uma = fila.iter().find(|(_, v)| rect(v.x, v.y, v.w, v.h + nome).contains(x, y));
        uma.map(|u| Alvo::Janela(u.0)).or_else(|| sair.contains(x, y).then_some(Alvo::Sair))
    }
    fn passar(&mut self, a: Option<Alvo>, g: &mut Guardados) -> Result<()> {
        if self.troca.is_some() || std::mem::replace(&mut self.sobre, a) == a {
            return Ok(());
        }
        self.por_imagens(TOQUE);
        self.pintar(g)
    }
    /// Um ícone chegou.
    pub fn sujar(&self) {
        if self.visivel {
            self.q.alarme(PINTAR, 30);
        }
    }

    // ---------------------------------------------------------------- o fim

    /// Cada janela volta ao lugar e ao tamanho que tinha.
    pub fn devolver(&mut self) {
        if std::mem::replace(&mut self.devolvidas, true) {
            return;
        }
        let n = self.antes.len();
        for (h, mut p) in self.antes.drain() {
            let j = HWND(h as _);
            let maximizada = p.showCmd == SW_SHOWMAXIMIZED.0 as u32;
            unsafe {
                if IsIconic(j).as_bool() {
                    p.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
                    if maximizada {
                        p.flags |= WPF_RESTORETOMAXIMIZED;
                    }
                } else if !maximizada {
                    p.showCmd = SW_SHOWNOACTIVATE.0 as u32;
                }
                p.flags |= WPF_ASYNCWINDOWPLACEMENT;
                let _ = SetWindowPlacement(j, &p);
            }
        }
        util::anotar(&format!("palco: {n} janelas de volta ao lugar"));
    }
    /// Devolve as janelas e some aos poucos.
    pub fn despedir(&mut self) -> Result<()> {
        let cena = self.ordem.cena;
        self.devolver();
        if cena != 0 {
            abertas::ativar(cena); // maximizar as outras as traria para a frente
        }
        self.imagens.fade(1.0, 0.0, Duration::from_millis(110));
        self.q.despedir(0.0)
    }
}
impl Drop for Elenco {
    fn drop(&mut self) {
        self.devolver();
        unsafe {
            let _ = RemovePropW(self.q.janela, w!("NonRudeHWND"));
        }
    }
}
fn texto(size: f32) -> TextStyle {
    TextStyle {
        size,
        weight: 500,
        align: Align::Left,
        color: Color::WHITE.alpha(0.95),
        wrap: false,
    }
}
