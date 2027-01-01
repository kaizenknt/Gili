//! Aumentar uma imagem pequena e deixá-la nítida, com uma rede neural pequena que vem dentro do programa: nada é baixado
//! nem sai do PC. Quem roda a rede é `neural.rs`; aqui se escolhe o tamanho, se acerta a cor e se entrega na medida da tela.
//!
//! As redes são as compactas do Real-ESRGAN (redes/LICENSE), com 0,6 e 1,2 milhão de pesos.
use crate::neural::{aumentar, Rede};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jeito {
    /// Traço e cores chapadas.
    Desenho,
    Foto,
}
/// Mais pontos que isto na entrada só demorariam: a rede multiplica por dezesseis.
const PONTOS: f64 = 1_600_000.0;

/// O tamanho que cobre a tela sem mudar a proporção, e nunca mais de quatro vezes o original.
pub fn tamanho((w, h): (u32, u32), (tw, th): (u32, u32)) -> (u32, u32) {
    let k = (tw as f64 / w.max(1) as f64).max(th as f64 / h.max(1) as f64).min(4.0);
    ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32)
}
/// De que tamanho a imagem entra na rede. Perto do tamanho final ela não teria o que criar: entra com dois terços dele.
fn entrada((w, h): (u32, u32), (tw, _): (u32, u32)) -> (usize, usize) {
    let (w, h) = (w as f64, h as f64);
    let k = (tw as f64 * 0.67 / w).min((PONTOS / (w * h)).sqrt()).min(1.0);
    (((w * k).round() as usize).max(1), ((h * k).round() as usize).max(1))
}
/// Para cada ponto da saída: a partir de qual da entrada, e quanto pesa cada um dali em diante (Lanczos de raio 3, que ao
/// diminuir olha uma área maior).
fn pesos(de: usize, para: usize) -> Vec<(usize, Vec<f32>)> {
    let k = de as f32 / para as f32;
    let (largo, raio) = (k.max(1.0), 3.0 * k.max(1.0));
    let sinc = |x: f32| {
        if x.abs() < 1e-4 {
            1.0
        } else {
            (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x)
        }
    };
    (0..para)
        .map(|i| {
            let meio = (i as f32 + 0.5) * k - 0.5;
            let (a, b) = ((meio - raio).ceil().max(0.0) as usize, ((meio + raio).floor() as usize).min(de - 1));
            let mut p: Vec<f32> = (a..=b).map(|x| (x as f32 - meio) / largo).map(|d| sinc(d) * sinc(d / 3.0)).collect();
            let soma: f32 = p.iter().sum();
            p.iter_mut().for_each(|p| *p /= soma);
            (a, p)
        })
        .collect()
}
/// Muda o tamanho, para mais ou para menos. Quatro bytes por ponto; o último sai opaco.
fn medir(de: &[u8], (w, h): (usize, usize), (tw, th): (usize, usize)) -> Vec<u8> {
    if (w, h) == (tw, th) {
        return de[..w * h * 4].to_vec();
    }
    let (px, py) = (pesos(w, tw), pesos(h, th));
    let mut meio = vec![0u8; tw * h * 3];
    for (y, linha) in meio.chunks_exact_mut(tw * 3).enumerate() {
        let l = de[y * w * 4..][..w * 4].as_chunks::<4>().0;
        for (sai, (a, p)) in linha.as_chunks_mut::<3>().0.iter_mut().zip(&px) {
            *sai = [0, 1, 2].map(|i| l[*a..].iter().zip(p).map(|(c, p)| c[i] as f32 * p).sum::<f32>().round() as u8);
        }
    }
    let mut saida = vec![255u8; tw * th * 4];
    let mut soma = vec![0.0f32; tw * 3];
    for (linha, (a, p)) in saida.chunks_exact_mut(tw * 4).zip(&py) {
        soma.fill(0.0);
        for (i, p) in p.iter().enumerate() {
            soma.iter_mut().zip(&meio[(a + i) * tw * 3..][..tw * 3]).for_each(|(s, v)| *s += *v as f32 * p);
        }
        for (sai, s) in linha.as_chunks_mut::<4>().0.iter_mut().zip(soma.as_chunks::<3>().0) {
            (0..3).for_each(|i| sai[i] = s[i].round() as u8);
        }
    }
    saida
}
/// A rede às vezes escurece ou muda um pouco a cor de uma região. O que se afastou da original, em média, volta; o detalhe
/// que ela criou fica. `vezes`: quantos pontos da grande há em cada lado de um da pequena.
fn acertar_cor(grande: &mut [u8], pequena: &[u8], (w, h): (usize, usize), vezes: usize) {
    let gw = w * vezes;
    let mut falta = vec![[0.0f32; 3]; w * h];
    for (i, f) in falta.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        for sy in 0..vezes {
            let l = grande[((y * vezes + sy) * gw + x * vezes) * 4..][..vezes * 4].as_chunks::<4>().0;
            l.iter().for_each(|p| (0..3).for_each(|k| f[k] -= p[k] as f32));
        }
        (0..3).for_each(|k| f[k] = f[k] / (vezes * vezes) as f32 + pequena[i * 4 + k] as f32);
    }
    // Só a média de uma região, de nove por nove: o que é pequeno é detalhe
    alisar(&mut falta, w, h, 1);
    alisar(&mut falta, h, w, w);
    let em = |x: usize, y: usize| falta[y.min(h - 1) * w + x.min(w - 1)];
    for (y, linha) in grande.chunks_exact_mut(gw * 4).enumerate() {
        let fy = ((y as f32 + 0.5) / vezes as f32 - 0.5).max(0.0);
        for (x, p) in linha.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let fx = ((x as f32 + 0.5) / vezes as f32 - 0.5).max(0.0);
            let (ix, iy) = (fx as usize, fy as usize);
            let (kx, ky) = (fx - ix as f32, fy - iy as f32);
            let (a, b, c, d) = (em(ix, iy), em(ix + 1, iy), em(ix, iy + 1), em(ix + 1, iy + 1));
            for k in 0..3 {
                let f = (a[k] * (1.0 - kx) + b[k] * kx) * (1.0 - ky) + (c[k] * (1.0 - kx) + d[k] * kx) * ky;
                p[k] = (p[k] as f32 + f).round() as u8;
            }
        }
    }
}
/// A média de nove vizinhos numa direção. `passo`: 1 para andar na linha; a largura, para andar na coluna.
fn alisar(v: &mut [[f32; 3]], n: usize, filas: usize, passo: usize) {
    let mut fila = vec![[0.0f32; 3]; n];
    for f in 0..filas {
        let onde = |i: usize| if passo == 1 { f * n + i } else { i * passo + f };
        (0..n).for_each(|i| fila[i] = v[onde(i)]);
        for i in 0..n {
            let perto = (0..9).map(|d| fila[(i + d).saturating_sub(4).min(n - 1)]);
            v[onde(i)] = perto.fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]).map(|s| s / 9.0);
        }
    }
}
/// `bgra`: quatro bytes por ponto, sendo o último ignorado. Devolve no mesmo formato, opaco. `anda`: quanto já foi, de 0 a
/// 1; se devolver falso, desiste.
pub fn melhorar(bgra: &[u8], de: (u32, u32), para: (u32, u32), jeito: Jeito, mut anda: impl FnMut(f32) -> bool) -> Option<Vec<u8>> {
    let (w, h) = (de.0 as usize, de.1 as usize);
    if w == 0 || h == 0 || para.0 == 0 || para.1 == 0 || bgra.len() < w * h * 4 {
        return None;
    }
    let (ew, eh) = entrada(de, para);
    // Já tem mais pontos que a tela, e a rede só veria metade deles: o detalhe de verdade ganha do inventado
    if w >= para.0 as usize && ew * 2 < para.0 as usize {
        return anda(0.5).then(|| medir(bgra, (w, h), (para.0 as usize, para.1 as usize)));
    }
    let rede = Rede::ler(match jeito {
        Jeito::Desenho => include_bytes!("../redes/desenho.rede"),
        Jeito::Foto => include_bytes!("../redes/foto.rede"),
    })?;
    let pequena = medir(bgra, (w, h), (ew, eh));
    let metade = ew * 2 >= para.0 as usize && eh * 2 >= para.1 as usize;
    let (mut grande, gw, gh) = aumentar(&rede, &pequena, (ew, eh), metade, |p| anda(p * 0.94))?;
    acertar_cor(&mut grande, &pequena, (ew, eh), if metade { 2 } else { 4 });
    anda(0.97).then_some(())?;
    Some(medir(&grande, (gw, gh), (para.0 as usize, para.1 as usize)))
}

#[cfg(test)]
mod testes {
    use super::*;
    fn faixa(w: u32, h: u32) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| if i % w < w / 2 { [20, 20, 20, 255] } else { [230, 200, 180, 255] })
            .collect()
    }
    #[test]
    fn contorno_sai_firme_e_a_cor_nao_muda() {
        for jeito in [Jeito::Desenho, Jeito::Foto] {
            let r = melhorar(&faixa(20, 12), (20, 12), (60, 36), jeito, |_| true).unwrap();
            assert_eq!(r.len(), 60 * 36 * 4);
            let linha = &r.as_chunks::<4>().0[60 * 18..60 * 19];
            let no_meio = linha.iter().filter(|p| (50..200).contains(&p[0])).count();
            assert!(no_meio <= 3 && linha.iter().all(|p| p[3] == 255), "{jeito:?}: {no_meio}");
            assert!(linha[10][0] < 32 && linha[50][0] > 218, "{jeito:?}: {:?} {:?}", linha[10], linha[50]);
        }
    }
    #[test]
    fn recusa_o_que_nao_da() {
        assert!(melhorar(&[0; 4], (2, 2), (4, 4), Jeito::Foto, |_| true).is_none());
        assert!(melhorar(&faixa(8, 8), (8, 8), (0, 4), Jeito::Foto, |_| true).is_none());
        assert!(melhorar(&faixa(8, 8), (8, 8), (16, 16), Jeito::Foto, |_| false).is_none(), "desistiu");
        assert!(melhorar(&faixa(1, 1), (1, 1), (4, 4), Jeito::Foto, |_| true).is_some());
    }
    #[test]
    fn tamanhos() {
        assert_eq!(tamanho((960, 540), (1920, 1080)), (1920, 1080));
        assert_eq!(tamanho((1000, 1000), (1920, 1080)), (1920, 1920));
        assert_eq!((tamanho((3840, 2880), (1920, 1080)), tamanho((100, 100), (1920, 1080))), ((1920, 1440), (400, 400)));
        assert_eq!(entrada((640, 360), (1920, 1080)), (640, 360), "pequena entra inteira");
        assert_eq!(entrada((1920, 1080), (1920, 1080)).0, 1286);
        let (w, h) = entrada((3000, 2000), (3840, 2560));
        assert!(w * h < 1_610_000, "não passa do limite");
    }
    #[test]
    fn mudar_de_tamanho_nao_muda_a_cor() {
        let r = medir(&[90u8; 30 * 20 * 4], (30, 20), (7, 41));
        assert!(r.len() == 7 * 41 * 4 && r.as_chunks::<4>().0.iter().all(|p| *p == [90, 90, 90, 255]));
    }
}
