//! O painel com os programas que ficam perto do relógio (Steam, Discord...) e os dispositivos conectados.
use crate::evento::{enviar, Evento, NoQuadro};
use crate::iniciar::Fora;
use crate::janelas::{menu, mouse, tela_em, Item};
use crate::quadro::{Quadro, Qual};
use crate::recepcao::{self, Minimizado};
use crate::{abertas, icones, util};
use nucleo::config::Config;
use nucleo::dock::{igual, CoresDoDock, Dados, WidgetDock};
use nucleo::minimizados::*;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::rect;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;

const FORA: usize = 1;
const CONFERIR: usize = 2;
const PINTAR: usize = 3;

pub struct Painel {
    q: Quadro,
    k: f32,
    cores: CoresDoDock,
    tem_dock: bool,
    lista: Vec<Minimizado>,
    /// Os que não mandaram o ícone, achados pelos processos.
    calados: Vec<Minimizado>,
    imagens: HashMap<String, Option<Rc<Bitmap>>>,
    sobre: Option<Alvo>,
    fora: Fora,
    /// O último clique: em quem, quando, e como as janelas estavam antes dele.
    clicou: Option<(isize, u32, Instant, Mundo)>,
    base: i32,
    meio: i32,
}
/// Serve para saber se um clique fez alguma coisa aparecer.
type Mundo = (isize, usize);
fn mundo() -> Mundo {
    (abertas::da_frente(), abertas::visiveis())
}

/// Se o ícone já está no dock e na ilha.
fn onde_esta(e: &str) -> (bool, bool) {
    let json = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let dock = Dados::ler(&json).is_some_and(|d| d.dock_widgets.iter().any(|w| igual(&w.tipo, e)));
    let ilha = Config::ler(&json).is_some_and(|c| c.ilha_apps.iter().any(|a| igual(a, e)));
    (dock, ilha)
}
/// Quem refaz o dock e a ilha é o vigia da configuração.
fn por_no_dock(e: &str, sim: bool) {
    util::mudar_config(|d| {
        d.dock_widgets.retain(|w| !igual(&w.tipo, e));
        if sim {
            d.dock_widgets.push(WidgetDock {
                tipo: e.into(),
                ..Default::default()
            });
        }
    });
}
pub fn por_na_ilha(e: &str, sim: bool) {
    util::mudar_json(|v| {
        let atuais = v["IlhaApps"].as_array().cloned().unwrap_or_default();
        let mut l: Vec<String> = atuais.iter().filter_map(|a| a.as_str()).filter(|a| !igual(a, e)).map(String::from).collect();
        if sim {
            l.insert(0, e.into()); // só cabem alguns: o recém-escolhido tem de aparecer
        }
        v["IlhaApps"] = l.into();
    });
}

impl Painel {
    /// `botao`: de onde ele abre, em pixels da tela.
    pub fn novo(gfx: &Rc<Gfx>, botao: [f32; 4], cores: CoresDoDock, tem_dock: bool) -> Result<Painel> {
        let (tela, livre) = tela_em(((botao[0] + botao[2] / 2.0) as i32, (botao[1] + botao[3] / 2.0) as i32));
        let mut p = Painel {
            q: Quadro::novo(gfx, Qual::Minimizados)?,
            k: tela.escala,
            cores,
            tem_dock,
            lista: recepcao::listar(),
            calados: vec![],
            imagens: HashMap::new(),
            sobre: None,
            fora: Fora::default(),
            clicou: None,
            base: livre.3 - (10.0 * tela.escala) as i32,
            meio: (botao[0] + botao[2] / 2.0) as i32,
        };
        // Com o dock de lado, o botão está fora da parte livre: o painel fica na altura dele
        if botao[1] + botao[3] < livre.3 as f32 {
            p.base = (botao[1] + botao[3]) as i32 + (60.0 * tela.escala) as i32;
        }
        recepcao::acompanhar(true);
        p.colocar()?;
        p.pintar()?;
        fade(&p.q.raiz, Some(0.0), 1.0, Duration::from_millis(100), Duration::ZERO)?;
        go(&p.q.raiz, h!("Offset.Y"), Some(10.0 * p.k), 0.0, Some(Spring::new(30.0, 1.0)), Duration::ZERO)?;
        p.q.mostrar(true);
        p.q.alarme(FORA, 50);
        std::thread::spawn(|| enviar(Evento::Calados(recepcao::procurar_os_calados())));
        Ok(p)
    }
    fn colocar(&self) -> Result<()> {
        let (w, h) = tamanho(self.lista.len());
        let (w, h) = ((w * self.k).ceil() as i32, (h * self.k).ceil() as i32);
        let livre = tela_em((self.meio, self.base)).1;
        let f = (8.0 * self.k) as i32;
        let x = (self.meio - w / 2).clamp(livre.0 + f, (livre.2 - w - f).max(livre.0 + f));
        let y = (self.base - h).clamp(livre.1 + f, (livre.3 - h - f).max(livre.1 + f));
        self.q.colocar(x, y, w, h)
    }
    pub fn chegaram(&mut self, l: Vec<Minimizado>) -> Result<()> {
        let nomes: Vec<&str> = l.iter().map(|m| m.nome.as_str()).collect();
        util::anotar(&format!(
            "programas minimizados: {} mandaram o ícone; achados pelos processos: {nomes:?}",
            self.lista.len()
        ));
        self.calados = l;
        self.reler()
    }
    pub fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        match self.imagens.get_mut(caminho) {
            Some(i) if icones::melhor(imagem, i) => {
                *i = imagem.clone();
                self.pintar()
            }
            _ => Ok(()),
        }
    }
    fn reler(&mut self) -> Result<()> {
        self.lista = recepcao::listar();
        self.lista.extend(self.calados.iter().cloned());
        let vivos: Vec<String> = self.lista.iter().map(Minimizado::chave).collect();
        self.imagens.retain(|i, _| vivos.contains(i));
        self.colocar()?;
        self.pintar()
    }
    /// Um programa pôs, trocou ou tirou um ícone. Alguns trocam várias vezes por segundo.
    pub fn mudou(&self) {
        self.q.alarme(PINTAR, 120);
    }
    fn em(&self, x: i32, y: i32) -> Option<Alvo> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        dispor(self.lista.len()).into_iter().find(|a| a.1.contains(x, y)).map(|a| a.0)
    }
    /// Devolve se é para fechar.
    pub fn tratar(&mut self, e: NoQuadro) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let s = self.em(x, y);
                if std::mem::replace(&mut self.sobre, s) != s {
                    self.pintar()?;
                }
            }
            NoQuadro::MouseSaiu => {
                if self.sobre.take().is_some() {
                    self.pintar()?;
                }
            }
            NoQuadro::Soltou(x, y) => match self.em(x, y) {
                Some(Alvo::Icone(i)) if self.lista[i].calado => {
                    util::executar(&self.lista[i].caminho, "", false); // já aberto, ele só mostra a janela
                    return Ok(true);
                }
                Some(Alvo::Icone(i)) => self.clicar(i),
                Some(Alvo::Remover) => {
                    util::executar("rundll32.exe", "shell32.dll,Control_RunDLL hotplug.dll", false);
                    return Ok(true);
                }
                Some(Alvo::Dispositivos) => {
                    util::executar("ms-settings:connecteddevices", "", false);
                    return Ok(true);
                }
                None => {}
            },
            NoQuadro::Menu(x, y) => {
                if let Some(Alvo::Icone(i)) = self.em(x, y) {
                    return Ok(self.menu(i));
                }
            }
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            NoQuadro::Alarme(CONFERIR) => {
                self.q.desligar(CONFERIR);
                let Some((janela, id, _, antes)) = self.clicou.take() else { return Ok(true) };
                // Alguns, como a Steam, só abrem com dois cliques. Se nada apareceu, manda o segundo.
                if mundo() == antes {
                    if let Some(m) = self.lista.iter().find(|m| (m.janela, m.id) == (janela, id)) {
                        recepcao::clicar(m, Clique::Duplo, mouse());
                    }
                }
                return Ok(true);
            }
            NoQuadro::Alarme(_) => {
                self.q.desligar(PINTAR);
                self.reler()?;
            }
            _ => {}
        }
        Ok(false)
    }
    /// Devolve se algo foi escolhido.
    fn menu(&mut self, i: usize) -> bool {
        let m = self.lista[i].clone();
        let e = endereco(&m.programa, &m.marca);
        let (no_dock, na_ilha) = onde_esta(&e);
        let mut itens = vec![Item::Opcao(1, "Abrir", true)];
        if !m.calado {
            itens.push(Item::Opcao(2, "Menu do programa...", true));
        }
        if !m.calado && !m.programa.is_empty() {
            itens.push(Item::Linha);
            if self.tem_dock {
                itens.push(Item::Chave(3, "Mostrar no dock", no_dock));
            }
            itens.push(Item::Chave(4, "Mostrar na ilha", na_ilha));
        }
        itens.extend([Item::Linha, Item::Opcao(5, "Fechar o programa", recepcao::da_para_encerrar(&m))]);
        match menu(self.q.janela, mouse(), &itens, self.cores.claro) {
            1 => recepcao::abrir(m, mouse()),
            2 => recepcao::menu_dele(&m, self.q.janela, mouse()),
            3 => por_no_dock(&e, !no_dock),
            4 => por_na_ilha(&e, !na_ilha),
            5 => recepcao::encerrar(&m),
            _ => return false,
        }
        true
    }
    fn clicar(&mut self, i: usize) {
        let m = &self.lista[i];
        let segundo = self
            .clicou
            .as_ref()
            .is_some_and(|c| (c.0, c.1) == (m.janela, m.id) && c.2.elapsed() < Duration::from_millis(500));
        if segundo {
            // A pessoa mesma clicou duas vezes
            recepcao::clicar(m, Clique::Duplo, mouse());
            self.clicou = None;
        } else {
            self.clicou = Some((m.janela, m.id, Instant::now(), mundo()));
            recepcao::clicar(m, Clique::Esquerdo, mouse());
        }
        self.q.alarme(CONFERIR, 420);
    }
    fn pintar(&mut self) -> Result<()> {
        for m in &self.lista {
            if self.imagens.contains_key(&m.chave()) {
                continue;
            }
            let imagem = if m.caminho.is_empty() {
                recepcao::imagem(m.icone).map(|c| Bitmap::new(c.w, c.h, c.pixels))
            } else {
                icones::pedir(m.caminho.clone(), 48); // chega por Evento::Icone
                None
            };
            self.imagens.insert(m.chave(), imagem);
        }
        let (w, h) = tamanho(self.lista.len());
        let c = &self.cores;
        let letra = |size, weight, color| TextStyle {
            size,
            weight,
            align: Align::Left,
            color,
            wrap: false,
        };
        self.q.camada.paint(w, h, self.k, |p| {
            let tudo = rect(0.0, 0.0, w, h);
            p.fill(tudo, 16.0, c.fundo.alpha(0.97));
            p.stroke(tudo, 16.0, 1.0, c.texto.alpha(0.16));
            // O título vira o nome do programa que está embaixo do mouse
            let nome = match self.sobre {
                Some(Alvo::Icone(i)) => self.lista.get(i).map(|m| m.nome.as_str()).filter(|n| !n.is_empty()),
                _ => None,
            };
            p.text(nome.unwrap_or("Programas minimizados"), rect(16.0, 10.0, w - 32.0, 26.0), letra(13.0, 600, c.texto));
            if self.lista.is_empty() {
                p.text(
                    "Nenhum programa por aqui agora.",
                    rect(16.0, 12.0 + TITULO, w - 32.0, CELULA),
                    letra(12.5, 400, c.sutil),
                );
            }
            for (a, r) in dispor(self.lista.len()) {
                let aceso = self.sobre == Some(a);
                if aceso {
                    p.fill(r.inset(2.0, 2.0), 10.0, c.ladrilho);
                }
                let linha = |glifo, texto: &str| {
                    p.icon(glifo, rect(r.x + 8.0, r.y, 20.0, r.h), 14.0, c.texto);
                    p.text(texto, rect(r.x + 36.0, r.y, r.w - 44.0, r.h), letra(12.5, 400, c.texto));
                };
                match a {
                    Alvo::Icone(i) => {
                        let q = r.center(22.0, 22.0);
                        match self.imagens.get(&self.lista[i].chave()).and_then(|b| b.as_ref()) {
                            Some(b) => p.image_fit(b, q, 1.0),
                            None => p.icon('\u{E737}', q, 16.0, c.sutil),
                        }
                    }
                    Alvo::Remover => {
                        p.fill(rect(16.0, r.y - 5.0, w - 32.0, 1.0), 0.0, c.texto.alpha(0.12));
                        linha('\u{E88E}', "Remover pendrive ou HD com segurança");
                    }
                    Alvo::Dispositivos => linha('\u{E772}', "Bluetooth e dispositivos"),
                }
            }
        })
    }
}
impl Drop for Painel {
    fn drop(&mut self) {
        recepcao::acompanhar(false);
    }
}
