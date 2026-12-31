//! O desenho de um QR code, feito da norma ISO/IEC 18004: modo de bytes, correção de nível L, até a versão 15.
//! Dá para um endereço de uns 500 caracteres, mais do que uma câmera lê bem numa tela.

/// Um quadrado de `lado` por `lado`; `true` é escuro. Sem a margem branca em volta.
#[derive(Clone, Debug, PartialEq)]
pub struct Qr {
    pub lado: usize,
    escuro: Vec<bool>,
}
/// Por versão: bytes de correção em cada bloco, e quantos blocos de quantos bytes há em cada um dos dois grupos.
const BLOCOS: [(usize, usize, usize, usize); 15] = [
    (7, 1, 19, 0),
    (10, 1, 34, 0),
    (15, 1, 55, 0),
    (20, 1, 80, 0),
    (26, 1, 108, 0),
    (18, 2, 68, 0),
    (20, 2, 78, 0),
    (24, 2, 97, 0),
    (30, 2, 116, 0),
    (18, 2, 68, 2),
    (20, 4, 81, 0),
    (24, 2, 92, 2),
    (26, 4, 107, 0),
    (30, 3, 115, 1),
    (22, 5, 87, 1),
]; // os do segundo grupo têm um byte a mais que os do primeiro
/// Onde ficam os quadradinhos de alinhamento, da versão 2 em diante.
const ALINHAR: [&[usize]; 14] = [
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
];

/// Multiplica no corpo de 256 elementos da norma.
fn vezes(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0;
    while b > 0 {
        if b & 1 == 1 {
            r ^= a;
        }
        a = (a << 1) ^ if a & 0x80 != 0 { 0x1D } else { 0 };
        b >>= 1;
    }
    r
}
/// Os bytes de correção (Reed-Solomon) de um bloco.
fn correcao(dados: &[u8], n: usize) -> Vec<u8> {
    let mut gerador = vec![0u8; n];
    gerador[n - 1] = 1;
    let mut raiz = 1;
    for _ in 0..n {
        for j in 0..n {
            gerador[j] = vezes(gerador[j], raiz) ^ gerador.get(j + 1).copied().unwrap_or(0);
        }
        raiz = vezes(raiz, 2);
    }
    let mut resto = vec![0u8; n];
    for d in dados {
        let f = d ^ resto.remove(0);
        resto.push(0);
        resto.iter_mut().zip(&gerador).for_each(|(r, g)| *r ^= vezes(*g, f));
    }
    resto
}
/// Os bytes na ordem em que entram no desenho, e a versão que os comporta.
fn bytes(texto: &[u8]) -> Option<(usize, Vec<u8>)> {
    let cabem = |v: usize| {
        let (_, a, n, b) = BLOCOS[v - 1];
        a * n + b * (n + 1)
    };
    // O tamanho ocupa um byte até a versão 9 e dois depois; com o modo, são mais quatro bits
    let versao = (1..=15).find(|v| texto.len() + if *v < 10 { 2 } else { 3 } <= cabem(*v))?;
    let mut bits: Vec<bool> = vec![];
    let mut por = |v: usize, n: usize| bits.extend((0..n).rev().map(|i| v >> i & 1 == 1));
    por(0b0100, 4);
    por(texto.len(), if versao < 10 { 8 } else { 16 });
    texto.iter().for_each(|b| por(*b as usize, 8));
    por(0, 4);
    let mut dados: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |v, b| v << 1 | *b as u8)).collect();
    dados.extend([0xEC, 0x11].iter().cycle().take(cabem(versao) - dados.len()));

    let (ec, a, n, b) = BLOCOS[versao - 1];
    let mut resto = &dados[..];
    let blocos: Vec<&[u8]> = (0..a + b)
        .map(|i| {
            let (este, depois) = resto.split_at(if i < a { n } else { n + 1 });
            resto = depois;
            este
        })
        .collect();
    let corrigem: Vec<Vec<u8>> = blocos.iter().map(|b| correcao(b, ec)).collect();
    let mut saida: Vec<u8> = (0..=n).flat_map(|i| blocos.iter().filter_map(move |b| b.get(i).copied())).collect();
    saida.extend((0..ec).flat_map(|i| corrigem.iter().map(move |c| c[i])));
    Some((versao, saida))
}
/// Vira o ponto nesta máscara?
fn mascara(m: usize, x: usize, y: usize) -> bool {
    0 == match m {
        0 => (x + y) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (x / 3 + y / 2) % 2,
        5 => x * y % 2 + x * y % 3,
        6 => (x * y % 2 + x * y % 3) % 2,
        _ => ((x + y) % 2 + x * y % 3) % 2,
    }
}
/// `v` seguido do resto da divisão pelo polinômio, que tem `n` bits.
fn com_resto(v: u32, polinomio: u32, n: u32) -> u32 {
    let mut r = v;
    for _ in 0..n {
        r = (r << 1) ^ ((r >> (n - 1) & 1) * polinomio);
    }
    v << n | r & ((1 << n) - 1)
}

struct Folha {
    lado: usize,
    escuro: Vec<bool>,
    /// Os pontos que não são de dados.
    fixo: Vec<bool>,
}
impl Folha {
    fn por(&mut self, x: usize, y: usize, sim: bool) {
        let i = y * self.lado + x;
        (self.escuro[i], self.fixo[i]) = (sim, true);
    }
    /// Um quadrado dentro do outro, com o meio em `x`, `y`: escuro na distância zero e nas pedidas.
    fn alvo(&mut self, x: usize, y: usize, raio: i32, claros: &[i32]) {
        for (dy, dx) in (-raio..=raio).flat_map(|a| (-raio..=raio).map(move |b| (a, b))) {
            let (px, py) = (x as i32 + dx, y as i32 + dy);
            if (0..self.lado as i32).contains(&px) && (0..self.lado as i32).contains(&py) {
                self.por(px as usize, py as usize, !claros.contains(&dx.abs().max(dy.abs())));
            }
        }
    }
    fn moldes(&mut self, versao: usize) {
        let n = self.lado;
        for i in 0..n {
            self.por(6, i, i % 2 == 0);
            self.por(i, 6, i % 2 == 0);
        }
        for (x, y) in [(3, 3), (n - 4, 3), (3, n - 4)] {
            self.alvo(x, y, 4, &[2, 4]);
        }
        if versao > 1 {
            let l = ALINHAR[versao - 2];
            let ultimo = *l.last().unwrap();
            for (x, y) in l.iter().flat_map(|x| l.iter().map(move |y| (*x, *y))) {
                if ![(6, 6), (6, ultimo), (ultimo, 6)].contains(&(x, y)) {
                    self.alvo(x, y, 2, &[1]);
                }
            }
        }
        if versao >= 7 {
            let v = com_resto(versao as u32, 0x1F25, 12);
            for i in 0..18 {
                let (a, b, sim) = (n - 11 + i % 3, i / 3, v >> i & 1 == 1);
                self.por(a, b, sim);
                self.por(b, a, sim);
            }
        }
        self.formato(0); // guarda o lugar
    }
    fn formato(&mut self, m: usize) {
        let n = self.lado;
        let v = com_resto(0b01 << 3 | m as u32, 0x537, 10) ^ 0x5412; // 01: nível L
        let bit = |i: usize| v >> i & 1 == 1;
        (0..6).for_each(|i| self.por(8, i, bit(i)));
        self.por(8, 7, bit(6));
        self.por(8, 8, bit(7));
        self.por(7, 8, bit(8));
        (9..15).for_each(|i| self.por(14 - i, 8, bit(i)));
        (0..8).for_each(|i| self.por(n - 1 - i, 8, bit(i)));
        (8..15).for_each(|i| self.por(8, n + i - 15, bit(i)));
        self.por(8, n - 8, true);
    }
    /// De baixo para cima e de volta, em faixas de dois, da direita para a esquerda.
    fn preencher(&mut self, dados: &[u8]) {
        let n = self.lado;
        let mut bits = dados.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1));
        let faixas = (0..n).rev().step_by(2).map(|x| if x <= 6 { x - 1 } else { x }).take((n - 1) / 2);
        for (i, direita) in faixas.enumerate() {
            for passo in 0..n {
                let y = if i % 2 == 0 { n - 1 - passo } else { passo };
                for x in [direita, direita - 1] {
                    let j = y * n + x;
                    if !self.fixo[j] {
                        self.escuro[j] = bits.next().unwrap_or(false);
                    }
                }
            }
        }
    }
    fn mascarar(&mut self, m: usize) {
        for j in 0..self.escuro.len() {
            self.escuro[j] ^= !self.fixo[j] && mascara(m, j % self.lado, j / self.lado);
        }
    }
    /// Quanto o desenho atrapalha uma câmera: fileiras iguais, manchas, falsos cantos e claro demais ou de menos.
    fn defeitos(&self) -> usize {
        let n = self.lado;
        let em = |a: usize, b: usize, deitado: bool| if deitado { self.escuro[a * n + b] } else { self.escuro[b * n + a] };
        let mut total = 0;
        for (deitado, a) in [true, false].into_iter().flat_map(|d| (0..n).map(move |a| (d, a))) {
            let mut seguidos = 0;
            for b in 0..n {
                seguidos = if b > 0 && em(a, b, deitado) == em(a, b - 1, deitado) { seguidos + 1 } else { 1 };
                total += match seguidos {
                    5 => 3,
                    s if s > 5 => 1,
                    _ => 0,
                };
            }
            const CANTO: [bool; 7] = [true, false, true, true, true, false, true];
            for b in 0..=n - 7 {
                if (0..7).all(|i| em(a, b + i, deitado) == CANTO[i]) {
                    let livre = |r: std::ops::Range<i32>| r.into_iter().all(|i| i < 0 || i >= n as i32 || !em(a, i as usize, deitado));
                    let b = b as i32;
                    total += 40 * (livre(b - 4..b) as usize + livre(b + 7..b + 11) as usize);
                }
            }
        }
        for (y, x) in (0..n - 1).flat_map(|y| (0..n - 1).map(move |x| (y, x))) {
            let e = em(y, x, true);
            total += 3 * (e == em(y, x + 1, true) && e == em(y + 1, x, true) && e == em(y + 1, x + 1, true)) as usize;
        }
        let escuros = self.escuro.iter().filter(|e| **e).count() * 20;
        total + escuros.abs_diff(n * n * 10) / (n * n) * 10
    }
}

impl Qr {
    /// `None` se o texto não cabe.
    pub fn de(texto: &str) -> Option<Qr> {
        let (versao, dados) = bytes(texto.as_bytes())?;
        let lado = 17 + versao * 4;
        let mut f = Folha {
            lado,
            escuro: vec![false; lado * lado],
            fixo: vec![false; lado * lado],
        };
        f.moldes(versao);
        f.preencher(&dados);
        let com = |f: &mut Folha, m| {
            f.mascarar(m);
            f.formato(m);
        };
        let melhor = (0..8).min_by_key(|m| {
            com(&mut f, *m);
            let d = f.defeitos();
            f.mascarar(*m); // a mesma máscara de novo desfaz
            d
        })?;
        com(&mut f, melhor);
        Some(Qr { lado, escuro: f.escuro })
    }
    pub fn escuro(&self, x: usize, y: usize) -> bool {
        self.escuro[y * self.lado + x]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn contas_da_norma() {
        // O exemplo do anexo da norma, "01234567" em 1-M
        let d = [0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11];
        assert_eq!(correcao(&d, 10), [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55]);
        assert_eq!(com_resto(7, 0x1F25, 12), 0b000111110010010100);
        assert_eq!(com_resto(0b00101, 0x537, 10) ^ 0x5412, 0b100000011001110);
    }
    #[test]
    fn tamanhos() {
        assert_eq!(Qr::de("https://a.b").unwrap().lado, 21);
        assert!(Qr::de(&"x".repeat(520)).is_some() && Qr::de(&"x".repeat(521)).is_none());
        // Para conferir com um leitor de verdade: ILHA_QR=pasta cargo test
        if let Some(pasta) = std::env::var_os("ILHA_QR") {
            for n in [1, 10, 17, 18, 40, 77, 78, 106, 134, 154, 192, 230, 271, 321, 367, 425, 458, 520] {
                let t: String = "https://exemplo.com/ação?q="
                    .chars()
                    .chain(('a'..='z').cycle())
                    .take(n.max(3) - if n > 24 { 2 } else { 0 })
                    .collect();
                let q = Qr::de(&t).unwrap();
                let linhas: Vec<String> = (0..q.lado).map(|y| (0..q.lado).map(|x| if q.escuro(x, y) { '1' } else { '0' }).collect()).collect();
                std::fs::write(std::path::Path::new(&pasta).join(format!("{n}.txt")), format!("{t}\n{}", linhas.join("\n"))).unwrap();
            }
        }
    }
}
