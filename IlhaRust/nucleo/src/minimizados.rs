//! Os ícones que os programas põem perto do relógio: o que eles mandam, o que devolver a cada clique e o painel que os mostra.
use smooth_shapes::{rect, Rect};

/// O pedido de um programa, como viaja entre processos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pedido {
    /// 0 põe, 1 muda, 2 tira, 4 diz a versão.
    pub acao: u32,
    pub janela: u32,
    pub id: u32,
    pub guid: Option<[u8; 16]>,
    pub mensagem: Option<u32>,
    pub icone: Option<u32>,
    pub dica: Option<String>,
    pub escondido: Option<bool>,
    pub versao: u32,
}
/// Lê o bloco de bytes. Programas antigos mandam uma versão mais curta: o que falta fica de fora.
pub fn ler(b: &[u8]) -> Option<Pedido> {
    let n = |i: usize| b.get(i..i + 4).map(|q| u32::from_le_bytes([q[0], q[1], q[2], q[3]]));
    const ASSINATURA: u32 = 0x3475_3423;
    if n(0)? != ASSINATURA {
        return None;
    }
    let d = |i: usize| n(8 + i); // depois da assinatura e da ação vem o NOTIFYICONDATA de 32 bits
    let traz = d(12)?;
    let com = |bit: u32| traz & bit != 0;
    Some(Pedido {
        acao: n(4)?,
        janela: d(4)?,
        id: d(8)?,
        guid: b.get(944..960).filter(|_| com(0x20)).and_then(|g| g.try_into().ok()),
        mensagem: d(16).filter(|_| com(1)),
        icone: d(20).filter(|_| com(2)),
        dica: b.get(32..288).filter(|_| com(4)).map(|t| {
            let letras: Vec<u16> = t.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
            String::from_utf16_lossy(&letras)
        }),
        escondido: d(280).zip(d(284)).filter(|e| com(8) && e.1 & 1 != 0).map(|e| e.0 & 1 != 0),
        versao: d(800).unwrap_or(0),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clique {
    Esquerdo,
    Duplo,
    Direito,
}
/// O que mandar ao programa: pares (WPARAM, LPARAM) para a mensagem que ele escolheu.
pub fn resposta(c: Clique, versao: u32, id: u32, (x, y): (i32, i32)) -> Vec<(usize, isize)> {
    const DESCEU: u32 = 0x201;
    const SUBIU: u32 = 0x202;
    const DUPLO: u32 = 0x203;
    const DIREITO: (u32, u32) = (0x204, 0x205);
    const MENU: u32 = 0x7B;
    const ESCOLHEU: u32 = 0x400;
    let mut l = match c {
        Clique::Esquerdo => vec![DESCEU, SUBIU],
        Clique::Duplo => vec![DUPLO, SUBIU],
        Clique::Direito => vec![DIREITO.0, DIREITO.1],
    };
    if versao >= 3 {
        match c {
            Clique::Esquerdo => l.push(ESCOLHEU),
            Clique::Direito => l.push(MENU),
            Clique::Duplo => {}
        }
    }
    let um = |m: u32| {
        if versao >= 4 {
            let ponto = (x as u16 as u32) | (y as u16 as u32) << 16;
            (ponto as usize, (m & 0xFFFF | (id & 0xFFFF) << 16) as i32 as isize)
        } else {
            (id as usize, m as isize)
        }
    };
    l.into_iter().map(um).collect()
}

// ---------------------------------------------------------------- no dock e na ilha

/// Como o ícone de um programa fica escrito na configuração: o programa e qual dos ícones dele.
pub fn endereco(programa: &str, marca: &str) -> String {
    format!("app:{programa}|{marca}")
}
pub fn de_endereco(e: &str) -> Option<(&str, &str)> {
    e.strip_prefix("app:")?.rsplit_once('|')
}
/// Qual dos ícones de um programa é o da `marca`. Alguns programas mudam o número do ícone a cada vez que abrem: aí serve
/// um que não seja de nenhum outro escolhido, e na mesma ordem. `escolhidas`: as marcas desse programa que estão no dock
/// ou na ilha. `None`: o ícone não está lá, como o de um fone desligado.
pub fn qual_icone(marca: &str, presentes: &[&str], escolhidas: &[&str]) -> Option<usize> {
    if let Some(i) = presentes.iter().position(|p| *p == marca) {
        return Some(i);
    }
    let mut faltam: Vec<&str> = vec![];
    for e in escolhidas.iter().chain([&marca]) {
        if !presentes.contains(e) && !faltam.contains(e) {
            faltam.push(e);
        }
    }
    let vez = faltam.iter().position(|f| *f == marca)?;
    let livres = presentes.iter().enumerate().filter(|p| !escolhidas.contains(p.1));
    livres.map(|p| p.0).nth(vez)
}
/// Uma porcentagem que o programa escreveu na dica do ícone, como a bateria de um mouse.
#[derive(Clone, Debug, PartialEq)]
pub struct Carga {
    pub nome: String,
    pub quanto: u8,
}
/// "G Pro: 85%\nHeadset - 60%" vira G Pro 85 e Headset 60.
pub fn cargas(dica: &str) -> Vec<Carga> {
    let limpar = |t: &str| {
        let lixo = |c: char| c.is_whitespace() || ":-–—=·•()[]<>~≈".contains(c);
        let mut t = t.trim_matches(lixo);
        loop {
            let fim = ["battery level", "battery", "nível da bateria", "nível de bateria", "bateria", "level"];
            // Pelos caracteres: em minúsculas, o texto pode ter outro tamanho em bytes
            let corte = fim.iter().find_map(|f| {
                let n = t.chars().count().checked_sub(f.chars().count())?;
                let i = t.char_indices().nth(n)?.0;
                (t[i..].to_lowercase() == *f).then_some(i)
            });
            match corte {
                Some(i) => t = t[..i].trim_matches(lixo),
                None => return t.to_string(),
            }
        }
    };
    let mut l: Vec<Carga> = vec![];
    let mut titulo = String::new();
    for parte in dica.replace(", ", "\n").split(['\n', '\r', '|', ';']) {
        let mut resto = parte;
        let mut achou = false;
        while let Some(i) = resto.find('%') {
            let numero = resto[..i].trim_end();
            let inicio = numero.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',').len();
            let valor = numero[inicio..].trim_start_matches(['.', ',']).replace(',', ".").parse::<f32>();
            let depois = &resto[i + 1..];
            if let Some(v) = valor.ok().filter(|v| (0.0..=100.0).contains(v)) {
                let mut nome = limpar(&numero[..inicio]);
                if nome.is_empty() && !depois.contains('%') {
                    nome = limpar(depois);
                }
                if nome.is_empty() && !achou {
                    nome = std::mem::take(&mut titulo);
                }
                l.push(Carga { nome, quanto: v.round() as u8 });
                achou = true;
            }
            resto = depois;
        }
        if !achou && !limpar(parte).is_empty() {
            titulo = limpar(parte);
        }
    }
    l.truncate(3);
    l
}

/// O desenho de um tipo de aparelho, na fonte de ícones do Windows.
fn desenho_do_tipo(tipo: &str) -> Option<char> {
    Some(match tipo {
        "mouse" => '\u{E962}',
        "headset" => '\u{E7F6}',
        "keyboard" => '\u{E92E}',
        "gamepad" => '\u{E7FC}',
        "phone" => '\u{E8EA}',
        "touchpad" => '\u{EFA5}',
        _ => return None,
    })
}
/// Pelo nome que o programa escreve: "Fone", "G Pro Superlight"...
pub fn desenho_pelo_nome(nome: &str) -> Option<char> {
    const PISTAS: [(&str, &[&str]); 5] = [
        (
            "headset",
            &[
                "headset",
                "headphone",
                "earphone",
                "earbud",
                "buds",
                "fone",
                "airpods",
                "arctis",
                "cloud ii",
                "cloud alpha",
                "kraken",
                "blackshark",
                "barracuda",
                "quietcomfort",
                "wh-1000",
                "wf-1000",
            ],
        ),
        ("keyboard", &["keyboard", "teclado", "keychron", "blackwidow", "huntsman"]),
        ("gamepad", &["controller", "gamepad", "controle", "dualsense", "dualshock", "joy-con", "xbox"]),
        ("phone", &["phone", "celular", "galaxy s"]),
        (
            "mouse",
            &[
                "mouse",
                "superlight",
                "deathadder",
                "viper",
                "basilisk",
                "orochi",
                "g305",
                "g502",
                "g703",
                "g903",
                "lamzu",
                "pulsar",
                "aerox",
                "attack shark",
                "mx master",
                "mx anywhere",
            ],
        ),
    ];
    let nome = nome.to_lowercase();
    let tipo = PISTAS.iter().find(|p| p.1.iter().any(|x| nome.contains(x)))?.0;
    desenho_do_tipo(tipo)
}
/// O BatteryHub deixa num arquivo o tipo de cada aparelho, e o número do ícone é uma conta feita com o nome interno dele.
pub fn desenho_no_batteryhub(json: &str, marca: &str) -> Option<char> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let numero = |chave: &str| {
        let h = chave.encode_utf16().fold(2_166_136_261u32, |h, c| (h ^ c as u32).wrapping_mul(16_777_619));
        (h & 0x7FFF_FFFF | 0x100).to_string()
    };
    let dele = v["devices"].as_array()?.iter().find(|d| d["key"].as_str().is_some_and(|k| numero(k) == marca))?;
    desenho_do_tipo(dele["kind"].as_str()?)
}

// ---------------------------------------------------------------- painel

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    Icone(usize),
    /// Tirar um pendrive ou HD com segurança.
    Remover,
    Dispositivos,
}
pub const CELULA: f32 = 46.0;
const COLUNAS: usize = 6;
const MARGEM: f32 = 12.0;
const LINHA: f32 = 34.0;
pub const TITULO: f32 = 30.0;

pub fn tamanho(n: usize) -> (f32, f32) {
    let fileiras = n.div_ceil(COLUNAS).max(1) as f32;
    (CELULA * COLUNAS as f32 + MARGEM * 2.0, MARGEM + TITULO + fileiras * CELULA + 9.0 + LINHA * 2.0 + 8.0)
}
pub fn dispor(n: usize) -> Vec<(Alvo, Rect)> {
    let (w, h) = tamanho(n);
    let um = |i: usize| {
        rect(
            MARGEM + (i % COLUNAS) as f32 * CELULA,
            MARGEM + TITULO + (i / COLUNAS) as f32 * CELULA,
            CELULA,
            CELULA,
        )
    };
    let mut l: Vec<_> = (0..n).map(|i| (Alvo::Icone(i), um(i))).collect();
    l.push((Alvo::Remover, rect(8.0, h - 8.0 - LINHA * 2.0, w - 16.0, LINHA)));
    l.push((Alvo::Dispositivos, rect(8.0, h - 8.0 - LINHA, w - 16.0, LINHA)));
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    fn bloco(traz: u32) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut por = |i: usize, v: u32| b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        for (i, v) in [
            (0, 0x3475_3423),
            (4, 0),
            (8, 956),
            (12, 0xABC),
            (16, 7),
            (20, traz),
            (24, 0x8001),
            (28, 0x55),
            (288, 1),
            (292, 1),
            (808, 4),
        ] {
            por(i, v);
        }
        for (i, c) in "Steam".encode_utf16().enumerate() {
            b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        b
    }
    #[test]
    fn le_o_que_o_programa_manda() {
        let p = ler(&bloco(1 | 2 | 4 | 8)).unwrap();
        assert_eq!(
            (p.janela, p.id, p.mensagem, p.icone, p.dica.as_deref(), p.escondido),
            (0xABC, 7, Some(0x8001), Some(0x55), Some("Steam"), Some(true))
        );
        assert_eq!((p.versao, p.guid), (4, None));
        let so_dica = ler(&bloco(4)).unwrap();
        assert_eq!((so_dica.mensagem, so_dica.icone, so_dica.escondido), (None, None, None));
        // Curto demais, ou de outra coisa
        assert_eq!((ler(&bloco(4)[..300]).map(|p| p.versao), ler(&[1; 40]), ler(&[])), (Some(0), None, None));
    }
    #[test]
    fn cliques() {
        assert_eq!(resposta(Clique::Esquerdo, 0, 7, (5, 6)), [(7, 0x201), (7, 0x202)]);
        assert_eq!(resposta(Clique::Direito, 4, 7, (5, 6)).last(), Some(&(6 << 16 | 5, 7 << 16 | 0x7B)));
        assert_eq!(resposta(Clique::Duplo, 3, 7, (0, 0)), [(7, 0x203), (7, 0x202)]);
        // Monitor à esquerda do principal: coordenada negativa
        assert_eq!(resposta(Clique::Direito, 4, 1, (-5, 6))[0].0, 6 << 16 | 0xFFFB);
    }
    #[test]
    fn tudo_cabe_no_painel() {
        for n in [0, 1, 6, 7, 25] {
            let (w, h) = tamanho(n);
            let l = dispor(n);
            assert_eq!(l.len(), n + 2);
            for (i, (a, r)) in l.iter().enumerate() {
                assert!(r.x >= 0.0 && r.right() <= w && r.bottom() <= h, "{a:?}");
                assert!(l[i + 1..]
                    .iter()
                    .all(|(_, q)| r.right() <= q.x || r.bottom() <= q.y || q.bottom() <= r.y || q.right() <= r.x));
            }
        }
    }
    #[test]
    fn baterias_na_dica() {
        let l = |d: &str| cargas(d).into_iter().map(|c| (c.nome, c.quanto)).collect::<Vec<_>>();
        let um = |n: &str, q| (n.to_string(), q);
        assert_eq!(l("G Pro: 85%\nHeadset - 60%"), [um("G Pro", 85), um("Headset", 60)]);
        assert_eq!(l("Mouse 80% Fone 7 %"), [um("Mouse", 80), um("Fone", 7)]);
        assert_eq!(l("Razer Viper\r\nBattery: 42.6%"), [um("Razer Viper", 43)]);
        assert_eq!(l("100% - DeathAdder"), [um("DeathAdder", 100)]);
        assert_eq!(l("G502, 9%"), [um("G502", 9)]);
        assert_eq!(l("35%"), [um("", 35)]);
        assert!(l("Discord").is_empty() && l("250%").is_empty() && l("%").is_empty() && l("İ bateria").is_empty());
        let e = endereco(r"C:\a|b\x.exe", "3");
        assert_eq!(de_endereco(&e), Some((r"C:\a|b\x.exe", "3")));
        assert_eq!(de_endereco("cpu"), None);
    }
    #[test]
    fn um_desligado_nao_vira_o_outro() {
        let dois = ["mouse", "fone"];
        assert_eq!(qual_icone("fone", &["mouse"], &dois), None);
        assert_eq!(qual_icone("mouse", &["mouse"], &dois), Some(0));
        assert_eq!(qual_icone("fone", &["mouse", "fone"], &dois), Some(1));
        // O programa abriu com números novos: cada um fica com um
        assert_eq!((qual_icone("mouse", &["a", "b"], &dois), qual_icone("fone", &["a", "b"], &dois)), (Some(0), Some(1)));
        assert_eq!((qual_icone("x", &["novo"], &[]), qual_icone("x", &[], &["x"])), (Some(0), None));
    }
    #[test]
    fn que_aparelho_e() {
        assert_eq!(desenho_pelo_nome("Logitech PRO X Superlight"), Some('\u{E962}'));
        assert_eq!(desenho_pelo_nome("Fone do quarto"), Some('\u{E7F6}'));
        assert_eq!(desenho_pelo_nome("Headphones"), Some('\u{E7F6}'), "não é um telefone");
        assert_eq!(desenho_pelo_nome("Discord"), None);
        let json = r#"{"version":1,"devices":[{"key":"b","kind":"headset"},{"key":"a","kind":"mouse"}]}"#;
        // FNV-1a de "a" é 0xE40C292C
        let marca = (0xE40C_292Cu32 & 0x7FFF_FFFF | 0x100).to_string();
        assert_eq!(desenho_no_batteryhub(json, &marca), Some('\u{E962}'));
        assert_eq!((desenho_no_batteryhub(json, "7"), desenho_no_batteryhub("{", &marca)), (None, None));
    }
}
