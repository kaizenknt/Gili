//! O que aparece no painel da ilha e em que ordem. A pessoa escolhe; o que ela esconde fica guardado com um `-` na frente.

/// Nome interno e o que se lê na hora de escolher.
pub const BLOCOS: [(&str, &str); 9] = [
    ("musica", "Música e letra"),
    ("ceu", "Relógio e clima"),
    ("ligas", "Wi-Fi, Bluetooth e modo escuro"),
    ("brilho", "Brilho da tela"),
    ("som", "Volume"),
    ("microfone", "Microfone durante chamadas"),
    ("discos", "Pen drives, só quando há um"),
    ("atalhos", "Atalhos"),
    ("modos", "Modos: Normal, Jogo, Estudo e Relaxar"),
];
pub struct Atalho {
    pub chave: &'static str,
    pub glifo: char,
    pub nome: &'static str,
    /// Aparece para quem nunca escolheu.
    pub padrao: bool,
}
const fn a(chave: &'static str, glifo: char, nome: &'static str, padrao: bool) -> Atalho {
    Atalho { chave, glifo, nome, padrao }
}
pub const ATALHOS: [Atalho; 15] = [
    a("foco", '\u{E708}', "Foco", true),
    a("alarmes", '\u{E7ED}', "Alarmes", true),
    a("texto", '\u{E8C8}', "Copiar texto", true),
    a("cor", '\u{EF3C}', "Pegar cor", true),
    a("mixer", '\u{E9E9}', "Mixer", false),
    a("tempo", '\u{E823}', "Tempo de uso", false),
    a("jogos", '\u{E7FC}', "Jogos", false),
    a("copiados", '\u{E77F}', "Copiados", false),
    a("redes", '\u{E701}', "Redes", false),
    a("aparelhos", '\u{E702}', "Bluetooth", false),
    a("ar", '\u{E9CA}', "Ar", true),
    a("anotar", '\u{E70F}', "Anotar", false),
    a("galeria", '\u{E91B}', "Quadros", false),
    a("telas", '\u{E7F4}', "Tela", false),
    a("energia", '\u{E7E8}', "Energia", false),
];

/// Todos, na ordem da pessoa, e se aparecem. O que é novo entra no fim, do jeito que vem de fábrica.
pub fn ordem(guardado: &[String], todos: &[(&str, bool)]) -> Vec<(usize, bool)> {
    let mut l: Vec<(usize, bool)> = vec![];
    for g in guardado {
        let (nome, sim) = g.strip_prefix('-').map_or((g.as_str(), true), |n| (n, false));
        if let Some(i) = todos.iter().position(|t| t.0 == nome).filter(|i| !l.iter().any(|x| x.0 == *i)) {
            l.push((i, sim));
        }
    }
    for (i, t) in todos.iter().enumerate() {
        if !l.iter().any(|x| x.0 == i) {
            l.push((i, t.1));
        }
    }
    l
}
pub fn blocos(guardado: &[String]) -> Vec<(usize, bool)> {
    ordem(guardado, &BLOCOS.map(|b| (b.0, true)))
}
pub fn atalhos(guardado: &[String]) -> Vec<(usize, bool)> {
    ordem(guardado, &ATALHOS.map(|a| (a.chave, a.padrao)))
}
/// De volta para o arquivo.
pub fn guardar<'a>(l: &[(usize, bool)], nome: impl Fn(usize) -> &'a str) -> Vec<String> {
    l.iter().map(|(i, sim)| format!("{}{}", if *sim { "" } else { "-" }, nome(*i))).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_ordem_da_pessoa_vale() {
        let g = |l: &[&str]| l.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(blocos(&[]).iter().filter(|b| b.1).count(), 9);
        assert_eq!(atalhos(&[]).iter().filter(|b| b.1).count(), 5);
        let l = blocos(&g(&["som", "-ceu", "nao existe", "som"]));
        assert_eq!((l[0], l[1], l.len()), ((4, true), (1, false), 9));
        let volta = guardar(&l, |i| BLOCOS[i].0);
        assert_eq!((volta[0].as_str(), volta[1].as_str()), ("som", "-ceu"));
        assert_eq!(blocos(&volta), l);
    }
}
