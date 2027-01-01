//! O que se manda o PC fazer escrevendo no Iniciar: desligar daqui a pouco, o volume, o brilho e não dormir.
use crate::iniciar::simples;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fim {
    Desligar,
    Reiniciar,
    Suspender,
}
impl Fim {
    /// "O PC desliga às 23:30".
    pub fn verbo(self) -> &'static str {
        match self {
            Fim::Desligar => "desliga",
            Fim::Reiniciar => "reinicia",
            Fim::Suspender => "suspende",
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Fim::Desligar => "Desligar",
            Fim::Reiniciar => "Reiniciar",
            Fim::Suspender => "Suspender",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quando {
    /// Daqui a tantos minutos.
    Em(u32),
    /// Nesta hora, em minutos desde a meia-noite.
    As(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ordem {
    Acabar(Fim, Quando),
    /// Desistir de desligar.
    Desistir,
    /// Em porcentagem.
    Volume(u32),
    Mudo,
    Brilho(u32),
    /// Trocar entre claro e escuro.
    Escuro(bool),
    /// O PC não dorme por tantos minutos; `None`: até a pessoa desligar isto.
    Acordado(Option<u32>),
    PodeDormir,
}
const DIA: u32 = 24 * 60;

fn hora(t: &str) -> Option<u32> {
    let (h, m) = t.split_once([':', 'h']).unwrap_or((t, ""));
    let (h, m): (u32, u32) = (h.parse().ok()?, if m.is_empty() { 0 } else { m.parse().ok()? });
    (h < 24 && m < 60).then_some(h * 60 + m)
}
/// "em 30 min", "em 1h30", "daqui a 2 horas", "as 23:30". Um número solto são minutos.
fn quando(t: &str) -> Option<Quando> {
    let t = t.trim();
    if let Some(h) = t.strip_prefix("as ").or_else(|| t.strip_prefix("a ")) {
        return hora(h.trim()).map(Quando::As);
    }
    let t = t
        .strip_prefix("em ")
        .or_else(|| t.strip_prefix("daqui a "))
        .or_else(|| t.strip_prefix("daqui "))
        .unwrap_or(t)
        .trim();
    if t.contains(':') {
        return hora(t).map(Quando::As);
    }
    let m = crate::comandos::timer(t).map(|m| m as u32).or_else(|| t.parse().ok())?;
    (1..=DIA).contains(&m).then_some(Quando::Em(m))
}
fn por_cento(t: &str) -> Option<u32> {
    t.trim().trim_end_matches('%').trim().parse().ok().filter(|v| *v <= 100)
}
pub fn entender(texto: &str) -> Option<Ordem> {
    let t = simples(texto.trim());
    let depois = |nomes: &[&str]| {
        nomes
            .iter()
            .find_map(|n| t.strip_prefix(n).filter(|r| r.is_empty() || r.starts_with(' ')).map(str::trim))
    };
    for (fim, nomes) in [
        (Fim::Desligar, &["desligar o pc", "desligar pc", "desligar"][..]),
        (Fim::Reiniciar, &["reiniciar o pc", "reiniciar pc", "reiniciar"]),
        (Fim::Suspender, &["suspender o pc", "suspender pc", "suspender", "dormir"]),
    ] {
        if let Some(r) = depois(nomes) {
            return quando(r).map(|q| Ordem::Acabar(fim, q));
        }
    }
    if depois(&["nao desligar", "cancelar desligamento", "nao reiniciar", "nao suspender"]) == Some("") {
        return Some(Ordem::Desistir);
    }
    if let Some(r) = depois(&["nao deixar dormir", "nao dormir", "manter acordado", "acordado"]) {
        return match r {
            "" => Some(Ordem::Acordado(None)),
            r => match quando(r)? {
                Quando::Em(m) => Some(Ordem::Acordado(Some(m))),
                Quando::As(_) => None,
            },
        };
    }
    if depois(&["pode dormir", "deixar dormir"]) == Some("") {
        return Some(Ordem::PodeDormir);
    }
    if let Some(r) = depois(&["volume", "som"]) {
        return if matches!(r, "mudo" | "mute") {
            Some(Ordem::Mudo)
        } else {
            por_cento(r).map(Ordem::Volume)
        };
    }
    match t.as_str() {
        "mudo" | "mutar" | "silenciar" => return Some(Ordem::Mudo),
        "modo escuro" => return Some(Ordem::Escuro(true)),
        "modo claro" => return Some(Ordem::Escuro(false)),
        _ => {}
    }
    depois(&["brilho"]).and_then(por_cento).map(Ordem::Brilho)
}
fn duracao(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}
/// O que se lê na lista do Iniciar, antes de apertar Enter.
pub fn nome(o: Ordem) -> String {
    match o {
        Ordem::Acabar(f, Quando::Em(m)) => format!("{} o PC em {}", f.nome(), duracao(m)),
        Ordem::Acabar(f, Quando::As(h)) => format!("{} o PC às {:02}:{:02}", f.nome(), h / 60, h % 60),
        Ordem::Desistir => "Cancelar o desligamento".into(),
        Ordem::Volume(v) => format!("Volume em {v}%"),
        Ordem::Mudo => "Ligar ou desligar o mudo".into(),
        Ordem::Brilho(v) => format!("Brilho em {v}%"),
        Ordem::Escuro(true) => "Modo escuro".into(),
        Ordem::Escuro(false) => "Modo claro".into(),
        Ordem::Acordado(None) => "Não deixar o PC dormir".into(),
        Ordem::Acordado(Some(m)) => format!("Não deixar o PC dormir por {}", duracao(m)),
        Ordem::PodeDormir => "Deixar o PC dormir de novo".into(),
    }
}
/// Quantos segundos faltam. `agora`: os segundos desde a meia-noite. Uma hora que já passou é a de amanhã.
pub fn falta(q: Quando, agora: u32) -> u32 {
    match q {
        Quando::Em(m) => m * 60,
        Quando::As(h) => match (h * 60 + DIA * 60 - agora) % (DIA * 60) {
            0 => DIA * 60,
            s => s,
        },
    }
}
pub fn glifo(o: Ordem) -> char {
    match o {
        Ordem::Acabar(Fim::Desligar, _) | Ordem::Desistir => '\u{E7E8}',
        Ordem::Acabar(Fim::Reiniciar, _) => '\u{E777}',
        Ordem::Acabar(Fim::Suspender, _) | Ordem::PodeDormir | Ordem::Escuro(_) => '\u{E708}',
        Ordem::Volume(_) => '\u{E767}',
        Ordem::Mudo => '\u{E74F}',
        Ordem::Brilho(_) => '\u{E706}',
        Ordem::Acordado(_) => '\u{EC32}',
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn ordens() {
        let e = |t: &str| entender(t).map(nome);
        for (escrito, lido) in [
            ("desligar em 30 min", "Desligar o PC em 30 min"),
            ("Desligar o PC em 1h30", "Desligar o PC em 1 h 30 min"),
            ("desligar às 23:30", "Desligar o PC às 23:30"),
            ("desligar as 7", "Desligar o PC às 07:00"),
            ("reiniciar em 5", "Reiniciar o PC em 5 min"),
            ("dormir em 2h", "Suspender o PC em 2 h"),
            ("não desligar", "Cancelar o desligamento"),
            ("volume 40%", "Volume em 40%"),
            ("som mudo", "Ligar ou desligar o mudo"),
            ("brilho 60", "Brilho em 60%"),
            ("modo escuro", "Modo escuro"),
            ("não dormir", "Não deixar o PC dormir"),
            ("não dormir 2h", "Não deixar o PC dormir por 2 h"),
        ] {
            assert_eq!(e(escrito).as_deref(), Some(lido), "{escrito}");
        }
        // Sem uma hora, ou com outra palavra no meio, é uma busca comum
        for t in [
            "desligar",
            "desligar agora não",
            "desligamento",
            "volume",
            "volume 140",
            "volume alto",
            "brilhou 5",
            "som do pc",
            "desligar às 27:00",
        ] {
            assert_eq!(e(t), None, "{t}");
        }
    }
    #[test]
    fn quanto_falta() {
        assert_eq!(falta(Quando::Em(30), 5), 1800);
        assert_eq!(falta(Quando::As(23 * 60 + 30), 23 * 3600), 1800);
        assert_eq!(falta(Quando::As(60), 23 * 3600), 2 * 3600, "amanhã");
        assert_eq!(falta(Quando::As(60), 3600), DIA * 60);
    }
}
