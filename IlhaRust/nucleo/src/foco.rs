//! Uma sessão de foco: um tempo sem avisos na ilha, e no fim o resumo do que chegou.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foco {
    /// Fomos nós que paramos a música: no fim ela volta.
    pub parou_a_musica: bool,
    /// De quem são os avisos que esperaram, e quantos.
    pub perdidos: Vec<(String, u32)>,
}
pub const DURACOES: [(u32, &str); 4] = [(15, "15 minutos"), (25, "25 minutos"), (45, "45 minutos"), (60, "1 hora")];

impl Foco {
    pub fn guardar(&mut self, nome: &str) {
        match self.perdidos.iter_mut().find(|p| p.0 == nome) {
            Some(p) => p.1 += 1,
            None => self.perdidos.push((nome.into(), 1)),
        }
    }
    /// "3 avisos: Discord 2, WhatsApp".
    pub fn resumo(&self) -> String {
        let total: u32 = self.perdidos.iter().map(|p| p.1).sum();
        if total == 0 {
            return "Nenhum aviso chegou".into();
        }
        let mut l = self.perdidos.clone();
        l.sort_by_key(|p| std::cmp::Reverse(p.1));
        let um = |p: &(String, u32)| if p.1 > 1 { format!("{} {}", p.0, p.1) } else { p.0.clone() };
        let sobra = l.len().saturating_sub(2);
        let mut nomes = l.iter().take(2).map(um).collect::<Vec<_>>().join(", ");
        if sobra > 0 {
            nomes += &format!(" e mais {sobra}");
        }
        format!("{total} {}: {nomes}", if total == 1 { "aviso" } else { "avisos" })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn resumos() {
        let mut f = Foco::default();
        assert_eq!(f.resumo(), "Nenhum aviso chegou");
        f.guardar("WhatsApp");
        assert_eq!(f.resumo(), "1 aviso: WhatsApp");
        ["Discord", "Discord", "Steam", "Outro"].iter().for_each(|n| f.guardar(n));
        assert_eq!(f.resumo(), "5 avisos: Discord 2, WhatsApp e mais 2");
    }
}
