//! O ícone de um programa como um desenho de uma cor só, para ficar num ladrilho de vidro.

/// `bgra`: já multiplicado pela transparência. O que é o fundo do ícone some; o resto fica em `tinta`, mais forte quanto
/// mais se destaca dele.
pub fn desenho(bgra: &[u8], w: usize, h: usize, tinta: (u8, u8, u8)) -> Vec<u8> {
    let p = bgra.as_chunks::<4>().0;
    if w < 4 || h < 4 || p.len() < w * h {
        return bgra.to_vec();
    }
    // A cor de verdade e quanto cobre
    let cor = |q: &[u8; 4]| {
        let a = q[3] as f32 / 255.0;
        ([0, 1, 2].map(|i| if a > 0.0 { (q[i] as f32 / 255.0 / a).min(1.0) } else { 0.0 }), a)
    };
    let cheios = p.iter().filter(|q| q[3] > 200).count();
    // O fundo é a cor que mais aparece perto da borda do que é opaco: nos ícones quadrados e redondos, a da placa
    let mut soma = [[0.0f32; 4]; 64];
    for y in 0..h {
        for x in 0..w {
            let q = &p[y * w + x];
            if q[3] < 200 {
                continue;
            }
            let (longe_x, longe_y) = ((x as f32 / w as f32 - 0.5).abs(), (y as f32 / h as f32 - 0.5).abs());
            let peso = if longe_x.max(longe_y) > 0.34 { 1.0 } else { 0.12 };
            let (c, _) = cor(q);
            let i = c.map(|v| (v * 3.99) as usize);
            let s = &mut soma[i[0] * 16 + i[1] * 4 + i[2]];
            (0..3).for_each(|k| s[k] += c[k] * peso);
            s[3] += peso;
        }
    }
    let maior = soma.iter().max_by(|a, b| a[3].total_cmp(&b[3])).copied().unwrap_or_default();
    let total: f32 = soma.iter().map(|s| s[3]).sum();
    let media = |s: &[f32; 4]| [0, 1, 2].map(|i| s[i] / s[3].max(1e-3));
    let longe = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    let fundo = media(&maior);
    // Num degradê a placa se espalha por cores vizinhas
    let parecidas: f32 = soma.iter().filter(|s| s[3] > 0.0 && longe(media(s), fundo) < 0.34).map(|s| s[3]).sum();
    // Só conta como placa se cobre boa parte do ícone e quase toda a borda; senão (um desenho solto, ou um ícone de várias
    // cores) não há fundo para tirar
    let placa = (cheios as f32 > 0.5 * (w * h) as f32 && parecidas > 0.6 * total).then_some(fundo);
    let luz = |c: [f32; 3]| c[0] * 0.114 + c[1] * 0.587 + c[2] * 0.299;
    let mut forca: Vec<f32> = match placa {
        Some(f) => p[..w * h]
            .iter()
            .map(|q| {
                let (c, a) = cor(q);
                a * ((longe(c, f) - 0.16) / 0.50).clamp(0.0, 1.0)
            })
            .collect(),
        None => {
            let maximo = p[..w * h].iter().map(|q| luz(cor(q).0) * (q[3] as f32 / 255.0)).fold(0.05f32, f32::max);
            p[..w * h]
                .iter()
                .map(|q| {
                    let (c, a) = cor(q);
                    a * (0.38 + 0.62 * (luz(c) / maximo).min(1.0))
                })
                .collect()
        }
    };
    // Um desenho fraco demais é esticado até aparecer
    let topo = forca.iter().copied().fold(0.0f32, f32::max);
    if topo > 0.02 && topo < 0.95 {
        forca.iter_mut().for_each(|f| *f /= topo);
    }
    forca
        .iter()
        .flat_map(|f| [tinta.2, tinta.1, tinta.0, 255].map(|c| (c as f32 * f + 0.5) as u8))
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    fn icone(f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..32 * 32).flat_map(|i| f(i % 32, i / 32)).collect()
    }
    fn em(v: &[u8], x: usize, y: usize) -> u8 {
        v[(y * 32 + x) * 4 + 3]
    }
    #[test]
    fn a_placa_some_e_o_desenho_fica() {
        // Um quadrado azul com um X branco no meio
        let meio = |v: usize| (12..20).contains(&v);
        let v = desenho(&icone(|x, y| if meio(x) && meio(y) { [255; 4] } else { [200, 60, 20, 255] }), 32, 32, (255, 255, 255));
        assert_eq!((em(&v, 2, 2), em(&v, 16, 16)), (0, 255));
    }
    #[test]
    fn varias_cores_na_borda_nao_perdem_nenhuma() {
        let v = desenho(
            &icone(|x, _| [[0, 0, 230, 255], [0, 200, 0, 255], [0, 220, 250, 255]][x * 3 / 32]),
            32,
            32,
            (255, 255, 255),
        );
        assert!([2, 16, 30].iter().all(|x| em(&v, *x, 16) > 90));
    }
    #[test]
    fn desenho_solto_continua_inteiro() {
        let dentro = |x: usize, y: usize| (10..22).contains(&x) && (10..22).contains(&y);
        let v = desenho(&icone(|x, y| if dentro(x, y) { [30, 30, 200, 255] } else { [0; 4] }), 32, 32, (0, 0, 0));
        assert_eq!(em(&v, 1, 1), 0);
        assert!(em(&v, 16, 16) > 200);
        assert_eq!(v[(16 * 32 + 16) * 4], 0, "na cor pedida");
    }
    #[test]
    fn estranhos_nao_derrubam() {
        assert_eq!(desenho(&[], 0, 0, (1, 2, 3)), Vec::<u8>::new());
        assert!(desenho(&icone(|_, _| [0; 4]), 32, 32, (255, 255, 255)).iter().all(|b| *b == 0));
        assert_eq!(desenho(&icone(|_, _| [90, 90, 90, 255]), 32, 32, (255, 255, 255)).len(), 4096);
    }
}
