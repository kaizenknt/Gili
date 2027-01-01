//! Ajeitar um texto copiado antes de colar.

/// O nome e o que faz com o texto.
type Jeito = (&'static str, fn(&str) -> String);
pub const JEITOS: [Jeito; 8] = [
    ("Sem espaços sobrando", sem_sobras),
    ("Numa linha só", numa_linha),
    ("MAIÚSCULAS", |t| t.to_uppercase()),
    ("minúsculas", |t| t.to_lowercase()),
    ("Primeira maiúscula", primeira),
    ("Linhas em ordem", em_ordem),
    ("Sem linhas repetidas", sem_repetir),
    ("Só os números", |t| t.chars().filter(char::is_ascii_digit).collect()),
];
fn numa_linha(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Tira o que sobra dentro das linhas, e as linhas vazias do começo, do fim e as seguidas.
fn sem_sobras(t: &str) -> String {
    let mut l: Vec<String> = vec![];
    for linha in t.lines().map(numa_linha) {
        if !linha.is_empty() || l.last().is_some_and(|u| !u.is_empty()) {
            l.push(linha);
        }
    }
    l.join("\r\n").trim_end().into()
}
/// "JOÃO foi. voltou" vira "João foi. Voltou".
fn primeira(t: &str) -> String {
    let mut comeca = true;
    let mut r = String::with_capacity(t.len());
    for c in t.to_lowercase().chars() {
        if comeca && c.is_alphabetic() {
            r.extend(c.to_uppercase());
            comeca = false;
        } else {
            r.push(c);
        }
        comeca |= matches!(c, '.' | '!' | '?' | '\n');
    }
    r
}
fn em_ordem(t: &str) -> String {
    let mut l: Vec<&str> = t.lines().collect();
    l.sort_by_cached_key(|l| crate::iniciar::simples(l));
    l.join("\r\n")
}
fn sem_repetir(t: &str) -> String {
    let mut vistas = std::collections::HashSet::new();
    t.lines().filter(|l| l.trim().is_empty() || vistas.insert(l.trim())).collect::<Vec<_>>().join("\r\n")
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn jeitos() {
        let com = |nome: &str, t: &str| JEITOS.iter().find(|j| j.0 == nome).unwrap().1(t);
        assert_eq!(com("Sem espaços sobrando", "\n\n a   b \n\n\n c\n"), "a b\r\n\r\nc");
        assert_eq!(com("Numa linha só", "a\r\n  b\tc "), "a b c");
        assert_eq!(com("Primeira maiúscula", "JOÃO foi. voltou"), "João foi. Voltou");
        assert_eq!(com("Linhas em ordem", "uva\nÁgua\nbola"), "Água\r\nbola\r\nuva");
        assert_eq!(com("Sem linhas repetidas", "a\nb\na \n\n\n"), "a\r\nb\r\n\r\n");
        assert_eq!(com("Só os números", "(11) 98765-4321"), "11987654321");
    }
}
