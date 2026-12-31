//! Os apps de uma pasta do dock, em cima dela. A janela só existe enquanto está aberta.
use crate::evento::NoQuadro;
use crate::iniciar::Fora;
use crate::janelas::{menu, mouse, tela_em, Item};
use crate::quadro::{Quadro, Qual};
use crate::{abertas, icones, util};
use nucleo::dock::{igual, CoresDoDock, Dados, ItemDock};
use nucleo::horario::onde_abrir;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;

const FORA: usize = 1;
const MARGEM: f32 = 12.0;
const CELULA: (f32, f32) = (92.0, 88.0);

/// O que abre em cima de uma pasta do dock: os apps juntados nela, ou os arquivos de uma pasta de verdade.
pub trait Aberta {
    /// Devolve se é para fechar.
    fn tratar(&mut self, e: NoQuadro) -> Result<bool>;
    fn despedir(&self) -> Result<()>;
    fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()>;
}
pub struct Pasta {
    q: Quadro,
    k: f32,
    cores: CoresDoDock,
    /// O nome interno dela no dock.
    caminho: String,
    itens: Vec<ItemDock>,
    /// Quais já têm janela aberta.
    abertos: Vec<bool>,
    imagens: HashMap<String, Option<Rc<Bitmap>>>,
    sobre: Option<usize>,
    fora: Fora,
    volta: f32,
}
fn e_dele(a: &ItemDock, j: &abertas::Janela) -> bool {
    igual(&j.caminho, &a.caminho) || igual(&j.icone, &a.caminho)
}
fn celula(i: usize, n: usize) -> Rect {
    let c = colunas(n);
    rect(MARGEM + (i % c) as f32 * CELULA.0, MARGEM + (i / c) as f32 * CELULA.1, CELULA.0, CELULA.1)
}
fn colunas(n: usize) -> usize {
    match n {
        0..=4 => n.max(1),
        5..=9 => 3,
        10..=16 => 4,
        _ => 6,
    }
}
fn tamanho(n: usize) -> (f32, f32) {
    let c = colunas(n);
    (c as f32 * CELULA.0 + MARGEM * 2.0, n.div_ceil(c) as f32 * CELULA.1 + MARGEM * 2.0)
}

impl Pasta {
    /// `None` se ela não existe mais.
    pub fn nova(gfx: &Rc<Gfx>, caminho: String, botao: [f32; 4], ao_lado: bool, cores: CoresDoDock, animar: bool) -> Result<Option<Pasta>> {
        let dela = crate::dock::ler_dados().and_then(|d| d.dock_fixados.into_iter().find(|f| f.caminho == caminho));
        let Some(itens) = dela.map(|f| f.itens).filter(|i| !i.is_empty()) else {
            return Ok(None);
        };
        let (tela, livre) = tela_em(((botao[0] + botao[2] / 2.0) as i32, (botao[1] + botao[3] / 2.0) as i32));
        let k = tela.escala;
        let (w, h) = tamanho(itens.len());
        let (w, h) = ((w * k).ceil() as i32, (h * k).ceil() as i32);
        let (x, y, embaixo) = onde_abrir(botao, (w, h), livre, (18.0 * k) as i32, ao_lado);
        let janelas = abertas::listar();
        let abertos = itens.iter().map(|i| janelas.iter().any(|j| e_dele(i, j))).collect();
        let mut p = Pasta {
            abertos,
            q: Quadro::novo(gfx, Qual::Pasta)?,
            k,
            cores,
            caminho,
            itens,
            imagens: HashMap::new(),
            sobre: None,
            fora: Fora::default(),
            volta: if embaixo { -10.0 * k } else { 10.0 * k },
        };
        for i in p.itens.iter().filter(|i| i.glifo.is_empty()) {
            p.imagens.insert(i.caminho.clone(), None);
            icones::pedir(i.caminho.clone(), icones::para(44.0, k)); // chega por Evento::Icone
        }
        p.q.colocar(x, y, w, h)?;
        p.pintar()?;
        if animar {
            fade(&p.q.raiz, Some(0.0), 1.0, Duration::from_millis(100), Duration::ZERO)?;
            go(&p.q.raiz, h!("Offset.Y"), Some(p.volta), 0.0, Some(Spring::new(30.0, 1.0)), Duration::ZERO)?;
        }
        p.q.mostrar(true);
        p.q.alarme(FORA, 50);
        Ok(Some(p))
    }
    fn em(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        (0..self.itens.len()).find(|i| celula(*i, self.itens.len()).contains(x, y))
    }
    fn passar(&mut self, s: Option<usize>) -> Result<()> {
        if std::mem::replace(&mut self.sobre, s) != s {
            return self.pintar();
        }
        Ok(())
    }
    /// Se o app já está aberto, traz a janela dele, a não ser que seja para abrir outra.
    fn abrir(&self, i: usize, outra: bool) {
        let a = &self.itens[i];
        let dele = abertas::listar().into_iter().find(|j| e_dele(a, j));
        match dele.filter(|_| !outra) {
            Some(j) => abertas::ativar(j.h),
            None => util::executar(&a.caminho, &a.argumentos, false),
        }
    }
    /// Devolve se algo foi escolhido. Quem refaz o dock é o vigia da configuração.
    fn menu(&mut self, i: usize) -> bool {
        let itens = [
            Item::Opcao(1, "Abrir nova janela", true),
            Item::Linha,
            Item::Opcao(2, "Tirar da pasta", true),
            Item::Opcao(3, "Desafixar do dock", true),
        ];
        let a = self.itens[i].clone();
        let mudar = |f: &dyn Fn(&mut Dados)| drop(util::mudar_config(f));
        match menu(self.q.janela, mouse(), &itens, self.cores.claro) {
            1 => self.abrir(i, true),
            2 => mudar(&|d| d.tirar_da_pasta(&self.caminho, &a)),
            3 => mudar(&|d| d.desafixar(&a.caminho, Some(&a.argumentos))),
            _ => return false,
        }
        true
    }
    fn pintar(&self) -> Result<()> {
        let n = self.itens.len();
        let ((w, h), c) = (tamanho(n), &self.cores);
        self.q.camada.paint(w, h, self.k, |p| {
            let tudo = rect(0.0, 0.0, w, h);
            p.fill(tudo, 18.0, c.fundo.alpha(0.97));
            p.stroke(tudo, 18.0, 1.0, c.texto.alpha(0.16));
            for (i, a) in self.itens.iter().enumerate() {
                let r = celula(i, n);
                if self.sobre == Some(i) {
                    p.fill(r.inset(2.0, 2.0), 12.0, c.ladrilho);
                }
                let q = rect(r.cx() - 22.0, r.y + 10.0, 44.0, 44.0);
                match self.imagens.get(&a.caminho).and_then(|b| b.as_ref()) {
                    Some(b) => p.image_fit(b, q, 1.0),
                    None => p.icon(a.glifo.chars().next().unwrap_or('\u{E737}'), q, 24.0, c.texto),
                }
                if self.abertos[i] {
                    p.circle(r.cx(), r.y + 57.0, 2.0, c.texto);
                }
                let estilo = TextStyle {
                    size: 11.5,
                    weight: 400,
                    align: Align::Center,
                    color: c.texto,
                    wrap: false,
                };
                p.text(&a.nome, rect(r.x + 5.0, r.y + 60.0, r.w - 10.0, 20.0), estilo);
            }
        })
    }
}
impl Aberta for Pasta {
    fn tratar(&mut self, e: NoQuadro) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let s = self.em(x, y);
                self.passar(s)?;
            }
            NoQuadro::MouseSaiu => self.passar(None)?,
            NoQuadro::Soltou(x, y) => {
                if let Some(i) = self.em(x, y) {
                    self.abrir(i, false);
                    return Ok(true);
                }
            }
            NoQuadro::Meio(x, y) => {
                if let Some(i) = self.em(x, y) {
                    self.abrir(i, true);
                    return Ok(true);
                }
            }
            NoQuadro::Menu(x, y) => {
                if let Some(i) = self.em(x, y) {
                    return Ok(self.menu(i));
                }
            }
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            _ => {}
        }
        Ok(false)
    }
    fn despedir(&self) -> Result<()> {
        self.q.despedir(self.volta)
    }
    fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        match self.imagens.get_mut(caminho) {
            Some(i) if icones::melhor(imagem, i) => {
                *i = imagem.clone();
                self.pintar()
            }
            _ => Ok(()),
        }
    }
}
