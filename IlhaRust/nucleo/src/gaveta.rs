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
/// Quantos dá para fixar.
const MAIS_FIXOS: usize = 20;
/// Texto maior que isto não vale guardar: ocuparia memória à toa.
const MAIOR_TEXTO: usize = 100_000;

#[derive(Default)]
pub struct Gaveta {
    itens: Vec<Item>,
    /// Os primeiros tantos são os fixados: ficam em cima e não saem com o tempo nem com "Limpar".
    fixos: usize,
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
        if self.itens[..self.fixos].contains(&i) {
            return;
        }
        self.itens.retain(|o| *o != i);
        self.itens.insert(self.fixos, i);
        self.itens.truncate(self.fixos + LIMITE);
    }
    pub fn fixo(&self, na_tela: u8) -> bool {
        self.rolagem + (na_tela as usize) < self.fixos
    }
    /// Fixa ou solta. Devolve se deu.
    pub fn alternar_fixo(&mut self, na_tela: u8) -> bool {
        let i = self.rolagem + na_tela as usize;
        let solta = i < self.fixos;
        if i >= self.itens.len() || !solta && self.fixos >= MAIS_FIXOS {
            return false;
        }
        let item = self.itens.remove(i);
        self.fixos -= solta as usize;
        self.itens.insert(self.fixos, item);
        self.fixos += !solta as usize;
        true
    }
    /// Os textos, do mais novo para o mais velho; os fixados no fim.
    pub fn textos(&self) -> Vec<String> {
        let (fixos, novos) = self.itens.split_at(self.fixos);
        let texto = |i: &Item| if let Item::Texto(t) = i { Some(t.clone()) } else { None };
        novos.iter().chain(fixos).filter_map(texto).collect()
    }
    pub fn fixados(&self) -> &[Item] {
        &self.itens[..self.fixos]
    }
    /// Os que estavam fixados da última vez, antes de qualquer outro.
    pub fn repor(&mut self, fixados: Vec<Item>) {
        self.fixos = fixados.len().min(MAIS_FIXOS);
        self.itens = fixados;
        self.itens.truncate(MAIS_FIXOS);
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
            self.fixos -= (i < self.fixos) as usize;
        }
        self.rolar(0);
    }
    pub fn limpar(&mut self) {
        self.itens.truncate(self.fixos);
        self.rolagem = 0;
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
    fn fixados_ficam() {
        let mut g = Gaveta::default();
        for s in ["a", "b", "c"] {
            g.guardar(t(s));
        }
        assert!(g.alternar_fixo(2) && g.fixo(0) && !g.fixo(1));
        assert_eq!(g.a_mostra(), [t("a"), t("c"), t("b")]);
        g.guardar(t("d"));
        g.guardar(t("a"));
        assert_eq!(g.a_mostra(), [t("a"), t("d"), t("c"), t("b")], "o novo entra embaixo dos fixados");
        g.limpar();
        assert_eq!((g.a_mostra(), g.fixados().len()), (&[t("a")][..], 1));
        (0..40).for_each(|i| g.guardar(t(&format!("n{i}"))));
        assert_eq!(g.itens.len(), LIMITE + 1);
        assert!(g.alternar_fixo(0) && g.fixados().is_empty());
        g.repor(vec![t("x"), t("y")]);
        g.tirar(0);
        assert_eq!((g.a_mostra(), g.fixados().len()), (&[t("y")][..], 1));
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
