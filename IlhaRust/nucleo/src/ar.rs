//! O ar-condicionado da Gree, pela rede de casa: sem conta e sem internet. O ar escuta na porta 7000 e responde a
//! mensagens cifradas. Primeiro se pergunta quem está na rede, depois se pede a chave dele, e com ela se lê e se muda
//! tudo. Os módulos antigos cifram de um jeito e os novos (de 1.23 em diante) de outro; aqui se tentam os dois.
use serde_json::{json, Value};
use std::io::{Error, Result};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

pub const PORTA: u16 = 7000;
pub const MENOR: i64 = 16;
pub const MAIOR: i64 = 30;

// ---------------------------------------------------------------- cifra

/// Vezes 2, no corpo em que o AES faz as contas.
fn dobro(a: u8) -> u8 {
    a << 1 ^ if a & 0x80 != 0 { 0x1B } else { 0 }
}
fn vezes(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0;
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        a = dobro(a);
        b >>= 1;
    }
    r
}
/// AES de 128 bits. São mensagens de uma linha: vale mais ser curto que ser rápido.
struct Aes {
    troca: [u8; 256],
    volta: [u8; 256],
    rodadas: [[u8; 16]; 11],
}
impl Aes {
    fn novo(chave: &[u8; 16]) -> Aes {
        let (mut troca, mut volta) = ([0u8; 256], [0u8; 256]);
        let (mut p, mut q) = (1u8, 1u8);
        loop {
            p ^= dobro(p); // vezes 3, que passa por todos
            q ^= q << 1;
            q ^= q << 2;
            q ^= q << 4;
            if q & 0x80 != 0 {
                q ^= 0x09; // dividido por 3
            }
            troca[p as usize] = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4) ^ 0x63;
            if p == 1 {
                break;
            }
        }
        troca[0] = 0x63;
        for (i, t) in troca.iter().enumerate() {
            volta[*t as usize] = i as u8;
        }
        let mut rodadas = [*chave; 11];
        let mut passo = 1u8;
        for n in 1..11 {
            let a = rodadas[n - 1];
            let mut r = a;
            for i in 0..4 {
                r[i] ^= troca[a[12 + (i + 1) % 4] as usize];
            }
            r[0] ^= passo;
            passo = dobro(passo);
            for i in 4..16 {
                r[i] = a[i] ^ r[i - 4];
            }
            rodadas[n] = r;
        }
        Aes { troca, volta, rodadas }
    }
    fn somar(b: &mut [u8; 16], r: &[u8; 16]) {
        b.iter_mut().zip(r).for_each(|(b, r)| *b ^= r);
    }
    fn misturar(b: &mut [u8; 16], por: [u8; 4]) {
        for c in b.chunks_mut(4) {
            let a = [c[0], c[1], c[2], c[3]];
            for (i, s) in c.iter_mut().enumerate() {
                *s = (0..4).fold(0, |v, j| v ^ vezes(a[j], por[(j + 4 - i) % 4]));
            }
        }
    }
    fn cifrar(&self, mut b: [u8; 16]) -> [u8; 16] {
        Self::somar(&mut b, &self.rodadas[0]);
        for n in 1..11 {
            let a = b;
            for i in 0..16 {
                b[i] = self.troca[a[(i + i % 4 * 4) % 16] as usize];
            }
            if n < 10 {
                Self::misturar(&mut b, [2, 3, 1, 1]);
            }
            Self::somar(&mut b, &self.rodadas[n]);
        }
        b
    }
    fn decifrar(&self, mut b: [u8; 16]) -> [u8; 16] {
        for n in (1..11).rev() {
            Self::somar(&mut b, &self.rodadas[n]);
            if n < 10 {
                Self::misturar(&mut b, [14, 11, 13, 9]);
            }
            let a = b;
            for i in 0..16 {
                b[(i + i % 4 * 4) % 16] = self.volta[a[i] as usize];
            }
        }
        Self::somar(&mut b, &self.rodadas[0]);
        b
    }
}
fn bloco(p: &[u8]) -> [u8; 16] {
    let mut b = [0; 16];
    b[..p.len()].copy_from_slice(p);
    b
}
fn ecb_cifrar(chave: &[u8; 16], texto: &[u8]) -> Vec<u8> {
    let a = Aes::novo(chave);
    let sobra = 16 - texto.len() % 16;
    let cheio: Vec<u8> = texto.iter().copied().chain(std::iter::repeat_n(sobra as u8, sobra)).collect();
    cheio.chunks(16).flat_map(|p| a.cifrar(bloco(p))).collect()
}
fn ecb_decifrar(chave: &[u8; 16], dados: &[u8]) -> Option<Vec<u8>> {
    if dados.is_empty() || dados.len() & 15 != 0 {
        return None;
    }
    let a = Aes::novo(chave);
    let mut l: Vec<u8> = dados.chunks(16).flat_map(|p| a.decifrar(bloco(p))).collect();
    let sobra = *l.last()? as usize;
    if !(1..=16).contains(&sobra) {
        return None;
    }
    l.truncate(l.len() - sobra);
    Some(l)
}
const VEZ: [u8; 12] = [0x54, 0x40, 0x78, 0x44, 0x49, 0x67, 0x5A, 0x51, 0x6C, 0x5E, 0x63, 0x13];
const JUNTO: &[u8] = b"qualcomm-test";
/// Cifra ou decifra, que é a mesma conta, e devolve também o selo de `cifrado` (o que entrou ou o que saiu).
fn gcm(chave: &[u8; 16], dados: &[u8], cifrando: bool) -> (Vec<u8>, [u8; 16]) {
    let a = Aes::novo(chave);
    let contado = |n: u32| {
        let mut b = bloco(&VEZ);
        b[12..].copy_from_slice(&n.to_be_bytes());
        a.cifrar(b)
    };
    let mut saiu = dados.to_vec();
    for (i, p) in saiu.chunks_mut(16).enumerate() {
        p.iter_mut().zip(contado(i as u32 + 2)).for_each(|(b, c)| *b ^= c);
    }
    let cifrado = if cifrando { &saiu } else { dados };
    let h = u128::from_be_bytes(a.cifrar([0; 16]));
    let vezes_h = |x: u128| {
        let (mut z, mut v) = (0u128, h);
        for i in (0..128).rev() {
            if x >> i & 1 != 0 {
                z ^= v;
            }
            v = v >> 1 ^ if v & 1 != 0 { 0xE1 << 120 } else { 0 };
        }
        z
    };
    let mut y = 0;
    for p in JUNTO.chunks(16).chain(cifrado.chunks(16)) {
        y = vezes_h(y ^ u128::from_be_bytes(bloco(p)));
    }
    y = vezes_h(y ^ (JUNTO.len() as u128 * 8) << 64 ^ (cifrado.len() as u128 * 8));
    let selo = (y ^ u128::from_be_bytes(contado(1))).to_be_bytes();
    (saiu, selo)
}
const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn base64(b: &[u8]) -> String {
    let mut s = String::new();
    for p in b.chunks(3) {
        let n = p.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - p.len()));
        for i in 0..4 {
            s.push(if i <= p.len() { LETRAS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}
fn de_base64(s: &str) -> Option<Vec<u8>> {
    let (mut n, mut bits, mut l) = (0u32, 0, vec![]);
    for c in s.bytes().filter(|c| !matches!(c, b'=' | b'\n' | b'\r')) {
        n = n << 6 | LETRAS.iter().position(|x| *x == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            l.push((n >> bits) as u8);
        }
    }
    Some(l)
}

// ---------------------------------------------------------------- conversa

/// As chaves de antes de se ter a do aparelho, iguais em todos.
const DE_TODOS: [&[u8; 16]; 2] = [b"a3K8Bx%2r8Y7#xDh", b"{yxAHAY_Lm6pbC/<"];

fn fechar(m: &Value, chave: &[u8; 16], novo: bool, mac: &str, i: u8) -> String {
    let texto = m.to_string();
    let mut fora = json!({"cid": "app", "i": i, "t": "pack", "uid": 0, "tcid": mac});
    if novo {
        let (dados, selo) = gcm(chave, texto.as_bytes(), true);
        fora["pack"] = base64(&dados).into();
        fora["tag"] = base64(&selo).into();
    } else {
        fora["pack"] = base64(&ecb_cifrar(chave, texto.as_bytes())).into();
    }
    fora.to_string()
}
/// O que veio dentro, e se foi pelo jeito novo. `chave`: a do aparelho, para o que não é aberto a todos.
fn abrir(b: &[u8], chave: Option<&[u8; 16]>) -> Option<(Value, bool)> {
    let fora: Value = serde_json::from_slice(b).ok()?;
    let dados = de_base64(fora["pack"].as_str()?)?;
    let novo = fora["tag"].is_string();
    let chave = chave.filter(|_| fora["i"].as_i64() != Some(1)).unwrap_or(DE_TODOS[novo as usize]);
    let texto = if novo {
        let (texto, selo) = gcm(chave, &dados, false);
        if de_base64(fora["tag"].as_str()?)? != selo {
            return None;
        }
        texto
    } else {
        ecb_decifrar(chave, &dados)?
    };
    Some((serde_json::from_slice(&texto).ok()?, novo))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aparelho {
    pub endereco: Ipv4Addr,
    pub porta: u16,
    pub mac: String,
    pub nome: String,
    /// Vazia até ele dar a dele.
    pub chave: String,
    /// Cifra do jeito novo.
    pub novo: bool,
}
impl Aparelho {
    pub fn guardar(&self) -> Value {
        json!({"Endereco": self.endereco.to_string(), "Porta": self.porta, "Mac": self.mac, "Nome": self.nome, "Chave": self.chave, "Novo": self.novo})
    }
    pub fn de(v: &Value) -> Option<Aparelho> {
        let t = |n: &str| v[n].as_str().map(str::to_string);
        Some(Aparelho {
            endereco: t("Endereco")?.parse().ok()?,
            porta: v["Porta"].as_u64()? as u16,
            mac: t("Mac")?,
            nome: t("Nome")?,
            chave: t("Chave").filter(|c| c.len() == 16)?,
            novo: v["Novo"].as_bool()?,
        })
    }
    fn a_chave(&self) -> Option<[u8; 16]> {
        self.chave.as_bytes().try_into().ok()
    }
}

/// De onde perguntar e para onde.
pub struct Rede {
    /// O nosso endereço nesta rede.
    pub nosso: Ipv4Addr,
    pub mascara: Ipv4Addr,
}
impl Rede {
    fn todos(&self) -> Ipv4Addr {
        (u32::from(self.nosso) | !u32::from(self.mascara)).into()
    }
    /// Os outros endereços da rede, um por um, para quando o recado geral não passa. Numa rede grande, só os vizinhos.
    fn um_por_um(&self) -> Vec<Ipv4Addr> {
        let nosso = u32::from(self.nosso);
        let m = u32::from(self.mascara) | 0xFFFF_FF00;
        (nosso & m..=nosso | !m)
            .map(Ipv4Addr::from)
            .filter(|a| *a != self.nosso && *a != self.todos())
            .collect()
    }
}
/// Pergunta quem é ar-condicionado em cada rede. Demora uns segundos se ninguém responde.
pub fn procurar(redes: &[Rede], porta: u16) -> Vec<Aparelho> {
    let ouvidos: Vec<(&Rede, UdpSocket)> = redes
        .iter()
        .filter_map(|r| {
            let s = UdpSocket::bind((r.nosso, 0)).ok()?;
            s.set_broadcast(true).ok()?;
            s.set_read_timeout(Some(Duration::from_millis(60))).ok()?;
            Some((r, s))
        })
        .collect();
    let mut l: Vec<Aparelho> = vec![];
    for vez in 0..4 {
        for (r, s) in &ouvidos {
            let ola = br#"{"t":"scan"}"#;
            if vez < 2 {
                let _ = s.send_to(ola, (r.todos(), porta));
                let _ = s.send_to(ola, (Ipv4Addr::BROADCAST, porta));
            } else {
                for a in r.um_por_um() {
                    let _ = s.send_to(ola, (a, porta));
                }
            }
        }
        let ate = Instant::now() + Duration::from_millis(if vez < 2 { 900 } else { 1500 });
        while Instant::now() < ate {
            for (_, s) in &ouvidos {
                l.extend(ouvir_um(s).filter(|a| !l.iter().any(|x| x.mac == a.mac)));
            }
            if ouvidos.is_empty() {
                return l;
            }
        }
        if !l.is_empty() {
            break;
        }
    }
    l
}
fn ouvir_um(s: &UdpSocket) -> Option<Aparelho> {
    let mut b = [0; 4096];
    let (n, de) = s.recv_from(&mut b).ok()?;
    let std::net::SocketAddr::V4(de) = de else { return None };
    let (m, novo) = abrir(&b[..n], None)?;
    if m["t"] != "dev" {
        return None;
    }
    let mac = m["mac"].as_str().or(m["cid"].as_str())?.to_string();
    let nome = m["name"].as_str().filter(|n| !n.trim().is_empty()).map(str::to_string);
    let nome = nome.unwrap_or_else(|| format!("Ar {}", mac.get(mac.len().saturating_sub(4)..).unwrap_or("")));
    // Alguns respondem do jeito antigo, mas só dão a chave do jeito novo
    let antigo = m["ver"].as_str().is_none_or(|v| v.starts_with("V1."));
    Some(Aparelho {
        endereco: *de.ip(),
        porta: de.port(),
        mac,
        nome,
        chave: String::new(),
        novo: novo || !antigo,
    })
}

fn perguntar(a: &Aparelho, recado: &str, chave: Option<&[u8; 16]>, resposta: &str) -> Result<Value> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    s.connect(SocketAddrV4::new(a.endereco, a.porta))?; // só ouve o que vier dele
    s.set_read_timeout(Some(Duration::from_millis(700)))?;
    let mut b = [0; 4096];
    for _ in 0..3 {
        s.send(recado.as_bytes())?;
        while let Ok(n) = s.recv(&mut b) {
            if let Some((m, _)) = abrir(&b[..n], chave) {
                if m["t"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(resposta)) {
                    return Ok(m);
                }
            }
        }
    }
    Err(Error::other("o ar não respondeu"))
}
/// Pede a chave dele, tentando também o outro jeito de cifrar.
pub fn parear(a: &mut Aparelho) -> Result<()> {
    let m = json!({"mac": a.mac, "t": "bind", "uid": 0});
    let mut erro = Error::other("sem chave");
    for novo in [a.novo, !a.novo] {
        match perguntar(a, &fechar(&m, DE_TODOS[novo as usize], novo, &a.mac, 1), None, "bindok") {
            Ok(r) => {
                if let Some(k) = r["key"].as_str().filter(|k| k.len() == 16) {
                    (a.chave, a.novo) = (k.into(), novo);
                    return Ok(());
                }
            }
            Err(e) => erro = e,
        }
    }
    Err(erro)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estado {
    pub ligado: bool,
    pub modo: i64,
    pub graus: i64,
    /// Do ambiente, quando o aparelho mede.
    pub ambiente: Option<i64>,
    pub vento: i64,
    pub turbo: bool,
    pub silencioso: bool,
    pub visor: bool,
    /// Para cima e para baixo, e para os lados: o número do aparelho. `None`: este não tem.
    pub vertical: Option<i64>,
    pub lateral: Option<i64>,
    /// Na ordem de `EXTRAS`.
    pub extras: [Option<bool>; EXTRAS.len()],
}
pub struct Extra {
    colunas: &'static [&'static str],
    pub nome: &'static str,
    pub glifo: char,
}
const fn extra(colunas: &'static [&'static str], nome: &'static str, glifo: char) -> Extra {
    Extra { colunas, nome, glifo }
}
/// As funções que se ligam e desligam. A primeira coluna é a que diz como está.
pub const EXTRAS: [Extra; 6] = [
    extra(&["SwhSlp", "SlpMod"], "Sono", '\u{E708}'),
    extra(&["SvSt"], "Economia", '\u{E825}'),
    extra(&["Blo"], "X-Fan", '\u{EB42}'),
    extra(&["Health"], "Saúde", '\u{E95E}'),
    extra(&["Air"], "Ar novo", '\u{E72C}'),
    extra(&["StHt"], "Manter 8°", '\u{E9CA}'),
];
/// Para onde o ar sai, no aparelho, e o nome: para cima e para baixo, e para os lados.
pub const VERTICAL: [(i64, &str); 5] = [(0, "Parado"), (1, "Balançar"), (2, "Alto"), (4, "Meio"), (6, "Baixo")];
pub const LATERAL: [(i64, &str); 5] = [(0, "Parado"), (1, "Balançar"), (2, "Esq."), (4, "Meio"), (6, "Dir.")];
/// Qual das opções está valendo; as posições do meio do caminho contam como a mais perto.
pub fn direcao(v: i64) -> usize {
    [0, 1, 2, 3, 3, 4, 4, 1, 1, 1, 1, 1].get(v as usize).copied().unwrap_or(0)
}
/// O número de cada modo no aparelho, e o nome.
pub const MODOS: [(i64, &str); 5] = [(1, "Frio"), (2, "Seco"), (3, "Vento"), (4, "Quente"), (0, "Auto")];
pub const VENTOS: [(i64, &str); 6] = [(0, "Auto"), (1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5")];
const COLUNAS: [&str; 10] = ["Pow", "Mod", "SetTem", "TemSen", "WdSpd", "Tur", "Quiet", "Lig", "SwUpDn", "SwingLfRig"];

impl Estado {
    pub fn o_modo(&self) -> usize {
        MODOS.iter().position(|m| m.0 == self.modo).unwrap_or(4)
    }
    pub fn o_vento(&self) -> usize {
        VENTOS.iter().position(|v| v.0 == self.vento).unwrap_or(0)
    }
}
pub fn estado(a: &Aparelho) -> Result<Estado> {
    let chave = a.a_chave().ok_or_else(|| Error::other("sem chave"))?;
    let colunas: Vec<&str> = COLUNAS.into_iter().chain(EXTRAS.iter().map(|e| e.colunas[0])).collect();
    let m = json!({"cols": colunas, "mac": a.mac, "t": "status"});
    let r = perguntar(a, &fechar(&m, &chave, a.novo, &a.mac, 0), Some(&chave), "dat")?;
    let v = |nome: &str| {
        let i = r["cols"].as_array()?.iter().position(|c| c == nome)?;
        r["dat"][i].as_i64()
    };
    Ok(Estado {
        ligado: v("Pow") == Some(1),
        modo: v("Mod").unwrap_or(0),
        graus: v("SetTem").unwrap_or(24),
        // Quase todos somam 40, para não mandar número negativo
        ambiente: v("TemSen").filter(|t| (1..100).contains(t)).map(|t| if t >= 40 { t - 40 } else { t }),
        vento: v("WdSpd").unwrap_or(0),
        turbo: v("Tur").unwrap_or(0) != 0,
        silencioso: v("Quiet").unwrap_or(0) != 0,
        visor: v("Lig").unwrap_or(0) != 0,
        vertical: v("SwUpDn"),
        lateral: v("SwingLfRig"),
        extras: std::array::from_fn(|i| v(EXTRAS[i].colunas[0]).map(|n| n != 0)),
    })
}
pub type Mudancas = Vec<(&'static str, i64)>;
pub fn mudar(a: &Aparelho, m: &Mudancas) -> Result<()> {
    let chave = a.a_chave().ok_or_else(|| Error::other("sem chave"))?;
    let (opt, p): (Vec<_>, Vec<_>) = m.iter().copied().unzip();
    let m = json!({"opt": opt, "p": p, "t": "cmd"});
    perguntar(a, &fechar(&m, &chave, a.novo, &a.mac, 0), Some(&chave), "res").map(drop)
}

// ---------------------------------------------------------------- pedidos

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pedido {
    Ligar(bool),
    Graus(i64),
    Modo(i64),
    Vento(i64),
    Turbo(bool),
    Silencioso(bool),
    Visor(bool),
    Vertical(i64),
    Lateral(i64),
    /// Qual de `EXTRAS`.
    Extra(usize, bool),
}
impl Pedido {
    /// Como o ar fica, para a tela não esperar, e o que mandar para ele.
    pub fn aplicar(self, e: &mut Estado) -> Mudancas {
        match self {
            Pedido::Ligar(sim) => {
                e.ligado = sim;
                vec![("Pow", sim as i64)]
            }
            Pedido::Graus(g) => {
                e.graus = g.clamp(MENOR, MAIOR);
                vec![("TemUn", 0), ("SetTem", e.graus)]
            }
            Pedido::Modo(m) => {
                e.modo = m;
                vec![("Mod", m)]
            }
            Pedido::Vento(v) => {
                (e.vento, e.turbo, e.silencioso) = (v, false, false);
                vec![("WdSpd", v), ("Tur", 0), ("Quiet", 0)]
            }
            Pedido::Turbo(sim) => {
                e.turbo = sim;
                e.silencioso &= !sim;
                if sim {
                    vec![("Quiet", 0), ("Tur", 1)]
                } else {
                    vec![("Tur", 0)]
                }
            }
            Pedido::Silencioso(sim) => {
                e.silencioso = sim;
                e.turbo &= !sim;
                if sim {
                    vec![("Tur", 0), ("Quiet", 2)]
                } else {
                    vec![("Quiet", 0)]
                }
            }
            Pedido::Visor(sim) => {
                e.visor = sim;
                vec![("Lig", sim as i64)]
            }
            Pedido::Vertical(n) => {
                e.vertical = Some(n);
                vec![("SwUpDn", n)]
            }
            Pedido::Lateral(n) => {
                e.lateral = Some(n);
                vec![("SwingLfRig", n)]
            }
            Pedido::Extra(i, sim) => {
                e.extras[i] = Some(sim);
                EXTRAS[i].colunas.iter().map(|c| (*c, sim as i64)).collect()
            }
        }
    }
}
/// Vai junto de um recado para o ar não apitar.
pub const SEM_BIPE: (&str, i64) = ("Buzzer_ON_OFF", 1);
/// Vários cliques seguidos viram um recado só: de cada coisa vale o último valor.
pub fn juntar(todas: &mut Mudancas, novas: Mudancas) {
    for (nome, v) in novas {
        todas.retain(|t| t.0 != nome);
        todas.push((nome, v));
    }
}
/// O que se escreve na busca depois de "ar": "23", "ligar", "desligar", "frio", "quente", "ventilar".
pub fn entender(texto: &str) -> Option<(String, Vec<Pedido>)> {
    let t = crate::iniciar::simples(texto.trim());
    let resto = t.strip_prefix("ar condicionado").or_else(|| t.strip_prefix("ar "))?.trim();
    let modo = |nome: &str, m| Some((format!("Ar: ligar no {nome}"), vec![Pedido::Ligar(true), Pedido::Modo(m)]));
    match resto {
        "ligar" | "liga" | "on" => Some(("Ligar o ar".into(), vec![Pedido::Ligar(true)])),
        "desligar" | "desliga" | "off" => Some(("Desligar o ar".into(), vec![Pedido::Ligar(false)])),
        "frio" | "gelar" | "resfriar" => modo("frio", 1),
        "seco" | "secar" => modo("seco", 2),
        "vento" | "ventilar" => modo("vento", 3),
        "quente" | "aquecer" => modo("quente", 4),
        g => {
            let g = g.trim_end_matches("graus").trim_end_matches(['°', 'º', 'c']).trim();
            let g = g.parse().ok().filter(|g| (MENOR..=MAIOR).contains(g))?;
            Some((format!("Ar em {g}°"), vec![Pedido::Ligar(true), Pedido::Graus(g)]))
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn de_hexa(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }
    #[test]
    fn aes_da_norma() {
        let k: [u8; 16] = de_hexa("000102030405060708090a0b0c0d0e0f").try_into().unwrap();
        let claro = bloco(&de_hexa("00112233445566778899aabbccddeeff"));
        let a = Aes::novo(&k);
        let c = a.cifrar(claro);
        assert_eq!(c.to_vec(), de_hexa("69c4e0d86a7b0430d8cdb78070b4c55a"));
        assert_eq!(a.decifrar(c), claro);
    }
    #[test]
    fn ida_e_volta() {
        for n in 0..50usize {
            let t: Vec<u8> = (0..n as u8).collect();
            assert_eq!(de_base64(&base64(&t)).unwrap(), t);
            assert_eq!(ecb_decifrar(DE_TODOS[0], &ecb_cifrar(DE_TODOS[0], &t)).unwrap(), t);
            let (c, selo) = gcm(DE_TODOS[1], &t, true);
            assert_eq!(gcm(DE_TODOS[1], &c, false), (t, selo));
        }
        let m = json!({"t": "x"});
        for novo in [false, true] {
            let f = fechar(&m, DE_TODOS[novo as usize], novo, "a", 1);
            assert_eq!(abrir(f.as_bytes(), None), Some((m.clone(), novo)));
        }
        assert_eq!(abrir(br#"{"pack":"AAAA","tag":"AAAA","i":1}"#, None), None);
        assert_eq!((abrir(b"", None), abrir(br#"{"pack":"%%"}"#, None)), (None, None));
    }
    #[test]
    fn pedidos_e_busca() {
        let mut e = Estado::default();
        let mut l = Pedido::Graus(22).aplicar(&mut e);
        juntar(&mut l, Pedido::Graus(40).aplicar(&mut e));
        assert_eq!((l, e.graus), (vec![("TemUn", 0), ("SetTem", 30)], 30));
        Pedido::Turbo(true).aplicar(&mut e);
        Pedido::Silencioso(true).aplicar(&mut e);
        assert_eq!((e.turbo, e.silencioso), (false, true));
        assert_eq!(entender("ar 23").unwrap().1, [Pedido::Ligar(true), Pedido::Graus(23)]);
        assert_eq!(entender("Ar 23°").unwrap().0, "Ar em 23°");
        assert_eq!(entender("ar desligar").unwrap().1, [Pedido::Ligar(false)]);
        for t in ["ar", "ar 90", "arquivo", "ar livre", "23"] {
            assert_eq!(entender(t), None, "{t}");
        }
        let a = Aparelho {
            endereco: Ipv4Addr::LOCALHOST,
            porta: 7,
            mac: "m".into(),
            nome: "n".into(),
            chave: "1234567890abcdef".into(),
            novo: true,
        };
        assert_eq!(Aparelho::de(&a.guardar()), Some(a));
    }
    #[test]
    fn vizinhos() {
        let r = Rede {
            nosso: Ipv4Addr::new(192, 168, 0, 5),
            mascara: Ipv4Addr::new(255, 255, 255, 0),
        };
        assert_eq!((r.todos(), r.um_por_um().len()), (Ipv4Addr::new(192, 168, 0, 255), 254));
        let r = Rede {
            nosso: Ipv4Addr::new(10, 0, 3, 5),
            mascara: Ipv4Addr::new(255, 0, 0, 0),
        };
        assert_eq!((r.todos(), r.um_por_um().len()), (Ipv4Addr::new(10, 255, 255, 255), 255));
    }
    /// Com um ar de mentira à escuta: `AR_DE_MENTIRA=porta`.
    #[test]
    fn conversa_inteira() {
        let Some(porta) = std::env::var("AR_DE_MENTIRA").ok().and_then(|p| p.parse().ok()) else {
            return;
        };
        let mut a = procurar(
            &[Rede {
                nosso: Ipv4Addr::LOCALHOST,
                mascara: Ipv4Addr::BROADCAST,
            }],
            porta,
        )
        .pop()
        .expect("não achou");
        parear(&mut a).unwrap();
        let mut e = estado(&a).unwrap();
        assert_eq!((e.ligado, e.graus, e.ambiente), (false, 24, Some(27)));
        assert_eq!((e.vertical, e.lateral, e.extras[0], e.extras[5]), (Some(1), None, Some(false), None));
        let mut m = Pedido::Ligar(true).aplicar(&mut e);
        juntar(&mut m, Pedido::Extra(0, true).aplicar(&mut e));
        juntar(&mut m, Pedido::Vertical(6).aplicar(&mut e));
        juntar(&mut m, vec![SEM_BIPE]);
        juntar(&mut m, Pedido::Graus(21).aplicar(&mut e));
        mudar(&a, &m).unwrap();
        assert_eq!(estado(&a).unwrap(), e);
        println!("{a:?}");
    }
}
