//! O Palco: a janela em uso grande no meio, as outras em miniatura na lateral. Aqui só as contas e a ordem.
use crate::estado::Area;
use smooth_shapes::{rect, Rect};

const MARGEM: f32 = 18.0;
/// Entre uma miniatura e outra, e a altura do nome embaixo dela.
const VAO: f32 = 16.0;
pub const NOME: f32 = 26.0;
/// O botão de sair, no pé da lateral.
pub const SAIR: (f32, f32) = (128.0, 30.0);
/// Mais do que isto fica pequeno demais para reconhecer.
const MAIS: usize = 6;

/// Quem está no palco e quem espera na lateral, de cima para baixo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ordem {
    pub cena: isize,
    pub fila: Vec<isize>,
}
impl Ordem {
    /// `abertas`: a mais à frente primeiro, que é a que está no palco. Quem sai do palco fica com a vaga de quem entrou.
    pub fn acertar(&mut self, abertas: &[isize]) {
        let Some(&nova) = abertas.first() else {
            *self = Ordem::default();
            return;
        };
        let velha = std::mem::replace(&mut self.cena, nova);
        if velha != nova && abertas.contains(&velha) && !self.fila.contains(&velha) {
            match self.fila.iter().position(|h| *h == nova) {
                Some(i) => self.fila[i] = velha,
                None => self.fila.insert(0, velha),
            }
        }
        self.fila.retain(|h| *h != nova && abertas.contains(h));
        for h in &abertas[1..] {
            if !self.fila.contains(h) {
                self.fila.push(*h);
            }
        }
    }
}
/// Onde tudo fica, em pixels da tela. `livre`: o monitor sem as barras, e `k`, os pixels de uma unidade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    pub palco: Rect,
    lateral: Rect,
    k: f32,
}
pub fn medidas((l, t, r, b): Area, k: f32) -> Medidas {
    let (w, h) = ((r - l) as f32, (b - t) as f32);
    let lado = (w * 0.125).clamp(140.0 * k, 260.0 * k).round();
    let m = (MARGEM * k).round();
    let x = l as f32 + m * 2.0 + lado;
    Medidas {
        palco: rect(x, t as f32 + m, r as f32 - m - x, h - m * 2.0),
        lateral: rect(l as f32 + m, t as f32 + m, lado, h - m * 2.0),
        k,
    }
}
impl Medidas {
    fn altura(&self) -> f32 {
        (self.lateral.w * 0.6).round()
    }
    /// Quantas miniaturas cabem.
    pub fn cabem(&self) -> usize {
        let livre = self.lateral.h - (SAIR.1 + VAO) * self.k;
        let uma = self.altura() + (NOME + VAO) * self.k;
        ((livre / uma) as usize).clamp(1, MAIS)
    }
    /// O lugar de cada miniatura, sem o nome embaixo, e o do botão de sair.
    pub fn vagas(&self, n: usize) -> (Vec<Rect>, Rect) {
        let (n, k) = (n.min(self.cabem()), self.k);
        let uma = self.altura() + (NOME + VAO) * k;
        let (sw, sh) = (SAIR.0 * k, SAIR.1 * k);
        let y = (self.lateral.cy() - (uma * n as f32 + sh) / 2.0).round();
        let vagas = (0..n).map(|i| rect(self.lateral.x, y + uma * i as f32, self.lateral.w, self.altura())).collect();
        (vagas, rect(self.lateral.x, y + uma * n as f32, sw.min(self.lateral.w), sh))
    }
    /// Onde uma janela deste tamanho fica no palco. As grandes ocupam tudo; as pequenas só vão para o meio.
    pub fn no_palco(&self, (w, h): (i32, i32), estica: bool) -> (i32, i32, i32, i32) {
        let p = self.palco;
        let pequena = w as f32 * (h as f32) < p.w * p.h * 0.3;
        if estica && !pequena {
            return (p.x as i32, p.y as i32, p.w as i32, p.h as i32);
        }
        let (w, h) = if estica { (w.min(p.w as i32), h.min(p.h as i32)) } else { (w, h) };
        let (x, y) = (p.cx() as i32 - w / 2, p.cy() as i32 - h / 2);
        (x.max(p.x as i32), y.max(p.y as i32), w, h)
    }
}
/// Uma janela de `w` por `h` dentro da vaga, sem deformar, encostada embaixo para o nome ficar junto dela.
pub fn caber(vaga: Rect, (w, h): (i32, i32)) -> Rect {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (vaga.w / w).min(vaga.h / h).min(1.0);
    let (w, h) = ((w * k).round().max(1.0), (h * k).round().max(1.0));
    rect((vaga.cx() - w / 2.0).round(), (vaga.bottom() - h).round(), w, h)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn troca_de_lugar() {
        let mut o = Ordem::default();
        o.acertar(&[1, 2, 3]);
        assert_eq!(o, Ordem { cena: 1, fila: vec![2, 3] });
        o.acertar(&[3, 1, 2]);
        assert_eq!(o, Ordem { cena: 3, fila: vec![2, 1] }, "a 1 fica na vaga da 3");
        o.acertar(&[9, 3, 1, 2]);
        assert_eq!(o, Ordem { cena: 9, fila: vec![3, 2, 1] }, "uma nova");
        o.acertar(&[2, 3]);
        assert_eq!(o, Ordem { cena: 2, fila: vec![3] }, "a do palco fechou");
        o.acertar(&[]);
        assert_eq!(o, Ordem::default());
    }
    #[test]
    fn nada_sai_da_tela() {
        for (area, k) in [
            ((0, 30, 1920, 956), 1.0),
            ((1920, 0, 4480, 1380), 1.5),
            ((0, 0, 1366, 700), 1.0),
            ((0, 0, 1280, 600), 1.25),
        ] {
            let m = medidas(area, k);
            for n in 0..9 {
                let (v, sair) = m.vagas(n);
                assert!(v.len() == n.min(m.cabem()) && sair.bottom() <= area.3 as f32, "{area:?} {n}");
                assert!(v.iter().all(|v| v.y >= area.1 as f32 && v.right() < m.palco.x && v.bottom() + NOME * k <= sair.y));
            }
            let (x, y, w, h) = m.no_palco((1200, 800), true);
            assert!(x + w <= area.2 && y + h <= area.3);
            let pequena = m.no_palco((300, 200), true);
            assert_eq!((pequena.2, pequena.3), (300, 200));
        }
    }
    #[test]
    fn miniatura_sem_deformar() {
        let r = caber(rect(10.0, 10.0, 240.0, 144.0), (1600, 900));
        assert_eq!((r.w, r.h, r.bottom()), (240.0, 135.0, 154.0));
    }
}
