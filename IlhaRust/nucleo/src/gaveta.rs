//! A gaveta da ilha: o que a pessoa copiou e os arquivos que ela soltou ali. Fica só na memória.
use crate::cores::cor;
use smooth_shapes::color::Color;

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Texto(String),
    Arquivo(String),
}
impl Item {
    /// Uma linha que diz o que é.
    pub fn titulo(&self) -> String {
        match self {
            Item::Texto(t) => t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect(),
            Item::Arquivo(c) => c.trim_end_matches('\\').rsplit('\\').next().unwrap_or(c).to_string(),
        }
    }
    /// O endereço que dá para mandar ao celular.
    pub fn endereco(&self) -> Option<&str> {
        match self {
            Item::Texto(t) => Some(t.trim()).filter(|t| !t.contains(char::is_whitespace) && ["http://", "https://", "www."].iter().any(|i| t.starts_with(i))),
            _ => None,
        }
    }
    pub fn icone(&self) -> char {
        match self {
            Item::Arquivo(_) => '\u{E8A5}',
            Item::Texto(t) if ["http://", "https://", "www."].iter().any(|i| t.trim_start().starts_with(i)) => '\u{E71B}',
            Item::Texto(_) => '\u{E8C1}',
        }
    }
    /// "#1A73E8" copiado aparece como a própria cor.
    pub fn cor(&self) -> Option<Color> {
        match self {
            Item::Texto(t) if t.trim().starts_with('#') => cor(t),
            _ => None,
        }
    }
}

/// Quantos aparecem de uma vez.
pub const NA_TELA: usize = 6;
const LIMITE: usize = 30;
/// Texto maior que isto não vale guardar: ocuparia memória à toa.
const MAIOR_TEXTO: usize = 100_000;

#[derive(Default)]
pub struct Gaveta {
    itens: Vec<Item>,
    /// Quantos já passaram para cima ao rolar.
    rolagem: usize,
}
impl Gaveta {
    /// O mais novo fica em cima; repetido volta para cima em vez de aparecer duas vezes.
    pub fn guardar(&mut self, i: Item) {
        if let Item::Texto(t) = &i {
            if t.trim().is_empty() || t.len() > MAIOR_TEXTO || crate::segredos::parece(t) {
                return;
            }
        }
        self.itens.retain(|o| *o != i);
        self.itens.insert(0, i);
        self.itens.truncate(LIMITE);
    }
    pub fn a_mostra(&self) -> &[Item] {
        let fim = (self.rolagem + NA_TELA).min(self.itens.len());
        &self.itens[self.rolagem.min(fim)..fim]
    }
    pub fn quantos(&self) -> u8 {
        self.a_mostra().len() as u8
    }
    pub fn vazia(&self) -> bool {
        self.itens.is_empty()
    }
    /// Há mais para cima e para baixo?
    pub fn sobra(&self) -> (bool, bool) {
        (self.rolagem > 0, self.rolagem + NA_TELA < self.itens.len())
    }
    pub fn item(&self, na_tela: u8) -> Option<&Item> {
        self.a_mostra().get(na_tela as usize)
    }
    pub fn tirar(&mut self, na_tela: u8) {
        let i = self.rolagem + na_tela as usize;
        if i < self.itens.len() {
            self.itens.remove(i);
        }
        self.rolar(0);
    }
    pub fn limpar(&mut self) {
        *self = Gaveta::default();
    }
    pub fn rolar(&mut self, linhas: i32) {
        let ultimo = self.itens.len().saturating_sub(NA_TELA) as i32;
        self.rolagem = (self.rolagem as i32 + linhas).clamp(0, ultimo) as usize;
    }
    pub fn do_comeco(&mut self) {
        self.rolagem = 0;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn t(s: &str) -> Item {
        Item::Texto(s.into())
    }
    #[test]
    fn mais_novo_em_cima_sem_repetir() {
        let mut g = Gaveta::default();
        for s in ["a", "b", "  ", "a"] {
            g.guardar(t(s));
        }
        assert_eq!(g.a_mostra(), [t("a"), t("b")]);
        g.guardar(t(&"x".repeat(MAIOR_TEXTO + 1)));
        assert_eq!(g.quantos(), 2);
    }
    #[test]
    fn rolar_e_tirar() {
        let mut g = Gaveta::default();
        (0..50).for_each(|i| g.guardar(t(&i.to_string())));
        g.rolar(-3);
        assert_eq!((g.item(0), g.sobra()), (Some(&t("49")), (false, true)));
        g.rolar(99);
        assert_eq!((g.item(5), g.sobra()), (Some(&t("20")), (true, false)));
        g.tirar(5);
        assert_eq!(g.item(5), Some(&t("21")));
        (0..60).for_each(|_| g.tirar(0));
        assert!(g.vazia() && g.a_mostra().is_empty());
    }
    #[test]
    fn como_aparece() {
        assert_eq!(t(" um\r\n  dois ").titulo(), "um dois");
        assert_eq!(Item::Arquivo(r"C:\pasta\foto.png".into()).titulo(), "foto.png");
        assert!(t("#1A73E8").cor().is_some() && t("#nada").cor().is_none() && t("abc").cor().is_none());
        assert_eq!((t(" https://x.com ").endereco(), t("veja https://x.com").endereco()), (Some("https://x.com"), None));
        assert_ne!(t("https://x.com").icone(), t("x").icone());
    }
}
