//! O menu Iniciar próprio: os apps fixados, a lista completa, busca, pastas e desligar, com a cara de cada estilo.
//! A janela só existe enquanto ele está aberto.
use crate::apps::{self, Guardados};
use crate::barra::{escolher, M_BLOQUEAR, M_DESLIGAR, M_REINICIAR, M_SUSPENDER};
use crate::evento::{enviar, Evento, NoQuadro};
use crate::janelas::{menu, mouse, tela_em, win_mais, Item, Tela};
use crate::quadro::{com_letra, Quadro, Qual};
use crate::tarefas::relevo;
use crate::{desinstalar, midia, util};
use nucleo::config::Config;
use nucleo::dock::{igual, nome_para_fixar, Dados, ItemDock};
use nucleo::estilo;
use nucleo::iniciar::*;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, Layer, Painter, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows_numerics::Vector3;

const FORA: usize = 1;
const PINTAR: usize = 2;
/// Tamanho dos ícones pedidos, em pixels.
pub const ICONE: u32 = 48;
/// Na ordem de nucleo::iniciar::PASTAS.
const GLIFOS: [char; 7] = ['\u{E8A5}', '\u{E8B9}', '\u{E8D6}', '\u{E896}', '\u{E7F4}', '\u{E9F5}', '\u{E713}'];

/// O que aparece no painel ao lado dos apps.
#[derive(Clone)]
pub struct Tocando {
    titulo: String,
    artista: String,
    tocando: bool,
    capa: Option<Rc<Bitmap>>,
}
impl Tocando {
    pub fn de(d: &crate::desenho::Dados, ha: bool) -> Option<Tocando> {
        (ha && !d.titulo.is_empty()).then(|| Tocando {
            titulo: d.titulo.clone(),
            artista: d.artista.clone(),
            tocando: d.tocando,
            capa: d.capa.clone(),
        })
    }
}
pub struct Menu {
    /// A música, e quanto o menu alargou para ela caber: com ele aberto, a largura não muda.
    musica: Option<Tocando>,
    lado: f32,
    /// As cores do vidro estão à mostra no lugar do título.
    cores: bool,
    q: Quadro,
    gfx: Rc<Gfx>,
    v: Visual,
    k: f32,
    tamanho: (f32, f32),
    claro: bool,
    dados: Dados,
    busca: String,
    todos: bool,
    lista: Vec<App>,
    rolagem: usize,
    /// Escolhido pelo teclado.
    marcado: Option<usize>,
    sobre: Option<Alvo>,
    apertado: Option<Alvo>,
    fora: Fora,
    /// O "Windows" em pé do Retrô.
    _faixa: Option<Layer>,
}
/// Percebe o clique em outro lugar da tela, mesmo se o Windows não deu o teclado ao menu.
#[derive(Default)]
pub struct Fora {
    soltou: bool,
}
impl Fora {
    pub fn clicou(&mut self, q: &Quadro) -> bool {
        let apertado = [VK_LBUTTON, VK_RBUTTON].iter().any(|t| unsafe { GetAsyncKeyState(t.0 as i32) } < 0);
        if !apertado {
            self.soltou = true;
        }
        apertado && self.soltou && !q.contem(mouse())
    }
}
/// O desenho enquanto o ícone não chega. Uma conta não tem outro.
pub fn sem_icone(a: &App) -> char {
    apps::desenho(a).unwrap_or('\u{E737}')
}
fn forca(a: &App) -> f32 {
    if apps::desenho(a).is_some() {
        0.85
    } else {
        0.4 // só até a imagem chegar
    }
}
/// Uma letra digitada na busca. Devolve se mudou.
pub fn digitar(busca: &mut String, c: char) -> bool {
    match c {
        '\u{8}' => busca.pop().is_some(),
        '\u{7f}' => {
            // Ctrl + apagar: a palavra inteira
            let fica = busca.trim_end().rfind(' ').map_or(0, |i| i + 1);
            let mudou = fica < busca.len();
            busca.truncate(fica);
            mudou
        }
        c if c.is_control() => false,
        c if busca.chars().count() < 60 => {
            busca.push(c);
            true
        }
        _ => false,
    }
}

impl Menu {
    /// `lugar`: a posição escolhida, o botão Iniciar que está à vista e onde a ilha termina, em pixels. Só o menu da Ilha usa.
    #[allow(clippy::too_many_arguments)]
    pub fn novo(
        gfx: &Rc<Gfx>,
        tela: Tela,
        qual: estilo::Iniciar,
        v: Visual,
        claro: bool,
        dados: Dados,
        musica: Option<Tocando>,
        lugar: (&str, Option<[f32; 4]>, i32),
        g: &mut Guardados,
    ) -> Result<Menu> {
        let k = tela.escala;
        let meio = ((tela.area.0 + tela.area.2) / 2, (tela.area.1 + tela.area.3) / 2);
        let area = tela_em(meio).1;
        let (w, h) = tamanho(&v);
        let lado = if v.grade && musica.is_some() { LADO_DA_MUSICA } else { 0.0 };
        let h = h.min((area.3 - area.1) as f32 / k - 16.0);
        let px = |f: f32| (f * k).round() as i32;
        let ((x, y), desce) = if v.grade {
            canto(lugar.0, (px(w + lado), px(h)), area, lugar.1, lugar.2, px(12.0))
        } else if qual == estilo::Iniciar::Terminal {
            (((area.0 + area.2 - px(w)) / 2, area.3 - px(h) - px(12.0)), false)
        } else {
            ((area.0, area.3 - px(h)), false)
        };
        let q = Quadro::novo(gfx, Qual::Iniciar)?;
        q.colocar(x, y, px(w + lado), px(h))?;
        let faixa = if v.duas { None } else { Some(faixa_em_pe(gfx, &q, h, k)?) };
        let mut m = Menu {
            musica,
            lado,
            cores: false,
            q,
            gfx: gfx.clone(),
            v,
            k,
            tamanho: (w, h),
            claro,
            dados,
            busca: String::new(),
            todos: false,
            lista: vec![],
            rolagem: 0,
            marcado: None,
            sobre: None,
            apertado: None,
            fora: Fora::default(),
            _faixa: faixa,
        };
        m.preencher(g);
        m.pintar(g)?;
        if qual != estilo::Iniciar::Retro {
            fade(&m.q.raiz, Some(0.0), 1.0, Duration::from_millis(90), Duration::ZERO)?;
            go(
                &m.q.raiz,
                h!("Offset.Y"),
                Some(if desce { -18.0 } else { 18.0 } * k),
                0.0,
                Some(Spring::new(30.0, 1.0)),
                Duration::ZERO,
            )?;
        }
        m.q.mostrar(true);
        m.q.focar();
        m.q.alarme(FORA, 50);
        Ok(m)
    }
    pub fn musica(&mut self, m: Option<Tocando>, g: &mut Guardados) -> Result<()> {
        if self.lado == 0.0 {
            return Ok(());
        }
        self.musica = m;
        self.pintar(g)
    }
    /// A cor do vidro mudou com ele aberto.
    pub fn vestir(&mut self, v: Visual, g: &mut Guardados) -> Result<()> {
        self.v = v;
        self.pintar(g)
    }
    /// Tudo o que se clica.
    fn pecas(&self) -> Vec<(Alvo, Rect)> {
        let mut l = dispor(&self.v, self.tamanho, self.lista.len(), self.rolagem);
        if self.lado > 0.0 {
            l.extend(da_musica(self.tamanho));
        }
        if self.cores {
            l.extend(das_cores());
        }
        l
    }
    /// A cor embaixo do mouse, na faixa.
    fn escolher_cor(&self, x: i32, soltou: bool) {
        let r = das_cores()[1].1;
        let cor = matiz((x as f32 / self.k - r.x) / r.w).hex().to_uppercase();
        enviar(Evento::CorDoVidro(cor, soltou));
    }
    /// Os ícones que valem a pena guardar com o menu fechado.
    pub fn ficam(&self) -> Vec<String> {
        self.primeiros().iter().take(24).map(|a| a.imagem().to_string()).collect()
    }
    fn primeiros(&self) -> Vec<App> {
        self.dados
            .no_iniciar()
            .into_iter()
            .take(60)
            .map(|f| App {
                argumentos: f.argumentos,
                ..App::novo(f.nome, f.caminho)
            })
            .collect()
    }
    fn preencher(&mut self, g: &Guardados) {
        self.lista = if !self.busca.trim().is_empty() {
            g.achar(&g.apps, &self.busca)
        } else if self.todos {
            g.apps.clone()
        } else {
            let p = self.primeiros();
            if p.is_empty() {
                g.apps.iter().take(if self.v.grade { 18 } else { 12 }).cloned().collect()
            } else {
                p
            }
        };
        self.rolagem = 0;
        self.marcado = None;
    }
    /// A lista de programas chegou.
    pub fn chegaram(&mut self, g: &mut Guardados) -> Result<()> {
        let (rolagem, marcado) = (self.rolagem, self.marcado);
        let era = std::mem::take(&mut self.lista);
        self.preencher(g);
        // O escolhido pode ter mudado de lugar, e um clique no meio não pode cair em outro
        self.marcado = marcado.and_then(|i| apps::onde_foi(&era, i, &self.lista));
        self.apertado = self.apertado.filter(|a| match a {
            Alvo::App(i) => apps::onde_foi(&era, *i, &self.lista) == Some(*i),
            _ => true,
        });
        self.rolar_para(rolagem);
        self.pintar(g)
    }
    /// Um ícone chegou. Eles vêm em bando: pinta uma vez só.
    pub fn sujar(&self) {
        self.q.alarme(PINTAR, 30);
    }

    fn em(&self, x: i32, y: i32) -> Option<Alvo> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        self.pecas().into_iter().find(|a| a.1.contains(x, y)).map(|a| a.0)
    }
    fn rolar_para(&mut self, r: usize) {
        self.rolagem = rolar(&self.v, self.tamanho, self.lista.len(), r);
    }
    /// Devolve se é para fechar.
    pub fn tratar(&mut self, e: NoQuadro, g: &mut Guardados) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, _) if self.apertado == Some(Alvo::Matiz) => self.escolher_cor(x, false),
            NoQuadro::MouseMexeu(x, y) => {
                let s = self.em(x, y);
                if s != self.sobre {
                    (self.sobre, self.marcado) = (s, None);
                    self.pintar(g)?;
                }
            }
            NoQuadro::MouseSaiu => {
                if self.sobre.take().is_some() {
                    self.pintar(g)?;
                }
            }
            NoQuadro::Apertou(x, y) => {
                self.apertado = self.em(x, y);
                if self.apertado == Some(Alvo::Matiz) {
                    self.escolher_cor(x, false);
                }
            }
            NoQuadro::Soltou(x, y) => {
                let era = self.apertado.take();
                if era == Some(Alvo::Matiz) {
                    self.escolher_cor(x, true);
                    return Ok(false);
                }
                if let Some(a) = self.em(x, y).filter(|a| era == Some(*a)) {
                    return self.clicar(a, g);
                }
            }
            NoQuadro::Menu(x, y) => match self.em(x, y) {
                Some(Alvo::App(i)) => return self.menu_do_app(i, g),
                _ if self.v.grade => return Ok(self.menu_da_posicao()),
                _ => {}
            },
            NoQuadro::Roda(q) => {
                let passo = if self.v.grade { COLUNAS } else { 3 };
                let r = self.rolagem as i32 - q.signum() * passo as i32;
                self.rolar_para(r.max(0) as usize);
                let (x, y, ..) = self.q.lugar.get();
                let (mx, my) = mouse();
                self.sobre = self.em(mx - x, my - y);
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
            NoQuadro::Tecla(t) => return self.teclar(VIRTUAL_KEY(t), g),
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            NoQuadro::Alarme(PINTAR) => {
                self.q.desligar(PINTAR);
                self.pintar(g)?;
            }
            NoQuadro::Perdeu => return Ok(true),
            _ => {}
        }
        Ok(false)
    }
    fn teclar(&mut self, t: VIRTUAL_KEY, g: &mut Guardados) -> Result<bool> {
        let n = self.lista.len();
        match t {
            VK_ESCAPE => return Ok(true),
            VK_RETURN => {
                // Sem escolher nada, Enter abre o primeiro resultado da busca
                let primeiro = (!self.busca.trim().is_empty() && n > 0).then_some(0);
                if let Some(i) = self.marcado.or(primeiro) {
                    return Ok(self.abrir(i));
                }
            }
            VK_DOWN | VK_UP | VK_LEFT | VK_RIGHT if n > 0 && (self.v.grade || matches!(t, VK_DOWN | VK_UP)) => {
                let c = colunas(&self.v);
                let i = match (self.marcado, t) {
                    (None, VK_UP) => n - 1,
                    (None, _) => 0,
                    (Some(i), VK_DOWN) if i + c < n => i + c,
                    // Na grade para no fim; na lista dá a volta
                    (Some(_), VK_DOWN) => {
                        if c > 1 {
                            n - 1
                        } else {
                            0
                        }
                    }
                    (Some(i), VK_UP) if i >= c => i - c,
                    (Some(i), VK_UP) => {
                        if c > 1 {
                            i
                        } else {
                            n - 1
                        }
                    }
                    (Some(i), VK_RIGHT) => (i + 1).min(n - 1),
                    (Some(i), _) => i.saturating_sub(1),
                };
                (self.marcado, self.sobre) = (Some(i), None);
                let cabe = cabem(&self.v, self.tamanho);
                if i < self.rolagem {
                    self.rolar_para(i);
                } else if i >= self.rolagem + cabe {
                    self.rolar_para(i / c * c + c - cabe);
                }
                self.pintar(g)?;
            }
            _ => {}
        }
        Ok(false)
    }
    fn abrir(&self, i: usize) -> bool {
        apps::abrir(&self.lista[i], self.q.janela);
        true
    }
    fn clicar(&mut self, a: Alvo, g: &mut Guardados) -> Result<bool> {
        match a {
            Alvo::App(i) => return Ok(self.abrir(i)),
            Alvo::Todos => {
                self.todos = !self.todos;
                self.busca.clear();
                self.preencher(g);
                self.pintar(g)?;
                return Ok(false);
            }
            Alvo::Busca | Alvo::Matiz => return Ok(false),
            Alvo::Cores => {
                self.cores = !self.cores;
                self.pintar(g)?;
                return Ok(false);
            }
            Alvo::SemCor => {
                enviar(Evento::CorDoVidro(String::new(), true));
                return Ok(false);
            }
            Alvo::Musica(i) => {
                midia::pedir(match i {
                    0 => midia::Pedido::Anterior,
                    1 => midia::Pedido::TocarPausar,
                    _ => midia::Pedido::Proxima,
                });
                return Ok(false);
            }
            Alvo::Capa => enviar(Evento::Palco),
            Alvo::Pasta(i) => util::executar(PASTAS[i].1, "", false),
            Alvo::Executar => win_mais(b'R'),
            Alvo::Desligar => escolher(M_DESLIGAR),
            Alvo::Energia => {
                let mut itens = vec![];
                if self.v.grade {
                    itens.push(Item::Opcao(M_DESLIGAR, "Desligar...", true)); // nos outros é uma linha à parte
                }
                itens.extend([
                    Item::Opcao(M_REINICIAR, "Reiniciar...", true),
                    Item::Opcao(M_SUSPENDER, "Suspender", true),
                    Item::Opcao(M_BLOQUEAR, "Bloquear", true),
                    Item::Opcao(1000, "Sair da conta", true),
                ]);
                match menu(self.q.janela, mouse(), &itens, self.claro) {
                    0 => return Ok(false),
                    1000 => util::executar_escondido("shutdown.exe", "/l"),
                    n => escolher(n),
                }
            }
        }
        Ok(true)
    }
    /// Clique direito no vazio: onde o menu abre. Devolve se escolheu, para ele fechar e abrir já no lugar novo.
    fn menu_da_posicao(&self) -> bool {
        let cfg = crate::ler_config().unwrap_or_default();
        let um = |(i, p): (usize, &(&str, &str))| Item::Texto(i + 1, p.1.into(), p.0 == cfg.iniciar_posicao);
        let itens = [Item::Grupo("Onde este menu abre", POSICOES.iter().enumerate().map(um).collect())];
        match menu(self.q.janela, mouse(), &itens, self.claro) {
            0 => false,
            n => {
                util::mudar_json(|v| v["IniciarPosicao"] = POSICOES[n - 1].0.into());
                true
            }
        }
    }
    fn menu_do_app(&mut self, i: usize, g: &mut Guardados) -> Result<bool> {
        let a = self.lista[i].clone();
        if apps::resultado(&a).is_some() {
            return Ok(menu(self.q.janela, mouse(), &[Item::Opcao(1, "Copiar", true)], self.claro) == 1 && self.abrir(i));
        }
        let fixado = self.dados.fixados_soltos().iter().any(|f| igual(&f.caminho, &a.comando));
        if apps::desenho(&a).is_some() {
            return Ok(menu(self.q.janela, mouse(), &[Item::Opcao(1, "Abrir", true)], self.claro) == 1 && self.abrir(i));
        }
        let no_iniciar = self.dados.no_iniciar().iter().any(|f| igual(&f.caminho, &a.comando));
        let mut itens = vec![Item::Opcao(1, "Abrir", true), Item::Linha, Item::Chave(2, "Fixar no Iniciar", no_iniciar)];
        // Documentos e pastas soltos ficam só no Iniciar
        if !apps::e_arquivo(&a) || fixado {
            let estilo = Config::ler(&std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default());
            let estilo = estilo.map(|c| c.estilo_ativo).unwrap_or_default();
            if nucleo::dock::forma(&estilo, "").is_some() {
                itens.push(Item::Chave(4, "Fixar no dock", fixado));
            } else if estilo::barra(&estilo).is_some() {
                itens.push(Item::Chave(4, "Fixar na barra", fixado));
            }
        }
        if no_iniciar && i > 0 && self.busca.trim().is_empty() && !self.todos {
            itens.push(Item::Opcao(5, "Mover para o começo", true));
        }
        if a.comando.get(1..3) == Some(r":\") {
            itens.extend([Item::Linha, Item::Opcao(3, "Mostrar na pasta", true)]);
        }
        if desinstalar::pode_como_administrador(&a) {
            itens.insert(1, Item::Opcao(6, "Abrir como administrador", true));
        }
        if desinstalar::serve(&a) {
            // Alguns desinstaladores não perguntam nada: a certeza é aqui
            itens.extend([
                Item::Linha,
                Item::Grupo("Desinstalar", vec![Item::Texto(7, format!("Sim, desinstalar {}", a.nome), false)]),
            ]);
        }
        let item = ItemDock {
            nome: nome_para_fixar(&a.nome, &a.comando),
            caminho: a.comando.clone(),
            argumentos: a.argumentos.clone(),
            ..Default::default()
        };
        let mudou = match menu(self.q.janela, mouse(), &itens, self.claro) {
            1 => return Ok(self.abrir(i)),
            2 => util::mudar_config(|d| d.fixar_no_iniciar(item, !no_iniciar)),
            4 => util::mudar_config(|d| {
                d.separar_o_iniciar();
                d.desafixar(&item.caminho, None);
                if !fixado {
                    d.dock_fixados.push(item);
                }
            }),
            5 => util::mudar_config(|d| {
                d.fixar_no_iniciar(item.clone(), false);
                d.iniciar_fixados.insert(0, item);
            }),
            6 => {
                desinstalar::como_administrador(a);
                return Ok(true);
            }
            7 => {
                desinstalar::desinstalar(a);
                return Ok(true);
            }
            3 => {
                util::executar("explorer.exe", &format!("/select,\"{}\"", a.comando), false);
                return Ok(true);
            }
            _ => None,
        };
        // O menu continua aberto, já com a mudança: dá para fixar vários de uma vez
        if let Some(d) = mudou {
            self.dados = d;
            let rolagem = self.rolagem;
            if self.busca.trim().is_empty() && !self.todos {
                self.preencher(g);
                self.rolar_para(rolagem);
            }
            self.pintar(g)?;
        }
        Ok(false)
    }

    // ---------------------------------------------------------------- desenho

    fn pintar(&self, g: &mut Guardados) -> Result<()> {
        let pecas = self.pecas();
        com_letra(&self.gfx, self.v.fonte, || {
            self.q.camada.paint(self.tamanho.0 + self.lado, self.tamanho.1, self.k, |p| {
                self.fundo(p);
                for (a, r) in &pecas {
                    self.peca(p, *a, *r, g);
                }
                if self.lista.is_empty() {
                    let l = area_da_lista(&self.v, self.tamanho);
                    let t = if g.apps.is_empty() { "Lendo os programas..." } else { "Nada encontrado." };
                    p.text(
                        t,
                        rect(l.x + 10.0, l.y + 6.0, l.w - 20.0, 24.0),
                        self.letra(400, Align::Left, self.v.texto.alpha(0.6)),
                    );
                }
                self.barrinha(p);
            })
        })
    }
    fn letra(&self, weight: u16, align: Align, color: Color) -> TextStyle {
        TextStyle {
            size: self.v.letra,
            weight,
            align,
            color,
            wrap: false,
        }
    }
    fn fundo(&self, p: &mut Painter) {
        let (v, (w, h)) = (&self.v, self.tamanho);
        let tudo = rect(0.0, 0.0, w, h);
        if v.grade {
            return self.fundo_da_grade(p);
        }
        if !v.duas {
            relevo(p, tudo, false);
            return;
        }
        p.fill(tudo, v.raio, v.fundo);
        // A coluna da direita, com os cantos do mesmo raio só do lado de fora
        let x = w - LATERAL;
        if v.raio > 0.0 {
            p.fill(rect(x, 0.0, LATERAL, h), v.raio, v.lateral.alpha(1.0));
            p.fill(rect(x, 0.0, v.raio, h), 0.0, v.lateral.alpha(1.0));
        } else {
            p.fill(rect(x, 0.0, LATERAL, h), 0.0, v.lateral);
        }
        p.stroke(tudo, v.raio, 1.0, v.borda);
        let nome = std::env::var("USERNAME").unwrap_or_default();
        p.text(
            &nome,
            rect(x + 16.0, 14.0, LATERAL - 32.0, 26.0),
            TextStyle {
                size: 15.0,
                ..self.letra(600, Align::Left, v.texto_lateral)
            },
        );
        let risco = 52.0 + 5.0 * v.linha + 6.0;
        p.fill(rect(x + 14.0, risco, LATERAL - 28.0, 1.0), 0.0, v.texto_lateral.alpha(0.25));
    }
    fn fundo_da_grade(&self, p: &mut Painter) {
        let (v, (w, h)) = (&self.v, (self.tamanho.0 + self.lado, self.tamanho.1));
        p.fill(rect(0.0, 0.0, w, h), v.raio, v.fundo);
        // O rodapé tem a cor da lateral, com os mesmos cantos embaixo
        let r = rect(0.0, h - RODAPE, w, RODAPE);
        p.clip(r);
        p.fill(rect(0.0, h - RODAPE - 60.0, w, RODAPE + 60.0), v.raio, v.lateral);
        p.unclip();
        p.stroke(rect(0.0, 0.0, w, h), v.raio, 1.0, v.borda);
        // Na grade os nomes compridos não cabem: em cima se lê inteiro o que o Enter ou o clique vai abrir
        let deste = match self.sobre {
            Some(Alvo::App(i)) => self.lista.get(i),
            _ => self.lista.get(self.marcado.unwrap_or(0)),
        };
        let titulo = match (self.busca.trim().is_empty(), self.todos) {
            (false, _) => deste.map_or("Resultados", |a| a.nome.as_str()),
            (_, true) => "Todos os programas",
            _ => "Fixados",
        };
        let forte = |size| TextStyle {
            size,
            ..self.letra(600, Align::Left, v.texto)
        };
        if !self.cores {
            p.text(titulo, rect(30.0, 74.0, self.tamanho.0 - 190.0, 30.0), forte(14.0));
        }
        if self.lado > 0.0 {
            let (capa, embaixo) = {
                let r = da_musica(self.tamanho)[0].1;
                (r, r.bottom() + 12.0)
            };
            let (titulo, artista) = self.musica.as_ref().map_or(("Nada tocando", ""), |m| (&m.titulo, &m.artista));
            p.text(titulo, rect(capa.x, embaixo, capa.w, 20.0), forte(13.5));
            let fraco = TextStyle {
                size: 12.0,
                ..self.letra(400, Align::Left, v.texto.alpha(0.65))
            };
            p.text(artista, rect(capa.x, embaixo + 20.0, capa.w, 18.0), fraco);
        }
        let nome = std::env::var("USERNAME").unwrap_or_default();
        let c = rect(24.0, h - RODAPE + 13.0, 32.0, 32.0);
        p.fill(c, 16.0, v.realce.alpha(1.0));
        let letra = nome.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        p.text(
            &letra,
            c,
            TextStyle {
                align: Align::Center,
                color: Color::WHITE,
                ..forte(14.0)
            },
        );
        p.text(&nome, rect(66.0, h - RODAPE, 260.0, RODAPE), forte(13.0));
    }
    /// Uma peça do menu em grade.
    fn peca_da_grade(&self, p: &Painter, a: Alvo, r: Rect, aceso: bool, g: &mut Guardados) {
        let v = &self.v;
        match a {
            Alvo::App(i) => {
                let app = &self.lista[i];
                if aceso {
                    p.fill(r.inset(4.0, 3.0), 14.0, v.realce);
                }
                let q = rect(r.cx() - 20.0, r.y + 12.0, 40.0, 40.0);
                match g.icone(app.imagem(), crate::icones::para(40.0, self.k)) {
                    Some(b) => p.image_fit(&b, q, 1.0),
                    None => p.icon(sem_icone(app), q, 24.0, v.texto.alpha(forca(app))),
                }
                let estilo = TextStyle {
                    size: 12.0,
                    ..self.letra(400, Align::Center, v.texto)
                };
                p.text(&app.nome, rect(r.x + 8.0, r.y + 60.0, r.w - 16.0, 20.0), estilo);
            }
            Alvo::Todos => {
                p.fill(r, 15.0, if aceso { v.realce } else { v.texto.alpha(0.07) });
                let t = if self.todos { "‹  Fixados" } else { "Todos  ›" };
                p.text(t, r, self.letra(400, Align::Center, v.texto));
            }
            Alvo::Busca => {
                p.fill(r, 21.0, v.texto.alpha(0.07));
                p.stroke(r, 21.0, 1.0, v.texto.alpha(0.12));
                let estilo = TextStyle {
                    size: 14.0,
                    ..self.letra(400, Align::Left, v.texto)
                };
                campo_de_busca(p, rect(r.x + 8.0, r.y, r.w - 16.0, r.h), &self.busca, "Digite para procurar", estilo);
            }
            Alvo::Pasta(_) | Alvo::Energia => {
                if aceso {
                    p.fill(r, 12.0, v.realce);
                }
                let glifo = if let Alvo::Pasta(i) = a { GLIFOS[i] } else { '\u{E7E8}' };
                p.icon(glifo, r, 16.0, v.texto);
            }
            Alvo::Cores => {
                if aceso || self.cores {
                    p.fill(r, 12.0, v.realce);
                }
                // Uma rodinha com as cores
                for i in 0..12 {
                    let (de, cor) = (i as f32 / 12.0, matiz(i as f32 / 12.0));
                    p.arc(r.cx(), r.cy(), 7.0, 3.6, de, de + 0.09, cor);
                }
            }
            Alvo::Matiz => {
                let paradas: Vec<(f32, Color)> = (0..=12).map(|i| (i as f32 / 12.0, matiz(i as f32 / 12.0))).collect();
                p.fill_gradient(r, r.h / 2.0, &paradas, true);
            }
            Alvo::SemCor => {
                p.fill(r, r.h / 2.0, v.texto.alpha(if aceso { 0.2 } else { 0.1 }));
                p.icon('\u{E711}', r, 11.0, v.texto);
            }
            Alvo::Capa => {
                match self.musica.as_ref().and_then(|m| m.capa.as_ref()) {
                    Some(c) => p.image(c, r, 14.0, 1.0),
                    None => {
                        p.fill(r, 14.0, v.texto.alpha(0.07));
                        p.icon('\u{E8D6}', r, 46.0, v.texto.alpha(0.4));
                    }
                }
                if aceso {
                    p.fill(r, 14.0, Color::BLACK.alpha(0.38));
                    p.icon('\u{E740}', r, 24.0, Color::WHITE);
                }
            }
            Alvo::Musica(i) => {
                let toca = self.musica.as_ref().is_some_and(|m| m.tocando);
                if aceso || i == 1 {
                    p.fill(r, r.h / 2.0, if aceso { v.realce } else { v.texto.alpha(0.09) });
                }
                let glifo = match i {
                    0 => '\u{E892}',
                    1 if toca => '\u{E769}',
                    1 => '\u{E768}',
                    _ => '\u{E893}',
                };
                p.icon(glifo, r, if i == 1 { 17.0 } else { 15.0 }, v.texto);
            }
            Alvo::Executar | Alvo::Desligar => {}
        }
    }
    fn peca(&self, p: &Painter, a: Alvo, r: Rect, g: &mut Guardados) {
        let v = &self.v;
        let aceso = self.sobre == Some(a) || matches!((a, self.marcado), (Alvo::App(i), Some(m)) if i == m);
        if v.grade {
            return self.peca_da_grade(p, a, r, aceso, g);
        }
        let na_lateral = v.duas && r.x > self.tamanho.0 - LATERAL;
        let normal = if na_lateral { v.texto_lateral } else { v.texto };
        let cor = if aceso { v.texto_realce } else { normal };
        let faixa = r.inset(0.0, 1.0);
        if aceso && a != Alvo::Busca {
            p.fill(faixa, v.raio.min(5.0), v.realce);
        }
        let rotulo = |glifo: Option<char>, t: &str| {
            let x = if let Some(g) = glifo {
                p.icon(g, rect(r.x + 8.0, r.y, 18.0, r.h), 14.0, cor);
                34.0
            } else {
                10.0
            };
            p.text(t, rect(r.x + x, r.y, r.w - x - 6.0, r.h), self.letra(400, Align::Left, cor));
        };
        match a {
            Alvo::App(i) => {
                let app = &self.lista[i];
                let lado = if v.duas { 24.0 } else { 20.0 };
                let q = rect(r.x + 8.0, r.cy() - lado / 2.0, lado, lado);
                match g.icone(app.imagem(), ICONE) {
                    Some(b) => p.image_fit(&b, q, 1.0),
                    None => p.icon(sem_icone(app), q, 15.0, cor.alpha(forca(app))),
                }
                p.text(
                    &app.nome,
                    rect(q.right() + 10.0, r.y, r.right() - q.right() - 16.0, r.h),
                    self.letra(400, Align::Left, cor),
                );
            }
            Alvo::Todos => {
                let risco = if v.duas { v.borda.alpha(v.borda.a * 0.5) } else { rgb(0x808080) };
                p.fill(rect(r.x, r.y - 4.0, r.w, 1.0), 0.0, risco);
                let t = if self.todos { "‹  Voltar" } else { "Todos os programas  ›" };
                p.text(t, rect(r.x + 10.0, r.y, r.w - 16.0, r.h), self.letra(600, Align::Left, cor));
            }
            Alvo::Busca => {
                if v.duas {
                    p.fill(r, v.raio.min(8.0), v.texto.alpha(0.08));
                    p.stroke(r, v.raio.min(8.0), 1.0, v.texto.alpha(0.2));
                } else {
                    relevo(p, r, true);
                    p.fill(r.inset(2.0, 2.0), 0.0, Color::WHITE);
                }
                campo_de_busca(p, r, &self.busca, "Digite para procurar", self.letra(400, Align::Left, v.texto));
            }
            Alvo::Pasta(i) => {
                rotulo(Some(GLIFOS[i]), PASTAS[i].0);
            }
            Alvo::Executar => rotulo(Some('\u{E756}'), "Executar..."),
            Alvo::Desligar => rotulo(Some('\u{E7E8}'), "Desligar"),
            Alvo::Energia => p.icon('\u{E76C}', r, 11.0, cor),
            Alvo::Cores | Alvo::Matiz | Alvo::SemCor | Alvo::Musica(_) | Alvo::Capa => {} // só no menu da Ilha
        }
    }
    /// Onde a lista está, quando ela não cabe inteira.
    fn barrinha(&self, p: &Painter) {
        let (n, cabe) = (self.lista.len(), cabem(&self.v, self.tamanho));
        if n <= cabe {
            return;
        }
        let l = area_da_lista(&self.v, self.tamanho);
        let h = (l.h * cabe as f32 / n as f32).max(24.0);
        let ultima = rolar(&self.v, self.tamanho, n, n).max(1);
        let y = l.y + (l.h - h) * self.rolagem as f32 / ultima as f32;
        let x = if self.v.grade { l.right() + 8.0 } else { l.right() - 3.0 };
        p.fill(rect(x, y, 3.0, h), 1.5, self.v.texto.alpha(0.35));
    }
}
pub fn campo_de_busca(p: &Painter, r: Rect, texto: &str, dica: &str, estilo: TextStyle) {
    p.icon('\u{E721}', rect(r.x + 6.0, r.y, 22.0, r.h), estilo.size, estilo.color.alpha(0.6));
    let d = rect(r.x + 32.0, r.y, r.w - 42.0, r.h);
    if texto.is_empty() {
        p.text(
            dica,
            d.offset(4.0, 0.0),
            TextStyle {
                color: estilo.color.alpha(0.5),
                ..estilo
            },
        );
        p.fill(rect(d.x, r.cy() - estilo.size * 0.6, 1.0, estilo.size * 1.2), 0.0, estilo.color);
        return;
    }
    // Mostra sempre o fim do que foi digitado
    let mut t = texto;
    while p.measure(t, estilo.size, estilo.weight) > d.w - 4.0 {
        let mut c = t.chars();
        c.next();
        t = c.as_str();
    }
    p.text(t, d, estilo);
    let fim = p.measure(t, estilo.size, estilo.weight);
    p.fill(rect(d.x + fim + 1.5, r.cy() - estilo.size * 0.6, 1.0, estilo.size * 1.2), 0.0, estilo.color);
}
/// A faixa azul do menu dos anos 90. O texto é pintado deitado e o compositor o põe em pé.
fn faixa_em_pe(gfx: &Rc<Gfx>, q: &Quadro, altura: f32, k: f32) -> Result<Layer> {
    let (comprido, fino) = (altura - 6.0, FAIXA_RETRO - 2.0);
    let f = gfx.layer()?;
    com_letra(gfx, Some("Tahoma"), || {
        f.paint(comprido, fino, k, |p| {
            p.fill_gradient(rect(0.0, 0.0, comprido, fino), 0.0, &[(0.0, rgb(0x000080)), (1.0, rgb(0x1084D0))], true);
            let estilo = TextStyle {
                size: 15.0,
                weight: 700,
                align: Align::Left,
                color: Color::WHITE,
                wrap: false,
            };
            p.text("Windows", rect(10.0, 0.0, 200.0, fino), estilo);
        })
    })?;
    f.visual.SetRotationAngleInDegrees(-90.0)?;
    f.visual.SetOffset(Vector3 {
        X: (3.0 * k).round(),
        Y: ((altura - 3.0) * k).round(),
        Z: 0.0,
    })?;
    q.raiz.Children()?.InsertAtTop(&f.visual)?;
    Ok(f)
}

/// O que está aberto: o menu ou a tela cheia de programas.
pub enum Aberto {
    Menu(Box<Menu>),
    Tela(Box<crate::lancador::Lancador>),
}
impl Aberto {
    /// Começa a sumir. Quem chamou guarda por um instante e depois solta.
    pub fn despedir(&self) -> Result<()> {
        match self {
            Aberto::Menu(m) => m.q.despedir(12.0 * m.k),
            Aberto::Tela(t) => t.despedir(),
        }
    }
    pub fn tratar(&mut self, e: NoQuadro, g: &mut Guardados) -> Result<bool> {
        match self {
            Aberto::Menu(m) => m.tratar(e, g),
            Aberto::Tela(t) => t.tratar(e, g),
        }
    }
    pub fn chegaram(&mut self, g: &mut Guardados) -> Result<()> {
        match self {
            Aberto::Menu(m) => m.chegaram(g),
            Aberto::Tela(t) => t.chegaram(g),
        }
    }
    /// A tela cheia de programas não mostra a música nem muda de cor.
    pub fn musica(&mut self, t: Option<Tocando>, g: &mut Guardados) -> Result<()> {
        match self {
            Aberto::Menu(m) => m.musica(t, g),
            Aberto::Tela(_) => Ok(()),
        }
    }
    pub fn vestir(&mut self, v: Visual, g: &mut Guardados) -> Result<()> {
        match self {
            Aberto::Menu(m) => m.vestir(v, g),
            Aberto::Tela(_) => Ok(()),
        }
    }
    pub fn sujar(&self) {
        match self {
            Aberto::Menu(m) => m.sujar(),
            Aberto::Tela(t) => t.sujar(),
        }
    }
    pub fn ficam(&self) -> Vec<String> {
        match self {
            Aberto::Menu(m) => m.ficam(),
            Aberto::Tela(t) => t.ficam(),
        }
    }
}
