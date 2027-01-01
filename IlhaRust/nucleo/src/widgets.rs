//! O que cada widget do dock mostra, em cada tamanho. Quem lê o PC preenche `Leituras`; quem desenha usa o `Quadro`.
use crate::minimizados::{cargas, de_endereco};
use crate::rede::Rede;
use crate::texto::{contagem, DIAS, MESES};
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hora {
    pub ano: u16,
    pub mes: u16,
    pub dia: u16,
    /// 0 = domingo.
    pub semana: u16,
    pub h: u16,
    pub m: u16,
    pub s: u16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pomodoro {
    pub resta_ms: u64,
    pub pausa: bool,
    pub andando: bool,
}
pub const FOCO_MS: u64 = 25 * 60_000;
pub const PAUSA_MS: u64 = 5 * 60_000;
impl Default for Pomodoro {
    fn default() -> Self {
        Pomodoro {
            resta_ms: FOCO_MS,
            pausa: false,
            andando: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Clima {
    SemCidade,
    Buscando,
    NaoAchei,
    SemConexao,
    Pronto {
        cidade: String,
        graus: f64,
        codigo: i64,
        maxima: f64,
        minima: f64,
    },
}
/// O ícone que um programa pôs perto do relógio.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppVisto {
    pub nome: String,
    /// O que ele escreveu na dica.
    pub dica: String,
    /// Muda junto com a imagem.
    pub serie: u32,
    pub aberto: bool,
    /// Mouse, fone... quando dá para saber.
    pub aparelho: Option<char>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Leituras {
    pub agora: Hora,
    /// Nova York, Londres e Tóquio.
    pub mundo: [(u16, u16); 3],
    pub cpu: Option<f32>,
    pub ram: Option<f32>,
    /// Bytes por segundo, recebendo e enviando.
    pub rede: (f64, f64),
    pub internet: Rede,
    pub bateria: Option<(i32, bool)>,
    pub escuro: bool,
    pub alto_desempenho: bool,
    pub leve: bool,
    pub lixeira: Option<i64>,
    /// Título, artista e se está tocando.
    pub musica: Option<(String, String, bool)>,
    /// Muda junto com a capa dela. `None`: não tem.
    pub capa: Option<u32>,
    pub volume: Option<(f32, bool)>,
    /// Muda junto com a foto à mostra. `None`: nenhuma ainda.
    pub foto: Option<u32>,
    /// Uso da placa de vídeo.
    pub gpu: Option<f32>,
    /// As próximas horas do tempo: o dia, a hora, os graus e o código.
    pub horas: Vec<(u16, u16, f64, i64)>,
    pub clima: Clima,
    /// Quando o sol nasce e se põe na cidade, em minutos.
    pub sol: Option<(u32, u32)>,
    /// Quantas tarefas faltam e a primeira delas.
    pub tarefas: (usize, String),
    pub nota: String,
    /// Segundos de uso do PC hoje.
    pub tempo: u32,
    pub pomodoro: Pomodoro,
    /// Milissegundos e se está andando.
    pub cronometro: (u64, bool),
    pub apps: HashMap<String, AppVisto>,
    /// Os jogos que a Epic está dando. `None`: ainda não se sabe.
    pub gratis: Option<Vec<String>>,
    /// O ar-condicionado, se respondeu.
    pub ar: Option<crate::ar::Estado>,
}
impl Default for Leituras {
    fn default() -> Self {
        Leituras {
            agora: Hora {
                mes: 1,
                dia: 1,
                ..Default::default()
            },
            mundo: Default::default(),
            cpu: None,
            ram: None,
            rede: Default::default(),
            internet: Default::default(),
            bateria: None,
            escuro: false,
            alto_desempenho: false,
            leve: false,
            lixeira: None,
            musica: None,
            capa: None,
            volume: None,
            foto: None,
            gpu: None,
            horas: vec![],
            clima: Clima::SemCidade,
            sol: None,
            tarefas: Default::default(),
            nota: String::new(),
            tempo: 0,
            pomodoro: Default::default(),
            cronometro: Default::default(),
            apps: HashMap::new(),
            gratis: None,
            ar: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Linha {
    pub texto: String,
    pub tamanho: f32,
    pub forte: bool,
    pub apagada: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Figura {
    #[default]
    Nenhuma,
    Icone(char, f32),
    /// A imagem do programa: o lado e a série dela.
    Imagem(f32, u32),
    /// Quanto está cheio (0 a 1), o texto no meio e o diâmetro.
    Anel(f32, String, f32),
    /// Quanto está cheio, o desenho no meio e o diâmetro.
    AnelComIcone(f32, char, f32),
    /// Voltas do ponteiro das horas e do dos minutos.
    Ponteiros(f32, f32),
    Texto(Linha),
    /// Uma foto no widget inteiro, e a série dela.
    Foto(u32),
}
/// O desenho próprio de um widget grande.
#[derive(Clone, Debug, PartialEq)]
pub enum Bloco {
    /// Nome, quanto está cheio e o número, um embaixo do outro.
    Aneis(Vec<(&'static str, f32, String)>),
    /// Cidade, voltas dos ponteiros, a hora escrita e se é dia lá.
    Relogios(Vec<(&'static str, f32, f32, String, bool)>),
    Clima {
        cidade: String,
        simbolo: &'static str,
        graus: String,
        resto: String,
        horas: Vec<(String, &'static str, String)>,
    },
    Mes {
        ano: u16,
        mes: u16,
        hoje: u16,
    },
    Hora(String, String),
    /// Ao lado do disco: o nome e quem canta. Os botões vêm embaixo.
    Musica(String, String),
}
/// Tamanho P: a figura em cima e as linhas embaixo. Nos outros, a figura à esquerda e as linhas à direita;
/// sem figura, tudo no meio. `colunas` divide a largura em partes iguais.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quadro {
    /// Ligado: o ladrilho fica na cor de destaque.
    pub aceso: bool,
    pub figura: Figura,
    pub linhas: Vec<Linha>,
    pub colunas: Vec<Vec<Linha>>,
    /// Botões dentro do widget, com o lugar de cada um.
    pub botoes: Vec<(Botao, char, Rect)>,
    /// A capa da música, redonda; clicar nela toca ou pausa.
    pub disco: Option<Disco>,
    /// O céu atrás de tudo: o minuto do dia, e quando o sol nasce e se põe.
    pub ceu: Option<(u32, (u32, u32))>,
    pub bloco: Option<Bloco>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disco {
    pub onde: Rect,
    pub tocando: bool,
    pub capa: u32,
}
impl Quadro {
    /// O botão num ponto do widget.
    pub fn botao_em(&self, x: f32, y: f32) -> Option<Botao> {
        let no_disco = self.disco.filter(|d| d.onde.contains(x, y)).map(|_| Botao::Tocar);
        no_disco.or_else(|| self.botoes.iter().find(|b| b.2.contains(x, y)).map(|b| b.0))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Botao {
    Anterior,
    Tocar,
    Proxima,
}

fn forte(texto: impl Into<String>, tamanho: f32) -> Linha {
    Linha {
        texto: texto.into(),
        tamanho,
        forte: true,
        apagada: false,
    }
}
fn normal(texto: impl Into<String>, tamanho: f32) -> Linha {
    Linha {
        forte: false,
        ..forte(texto, tamanho)
    }
}
fn sutil(texto: impl Into<String>, tamanho: f32) -> Linha {
    Linha {
        apagada: true,
        ..normal(texto, tamanho)
    }
}

/// De quanto em quanto tempo o widget precisa de números novos, em segundos. 0: só quando alguém avisa;
/// 60: na virada do minuto.
pub fn ritmo(tipo: &str, tamanho: &str, l: &Leituras) -> u32 {
    match tipo {
        "relogio" if tamanho == "G" => 1,
        "pomodoro" if l.pomodoro.andando => 1,
        "cronometro" if l.cronometro.1 => 1,
        "cpu" | "ram" | "rede" | "sistema" => 2,
        "fotos" => 20,
        "internet" if l.internet.wifi => 30, // a força do sinal; o resto o Windows avisa
        "tempo" => 5,
        "lixeira" => 20,
        t if de_endereco(t).is_some() => 20, // se ele muda, avisa; isto é para notar que fechou
        "relogio" | "analogico" | "data" | "mundo" | "calendario" | "bateria" | "desempenho" | "clima" | "gratis" | "ar" => 60,
        _ => 0,
    }
}

fn dia_da_semana(h: Hora) -> String {
    DIAS[h.semana as usize % 7].to_lowercase()
}
fn mes(h: Hora) -> &'static str {
    MESES[(h.mes.clamp(1, 12) - 1) as usize]
}
fn tres(s: &str) -> String {
    s.chars().take(3).collect()
}
pub fn velocidade(bytes: f64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if bytes >= MB {
        format!("{:.1} MB/s", bytes / MB).replace('.', ",")
    } else {
        format!("{:.0} KB/s", bytes.max(0.0) / 1024.0)
    }
}
pub fn duracao(segundos: u32) -> String {
    if segundos >= 3600 {
        format!("{}h {:02}m", segundos / 3600, segundos % 3600 / 60)
    } else {
        format!("{}m", segundos / 60)
    }
}
/// Os códigos de tempo do padrão internacional (WMO).
fn tempo(codigo: i64) -> (&'static str, &'static str) {
    match codigo {
        0 => ("☀", "Céu limpo"),
        1 | 2 => ("⛅", "Poucas nuvens"),
        3 => ("☁", "Nublado"),
        45 | 48 => ("☁", "Neblina"),
        51..=67 => ("☂", "Chuva"),
        71..=77 | 85 | 86 => ("❄", "Neve"),
        80..=82 => ("☂", "Pancadas"),
        95.. => ("⚡", "Trovoada"),
        _ => ("☁", "Tempo variado"),
    }
}

/// `tamanho`: P, M ou G (na lateral é sempre P).
pub fn quadro(tipo: &str, tamanho: &str, l: &Leituras) -> Quadro {
    if let Some(q) = (tamanho == "X").then(|| bloco(tipo, l)).flatten() {
        return q;
    }
    let (p, g) = (tamanho == "P", tamanho == "G");
    let se = |a: f32, b: f32| if p { a } else { b };
    let h = l.agora;
    let com = |figura: Figura, linhas: Vec<Linha>| Quadro {
        figura,
        linhas,
        ..Default::default()
    };
    // O nome só aparece quando há largura para ele
    // "segunda-feira" só cabe no tamanho grande
    let curto = |dia: String| if g { dia } else { dia.trim_end_matches("-feira").to_string() };
    let icone = |c: char, menor: f32, nome: Linha| com(Figura::Icone(c, se(menor, 18.0)), if p { vec![] } else { vec![nome] });
    let chave = |ligado: bool, c: char, nome: &str| Quadro {
        aceso: ligado,
        ..icone(c, 18.0, normal(nome, 12.0))
    };
    let medidor = |valor: Option<f32>, texto: String, nome: &str| {
        let anel = Figura::Anel(valor.unwrap_or(0.0) / 100.0, texto, 40.0);
        com(anel, if p { vec![] } else { vec![normal(nome, 12.0)] })
    };
    let numero = |v: Option<f32>| v.map_or(String::new(), |v| format!("{v:.0}"));

    if de_endereco(tipo).is_some() {
        let a = l.apps.get(tipo).cloned().unwrap_or_default();
        let c = if a.aberto { cargas(&a.dica) } else { vec![] };
        let valor = |i: usize| forte(format!("{}%", c[i].quanto), se(12.0, 15.0));
        return match (c.len(), p) {
            (0, true) => com(Figura::Imagem(30.0, a.serie), vec![]),
            (0, false) if a.aberto => com(Figura::Imagem(26.0, a.serie), vec![normal(a.dica, 12.0)]),
            (0, false) => com(Figura::Imagem(26.0, a.serie), vec![normal(a.nome, 12.0), sutil("fechado", 10.0)]),
            (1, _) if a.aparelho.is_some() => {
                let anel = Figura::AnelComIcone(c[0].quanto as f32 / 100.0, a.aparelho.unwrap_or(' '), se(31.0, 36.0));
                let nome = if c[0].nome.is_empty() { a.nome } else { c[0].nome.clone() };
                let porcento = forte(format!("{}%", c[0].quanto), se(10.5, 15.0));
                com(anel, if p { vec![porcento] } else { vec![porcento, sutil(nome, 10.0)] })
            }
            (1, _) => {
                let nome = if c[0].nome.is_empty() { &a.nome } else { &c[0].nome };
                medidor(Some(c[0].quanto as f32), c[0].quanto.to_string(), nome)
            }
            (n, true) => com(Figura::Nenhuma, (0..n).map(valor).collect()),
            (n, false) => Quadro {
                colunas: (0..n.min(if g { 3 } else { 2 })).map(|i| vec![sutil(c[i].nome.as_str(), 10.0), valor(i)]).collect(),
                ..Default::default()
            },
        };
    }
    match tipo {
        "relogio" => {
            let hora = if g {
                format!("{:02}:{:02}:{:02}", h.h, h.m, h.s)
            } else {
                format!("{:02}:{:02}", h.h, h.m)
            };
            let data = if g {
                format!("{}, {} de {}", dia_da_semana(h), h.dia, mes(h))
            } else {
                format!("{}, {} {}", tres(&dia_da_semana(h)), h.dia, tres(mes(h)))
            };
            let mut linhas = vec![forte(
                hora,
                if p {
                    15.0
                } else if g {
                    20.0
                } else {
                    18.0
                },
            )];
            if !p {
                linhas.push(sutil(data, 11.0));
            }
            com(Figura::Nenhuma, linhas)
        }
        "analogico" => {
            let m = h.m as f32 / 60.0;
            let ponteiros = Figura::Ponteiros(((h.h % 12) as f32 + m) / 12.0, m);
            com(ponteiros, if p { vec![] } else { vec![normal(curto(dia_da_semana(h)), 13.0)] })
        }
        "data" | "calendario" => {
            let dia = |t| forte(h.dia.to_string(), t);
            match (tipo, p) {
                ("data", true) => com(Figura::Nenhuma, vec![dia(18.0), sutil(tres(mes(h)), 11.0)]),
                (_, true) => com(Figura::Nenhuma, vec![sutil(tres(&dia_da_semana(h)), 10.0), dia(18.0)]),
                _ => com(Figura::Texto(dia(22.0)), vec![sutil(curto(dia_da_semana(h)), 12.0), sutil(mes(h), 11.0)]),
            }
        }
        "mundo" => {
            let cidades = [if p { "York" } else { "Nova York" }, "Londres", "Tóquio"];
            let quantas = if p {
                1
            } else if g {
                3
            } else {
                2
            };
            Quadro {
                colunas: (0..quantas)
                    .map(|i| vec![sutil(cidades[i], 10.0), forte(format!("{:02}:{:02}", l.mundo[i].0, l.mundo[i].1), 14.0)])
                    .collect(),
                ..Default::default()
            }
        }
        "pomodoro" => {
            let q = l.pomodoro;
            let total = if q.pausa { PAUSA_MS } else { FOCO_MS };
            let cheio = 1.0 - q.resta_ms.min(total) as f32 / total as f32;
            let texto = contagem(q.resta_ms);
            if p {
                return com(Figura::Anel(cheio, texto, 40.0), vec![]);
            }
            let nome = if q.pausa { "Pausa" } else { "Foco" };
            let fase = match (q.andando, g) {
                (true, _) => nome.to_string(),
                (false, true) => format!("{nome} · parado"),
                (false, false) => "parado".into(),
            };
            com(Figura::Anel(cheio, String::new(), 34.0), vec![forte(texto, 15.0), sutil(fase, 11.0)])
        }
        "cronometro" => {
            let (ms, andando) = l.cronometro;
            let s = ms / 1000;
            let texto = if s >= 3600 {
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            } else {
                format!("{:02}:{:02}", s / 60, s % 60)
            };
            let linha = Linha {
                apagada: !andando && ms > 0,
                ..forte(texto, se(13.0, 17.0))
            };
            com(if p { Figura::Nenhuma } else { Figura::Icone('\u{E916}', 18.0) }, vec![linha])
        }
        "tarefas" => {
            let (n, primeira) = &l.tarefas;
            let numero = forte(n.to_string(), se(16.0, 18.0));
            if p {
                return com(Figura::Nenhuma, vec![numero, sutil("tarefas", 9.0)]);
            }
            let texto = if *n == 0 { "Nada pendente" } else { primeira };
            com(Figura::Texto(numero), vec![sutil(texto, 12.0)])
        }
        "notas" => icone('\u{E70B}', 20.0, sutil(if l.nota.is_empty() { "Notas" } else { &l.nota }, 12.0)),
        "tempo" => {
            let total = forte(duracao(l.tempo), se(11.0, 16.0));
            let linhas = if p { vec![total] } else { vec![total, sutil("hoje", 10.0)] };
            com(Figura::Icone('\u{E7F4}', se(15.0, 18.0)), linhas)
        }
        "cpu" => medidor(l.cpu, numero(l.cpu), if g { "Processador" } else { "CPU" }),
        "ram" => medidor(l.ram, numero(l.ram), "Memória"),
        "bateria" => {
            let texto = l.bateria.map_or("—".into(), |(n, tomada)| format!("{n}{}", if tomada { "+" } else { "" }));
            medidor(l.bateria.map(|b| b.0 as f32), texto, "Bateria")
        }
        "rede" => {
            let t = se(10.0, 12.0);
            // No pequeno, "↓2,5M"
            let numero = |seta, v| match velocidade(v).split_once(' ') {
                Some((n, unidade)) if p => format!("{seta}{n}{}", &unidade[..1]),
                _ => format!("{seta} {}", velocidade(v)),
            };
            com(Figura::Nenhuma, vec![forte(numero('↓', l.rede.0), t), sutil(numero('↑', l.rede.1), t)])
        }
        "internet" => {
            let i = &l.internet;
            let onde = if g && i.sem_fio() && !i.nome.is_empty() { &i.nome } else { i.por_onde() };
            let mut linhas = vec![forte(i.estado(), 12.0)];
            if i.internet != crate::rede::Internet::Desconectado {
                linhas.push(sutil(onde, 11.0));
            }
            com(Figura::Icone(i.glifo(), 20.0), if p { vec![] } else { linhas })
        }
        "escuro" => chave(l.escuro, '\u{E708}', "Modo escuro"),
        "desempenho" => chave(l.alto_desempenho, '\u{E945}', "Desempenho"),
        "leve" => chave(l.leve, '\u{E734}', "Modo leve"),
        "gratis" => {
            let (nome, resto) = match l.gratis.as_deref() {
                None => ("Jogos grátis", "procurando..."),
                Some([]) => ("Jogos grátis", "nenhum agora"),
                Some([um]) => (um.as_str(), "grátis na Epic"),
                Some([um, ..]) => (um.as_str(), "e outro, grátis"),
            };
            com(
                Figura::Icone('\u{E7FC}', se(20.0, 18.0)),
                if p { vec![] } else { vec![normal(nome, 12.0), sutil(resto, 10.0)] },
            )
        }
        "ar" => {
            let (graus, resto) = match &l.ar {
                None => ("Ar".to_string(), "clique para abrir".to_string()),
                Some(e) if !e.ligado => (
                    if p { "desl." } else { "Desligado" }.into(),
                    e.ambiente.map_or("ar-condicionado".into(), |a| format!("ambiente {a}°")),
                ),
                Some(e) => {
                    let modo = crate::ar::MODOS[e.o_modo()].1;
                    (format!("{}°", e.graus), e.ambiente.map_or(modo.to_string(), |a| format!("{modo} · {a}° aqui")))
                }
            };
            let graus = forte(graus, se(12.0, 14.0));
            Quadro {
                aceso: l.ar.is_some_and(|e| e.ligado),
                ..com(
                    Figura::Icone('\u{E9CA}', se(16.0, 18.0)),
                    if p { vec![graus] } else { vec![graus, sutil(resto, 10.0)] },
                )
            }
        }
        "busca" => icone('\u{E721}', 20.0, sutil("Pesquisar", 13.0)),
        "downloads" => icone('\u{E896}', 20.0, normal("Downloads", 13.0)),
        "capturas" => icone('\u{E722}', 20.0, normal(if g { "Capturas de tela" } else { "Capturas" }, 13.0)),
        "lixeira" => {
            let quantos = match l.lixeira {
                None => String::new(),
                Some(0) => "vazia".into(),
                Some(n) if p => n.to_string(),
                Some(1) => "1 item".into(),
                Some(n) => format!("{n} itens"),
            };
            let linhas = if p {
                vec![sutil(quantos, 10.0)]
            } else {
                vec![normal("Lixeira", 13.0), sutil(quantos, 12.0)]
            };
            com(Figura::Icone('\u{E74D}', se(17.0, 18.0)), linhas)
        }
        "tocando" => {
            let (titulo, artista, tocando) = l.musica.clone().unwrap_or_default();
            let tocar = if tocando { '\u{E769}' } else { '\u{E768}' };
            let y = |lado: f32| (48.0 - lado) / 2.0;
            let disco = |onde| l.capa.map(|capa| Disco { onde, tocando, capa });
            if let Some(d) = disco(rect(4.0, 4.0, 40.0, 40.0)).filter(|_| p) {
                return Quadro {
                    disco: Some(d),
                    ..Default::default()
                };
            }
            if p {
                return Quadro {
                    botoes: vec![(Botao::Tocar, tocar, rect(7.0, 7.0, 34.0, 34.0))],
                    ..Default::default()
                };
            }
            let titulo = if titulo.is_empty() { "Nada tocando".into() } else { titulo };
            let mut linhas = vec![forte(titulo, 12.0)];
            if !artista.is_empty() {
                linhas.push(sutil(artista, 11.0));
            }
            let largura = crate::dock::largura_do_widget(tamanho, false);
            let b = |n: f32| rect(largura - 6.0 - 28.0 * n, y(28.0), 28.0, 28.0);
            let botoes = if g {
                vec![
                    (Botao::Anterior, '\u{E892}', b(3.0)),
                    (Botao::Tocar, tocar, b(2.0)),
                    (Botao::Proxima, '\u{E893}', b(1.0)),
                ]
            } else {
                vec![(Botao::Tocar, tocar, b(1.0))]
            };
            // O disco já toca e pausa: sem esse botão sobra lugar para o nome
            let disco = disco(rect(7.0, y(36.0), 36.0, 36.0));
            let botoes = match (disco, g) {
                (None, _) => botoes,
                (_, false) => vec![],
                (_, true) => vec![(Botao::Anterior, '\u{E892}', b(2.0)), (Botao::Proxima, '\u{E893}', b(1.0))],
            };
            Quadro {
                linhas,
                botoes,
                disco,
                ..Default::default()
            }
        }
        "sistema" => {
            let um = |nome: &str, v| vec![forte(numero(v) + "%", if p { 11.0 } else { 14.0 }), sutil(nome, 9.0)];
            let todos = [um("CPU", l.cpu), um("RAM", l.ram), um("GPU", l.gpu)];
            if p {
                return medidor(l.cpu, numero(l.cpu), "CPU");
            }
            Quadro {
                colunas: todos.into_iter().take(if g { 3 } else { 2 }).collect(),
                ..Default::default()
            }
        }
        "fotos" => match l.foto {
            Some(serie) => com(Figura::Foto(serie), vec![]),
            None => icone('\u{E8B9}', 20.0, normal("Fotos", 13.0)),
        },
        "volume" => {
            let mudo = l.volume.is_some_and(|v| v.1);
            let texto = match l.volume {
                None => "—".into(),
                Some((_, true)) => "mudo".into(),
                Some((n, _)) => format!("{:.0}%", n * 100.0),
            };
            let linha = if p { sutil(texto, 10.0) } else { forte(texto, 13.0) };
            com(Figura::Icone(if mudo { '\u{E74F}' } else { '\u{E767}' }, se(16.0, 18.0)), vec![linha])
        }
        "clima" => {
            let (simbolo, graus, resto) = match &l.clima {
                Clima::SemCidade => ("☁", None, if g { "Clique e escolha a cidade" } else { "Sua cidade?" }.to_string()),
                Clima::Buscando => ("☁", None, "Buscando...".into()),
                Clima::NaoAchei => ("☁", None, if g { "Cidade não encontrada" } else { "Não achei" }.into()),
                Clima::SemConexao => ("☁", None, "Sem conexão".into()),
                Clima::Pronto {
                    cidade,
                    graus,
                    codigo,
                    maxima,
                    minima,
                } => {
                    let (s, d) = tempo(*codigo);
                    let faixa = if g {
                        format!("{cidade} · {d} · {minima:.0}° a {maxima:.0}°")
                    } else {
                        format!("{minima:.0}° a {maxima:.0}°")
                    };
                    (s, Some(*graus), faixa)
                }
            };
            let graus = forte(graus.map_or("--°".into(), |v| format!("{v:.0}°")), se(12.0, 16.0));
            let simbolo = Figura::Texto(normal(simbolo, se(15.0, 22.0)));
            Quadro {
                ceu: Some((h.h as u32 * 60 + h.m as u32, l.sol.unwrap_or(crate::ceu::SEM_CIDADE))),
                ..com(simbolo, if p { vec![graus] } else { vec![graus, sutil(resto, 10.0)] })
            }
        }
        _ => Quadro::default(),
    }
}

/// O desenho de um widget grande, para os que têm um.
fn bloco(tipo: &str, l: &Leituras) -> Option<Quadro> {
    let h = l.agora;
    let volta = |h: u16, m: u16| ((h % 12) as f32 / 12.0 + m as f32 / 720.0, m as f32 / 60.0);
    let so = |b: Bloco| Quadro {
        bloco: Some(b),
        ..Default::default()
    };
    Some(match tipo {
        "sistema" => {
            let um = |nome, v: Option<f32>| (nome, v.unwrap_or(0.0) / 100.0, v.map_or("--".into(), |v| format!("{v:.0}%")));
            so(Bloco::Aneis(vec![um("CPU", l.cpu), um("RAM", l.ram), um("GPU", l.gpu)]))
        }
        "mundo" => {
            let cidades = ["Nova York", "Londres", "Tóquio"].into_iter().zip(l.mundo);
            let um = |(nome, (h, m)): (&'static str, (u16, u16))| {
                let (a, b) = volta(h, m);
                (nome, a, b, format!("{h:02}:{m:02}"), (6..18).contains(&h))
            };
            so(Bloco::Relogios(cidades.map(um).collect()))
        }
        "calendario" => so(Bloco::Mes {
            ano: h.ano,
            mes: h.mes,
            hoje: h.dia,
        }),
        "relogio" => so(Bloco::Hora(format!("{:02}:{:02}", h.h, h.m), crate::texto::data(h.semana, h.dia, h.mes))),
        "clima" => {
            let Clima::Pronto {
                cidade,
                graus,
                codigo,
                maxima,
                minima,
            } = &l.clima
            else {
                return None; // sem a cidade ou sem resposta, o pequeno já explica
            };
            let (simbolo, nome) = tempo(*codigo);
            // A lista vem do começo do dia: daqui em diante é o que interessa
            let onde = l.horas.iter().position(|x| (x.0, x.1) == (h.dia, h.h)).map_or(l.horas.len(), |i| i + 1);
            let horas = l.horas[onde..].iter().step_by(2).take(6);
            Quadro {
                ceu: Some((h.h as u32 * 60 + h.m as u32, l.sol.unwrap_or(crate::ceu::SEM_CIDADE))),
                ..so(Bloco::Clima {
                    cidade: cidade.clone(),
                    simbolo,
                    graus: format!("{graus:.0}°"),
                    resto: format!("{nome} · {minima:.0}° a {maxima:.0}°"),
                    horas: horas.map(|x| (format!("{:02}h", x.1), tempo(x.3).0, format!("{:.0}°", x.2))).collect(),
                })
            }
        }
        "tocando" => {
            let (titulo, artista, tocando) = l.musica.clone().unwrap_or_default();
            let titulo = if titulo.is_empty() { "Nada tocando".into() } else { titulo };
            let b = |x: f32, lado: f32| rect(x, 68.0 + (36.0 - lado) / 2.0, lado, lado);
            Quadro {
                botoes: vec![
                    (Botao::Anterior, '\u{E892}', b(114.0, 32.0)),
                    (Botao::Tocar, if tocando { '\u{E769}' } else { '\u{E768}' }, b(150.0, 36.0)),
                    (Botao::Proxima, '\u{E893}', b(190.0, 32.0)),
                ],
                disco: l.capa.map(|capa| Disco {
                    onde: rect(12.0, 12.0, 92.0, 92.0),
                    tocando,
                    capa,
                }),
                ..so(Bloco::Musica(titulo, artista))
            }
        }
        _ => return None,
    })
}
/// As temperaturas de hora em hora, hoje e amanhã: o dia, a hora, os graus e o código.
pub fn ler_horas(json: &str) -> Vec<(u16, u16, f64, i64)> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let h = &v["hourly"];
    let vazia = vec![];
    let quando = h["time"].as_array().unwrap_or(&vazia).iter().enumerate();
    quando
        .filter_map(|(i, t)| {
            // 2027-01-01T13:00
            let t = t.as_str()?;
            Some((
                t.get(8..10)?.parse().ok()?,
                t.get(11..13)?.parse().ok()?,
                h["temperature_2m"][i].as_f64()?,
                h["weather_code"][i].as_i64()?,
            ))
        })
        .collect()
}
/// Para o céu do painel: o desenho, os graus e o resto.
pub fn resumo(c: &Clima) -> (String, String, String) {
    let so = |t: &str| (String::new(), String::new(), t.to_string());
    match c {
        Clima::SemCidade => so("Clique e escolha a cidade"),
        Clima::Buscando => so("Buscando o tempo..."),
        Clima::NaoAchei => so("Cidade não encontrada"),
        Clima::SemConexao => so("Sem conexão"),
        Clima::Pronto {
            cidade,
            graus,
            codigo,
            maxima,
            minima,
        } => {
            let (s, _) = tempo(*codigo);
            (s.into(), format!("{graus:.0}°"), format!("{cidade} · {minima:.0}° a {maxima:.0}°"))
        }
    }
}
/// A primeira cidade encontrada: latitude, longitude e nome.
pub fn ler_lugar(json: &str) -> Option<Option<(f64, f64, String)>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let Some(r) = v["results"].get(0) else { return Some(None) };
    Some(Some((r["latitude"].as_f64()?, r["longitude"].as_f64()?, r["name"].as_str()?.to_string())))
}
pub fn ler_tempo(json: &str, cidade: String) -> Option<Clima> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(Clima::Pronto {
        cidade,
        graus: v["current"]["temperature_2m"].as_f64()?,
        codigo: v["current"]["weather_code"].as_i64()?,
        maxima: v["daily"]["temperature_2m_max"][0].as_f64()?,
        minima: v["daily"]["temperature_2m_min"][0].as_f64()?,
    })
}
/// Para pôr o nome da cidade num endereço.
pub fn codificar(texto: &str) -> String {
    let limpo = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    texto.bytes().map(|b| if limpo(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Quantas tarefas faltam e a primeira delas.
pub fn ler_tarefas(json: &str) -> (usize, String) {
    let v: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let vazia = vec![];
    let mut faltam = v.as_array().unwrap_or(&vazia).iter().filter(|t| t["Feita"].as_bool() != Some(true));
    let primeira = faltam.next().map(|t| t["Texto"].as_str().unwrap_or_default().to_string());
    (faltam.count() + primeira.is_some() as usize, primeira.unwrap_or_default())
}

/// Quanto cada app ficou na frente hoje, no mesmo arquivo que o balão da Central lê.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct TempoDeTela {
    pub data: String,
    pub apps: std::collections::BTreeMap<String, u32>,
}
impl TempoDeTela {
    /// O que está guardado, se for de hoje; senão começa do zero.
    pub fn ler(json: &str, hoje: &str) -> TempoDeTela {
        let guardado: Option<TempoDeTela> = serde_json::from_str(json).ok();
        guardado.filter(|t| t.data == hoje).unwrap_or(TempoDeTela {
            data: hoje.into(),
            ..Default::default()
        })
    }
    pub fn total(&self) -> u32 {
        self.apps.values().sum()
    }
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const TODOS: [&str; 27] = [
        "sistema",
        "fotos",
        "internet",
        "relogio",
        "analogico",
        "data",
        "mundo",
        "pomodoro",
        "cronometro",
        "tarefas",
        "notas",
        "calendario",
        "tempo",
        "cpu",
        "ram",
        "rede",
        "bateria",
        "escuro",
        "desempenho",
        "leve",
        "busca",
        "downloads",
        "capturas",
        "lixeira",
        "tocando",
        "volume",
        "clima",
    ];
    fn textos(q: &Quadro) -> Vec<&str> {
        q.linhas.iter().map(|l| l.texto.as_str()).collect()
    }
    #[test]
    fn todo_widget_mostra_algo_em_todo_tamanho() {
        for t in TODOS {
            assert!(crate::dock::nome_do_widget(t).is_some(), "{t}");
            for tamanho in ["P", "M", "G"] {
                assert_ne!(quadro(t, tamanho, &Leituras::default()), Quadro::default(), "{t} {tamanho}");
            }
        }
    }
    #[test]
    fn blocos_grandes() {
        let mut l = Leituras {
            clima: ler_tempo(
                r#"{"current":{"temperature_2m":21.4,"weather_code":2},"daily":{"temperature_2m_max":[29.0],"temperature_2m_min":[18.0]}}"#,
                "Natal".into(),
            )
            .unwrap(),
            horas: ler_horas(
                r#"{"hourly":{"time":["2027-01-01T13:00","2027-01-01T14:00","2027-01-01T15:00","x"],"temperature_2m":[20.0,21.0,22.0,1.0],"weather_code":[0,1,2,3]}}"#,
            ),
            ..Default::default()
        };
        (l.agora.dia, l.agora.h) = (1, 13);
        assert_eq!(l.horas.len(), 3);
        for t in TODOS.iter().filter(|t| crate::dock::tem_bloco(t)) {
            let (w, h) = crate::dock::medidas_do_widget(t, "X", false, true);
            let q = quadro(t, "X", &l);
            assert!(q.bloco.is_some() && h > 100.0, "{t}");
            assert!(q.botoes.iter().all(|b| b.2.right() < w && b.2.bottom() < h));
        }
        let Some(Bloco::Clima { horas, graus, .. }) = quadro("clima", "X", &l).bloco else {
            panic!()
        };
        assert_eq!((graus.as_str(), horas[0].0.as_str(), horas.len()), ("21°", "14h", 1));
        assert!(quadro("clima", "X", &Leituras::default()).bloco.is_none(), "sem cidade, o texto de sempre");
    }
    #[test]
    fn o_disco_toca_e_pausa() {
        let l = Leituras {
            musica: Some(("a".into(), "b".into(), true)),
            capa: Some(3),
            ..Default::default()
        };
        for t in ["P", "M", "G"] {
            let q = quadro("tocando", t, &l);
            let r = q.disco.unwrap().onde;
            assert_eq!(q.botao_em(r.cx(), r.cy()), Some(Botao::Tocar), "{t}");
            assert!(r.right() <= crate::dock::largura_do_widget(t, false) && q.botoes.iter().all(|b| b.2.x > r.right() + 60.0));
        }
        assert!(quadro("tocando", "G", &Leituras::default()).disco.is_none());
    }
    #[test]
    fn relogio_e_data() {
        let l = Leituras {
            agora: Hora {
                ano: 2027,
                mes: 12,
                dia: 25,
                semana: 5,
                h: 9,
                m: 5,
                s: 7,
            },
            ..Default::default()
        };
        assert_eq!(textos(&quadro("relogio", "P", &l)), ["09:05"]);
        assert_eq!(textos(&quadro("relogio", "M", &l)), ["09:05", "sex, 25 dez"]);
        assert_eq!(textos(&quadro("relogio", "G", &l)), ["09:05:07", "sexta-feira, 25 de dezembro"]);
        assert_eq!(textos(&quadro("calendario", "P", &l)), ["sex", "25"]);
    }
    #[test]
    fn numeros() {
        assert_eq!(
            (velocidade(512.0 * 1024.0), velocidade(2.5 * 1024.0 * 1024.0)),
            ("512 KB/s".into(), "2,5 MB/s".into())
        );
        assert_eq!((duracao(59), duracao(3 * 3600 + 5 * 60)), ("0m".into(), "3h 05m".into()));
        let mut l = Leituras {
            cronometro: (3_661_999, true),
            ..Default::default()
        };
        assert_eq!(textos(&quadro("cronometro", "P", &l)), ["1:01:01"]);
        l.rede = (2.5 * 1024.0 * 1024.0, 0.0);
        assert_eq!(textos(&quadro("rede", "P", &l)), ["↓2,5M", "↑0K"]);
        assert_eq!((ritmo("cronometro", "P", &l), ritmo("pomodoro", "P", &l), ritmo("volume", "P", &l)), (1, 0, 0));
        l.pomodoro = Pomodoro {
            resta_ms: 0,
            pausa: true,
            andando: true,
        };
        assert_eq!(quadro("pomodoro", "P", &l).figura, Figura::Anel(1.0, "00:00".into(), 40.0));
    }
    #[test]
    fn ar_no_dock() {
        let mut l = Leituras::default();
        assert_eq!(textos(&quadro("ar", "P", &l)), ["Ar"]);
        let mut e = crate::ar::Estado {
            ligado: true,
            modo: 1,
            graus: 23,
            ambiente: Some(27),
            ..Default::default()
        };
        l.ar = Some(e);
        assert_eq!((textos(&quadro("ar", "M", &l)), quadro("ar", "M", &l).aceso), (vec!["23°", "Frio · 27° aqui"], true));
        e.ligado = false;
        l.ar = Some(e);
        assert_eq!(textos(&quadro("ar", "M", &l)), ["Desligado", "ambiente 27°"]);
    }
    #[test]
    fn programa_no_dock() {
        let t = crate::minimizados::endereco("C:\\bat.exe", "1");
        let mut l = Leituras::default();
        let mut com = |dica: &str, tamanho: &str| {
            let a = AppVisto {
                nome: "Bat".into(),
                dica: dica.into(),
                serie: 3,
                aberto: true,
                aparelho: dica.contains("Fone").then_some('F'),
            };
            l.apps.insert(t.clone(), a);
            quadro(&t, tamanho, &l)
        };
        assert_eq!(com("Mouse: 80%", "P").figura, Figura::Anel(0.8, "80".into(), 40.0));
        assert_eq!(textos(&com("80%", "M")), ["Bat"]);
        assert_eq!(com("Mouse: 80%\nFone: 60%", "M").colunas.len(), 2);
        assert_eq!(textos(&com("Mouse: 80%\nFone: 60%", "P")), ["80%", "60%"]);
        assert_eq!(com("Fone: 60%", "P").figura, Figura::AnelComIcone(0.6, 'F', 31.0));
        assert_eq!(textos(&com("Fone: 60%", "P")), ["60%"]);
        assert_eq!(textos(&com("Fone: 60%", "M")), ["60%", "Fone"]);
        assert_eq!(com("Tudo certo", "P").figura, Figura::Imagem(30.0, 3));
        assert_eq!(textos(&quadro(&t, "M", &Leituras::default())), ["", "fechado"]);
        assert_eq!(ritmo(&t, "M", &Leituras::default()), 20);
    }
    #[test]
    fn clima() {
        assert_eq!(codificar("São Paulo"), "S%C3%A3o%20Paulo");
        assert_eq!(ler_lugar(r#"{"generationtime_ms":1}"#), Some(None));
        let (lat, _, nome) = ler_lugar(r#"{"results":[{"latitude":-22.9,"longitude":-47.06,"name":"Campinas"}]}"#)
            .unwrap()
            .unwrap();
        assert_eq!((lat, nome.as_str()), (-22.9, "Campinas"));
        let c = ler_tempo(
            r#"{"current":{"temperature_2m":27.6,"weather_code":2},"daily":{"temperature_2m_max":[31.2],"temperature_2m_min":[19.8]}}"#,
            nome,
        );
        let l = Leituras {
            clima: c.unwrap(),
            ..Default::default()
        };
        assert_eq!(textos(&quadro("clima", "G", &l)), ["28°", "Campinas · Poucas nuvens · 20° a 31°"]);
        assert!(ler_lugar("<html>").is_none());
    }
    #[test]
    fn arquivos() {
        assert_eq!(
            ler_tarefas(r#"[{"Texto":"a","Feita":true},{"Texto":"b","Feita":false},{"Texto":"c","Feita":false}]"#),
            (2, "b".into())
        );
        assert_eq!(ler_tarefas(""), (0, "".into()));
        let mut t = TempoDeTela::ler(r#"{"Data":"2026-12-25","Apps":{"chrome":60}}"#, "2026-12-25");
        *t.apps.entry("code".into()).or_default() += 5;
        assert_eq!((t.total(), TempoDeTela::ler(&t.json(), "2026-12-26").total()), (65, 0));
    }
}
