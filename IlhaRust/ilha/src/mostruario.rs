//! Os arquivos de uma pasta de verdade fixada no dock, em cima dela: os mais novos primeiro e com miniatura.
//! Só as miniaturas que estão à mostra ficam na memória, e a janela só existe enquanto está aberta.
use crate::evento::NoQuadro;
use crate::iniciar::Fora;
use crate::janelas::{menu, mouse, tela_em, Item};
use crate::pasta::Aberta;
use crate::quadro::{Quadro, Qual};
use crate::{capturas, icones, util};
use nucleo::dock::CoresDoDock;
use nucleo::horario::onde_abrir;
use nucleo::mostruario::*;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Bitmap, Gfx, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Storage::FileSystem::GetFileAttributesW;

const FORA: usize = 1;
/// Quantos arquivos guardar: numa pasta com milhares, os mais novos.
const MAIS: usize = 300;
/// Um disco dormindo ou da rede pode demorar: passando disto, quem abre é o Explorador.
const ESPERA: Duration = Duration::from_millis(400);

struct Arquivo {
    nome: String,
    caminho: PathBuf,
    pasta: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Alvo {
    Arquivo(usize),
    Voltar,
    Abrir,
}
pub struct Mostruario {
    q: Quadro,
    k: f32,
    cores: CoresDoDock,
    /// De onde a janela saiu, para mudar de tamanho ao entrar noutra pasta.
    botao: [f32; 4],
    ao_lado: bool,
    /// A fixada no dock, e a que está à mostra.
    raiz: PathBuf,
    aqui: PathBuf,
    arquivos: Vec<Arquivo>,
    primeiro: usize,
    imagens: HashMap<String, Option<Rc<Bitmap>>>,
    sobre: Option<Alvo>,
    pegou: Option<(i32, i32, usize)>,
    fora: Fora,
    volta: f32,
}

fn ler(pasta: &Path) -> Option<Vec<Arquivo>> {
    const ESCONDIDO: u32 = 0x2 | 0x4; // oculto ou do sistema
    let (envia, recebe) = channel();
    let pasta = pasta.to_path_buf();
    std::thread::spawn(move || {
        let mut l: Vec<(SystemTime, Arquivo)> = std::fs::read_dir(pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|a| {
                let m = a.metadata().ok()?;
                let arquivo = Arquivo {
                    nome: a.file_name().to_string_lossy().into_owned(),
                    caminho: a.path(),
                    pasta: m.is_dir(),
                };
                Some((m.modified().ok()?, arquivo))
            })
            .collect();
        l.sort_by_key(|a| std::cmp::Reverse(a.0));
        // Pergunta pelos escondidos já em ordem: para nos primeiros, sem passar por milhares
        let a_vista = |a: &Arquivo| unsafe { GetFileAttributesW(&HSTRING::from(a.caminho.as_os_str())) } & ESCONDIDO == 0;
        let _ = envia.send(l.into_iter().map(|a| a.1).filter(a_vista).take(MAIS).collect());
    });
    recebe.recv_timeout(ESPERA).ok()
}

impl Mostruario {
    /// `None` se a pasta demorou: aí ela já foi aberta no Explorador.
    pub fn novo(gfx: &Rc<Gfx>, pasta: &Path, botao: [f32; 4], ao_lado: bool, cores: CoresDoDock, animar: bool) -> Result<Option<Mostruario>> {
        let Some(arquivos) = ler(pasta) else {
            util::executar(&pasta.to_string_lossy(), "", false);
            return Ok(None);
        };
        let mut m = Mostruario {
            q: Quadro::novo(gfx, Qual::Pasta)?,
            k: 1.0,
            cores,
            botao,
            ao_lado,
            raiz: pasta.into(),
            aqui: pasta.into(),
            arquivos,
            primeiro: 0,
            imagens: HashMap::new(),
            sobre: None,
            pegou: None,
            fora: Fora::default(),
            volta: 0.0,
        };
        m.colocar()?;
        if animar {
            fade(&m.q.raiz, Some(0.0), 1.0, Duration::from_millis(100), Duration::ZERO)?;
            go(&m.q.raiz, h!("Offset.Y"), Some(m.volta), 0.0, Some(Spring::new(30.0, 1.0)), Duration::ZERO)?;
        }
        m.q.mostrar(true);
        m.q.alarme(FORA, 50);
        Ok(Some(m))
    }
    /// O tamanho e o lugar para os arquivos de agora.
    fn colocar(&mut self) -> Result<()> {
        let b = self.botao;
        let (tela, livre) = tela_em(((b[0] + b[2] / 2.0) as i32, (b[1] + b[3] / 2.0) as i32));
        self.k = tela.escala;
        let (w, h) = tamanho(self.arquivos.len());
        let (w, h) = ((w * self.k).ceil() as i32, (h * self.k).ceil() as i32);
        let (x, y, embaixo) = onde_abrir(b, (w, h), livre, (18.0 * self.k) as i32, self.ao_lado);
        self.volta = if embaixo { -10.0 } else { 10.0 } * self.k;
        self.q.colocar(x, y, w, h)?;
        self.a_mostra();
        self.pintar()
    }
    fn chave(a: &Arquivo) -> String {
        format!("{}{}", icones::MINIATURA, a.caminho.display())
    }
    /// Pede as miniaturas que passaram a aparecer e solta as que saíram.
    fn a_mostra(&mut self) {
        let vistos: Vec<String> = self.arquivos.iter().skip(self.primeiro).take(NA_TELA).map(Self::chave).collect();
        self.imagens.retain(|c, _| vistos.contains(c));
        icones::desistir(); // o que ficou para trás na rolagem não precisa mais ser lido
        for v in vistos {
            if self.imagens.get(&v).is_none_or(|i| i.is_none()) {
                self.imagens.insert(v.clone(), None);
                icones::pedir_por_agora(v, icones::para(56.0, self.k));
            }
        }
    }
    fn entrar(&mut self, pasta: PathBuf) -> Result<()> {
        if let Some(arquivos) = ler(&pasta) {
            (self.arquivos, self.aqui, self.primeiro, self.sobre) = (arquivos, pasta, 0, None);
            return self.colocar();
        }
        util::executar(&pasta.to_string_lossy(), "", false);
        Ok(())
    }
    fn botoes(&self) -> [(Alvo, Rect); 2] {
        let w = tamanho(self.arquivos.len()).0;
        [
            (Alvo::Voltar, rect(MARGEM, MARGEM, 28.0, 28.0)),
            (Alvo::Abrir, rect(w - MARGEM - 28.0, MARGEM, 28.0, 28.0)),
        ]
    }
    fn em(&self, x: i32, y: i32) -> Option<Alvo> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        let botao = self.botoes().into_iter().find(|b| b.1.contains(x, y)).map(|b| b.0);
        if let Some(b) = botao.filter(|b| *b != Alvo::Voltar || self.aqui != self.raiz) {
            return Some(b);
        }
        let n = (self.arquivos.len() - self.primeiro).min(NA_TELA);
        (0..n).find(|i| celula(*i).contains(x, y)).map(|i| Alvo::Arquivo(self.primeiro + i))
    }
    fn passar(&mut self, s: Option<Alvo>) -> Result<()> {
        if self.sobre != s {
            self.sobre = s;
            return self.pintar();
        }
        Ok(())
    }
    /// Devolve se é para fechar.
    fn menu(&mut self, i: usize) -> bool {
        let itens = [
            Item::Opcao(1, "Abrir", true),
            Item::Opcao(2, "Mostrar na pasta", true),
            Item::Linha,
            Item::Opcao(3, "Mandar para a Lixeira", true),
        ];
        let caminho = self.arquivos[i].caminho.to_string_lossy().into_owned();
        match menu(self.q.janela, mouse(), &itens, self.cores.claro) {
            1 => util::executar(&caminho, "", false),
            2 => util::executar("explorer.exe", &format!("/select,\"{caminho}\""), false),
            3 => capturas::excluir(caminho),
            _ => return false,
        }
        true
    }
    fn pintar(&self) -> Result<()> {
        let ((w, h), c) = (tamanho(self.arquivos.len()), &self.cores);
        self.q.camada.paint(w, h, self.k, |p| {
            let estilo = |size, weight, align| TextStyle {
                size,
                weight,
                align,
                color: c.texto,
                wrap: false,
            };
            let tudo = rect(0.0, 0.0, w, h);
            p.fill(tudo, 18.0, c.fundo.alpha(0.97));
            p.stroke(tudo, 18.0, 1.0, c.texto.alpha(0.16));
            let dentro = self.aqui != self.raiz;
            for (alvo, r) in self.botoes() {
                if alvo == Alvo::Voltar && !dentro {
                    continue;
                }
                if self.sobre == Some(alvo) {
                    p.fill(r, 9.0, c.ladrilho);
                }
                p.icon(if alvo == Alvo::Voltar { '\u{E72B}' } else { '\u{E8DA}' }, r, 13.0, c.texto);
            }
            let x = if dentro { MARGEM + 36.0 } else { MARGEM + 6.0 };
            let nome_dela = self.aqui.file_name().map_or(self.aqui.to_string_lossy(), |n| n.to_string_lossy());
            p.text(&nome_dela, rect(x, MARGEM, w - x - 48.0, 28.0), estilo(14.0, 600, Align::Left));
            if self.arquivos.is_empty() {
                p.text("Pasta vazia", rect(0.0, TOPO + MARGEM, w, h - TOPO - MARGEM * 2.0), estilo(13.0, 400, Align::Center));
            }
            for (i, a) in self.arquivos.iter().enumerate().skip(self.primeiro).take(NA_TELA) {
                let r = celula(i - self.primeiro);
                if self.sobre == Some(Alvo::Arquivo(i)) {
                    p.fill(r.inset(2.0, 2.0), 12.0, c.ladrilho);
                }
                let q = rect(r.cx() - 28.0, r.y + 10.0, 56.0, 56.0);
                match self.imagens.get(&Self::chave(a)).and_then(|b| b.as_ref()) {
                    Some(b) => p.image_fit(b, q, 1.0),
                    None => p.icon(if a.pasta { '\u{E8B7}' } else { '\u{E7C3}' }, q, 26.0, c.texto.alpha(0.5)),
                }
                p.text(nome(&a.nome), rect(r.x + 6.0, r.y + 72.0, r.w - 12.0, 20.0), estilo(11.5, 400, Align::Center));
            }
            // Um risco do lado diz onde se está quando há mais para rolar
            let n = self.arquivos.len();
            if n > NA_TELA {
                let trilho = rect(w - 7.0, TOPO + MARGEM, 3.0, h - TOPO - MARGEM * 2.0);
                let parte = |i: usize| trilho.h * i as f32 / n as f32;
                p.fill(
                    rect(trilho.x, trilho.y + parte(self.primeiro), 3.0, parte(NA_TELA).max(18.0)),
                    1.5,
                    c.texto.alpha(0.3),
                );
            }
        })
    }
}
impl Aberta for Mostruario {
    fn tratar(&mut self, e: NoQuadro) -> Result<bool> {
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let longe = (6.0 * self.k) as i32;
                if let Some((_, _, i)) = self.pegou.filter(|p| (x - p.0).abs().max((y - p.1).abs()) > longe) {
                    self.pegou = None;
                    // Só volta quando a pessoa solta o mouse
                    return Ok(capturas::arrastar(self.q.janela, &self.arquivos[i].caminho.to_string_lossy()));
                }
                let s = self.em(x, y);
                self.passar(s)?;
            }
            NoQuadro::MouseSaiu => {
                self.pegou = None;
                self.passar(None)?;
            }
            NoQuadro::Apertou(x, y) => {
                self.pegou = match self.em(x, y) {
                    Some(Alvo::Arquivo(i)) => Some((x, y, i)),
                    _ => None,
                }
            }
            NoQuadro::Soltou(x, y) => {
                let era = self.pegou.take();
                match self.em(x, y) {
                    Some(Alvo::Voltar) => {
                        let acima = self.aqui.parent().unwrap_or(&self.raiz).to_path_buf();
                        self.entrar(acima)?;
                    }
                    Some(Alvo::Abrir) => {
                        util::executar(&self.aqui.to_string_lossy(), "", false);
                        return Ok(true);
                    }
                    Some(Alvo::Arquivo(i)) if era.is_some_and(|e| e.2 == i) => {
                        let a = &self.arquivos[i];
                        if a.pasta {
                            self.entrar(a.caminho.clone())?;
                        } else {
                            util::executar(&a.caminho.to_string_lossy(), "", false);
                            return Ok(true);
                        }
                    }
                    _ => {}
                }
            }
            NoQuadro::Menu(x, y) => {
                if let Some(Alvo::Arquivo(i)) = self.em(x, y) {
                    return Ok(self.menu(i));
                }
            }
            NoQuadro::Roda(q) => {
                let novo = rolar(self.primeiro, -q.signum(), self.arquivos.len());
                if novo != self.primeiro {
                    (self.primeiro, self.sobre) = (novo, None);
                    self.a_mostra();
                    self.pintar()?;
                }
            }
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            _ => {}
        }
        Ok(false)
    }
    fn despedir(&self) -> Result<()> {
        icones::desistir();
        self.q.despedir(self.volta)
    }
    fn chegou_icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        match self.imagens.get_mut(caminho) {
            Some(i) if imagem.is_some() => {
                *i = imagem.clone();
                self.pintar()
            }
            _ => Ok(()),
        }
    }
}
