//! Os arquivos de uma pasta de verdade, abertos em cima do dock: o tamanho da janela e o lugar de cada um.
use smooth_shapes::{rect, Rect};

pub const MARGEM: f32 = 12.0;
pub const CELULA: (f32, f32) = (104.0, 102.0);
/// O nome da pasta e os botões, em cima dos arquivos.
pub const TOPO: f32 = 38.0;
const COLUNAS: usize = 5;
const FILEIRAS: usize = 3;
/// Quantos aparecem de uma vez.
pub const NA_TELA: usize = COLUNAS * FILEIRAS;

pub fn tamanho(n: usize) -> (f32, f32) {
    let fileiras = n.div_ceil(COLUNAS).clamp(1, FILEIRAS);
    let colunas = n.clamp(3, COLUNAS); // com menos de três o nome da pasta não caberia
    (colunas as f32 * CELULA.0 + MARGEM * 2.0, TOPO + fileiras as f32 * CELULA.1 + MARGEM * 2.0)
}
/// O lugar do arquivo que está nesta posição da tela.
pub fn celula(i: usize) -> Rect {
    let (c, l) = ((i % COLUNAS) as f32, (i / COLUNAS) as f32);
    rect(MARGEM + c * CELULA.0, MARGEM + TOPO + l * CELULA.1, CELULA.0, CELULA.1)
}
/// O primeiro que aparece, depois de rolar `linhas` para baixo.
pub fn rolar(primeiro: usize, linhas: i32, n: usize) -> usize {
    let maior = (n.div_ceil(COLUNAS)).saturating_sub(FILEIRAS) as i32;
    ((primeiro / COLUNAS) as i32 + linhas).clamp(0, maior) as usize * COLUNAS
}
/// O nome do arquivo sem o fim, quando ele não faz falta.
pub fn nome(arquivo: &str) -> &str {
    let curto = arquivo.len().checked_sub(4).filter(|i| arquivo.is_char_boundary(*i)).map(|i| arquivo.split_at(i));
    match curto {
        Some((n, fim)) if !n.is_empty() && [".lnk", ".url"].iter().any(|f| fim.eq_ignore_ascii_case(f)) => n,
        _ => arquivo,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cabem_e_rolam() {
        for n in [0, 1, 4, 5, 6, 15, 99] {
            let (w, h) = tamanho(n);
            for i in 0..n.min(NA_TELA) {
                let r = celula(i);
                assert!(r.right() <= w && r.bottom() <= h, "{n} {i}");
            }
        }
        assert_eq!((rolar(0, 1, 15), rolar(0, 1, 16), rolar(5, 3, 16), rolar(5, -9, 16)), (0, 5, 5, 0));
        assert_eq!((nome("Jogo.lnk"), nome("foto.png"), nome("ação"), nome(".lnk")), ("Jogo", "foto.png", "ação", ".lnk"));
    }
}
