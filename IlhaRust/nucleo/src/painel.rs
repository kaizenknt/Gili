//! Os painéis que abrem ao clicar: mixer, jogos e os balões dos widgets. Aqui, o que cada linha ocupa e onde se clica.
use smooth_shapes::{rect, Rect};

#[derive(Clone, Debug, PartialEq)]
pub enum Linha {
    /// Com um botãozinho opcional à direita.
    Titulo(String, Option<(u32, char)>),
    /// Texto explicativo, em até tantas linhas.
    Nota(String, u8),
    Chave {
        id: u32,
        titulo: String,
        detalhe: String,
        ligada: bool,
    },
    /// Botões lado a lado, um marcado. O clique devolve `id` mais a posição.
    Escolha {
        id: u32,
        opcoes: Vec<String>,
        marcada: usize,
    },
    Botoes(Vec<(u32, char, String)>),
    /// `id` é o deslizador; `id + 1`, o ícone, que silencia.
    Volume {
        id: u32,
        caminho: String,
        glifo: char,
        nome: String,
        nivel: f32,
        mudo: bool,
        /// Uma setinha ao lado do nome que mostra mais: o número dela e se já está aberta.
        seta: Option<(u32, bool)>,
    },
    Item {
        id: u32,
        texto: String,
        direita: String,
        destaque: bool,
    },
    /// Um programa e um botão para agir nele, que é a única parte que se clica. Sem texto no botão, não há botão.
    Programa {
        id: u32,
        caminho: String,
        nome: String,
        detalhe: String,
        alerta: bool,
        botao: String,
    },
    Tarefa {
        id: u32,
        texto: String,
        feita: bool,
    },
    /// Um app e quanto ele ocupou do dia, de 0 a 1.
    Uso {
        nome: String,
        tempo: String,
        parte: f32,
    },
    /// O lugar de um campo de escrever, com tantos de altura.
    Campo(f32),
    /// `id` volta um mês e `id + 1` avança. `hoje`: o dia, se for este o mês.
    Mes {
        id: u32,
        ano: i32,
        mes: u32,
        hoje: Option<u32>,
    },
    /// Um número grande entre dois botões: `id` diminui e `id + 1` aumenta.
    Graus {
        id: u32,
        graus: String,
        detalhe: String,
        aceso: bool,
    },
    Risco,
    /// O céu desta hora, com o relógio e o tempo.
    Ceu {
        id: u32,
        minuto: u32,
        sol: (u32, u32),
        data: String,
        /// O desenho do tempo, os graus e o resto.
        clima: (String, String, String),
    },
    /// O que está tocando. `id` volta uma, `id + 1` toca ou pausa, `id + 2` avança e `id + 3` é o andamento.
    Musica {
        id: u32,
        titulo: String,
        artista: String,
        tocando: bool,
        /// Milissegundos tocados e o total.
        tempo: Option<(u64, u64)>,
        /// A linha que está sendo cantada e a próxima.
        letra: Option<(String, String)>,
    },
    /// Botões grandes que acendem quando ligados: número, desenho, nome e se está ligado.
    Ligas(Vec<(u32, char, String, bool)>),
    /// Quadradinhos com desenho e nome, em fileiras; e se está aceso.
    Atalhos(Vec<(u32, char, String, bool)>),
    /// Um pen drive: clicar abre, e o botão da direita (`id + 1`) ejeta.
    Disco {
        id: u32,
        nome: String,
        livre: String,
    },
    Qr(crate::qr::Qr),
    /// Botõezinhos discretos no fim do painel, à direita.
    Rodape(Vec<(u32, char)>),
    /// Na hora de escolher o que aparece: `id` liga e desliga, `id + 1` sobe e `id + 2` desce.
    Bloco {
        id: u32,
        nome: String,
        ligado: bool,
    },
}
/// Quantos atalhos cabem numa fileira, e a altura dela.
const POR_FILEIRA: usize = 5;
const ATALHO: f32 = 60.0;
fn atalhos(r: Rect, n: usize) -> Vec<Rect> {
    // Poucos se espalham pela largura toda, em vez de sobrar um buraco no fim
    let c = n.clamp(1, POR_FILEIRA);
    let w = (r.w - 6.0 * (c - 1) as f32) / c as f32;
    let um = |i: usize| rect(r.x + (i % c) as f32 * (w + 6.0), r.y + (i / c) as f32 * ATALHO, w, ATALHO - 6.0);
    (0..n).map(um).collect()
}

pub const MARGEM: f32 = 14.0;
pub const DIA: f32 = 30.0;

impl Linha {
    pub fn altura(&self) -> f32 {
        match self {
            Linha::Titulo(..) => 32.0,
            Linha::Nota(_, linhas) => 6.0 + 17.0 * *linhas as f32,
            Linha::Chave { .. } => 52.0,
            Linha::Escolha { .. } | Linha::Botoes(_) => 38.0,
            // Sem nome, o desenho já diz o que é: fica só o risco
            Linha::Volume { nome, .. } => {
                if nome.is_empty() {
                    SO_O_RISCO
                } else {
                    48.0
                }
            }
            Linha::Item { .. } => 34.0,
            Linha::Programa { .. } => 48.0,
            Linha::Tarefa { .. } => 32.0,
            Linha::Uso { .. } => 34.0,
            Linha::Campo(h) => h + 6.0,
            Linha::Mes { .. } => 30.0 + 22.0 + DIA * 6.0,
            Linha::Risco => 13.0,
            Linha::Graus { .. } => 96.0,
            Linha::Ceu { .. } => 138.0,
            Linha::Ligas(_) => 66.0,
            Linha::Atalhos(a) => a.len().div_ceil(POR_FILEIRA) as f32 * ATALHO,
            Linha::Bloco { .. } => 38.0,
            Linha::Rodape(_) => 24.0,
            Linha::Disco { .. } => 38.0,
            Linha::Qr(_) => QR + 10.0,
            Linha::Musica { tempo, letra, .. } => musica(Rect::default(), tempo.is_some(), letra.is_some()).altura,
        }
    }
}
/// O lugar de cada linha e a altura do painel.
pub fn dispor(linhas: &[Linha], largura: f32) -> (Vec<Rect>, f32) {
    let mut y = MARGEM;
    let lugares = linhas
        .iter()
        .map(|l| {
            let r = rect(MARGEM, y, largura - 2.0 * MARGEM, l.altura());
            y += r.h;
            r
        })
        .collect();
    (lugares, y + MARGEM - 4.0)
}

/// Onde fica cada coisa no cartão da música.
pub struct Musica {
    pub capa: Rect,
    pub titulo: Rect,
    pub artista: Rect,
    /// Sem os números dos lados.
    pub andamento: Option<Rect>,
    pub botoes: [Rect; 3],
    pub letra: Option<Rect>,
    /// Com o espaço até a próxima linha.
    pub altura: f32,
}
pub fn musica(r: Rect, tempo: bool, letra: bool) -> Musica {
    let x = r.x + 80.0;
    let mut y = r.y + 78.0;
    let andamento = tempo.then(|| {
        y += 20.0;
        rect(r.x + 54.0, y - 20.0, r.w - 108.0, 18.0)
    });
    let botoes = [-54.0, 0.0, 54.0].map(|d| rect(r.cx() + d - 18.0, y, 36.0, 36.0));
    y += 40.0;
    let letra = letra.then(|| {
        y += 50.0;
        rect(r.x + 12.0, y - 48.0, r.w - 24.0, 44.0)
    });
    Musica {
        capa: rect(r.x + 12.0, r.y + 12.0, 56.0, 56.0),
        titulo: rect(x, r.y + 17.0, r.right() - 14.0 - x, 22.0),
        artista: rect(x, r.y + 39.0, r.right() - 14.0 - x, 19.0),
        andamento,
        botoes,
        letra,
        altura: y + 6.0 + 8.0 - r.y,
    }
}
/// Quanto da música fica à esquerda do ponto.
pub fn parte_em(r: Rect, x: f32) -> f32 {
    ((x - r.x) / r.w).clamp(0.0, 1.0)
}

/// O lado do QR code, com a margem clara de que a câmera precisa.
pub const QR: f32 = 240.0;
/// A altura de um deslizador sem nome.
const SO_O_RISCO: f32 = 40.0;

pub fn trilha(r: Rect) -> Rect {
    if r.h <= SO_O_RISCO {
        return rect(r.x + 44.0, r.y + 16.0, r.w - 44.0 - 74.0, 5.0);
    }
    rect(r.x + 44.0, r.y + 26.0, r.w - 44.0 - 50.0, 5.0)
}
/// Quanto do deslizador fica à esquerda do ponto.
pub fn nivel_em(r: Rect, x: f32) -> f32 {
    let t = trilha(r);
    ((x - t.x) / t.w).clamp(0.0, 1.0)
}
pub fn botao_do_titulo(r: Rect) -> Rect {
    rect(r.right() - 28.0, r.y - 2.0, 28.0, 28.0)
}
pub fn colunas(r: Rect, n: usize) -> Vec<Rect> {
    rect(r.x, r.y, r.w, r.h - 6.0).columns(n.max(1), 6.0)
}
fn setas_do_mes(r: Rect) -> [Rect; 2] {
    [rect(r.right() - 60.0, r.y, 28.0, 28.0), rect(r.right() - 28.0, r.y, 28.0, 28.0)]
}

/// O botão de menos e o de mais.
pub fn menos_e_mais(r: Rect) -> [Rect; 2] {
    let y = r.y + (r.h - 8.0 - 44.0) / 2.0;
    [rect(r.x + 18.0, y, 44.0, 44.0), rect(r.right() - 62.0, y, 44.0, 44.0)]
}

/// O que há para clicar num ponto: o número e o lugar.
pub fn alvo(linhas: &[Linha], lugares: &[Rect], x: f32, y: f32) -> Option<(u32, Rect)> {
    let (l, r) = linhas.iter().zip(lugares).find(|(_, r)| r.contains(x, y))?;
    partes(l, *r).into_iter().find(|p| p.1.contains(x, y))
}
/// Tudo o que se clica numa linha.
pub fn partes(l: &Linha, r: Rect) -> Vec<(u32, Rect)> {
    let inteira = rect(r.x, r.y, r.w, r.h - 2.0);
    match l {
        Linha::Titulo(_, Some((id, _))) => vec![(*id, botao_do_titulo(r))],
        Linha::Chave { id, .. } => vec![(*id, rect(r.x, r.y, r.w, r.h - 6.0))],
        Linha::Escolha { id, opcoes, .. } => colunas(r, opcoes.len()).into_iter().enumerate().map(|(i, c)| (id + i as u32, c)).collect(),
        Linha::Ceu { id, .. } => vec![(*id, rect(r.x, r.y, r.w, r.h - 8.0))],
        Linha::Ligas(b) => b.iter().map(|b| b.0).zip(colunas(r, b.len())).collect(),
        Linha::Botoes(b) => b.iter().map(|b| b.0).zip(colunas(r, b.len())).collect(),
        Linha::Atalhos(a) => a.iter().map(|a| a.0).zip(atalhos(r, a.len())).collect(),
        Linha::Disco { id, .. } => vec![(id + 1, rect(r.right() - 34.0, r.y + 2.0, 32.0, 32.0)), (*id, rect(r.x, r.y, r.w, r.h - 2.0))],
        Linha::Rodape(b) => {
            let n = b.len() as f32;
            let um = |(i, b): (usize, &(u32, char))| (b.0, rect(r.right() - (n - i as f32) * 30.0, r.y - 2.0, 28.0, 24.0));
            b.iter().enumerate().map(um).collect()
        }
        Linha::Bloco { id, .. } => {
            let b = |n: f32| rect(r.right() - 30.0 * n, r.y + 4.0, 28.0, 28.0);
            vec![(id + 1, b(2.0)), (id + 2, b(1.0)), (*id, rect(r.x, r.y, r.w - 64.0, r.h - 2.0))]
        }
        Linha::Volume { id, seta, .. } => {
            let t = trilha(r);
            let so_o_risco = r.h <= SO_O_RISCO;
            // Mais alto que o risco, para ser fácil de acertar
            let mut l = vec![
                (id + 1, rect(r.x, r.y + if so_o_risco { 1.0 } else { 5.0 }, 34.0, 34.0)),
                (*id, rect(t.x - 6.0, t.y - 10.0, t.w + 12.0, 26.0)),
            ];
            let onde = if so_o_risco {
                rect(r.right() - 24.0, r.y + 6.0, 24.0, 24.0)
            } else {
                rect(r.x + 44.0, r.y - 2.0, t.w, 18.0)
            };
            l.extend(seta.map(|s| (s.0, onde)));
            l
        }
        Linha::Graus { id, .. } => menos_e_mais(r).into_iter().enumerate().map(|(i, b)| (id + i as u32, b)).collect(),
        Linha::Item { id, .. } | Linha::Tarefa { id, .. } => vec![(*id, inteira)],
        Linha::Programa { id, botao, .. } if !botao.is_empty() => vec![(*id, rect(r.right() - 78.0, r.y + 7.0, 76.0, 32.0))],
        Linha::Musica { id, tempo, letra, .. } => {
            let m = musica(r, tempo.is_some(), letra.is_some());
            let mut l: Vec<_> = m.botoes.into_iter().enumerate().map(|(i, b)| (id + i as u32, b)).collect();
            l.extend(m.andamento.map(|a| (id + 3, a)));
            l.extend(m.letra.map(|a| (id + 6, a)));
            l
        }
        Linha::Mes { id, .. } => setas_do_mes(r).into_iter().enumerate().map(|(i, s)| (id + i as u32, s)).collect(),
        _ => vec![],
    }
}

/// 0 = domingo.
pub fn dia_da_semana(ano: i32, mes: u32, dia: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let a = if mes < 3 { ano - 1 } else { ano };
    (a + a / 4 - a / 100 + a / 400 + T[(mes.clamp(1, 12) - 1) as usize] + dia as i32).rem_euclid(7) as u32
}
pub fn dias_do_mes(ano: i32, mes: u32) -> u32 {
    match mes {
        2 if (ano % 4 == 0 && ano % 100 != 0) || ano % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
pub fn somar_mes((ano, mes): (i32, u32), quanto: i32) -> (i32, u32) {
    let m = ano * 12 + mes as i32 - 1 + quanto;
    (m.div_euclid(12), m.rem_euclid(12) as u32 + 1)
}

/// Onde o painel abre, em pixels: embaixo do mouse se o clique foi na metade de cima da tela, em cima dele se foi na de baixo.
pub fn posicao((x, y): (i32, i32), (w, h): (i32, i32), tela: crate::estado::Area, folga: i32) -> (i32, i32) {
    let (l, t, r, b) = tela;
    let py = if y < (t + b) / 2 { y + folga * 2 } else { y - h - folga * 2 };
    let dentro = |v: i32, menor: i32, maior: i32| v.min(maior).max(menor);
    (dentro(x - w / 2, l + folga, r - w - folga), dentro(py, t + folga, b - h - folga))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn calendario() {
        assert_eq!((dia_da_semana(2026, 12, 25), dia_da_semana(2024, 2, 29), dia_da_semana(2000, 1, 1)), (5, 4, 6));
        assert_eq!((dias_do_mes(2024, 2), dias_do_mes(2100, 2), dias_do_mes(2026, 12)), (29, 28, 31));
        assert_eq!((somar_mes((2026, 12), 1), somar_mes((2026, 1), -1)), ((2027, 1), (2025, 12)));
    }
    #[test]
    fn cada_parte_responde_pelo_proprio_numero() {
        let linhas = [
            Linha::Titulo("a".into(), Some((1, 'x'))),
            Linha::Chave {
                id: 2,
                titulo: "b".into(),
                detalhe: String::new(),
                ligada: true,
            },
            Linha::Escolha {
                id: 10,
                opcoes: vec!["a".into(), "b".into(), "c".into()],
                marcada: 0,
            },
            Linha::Volume {
                id: 20,
                caminho: String::new(),
                glifo: 'x',
                nome: "c".into(),
                nivel: 0.5,
                mudo: false,
                seta: Some((22, false)),
            },
            Linha::Volume {
                id: 24,
                caminho: String::new(),
                glifo: 'x',
                nome: String::new(),
                nivel: 0.5,
                mudo: false,
                seta: Some((26, true)),
            },
            Linha::Atalhos((70..77).map(|i| (i, 'x', "a".into(), false)).collect()),
            Linha::Bloco {
                id: 90,
                nome: "b".into(),
                ligado: true,
            },
            Linha::Ceu {
                id: 40,
                minuto: 700,
                sol: (360, 1080),
                data: String::new(),
                clima: Default::default(),
            },
            Linha::Musica {
                id: 60,
                titulo: "t".into(),
                artista: "a".into(),
                tocando: true,
                tempo: Some((1, 2)),
                letra: Some(Default::default()),
            },
            Linha::Ligas(vec![(50, 'x', "a".into(), true), (51, 'x', "b".into(), false)]),
            Linha::Mes {
                id: 30,
                ano: 2026,
                mes: 12,
                hoje: None,
            },
        ];
        let (l, h) = dispor(&linhas, 300.0);
        for (linha, r) in linhas.iter().zip(&l) {
            for (id, p) in partes(linha, *r) {
                assert!(p.x >= r.x && p.right() <= 300.0 && p.bottom() <= h);
                assert_eq!(alvo(&linhas, &l, p.cx(), p.cy()).map(|a| a.0), Some(id));
            }
        }
        assert_eq!(alvo(&linhas, &l, 2.0, 2.0), None);
    }
    #[test]
    fn deslizador() {
        let r = rect(14.0, 0.0, 300.0, 48.0);
        let t = trilha(r);
        assert_eq!((nivel_em(r, 0.0), nivel_em(r, t.cx()), nivel_em(r, 999.0)), (0.0, 0.5, 1.0));
    }
    #[test]
    fn sempre_dentro_da_tela() {
        let tela = (0, 0, 1920, 1080);
        assert_eq!(posicao((960, 20), (300, 400), tela, 8), (810, 36));
        assert_eq!(posicao((1910, 1070), (300, 400), tela, 8), (1612, 654));
        assert_eq!(posicao((-5, 0), (300, 2000), tela, 8), (8, 8));
    }
}
