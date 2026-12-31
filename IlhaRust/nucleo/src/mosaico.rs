//! Onde cada janela fica no mosaico: a principal à esquerda, as outras empilhadas à direita.
use crate::estado::Area;

const ESPACO: i32 = 10;
const PRINCIPAL: f32 = 0.55;

/// Mantém a ordem que a pessoa escolheu; as novas entram no fim e as que saíram somem.
pub fn acertar(ordem: &mut Vec<isize>, abertas: &[isize]) {
    ordem.retain(|h| abertas.contains(h));
    for h in abertas {
        if !ordem.contains(h) {
            ordem.push(*h);
        }
    }
}
/// (x, y, largura, altura) de cada uma, na ordem.
pub fn lugares(n: usize, (l, t, r, b): Area) -> Vec<(i32, i32, i32, i32)> {
    let (x, y, w, h) = (l + ESPACO, t + ESPACO, r - l - ESPACO * 2, b - t - ESPACO * 2);
    if n <= 1 {
        return vec![(x, y, w, h); n];
    }
    let grande = ((w - ESPACO) as f32 * PRINCIPAL) as i32;
    let resto = n as i32 - 1;
    let cada = (h - ESPACO * (resto - 1)) / resto;
    let pilha = (0..resto).map(|i| (x + grande + ESPACO, y + i * (cada + ESPACO), w - grande - ESPACO, cada));
    std::iter::once((x, y, grande, h)).chain(pilha).collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tecla {
    Principal,
    Antes,
    Depois,
    FocoAntes,
    FocoDepois,
    Pausa,
}
/// Muda a ordem ou devolve a janela que deve ganhar o foco.
pub fn teclar(ordem: &mut Vec<isize>, atual: isize, t: Tecla) -> Option<isize> {
    let i = ordem.iter().position(|h| *h == atual);
    let n = ordem.len();
    match (t, i) {
        (Tecla::Principal, Some(i)) => {
            let h = ordem.remove(i);
            ordem.insert(0, h);
        }
        (Tecla::Antes, Some(i)) if i > 0 => ordem.swap(i, i - 1),
        (Tecla::Depois, Some(i)) if i + 1 < n => ordem.swap(i, i + 1),
        (Tecla::FocoAntes, _) if n > 0 => return Some(ordem[(i.unwrap_or(0) + n - 1) % n]),
        (Tecla::FocoDepois, _) if n > 0 => return Some(ordem[i.map_or(0, |i| (i + 1) % n)]),
        _ => {}
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cabe_tudo_sem_sobrepor() {
        for n in 1..7 {
            let l = lugares(n, (0, 32, 1920, 1080));
            assert_eq!(l.len(), n);
            for (i, a) in l.iter().enumerate() {
                assert!(a.0 >= 10 && a.1 >= 42 && a.0 + a.2 <= 1910 && a.1 + a.3 <= 1070);
                assert!(l[i + 1..].iter().all(|b| a.0 + a.2 <= b.0 || a.1 + a.3 <= b.1));
            }
        }
        assert!(lugares(0, (0, 0, 10, 10)).is_empty());
    }
    #[test]
    fn ordem() {
        let mut o = vec![1, 2, 3];
        acertar(&mut o, &[4, 3, 1]);
        assert_eq!(o, [1, 3, 4]);
        assert_eq!(teclar(&mut o, 4, Tecla::Principal), None);
        assert_eq!(o, [4, 1, 3]);
        teclar(&mut o, 4, Tecla::Depois);
        assert_eq!(
            (o.clone(), teclar(&mut o, 3, Tecla::FocoDepois), teclar(&mut o, 1, Tecla::FocoAntes)),
            (vec![1, 4, 3], Some(1), Some(3))
        );
        assert_eq!(teclar(&mut o, 99, Tecla::FocoDepois), Some(1));
    }
}
