//! As barras de tarefas dos estilos Retrô, Windows 7, XP, 8, 10, Ilhas, ChromeOS, Terminal e Console, no lugar da do
//! Windows.
use crate::abertas::{self, Janela};
use crate::desempenho::Medidor;
use crate::evento::{enviar, Evento, NoQuadro, Shell};
use crate::janelas::{menu, mouse, win_mais, Item, Tela};
use crate::quadro::{argb, com_letra, Quadro, Qual};
use crate::recentes::Extras;
use crate::reserva::{self, Borda, SemBarraDeTarefas};
use crate::util::{self, Comando};
use crate::{icones, leitor, levar, midia, programas};
use nucleo::dock::{igual, CoresDoDock, Dados, ItemDock};
use nucleo::estilo::Barra;
use nucleo::rede::Rede;
use nucleo::tarefas::{dispor, dispor_nova, folhas, visual, Degrade, Peca, Visual};
use nucleo::widgets::{quadro, Clima, Figura, Leituras};
use smooth_compose::glass::{Backdrop, Glass, GlassStyle, Shape};
use smooth_compose::{Align, Bitmap, Gfx, Painter, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::{rect, Rect};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_LEFT, VK_RETURN, VK_RIGHT};

const RELOGIO: usize = 1;
const JANELAS: usize = 2;
const CONFERIR: usize = 3;
const MEDIR: usize = 4;
/// Quantos jogos entram na fileira do Console, antes dos programas.
const JOGOS: usize = 8;

#[derive(Clone, PartialEq)]
struct Botao {
    nome: String,
    /// O que abre com um clique, e o que identifica o app.
    caminho: String,
    argumentos: String,
    icone: String,
    fixado: bool,
    janelas: Vec<isize>,
}
pub struct Tarefas {
    q: Quadro,
    gfx: Rc<Gfx>,
    tela: Tela,
    qual: Barra,
    v: Visual,
    sem_barra: SemBarraDeTarefas,
    largura: f32,
    dados: Dados,
    janelas: Vec<Janela>,
    botoes: Vec<Botao>,
    pecas: Vec<(Peca, Rect)>,
    icones: HashMap<String, Option<Rc<Bitmap>>>,
    frente: isize,
    chamando: HashSet<isize>,
    sobre: Option<(Peca, bool)>,
    hora: (String, String),
    mudo: bool,
    rede: Rede,
    fechou_lista: Option<(String, Instant)>,
    claro: bool,
    marcada: bool,
    cores: CoresDoDock,
    transparente: bool,
    /// O vidro das barras que têm: um para cada ilha, ou um só.
    vidros: Vec<Glass>,
    /// Só onde aparece: quem mede, o processador e a memória em %.
    medidor: Option<Medidor>,
    uso: (u32, u32),
    /// O desenho do tempo e os graus.
    clima: Option<(String, String)>,
    /// O que está tocando, e se está mesmo tocando.
    musica: Option<(String, bool)>,
    capa: Option<Rc<Bitmap>>,
    /// O maior da fileira do Console.
    escolhido: usize,
    /// A cor do papel de parede, para a barra do Windows 8.
    papel: Option<Color>,
    usuario: String,
}

fn letra(size: f32, weight: u16, align: Align, color: Color) -> TextStyle {
    TextStyle {
        size,
        weight,
        align,
        color,
        wrap: false,
    }
}
fn encher(p: &Painter, r: Rect, raio: f32, d: Degrade) {
    let [a, b, c] = d.map(argb);
    if a == b && b == c {
        p.fill(r, raio, a);
    } else {
        p.fill_gradient(r, raio, &[(0.0, a), (0.5, b), (1.0, c)], false);
    }
}
/// O relevo dos anos 90: claro em cima e à esquerda, escuro embaixo e à direita; afundado, o contrário.
pub fn relevo(p: &Painter, r: Rect, afundado: bool) {
    let (claro, escuro) = (Color::WHITE, rgb(0x0A0A0A));
    let (fora, dentro) = if afundado { (escuro, rgb(0x808080)) } else { (claro, rgb(0xDFDFDF)) };
    let (fora2, dentro2) = if afundado { (claro, rgb(0xDFDFDF)) } else { (escuro, rgb(0x808080)) };
    p.fill(r, 0.0, rgb(0xC0C0C0));
    for (r, a, b) in [(r, fora, fora2), (r.inset(1.0, 1.0), dentro, dentro2)] {
        p.fill(rect(r.x, r.y, r.w, 1.0), 0.0, a);
        p.fill(rect(r.x, r.y, 1.0, r.h), 0.0, a);
        p.fill(rect(r.x, r.bottom() - 1.0, r.w, 1.0), 0.0, b);
        p.fill(rect(r.right() - 1.0, r.y, 1.0, r.h), 0.0, b);
    }
}
/// Quatro quadradinhos, um desenho nosso.
fn janelinha(p: &Painter, (cx, cy): (f32, f32), lado: f32, vao: f32, cores: [Color; 4]) {
    let q = (lado - vao) / 2.0;
    for (i, c) in cores.into_iter().enumerate() {
        let (x, y) = ((i % 2) as f32 * (q + vao), (i / 2) as f32 * (q + vao));
        p.fill(rect(cx - lado / 2.0 + x, cy - lado / 2.0 + y, q, q), 0.5, c);
    }
}

impl Tarefas {
    pub fn nova(gfx: &Rc<Gfx>, tela: Tela, qual: Barra, dados: Dados, claro: bool, cores: CoresDoDock, transparente: bool) -> Result<Tarefas> {
        let mede = matches!(qual, Barra::Ilhas | Barra::Terminal);
        let mut t = Tarefas {
            q: Quadro::novo(gfx, Qual::Tarefas)?,
            gfx: gfx.clone(),
            tela,
            qual,
            v: visual(qual),
            sem_barra: SemBarraDeTarefas::nova(),
            largura: 0.0,
            dados,
            janelas: abertas::listar(),
            botoes: vec![],
            pecas: vec![],
            icones: HashMap::new(),
            frente: abertas::da_frente(),
            chamando: HashSet::new(),
            sobre: None,
            hora: Default::default(),
            mudo: false,
            rede: Rede::default(),
            fechou_lista: None,
            claro,
            marcada: false,
            cores,
            transparente,
            vidros: vec![],
            medidor: mede.then(Medidor::simples),
            uso: (0, 0),
            clima: None,
            musica: None,
            capa: None,
            escolhido: 0,
            papel: None,
            usuario: std::env::var("USERNAME").unwrap_or_default().to_lowercase(),
        };
        t.montar();
        t.registrar()?;
        t.relogio()?;
        t.mostrar(true);
        Ok(t)
    }
    pub fn serve(&self, gfx: &Gfx, tela: Tela, qual: Barra) -> bool {
        self.tela == tela && self.qual == qual && self.q.serve(gfx)
    }
    pub fn configurar(&mut self, dados: Dados, claro: bool, cores: CoresDoDock, transparente: bool) -> Result<()> {
        self.claro = claro;
        let vestida = (self.cores, self.transparente) == (cores, transparente);
        (self.cores, self.transparente) = (cores, transparente);
        if !vestida {
            self.vestir()?;
        }
        if self.dados != dados {
            self.dados = dados;
            self.montar();
            self.relogio()?; // a cidade pode ser outra
            return self.pintar();
        }
        if vestida {
            return Ok(());
        }
        self.pintar()
    }
    /// O tempo chegou, do mesmo lugar que o widget do dock.
    pub fn clima(&mut self, c: Clima) -> Result<()> {
        if self.qual != Barra::Ilhas {
            return Ok(());
        }
        let novo = matches!(c, Clima::Pronto { .. }).then(|| {
            let q = quadro("clima", "P", &Leituras { clima: c, ..Default::default() });
            let desenho = if let Figura::Texto(l) = q.figura { l.texto } else { String::new() };
            (desenho, q.linhas.into_iter().next().map(|l| l.texto).unwrap_or_default())
        });
        if novo.is_some() && self.clima != novo {
            self.clima = novo;
            return self.pintar();
        }
        Ok(())
    }
    pub fn musica(&mut self, m: Option<(String, bool)>, capa: Option<Rc<Bitmap>>) -> Result<()> {
        let mesma = match (&self.capa, &capa) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if self.musica == m && mesma {
            return Ok(());
        }
        (self.musica, self.capa) = (m, capa);
        if self.qual == Barra::Ilhas {
            self.pintar()
        } else {
            Ok(())
        }
    }
    pub fn papel(&mut self, cor: Option<Color>) -> Result<()> {
        // Escura o bastante para o texto branco
        let cor = cor.map(|c| (0..12).fold(c, |c, _| if c.luminance() > 0.16 { c.mix(Color::BLACK, 0.12) } else { c }));
        if self.papel != cor {
            self.papel = cor;
            if self.qual == Barra::Oito {
                return self.pintar();
            }
        }
        Ok(())
    }
    fn mediu(&mut self) -> Result<()> {
        let Some(m) = &mut self.medidor else { return Ok(()) };
        let u = m.medir();
        let por = |v: Option<f32>| v.unwrap_or(0.0).round() as u32;
        let uso = (por(u.cpu), por(u.memoria));
        if self.uso != uso {
            self.uso = uso;
            return self.pintar();
        }
        Ok(())
    }

    // ---------------------------------------------------------------- vidro

    fn vestir(&self) -> Result<()> {
        if self.vidros.is_empty() {
            return Ok(());
        }
        let c = &self.cores;
        let mut p = Palette::new(!c.claro, c.destaque, 0.5);
        p.tint = (c.fundo, c.fundo);
        p.solid = c.fundo.alpha(1.0);
        p.rim = if self.qual == Barra::Ilhas { c.borda } else { c.borda.alpha(0.0) };
        let fundo = if self.transparente { Backdrop::Live } else { Backdrop::Solid };
        let estilo = GlassStyle::new(&self.gfx, fundo, self.tela.escala, if c.claro { 0.35 } else { 0.55 })?;
        self.vidros.iter().try_for_each(|v| v.style(&estilo, &p))
    }
    /// Um vidro em cada lugar, por trás do desenho. Os que mudaram de tamanho crescem até ele.
    fn vidrar(&mut self, lugares: &[Rect], raio: f32) -> Result<()> {
        let k = self.tela.escala;
        let filhas = self.q.raiz.Children()?;
        while self.vidros.len() > lugares.len() {
            if let Some(v) = self.vidros.pop() {
                filhas.Remove(&v.root)?;
            }
        }
        let antes = self.vidros.len();
        for (i, r) in lugares.iter().enumerate() {
            let r = r.scale(k);
            let forma = Shape {
                rect: rect(r.x.round(), r.y.round(), r.w.round(), r.h.round()),
                radius: raio * k,
            };
            if i >= antes {
                let v = Glass::new(&self.gfx, (1.0, 1.0))?;
                v.resize_overlay(self.largura * k, self.v.altura * k)?;
                v.move_to(forma, None)?;
                filhas.InsertAtBottom(&v.root)?;
                v.show()?;
                self.vidros.push(v);
            } else {
                let ja = self.vidros[i].target();
                if ja.rect == forma.rect && ja.radius == forma.radius {
                    continue;
                }
                self.vidros[i].resize_overlay(self.largura * k, self.v.altura * k)?;
                self.vidros[i].move_to(forma, Some(Spring::new(30.0, 1.0)))?;
            }
        }
        if self.vidros.len() > antes {
            self.vestir()?;
        }
        Ok(())
    }
    fn registrar(&mut self) -> Result<()> {
        reserva::registrar(self.q.janela);
        self.posicionar()
    }
    fn posicionar(&mut self) -> Result<()> {
        let altura = (self.v.altura * self.tela.escala).round() as i32;
        let borda = if self.qual.em_cima() { Borda::Topo } else { Borda::Embaixo };
        let (l, t, r, b) = reserva::posicionar(self.q.janela, borda, self.tela.area, altura);
        self.q.colocar(l, if self.qual.em_cima() { t } else { b - altura }, r - l, altura)?;
        let largura = (r - l) as f32 / self.tela.escala;
        if largura != self.largura {
            self.largura = largura;
            return self.pintar();
        }
        Ok(())
    }
    /// Some em tela cheia.
    pub fn mostrar(&self, sim: bool) {
        self.q.mostrar(sim);
        // Só mede enquanto alguém pode ver
        match sim && self.medidor.is_some() {
            true => self.q.alarme(MEDIR, 2000),
            false => self.q.desligar(MEDIR),
        }
    }
    pub fn esconder_a_do_windows(&self) {
        self.sem_barra.esconder();
    }
    pub fn mudo(&mut self, mudo: bool) -> Result<()> {
        if std::mem::replace(&mut self.mudo, mudo) != mudo {
            return self.pintar();
        }
        Ok(())
    }
    pub fn rede(&mut self, r: &Rede) -> Result<()> {
        if self.rede != *r {
            self.rede = r.clone();
            return self.pintar();
        }
        Ok(())
    }
    /// Onde fica o botão da janela, em pixels da tela: (x, y, largura, altura).
    pub fn lugar_da_janela(&self, h: isize) -> Option<[f32; 4]> {
        let i = self.botoes.iter().position(|b| b.janelas.contains(&h))?;
        let r = self.pecas.iter().find(|p| p.0 == Peca::Botao(i))?.1.scale(self.tela.escala);
        let (x, y, ..) = self.q.lugar.get();
        Some([x as f32 + r.x, y as f32 + r.y, r.w, r.h])
    }

    fn relogio(&mut self) -> Result<()> {
        let t = unsafe { GetLocalTime() };
        let falta = 60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32).min(59_999);
        self.q.alarme(RELOGIO, falta + 30);
        if self.rede.wifi && self.q.visivel() {
            crate::vigias::reler_rede();
        }
        match self.qual {
            Barra::Ilhas => self.clima(leitor::ceu(&self.dados.widget_cidade).0)?,
            Barra::Oito => midia::olhar_papel(),
            _ => {}
        }
        let hora = (format!("{:02}:{:02}", t.wHour, t.wMinute), format!("{:02}/{:02}/{}", t.wDay, t.wMonth, t.wYear));
        if self.hora != hora {
            self.hora = hora;
            return self.pintar();
        }
        Ok(())
    }

    // ---------------------------------------------------------------- botões

    fn montar(&mut self) {
        self.botoes = match self.qual {
            Barra::Retro => self.um_por_janela(),
            Barra::Console => self.com_jogos(),
            _ => self.um_por_app(),
        };
        self.escolhido = self.escolhido.min(self.botoes.len().saturating_sub(1));
    }
    fn um_por_janela(&self) -> Vec<Botao> {
        let mut l: Vec<&Janela> = self.janelas.iter().collect();
        l.sort_by_key(|j| j.h); // a ordem do Windows muda a cada clique
        let botao = |j: &Janela| Botao {
            nome: j.titulo.clone(),
            caminho: j.caminho.clone(),
            argumentos: String::new(),
            icone: j.icone.clone(),
            fixado: false,
            janelas: vec![j.h],
        };
        l.into_iter().map(botao).collect()
    }
    /// Os jogos já vistos primeiro, do mais recente ao mais antigo, e depois os programas.
    fn com_jogos(&self) -> Vec<Botao> {
        let mut apps = self.um_por_app();
        let texto = std::fs::read_to_string(util::pasta().join("jogos.json")).unwrap_or_default();
        let mut l: Vec<Botao> = vec![];
        for j in nucleo::jogos::Jogos::ler(&texto).0.into_iter().take(JOGOS) {
            match apps.iter().position(|a| igual(&a.caminho, &j.caminho)) {
                Some(i) => l.push(apps.remove(i)),
                None if std::path::Path::new(&j.caminho).is_file() => l.push(Botao {
                    nome: programas::sem_extensao(&j.nome).to_string(),
                    icone: j.caminho.clone(),
                    caminho: j.caminho,
                    argumentos: String::new(),
                    fixado: false,
                    janelas: vec![],
                }),
                None => {}
            }
        }
        l.extend(apps);
        l
    }
    fn um_por_app(&self) -> Vec<Botao> {
        let mut l: Vec<Botao> = vec![];
        for f in self.dados.fixados_soltos().into_iter().filter(|f| f.glifo.is_empty() && !f.caminho.is_empty()) {
            l.push(Botao {
                nome: f.nome.clone(),
                caminho: f.caminho.clone(),
                argumentos: f.argumentos.clone(),
                icone: f.caminho.clone(),
                fixado: true,
                janelas: vec![],
            });
        }
        let mut janelas: Vec<&Janela> = self.janelas.iter().collect();
        janelas.sort_by_key(|j| j.h);
        for j in janelas {
            // Os da Loja rodam todos no mesmo programa: quem os separa é o endereço do app
            let sem_endereco = j.icone.starts_with(icones::DA_JANELA);
            let id = if j.da_loja() && !sem_endereco { &j.icone } else { &j.caminho };
            let sozinho = j.da_loja() && sem_endereco;
            match l.iter_mut().find(|b| !sozinho && igual(&b.caminho, id)) {
                Some(b) => b.janelas.push(j.h),
                None => l.push(Botao {
                    nome: if j.da_loja() { j.titulo.clone() } else { programas::nome_do_arquivo(id) },
                    caminho: id.clone(),
                    argumentos: String::new(),
                    icone: j.icone.clone(),
                    fixado: false,
                    janelas: vec![j.h],
                }),
            }
        }
        l
    }
    fn conferir_janelas(&mut self) -> Result<()> {
        self.sem_barra.esconder();
        self.janelas = abertas::listar();
        let (janelas, frente) = (&self.janelas, self.frente);
        self.chamando.retain(|h| *h != frente && janelas.iter().any(|j| j.h == *h));
        let antes = std::mem::take(&mut self.botoes);
        self.montar();
        if antes != self.botoes {
            return self.pintar();
        }
        Ok(())
    }
    pub fn shell(&mut self, s: Shell, h: isize) -> Result<()> {
        match s {
            Shell::Chamou if h != abertas::da_frente() => {
                if self.chamando.insert(h) {
                    self.pintar()?;
                }
            }
            Shell::Chamou => {}
            _ => {
                if !std::mem::replace(&mut self.marcada, true) {
                    self.q.alarme(JANELAS, 120); // junta os avisos que chegam em bando
                }
            }
        }
        Ok(())
    }
    /// Outra janela veio para a frente.
    pub fn trocou(&mut self, h: isize) -> Result<()> {
        if std::mem::replace(&mut self.frente, h) != h {
            self.chamando.remove(&h);
            return self.pintar();
        }
        Ok(())
    }
    pub fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        match self.icones.get_mut(caminho) {
            Some(i) if icones::melhor(imagem, i) => {
                *i = imagem.clone();
                self.pintar()
            }
            _ => Ok(()),
        }
    }

    // ---------------------------------------------------------------- mouse

    fn em(&self, x: i32, y: i32) -> Option<Peca> {
        let (x, y) = (x as f32 / self.tela.escala, y as f32 / self.tela.escala);
        // A borda da tela conta: dá para jogar o mouse até o fim e clicar
        let y = if self.qual.antiga() {
            y.clamp(4.0, self.v.altura - 5.0)
        } else {
            self.v.altura / 2.0
        };
        self.pecas.iter().find(|p| p.0 != Peca::Nome && p.1.contains(x.max(3.0), y)).map(|p| p.0)
    }
    fn destacar(&mut self, s: Option<(Peca, bool)>) -> Result<()> {
        if std::mem::replace(&mut self.sobre, s) != s {
            return self.pintar();
        }
        Ok(())
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<()> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                if let (Barra::Console, Some(Peca::Botao(i))) = (self.qual, self.em(x, y)) {
                    self.escolher(i)?;
                }
                let apertado = self.sobre.filter(|s| s.1).map(|s| s.0);
                self.destacar(self.em(x, y).map(|p| (p, apertado == Some(p))))?;
            }
            NoQuadro::MouseSaiu => {
                // Um botão puxado para fora da barra traz a janela dele
                if let Some((Peca::Botao(i), true)) = self.sobre {
                    let janelas = self.botoes.get(i).map(|b| b.janelas.clone()).unwrap_or_default();
                    if let Some(h) = abertas::minimizada_ou_primeira(janelas.into_iter()) {
                        levar::levar(levar::Puxada {
                            janela: h,
                            ao_lado: 0.5,
                            de: None,
                        });
                    }
                }
                self.destacar(None)?;
            }
            NoQuadro::Apertou(x, y) => self.destacar(self.em(x, y).map(|p| (p, true)))?,
            NoQuadro::Soltou(x, y) => {
                let era = self.sobre.filter(|s| s.1).map(|s| s.0);
                let agora = self.em(x, y);
                self.destacar(agora.map(|p| (p, false)))?;
                if let Some(p) = agora.filter(|p| era == Some(*p)) {
                    self.clicar(p);
                }
            }
            NoQuadro::Meio(x, y) => {
                if let Some(Peca::Botao(i)) = self.em(x, y) {
                    let b = &self.botoes[i];
                    util::executar(&b.caminho, &b.argumentos, false);
                }
            }
            NoQuadro::Menu(x, y) => match self.em(x, y) {
                Some(Peca::Botao(i)) => self.menu_do_app(i),
                _ => self.menu_da_barra(),
            },
            // Do controle de videogame
            NoQuadro::Tecla(t) if self.qual == Barra::Console => match VIRTUAL_KEY(t) {
                VK_LEFT => self.escolher(self.escolhido.saturating_sub(1))?,
                VK_RIGHT => self.escolher((self.escolhido + 1).min(self.botoes.len().saturating_sub(1)))?,
                VK_RETURN if self.escolhido < self.botoes.len() => self.clicar(Peca::Botao(self.escolhido)),
                _ => {}
            },
            NoQuadro::Alarme(MEDIR) => self.mediu()?,
            NoQuadro::Alarme(RELOGIO) | NoQuadro::Hora => self.relogio()?,
            NoQuadro::Alarme(id) => {
                self.q.desligar(id);
                if id == JANELAS {
                    self.marcada = false;
                    self.q.alarme(CONFERIR, 1200); // algumas janelas só ganham nome um pouco depois
                }
                self.conferir_janelas()?;
            }
            NoQuadro::Lugar => self.posicionar()?,
            NoQuadro::Registrar => {
                self.sem_barra.vigiar();
                self.registrar()?;
            }
            _ => {}
        }
        Ok(())
    }
    /// Outro da fileira do Console fica maior.
    fn escolher(&mut self, i: usize) -> Result<()> {
        if std::mem::replace(&mut self.escolhido, i) != i {
            return self.pintar();
        }
        Ok(())
    }
    fn clicar(&mut self, p: Peca) {
        match p {
            Peca::Iniciar => enviar(Evento::Iniciar),
            Peca::Jogos => util::pedir(Comando::Jogos),
            Peca::Bandeja => {
                if let Some(r) = self.pecas.iter().find(|q| q.0 == p).map(|q| q.1.scale(self.tela.escala)) {
                    let (x, y, ..) = self.q.lugar.get();
                    enviar(Evento::AbrirMinimizados([x as f32 + r.x, y as f32 + r.y, r.w, r.h]));
                }
            }
            Peca::Rede => util::executar(self.rede.onde_mexer(), "", false),
            Peca::Volume => win_mais(b'A'),
            // Onde as notificações têm o próprio botão, o relógio abre o calendário
            Peca::Relogio if self.qual == Barra::Dez || !self.qual.antiga() => util::pedir(Comando::Calendario),
            Peca::Relogio | Peca::Avisos => win_mais(b'N'),
            Peca::Sistema => util::executar("taskmgr.exe", "", false),
            Peca::Clima => util::pedir(Comando::Clima),
            Peca::Musica => midia::pedir(midia::Pedido::TocarPausar),
            Peca::Nome => {}
            Peca::Mostrar => win_mais(b'D'),
            Peca::Botao(i) => {
                let b = self.botoes[i].clone();
                match b.janelas.as_slice() {
                    [] => util::executar(&b.caminho, &b.argumentos, false),
                    [h] => abertas::alternar(*h),
                    varias => self.escolher_janela(&b, varias),
                }
            }
        }
    }
    fn escolher_janela(&mut self, b: &Botao, varias: &[isize]) {
        // O clique que fecha a lista também chega aqui; sem isto ela abriria de novo
        if self
            .fechou_lista
            .as_ref()
            .is_some_and(|f| f.0 == b.caminho && f.1.elapsed() < Duration::from_millis(300))
        {
            return;
        }
        let titulo = |h: isize| {
            let t = self.janelas.iter().find(|j| j.h == h).map(|j| j.titulo.as_str()).unwrap_or_default();
            t.chars().take(60).collect::<String>()
        };
        let mut itens: Vec<Item> = varias.iter().enumerate().map(|(i, h)| Item::Texto(i + 10, titulo(*h), *h == self.frente)).collect();
        itens.extend([Item::Linha, Item::Opcao(1, "Abrir nova janela", true)]);
        let escolha = menu(self.q.janela, mouse(), &itens, self.claro);
        self.fechou_lista = Some((b.caminho.clone(), Instant::now()));
        match escolha {
            0 => {}
            1 => util::executar(&b.caminho, &b.argumentos, false),
            n => abertas::ativar(varias[n - 10]),
        }
    }
    fn menu_da_barra(&self) {
        let mut itens = vec![
            Item::Chave(4, "Modo escuro", crate::tema::escuro()),
            Item::Opcao(1, "Jogos e desempenho", true),
            Item::Opcao(2, "Gerenciador de Tarefas", true),
            Item::Opcao(3, "Central de Personalização", true),
        ];
        itens.extend(crate::monitores::itens(false));
        match menu(self.q.janela, mouse(), &itens, self.claro) {
            1 => util::pedir(Comando::Jogos),
            2 => util::executar("taskmgr.exe", "", false),
            3 => util::pedir(Comando::Central),
            4 => enviar(Evento::ModoEscuro),
            n => drop(crate::monitores::escolher(n)),
        }
    }
    fn menu_do_app(&mut self, i: usize) {
        let b = self.botoes[i].clone();
        let aberto = !b.janelas.is_empty();
        let mut itens = vec![Item::Opcao(1, if aberto { "Abrir nova janela" } else { "Abrir" }, true)];
        if self.qual != Barra::Retro {
            itens.push(if b.fixado {
                Item::Opcao(2, "Desafixar da barra", true)
            } else {
                Item::Opcao(3, "Fixar na barra", true)
            });
        }
        if aberto {
            itens.extend([Item::Linha, Item::Opcao(4, "Fechar", true)]);
        }
        let extras = Extras::de(&b.caminho, b.janelas.first().copied().unwrap_or(0));
        extras.por(&mut itens);
        match menu(self.q.janela, mouse(), &itens, self.claro) {
            1 => util::executar(&b.caminho, &b.argumentos, false),
            // Quem percebe a mudança é o vigia da configuração, que também avisa o menu Iniciar
            2 => drop(util::mudar_config(|d| {
                d.desafixar(&b.caminho, Some(&b.argumentos));
            })),
            3 => drop(util::mudar_config(|d| {
                d.dock_fixados.push(ItemDock {
                    nome: b.nome.clone(),
                    caminho: b.caminho.clone(),
                    ..Default::default()
                });
            })),
            4 => b.janelas.iter().for_each(|h| abertas::fechar(*h)),
            n => extras.escolher(n),
        }
    }

    // ---------------------------------------------------------------- desenho

    fn pintar(&mut self) -> Result<()> {
        if self.largura <= 0.0 {
            return Ok(()); // ainda sem lugar na tela
        }
        // Os ícones que faltam chegam depois, por Evento::Icone
        let precisa = self.v.icone.max(if self.qual == Barra::Console { 56.0 } else { 0.0 }) * self.tela.escala;
        let tamanho = [16, 24, 32, 48, 64, 96].into_iter().find(|t| *t as f32 >= precisa).unwrap_or(128);
        for b in self.botoes.iter().filter(|_| self.qual != Barra::Terminal) {
            if !b.icone.is_empty() && !self.icones.contains_key(&b.icone) {
                self.icones.insert(b.icone.clone(), None);
                icones::pedir_com_janela(b.icone.clone(), tamanho, b.janelas.first().copied().unwrap_or(0));
            }
        }
        let fonte = match self.qual {
            Barra::Retro | Barra::Xp => Some("Tahoma"),
            Barra::Terminal => Some("Consolas"),
            _ => None,
        };
        let (mut pecas, mut fundos) = (vec![], vec![]);
        com_letra(&self.gfx, fonte, || {
            self.q.camada.paint(self.largura, self.v.altura, self.tela.escala, |p| {
                if !self.qual.antiga() {
                    let medir = |peca| self.medir(p, peca);
                    (pecas, fundos) = dispor_nova(self.qual, self.largura, self.botoes.len(), self.escolhido, &medir);
                    return self.pintar_nova(p, &pecas, &fundos);
                }
                let hora = p.measure(&self.hora.0, 12.0, 400);
                let hora = if self.v.altura >= 40.0 {
                    hora.max(p.measure(&self.hora.1, 12.0, 400))
                } else {
                    hora
                };
                pecas = dispor(self.qual, self.largura, self.botoes.len(), hora.ceil());
                self.pintar_fundo(p);
                // No Retrô, a caixa afundada vai da internet até o relógio
                if let Some((_, r)) = pecas.iter().find(|p| p.0 == Peca::Rede).filter(|_| self.qual == Barra::Retro) {
                    relevo(p, rect(r.x, r.y, self.largura - 2.0 - r.x, r.h), true);
                }
                // No XP, o canto do relógio é de um azul mais claro
                if let Some((_, r)) = pecas.iter().find(|p| p.0 == Peca::Bandeja).filter(|_| self.qual == Barra::Xp) {
                    let canto = rect(r.x - 4.0, 0.0, self.largura - r.x + 4.0, self.v.altura);
                    encher(p, canto, 0.0, [0xFF1BA0F2, 0xFF0F82DC, 0xFF0B66BC]);
                    p.fill(rect(canto.x, 0.0, 1.0, canto.h), 0.0, rgb(0x0A3F9A));
                }
                for (peca, r) in &pecas {
                    self.pintar_peca(p, *peca, *r);
                }
            })
        })?;
        self.pecas = pecas;
        let toda = [rect(0.0, 0.0, self.largura, self.v.altura)];
        match self.qual {
            Barra::Ilhas => self.vidrar(&fundos, 20.0),
            Barra::Prateleira | Barra::Sete => self.vidrar(&toda, 0.0),
            _ => Ok(()),
        }
    }
    fn pintar_fundo(&self, p: &Painter) {
        let (w, h) = (self.largura, self.v.altura);
        match self.papel.filter(|_| self.qual == Barra::Oito) {
            Some(c) => p.fill(rect(0.0, 0.0, w, h), 0.0, c),
            None => encher(p, rect(0.0, 0.0, w, h), 0.0, self.v.fundo),
        }
        if self.v.reflexo {
            p.fill_gradient(
                rect(0.0, 0.0, w, h / 2.0),
                0.0,
                &[(0.0, Color::WHITE.alpha(0.28)), (1.0, Color::WHITE.alpha(0.06))],
                false,
            );
        }
        if !matches!(self.qual, Barra::Dez | Barra::Oito) {
            p.fill(rect(0.0, 0.0, w, 1.0), 0.0, argb(self.v.borda));
        }
    }
    fn pintar_peca(&self, p: &Painter, peca: Peca, r: Rect) {
        let retro = self.qual == Barra::Retro;
        let sobre = self.sobre.is_some_and(|s| s.0 == peca);
        let apertado = self.sobre == Some((peca, true));
        let tinta = if retro { Color::BLACK } else { Color::WHITE };
        let luz = |r: Rect| {
            if sobre && !retro {
                p.fill(r, 0.0, Color::WHITE.alpha(if apertado { 0.24 } else { 0.14 }));
            }
        };
        match peca {
            Peca::Iniciar => self.pintar_iniciar(p, r, sobre, apertado),
            Peca::Botao(i) if retro => self.pintar_janela(p, &self.botoes[i], r, apertado),
            Peca::Botao(i) => self.pintar_app(p, &self.botoes[i], r, sobre),
            Peca::Jogos | Peca::Bandeja => {
                if retro {
                    relevo(p, r, apertado);
                }
                luz(r);
                if peca == Peca::Jogos {
                    p.icon('\u{E7FC}', r, 14.0, tinta);
                } else {
                    p.icon('\u{E70E}', r, 10.0, tinta);
                }
            }
            Peca::Volume => {
                luz(r);
                p.icon(if self.mudo { '\u{E74F}' } else { '\u{E767}' }, r, 13.0, tinta);
            }
            Peca::Rede => {
                luz(r);
                p.icon(self.rede.glifo(), r, 13.0, tinta);
            }
            Peca::Relogio => {
                luz(r);
                let estilo = letra(if retro { 11.5 } else { 12.0 }, 400, Align::Center, tinta);
                if self.v.altura >= 40.0 {
                    p.text(&self.hora.0, rect(r.x, r.y + 3.0, r.w, 17.0), estilo);
                    p.text(&self.hora.1, rect(r.x, r.y + 20.0, r.w, 17.0), estilo);
                } else {
                    p.text(&self.hora.0, r, estilo);
                }
            }
            Peca::Avisos => {
                luz(r);
                p.icon('\u{E91C}', r, 15.0, tinta);
            }
            Peca::Sistema | Peca::Clima | Peca::Musica | Peca::Nome => {}
            Peca::Mostrar => {
                luz(r);
                p.fill(rect(r.x, r.y + 4.0, 1.0, r.h - 8.0), 0.0, Color::WHITE.alpha(0.3));
            }
        }
    }
    fn pintar_iniciar(&self, p: &Painter, r: Rect, sobre: bool, apertado: bool) {
        match self.qual {
            Barra::Retro => {
                relevo(p, r, apertado);
                let d = if apertado { 1.0 } else { 0.0 };
                let cores = [0xD83B01, 0x107C10, 0x0078D4, 0xFFB900].map(rgb);
                janelinha(p, (r.x + 16.0 + d, r.cy() + d), 13.0, 1.5, cores);
                p.text("Iniciar", rect(r.x + 27.0 + d, r.y + d, r.w - 28.0, r.h), letra(12.0, 700, Align::Left, Color::BLACK));
            }
            Barra::Xp => {
                let verde = if apertado { [0xFF2E7D2E; 3] } else { [0xFF5CB85C, 0xFF3C9A3C, 0xFF2E7D2E] };
                encher(p, rect(r.x - 14.0, r.y, r.w + 14.0, r.h), 12.0, verde);
                if sobre && !apertado {
                    p.fill(rect(r.x - 14.0, r.y, r.w + 14.0, r.h), 12.0, Color::WHITE.alpha(0.14));
                }
                let cores = [0xF35325, 0x81BC06, 0x05A6F0, 0xFFBA08].map(rgb);
                janelinha(p, (r.x + 20.0, r.cy()), 16.0, 1.5, cores);
                p.text("Iniciar", rect(r.x + 34.0, r.y, r.w - 36.0, r.h - 1.0), letra(16.0, 700, Align::Left, Color::WHITE));
            }
            Barra::Sete => {
                let (x, y) = (r.cx(), r.cy());
                p.circle(x, y, 18.0, rgb(0x8FD0FF).alpha(if sobre { 0.55 } else { 0.18 }));
                let bola = rect(x - 16.5, y - 16.5, 33.0, 33.0);
                let brilho = if apertado { 0.0 } else { 0.25 };
                let cor = |c| rgb(c).mix(Color::WHITE, if sobre { brilho } else { 0.0 });
                p.fill_gradient(bola, 16.5, &[(0.0, cor(0xBDE6FF)), (0.5, cor(0x3D8FD6)), (1.0, cor(0x123E73))], false);
                janelinha(p, (x, y), 15.0, 1.5, [0xF35325, 0x81BC06, 0x05A6F0, 0xFFBA08].map(rgb));
                p.stroke(bola, 16.5, 1.0, Color::WHITE.alpha(0.45));
            }
            Barra::Dez | Barra::Oito => {
                if sobre {
                    p.fill(r, 0.0, Color::WHITE.alpha(if apertado { 0.24 } else { 0.14 }));
                }
                let cor = if sobre && self.qual == Barra::Dez { rgb(0x76B9ED) } else { Color::WHITE };
                janelinha(p, r.center_point(), 17.0, 1.5, [cor; 4]);
            }
            _ => {}
        }
    }
    fn imagem(&self, b: &Botao) -> Option<Rc<Bitmap>> {
        self.icones.get(&b.icone)?.clone()
    }
    fn pintar_janela(&self, p: &Painter, b: &Botao, r: Rect, apertado: bool) {
        let ativa = b.janelas.contains(&self.frente);
        relevo(p, r, ativa || apertado);
        if ativa {
            p.fill(r.inset(2.0, 2.0), 0.0, rgb(0xE4E4E4));
        } else if b.janelas.iter().any(|h| self.chamando.contains(h)) {
            p.fill(r.inset(2.0, 2.0), 0.0, rgb(0x000080));
        }
        let cor = if !ativa && b.janelas.iter().any(|h| self.chamando.contains(h)) {
            Color::WHITE
        } else {
            Color::BLACK
        };
        let d = if ativa || apertado { 1.0 } else { 0.0 };
        let q = rect(r.x + 5.0 + d, r.cy() - 8.0 + d, 16.0, 16.0);
        match self.imagem(b) {
            Some(i) => p.image_fit(&i, q, 1.0),
            None => p.icon('\u{E737}', q, 13.0, cor),
        }
        let peso = if ativa { 700 } else { 400 };
        p.text(&b.nome, rect(r.x + 25.0 + d, r.y + d, r.w - 30.0, r.h), letra(11.5, peso, Align::Left, cor));
    }
    fn pintar_app(&self, p: &Painter, b: &Botao, r: Rect, sobre: bool) {
        let v = &self.v;
        let aberto = !b.janelas.is_empty();
        let ativo = b.janelas.contains(&self.frente);
        let chama = b.janelas.iter().any(|h| self.chamando.contains(h));
        let r = if v.contorno > 0.0 { r.inset(0.0, 2.0) } else { r };
        let fundo = match (ativo, sobre, aberto) {
            (true, ..) => Some(v.ativo),
            (_, true, _) => Some(v.sobre),
            (_, _, true) => Some(v.aberto),
            _ => None,
        };
        // Mais de uma janela: aparecem outras folhas por trás
        let quantas = if v.risco == 0.0 { folhas(b.janelas.len()) } else { 0 };
        let folha = rect(r.x, r.y, r.w - 4.0 * quantas as f32, r.h);
        for i in (0..quantas).rev() {
            let q = rect(r.x, r.y, folha.w + 4.0 * (i + 1) as f32, r.h);
            encher(p, q, v.raio, v.aberto);
            if v.contorno > 0.0 {
                p.stroke(q, v.raio, 1.0, Color::BLACK.alpha(0.3));
                p.stroke(q.inset(1.0, 1.0), v.raio, 1.0, Color::WHITE.alpha(0.3));
            }
        }
        if let Some(f) = fundo {
            encher(p, folha, v.raio, f);
            if v.contorno > 0.0 && aberto {
                p.stroke(folha, v.raio, 1.0, Color::BLACK.alpha(0.35));
                p.stroke(folha.inset(1.0, 1.0), v.raio, 1.0, Color::WHITE.alpha(0.35));
            }
        }
        if chama {
            p.fill(folha, v.raio, rgb(0xF08A24).alpha(0.75));
        }
        if v.risco > 0.0 && aberto {
            let folga = if ativo || sobre { 0.0 } else { 4.0 };
            p.fill(rect(r.x + folga, r.bottom() - v.risco, r.w - folga * 2.0, v.risco), 0.0, argb(v.borda));
        }
        let q = folha.center(v.icone, v.icone);
        match self.imagem(b) {
            Some(i) => p.image_fit(&i, q, 1.0),
            None => p.icon('\u{E737}', q, v.icone * 0.75, Color::WHITE),
        }
    }
}
/// As barras novas: Ilhas, ChromeOS, Terminal e Console.
impl Tarefas {
    /// A largura de cada peça de texto. 0: agora ela não tem o que mostrar.
    fn medir(&self, p: &Painter, peca: Peca) -> f32 {
        let m = |t: &str, tamanho, peso| p.measure(t, tamanho, peso).ceil();
        match (self.qual, peca) {
            (Barra::Terminal, Peca::Nome) => 0.0,
            (Barra::Terminal, _) => m(&self.em_texto(peca), 13.0, 400),
            (Barra::Console, Peca::Nome) => self.botoes.get(self.escolhido).map_or(0.0, |b| m(&b.nome, 17.0, 600).max(90.0) + 4.0),
            (Barra::Console, Peca::Relogio) => m(&self.hora.0, 17.0, 600),
            (Barra::Ilhas, Peca::Sistema) => 22.0 + m("100%", 13.0, 600),
            (Barra::Ilhas, Peca::Clima) => self.clima.as_ref().map_or(0.0, |c| 24.0 + m(&c.1, 13.0, 600)),
            (Barra::Ilhas, Peca::Musica) => self.musica.as_ref().map_or(0.0, |t| 34.0 + m(&t.0, 13.0, 500).min(150.0) + 24.0),
            (Barra::Ilhas, Peca::Relogio) => m(&self.hora.0, 13.0, 600) + 6.0 + m(self.dia(), 12.0, 400),
            (_, Peca::Relogio) => m(&self.hora.0, 13.0, 500),
            _ => 0.0,
        }
    }
    /// "29/12"
    fn dia(&self) -> &str {
        self.hora.1.get(..5).unwrap_or_default()
    }
    /// Cada peça do Terminal é só texto.
    fn em_texto(&self, peca: Peca) -> String {
        match peca {
            Peca::Iniciar => format!("{}@pc:~$", self.usuario),
            Peca::Botao(i) => {
                let nome: String = self.botoes[i].nome.to_lowercase().chars().take(18).collect();
                let varias = if self.botoes[i].janelas.len() > 1 {
                    format!(":{}", self.botoes[i].janelas.len())
                } else {
                    String::new()
                };
                if self.botoes[i].janelas.is_empty() {
                    nome
                } else {
                    format!("[{nome}{varias}]")
                }
            }
            Peca::Sistema => {
                let cheios = (self.uso.0 as usize).div_ceil(20).min(5);
                format!("cpu {}{} {:>3}%  mem {:>3}%", "█".repeat(cheios), "░".repeat(5 - cheios), self.uso.0, self.uso.1)
            }
            Peca::Bandeja => "^".into(),
            Peca::Jogos => "jogos".into(),
            Peca::Rede => if self.rede.com_internet() { "net:ok" } else { "net:--" }.into(),
            Peca::Volume => if self.mudo { "som:--" } else { "som:ok" }.into(),
            Peca::Relogio => format!("{} {}", self.dia(), self.hora.0),
            _ => String::new(),
        }
    }
    fn pintar_nova(&self, p: &Painter, pecas: &[(Peca, Rect)], fundos: &[Rect]) {
        let toda = rect(0.0, 0.0, self.largura, self.v.altura);
        let c = &self.cores;
        match self.qual {
            Barra::Terminal => {
                p.fill(toda, 0.0, c.fundo);
                p.fill(rect(0.0, toda.h - 1.0, toda.w, 1.0), 0.0, c.destaque.alpha(0.45));
            }
            Barra::Console => {
                p.fill_gradient(toda, 0.0, &[(0.0, c.fundo.alpha(0.0)), (0.45, c.fundo.alpha(0.75)), (1.0, c.fundo)], false);
            }
            // A cápsula do canto
            Barra::Prateleira => fundos.iter().for_each(|r| p.fill(*r, r.h / 2.0, c.texto.alpha(0.09))),
            _ => {}
        }
        for (peca, r) in pecas {
            match self.qual {
                Barra::Terminal => self.pintar_texto(p, *peca, *r),
                Barra::Console => self.pintar_no_console(p, *peca, *r),
                _ => self.pintar_solta(p, *peca, *r),
            }
        }
    }
    fn pintar_texto(&self, p: &Painter, peca: Peca, r: Rect) {
        let verde = self.cores.destaque;
        let sobre = self.sobre.is_some_and(|s| s.0 == peca);
        let (mut fundo, mut cor) = (None, verde);
        if let Peca::Botao(i) = peca {
            let b = &self.botoes[i];
            if b.janelas.contains(&self.frente) {
                (fundo, cor) = (Some(verde), Color::BLACK);
            } else if b.janelas.iter().any(|h| self.chamando.contains(h)) {
                (fundo, cor) = (Some(rgb(0xFFB000)), Color::BLACK);
            } else if b.janelas.is_empty() {
                cor = verde.alpha(0.6);
            }
        }
        if sobre && fundo.is_none() {
            fundo = Some(verde.alpha(0.22));
        }
        if let Some(f) = fundo {
            p.fill(rect(r.x + 1.0, r.y + 4.0, r.w - 2.0, r.h - 9.0), 0.0, f);
        }
        p.text(
            &self.em_texto(peca),
            rect(r.x + 7.0, r.y, (r.w - 13.0).max(0.0), r.h - 1.0),
            letra(13.0, 400, Align::Left, cor),
        );
    }
    /// Uma peça das Ilhas ou da prateleira do ChromeOS.
    fn pintar_solta(&self, p: &Painter, peca: Peca, r: Rect) {
        let c = &self.cores;
        let ilhas = self.qual == Barra::Ilhas;
        let sobre = self.sobre.is_some_and(|s| s.0 == peca);
        let apertado = self.sobre == Some((peca, true));
        let dentro = if ilhas { r.inset(1.0, 5.0) } else { r.inset(2.0, 5.0) };
        if sobre {
            p.fill(dentro, 14.0f32.min(dentro.h / 2.0), c.texto.alpha(if apertado { 0.18 } else { 0.10 }));
        }
        let ao_lado = |x: f32, w: f32| rect(r.x + x, r.y, w, r.h);
        match peca {
            Peca::Iniciar if ilhas => {
                let q = r.center(17.0, 17.0);
                for (i, a) in [1.0, 0.8, 0.8, 0.6].into_iter().enumerate() {
                    let (x, y) = ((i % 2) as f32 * 9.0, (i / 2) as f32 * 9.0);
                    p.fill(rect(q.x + x, q.y + y, 7.5, 7.5), 2.5, c.destaque.mix(c.texto, 1.0 - a));
                }
            }
            Peca::Iniciar => {
                let q = r.center(20.0, 20.0);
                p.stroke(q, 10.0, 2.0, c.texto);
                p.circle(r.cx(), r.cy(), 4.0, c.texto);
            }
            Peca::Botao(i) => {
                let b = &self.botoes[i];
                let ativo = b.janelas.contains(&self.frente);
                let lado = self.v.icone.min(r.w - 4.0);
                if b.janelas.iter().any(|h| self.chamando.contains(h)) {
                    p.fill(dentro, 12.0, rgb(0xF08A24).alpha(0.6));
                }
                let q = r.center(lado, lado);
                let q = if ilhas { rect(q.x, q.y - 2.0, q.w, q.h) } else { q };
                match self.imagem(b) {
                    Some(im) => p.image_fit(&im, q, 1.0),
                    None => p.icon('\u{E737}', q, lado * 0.75, c.sutil),
                }
                // Embaixo, um risco no que está em uso e um ponto para cada janela dos outros
                let y = if ilhas { r.bottom() - 6.0 } else { r.bottom() - 5.0 };
                if ativo {
                    p.fill(rect(r.cx() - 7.0, y, 14.0, 3.0), 1.5, c.destaque);
                } else {
                    let n = b.janelas.len().min(3);
                    let x = r.cx() - (n as f32 * 6.0 - 2.0) / 2.0;
                    (0..n).for_each(|i| p.fill(rect(x + i as f32 * 6.0, y, 4.0, 3.0), 1.5, c.sutil));
                }
            }
            Peca::Sistema => {
                p.icon('\u{E9D9}', ao_lado(10.0, 16.0), 14.0, c.destaque);
                p.text(&format!("{}%", self.uso.0), ao_lado(32.0, r.w - 38.0), letra(13.0, 600, Align::Left, c.texto));
            }
            Peca::Clima => {
                let Some((desenho, graus)) = &self.clima else { return };
                p.text(desenho, ao_lado(9.0, 22.0), letra(15.0, 400, Align::Left, c.texto));
                p.text(graus, ao_lado(33.0, r.w - 38.0), letra(13.0, 600, Align::Left, c.texto));
            }
            Peca::Musica => {
                let Some((titulo, tocando)) = &self.musica else { return };
                let q = rect(r.x + 3.0, r.cy() - 14.0, 28.0, 28.0);
                match &self.capa {
                    Some(i) => p.image(i, q, 14.0, 1.0),
                    None => p.icon('\u{E8D6}', q, 15.0, c.sutil),
                }
                p.text(titulo, ao_lado(39.0, r.w - 39.0 - 28.0), letra(13.0, 500, Align::Left, c.texto));
                p.icon(if *tocando { '\u{E769}' } else { '\u{E768}' }, rect(r.right() - 28.0, r.y, 22.0, r.h), 12.0, c.texto);
            }
            Peca::Relogio if ilhas => {
                let hora = p.measure(&self.hora.0, 13.0, 600).ceil();
                p.text(&self.hora.0, ao_lado(10.0, hora + 1.0), letra(13.0, 600, Align::Left, c.texto));
                p.text(self.dia(), ao_lado(16.0 + hora, r.w - hora - 22.0), letra(12.0, 400, Align::Left, c.sutil));
            }
            Peca::Relogio => p.text(&self.hora.0, r, letra(13.0, 500, Align::Center, c.texto)),
            _ => {
                if let Some((glifo, tamanho)) = self.glifo(peca) {
                    p.icon(glifo, r, tamanho, c.texto);
                }
            }
        }
    }
    fn glifo(&self, peca: Peca) -> Option<(char, f32)> {
        Some(match peca {
            Peca::Bandeja => ('\u{E70E}', 10.0),
            Peca::Jogos => ('\u{E7FC}', 15.0),
            Peca::Rede => (self.rede.glifo(), 14.0),
            Peca::Volume => (if self.mudo { '\u{E74F}' } else { '\u{E767}' }, 14.0),
            Peca::Avisos => ('\u{EA8F}', 14.0),
            _ => return None,
        })
    }
    fn pintar_no_console(&self, p: &Painter, peca: Peca, r: Rect) {
        let c = &self.cores;
        let sobre = self.sobre.is_some_and(|s| s.0 == peca);
        match peca {
            Peca::Iniciar => {
                p.fill(r, r.h / 2.0, c.texto.alpha(if sobre { 0.24 } else { 0.12 }));
                p.icon('\u{E7FC}', r, 22.0, c.texto);
            }
            Peca::Botao(i) => {
                let b = &self.botoes[i];
                let este = i == self.escolhido;
                p.fill(r, 10.0, c.texto.alpha(if este { 0.2 } else { 0.1 }));
                let lado = r.w * 0.72;
                match self.imagem(b) {
                    Some(im) => p.image_fit(&im, r.center(lado, lado), if este { 1.0 } else { 0.85 }),
                    None => p.icon('\u{E7FC}', r, lado * 0.5, c.sutil),
                }
                if este {
                    p.stroke(r.inset(-3.0, -3.0), 13.0, 2.0, Color::WHITE);
                } else if !b.janelas.is_empty() {
                    p.fill(rect(r.cx() - 8.0, r.bottom() + 5.0, 16.0, 3.0), 1.5, c.destaque);
                }
            }
            Peca::Nome => {
                let Some(b) = self.botoes.get(self.escolhido) else { return };
                p.text(&b.nome, rect(r.x, r.cy() - 21.0, r.w, 24.0), letra(17.0, 600, Align::Left, c.texto));
                let como = if b.janelas.is_empty() { "Abrir" } else { "Aberto agora" };
                p.text(como, rect(r.x, r.cy() + 3.0, r.w, 18.0), letra(12.0, 400, Align::Left, c.sutil));
            }
            Peca::Relogio => p.text(&self.hora.0, r, letra(17.0, 600, Align::Center, c.texto)),
            _ => {
                if sobre {
                    p.fill(r.center(32.0, 32.0), 16.0, c.texto.alpha(0.14));
                }
                if let Some((glifo, tamanho)) = self.glifo(peca) {
                    p.icon(glifo, r, tamanho + 3.0, c.texto);
                }
            }
        }
    }
}
impl Drop for Tarefas {
    fn drop(&mut self) {
        reserva::devolver(self.q.janela);
        self.gfx.trim();
    }
}
