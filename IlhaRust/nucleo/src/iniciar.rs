//! O menu Iniciar próprio e o lançador em tela cheia: cores, o lugar de cada coisa, busca e teclado.
use crate::config::Config;
use crate::cores::{banho, escolher_claro, paleta, tom, Sistema};
use crate::estado::Area;
use crate::estilo::Iniciar;
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub nome: String,
    pub comando: String,
    pub argumentos: String,
    /// Imagem de capa do jogo.
    pub capa: Option<String>,
    /// De onde sai o ícone quando não é do próprio comando.
    pub icone: Option<String>,
    /// Quantas vezes a pessoa já o abriu, pelas contas do Windows.
    pub usos: u32,
}
impl App {
    pub fn novo(nome: impl Into<String>, comando: impl Into<String>) -> App {
        App {
            nome: nome.into(),
            comando: comando.into(),
            argumentos: String::new(),
            capa: None,
            icone: None,
            usos: 0,
        }
    }
    pub fn imagem(&self) -> &str {
        self.capa.as_deref().or(self.icone.as_deref()).unwrap_or(&self.comando)
    }
}

/// Desinstaladores, manuais e atalhos de site não são apps.
pub fn serve(nome: &str, id: &str) -> bool {
    const FORA: [&str; 12] = [
        "uninstall",
        "desinstalar",
        "remover",
        "readme",
        "leia-me",
        "help",
        "ajuda",
        "website",
        "license",
        "licença",
        "release notes",
        "documentation",
    ];
    let n = nome.to_lowercase();
    !n.is_empty() && !id.is_empty() && !id.to_lowercase().starts_with("http") && !FORA.iter().any(|f| n.contains(f))
}
/// Sem acentos e em minúsculas, para "musica" achar "Música".
pub fn simples(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}
/// Quem começa com o que foi digitado vem primeiro, depois quem tem uma palavra que começa, depois o resto.
/// Entre iguais, o mais usado.
pub fn procurar(apps: &[App], texto: &str) -> Vec<App> {
    let t = simples(texto.trim());
    let mut achados: Vec<(u8, &App)> = apps
        .iter()
        .filter_map(|a| {
            let n = simples(&a.nome);
            let nota = match () {
                _ if n.starts_with(&t) => 0,
                _ if n.split([' ', '-', '(']).any(|p| p.starts_with(&t)) => 1,
                _ if n.contains(&t) => 2,
                _ => return None,
            };
            Some((nota, a))
        })
        .collect();
    achados.sort_by_key(|a| (a.0, std::cmp::Reverse(a.1.usos)));
    achados.into_iter().map(|a| a.1.clone()).collect()
}
/// O Windows guarda os nomes dos programas usados com as letras trocadas (A vira N, B vira O...).
pub fn destrocar(nome: &str) -> String {
    let gira = |c: char, a: u8| ((c as u8 - a + 13) % 26 + a) as char;
    nome.chars()
        .map(|c| match c {
            'a'..='z' => gira(c, b'a'),
            'A'..='Z' => gira(c, b'A'),
            c => c,
        })
        .collect()
}
/// Quantas vezes o programa foi aberto, no registro que o Windows guarda dele.
pub fn vezes(dados: &[u8]) -> u32 {
    dados.get(4..8).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap_or_default()))
}
/// Os valores de uma chave num arquivo da Steam: `"name"  "Valor"`.
pub fn valores_da_steam(texto: &str, chave: &str) -> Vec<String> {
    let procura = format!("\"{chave}\"");
    texto
        .lines()
        .filter_map(|l| {
            let resto = l.trim().strip_prefix(&procura)?.trim();
            Some(resto.strip_prefix('"')?.strip_suffix('"')?.replace("\\\\", "\\"))
        })
        .collect()
}

// ---------------------------------------------------------------- menu em lista

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub fundo: Color,
    pub lateral: Color,
    pub texto: Color,
    pub texto_lateral: Color,
    pub realce: Color,
    pub texto_realce: Color,
    pub borda: Color,
    pub raio: f32,
    pub duas: bool,
    pub linha: f32,
    pub letra: f32,
    pub fonte: Option<&'static str>,
    /// Os apps em grade, com a busca em cima, em vez da lista: o menu da Ilha.
    pub grade: bool,
}
pub fn visual(i: Iniciar, c: &Config, s: Sistema, destaque: Color) -> Visual {
    let base = Visual {
        fundo: Color::WHITE,
        lateral: Color::WHITE,
        texto: rgb(0x1A1A1A),
        texto_lateral: Color::WHITE,
        realce: rgb(0xCFE6FF),
        texto_realce: Color::BLACK,
        borda: Color::BLACK,
        raio: 0.0,
        duas: true,
        linha: 36.0,
        letra: 13.0,
        fonte: None,
        grade: false,
    };
    match i {
        Iniciar::Sete => Visual {
            lateral: rgb(0x1B3F6E).alpha(0.9),
            borda: rgb(0x8FB8E3),
            raio: 8.0,
            ..base
        },
        Iniciar::Retro => Visual {
            fundo: rgb(0xC0C0C0),
            lateral: rgb(0xC0C0C0),
            texto: Color::BLACK,
            texto_lateral: Color::BLACK,
            realce: rgb(0x000080),
            texto_realce: Color::WHITE,
            borda: Color::WHITE,
            duas: false,
            linha: 30.0,
            letra: 12.0,
            fonte: Some("Tahoma"),
            ..base
        },
        Iniciar::Xp => Visual {
            lateral: rgb(0xD3E5FA),
            texto_lateral: rgb(0x1E3C7B),
            realce: rgb(0x316AC5),
            texto_realce: Color::WHITE,
            borda: rgb(0x0A5FDC),
            raio: 6.0,
            fonte: Some("Tahoma"),
            ..base
        },
        Iniciar::Dez => Visual {
            fundo: rgb(0x1F1F1F),
            lateral: rgb(0x2B2B2B),
            texto: Color::WHITE,
            realce: rgb(0x005A9E),
            texto_realce: Color::WHITE,
            borda: rgb(0x3A3A3A),
            ..base
        },
        Iniciar::Terminal => Visual {
            fundo: Color::BLACK,
            lateral: rgb(0x050F08),
            texto: rgb(0x00FF66),
            texto_lateral: rgb(0x00FF66),
            realce: rgb(0x00FF66),
            texto_realce: Color::BLACK,
            borda: rgb(0x00C853),
            fonte: Some("Cascadia Mono"),
            ..base
        },
        _ => {
            let (fundo, lateral, texto) = match (paleta(c), escolher_claro(c, s)) {
                (Some(p), _) => (rgb(p.2), rgb(p.3), rgb(p.4)),
                (None, true) => (rgb(0xF5F5F7), rgb(0xE9E9EE), rgb(0x1C1C1E)),
                (None, false) => (rgb(0x1C1C1E), rgb(0x26262A), Color::WHITE),
            };
            // Com uma cor escolhida, o rodapé é a mesma um tom mais claro
            let (fundo, lateral) = banho(c, s).map_or((fundo, lateral), |m| {
                let t = tom(m, escolher_claro(c, s));
                (t, t.mix(texto, 0.06))
            });
            Visual {
                fundo: fundo.alpha(0.96),
                lateral: lateral.alpha(0.96),
                texto,
                texto_lateral: texto,
                realce: destaque.alpha(0.33),
                texto_realce: texto,
                borda: texto.alpha(0.19),
                raio: 22.0,
                grade: true,
                ..base
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    App(usize),
    Todos,
    Busca,
    Pasta(usize),
    Executar,
    Desligar,
    /// Reiniciar, suspender, bloquear e sair.
    Energia,
    /// O círculo que abre as cores do vidro.
    Cores,
    /// Com elas abertas: todas as cores numa faixa, e a volta para a do estilo.
    Matiz,
    SemCor,
    /// No painel da música: voltar, tocar e avançar; e a capa, que abre a tela da música.
    Musica(u8),
    Capa,
}
/// Nome e o que abrir. No Retrô só cabem as marcadas.
pub const PASTAS: [(&str, &str, bool); 7] = [
    ("Documentos", "shell:Personal", true),
    ("Imagens", "shell:My Pictures", false),
    ("Músicas", "shell:My Music", false),
    ("Downloads", "shell:Downloads", false),
    ("Computador", "shell:MyComputerFolder", false),
    ("Painel de Controle", "control.exe", false),
    ("Configurações", "ms-settings:", true),
];
pub const FAIXA_RETRO: f32 = 24.0;
pub const LATERAL: f32 = 190.0;

pub const COLUNAS: usize = 6;
const CELULA: f32 = 94.0;
const FILEIRAS: usize = 3;
/// Altura do rodapé, com o nome da pessoa e os atalhos.
pub const RODAPE: f32 = 58.0;

pub fn colunas(v: &Visual) -> usize {
    if v.grade {
        COLUNAS
    } else {
        1
    }
}
pub fn tamanho(v: &Visual) -> (f32, f32) {
    if v.grade {
        (644.0, 112.0 + CELULA * FILEIRAS as f32 + 8.0 + RODAPE)
    } else if v.duas {
        (500.0, 540.0)
    } else {
        (290.0, 480.0)
    }
}
/// A parte da lista que rola.
pub fn area_da_lista(v: &Visual, (w, h): (f32, f32)) -> Rect {
    if v.grade {
        rect(22.0, 112.0, w - 44.0, h - 112.0 - 8.0 - RODAPE)
    } else if v.duas {
        rect(8.0, 8.0, w - LATERAL - 16.0, h - 8.0 - 98.0)
    } else {
        let embaixo = 42.0 + v.linha * 5.0 + 24.0;
        rect(FAIXA_RETRO + 6.0, 6.0, w - FAIXA_RETRO - 12.0, h - 6.0 - embaixo - 6.0)
    }
}
/// Quantos apps aparecem de uma vez, em linhas inteiras.
pub fn cabem(v: &Visual, t: (f32, f32)) -> usize {
    if v.grade {
        return ((area_da_lista(v, t).h / CELULA) as usize).max(1) * COLUNAS;
    }
    (area_da_lista(v, t).h / v.linha) as usize
}
/// Até onde dá para rolar, sempre em linhas inteiras.
pub fn rolar(v: &Visual, t: (f32, f32), n: usize, para: usize) -> usize {
    let c = colunas(v);
    let ultima = n.div_ceil(c) * c;
    (para / c * c).min(ultima.saturating_sub(cabem(v, t)))
}
/// Onde o menu da Ilha abre.
pub const POSICOES: [(&str, &str); 5] = [
    ("Automatico", "Automático"),
    ("Centro", "No meio da tela"),
    ("Embaixo", "Embaixo, no meio"),
    ("Esquerda", "Embaixo, à esquerda"),
    ("Ilha", "Embaixo da ilha"),
];
/// O canto do menu, em pixels, e se ele desce de cima. `livre`: a tela sem as barras; `botao`: o Iniciar do dock,
/// se está à vista; `ilha`: onde a ilha termina, contando do topo da tela.
pub fn canto(onde: &str, (w, h): (i32, i32), livre: Area, botao: Option<[f32; 4]>, ilha: i32, folga: i32) -> ((i32, i32), bool) {
    let (l, t, r, b) = livre;
    let prender = |v: i32, de: i32, ate: i32| v.clamp(de + folga, (ate - folga).max(de + folga));
    let (meio_x, embaixo) = ((l + r - w) / 2, b - folga - h);
    let (x, y, desce) = match (onde, botao) {
        ("Centro", _) => (meio_x, (t + b - h) / 2, false),
        ("Embaixo", _) => (meio_x, embaixo, false),
        ("Esquerda", _) => (l + folga, embaixo, false),
        ("Ilha", _) => (meio_x, ilha + folga, true),
        // Em cima do botão; com o dock de lado, ao lado dele
        (_, Some([bx, by, bw, bh])) => {
            let (cx, cy) = ((bx + bw / 2.0) as i32, (by + bh / 2.0) as i32);
            if cx < l {
                (l + folga, cy - h / 2, false)
            } else if cx > r {
                (r - folga - w, cy - h / 2, false)
            } else {
                (cx - w / 2, embaixo, false)
            }
        }
        _ => (meio_x, embaixo, false),
    };
    ((prender(x, l, r - w), prender(y, t, b - h)), desce)
}
/// Os atalhos do rodapé, da direita para a esquerda, depois do botão de desligar.
const ATALHOS: [usize; 4] = [6, 3, 1, 0];

/// Ao lado dos apps, com uma música tocando: quanto o menu da Ilha alarga, e o que se clica ali.
pub const LADO_DA_MUSICA: f32 = 220.0;
pub fn da_musica((w, _): (f32, f32)) -> Vec<(Alvo, Rect)> {
    let (x, lado) = (w + 4.0, LADO_DA_MUSICA - 26.0);
    let meio = x + lado / 2.0;
    vec![
        (Alvo::Capa, rect(x, 24.0, lado, lado)),
        (Alvo::Musica(0), rect(meio - 64.0, 24.0 + lado + 62.0, 36.0, 36.0)),
        (Alvo::Musica(1), rect(meio - 20.0, 24.0 + lado + 60.0, 40.0, 40.0)),
        (Alvo::Musica(2), rect(meio + 28.0, 24.0 + lado + 62.0, 36.0, 36.0)),
    ]
}
/// A faixa das cores, no lugar do título, e o círculo que tira a cor.
pub fn das_cores() -> [(Alvo, Rect); 2] {
    [(Alvo::SemCor, rect(28.0, 76.0, 26.0, 26.0)), (Alvo::Matiz, rect(66.0, 76.0, 420.0, 26.0))]
}
/// A cor num ponto da faixa, de 0 a 1.
pub fn matiz(onde: f32) -> Color {
    // De seis em seis graus: arrastando, a cor não muda a cada pixel
    Color::from_hsl((onde.clamp(0.0, 0.99) * 60.0).round() * 6.0, 0.72, 0.5)
}

fn dispor_grade(v: &Visual, t: (f32, f32), n: usize, rolagem: usize) -> Vec<(Alvo, Rect)> {
    let l = area_da_lista(v, t);
    let w = l.w / COLUNAS as f32;
    let celula = |i: usize| rect(l.x + (i % COLUNAS) as f32 * w, l.y + (i / COLUNAS) as f32 * CELULA, w, CELULA);
    let mut a: Vec<(Alvo, Rect)> = (rolagem..n.min(rolagem + cabem(v, t))).map(|i| (Alvo::App(i), celula(i - rolagem))).collect();
    a.push((Alvo::Busca, rect(22.0, 20.0, t.0 - 44.0, 42.0)));
    a.push((Alvo::Todos, rect(t.0 - 22.0 - 118.0, 74.0, 118.0, 30.0)));
    let y = t.1 - RODAPE + 10.0;
    let mut x = t.0 - 18.0 - 38.0;
    a.push((Alvo::Energia, rect(x, y, 38.0, 38.0)));
    x -= 42.0;
    a.push((Alvo::Cores, rect(x, y, 38.0, 38.0)));
    for i in ATALHOS {
        x -= 42.0;
        a.push((Alvo::Pasta(i), rect(x, y, 38.0, 38.0)));
    }
    a
}
/// Tudo o que se clica. `n`: apps na lista; `rolagem`: quantos já passaram.
pub fn dispor(v: &Visual, t: (f32, f32), n: usize, rolagem: usize) -> Vec<(Alvo, Rect)> {
    if v.grade {
        return dispor_grade(v, t, n, rolagem);
    }
    let l = area_da_lista(v, t);
    let mut a: Vec<(Alvo, Rect)> = (rolagem..n.min(rolagem + cabem(v, t)))
        .map(|i| (Alvo::App(i), rect(l.x, l.y + (i - rolagem) as f32 * v.linha, l.w, v.linha)))
        .collect();
    let mut y = l.bottom() + 8.0;
    a.push((Alvo::Todos, rect(l.x, y, l.w, 34.0)));
    y += 40.0;
    let pasta = |i: usize, x, y, w| (Alvo::Pasta(i), rect(x, y, w, v.linha));
    if v.duas {
        a.push((Alvo::Busca, rect(l.x, y, l.w, 34.0)));
        let (x, w) = (t.0 - LATERAL + 8.0, LATERAL - 16.0);
        let mut y = 52.0;
        for i in 0..PASTAS.len() {
            if i == 5 {
                y += 12.0; // o risco
            }
            a.push(pasta(i, x, y, w));
            y += v.linha;
        }
        a.push((Alvo::Executar, rect(x, y, w, v.linha)));
        let y = t.1 - 8.0 - v.linha;
        a.push((Alvo::Desligar, rect(x, y, w - 34.0, v.linha)));
        a.push((Alvo::Energia, rect(x + w - 32.0, y, 32.0, v.linha)));
    } else {
        y -= 2.0;
        for (i, p) in PASTAS.iter().enumerate() {
            if p.2 {
                a.push(pasta(i, l.x, y, l.w));
                y += v.linha;
            }
        }
        a.push((Alvo::Executar, rect(l.x, y, l.w, v.linha)));
        y += v.linha;
        a.push((Alvo::Desligar, rect(l.x, y, l.w - 34.0, v.linha)));
        a.push((Alvo::Energia, rect(l.right() - 32.0, y, 32.0, v.linha)));
        a.push((Alvo::Busca, rect(l.x, t.1 - 38.0, l.w, 30.0)));
    }
    a
}

// ---------------------------------------------------------------- grade em tela cheia

pub const TOPO_DA_GRADE: f32 = 130.0;
/// O lugar de cada app numa grade centrada, contando do começo dela, e a altura total.
pub fn grade(i: Iniciar, apps: &[App], largura: f32) -> (Vec<Rect>, f32) {
    let margem = 60.0;
    let util = largura - margem * 2.0;
    let celula = |a: &App| match (i, a.capa.is_some()) {
        (Iniciar::Cartoes, true) => (186.0, 271.0, 10.0),
        (Iniciar::Cartoes, false) => (220.0, 180.0, 10.0),
        (Iniciar::Blocos, _) => (150.0, 150.0, 3.0),
        _ => (118.0, 112.0, 6.0),
    };
    let mut lugares: Vec<Rect> = vec![];
    let (mut y, mut comeco) = (0.0f32, 0);
    while comeco < apps.len() {
        // Uma fileira por vez, com o que couber
        let (mut w, mut h, mut fim) = (0.0f32, 0.0f32, comeco);
        while fim < apps.len() {
            let c = celula(&apps[fim]);
            if fim > comeco && w + c.0 + c.2 * 2.0 > util {
                break;
            }
            w += c.0 + c.2 * 2.0;
            h = h.max(c.1 + c.2 * 2.0);
            fim += 1;
        }
        let ultima = fim == apps.len() && comeco > 0;
        // A última fileira, incompleta, fica alinhada com as de cima
        let mut x = if ultima && i != Iniciar::Cartoes {
            lugares[0].x - celula(&apps[0]).2
        } else {
            margem + (util - w) / 2.0
        };
        for a in &apps[comeco..fim] {
            let c = celula(a);
            lugares.push(rect(x + c.2, y + (h - c.1) / 2.0, c.0, c.1));
            x += c.0 + c.2 * 2.0;
        }
        y += h;
        comeco = fim;
    }
    (lugares, y)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seta {
    Esquerda,
    Direita,
    Cima,
    Baixo,
}
/// Para onde a seleção vai com uma seta.
pub fn vizinho(l: &[Rect], de: Option<usize>, s: Seta) -> Option<usize> {
    let Some(de) = de.filter(|i| *i < l.len()) else {
        return (!l.is_empty()).then_some(0);
    };
    let r = l[de];
    match s {
        Seta::Esquerda => Some(de.saturating_sub(1)),
        Seta::Direita => Some((de + 1).min(l.len() - 1)),
        Seta::Cima | Seta::Baixo => {
            let baixo = s == Seta::Baixo;
            let na_direcao = |q: &Rect| if baixo { q.cy() > r.bottom() } else { q.cy() < r.y };
            let candidatos = l.iter().enumerate().filter(|(_, q)| na_direcao(q));
            let nota = |q: &Rect| (q.cy() - r.cy()).abs() * 4.0 + (q.cx() - r.cx()).abs();
            Some(candidatos.min_by(|a, b| nota(a.1).total_cmp(&nota(b.1))).map_or(de, |a| a.0))
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const S: Sistema = Sistema {
        claro: false,
        destaque: None,
        transparencia: true,
        musica: None,
    };
    fn apps(n: usize) -> Vec<App> {
        (0..n).map(|i| App::novo(format!("App {i}"), "x")).collect()
    }
    #[test]
    fn busca() {
        let l: Vec<App> = ["Bloco de Notas", "Música", "Editor de Música", "Gerenciador Musical"]
            .iter()
            .map(|n| App::novo(*n, "x"))
            .collect();
        let nomes = |t| procurar(&l, t).into_iter().map(|a| a.nome).collect::<Vec<_>>();
        assert_eq!(nomes("musi"), ["Música", "Editor de Música", "Gerenciador Musical"]);
        let mut usados = l.clone();
        usados[3].usos = 9;
        usados[1].usos = 1;
        let nomes_usados: Vec<_> = procurar(&usados, "musi").into_iter().map(|a| a.nome).collect();
        assert_eq!(nomes_usados, ["Música", "Gerenciador Musical", "Editor de Música"]);
        assert_eq!(nomes("notas"), ["Bloco de Notas"]);
        assert!(nomes("zzz").is_empty());
        assert!(serve("Steam", "x") && !serve("Desinstalar Jogo", "x") && !serve("Site", "https://a"));
    }
    #[test]
    fn usos_do_windows() {
        assert_eq!(destrocar("Puebzr"), "Chrome");
        assert_eq!(destrocar(r"{S38OS404-1Q43}\k.rkr"), r"{F38BF404-1D43}\x.exe");
        assert_eq!((vezes(&[0, 0, 0, 0, 7, 1, 0, 0, 9]), vezes(&[1, 2])), (263, 0));
    }
    #[test]
    fn steam() {
        let t = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"path\"  \"D:\\\\Jogos\"\n}";
        assert_eq!(
            (valores_da_steam(t, "appid"), valores_da_steam(t, "name")),
            (vec!["730".into()], vec!["Counter-Strike 2".into()])
        );
        assert_eq!(valores_da_steam(t, "path"), [r"D:\Jogos"]);
    }
    #[test]
    fn menu_cabe_e_nada_se_sobrepoe() {
        for i in [Iniciar::Sete, Iniciar::Retro, Iniciar::Xp, Iniciar::Dez, Iniciar::Terminal, Iniciar::Ilha] {
            let v = visual(i, &Config::default(), S, Color::WHITE);
            let t = tamanho(&v);
            assert!(cabem(&v, t) >= 6, "{i:?}: {}", cabem(&v, t));
            let r = rolar(&v, t, 100, 7);
            let l = dispor(&v, t, 100, r);
            assert_eq!(l[0].0, Alvo::App(if v.grade { 6 } else { 7 }));
            assert!(rolar(&v, t, 100, 999) + cabem(&v, t) >= 100 && rolar(&v, t, 3, 5) == 0);
            for (n, (a, r)) in l.iter().enumerate() {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= t.0 && r.bottom() <= t.1, "{i:?} {a:?} {r:?}");
                for (b, q) in &l[n + 1..] {
                    let livre = r.right() <= q.x + 0.1 || q.right() <= r.x + 0.1 || r.bottom() <= q.y + 0.1 || q.bottom() <= r.y + 0.1;
                    assert!(livre, "{i:?}: {a:?} e {b:?}");
                }
            }
        }
    }
    #[test]
    fn onde_abre() {
        let livre = (0, 34, 1920, 1004);
        let c = |onde, botao| canto(onde, (640, 460), livre, botao, 74, 12);
        assert_eq!(c("Automatico", None), ((640, 532), false));
        assert_eq!(c("Automatico", Some([400.0, 1010.0, 48.0, 48.0])).0, (104, 532), "em cima do botão do dock");
        assert_eq!(c("Automatico", Some([10.0, 1010.0, 48.0, 48.0])).0 .0, 12, "sem sair da tela");
        assert_eq!(
            canto("Automatico", (640, 460), (76, 0, 1920, 1080), Some([10.0, 500.0, 48.0, 48.0]), 74, 12).0,
            (88, 294),
            "ao lado do dock em pé"
        );
        assert_eq!(c("Ilha", None), ((640, 86), true));
        for (onde, _) in POSICOES {
            let ((x, y), _) = c(onde, None);
            assert!(x >= 0 && y >= 34 && x + 640 <= 1920 && y + 460 <= 1004, "{onde}");
        }
    }
    #[test]
    fn grade_e_setas() {
        let mut a = apps(40);
        for i in [Iniciar::Grade, Iniciar::Cartoes, Iniciar::Blocos] {
            a[0].capa = (i == Iniciar::Cartoes).then(|| "capa".into());
            let (l, h) = grade(i, &a, 1920.0);
            assert_eq!(l.len(), 40);
            assert!(l.iter().all(|r| r.x >= 59.0 && r.right() <= 1861.0 && r.bottom() <= h));
            let baixo = vizinho(&l, Some(0), Seta::Baixo).unwrap();
            assert!(l[baixo].y > l[0].y);
            assert!(l[vizinho(&l, Some(baixo), Seta::Cima).unwrap()].y < l[baixo].y);
            assert_eq!((vizinho(&l, None, Seta::Baixo), vizinho(&l, Some(39), Seta::Direita)), (Some(0), Some(39)));
        }
        assert_eq!(vizinho(&[], None, Seta::Cima), None);
        assert!(grade(Iniciar::Grade, &[], 1920.0).0.is_empty());
    }
}
