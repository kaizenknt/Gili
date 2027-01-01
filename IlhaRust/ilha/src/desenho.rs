//! Como cada vista é pintada. As medidas são as mesmas da ilha antiga.
use crate::desempenho::Uso;
use nucleo::cores::Cores;
use nucleo::estado::{botoes, cartao_da_zona, largura_do_app, linha_da_gaveta, linha_do_app, miniatura, Acao, Aviso, Vista, Zona, LETRA, ZONAS};
use nucleo::gaveta::Item;
use nucleo::minimizados::Carga;
use nucleo::texto::faixa;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;

pub const VERDE: Color = rgb(0x30D158);
pub const LARANJA: Color = rgb(0xFF9F0A);
pub const VERMELHO: Color = rgb(0xFF453A);
/// Onde a barrinha do microfone sobe e desce, na vista da chamada: a distância do topo e a altura.
pub const CAPTANDO: (f32, f32) = (52.0, 12.0);

/// O que aparece escrito.
#[derive(Default)]
pub struct Dados {
    pub titulo: String,
    pub artista: String,
    pub tocando: bool,
    pub capa: Option<Rc<Bitmap>>,
    pub timer: String,
    /// Milissegundos tocados e o total.
    pub tempo: Option<(u64, u64)>,
    pub captura: Option<Rc<Bitmap>>,
    /// O que está no lugar da captura é um download, com este nome.
    pub baixado: Option<String>,
    /// E não veio da internet: saiu do conversor.
    pub convertido: bool,
    /// Em cima de qual cartão está o arquivo que está sendo arrastado.
    pub zona: Zona,
    /// Num Lock, e não Caps Lock, e se ficou ligado.
    pub trava: (bool, bool),
    /// O nome do programa que parou de responder.
    pub travou: String,
    /// As linhas da gaveta e se há mais para cima e para baixo.
    pub gaveta: Vec<Item>,
    pub gaveta_sobra: (bool, bool),
    /// Quantos dos que aparecem, a partir de cima, estão fixados.
    pub gaveta_fixos: u8,
    /// O que vai acontecer com o PC, e em quantos segundos.
    pub acaba: (&'static str, u64),
    /// Os avisos esperaram um jogo, e não o foco.
    pub do_jogo: bool,
    pub hora: String,
    pub data: String,
    pub bateria: Option<(i32, bool)>,
    pub volume: f32,
    pub mudo: bool,
    pub uso: Uso,
    pub apps: Vec<App>,
    /// A capa reduzida a poucos pontos: esticada, vira um fundo desfocado com as cores dela.
    pub ambiente: Option<Rc<Bitmap>>,
    pub cor_da_capa: Option<Color>,
    /// A linha que está sendo cantada e a próxima.
    pub letra: (String, String),
    /// Quanto dela já foi cantado. `None`: aparece inteira.
    pub canto: Option<crate::vivo::Canto>,
    pub aviso: Notificacao,
    /// O que o aviso da área de trabalho diz.
    pub recado: String,
    /// O desenho dele. Nenhum: uma pasta.
    pub recado_icone: Option<char>,
    /// O alarme que está tocando.
    pub alarme: String,
    /// O código de uso único que acabou de chegar, e de quem.
    pub codigo: (String, String),
    /// Quem usa o microfone, quanto ele capta e se está mudo.
    pub mic: (String, f32, bool),
    /// A contagem é de uma sessão de foco.
    pub foco: bool,
    /// A capa gira como um disco; e se nada deve se mexer.
    pub disco: bool,
    pub leve: bool,
    /// O volume acabou de ser mexido com a ilha aberta: aparece por cima dela.
    pub volume_a_mostra: bool,
}
/// O aviso que um programa mandou.
#[derive(Default)]
pub struct Notificacao {
    pub quem: String,
    pub nome: String,
    pub titulo: String,
    pub texto: String,
    pub imagem: Option<Rc<Bitmap>>,
}
/// Um programa escolhido para aparecer na ilha.
pub struct App {
    pub endereco: String,
    pub imagem: Option<Rc<Bitmap>>,
    pub dica: String,
    pub cargas: Vec<Carga>,
    pub aparelho: Option<char>,
    pub serie: u32,
}

/// O botão embaixo do mouse, e se está apertado.
pub type Sobre = Option<(Acao, bool)>;

/// Onde ficam as barrinhas da música e os pontos de microfone e câmera, da direita para a esquerda.
pub fn direita_da_compacta(v: Vista) -> (f32, Option<f32>, Option<f32>) {
    let Vista::Compacta { mic, camera, .. } = v else {
        return (0.0, None, None);
    };
    let mut x = v.tamanho().0 - 12.0;
    let cam = camera.then(|| {
        x -= 7.0;
        let aqui = x;
        x -= 5.0;
        aqui
    });
    let mic = mic.then(|| {
        x -= 7.0;
        let aqui = x;
        x -= 7.0;
        aqui
    });
    (x, mic, cam)
}

/// Onde fica a letra, e se com a próxima linha embaixo.
pub fn lugar_da_letra(v: Vista) -> Option<(Rect, bool)> {
    let (w, h, _) = v.tamanho();
    match v {
        Vista::Compacta { letra: true, apps, .. } => {
            let x = 40.0 + apps as f32;
            Some((rect(x, 0.0, direita_da_compacta(v).0 - 30.0 - x, h), false))
        }
        Vista::Midia { letra: true, .. } => Some((rect(20.0, h - LETRA - 6.0, w - 40.0, 46.0), true)),
        _ => None,
    }
}
/// Onde fica a capa, e o raio dela.
pub fn lugar_da_capa(v: Vista) -> Option<(Rect, f32)> {
    match v {
        Vista::Compacta { tocando: true, .. } => Some((rect(7.0, 6.0, 22.0, 22.0), 6.0)),
        Vista::Midia { .. } => Some((rect(18.0, 16.0, 60.0, 60.0), 12.0)),
        _ => None,
    }
}
/// A trilha do volume, dentro do aviso.
pub fn trilha_do_volume() -> Rect {
    let (w, h, _) = Vista::Aviso(Aviso::Volume).tamanho();
    rect(44.0, h / 2.0 - 3.0, w - 44.0 - 72.0, 6.0)
}

fn t(size: f32, weight: u16, color: Color) -> TextStyle {
    TextStyle {
        size,
        weight,
        align: Align::Left,
        color,
        wrap: false,
    }
}
fn em(a: Align, s: TextStyle) -> TextStyle {
    TextStyle { align: a, ..s }
}

pub fn pintar(p: &mut Painter, v: Vista, d: &Dados, c: &Cores, sobre: Sobre) {
    let (w, h, _) = v.tamanho();
    match v {
        Vista::Escondida => {}
        Vista::Compacta { tocando, timer, apps, .. } => {
            if let Some((r, raio)) = lugar_da_capa(v) {
                capa(p, r, raio, d, c, 11.0);
            } else if timer {
                p.icon(if d.foco { '\u{E708}' } else { '\u{E916}' }, rect(11.0, 10.0, 14.0, 14.0), 14.0, c.destaque);
            }
            let (fim, mic, camera) = direita_da_compacta(v);
            if timer {
                let x = 40.0 + apps as f32;
                p.text(&d.timer, rect(x, 0.0, fim - x, h), em(Align::Right, t(13.0, 600, c.destaque)));
            }
            if apps > 0 {
                let mut x = if tocando || timer {
                    38.0
                } else {
                    let pontos = if mic.is_some() || camera.is_some() { 34.0 } else { 0.0 };
                    (w - pontos - apps as f32) / 2.0
                };
                for a in &d.apps {
                    imagem_do_app(p, a, rect(x + 4.0, h / 2.0 - 8.0, 16.0, 16.0), c);
                    for (i, carga) in a.cargas.iter().enumerate() {
                        let cor = if carga.quanto <= 20 { LARANJA } else { c.texto };
                        let r = rect(x + 24.0 + i as f32 * 34.0, 0.0, 34.0, h);
                        p.text(&format!("{}%", carga.quanto), r, t(12.0, 600, cor));
                    }
                    x += largura_do_app(a.cargas.len()) as f32;
                }
            }
            for (x, cor) in [(mic, LARANJA), (camera, VERDE)] {
                if let (Some(x), true) = (x, d.mic.2 && cor == LARANJA) {
                    p.icon('\u{F781}', rect(x - 3.0, 0.0, 13.0, h), 12.0, VERMELHO);
                // mudo
                } else if let Some(x) = x {
                    p.circle(x + 3.5, h / 2.0, 3.5, cor);
                }
            }
        }
        Vista::Midia { timer, .. } => {
            if let Some(b) = &d.ambiente {
                p.image(b, rect(0.0, 0.0, w, h), 30.0, if c.claro { 0.30 } else { 0.42 });
            }
            if let Some((r, raio)) = lugar_da_capa(v) {
                capa(p, r, raio, d, c, 24.0);
            }
            let (x, largura) = (92.0, w - 92.0 - 18.0);
            let y = if timer { 16.0 } else { 24.0 };
            p.text(&d.titulo, rect(x, y, largura, 22.0), t(15.0, 600, c.texto));
            p.text(&d.artista, rect(x, y + 22.0, largura, 19.0), t(13.0, 400, c.sutil));
            if timer {
                p.text(
                    &format!("{} · {}", if d.foco { "Foco" } else { "Timer" }, d.timer),
                    rect(x, y + 43.0, largura, 18.0),
                    t(12.0, 600, c.destaque),
                );
            }
        }
        Vista::Captura { .. } => {
            let r = miniatura();
            p.fill(r, 10.0, c.capa_vazia);
            let largura = w - 170.0 - 16.0;
            if let Some(nome) = &d.baixado {
                match &d.captura {
                    Some(b) => p.image_fit(b, r.inset(8.0, 8.0), 1.0),
                    None => p.icon('\u{E896}', r, 26.0, c.sutil),
                }
                p.text(nome, rect(170.0, 14.0, largura, 20.0), t(14.0, 600, c.texto));
                let como = if d.convertido { "Convertido" } else { "Baixado" };
                return p.text(
                    &format!("{como}. Arraste ou clique na imagem"),
                    rect(170.0, 34.0, largura, 18.0),
                    t(12.0, 400, c.sutil),
                );
            }
            if let Some(b) = &d.captura {
                p.image(b, r, 10.0, 1.0);
            }
            p.text("Captura de tela", rect(170.0, 14.0, largura, 20.0), t(14.0, 600, c.texto));
            p.text("Arraste a imagem ou clique nela", rect(170.0, 34.0, largura, 18.0), t(12.0, 400, c.sutil));
        }
        Vista::Soltar => {
            for (i, (zona, glifo, nome)) in ZONAS.into_iter().enumerate() {
                let (r, aqui) = (cartao_da_zona(i), zona == d.zona);
                let cor = if aqui { c.destaque } else { c.sutil };
                p.fill(r, 20.0, cor.alpha(if aqui { 0.2 } else { 0.08 }));
                if aqui {
                    p.stroke(r, 20.0, 1.5, c.destaque);
                }
                p.icon(glifo, rect(r.x, r.y + 14.0, r.w, 26.0), 20.0, cor);
                p.text(
                    nome,
                    rect(r.x, r.y + 44.0, r.w, 22.0),
                    em(Align::Center, t(13.0, 600, if aqui { c.texto } else { c.sutil })),
                );
            }
        }
        Vista::Gaveta { itens } => {
            p.text("Copiados e guardados", rect(20.0, 11.0, 220.0, 26.0), t(14.0, 600, c.texto));
            if itens == 0 {
                let r = rect(20.0, 46.0, w - 40.0, 40.0);
                p.text(
                    "O que você copiar aparece aqui. Solte arquivos na ilha para guardar.",
                    r,
                    TextStyle {
                        wrap: true,
                        ..t(12.0, 400, c.sutil)
                    },
                );
            }
            for (i, item) in d.gaveta.iter().enumerate() {
                let r = linha_da_gaveta(i as u8);
                let aqui = sobre.is_some_and(|s| matches!(s.0, Acao::Item(n) | Acao::TirarItem(n) | Acao::Qr(n) if n as usize == i));
                if aqui {
                    p.fill(r, 10.0, c.sobre);
                }
                let no_qr = item.endereco().is_some() && sobre.is_some_and(|s| s.0 == Acao::Qr(i as u8));
                match item.cor() {
                    None if aqui && item.endereco().is_some() => {
                        // Com o mouse na linha, o elo vira o botão do QR code
                        let b = rect(r.x + 6.0, r.y + 6.0, 28.0, 28.0);
                        if no_qr {
                            p.fill(b, 8.0, c.trilha);
                        }
                        p.icon('\u{ED14}', b, 15.0, if no_qr { c.texto } else { c.sutil });
                    }
                    Some(cor) => {
                        p.fill(rect(r.x + 11.0, r.y + 11.0, 18.0, 18.0), 5.0, cor);
                        p.stroke(rect(r.x + 11.0, r.y + 11.0, 18.0, 18.0), 5.0, 1.0, c.trilha);
                    }
                    None => p.icon(item.icone(), rect(r.x + 10.0, r.y + 10.0, 20.0, 20.0), 15.0, c.sutil),
                }
                let largura = r.w - 42.0 - if aqui { 38.0 } else { 10.0 };
                if aqui {
                    p.icon('\u{E8BB}', rect(r.right() - 34.0, r.y + 6.0, 28.0, 28.0), 10.0, c.sutil);
                }
                let fixo = (i as u8) < d.gaveta_fixos && !aqui;
                let largura = largura - if fixo { 18.0 } else { 0.0 };
                if fixo {
                    p.icon('\u{E718}', rect(r.right() - 26.0, r.y + 12.0, 16.0, 16.0), 12.0, c.destaque);
                }
                p.text(&item.titulo(), rect(r.x + 40.0, r.y, largura, r.h), t(13.0, 400, c.texto));
            }
            // Um tracinho avisa que dá para rolar
            for (ha, y) in [(d.gaveta_sobra.0, 43.0), (d.gaveta_sobra.1, h - 8.0)] {
                if ha {
                    p.fill(rect(w / 2.0 - 14.0, y, 28.0, 3.0), 1.5, c.trilha);
                }
            }
        }
        Vista::Timer => {
            p.text(if d.foco { "Foco" } else { "Timer" }, rect(18.0, h / 2.0 - 33.0, 120.0, 20.0), t(13.0, 400, c.sutil));
            p.text(&d.timer, rect(18.0, h / 2.0 - 14.0, 150.0, 44.0), t(32.0, 600, c.texto));
        }
        Vista::Chamada => {
            let (quem, nivel, mudo) = &d.mic;
            p.text(quem, rect(22.0, 12.0, w - 110.0, 22.0), t(15.0, 600, c.texto));
            let estado = if *mudo { "Microfone mudo" } else { "Usando o microfone" };
            p.text(estado, rect(22.0, 32.0, w - 110.0, 18.0), t(12.0, 400, if *mudo { VERMELHO } else { c.sutil }));
            let trilha = rect(22.0, CAPTANDO.0 + 4.0, w - 116.0, 4.0);
            p.fill(trilha, 2.0, c.trilha);
            if !*mudo && *nivel > 0.01 {
                // A raiz deixa a fala normal ocupar um bom pedaço, em vez de só o começo
                p.fill(
                    Rect {
                        w: (trilha.w * nivel.sqrt()).clamp(4.0, trilha.w),
                        ..trilha
                    },
                    2.0,
                    VERDE,
                );
            }
        }
        Vista::Relogio { .. } => {
            for (i, a) in d.apps.iter().enumerate() {
                let r = linha_do_app(i as u8);
                if sobre.is_some_and(|s| s.0 == Acao::App(i as u8)) {
                    p.fill(r, 10.0, c.sobre);
                }
                imagem_do_app(p, a, rect(r.x + 8.0, r.cy() - 9.0, 18.0, 18.0), c);
                let linha = rect(r.x + 36.0, r.y, r.w - 46.0, r.h);
                match a.cargas.as_slice() {
                    // O nome de um lado e a bateria do outro
                    [um] if !um.nome.is_empty() => {
                        let cor = if um.quanto <= 20 { LARANJA } else { c.texto };
                        p.text(&um.nome, Rect { w: linha.w - 46.0, ..linha }, t(13.0, 400, c.texto));
                        p.text(&format!("{}%", um.quanto), linha, em(Align::Right, t(13.0, 600, cor)));
                    }
                    _ => p.text(&a.dica, linha, t(13.0, 400, c.texto)),
                }
            }
            p.text(&d.hora, rect(18.0, 14.0, 130.0, 42.0), t(30.0, 600, c.texto));
            p.text(&d.data, rect(18.0, 57.0, w - 36.0, 20.0), t(13.0, 400, c.sutil));
            if let Some((pct, tomada)) = d.bateria {
                let texto = format!("{pct}%");
                let largura = p.measure(&texto, 15.0, 400);
                let x = w - 16.0 - 72.0 - 10.0 - largura;
                p.text(&texto, rect(x, 36.0, largura + 2.0, 24.0), t(15.0, 400, c.texto));
                p.icon(
                    if tomada { '\u{E945}' } else { '\u{E83F}' },
                    rect(x - 24.0, 39.0, 18.0, 18.0),
                    16.0,
                    if tomada { VERDE } else { c.texto },
                );
            }
        }
        Vista::Desempenho => {
            let colunas = p.area().inset(18.0, 0.0).columns(3, 0.0);
            let valores = [("PROCESSADOR", d.uso.cpu), ("MEMÓRIA", d.uso.memoria), ("PLACA DE VÍDEO", d.uso.gpu)];
            for (a, (nome, valor)) in colunas.into_iter().zip(valores) {
                let numero = valor.map_or("—".into(), |v| format!("{v:.0}%"));
                let nome = match d.uso.graus {
                    Some(g) if nome == "PLACA DE VÍDEO" => format!("VÍDEO  {g:.0}°"),
                    _ => nome.to_string(),
                };
                p.text(&numero, rect(a.x, 20.0, a.w, 36.0), em(Align::Center, t(26.0, 600, c.texto)));
                p.text(&nome, rect(a.x, 57.0, a.w, 18.0), em(Align::Center, t(11.0, 400, c.sutil)));
            }
        }
        Vista::Aviso(Aviso::Volume) => {
            let mudo = d.mudo || d.volume < 0.005;
            p.icon(if mudo { '\u{E74F}' } else { '\u{E767}' }, rect(16.0, h / 2.0 - 8.0, 16.0, 16.0), 16.0, c.texto);
            p.fill(trilha_do_volume(), 3.0, c.trilha); // a parte cheia é uma peça à parte, que desliza
            let texto = if d.mudo { "Mudo".into() } else { format!("{:.0}%", d.volume * 100.0) };
            p.text(&texto, rect(w - 16.0 - 44.0, 0.0, 44.0, h), em(Align::Right, t(13.0, 400, c.texto)));
        }
        Vista::Aviso(Aviso::Bateria) => {
            let (pct, tomada) = d.bateria.unwrap_or((0, false));
            let cor = if tomada { VERDE } else { c.texto };
            p.icon(if tomada { '\u{E945}' } else { '\u{E83F}' }, rect(16.0, h / 2.0 - 8.0, 16.0, 16.0), 16.0, cor);
            p.text(if tomada { "Carregando" } else { "Na bateria" }, rect(42.0, 0.0, 180.0, h), t(14.0, 400, c.texto));
            p.text(&format!("{pct}%"), rect(w - 16.0 - 80.0, 0.0, 80.0, h), em(Align::Right, t(14.0, 600, cor)));
        }
        Vista::Aviso(Aviso::Tecla) => {
            let (num, ligado) = d.trava;
            let cor = if ligado { c.destaque } else { c.sutil };
            p.icon(if ligado { '\u{E72E}' } else { '\u{E785}' }, rect(16.0, h / 2.0 - 8.0, 16.0, 16.0), 15.0, cor);
            p.text(if num { "Num Lock" } else { "Caps Lock" }, rect(42.0, 0.0, 100.0, h), t(13.0, 600, c.texto));
            p.text(
                if ligado { "Ligado" } else { "Desligado" },
                rect(w - 16.0 - 80.0, 0.0, 80.0, h),
                em(Align::Right, t(13.0, 400, cor)),
            );
        }
        Vista::Aviso(Aviso::TimerFim) => {
            p.icon('\u{E916}', rect(16.0, h / 2.0 - 8.0, 16.0, 16.0), 16.0, c.destaque);
            p.text("Tempo esgotado!", rect(42.0, 0.0, 240.0, h), t(14.0, 600, c.texto));
        }
        Vista::Aviso(Aviso::Alarme) => {
            p.icon('\u{E7ED}', rect(18.0, h / 2.0 - 9.0, 18.0, 18.0), 18.0, LARANJA);
            let r = rect(48.0, 0.0, w - 48.0 - 172.0, h);
            let size = (14.0 * r.w / p.measure(&d.alarme, 14.0, 600).max(1.0)).clamp(11.5, 14.0);
            p.text(&d.alarme, r, t(size, 600, c.texto));
        }
        Vista::Aviso(Aviso::Acabando) => {
            p.icon('\u{E7E8}', rect(18.0, h / 2.0 - 9.0, 18.0, 18.0), 17.0, LARANJA);
            let texto = format!("{} em {} s", d.acaba.0, d.acaba.1);
            p.text(&texto, rect(48.0, 0.0, w - 48.0 - 108.0, h), t(14.0, 600, c.texto));
        }
        Vista::Aviso(Aviso::Travou) => {
            p.icon('\u{E7BA}', rect(18.0, h / 2.0 - 10.0, 20.0, 20.0), 19.0, LARANJA);
            let largura = w - 52.0 - 178.0;
            p.text(&d.travou, rect(52.0, 14.0, largura, 21.0), t(14.0, 600, c.texto));
            p.text("Parou de responder", rect(52.0, 35.0, largura, 18.0), t(12.0, 400, c.sutil));
        }
        Vista::Aviso(Aviso::Codigo) => {
            let (codigo, quem) = &d.codigo;
            p.icon('\u{E8D7}', rect(18.0, h / 2.0 - 10.0, 20.0, 20.0), 18.0, c.destaque);
            // Em dois pedaços é mais fácil de ler e digitar
            let lido = match codigo.len() {
                n @ (6 | 8) => format!("{} {}", &codigo[..n / 2], &codigo[n / 2..]),
                _ => codigo.clone(),
            };
            p.text(&lido, rect(52.0, 9.0, w - 170.0, 30.0), t(22.0, 600, c.texto));
            p.text(&format!("Código de {quem}"), rect(52.0, 38.0, w - 170.0, 18.0), t(12.0, 400, c.sutil));
        }
        Vista::Aviso(Aviso::Notificacao | Aviso::Mensagem) => {
            let h = 78.0; // embaixo, se houver, fica o botão de responder
            let a = &d.aviso;
            let q = rect(16.0, h / 2.0 - 20.0, 40.0, 40.0);
            match &a.imagem {
                Some(b) => p.image_fit(b, q, 1.0),
                None => {
                    p.fill(q, 12.0, c.sobre);
                    p.icon('\u{EA8F}', q, 18.0, c.destaque);
                }
            }
            let (x, fim) = (70.0, w - 20.0);
            let nome = (p.measure(&a.nome, 11.0, 400).ceil() + 2.0).min(110.0);
            p.text(&a.nome, rect(fim - nome, 12.0, nome, 18.0), em(Align::Right, t(11.0, 400, c.sutil)));
            let so_titulo = a.texto.is_empty();
            let y = if so_titulo { h / 2.0 - 10.0 } else { 11.0 };
            p.text(
                &a.titulo,
                rect(x, y, fim - x - if so_titulo { 0.0 } else { nome + 10.0 }, 20.0),
                t(14.0, 600, c.texto),
            );
            let duas = TextStyle {
                wrap: true,
                ..t(12.5, 400, c.sutil)
            };
            p.text(&a.texto, rect(x, 32.0, fim - x, 34.0), duas);
        }
        Vista::Aviso(Aviso::Foco) => {
            p.icon(
                if d.do_jogo { '\u{E7FC}' } else { '\u{E708}' },
                rect(18.0, h / 2.0 - 9.0, 18.0, 18.0),
                17.0,
                c.destaque,
            );
            p.text(
                if d.do_jogo { "Enquanto isso, chegou" } else { "Foco terminado" },
                rect(48.0, 11.0, w - 66.0, 21.0),
                t(14.0, 600, c.texto),
            );
            p.text(&d.recado, rect(48.0, 32.0, w - 66.0, 19.0), t(12.5, 400, c.sutil));
        }
        Vista::Aviso(Aviso::Organizou) => {
            p.icon(d.recado_icone.unwrap_or('\u{E8B7}'), rect(16.0, h / 2.0 - 8.0, 16.0, 16.0), 16.0, c.destaque);
            p.text(&d.recado, rect(42.0, 0.0, w - 58.0, h), t(14.0, 400, c.texto));
        }
    }
    if v.expandida() || matches!(v, Vista::Aviso(Aviso::Mensagem | Aviso::Alarme | Aviso::Codigo | Aviso::Travou | Aviso::Acabando)) {
        for (r, acao) in botoes(v) {
            botao(p, r, acao, d, c, sobre.filter(|s| s.0 == acao).map(|s| s.1));
        }
    }
    if d.volume_a_mostra && v.expandida() {
        volume_por_cima(p, w, d, c);
    }
}

/// Uma pastilha no alto da ilha aberta, enquanto se gira a rodinha.
fn volume_por_cima(p: &Painter, w: f32, d: &Dados, c: &Cores) {
    let r = rect(w / 2.0 - 105.0, 10.0, 210.0, 32.0);
    p.fill(r, 16.0, c.solido);
    p.stroke(r, 16.0, 1.0, c.trilha);
    let mudo = d.mudo || d.volume < 0.005;
    p.icon(if mudo { '\u{E74F}' } else { '\u{E767}' }, rect(r.x + 12.0, r.y, 16.0, r.h), 14.0, c.texto);
    let trilha = rect(r.x + 38.0, r.cy() - 2.5, 110.0, 5.0);
    p.fill(trilha, 2.5, c.trilha);
    if !mudo {
        p.fill(rect(trilha.x, trilha.y, (trilha.w * d.volume).max(5.0), 5.0), 2.5, c.destaque);
    }
    let texto = if d.mudo { "Mudo".into() } else { format!("{:.0}%", d.volume * 100.0) };
    p.text(&texto, rect(r.right() - 56.0, r.y, 44.0, r.h), em(Align::Right, t(12.5, 600, c.texto)));
}

/// `mouse`: `Some(apertado)` quando o mouse está em cima.
fn botao(p: &Painter, r: Rect, acao: Acao, d: &Dados, c: &Cores, mouse: Option<bool>) {
    let fundo = match mouse {
        Some(true) => Some(c.trilha),
        Some(false) => Some(c.sobre_forte),
        None => None,
    };
    let (icone, tamanho) = match acao {
        Acao::Anterior => ('\u{E892}', 17.0),
        Acao::Proxima => ('\u{E893}', 17.0),
        Acao::TocarPausar => (if d.tocando { '\u{E769}' } else { '\u{E768}' }, 22.0),
        Acao::Mixer => ('\u{E9E9}', 16.0),
        Acao::AbrirGaveta => ('\u{E77F}', 16.0),
        // O cartão inteiro já está pintado
        Acao::AbrirNotificacao | Acao::Capa => return,
        Acao::Painel => {
            // No relógio, uma setinha do lado da hora diz que ali se clica
            if r.x < 20.0 && !d.hora.is_empty() && r.h == 74.0 {
                let x = 18.0 + p.measure(&d.hora, 30.0, 600) + 7.0;
                p.icon('\u{E70D}', rect(x, 30.0, 14.0, 14.0), 10.0, if mouse.is_some() { c.destaque } else { c.sutil });
            }
            return;
        }
        Acao::Item(_) | Acao::App(_) | Acao::Qr(_) => return, // a linha já foi pintada
        Acao::TirarItem(_) => {
            // Só aparece com o mouse na linha; aqui o mouse está bem em cima dele
            if let Some(f) = fundo {
                p.fill(r, 8.0, f);
                p.icon('\u{E8BB}', r, 10.0, c.texto);
            }
            return;
        }
        Acao::Responder => {
            p.fill(r, r.h / 2.0, fundo.unwrap_or(c.sobre));
            p.icon('\u{E97A}', rect(r.x + 12.0, r.y, 16.0, r.h), 13.0, c.texto);
            return p.text("Responder", rect(r.x + 32.0, r.y, r.w - 38.0, r.h), t(12.5, 600, c.texto));
        }
        Acao::LimparGaveta => {
            p.fill(r, r.h / 2.0, fundo.unwrap_or(c.sobre));
            return p.text("Limpar", r, em(Align::Center, t(12.0, 400, c.texto)));
        }
        Acao::Progresso => return progresso(p, r, d, c, mouse.is_some()),
        // A imagem já está pintada: o mouse só acende a borda
        Acao::AbrirCaptura => {
            if mouse.is_some() {
                p.stroke(r, 10.0, 2.0, c.destaque);
            }
            return;
        }
        Acao::PastaDaCaptura | Acao::ExcluirCaptura | Acao::AnotarCaptura => {
            p.fill(r, r.h / 2.0, fundo.unwrap_or(c.sobre));
            let texto = match acao {
                Acao::AnotarCaptura => "Anotar",
                Acao::PastaDaCaptura => "Pasta",
                _ => "Excluir",
            };
            return p.text(texto, r, em(Align::Center, t(13.0, 400, c.texto)));
        }
        Acao::CopiarCodigo => {
            p.fill(r, r.h / 2.0, if mouse.is_some() { c.destaque.mix(c.texto, 0.18) } else { c.destaque });
            return p.text("Copiar", r, em(Align::Center, t(13.0, 600, Color::WHITE)));
        }
        Acao::Microfone => {
            let mudo = d.mic.2;
            let grande = r.h > 40.0;
            if mudo || grande {
                let cor = if mudo { VERMELHO } else { c.sobre };
                p.fill(r, r.h / 2.0, if mouse.is_some() { cor.mix(c.texto, 0.18) } else { cor });
            } else if let Some(f) = fundo {
                p.fill(r, r.h / 2.0, f);
            }
            let cor = if mudo { Color::WHITE } else { c.texto };
            return p.icon(if mudo { '\u{F781}' } else { '\u{E720}' }, r, if grande { 20.0 } else { 16.0 }, cor);
        }
        Acao::FecharTravado | Acao::EsperarTravado => {
            let fechar = acao == Acao::FecharTravado;
            let cor = if fechar { VERMELHO } else { c.sobre };
            p.fill(r, r.h / 2.0, if mouse.is_some() { cor.mix(c.texto, 0.18) } else { cor });
            let (texto, cor) = if fechar { ("Fechar", Color::WHITE) } else { ("Esperar", c.texto) };
            return p.text(texto, r, em(Align::Center, t(12.5, 600, cor)));
        }
        Acao::NaoAcabar => {
            p.fill(r, r.h / 2.0, if mouse.is_some() { LARANJA.mix(c.texto, 0.18) } else { LARANJA });
            return p.text("Cancelar", r, em(Align::Center, t(12.5, 600, Color::BLACK)));
        }
        Acao::PararAlarme | Acao::AdiarAlarme => {
            let parar = acao == Acao::PararAlarme;
            let cor = if parar { LARANJA } else { c.sobre };
            p.fill(r, r.h / 2.0, if mouse.is_some() { cor.mix(c.texto, 0.18) } else { cor });
            let (texto, cor) = if parar { ("Parar", Color::BLACK) } else { ("+5 min", c.texto) };
            return p.text(texto, r, em(Align::Center, t(12.5, 600, cor)));
        }
        Acao::MaisUmMinuto | Acao::CancelarTimer => {
            p.fill(r, r.h / 2.0, fundo.unwrap_or(c.sobre));
            let texto = match acao {
                Acao::MaisUmMinuto => "+1 min",
                _ if d.foco => "Encerrar",
                _ => "Cancelar",
            };
            return p.text(texto, r, em(Align::Center, t(13.0, 400, c.texto)));
        }
    };
    if let Some(f) = fundo {
        p.fill(r, r.h / 2.0, f);
    }
    p.icon(icone, r, tamanho, c.texto);
}

/// O andamento da música. Embaixo do mouse ele engrossa e mostra a bolinha.
fn progresso(p: &Painter, r: Rect, d: &Dados, c: &Cores, sobre: bool) {
    let Some((ms, total)) = d.tempo else { return };
    let h = if sobre { 6.0 } else { 4.0 };
    let trilha = rect(r.x, r.cy() - h / 2.0, r.w, h);
    let cheio = r.w * ms as f32 / total.max(1) as f32;
    p.fill(trilha, h / 2.0, c.trilha);
    // Na cor da capa; no claro ela precisa de mais corpo para aparecer
    let cor = d.cor_da_capa.map(|k| if c.claro { k.mix(Color::BLACK, 0.25) } else { k });
    p.fill(rect(r.x, trilha.y, cheio.max(h), h), h / 2.0, cor.unwrap_or(c.destaque));
    if sobre {
        p.circle(r.x + cheio, r.cy(), 6.0, c.texto);
    }
    let rotulo = |ms, x, a| p.text(&faixa(ms), rect(x, r.y, 40.0, r.h), em(a, t(11.0, 400, c.sutil)));
    rotulo(ms, r.x - 46.0, Align::Right);
    rotulo(total, r.right() + 6.0, Align::Left);
}

fn imagem_do_app(p: &Painter, a: &App, r: Rect, c: &Cores) {
    if let Some(d) = a.aparelho {
        return p.icon(d, r, r.w, c.texto);
    }
    match &a.imagem {
        Some(b) => p.image_fit(b, r, 1.0),
        None => p.icon('\u{E737}', r, r.w * 0.8, c.sutil),
    }
}
fn capa(p: &Painter, r: Rect, raio: f32, d: &Dados, c: &Cores, icone: f32) {
    match &d.capa {
        Some(_) if d.disco => {} // ela gira numa peça à parte
        Some(b) => p.image(b, r, raio, 1.0),
        None => {
            p.fill(r, raio, c.capa_vazia);
            p.icon('\u{E8D6}', r, icone, c.sutil);
        }
    }
}
