//! Os menus do botão direito: o lugar de cada linha, o desenho de cada opção e o andar das setas.
use crate::estado::Area;
use smooth_shapes::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Opcao,
    /// Dá para ver, mas não escolher.
    Apagada,
    Titulo,
    Linha,
    Grupo,
    /// Um quadrado com desenho e nome, lado a lado com os vizinhos.
    Botao,
}
impl Tipo {
    pub fn escolhe(self) -> bool {
        matches!(self, Tipo::Opcao | Tipo::Grupo | Tipo::Botao)
    }
    fn altura(self) -> f32 {
        match self {
            Tipo::Titulo => 26.0,
            Tipo::Linha => 11.0,
            Tipo::Botao => BOTAO,
            _ => ALTURA,
        }
    }
}
pub const ALTURA: f32 = 33.0;
/// A altura de um botão, quantos cabem numa fileira, o vão entre eles e a largura do menu que os tem.
const BOTAO: f32 = 62.0;
pub const POR_FILEIRA: usize = 4;
const VAO: f32 = 5.0;
pub const COM_BOTOES: f32 = 324.0;
pub const MARGEM: f32 = 6.0;
pub const MENOR: f32 = 190.0;
pub const MAIOR: f32 = 380.0;

/// O lugar de cada linha e a altura do menu.
pub fn dispor(l: &[Tipo], largura: f32) -> (Vec<Rect>, f32) {
    let (mut y, dentro) = (MARGEM, largura - MARGEM * 2.0);
    let mut r = Vec::with_capacity(l.len());
    let mut na_fileira = 0;
    for (i, t) in l.iter().enumerate() {
        if *t != Tipo::Botao {
            r.push(rect(MARGEM, y, dentro, t.altura()));
            (y, na_fileira) = (y + t.altura(), 0);
            continue;
        }
        let w = (dentro - VAO * (POR_FILEIRA - 1) as f32) / POR_FILEIRA as f32;
        r.push(rect(MARGEM + na_fileira as f32 * (w + VAO), y, w, BOTAO));
        na_fileira += 1;
        if na_fileira == POR_FILEIRA || l.get(i + 1) != Some(&Tipo::Botao) {
            (y, na_fileira) = (y + BOTAO + if l.get(i + 1) == Some(&Tipo::Botao) { VAO } else { 0.0 }, 0);
        }
    }
    (r, y + MARGEM)
}
/// A próxima que dá para escolher, dando a volta.
pub fn andar(l: &[Tipo], de: Option<usize>, passo: i32) -> Option<usize> {
    let n = l.len() as i32;
    let de = de.map_or(if passo > 0 { -1 } else { n }, |i| i as i32);
    (1..=n).map(|i| (de + passo * i).rem_euclid(n) as usize).find(|i| l[*i].escolhe())
}
/// Para baixo ou para cima, com os botões em fileiras.
pub fn descer(l: &[Tipo], de: Option<usize>, passo: i32) -> Option<usize> {
    if let Some(i) = de.filter(|i| l[*i] == Tipo::Botao) {
        let n = i as i32 + passo * POR_FILEIRA as i32;
        if usize::try_from(n).is_ok_and(|n| l.get(n) == Some(&Tipo::Botao)) {
            return Some(n as usize);
        }
        // Acabaram as fileiras: a primeira linha depois delas, ou a última do menu
        let borda = if passo > 0 {
            l.iter().rposition(|t| *t == Tipo::Botao)
        } else {
            l.iter().position(|t| *t == Tipo::Botao)
        };
        return andar(l, borda, passo);
    }
    andar(l, de, passo)
}
/// Tira as linhas de separação sobrando no começo, no fim e repetidas.
pub fn sobra(l: &[Tipo], i: usize) -> bool {
    l[i] == Tipo::Linha && (i == 0 || l[i - 1] == Tipo::Linha || l[i + 1..].iter().all(|t| *t == Tipo::Linha))
}
/// O canto do menu em pixels: abre para onde houver espaço. E se ele cresce para cima.
pub fn canto((x, y): (i32, i32), (w, h): (i32, i32), (l, t, r, b): Area) -> ((i32, i32), bool) {
    let sobe = y + h > b && y - h >= t;
    let py = if sobe { y - h } else { y.min(b - h).max(t) };
    let px = if x + w > r { x - w } else { x };
    ((px.min(r - w).max(l), py), sobe)
}
/// Um grupo aberto ao lado da linha dele.
pub fn ao_lado(linha: Area, (w, h): (i32, i32), (l, t, r, b): Area, folga: i32) -> (i32, i32) {
    let x = if linha.2 + folga + w <= r { linha.2 + folga } else { linha.0 - folga - w };
    (x.min(r - w).max(l), linha.1.min(b - h).max(t))
}
/// "Copiados e guardados  (Ctrl+Alt+V)": o nome e o atalho, que vai para o canto.
pub fn separar(texto: &str) -> (&str, Option<&str>) {
    match texto.rsplit_once("  (") {
        Some((nome, atalho)) if atalho.ends_with(')') && atalho.contains('+') => (nome, atalho.strip_suffix(')')),
        _ => (texto.trim_end_matches("..."), None),
    }
}
/// O desenho de cada opção, pelo começo do nome.
pub fn glifo(texto: &str) -> Option<char> {
    const LISTA: [(&str, char); 72] = [
        ("Sempre no topo", '\u{E840}'),
        ("Fixar em cima", '\u{E718}'),
        ("Colar de outro jeito", '\u{E8D2}'),
        ("Tirar da lista", '\u{E74D}'),
        ("Desligar depois", '\u{E7E8}'),
        ("Hertz e monitores", '\u{E7F4}'),
        ("Música", '\u{E8D6}'),
        ("Janelas e área", '\u{E737}'),
        ("Ajustes", '\u{E713}'),
        ("Capa da música", '\u{E93C}'),
        ("Painel da ilha", '\u{E9E9}'),
        ("Copiar texto", '\u{E8C8}'),
        ("Copiar", '\u{E8C8}'),
        ("Pegar cor", '\u{EF3C}'),
        ("Timer", '\u{E916}'),
        ("Cancelar timer", '\u{E711}'),
        ("Copiados", '\u{E77F}'),
        ("Modo escuro", '\u{E708}'),
        ("Alt+Tab", '\u{E7C4}'),
        ("Notificações", '\u{EA8F}'),
        ("Mixer", '\u{E767}'),
        ("Otimizar", '\u{EC4A}'),
        ("Jogos", '\u{E7FC}'),
        ("Gerenciador", '\u{E9D9}'),
        ("Arrumações", '\u{F0E2}'),
        ("Guardar como", '\u{E74E}'),
        ("Apagar", '\u{E74D}'),
        ("Organizar", '\u{E8B7}'),
        ("Desfazer", '\u{E7A7}'),
        ("Monitor", '\u{E7F4}'),
        ("Programas na ilha", '\u{E71D}'),
        ("Central", '\u{E771}'),
        ("Configurações", '\u{E713}'),
        ("Fechar a ilha", '\u{E7E8}'),
        ("Fechar", '\u{E8BB}'),
        ("Sempre à mostra", '\u{E718}'),
        ("Abrir ao ligar", '\u{E7B5}'),
        ("Abrir nova janela", '\u{E78B}'),
        ("Abrir", '\u{E8A7}'),
        ("Fixar", '\u{E718}'),
        ("Desafixar", '\u{E77A}'),
        ("Mostrar na pasta", '\u{E838}'),
        ("Mostrar", '\u{E7B3}'),
        ("Botão dos programas", '\u{E70E}'),
        ("Número de avisos", '\u{EA8F}'),
        ("Menu do programa", '\u{E700}'),
        ("Esvaziar", '\u{E74D}'),
        ("Tamanho", '\u{E740}'),
        ("Mover para o começo", '\u{E74A}'),
        ("Mover para antes", '\u{E76B}'),
        ("Mover para depois", '\u{E76C}'),
        ("Passar para", '\u{E8AB}'),
        ("Remover", '\u{E74D}'),
        ("Widgets", '\u{E80A}'),
        ("Bloquear", '\u{E72E}'),
        ("Suspender", '\u{E708}'),
        ("Reiniciar", '\u{E777}'),
        ("Desligar", '\u{E7E8}'),
        ("Sair da conta", '\u{F3B1}'),
        ("Onde", '\u{E707}'),
        ("Nova janela anônima", '\u{E727}'),
        ("Nova janela InPrivate", '\u{E727}'),
        ("Nova janela", '\u{E78B}'),
        ("Nova guia", '\u{E710}'),
        ("Novo", '\u{E710}'),
        ("Nova", '\u{E710}'),
        ("New incognito", '\u{E727}'),
        ("New", '\u{E710}'),
        ("Lugar", '\u{E707}'),
        ("Posição", '\u{E707}'),
        ("Minimizar", '\u{E921}'),
        ("Maximizar", '\u{E922}'),
    ];
    LISTA.iter().find(|g| texto.starts_with(g.0)).map(|g| g.1)
}

#[cfg(test)]
mod testes {
    use super::*;
    use Tipo::*;

    #[test]
    fn setas() {
        let l = [Titulo, Opcao, Linha, Apagada, Grupo];
        assert_eq!((andar(&l, None, 1), andar(&l, Some(1), 1), andar(&l, Some(4), 1)), (Some(1), Some(4), Some(1)));
        assert_eq!((andar(&l, None, -1), andar(&l, Some(1), -1), andar(&[Linha], None, 1)), (Some(4), Some(4), None));
    }
    #[test]
    fn fileiras_de_botoes() {
        let l = [Botao, Botao, Botao, Botao, Botao, Botao, Linha, Opcao];
        let (r, h) = dispor(&l, COM_BOTOES);
        assert!(r[3].right() <= COM_BOTOES - MARGEM + 0.1 && r[4].x == r[0].x && r[4].y > r[0].bottom());
        assert!(r[6].y >= r[5].bottom() && r[7].bottom() + MARGEM == h);
        assert_eq!((descer(&l, Some(1), 1), descer(&l, Some(5), 1), descer(&l, Some(2), 1)), (Some(5), Some(7), Some(7)));
        assert_eq!((descer(&l, Some(4), -1), descer(&l, Some(1), -1), descer(&l, None, 1)), (Some(0), Some(7), Some(0)));
    }
    #[test]
    fn linhas_sobrando() {
        let l = [Linha, Opcao, Linha, Linha, Opcao, Linha];
        let fora: Vec<_> = (0..l.len()).filter(|i| sobra(&l, *i)).collect();
        assert_eq!(fora, [0, 3, 5]);
    }
    #[test]
    fn sempre_na_tela() {
        let tela = (0, 0, 1920, 1080);
        assert_eq!(canto((960, 20), (240, 700), tela), ((960, 20), false));
        assert_eq!(canto((1900, 1060), (240, 300), tela), ((1660, 760), true));
        assert_eq!(canto((100, 500), (240, 900), tela), ((100, 180), false));
        assert_eq!(ao_lado((960, 1000, 1200, 1033), (200, 300), tela, 4), (1204, 780));
        assert_eq!(ao_lado((1660, 100, 1900, 133), (200, 300), tela, 4), (1456, 100));
    }
    #[test]
    fn nomes() {
        assert_eq!(separar("Copiados e guardados  (Ctrl+Alt+V)"), ("Copiados e guardados", Some("Ctrl+Alt+V")));
        assert_eq!((separar("Desligar..."), separar("Foto (1)")), (("Desligar", None), ("Foto (1)", None)));
        assert_eq!(
            (glifo("Fechar a ilha"), glifo("Fechar"), glifo("relatorio.pdf")),
            (Some('\u{E7E8}'), Some('\u{E8BB}'), None)
        );
    }
}
