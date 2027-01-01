//! Aumentar uma imagem sem borrar. Não há modelo nem nada aprendido: é conta, feita em todos os núcleos, e só ocupa a
//! memória da imagem que sai.
//! 1. Cada ponto novo é uma média dos vizinhos, pesada ao longo do contorno que passa ali, e não através dele: as linhas
//!    inclinadas saem lisas, sem serrilhado.
//! 2. O contorno é apertado: cada ponto busca a cor um pouco mais longe dele, do lado em que já está.
//! 3. O detalhe fino é realçado, menos onde o contraste já é alto.
//!
//! Nenhum passo sai do intervalo dos vizinhos, então não aparecem halos.

/// Quanto apertar os contornos e realçar o detalhe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jeito {
    /// Traço e cores chapadas.
    Desenho,
    Foto,
}
/// Três números por ponto, de 0 a 1, guardados em metade do espaço: num papel de parede 4K são 50 MB a menos por vez.
struct Plano {
    w: usize,
    h: usize,
    p: Vec<[u16; 3]>,
}
fn guardar(c: [f32; 3]) -> [u16; 3] {
    c.map(|v| (v * 65535.0 + 0.5) as u16)
}
fn usar(c: [u16; 3]) -> [f32; 3] {
    c.map(|v| v as f32 * (1.0 / 65535.0))
}
impl Plano {
    fn em(&self, x: isize, y: isize) -> [f32; 3] {
        usar(self.p[y.clamp(0, self.h as isize - 1) as usize * self.w + x.clamp(0, self.w as isize - 1) as usize])
    }
}
fn luz(c: [f32; 3]) -> f32 {
    c[0] * 0.114 + c[1] * 0.587 + c[2] * 0.299
}
/// Reparte as linhas da imagem que sai entre os núcleos, deixando um livre para o resto do PC.
fn por_linhas<T: Send>(saida: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 12);
    let linhas = saida.len() / w.max(1);
    let cada = linhas.div_ceil(n).max(1) * w;
    std::thread::scope(|s| {
        for (i, parte) in saida.chunks_mut(cada).enumerate() {
            let f = &f;
            s.spawn(move || parte.chunks_mut(w).enumerate().for_each(|(j, l)| f(i * cada / w + j, l)));
        }
    });
}
fn aumentar(de: &Plano, w: usize, h: usize) -> Plano {
    let (kx, ky) = (de.w as f32 / w as f32, de.h as f32 / h as f32);
    let claro: Vec<f32> = de.p.iter().map(|c| luz(usar(*c))).collect();
    let l = |x: isize, y: isize| claro[y.clamp(0, de.h as isize - 1) as usize * de.w + x.clamp(0, de.w as isize - 1) as usize];
    let mut p = vec![[0u16; 3]; w * h];
    por_linhas(&mut p, w, |y, linha| {
        let sy = (y as f32 + 0.5) * ky - 0.5;
        let (iy, fy) = (sy.floor() as isize, sy - sy.floor());
        for (x, sai) in linha.iter_mut().enumerate() {
            let sx = (x as f32 + 0.5) * kx - 0.5;
            let (ix, fx) = (sx.floor() as isize, sx - sx.floor());
            // Para onde a luz muda em volta, e se muda sempre para o mesmo lado
            let (mut xx, mut yy, mut xy) = (1e-6f32, 1e-6f32, 0.0f32);
            for (dx, dy, peso) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                let (cx, cy) = (ix + dx, iy + dy);
                let gx = (l(cx + 1, cy) - l(cx - 1, cy)) * 2.0 + l(cx + 1, cy - 1) - l(cx - 1, cy - 1) + l(cx + 1, cy + 1) - l(cx - 1, cy + 1);
                let gy = (l(cx, cy + 1) - l(cx, cy - 1)) * 2.0 + l(cx - 1, cy + 1) - l(cx - 1, cy - 1) + l(cx + 1, cy + 1) - l(cx + 1, cy - 1);
                xx += gx * gx * peso;
                yy += gy * gy * peso;
                xy += gx * gy * peso;
            }
            let raiz = ((xx - yy) * (xx - yy) + 4.0 * xy * xy).sqrt();
            let certeza = (raiz / (xx + yy)).clamp(0.0, 1.0) * ((xx + yy) * 40.0).min(1.0);
            let angulo = 0.5 * (2.0 * xy).atan2(xx - yy);
            let (sen, cos) = angulo.sin_cos();
            // Comprido ao longo do contorno
            let longo = 1.0 - 0.5 * certeza;
            let (mut soma, mut pesos) = ([0.0f32; 3], 0.0f32);
            let (mut menor, mut maior) = ([f32::MAX; 3], [f32::MIN; 3]);
            for dy in -1..=2 {
                for dx in -1..=2 {
                    let (rx, ry) = (dx as f32 - fx, dy as f32 - fy);
                    let (u, v) = (rx * cos + ry * sen, (ry * cos - rx * sen) * longo);
                    let d2 = (u * u + v * v).min(4.0);
                    // Um Lanczos de raio 2, sem seno nem raiz
                    let (a, b) = (0.4 * d2 - 1.0, 0.25 * d2 - 1.0);
                    let peso = (1.5625 * a * a - 0.5625) * b * b;
                    let c = de.em(ix + dx, iy + dy);
                    for i in 0..3 {
                        soma[i] += c[i] * peso;
                        if (0..=1).contains(&dx) && (0..=1).contains(&dy) {
                            menor[i] = menor[i].min(c[i]);
                            maior[i] = maior[i].max(c[i]);
                        }
                    }
                    pesos += peso;
                }
            }
            *sai = guardar([0, 1, 2].map(|i| (soma[i] / pesos).clamp(menor[i], maior[i])));
        }
    });
    Plano { w, h, p }
}
/// Os contornos ficam mais estreitos: cada ponto busca a cor um pouco mais longe deles, do lado em que já está. Como
/// busca entre um ponto e outro, a linha aperta sem virar escada.
/// `desde`: mais fraco que isto não é contorno, é pele, céu ou tecido, e fica como está.
fn apertar(de: &Plano, forca: f32, desde: f32) -> Plano {
    // A direção vem de uma luz um pouco alisada, para o grão da imagem não mandar nela
    let mut luzes = vec![0.0f32; de.p.len()];
    por_linhas(&mut luzes, de.w, |y, linha| {
        for (x, sai) in linha.iter_mut().enumerate() {
            let v = |dx, dy| luz(de.em(x as isize + dx, y as isize + dy));
            *sai = (v(0, 0) * 4.0 + (v(-1, 0) + v(1, 0) + v(0, -1) + v(0, 1)) * 2.0 + v(-1, -1) + v(1, -1) + v(-1, 1) + v(1, 1)) / 16.0;
        }
    });
    let l = |x: isize, y: isize| luzes[y.clamp(0, de.h as isize - 1) as usize * de.w + x.clamp(0, de.w as isize - 1) as usize];
    let mut p = vec![[0u16; 3]; de.p.len()];
    por_linhas(&mut p, de.w, |y, linha| {
        let y = y as isize;
        for (x, sai) in linha.iter_mut().enumerate() {
            let x = x as isize;
            let (gx, gy) = ((l(x + 1, y) - l(x - 1, y)) / 2.0, (l(x, y + 1) - l(x, y - 1)) / 2.0);
            let g = (gx * gx + gy * gy).sqrt();
            if g < desde {
                *sai = guardar(de.em(x, y));
                continue;
            }
            let (ux, uy) = (gx / g, gy / g);
            // A curva da luz na direção em que ela muda: diz de que lado do contorno o ponto está
            let (xx, yy) = (l(x + 1, y) - 2.0 * l(x, y) + l(x - 1, y), l(x, y + 1) - 2.0 * l(x, y) + l(x, y - 1));
            let xy = (l(x + 1, y + 1) + l(x - 1, y - 1) - l(x + 1, y - 1) - l(x - 1, y + 1)) / 4.0;
            let curva = ux * ux * xx + 2.0 * ux * uy * xy + uy * uy * yy;
            let anda = (-curva / (g * 0.5)).clamp(-1.0, 1.0) * forca * ((g - desde) / (desde * 3.0)).min(1.0);
            let (px, py) = (x as f32 + ux * anda, y as f32 + uy * anda);
            let (ix, iy) = (px.floor(), py.floor());
            let (fx, fy) = (px - ix, py - iy);
            let (ix, iy) = (ix as isize, iy as isize);
            let (a, b, c, d) = (de.em(ix, iy), de.em(ix + 1, iy), de.em(ix, iy + 1), de.em(ix + 1, iy + 1));
            *sai = guardar([0, 1, 2].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy));
        }
    });
    Plano { w: de.w, h: de.h, p }
}
fn realcar(de: &Plano, forca: f32) -> Plano {
    let mut p = vec![[0u16; 3]; de.p.len()];
    por_linhas(&mut p, de.w, |y, linha| {
        let y = y as isize;
        for (x, sai) in linha.iter_mut().enumerate() {
            let x = x as isize;
            let (c, v) = (de.em(x, y), [de.em(x - 1, y), de.em(x + 1, y), de.em(x, y - 1), de.em(x, y + 1)]);
            let l = v.map(luz);
            let (menor, maior) = (l.iter().fold(luz(c), |a, b| a.min(*b)), l.iter().fold(luz(c), |a, b| a.max(*b)));
            // Perto do preto, do branco ou de um contorno forte sobra pouco espaço: quase não mexe
            let espaco = (menor.min(1.0 - maior) / maior.max(1e-3)).clamp(0.0, 1.0).sqrt();
            let k = -forca * espaco;
            *sai = guardar([0, 1, 2].map(|i| {
                let soma: f32 = v.iter().map(|v| v[i]).sum();
                let (a, b) = (v.iter().fold(c[i], |a, b| a.min(b[i])), v.iter().fold(c[i], |a, b| a.max(b[i])));
                ((c[i] + soma * k) / (1.0 + 4.0 * k)).clamp(a, b)
            }));
        }
    });
    Plano { w: de.w, h: de.h, p }
}
/// Os quadradinhos e a sujeira em volta das linhas, que a compressão do JPEG deixa: alisa só o que muda pouco.
fn limpar(de: &Plano, limite: f32) -> Plano {
    let mut p = vec![[0u16; 3]; de.p.len()];
    por_linhas(&mut p, de.w, |y, linha| {
        for (x, sai) in linha.iter_mut().enumerate() {
            let c = de.em(x as isize, y as isize);
            let (mut soma, mut pesos) = (c, 1.0f32);
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let v = de.em(x as isize + dx, y as isize + dy);
                    let longe = (0..3).map(|i| (v[i] - c[i]).abs()).fold(0.0, f32::max) / limite;
                    if longe < 1.0 && (dx, dy) != (0, 0) {
                        let peso = (1.0 - longe * longe) / (1.0 + 0.5 * (dx * dx + dy * dy) as f32);
                        (0..3).for_each(|i| soma[i] += v[i] * peso);
                        pesos += peso;
                    }
                }
            }
            *sai = guardar(soma.map(|s| s / pesos));
        }
    });
    Plano { w: de.w, h: de.h, p }
}
/// O tamanho que cobre a tela sem mudar a proporção, e nunca menos que o original nem mais de quatro vezes ele.
pub fn tamanho((w, h): (u32, u32), (tw, th): (u32, u32)) -> (u32, u32) {
    let k = (tw as f64 / w.max(1) as f64).max(th as f64 / h.max(1) as f64).clamp(1.0, 4.0);
    ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32)
}
/// `pixels`: quatro bytes por ponto, sendo o último ignorado. Devolve no mesmo formato, opaco. `anda`: quanto já foi, de
/// 0 a 1; se devolver falso, desiste.
pub fn melhorar(pixels: &[u8], (w, h): (u32, u32), (tw, th): (u32, u32), jeito: Jeito, mut anda: impl FnMut(f32) -> bool) -> Option<Vec<u8>> {
    let (w, h, tw, th) = (w as usize, h as usize, tw as usize, th as usize);
    if w == 0 || h == 0 || tw < w || th < h || pixels.len() < w * h * 4 {
        return None;
    }
    let mut p = Plano {
        w,
        h,
        p: pixels.as_chunks::<4>().0[..w * h]
            .iter()
            .map(|c| [c[0], c[1], c[2]].map(|v| v as u16 * 257))
            .collect(),
    };
    let (limpeza, aperto, desde, realce) = match jeito {
        Jeito::Desenho => (0.030, 0.28, 0.005, 0.05),
        Jeito::Foto => (0.014, 0.22, 0.022, 0.07),
    };
    p = limpar(&p, limpeza);
    // De duas em duas vezes: cada passo encontra contornos já lisos
    let dobras = if tw > w * 2 { 2 } else { 1 };
    let partes = (dobras * 4 + 1) as f32;
    let mut feito = 0.0;
    let mut passou = || {
        feito += 1.0;
        anda(feito / partes)
    };
    passou().then_some(())?;
    for i in 0..dobras {
        let (nw, nh) = if i + 1 == dobras { (tw, th) } else { (w * 2, h * 2) };
        p = aumentar(&p, nw, nh);
        passou().then_some(())?;
        for _ in 0..2 {
            p = apertar(&p, aperto, desde);
            passou().then_some(())?;
        }
        p = realcar(&p, realce);
        passou().then_some(())?;
    }
    Some(
        p.p.iter()
            .flat_map(|c| [c[0], c[1], c[2], u16::MAX].map(|v| ((v as u32 + 128) / 257) as u8))
            .collect(),
    )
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
    fn cresce_sem_halo_e_com_contorno_mais_estreito_que_o_esticado() {
        for jeito in [Jeito::Desenho, Jeito::Foto] {
            let r = melhorar(&faixa(20, 12), (20, 12), (60, 36), jeito, |_| true).unwrap();
            assert_eq!(r.len(), 60 * 36 * 4);
            let linha = &r.as_chunks::<4>().0[60 * 18..60 * 19];
            assert!(
                linha.iter().all(|p| (20..=230).contains(&p[0]) && p[3] == 255),
                "nada mais escuro nem mais claro que o original"
            );
            let no_meio = linha.iter().filter(|p| (30..220).contains(&p[0])).count();
            assert!(no_meio <= 3, "{jeito:?}: {no_meio}");
        }
    }
    #[test]
    fn cor_lisa_continua_lisa() {
        let r = melhorar(&[90u8; 9 * 9 * 4], (9, 9), (20, 20), Jeito::Foto, |_| true).unwrap();
        assert!(r.as_chunks::<4>().0.iter().all(|p| p[0] == 90 && p[2] == 90));
    }
    #[test]
    fn recusa_o_que_nao_da() {
        assert!(melhorar(&[0; 4], (2, 2), (4, 4), Jeito::Foto, |_| true).is_none());
        assert!(melhorar(&faixa(8, 8), (8, 8), (4, 4), Jeito::Foto, |_| true).is_none());
        assert!(melhorar(&faixa(8, 8), (8, 8), (16, 16), Jeito::Foto, |_| false).is_none(), "desistiu");
        assert!(melhorar(&faixa(1, 1), (1, 1), (4, 4), Jeito::Foto, |_| true).is_some());
    }
    #[test]
    fn tamanhos() {
        assert_eq!(tamanho((960, 540), (1920, 1080)), (1920, 1080));
        assert_eq!(tamanho((1000, 1000), (1920, 1080)), (1920, 1920));
        assert_eq!((tamanho((4000, 3000), (1920, 1080)), tamanho((100, 100), (1920, 1080))), ((4000, 3000), (400, 400)));
    }
}
