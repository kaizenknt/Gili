//! Anotar uma captura: as ferramentas, a barra delas e a forma de cada risco.
use smooth_shapes::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ferramenta {
    Seta,
    Caixa,
    Caneta,
    Marca,
    Texto,
    Numero,
    Borrao,
}
pub const FERRAMENTAS: [(Ferramenta, char, &str); 7] = [
    (Ferramenta::Seta, '\u{E8AD}', "Seta"),
    (Ferramenta::Caixa, '\u{E739}', "Caixa"),
    (Ferramenta::Caneta, '\u{E70F}', "Caneta"),
    (Ferramenta::Marca, '\u{E7E6}', "Marca-texto"),
    (Ferramenta::Texto, '\u{E8D2}', "Texto"),
    (Ferramenta::Numero, '\u{E8EF}', "Números"),
    (Ferramenta::Borrao, '\u{F0E2}', "Borrar"),
];
pub const CORES: [u32; 5] = [0xFF453A, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Botao {
    Ferramenta(usize),
    Cor(usize),
    Desfazer,
    Copiar,
    Salvar,
    Fechar,
}
pub const ALTURA: f32 = 48.0;
/// Os botões da barra e a largura dela.
pub fn barra() -> (Vec<(Botao, Rect)>, f32) {
    let (mut l, mut x) = (vec![], 8.0);
    let mut por = |b, w: f32, depois: f32| {
        l.push((b, rect(x, 7.0, w, 34.0)));
        x += w + depois;
    };
    (0..FERRAMENTAS.len()).for_each(|i| por(Botao::Ferramenta(i), 36.0, 2.0));
    por(Botao::Desfazer, 36.0, 10.0);
    (0..CORES.len()).for_each(|i| por(Botao::Cor(i), 24.0, 2.0));
    por(Botao::Fechar, 36.0, 6.0);
    por(Botao::Salvar, 76.0, 6.0);
    por(Botao::Copiar, 84.0, 8.0);
    (l, x)
}
/// Embaixo da escolha; sem lugar, em cima; sem nenhum dos dois, dentro dela.
pub fn lugar_da_barra(a: Rect, largura: f32, tela: (f32, f32)) -> (f32, f32) {
    let x = (a.cx() - largura / 2.0).clamp(8.0, (tela.0 - largura - 8.0).max(8.0));
    let y = match () {
        _ if a.bottom() + 12.0 + ALTURA <= tela.1 - 8.0 => a.bottom() + 12.0,
        _ if a.y - 12.0 - ALTURA >= 8.0 => a.y - 12.0 - ALTURA,
        _ => a.bottom() - 16.0 - ALTURA,
    };
    (x, y)
}
/// O retângulo entre dois cantos quaisquer.
pub fn entre(a: (f32, f32), b: (f32, f32)) -> Rect {
    rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
}
pub type Ponto = (f32, f32);
/// A haste e a ponta de uma seta: a haste acaba dentro da ponta, para não sobrar na frente dela.
pub fn seta(a: Ponto, b: Ponto, largura: f32) -> ([Ponto; 2], [Ponto; 3]) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let c = dx.hypot(dy).max(0.01);
    let (ux, uy) = (dx / c, dy / c);
    let ponta = (largura * 4.6).min(c * 0.7);
    let base = (b.0 - ux * ponta, b.1 - uy * ponta);
    let asa = ponta * 0.5;
    let haste = (b.0 - ux * ponta * 0.8, b.1 - uy * ponta * 0.8);
    ([a, haste], [b, (base.0 - uy * asa, base.1 + ux * asa), (base.0 + uy * asa, base.1 - ux * asa)])
}
/// Os quadradinhos do borrão que cobrem um retângulo, presos à grade da imagem para não dançar.
pub fn quadradinhos(r: Rect, lado: f32) -> Vec<Rect> {
    let (x0, y0) = ((r.x / lado).floor() as i32, (r.y / lado).floor() as i32);
    let (x1, y1) = ((r.right() / lado).ceil() as i32, (r.bottom() / lado).ceil() as i32);
    let mut l = vec![];
    for y in y0..y1 {
        for x in x0..x1 {
            let (a, b) = ((x as f32 * lado).max(r.x), (y as f32 * lado).max(r.y));
            let (c, d) = (((x + 1) as f32 * lado).min(r.right()), ((y + 1) as f32 * lado).min(r.bottom()));
            if c > a && d > b {
                l.push(rect(a, b, c - a, d - b));
            }
        }
    }
    l
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn barra_cabe() {
        let (l, w) = barra();
        assert!(l.windows(2).all(|p| p[0].1.right() <= p[1].1.x) && l.last().unwrap().1.right() < w && w < 700.0);
        let tela = (1920.0, 1080.0);
        assert_eq!(lugar_da_barra(rect(500.0, 300.0, 400.0, 200.0), w, tela).1, 512.0);
        assert_eq!(lugar_da_barra(rect(500.0, 800.0, 400.0, 270.0), w, tela).1, 740.0);
        let (x, y) = lugar_da_barra(rect(0.0, 0.0, 1920.0, 1080.0), w, tela);
        assert!(x > 0.0 && y + ALTURA < 1080.0);
    }
    #[test]
    fn formas() {
        let (haste, ponta) = seta((0.0, 0.0), (100.0, 0.0), 5.0);
        assert!(haste[1].0 < 100.0 && ponta[0] == (100.0, 0.0) && (ponta[1].1 + ponta[2].1).abs() < 0.01);
        let q = quadradinhos(rect(5.0, 5.0, 20.0, 12.0), 10.0);
        let soma: f32 = q.iter().map(|r| r.w * r.h).sum();
        assert!((soma - 240.0).abs() < 0.01 && q.iter().all(|r| r.w <= 10.0 && r.x >= 5.0));
        assert_eq!(entre((9.0, 1.0), (2.0, 5.0)), rect(2.0, 1.0, 7.0, 4.0));
    }
}
