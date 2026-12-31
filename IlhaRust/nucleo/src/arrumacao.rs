//! Guardar onde cada janela está e devolver tudo depois.
use crate::estado::{esta_no_monitor, Area};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Jeito {
    #[default]
    Normal,
    Maximizada,
    Minimizada,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lugar {
    pub caminho: String,
    /// Só para distinguir duas janelas do mesmo programa.
    pub titulo: String,
    pub area: Area,
    pub jeito: Jeito,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrumacao {
    pub nome: String,
    pub janelas: Vec<Lugar>,
}
/// Quantas ficam guardadas.
pub const MAXIMO: usize = 12;

pub fn ler(json: &str) -> Vec<Arrumacao> {
    serde_json::from_str(json).unwrap_or_default()
}
pub fn gravar(l: &[Arrumacao]) -> String {
    serde_json::to_string_pretty(l).unwrap_or_default()
}
/// Guarda, no lugar da que tem o mesmo nome se houver; a mais nova vem primeiro.
pub fn juntar(l: &mut Vec<Arrumacao>, nova: Arrumacao) {
    l.retain(|a| a.nome != nova.nome);
    l.insert(0, nova);
    l.truncate(MAXIMO);
}
/// "League of Legends + Discord", "Chrome + Discord e mais 3".
pub fn nome(programas: &[String]) -> String {
    let mut vistos: Vec<&str> = vec![];
    for p in programas {
        if !p.is_empty() && !vistos.contains(&p.as_str()) {
            vistos.push(p);
        }
    }
    let juntos = |n: usize| vistos[..n].join(" + ");
    match vistos.len() {
        0 => "Janelas".into(),
        n @ 1..=3 => juntos(n),
        n => format!("{} e mais {}", juntos(2), n - 2),
    }
}
/// Qual janela aberta fica em cada lugar: a de mesmo título, ou a primeira do mesmo programa que sobrar.
/// `abertas`: (programa, título).
pub fn casar(lugares: &[Lugar], abertas: &[(String, String)]) -> Vec<Option<usize>> {
    let mut livres = vec![true; abertas.len()];
    let mut l = vec![None; lugares.len()];
    for so_mesmo_titulo in [true, false] {
        for (i, lugar) in lugares.iter().enumerate().filter(|(i, _)| l[*i].is_none()).collect::<Vec<_>>() {
            let serve = |(n, a): (usize, &(String, String))| livres[n] && crate::dock::igual(&a.0, &lugar.caminho) && (!so_mesmo_titulo || a.1 == lugar.titulo);
            if let Some(n) = abertas.iter().enumerate().position(serve) {
                livres[n] = false;
                l[i] = Some(n);
            }
        }
    }
    l
}
/// Se o monitor em que a janela estava não existe mais, ela vai para o primeiro, sem ficar maior que ele.
pub fn caber(a: Area, monitores: &[Area]) -> Area {
    let Some(p) = monitores.first() else { return a };
    let dona = (a.0, a.1, a.0 + 200.min(a.2 - a.0), a.1 + 40.min(a.3 - a.1)); // a barra de título é o que importa
    if monitores
        .iter()
        .any(|m| esta_no_monitor(a, *m) && dona.0 < m.2 && dona.2 > m.0 && dona.1 < m.3 && dona.1 >= m.1 - 8)
    {
        return a;
    }
    let (w, h) = ((a.2 - a.0).min(p.2 - p.0), (a.3 - a.1).min(p.3 - p.1));
    let (x, y) = (p.0 + (p.2 - p.0 - w) / 2, p.1 + (p.3 - p.1 - h) / 2);
    (x, y, x + w, y + h)
}
/// Dá para abrir este programa direto? Os jogos da Riot só abrem pelo cliente deles.
pub fn abre_sozinho(caminho: &str) -> bool {
    let c = caminho.to_lowercase();
    let da_riot = c.contains(r"\riot games\") && crate::jogos::em_pasta_de_jogos(caminho);
    !c.is_empty() && !da_riot && !c.ends_with(r"\explorer.exe") && !c.ends_with(r"\applicationframehost.exe") && !c.starts_with("janela:")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn lugar(c: &str, t: &str) -> Lugar {
        Lugar {
            caminho: c.into(),
            titulo: t.into(),
            ..Default::default()
        }
    }
    #[test]
    fn cada_janela_no_seu_lugar() {
        let l = [lugar("a.exe", "um"), lugar("a.exe", "dois"), lugar("b.exe", "x"), lugar("c.exe", "")];
        let abertas = [("b.exe", "outro"), ("A.EXE", "dois"), ("a.exe", "três")].map(|(c, t)| (c.to_string(), t.to_string()));
        assert_eq!(casar(&l, &abertas), [Some(2), Some(1), Some(0), None]);
    }
    #[test]
    fn nomes_e_lista() {
        let n = |l: &[&str]| nome(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!((n(&["Chrome", "Chrome", "Discord"]), n(&[])), ("Chrome + Discord".into(), "Janelas".into()));
        assert_eq!(n(&["A", "B", "C", "D"]), "A + B e mais 2");
        let mut l = vec![];
        for i in 0..20 {
            juntar(
                &mut l,
                Arrumacao {
                    nome: format!("{}", i % 15),
                    ..Default::default()
                },
            );
        }
        assert_eq!((l.len(), l[0].nome.as_str()), (MAXIMO, "4"));
        assert_eq!(ler(&gravar(&l)), l);
    }
    #[test]
    fn monitor_que_sumiu() {
        let (um, dois) = ((0, 0, 1920, 1080), (-1920, 0, 0, 1080));
        let a = (-1700, 100, -700, 900);
        assert_eq!(caber(a, &[um, dois]), a);
        assert_eq!(caber(a, &[um]), (460, 140, 1460, 940));
        assert_eq!(caber((-1920, 0, 1920, 1080), &[(0, 0, 1280, 720)]), (0, 0, 1280, 720));
        assert!(!abre_sozinho(r"C:\Riot Games\League of Legends\Game\League of Legends.exe") && abre_sozinho(r"C:\x\Discord.exe"));
    }
}
