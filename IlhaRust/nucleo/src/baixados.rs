//! Quando um download termina. O navegador escreve num arquivo com um fim só dele e, no último instante, troca o nome.

const PELA_METADE: [&str; 6] = [".crdownload", ".part", ".partial", ".download", ".opdownload", ".tmp"];

fn metade(nome: &str) -> bool {
    let n = nome.to_lowercase();
    PELA_METADE.iter().any(|f| n.ends_with(f))
}
/// Trocar de `antes` para `depois` quer dizer que ele chegou inteiro?
pub fn chegou(antes: &str, depois: &str) -> bool {
    metade(antes) && !metade(depois) && !depois.is_empty()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_no_fim() {
        assert!(chegou("Unconfirmed 12.crdownload", "jogo.zip") && chegou("a.pdf.PART", "a.pdf"));
        assert!(!chegou("a.pdf", "b.pdf") && !chegou("x.tmp", "x.crdownload") && !chegou("x.part", ""));
    }
}
