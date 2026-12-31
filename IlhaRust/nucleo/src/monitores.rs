//! A ordem dos monitores nas listas: o principal primeiro, depois da esquerda para a direita.
use crate::estado::Area;

/// Os números dos monitores (como estão em `areas`), na ordem das listas.
pub fn em_ordem(areas: &[Area], principal: usize) -> Vec<usize> {
    let mut l: Vec<usize> = (0..areas.len()).collect();
    l.sort_by_key(|i| (*i != principal, areas[*i].0, areas[*i].1));
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn trocar_o_principal_muda_os_numeros() {
        let a = [(0, 0, 1920, 1080), (-1280, 0, 0, 1024), (1920, 0, 3840, 1080)];
        assert_eq!(em_ordem(&a, 0), [0, 1, 2]);
        assert_eq!(em_ordem(&a, 2), [2, 1, 0]);
        assert!(em_ordem(&[], 0).is_empty());
    }
}
