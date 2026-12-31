//! Tirar uma janela do dock ou da barra e levar pela tela, presa ao mouse pela barra de título.
use crate::estado::Area;

/// Por onde o mouse a segura: a parte da largura (0 a 1) e quantos pixels abaixo do topo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pega {
    pub ao_lado: f32,
    pub abaixo: i32,
}
/// `ao_lado`: onde a pessoa pegou na miniatura. Perto das pontas, chega para dentro, longe dos botões da janela.
pub fn pega(ao_lado: f32, escala: f32) -> Pega {
    Pega {
        ao_lado: ao_lado.clamp(0.1, 0.8),
        abaixo: (16.0 * escala) as i32,
    }
}
/// O canto da janela com o mouse em `ponto`.
pub fn canto((x, y): (i32, i32), largura: i32, p: Pega) -> (i32, i32) {
    (x - (largura as f32 * p.ao_lado) as i32, y - p.abaixo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encaixe {
    /// Fica onde foi solta.
    Nenhum,
    Maximizar,
    /// Metade da tela.
    Esquerda,
    Direita,
}
/// Como no Windows: vale encostar o mouse na borda da tela.
pub fn encaixe((x, y): (i32, i32), (l, t, r, _): Area) -> Encaixe {
    if y <= t + 1 {
        Encaixe::Maximizar
    } else if x <= l + 1 {
        Encaixe::Esquerda
    } else if x >= r - 2 {
        Encaixe::Direita
    } else {
        Encaixe::Nenhum
    }
}
/// (x, y, largura, altura) da metade da área livre.
pub fn metade((l, t, r, b): Area, esquerda: bool) -> (i32, i32, i32, i32) {
    let meio = (r - l) / 2;
    if esquerda {
        (l, t, meio, b - t)
    } else {
        (l + meio, t, r - l - meio, b - t)
    }
}
/// Solta em cima do dock, a barra de título ficaria atrás dele: sobe até dar para pegar de novo.
pub fn ao_alcance((x, y): (i32, i32), (_, t, _, b): Area, escala: f32) -> (i32, i32) {
    (x, y.min(b - (48.0 * escala) as i32).max(t))
}

/// O menor lado do lugar manda, como numa foto numa moldura: onde a imagem da janela aparece dentro dele.
pub fn dentro([x, y, w, h]: [f32; 4], (iw, ih): (f32, f32)) -> [f32; 4] {
    let k = (w / iw.max(1.0)).min(h / ih.max(1.0)).min(1.0);
    let (lw, lh) = (iw * k, ih * k);
    [x + (w - lw) / 2.0, y + (h - lh) / 2.0, lw, lh]
}
/// A miniatura crescendo até virar a janela, sem escapar do mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subida {
    /// O tamanho no começo e no fim.
    pub de: (f32, f32),
    pub ate: (f32, f32),
    /// Em que parte da imagem o mouse está, no começo e no fim (0 a 1).
    pub pegou: (f32, f32),
    pub fica: (f32, f32),
}
impl Subida {
    /// `quanto`: 0 é a miniatura, 1 a janela; passa um pouco de 1 no embalo.
    pub fn em(&self, (x, y): (i32, i32), quanto: f32) -> [f32; 4] {
        let entre = |a: f32, b: f32| a + (b - a) * quanto;
        let (w, h) = (entre(self.de.0, self.ate.0).max(1.0), entre(self.de.1, self.ate.1).max(1.0));
        let (px, py) = (entre(self.pegou.0, self.fica.0), entre(self.pegou.1, self.fica.1));
        [x as f32 - px * w, y as f32 - py * h, w, h]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn presa_ao_mouse() {
        let p = pega(0.5, 1.0);
        assert_eq!(canto((1000, 500), 800, p), (600, 484));
        assert_eq!(canto((-1000, 16), 800, p), (-1400, 0), "monitor à esquerda");
        assert_eq!((pega(0.0, 1.0).ao_lado, pega(1.0, 2.0).ao_lado, pega(1.0, 2.0).abaixo), (0.1, 0.8, 32));
    }
    #[test]
    fn bordas_da_tela() {
        let m = (-1920, 0, 0, 1080);
        let e = |x, y| encaixe((x, y), m);
        assert_eq!((e(-900, 0), e(-1920, 500), e(-1, 500)), (Encaixe::Maximizar, Encaixe::Esquerda, Encaixe::Direita));
        assert_eq!((e(-900, 1079), e(-1900, 40)), (Encaixe::Nenhum, Encaixe::Nenhum));
        let (a, b) = (metade((0, 30, 1367, 1010), true), metade((0, 30, 1367, 1010), false));
        assert_eq!((a, b), ((0, 30, 683, 980), (683, 30, 684, 980)));
        assert_eq!(ao_alcance((5, 1060), (0, 0, 1920, 1000), 1.0), (5, 952));
        assert_eq!(ao_alcance((5, -3), (0, 32, 1920, 1000), 1.0), (5, 32));
    }
    #[test]
    fn cresce_da_miniatura_ate_a_janela() {
        assert_eq!(dentro([10.0, 10.0, 200.0, 200.0], (400.0, 200.0)), [10.0, 60.0, 200.0, 100.0]);
        assert_eq!(dentro([0.0, 0.0, 200.0, 200.0], (100.0, 100.0)), [50.0, 50.0, 100.0, 100.0], "não estica as pequenas");
        let s = Subida {
            de: (200.0, 100.0),
            ate: (800.0, 400.0),
            pegou: (0.5, 0.5),
            fica: (0.5, 0.04),
        };
        assert_eq!(s.em((100, 50), 0.0), [0.0, 0.0, 200.0, 100.0]);
        assert_eq!(s.em((1000, 516), 1.0), [600.0, 500.0, 800.0, 400.0]);
        for i in 0..=20 {
            let [x, y, w, h] = s.em((300, 300), i as f32 / 20.0);
            assert!(x < 300.0 && x + w > 300.0 && y < 300.0 && y + h > 300.0, "o mouse não solta a imagem");
        }
    }
}
