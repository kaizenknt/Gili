//! Os programas em tela cheia: a grade do ChromeOS, os cartões do Console e os blocos do Windows 8.
//! Anda com o mouse, as setas ou um controle de videogame. A janela só existe enquanto ele está aberto.
use crate::apps::Guardados;
use crate::evento::NoQuadro;
use crate::iniciar::{campo_de_busca, digitar, sem_icone, Fora};
use crate::janelas::Tela;
use crate::quadro::{Quadro, Qual};
use nucleo::estilo::Iniciar;
use nucleo::iniciar::*;
use smooth_compose::glass::fade;
use smooth_compose::{Align, Gfx, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const FORA: usize = 1;
const PINTAR: usize = 2;
const CONTROLE: usize = 3;
const BLOCOS: [u32; 8] = [0x2D89EF, 0x00A300, 0xDA532C, 0x7E3878, 0x00ABA9, 0xB91D47, 0xE3A21A, 0x603CBA];
/// Mais que isto ninguém procura rolando.
const MAIS: usize = 400;

pub struct Lancador {
    q: Quadro,
    gfx: Rc<Gfx>,
    qual: Iniciar,
    k: f32,
    tamanho: (f32, f32),
    destaque: Color,
    busca: String,
    lista: Vec<App>,
    /// O lugar de cada um, contando do começo da grade, e a altura dela inteira.
    lugares: Vec<Rect>,
    altura: f32,
    rolagem: f32,
    marcado: Option<usize>,
    apertado: Option<usize>,
    fora: Fora,
    controle: Option<Controle>,
}
impl Lancador {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, qual: Iniciar, destaque: Color, g: &mut Guardados) -> Result<Lancador> {
        let (l, t, r, b) = tela.area;
        let k = tela.escala;
        let q = Quadro::novo(gfx, Qual::Iniciar)?;
        q.colocar(l, t, r - l, b - t)?;
        let mut m = Lancador {
            q,
            gfx: gfx.clone(),
            qual,
            k,
            tamanho: ((r - l) as f32 / k, (b - t) as f32 / k),
            destaque,
            busca: String::new(),
            lista: vec![],
            lugares: vec![],
            altura: 0.0,
            rolagem: 0.0,
            marcado: None,
            apertado: None,
            fora: Fora::default(),
            controle: if qual == Iniciar::Cartoes { Controle::novo() } else { None },
        };
        m.preencher(g);
        m.pintar(g)?;
        fade(&m.q.raiz, Some(0.0), 1.0, Duration::from_millis(140), Duration::ZERO)?;
        m.q.mostrar(true);
        m.q.focar();
        m.q.alarme(FORA, 50);
        if m.controle.is_some() {
            m.q.alarme(CONTROLE, 110);
        }
        Ok(m)
    }
    pub fn despedir(&self) -> Result<()> {
        self.q.despedir(0.0)
    }
    /// Os ícones que valem a pena guardar com a tela fechada: os que aparecem sem rolar.
    pub fn ficam(&self) -> Vec<String> {
        self.lista.iter().take(48).filter(|a| a.capa.is_none()).map(|a| a.imagem().to_string()).collect()
    }
    fn preencher(&mut self, g: &Guardados) {
        let mut todos: Vec<App> = vec![];
        if self.qual == Iniciar::Cartoes {
            todos.extend(g.jogos.iter().cloned());
        }
        todos.extend(g.apps.iter().cloned());
        self.lista = if self.busca.trim().is_empty() { todos } else { g.achar(&todos, &self.busca) };
        self.lista.truncate(MAIS);
        (self.lugares, self.altura) = grade(self.qual, &self.lista, self.tamanho.0);
        self.rolagem = 0.0;
        self.marcado = (self.qual == Iniciar::Cartoes && !self.lista.is_empty()).then_some(0);
    }
    pub fn chegaram(&mut self, g: &mut Guardados) -> Result<()> {
        let (rolagem, marcado) = (self.rolagem, self.marcado);
        let era = std::mem::take(&mut self.lista);
        self.preencher(g);
        self.rolar(rolagem);
        // O escolhido pode ter mudado de lugar, e um clique no meio não pode cair em outro
        self.marcado = marcado.and_then(|i| crate::apps::onde_foi(&era, i, &self.lista)).or(self.marcado);
        self.apertado = self.apertado.filter(|i| crate::apps::onde_foi(&era, *i, &self.lista) == Some(*i));
        self.pintar(g)
    }
    /// Um ícone chegou. Eles vêm em bando: pinta uma vez só.
    pub fn sujar(&self) {
        self.q.alarme(PINTAR, 40);
    }
    fn vista(&self) -> f32 {
        self.tamanho.1 - TOPO_DA_GRADE - 30.0
    }
    fn rolar(&mut self, para: f32) {
        self.rolagem = para.clamp(0.0, (self.altura - self.vista()).max(0.0));
    }
    fn em(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        if y < TOPO_DA_GRADE {
            return None;
        }
        self.lugares.iter().position(|r| r.contains(x, y - TOPO_DA_GRADE + self.rolagem))
    }
    fn marcar(&mut self, i: Option<usize>) {
        self.marcado = i;
        if let Some(r) = i.map(|i| self.lugares[i]) {
            if r.y < self.rolagem {
                self.rolar(r.y - 10.0);
            } else if r.bottom() > self.rolagem + self.vista() {
                self.rolar(r.bottom() - self.vista() + 10.0);
            }
        }
    }
    fn abrir(&self, i: Option<usize>) -> bool {
        let Some(a) = i.and_then(|i| self.lista.get(i)) else { return false };
        crate::apps::abrir(a, self.q.janela);
        true
    }
    /// Devolve se é para fechar.
    pub fn tratar(&mut self, e: NoQuadro, g: &mut Guardados) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let s = self.em(x, y);
                if s.is_some() && s != self.marcado {
                    self.marcado = s;
                    self.pintar(g)?;
                }
            }
            NoQuadro::Apertou(x, y) => self.apertado = self.em(x, y),
            NoQuadro::Soltou(x, y) => {
                let (era, agora) = (self.apertado.take(), self.em(x, y));
                if era == agora {
                    // Num app, abre; no vazio (menos na faixa da busca), fecha
                    return Ok(self.abrir(agora) || (agora.is_none() && y as f32 / self.k > TOPO_DA_GRADE));
                }
            }
            NoQuadro::Roda(q) => {
                self.rolar(self.rolagem - q as f32 / 120.0 * 130.0);
                self.pintar(g)?;
            }
            NoQuadro::Letra(c) => {
                if digitar(&mut self.busca, c) {
                    crate::arquivos::pedir(&self.busca);
                    g.outra_busca();
                    self.preencher(g);
                    self.pintar(g)?;
                }
            }
            NoQuadro::Tecla(t) => match VIRTUAL_KEY(t) {
                VK_ESCAPE => return Ok(true),
                VK_RETURN => return Ok(self.abrir(self.marcado.or(Some(0)))),
                VK_LEFT => self.andar(Seta::Esquerda, g)?,
                VK_RIGHT => self.andar(Seta::Direita, g)?,
                VK_UP => self.andar(Seta::Cima, g)?,
                VK_DOWN => self.andar(Seta::Baixo, g)?,
                _ => {}
            },
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            NoQuadro::Alarme(PINTAR) => {
                self.q.desligar(PINTAR);
                self.pintar(g)?;
            }
            NoQuadro::Alarme(CONTROLE) => match self.controle.as_mut().and_then(Controle::ler) {
                Some(Botao::Seta(s)) => self.andar(s, g)?,
                Some(Botao::Abrir) => return Ok(self.abrir(self.marcado)),
                Some(Botao::Voltar) => return Ok(true),
                None => {}
            },
            NoQuadro::Perdeu => return Ok(true),
            _ => {}
        }
        Ok(false)
    }
    fn andar(&mut self, s: Seta, g: &mut Guardados) -> Result<()> {
        self.marcar(vizinho(&self.lugares, self.marcado, s));
        self.pintar(g)
    }

    fn pintar(&self, g: &mut Guardados) -> Result<()> {
        let (w, h) = self.tamanho;
        let blocos = self.qual == Iniciar::Blocos;
        let letra = |size, weight, align| TextStyle {
            size,
            weight,
            align,
            color: Color::WHITE,
            wrap: false,
        };
        self.q.camada.paint(w, h, self.k, |p| {
            let fundo = if blocos { rgb(0x180052).alpha(0.98) } else { rgb(0x0E0E12).alpha(0.94) };
            p.fill(rect(0.0, 0.0, w, h), 0.0, fundo);
            if blocos {
                p.text("Iniciar", rect(68.0, 34.0, 300.0, 64.0), letra(44.0, 300, Align::Left));
            }
            let busca = rect((w - 420.0) / 2.0, 50.0, 420.0, 44.0);
            p.fill(busca, if blocos { 0.0 } else { 10.0 }, Color::WHITE.alpha(0.15));
            campo_de_busca(p, busca, &self.busca, "Digite para procurar", letra(17.0, 400, Align::Left));
            if self.lista.is_empty() {
                let t = if g.apps.is_empty() { "Lendo os programas..." } else { "Nada encontrado." };
                p.text(t, rect(0.0, TOPO_DA_GRADE + 30.0, w, 30.0), letra(16.0, 400, Align::Center));
            }
            let vista = rect(0.0, TOPO_DA_GRADE - 10.0, w, self.vista() + 20.0);
            p.clip(vista);
            for (i, (a, r)) in self.lista.iter().zip(&self.lugares).enumerate() {
                let r = r.offset(0.0, TOPO_DA_GRADE - self.rolagem);
                if r.bottom() > vista.y && r.y < vista.bottom() {
                    self.item(p, i, a, r, g);
                }
            }
            p.unclip();
        })
    }
    fn item(&self, p: &Painter, i: usize, a: &App, r: Rect, g: &mut Guardados) {
        let aceso = self.marcado == Some(i);
        let cartoes = self.qual == Iniciar::Cartoes;
        let raio = match self.qual {
            Iniciar::Blocos => 0.0,
            Iniciar::Cartoes => 18.0,
            _ => 12.0,
        };
        match self.qual {
            Iniciar::Blocos => {
                p.fill(r, 0.0, rgb(BLOCOS[i % BLOCOS.len()]));
                if aceso {
                    p.stroke(r, 0.0, 3.0, Color::WHITE.alpha(0.85));
                }
            }
            _ => {
                let parado = Color::WHITE.alpha(if cartoes { 0.12 } else { 0.0 });
                p.fill(r, raio, if aceso { self.destaque.alpha(0.45) } else { parado });
                if aceso && cartoes {
                    p.stroke(r, raio, 2.5, Color::WHITE.alpha(0.9));
                }
            }
        }
        let imagem = g.icone(a.imagem(), if cartoes { 128 } else { 96 });
        if a.capa.is_some() {
            let q = r.inset(8.0, 8.0);
            if let Some(b) = &imagem {
                p.image(b, q, 14.0, 1.0);
                return;
            }
        }
        let (lado, size, weight, linhas) = if cartoes { (84.0, 15.0, 600, 42.0) } else { (48.0, 12.0, 400, 34.0) };
        let topo = r.y + (r.h - lado - 8.0 - linhas) / 2.0 + 2.0;
        let q = rect(r.cx() - lado / 2.0, topo, lado, lado);
        match &imagem {
            Some(b) => p.image_fit(b, q, 1.0),
            None => p.icon(sem_icone(a), q, lado * 0.6, Color::WHITE.alpha(0.5)),
        }
        // Nome curto numa linha só, no meio; comprido, em duas
        let texto = rect(r.x + 6.0, q.bottom() + 8.0, r.w - 12.0, linhas);
        let duas = p.measure(&a.nome, size, weight) > texto.w;
        let estilo = TextStyle {
            size,
            weight,
            align: Align::Center,
            color: Color::WHITE,
            wrap: duas,
        };
        p.text(&a.nome, if duas { texto } else { rect(texto.x, texto.y, texto.w, linhas / 2.0) }, estilo);
    }
}
impl Drop for Lancador {
    fn drop(&mut self) {
        self.gfx.trim(); // a tela inteira pintada não fica guardada
    }
}

// ---------------------------------------------------------------- controle de videogame

enum Botao {
    Seta(Seta),
    Abrir,
    Voltar,
}
#[repr(C)]
#[derive(Default)]
struct Estado {
    pacote: u32,
    botoes: u16,
    gatilhos: [u8; 2],
    esquerdo: [i16; 2],
    direito: [i16; 2],
}
type Ler = unsafe extern "system" fn(u32, *mut Estado) -> u32;
struct Controle {
    ler: Ler,
    qual: Option<u32>,
    procurou: Instant,
    direcao: u16,
    repetiu: Instant,
    /// Os botões apertados na leitura anterior; `None` antes da primeira.
    antes: Option<u16>,
}
impl Controle {
    fn novo() -> Option<Controle> {
        // Carregada só aqui: sem ela o resto do programa funciona
        let ler = unsafe {
            let xinput = LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Ler>(GetProcAddress(xinput, s!("XInputGetState"))?)
        };
        let mut c = Controle {
            ler,
            qual: None,
            procurou: Instant::now(),
            direcao: 0,
            repetiu: Instant::now(),
            antes: None,
        };
        c.procurar();
        Some(c)
    }
    /// Perguntar por um controle que não existe é lento; por isso só de vez em quando.
    fn procurar(&mut self) {
        self.procurou = Instant::now();
        self.qual = (0..4).find(|i| unsafe { (self.ler)(*i, &mut Estado::default()) } == 0);
    }
    fn ler(&mut self) -> Option<Botao> {
        let Some(qual) = self.qual else {
            if self.procurou.elapsed() > Duration::from_secs(3) {
                self.procurar();
            }
            return None;
        };
        let mut e = Estado::default();
        if unsafe { (self.ler)(qual, &mut e) } != 0 {
            self.qual = None;
            return None;
        }
        const ZONA: i16 = 16000;
        let [x, y] = e.esquerdo;
        let direcao = match e.botoes {
            b if b & 4 != 0 || x < -ZONA => 1,
            b if b & 8 != 0 || x > ZONA => 2,
            b if b & 1 != 0 || y > ZONA => 3,
            b if b & 2 != 0 || y < -ZONA => 4,
            _ => 0,
        };
        let novos = e.botoes & !self.antes.replace(e.botoes).unwrap_or(e.botoes);
        // Anda uma vez ao apertar, e repete devagar se ficar segurando
        let anda = direcao != 0 && (direcao != self.direcao || self.repetiu.elapsed() > Duration::from_millis(260));
        self.direcao = direcao;
        if anda {
            self.repetiu = Instant::now();
            return Some(Botao::Seta(match direcao {
                1 => Seta::Esquerda,
                2 => Seta::Direita,
                3 => Seta::Cima,
                _ => Seta::Baixo,
            }));
        }
        match novos {
            n if n & 0x1000 != 0 => Some(Botao::Abrir),  // A
            n if n & 0x2000 != 0 => Some(Botao::Voltar), // B
            _ => None,
        }
    }
}
