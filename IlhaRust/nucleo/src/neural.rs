//! O motor que roda uma rede neural pequena de aumentar imagem: convoluções de 3x3 em fila, e no fim cada ponto vira um
//! quadrado de 4x4. Só usa o processador, sem nada instalado.
//!
//! A imagem é cortada em colunas, uma por núcleo de cada vez. Dentro de uma coluna tudo passa linha a linha: cada camada
//! guarda só as três linhas de que precisa, e não a imagem inteira 64 vezes.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Quantas saídas o processador calcula juntas.
const B: usize = 16;
/// Largura de uma coluna, e quanto ela enxerga de cada lado para a emenda não aparecer.
const COLUNA: usize = 160;
const MARGEM: usize = 14;

struct Camada {
    entra: usize,
    sai: usize,
    /// Em blocos de `B` saídas: para cada vizinho e cada entrada, os pesos das `B`.
    pesos: Vec<f32>,
    soma: Vec<f32>,
    /// O quanto do lado negativo passa adiante. Vazio na última.
    dobra: Vec<f32>,
}
pub struct Rede {
    camadas: Vec<Camada>,
}
struct Leitura<'a>(&'a [u8]);
impl<'a> Leitura<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn numeros(&mut self, n: usize) -> Option<Vec<f32>> {
        Some(self.bytes(n * 4)?.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
    }
}
fn meio(b: [u8; 2]) -> f32 {
    let v = u16::from_le_bytes(b) as u32;
    let (sinal, e, m) = ((v & 0x8000) << 16, v >> 10 & 31, v & 0x3FF);
    if e == 0 {
        let x = m as f32 / 16_777_216.0;
        return if sinal != 0 { -x } else { x };
    }
    f32::from_bits(sinal | (e + 112) << 23 | m << 13)
}
impl Rede {
    /// O arquivo: `GILI`, o jeito dos pesos, quantas camadas e cada uma delas (scripts/rede.py).
    pub fn ler(b: &[u8]) -> Option<Rede> {
        let mut l = Leitura(b.strip_prefix(b"GILI")?);
        let [curto, quantas] = *l.bytes(2)? else { return None };
        let mut camadas = vec![];
        for _ in 0..quantas {
            let [entra, sai, dobra] = *l.bytes(3)? else { return None };
            let (entra, sai) = (entra as usize, sai as usize);
            if entra == 0 || sai == 0 || sai % B != 0 {
                return None;
            }
            let n = entra * 9;
            let lidos: Vec<f32> = if curto == 1 {
                let escala = l.numeros(sai)?;
                l.bytes(n * sai)?.iter().enumerate().map(|(i, v)| *v as i8 as f32 * escala[i / n]).collect()
            } else {
                l.bytes(n * sai * 2)?.as_chunks::<2>().0.iter().map(|b| meio(*b)).collect()
            };
            // No arquivo: saída, entrada, vizinho. Aqui: bloco, vizinho, entrada, saída dentro do bloco
            let mut pesos = vec![0.0; n * sai];
            for s in 0..sai {
                for e in 0..entra {
                    for v in 0..9 {
                        pesos[(s / B * n + v * entra + e) * B + s % B] = lidos[(s * entra + e) * 9 + v];
                    }
                }
            }
            let soma = l.numeros(sai)?;
            let dobra = if dobra == 1 { l.numeros(sai)? } else { vec![] };
            camadas.push(Camada { entra, sai, pesos, soma, dobra });
        }
        let encaixam = camadas.windows(2).all(|c| c[0].sai == c[1].entra);
        (encaixam && camadas.first()?.entra == 3 && camadas.last()?.sai == 48).then_some(Rede { camadas })
    }
}
impl Camada {
    /// Uma linha da saída. Cada uma das três da entrada tem um ponto a mais de cada lado.
    fn linha(&self, de: [&[f32]; 3], w: usize, sai: &mut [f32]) {
        debug_assert!(de.iter().all(|l| l.len() >= (w + 2) * self.entra) && sai.len() >= w * self.sai);
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            // O processador tem as instruções, e os tamanhos foram conferidos acima
            unsafe { self.rapida(de, w, sai) };
            return self.dobrar(w, sai);
        }
        let n = self.entra * 3;
        for x in 0..w {
            for (b, pesos) in self.pesos.chunks_exact(n * 3 * B).enumerate() {
                let mut s: [f32; B] = std::array::from_fn(|i| self.soma[b * B + i]);
                for (v, l) in de.iter().enumerate() {
                    for (e, pesos) in l[x * self.entra..][..n].iter().zip(pesos[v * n * B..].as_chunks::<B>().0) {
                        for i in 0..B {
                            s[i] += e * pesos[i];
                        }
                    }
                }
                sai[x * self.sai + b * B..][..B].copy_from_slice(&s);
            }
        }
        self.dobrar(w, sai);
    }
    fn dobrar(&self, w: usize, sai: &mut [f32]) {
        if !self.dobra.is_empty() {
            for p in sai[..w * self.sai].chunks_exact_mut(self.sai) {
                for (v, d) in p.iter_mut().zip(&self.dobra) {
                    *v = v.max(0.0) + d * v.min(0.0);
                }
            }
        }
    }
    /// Seis pontos e dezesseis saídas por vez: enche os registradores e quase não volta à memória.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn rapida(&self, de: [&[f32]; 3], w: usize, sai: &mut [f32]) {
        use std::arch::x86_64::*;
        let (c, n) = (self.entra, self.entra * 3);
        macro_rules! pontos {
            ($x:expr, $b:expr, $($p:tt)*) => {{
                let base = self.soma.as_ptr().add($b * B);
                let inicio = (_mm256_loadu_ps(base), _mm256_loadu_ps(base.add(8)));
                let mut s = [$({ let _ = $p; inicio }),*];
                let mut peso = self.pesos.as_ptr().add($b * n * 3 * B);
                for l in de {
                    let l = l.as_ptr().add($x * c);
                    for i in 0..n {
                        let (a, d) = (_mm256_loadu_ps(peso), _mm256_loadu_ps(peso.add(8)));
                        $(
                            let v = _mm256_broadcast_ss(&*l.add($p * c + i));
                            s[$p].0 = _mm256_fmadd_ps(v, a, s[$p].0);
                            s[$p].1 = _mm256_fmadd_ps(v, d, s[$p].1);
                        )*
                        peso = peso.add(B);
                    }
                }
                $(
                    let para = sai.as_mut_ptr().add(($x + $p) * self.sai + $b * B);
                    _mm256_storeu_ps(para, s[$p].0);
                    _mm256_storeu_ps(para.add(8), s[$p].1);
                )*
            }};
        }
        for b in 0..self.sai / B {
            let mut x = 0;
            while x + 6 <= w {
                pontos!(x, b, 0 1 2 3 4 5);
                x += 6;
            }
            while x < w {
                pontos!(x, b, 0);
                x += 1;
            }
        }
    }
}
/// As três últimas linhas que chegaram em cada camada.
struct Esteira<'a> {
    rede: &'a Rede,
    w: usize,
    h: usize,
    voltas: Vec<[Vec<f32>; 3]>,
    chegaram: Vec<usize>,
    vazia: Vec<f32>,
}
impl Esteira<'_> {
    /// Uma linha chegou na camada `i` (ou, com `None`, acabaram): calcula o que já dá e passa adiante.
    fn empurrar(&mut self, i: usize, linha: Option<&[f32]>, pronta: &mut dyn FnMut(usize, &[f32])) {
        let Some(c) = self.rede.camadas.get(i) else { return };
        if let Some(l) = linha {
            let n = self.chegaram[i];
            self.voltas[i][n % 3][c.entra..][..l.len()].copy_from_slice(l);
            self.chegaram[i] += 1;
            if n == 0 {
                return; // ainda falta a de baixo
            }
        }
        let y = self.chegaram[i] - if linha.is_some() { 2 } else { 1 };
        let mut sai = vec![0.0; self.w * c.sai];
        let v = &self.voltas[i];
        let de = [
            if y > 0 { &v[(y - 1) % 3] } else { &self.vazia },
            &v[y % 3],
            if y + 1 < self.h { &v[(y + 1) % 3] } else { &self.vazia },
        ];
        c.linha(de.map(|l| &l[..]), self.w, &mut sai);
        if i + 1 == self.rede.camadas.len() {
            pronta(y, &sai);
        } else {
            self.empurrar(i + 1, Some(&sai), pronta);
        }
    }
}
/// Várias threads escrevem na mesma imagem, cada uma nas colunas dela.
struct Saida(*mut u8);
unsafe impl Sync for Saida {}

/// Quatro vezes maior em cada lado; com `metade`, duas vezes, já tirando a média (um quarto da memória). `bgra`: o quarto
/// byte é ignorado e sai opaco. `anda`: quanto já foi, de 0 a 1; se devolver falso, desiste.
pub fn aumentar(rede: &Rede, bgra: &[u8], (w, h): (usize, usize), metade: bool, mut anda: impl FnMut(f32) -> bool) -> Option<(Vec<u8>, usize, usize)> {
    if w == 0 || h == 0 || bgra.len() < w * h * 4 {
        return None;
    }
    let vezes = if metade { 2 } else { 4 };
    let (sw, sh) = (w * vezes, h * vezes);
    let mut imagem = vec![255u8; sw * sh * 4];
    let saida = Saida(imagem.as_mut_ptr());
    let (proxima, linhas, parar) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    let colunas = w.div_ceil(COLUNA);
    let nucleos = std::thread::available_parallelism().map_or(2, |n| n.get());
    let n = nucleos.saturating_sub(1).clamp(1, 12).min(colunas);
    let trabalhar = || {
        let saida = &saida;
        loop {
            let c = proxima.fetch_add(1, Relaxed);
            if c >= colunas || parar.load(Relaxed) {
                return;
            }
            let (de, ate) = (c * COLUNA, ((c + 1) * COLUNA).min(w));
            let (x0, x1) = (de.saturating_sub(MARGEM), (ate + MARGEM).min(w));
            let cw = x1 - x0;
            let maior = rede.camadas.iter().map(|c| c.entra).max().unwrap_or(3);
            let mut e = Esteira {
                rede,
                w: cw,
                h,
                voltas: rede.camadas.iter().map(|c| std::array::from_fn(|_| vec![0.0; (cw + 2) * c.entra])).collect(),
                chegaram: vec![0; rede.camadas.len()],
                vazia: vec![0.0; (cw + 2) * maior],
            };
            let ponto = |x: usize, y: usize| &bgra[(y * w + x) * 4..][..3];
            // As linhas saem com atraso: a cor de base vem da imagem original
            let mut pronta = |y: usize, l: &[f32]| {
                for x in de..ate {
                    let (q, base) = (&l[(x - x0) * 48..][..48], ponto(x, y));
                    for canal in 0..3 {
                        // A rede trabalha em RGB; a imagem é BGR
                        let (r, b) = (&q[canal * 16..][..16], base[2 - canal] as f32 / 255.0);
                        let por = |sx: usize, sy: usize, v: f32| {
                            let i = ((y * vezes + sy) * sw + x * vezes + sx) * 4 + 2 - canal;
                            // Este ponto é só desta coluna, e `i` está dentro da imagem
                            unsafe { *saida.0.add(i) = (v * 255.0 + 0.5) as u8 };
                        };
                        for i in 0..vezes * vezes {
                            let (sx, sy) = (i % vezes, i / vezes);
                            let v = if metade {
                                let t = |a: usize, c: usize| (r[(sy * 2 + a) * 4 + sx * 2 + c] + b).clamp(0.0, 1.0);
                                (t(0, 0) + t(0, 1) + t(1, 0) + t(1, 1)) / 4.0
                            } else {
                                r[i] + b
                            };
                            por(sx, sy, v.clamp(0.0, 1.0));
                        }
                    }
                }
            };
            for y in 0..h {
                if parar.load(Relaxed) {
                    return;
                }
                let linha: Vec<f32> = (x0..x1).flat_map(|x| [2, 1, 0].map(|i| ponto(x, y)[i] as f32 / 255.0)).collect();
                e.empurrar(0, Some(&linha), &mut pronta);
                linhas.fetch_add(1, Relaxed);
            }
            for i in 0..rede.camadas.len() {
                e.empurrar(i, None, &mut pronta);
            }
        }
    };
    std::thread::scope(|s| {
        let t: Vec<_> = (0..n).map(|_| s.spawn(trabalhar)).collect();
        while !t.iter().all(|t| t.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(30));
            if !anda(linhas.load(Relaxed) as f32 / (colunas * h) as f32) {
                parar.store(true, Relaxed);
            }
        }
    });
    (!parar.load(Relaxed)).then_some((imagem, sw, sh))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn arquivo_estragado_nao_derruba() {
        let bom = include_bytes!("../redes/desenho.rede");
        assert_eq!(Rede::ler(bom).unwrap().camadas.len(), 18);
        for n in [0, 3, 5, 9, 700, bom.len() - 1] {
            assert!(Rede::ler(&bom[..n]).is_none(), "{n}");
        }
        assert_eq!([[0, 0x3C], [0, 0xC0], [1, 0], [0xFF, 0x7B]].map(meio), [1.0, -2.0, 1.0 / 16_777_216.0, 65504.0]);
    }
    /// Cortada em colunas, a imagem tem de sair igual a feita de uma vez: a emenda não pode aparecer.
    #[test]
    fn a_emenda_das_colunas_nao_aparece() {
        let rede = Rede::ler(include_bytes!("../redes/desenho.rede")).unwrap();
        let (w, h) = (200usize, 8usize);
        let pontos = |de: usize, w: usize| -> Vec<u8> {
            let um = |i: usize| ((de + i % w) * 37 % 251) as u8 / 2 + ((i / w) * 15) as u8;
            (0..w * h).flat_map(|i| [um(i), 90, 255 - um(i), 255]).collect()
        };
        let (inteira, gw, _) = aumentar(&rede, &pontos(0, w), (w, h), true, |_| true).unwrap();
        // Um pedaço que tem a emenda (160) no meio de uma coluna só
        let (pedaco, pw, _) = aumentar(&rede, &pontos(100, 100), (100, h), true, |_| true).unwrap();
        for y in 0..h * 2 {
            for x in 60..180 {
                let (a, b) = (inteira[(y * gw + x + 200) * 4], pedaco[(y * pw + x) * 4]);
                assert!(a.abs_diff(b) <= 3, "{x} {y}: {a} {b}");
            }
        }
    }
}
