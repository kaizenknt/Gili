//! Quadros de museu para o papel de parede. Outra cópia do programa (`--galeria`), que só fala com a internet enquanto
//! está aberta e leva as imagens embora ao fechar. O escolhido abre no papel.rs, com a Imagem nítida e tudo.
use crate::folha::{self, Aviso, Folha};
use crate::midia::Capa;
use crate::{espiar, icones, leitor, papel, util, vigia};
use nucleo::cores::{cores, Cores};
use nucleo::galeria::*;
use smooth_compose::{Align, Bitmap, Layer, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const PEDIDO: &str = "--galeria";
pub fn abrir() {
    vigia::outra_copia_com(PEDIDO.into(), NORMAL_PRIORITY_CLASS);
}
pub fn ser(argumentos: &[String]) -> bool {
    if !argumentos.iter().any(|a| a == PEDIDO) {
        return false;
    }
    folha::preparar();
    if let Err(e) = rodar() {
        util::anotar(&format!("galeria: {e}"));
    }
    true
}

const COLUNAS: usize = 4;
const LINHAS: usize = 2;
const POR_PAGINA: usize = COLUNAS * LINHAS;
const CARTAO: (f32, f32) = (1120.0, 690.0);
const IMAGENS_SERVIDOR: PCWSTR = w!("openaccess-cdn.clevelandart.org");
enum Veio {
    /// De que tema é a lista. `None`: não deu para perguntar.
    Lista(usize, Option<Vec<Quadro>>),
    Pequena(String, Option<Capa>),
    Grande(Option<PathBuf>),
}
#[derive(Clone, Copy, PartialEq)]
enum Alvo {
    Tema(usize),
    Quadro(usize),
    Antes,
    Depois,
    Fechar,
}
struct Galeria {
    f: Folha,
    cena: Layer,
    cores: Cores,
    envia: Sender<Veio>,
    chega: Receiver<Veio>,
    tema: usize,
    /// `None`: ainda perguntando.
    listas: HashMap<usize, Option<Vec<Quadro>>>,
    pagina: usize,
    /// `None`: a caminho.
    pequenas: HashMap<String, Option<Rc<Bitmap>>>,
    /// Baixando o escolhido.
    baixando: Option<String>,
    recado: &'static str,
    sobre: Option<Alvo>,
}
fn rodar() -> Result<()> {
    let f = Folha::nova(w!("Quadros para o papel de parede"))?;
    let cena = f.camada()?;
    let (envia, chega) = channel();
    let mut g = Galeria {
        f,
        cena,
        cores: cores(&crate::ler_config().unwrap_or_default(), crate::sistema()),
        envia,
        chega,
        tema: 0,
        listas: HashMap::new(),
        pagina: 0,
        pequenas: HashMap::new(),
        baixando: None,
        recado: "",
        sobre: None,
    };
    g.trocar(0)?;
    g.f.mostrar(180)?;
    folha::rodar(|a| g.tratar(a))
}
impl Galeria {
    fn cartao(&self) -> Rect {
        let (w, h) = self.f.tamanho;
        rect(0.0, 0.0, w, h).center(CARTAO.0.min(w - 40.0), CARTAO.1.min(h - 60.0))
    }
    fn pecas(&self) -> Vec<(Alvo, Rect)> {
        let c = self.cartao();
        let mut l = vec![(Alvo::Fechar, rect(c.right() - 54.0, c.y + 18.0, 36.0, 36.0))];
        let largura = ((c.w - 56.0 - 52.0) / TEMAS.len() as f32).min(124.0);
        l.extend((0..TEMAS.len()).map(|i| (Alvo::Tema(i), rect(c.x + 28.0 + i as f32 * largura, c.y + 64.0, largura - 8.0, 34.0))));
        let grade = rect(c.x + 28.0, c.y + 114.0, c.w - 56.0, c.h - 114.0 - 66.0);
        let (w, h) = (
            (grade.w - 14.0 * (COLUNAS - 1) as f32) / COLUNAS as f32,
            (grade.h - 14.0 * (LINHAS - 1) as f32) / LINHAS as f32,
        );
        let n = self.da_pagina().len();
        l.extend((0..n).map(|i| {
            let (x, y) = ((i % COLUNAS) as f32, (i / COLUNAS) as f32);
            (Alvo::Quadro(i), rect(grade.x + x * (w + 14.0), grade.y + y * (h + 14.0), w, h))
        }));
        let y = c.bottom() - 52.0;
        l.push((Alvo::Antes, rect(c.right() - 28.0 - 84.0, y, 38.0, 36.0)));
        l.push((Alvo::Depois, rect(c.right() - 28.0 - 38.0, y, 38.0, 36.0)));
        l
    }
    fn lista(&self) -> &[Quadro] {
        self.listas.get(&self.tema).and_then(|l| l.as_deref()).unwrap_or_default()
    }
    fn da_pagina(&self) -> &[Quadro] {
        let l = self.lista();
        &l[(self.pagina * POR_PAGINA).min(l.len())..((self.pagina + 1) * POR_PAGINA).min(l.len())]
    }
    fn paginas(&self) -> usize {
        self.lista().len().div_ceil(POR_PAGINA).max(1)
    }
    /// Em outra thread, com a tela ainda respondendo.
    fn fazer(&self, f: impl FnOnce() -> Veio + Send + 'static) {
        let (envia, h) = (self.envia.clone(), self.f.h.0 as isize);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let _ = envia.send(f());
            folha::chegou(h);
        });
    }
    fn trocar(&mut self, tema: usize) -> Result<()> {
        (self.tema, self.pagina, self.recado) = (tema, 0, "");
        if let std::collections::hash_map::Entry::Vacant(e) = self.listas.entry(tema) {
            e.insert(None);
            self.fazer(move || {
                let t = leitor::baixar(&HSTRING::from(SERVIDOR), &caminho(tema));
                Veio::Lista(tema, t.map(|t| ler(&t)).filter(|l| !l.is_empty()))
            });
        }
        self.pedir_pequenas();
        self.pintar()
    }
    fn pedir_pequenas(&mut self) {
        let faltam: Vec<String> = self
            .da_pagina()
            .iter()
            .map(|q| q.pequena.clone())
            .filter(|c| !self.pequenas.contains_key(c))
            .collect();
        for c in faltam {
            self.pequenas.insert(c.clone(), None);
            self.fazer(move || {
                let b = leitor::baixar_bytes(IMAGENS_SERVIDOR, &c, 3_000_000);
                let i = b.and_then(|b| unsafe { icones::reduzida(&b, 420) }.ok());
                Veio::Pequena(c, i)
            });
        }
    }
    fn pintar(&self) -> Result<()> {
        let (w, h) = self.f.tamanho;
        let (c, k) = (&self.cores, self.cartao());
        let t = |size, weight, color| TextStyle {
            size,
            weight,
            align: Align::Left,
            color,
            wrap: false,
        };
        let meio = |s: TextStyle| TextStyle { align: Align::Center, ..s };
        self.cena.paint(w, h, self.f.k, |p| {
            p.fill(rect(0.0, 0.0, w, h), 0.0, Color::BLACK.alpha(0.45));
            p.fill(k, 26.0, c.solido.alpha(1.0));
            p.stroke(k, 26.0, 1.0, c.contorno);
            p.text(
                "Quadros para o papel de parede",
                rect(k.x + 28.0, k.y + 18.0, k.w - 120.0, 34.0),
                t(19.0, 600, c.texto),
            );
            let pagina = self.da_pagina();
            for (a, r) in self.pecas() {
                let aqui = self.sobre == Some(a);
                match a {
                    Alvo::Tema(i) => {
                        let sim = i == self.tema;
                        p.fill(
                            r,
                            17.0,
                            if sim {
                                c.destaque
                            } else if aqui {
                                c.sobre_forte
                            } else {
                                c.sobre
                            },
                        );
                        let cor = match sim {
                            true if c.destaque.contrast(Color::WHITE) < 2.4 => Color::BLACK,
                            true => Color::WHITE,
                            false => c.texto,
                        };
                        p.text(TEMAS[i].0, r, meio(t(13.0, 600, cor)));
                    }
                    Alvo::Quadro(i) => {
                        let q = &pagina[i];
                        p.fill(r, 14.0, c.sobre);
                        if let Some(Some(b)) = self.pequenas.get(&q.pequena) {
                            p.image(b, r, 14.0, 1.0);
                        }
                        if aqui || self.baixando.as_ref() == Some(&q.grande) {
                            let f = rect(r.x, r.bottom() - 58.0, r.w, 58.0);
                            p.clip(f);
                            p.fill(r, 14.0, Color::BLACK.alpha(0.62));
                            p.unclip();
                            p.stroke(r, 14.0, 2.5, c.destaque);
                            let baixando = self.baixando.is_some();
                            let titulo = if baixando { "Baixando..." } else { &q.titulo };
                            p.text(titulo, rect(f.x + 12.0, f.y + 8.0, f.w - 24.0, 22.0), t(13.0, 600, Color::WHITE));
                            p.text(&q.autor, rect(f.x + 12.0, f.y + 30.0, f.w - 24.0, 18.0), t(12.0, 400, Color::WHITE.alpha(0.8)));
                        }
                    }
                    Alvo::Antes | Alvo::Depois => {
                        let da = if a == Alvo::Antes { self.pagina > 0 } else { self.pagina + 1 < self.paginas() };
                        p.fill(r, 18.0, if aqui && da { c.sobre_forte } else { c.sobre });
                        let icone = if a == Alvo::Antes { '\u{E76B}' } else { '\u{E76C}' };
                        p.icon(icone, r, 13.0, c.texto.alpha(if da { 1.0 } else { 0.35 }));
                    }
                    Alvo::Fechar => {
                        if aqui {
                            p.fill(r, 18.0, c.sobre_forte);
                        }
                        p.icon('\u{E8BB}', r, 12.0, c.texto);
                    }
                }
            }
            if pagina.is_empty() {
                let texto = match self.listas.get(&self.tema) {
                    Some(None) => "Procurando os quadros...",
                    _ => "Não consegui falar com o museu. Veja a internet e tente de novo.",
                };
                p.text(texto, k, meio(t(15.0, 400, c.sutil)));
            }
            let pe = if self.recado.is_empty() {
                "Obras de domínio público (CC0) do Museu de Arte de Cleveland"
            } else {
                self.recado
            };
            p.text(pe, rect(k.x + 28.0, k.bottom() - 52.0, k.w - 260.0, 36.0), t(12.0, 400, c.sutil));
            let n = format!("{} de {}", self.pagina + 1, self.paginas());
            p.text(
                &n,
                rect(k.right() - 28.0 - 84.0 - 90.0, k.bottom() - 52.0, 80.0, 36.0),
                TextStyle {
                    align: Align::Right,
                    ..t(12.5, 400, c.sutil)
                },
            );
        })
    }
    fn folhear(&mut self, quanto: i32) -> Result<()> {
        let nova = (self.pagina as i32 + quanto).clamp(0, self.paginas() as i32 - 1) as usize;
        if nova != self.pagina {
            self.pagina = nova;
            // As das outras páginas já vistas não precisam ficar na memória
            let ficam: Vec<String> = self.da_pagina().iter().map(|q| q.pequena.clone()).collect();
            self.pequenas.retain(|c, _| ficam.contains(c));
            self.pedir_pequenas();
            self.pintar()?;
        }
        Ok(())
    }
    fn tratar(&mut self, a: Aviso) -> Result<bool> {
        match a {
            Aviso::Mexeu(x, y) => {
                let s = self.pecas().into_iter().find(|p| p.1.contains(x, y)).map(|p| p.0);
                if std::mem::replace(&mut self.sobre, s) != s {
                    self.pintar()?;
                }
            }
            Aviso::Soltou(x, y) => {
                let alvo = self.pecas().into_iter().find(|p| p.1.contains(x, y)).map(|p| p.0);
                match alvo {
                    Some(Alvo::Fechar) => return Ok(false),
                    Some(Alvo::Tema(i)) => self.trocar(i)?,
                    Some(Alvo::Antes) => self.folhear(-1)?,
                    Some(Alvo::Depois) => self.folhear(1)?,
                    Some(Alvo::Quadro(i)) if self.baixando.is_none() => {
                        let caminho = self.da_pagina()[i].grande.clone();
                        self.baixando = Some(caminho.clone());
                        self.fazer(move || Veio::Grande(baixar_grande(&caminho)));
                        self.pintar()?;
                    }
                    None if !self.cartao().contains(x, y) => return Ok(false),
                    _ => {}
                }
            }
            Aviso::Roda(q) => self.folhear(-q.signum())?,
            Aviso::Tecla(t) => match VIRTUAL_KEY(t) {
                VK_ESCAPE => return Ok(false),
                VK_RIGHT => self.folhear(1)?,
                VK_LEFT => self.folhear(-1)?,
                _ => {}
            },
            Aviso::Chegou => {
                while let Ok(v) = self.chega.try_recv() {
                    match v {
                        Veio::Lista(tema, Some(l)) => {
                            self.listas.insert(tema, Some(l));
                            self.pedir_pequenas();
                        }
                        Veio::Lista(tema, None) => drop(self.listas.remove(&tema)), // trocar para ele pergunta de novo
                        Veio::Pequena(c, i) => {
                            self.pequenas.insert(c, i.map(|c| Bitmap::new(c.w, c.h, c.pixels)));
                        }
                        Veio::Grande(Some(arquivo)) => {
                            papel::receber(vec![arquivo.to_string_lossy().into_owned()]);
                            util::esperar_aberturas();
                            std::thread::sleep(std::time::Duration::from_millis(400)); // a outra aparece antes de esta sumir
                            return Ok(false);
                        }
                        Veio::Grande(None) => {
                            self.baixando = None;
                            self.recado = "Não consegui baixar este. Tente de novo ou escolha outro.";
                        }
                    }
                }
                self.pintar()?;
            }
            Aviso::Direito | Aviso::Fechar => return Ok(false),
            _ => {}
        }
        Ok(true)
    }
}
/// Um de cada vez: o papel de parede usa uma cópia, então o de antes pode sair.
fn baixar_grande(caminho: &str) -> Option<PathBuf> {
    let b = leitor::baixar_bytes(IMAGENS_SERVIDOR, caminho, 16_000_000)?;
    let arquivo = util::pasta().join("quadro-do-museu.jpg");
    std::fs::write(&arquivo, b).ok()?;
    // Só serve se abre
    unsafe { espiar::imagem(&HSTRING::from(arquivo.as_os_str()), (64, 64)) }.ok()?;
    Some(arquivo)
}
