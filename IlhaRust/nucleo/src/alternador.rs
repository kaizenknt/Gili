//! O nosso Alt+Tab: o lugar de cada janela no painel.
use smooth_shapes::{rect, Rect};

pub const MARGEM: f32 = 16.0;
/// O ícone e o nome, em cima da imagem.
pub const TITULO: f32 = 30.0;
const VAO: f32 = 8.0;
/// Entre a borda do cartão e a imagem.
pub const BORDA: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modo {
    #[default]
    Janelas,
    /// Uma fila só, com a escolhida no meio.
    Carrossel,
    Icones,
    Lista,
}
/// O nome no arquivo, o dos menus e o modo.
pub const MODOS: [(&str, &str, Modo); 4] = [
    ("Janelas", "Janelas ao vivo", Modo::Janelas),
    ("Carrossel", "Carrossel", Modo::Carrossel),
    ("Icones", "Só os ícones", Modo::Icones),
    ("Lista", "Lista", Modo::Lista),
];
pub fn modo(nome: &str) -> Modo {
    MODOS.iter().find(|m| m.0 == nome).map_or(Modo::default(), |m| m.2)
}
impl Modo {
    pub fn com_imagem(self) -> bool {
        matches!(self, Modo::Janelas | Modo::Carrossel)
    }
}
/// A faixa do que foi digitado, em cima das janelas.
pub const FILTRO: f32 = 38.0;
/// O lugar de cada janela e o tamanho do painel, em qualquer dos modos. Só no carrossel ele depende da `escolhida`.
pub fn montar(modo: Modo, formas: &[f32], cabe: (f32, f32), filtrando: bool, escolhida: usize) -> (Vec<Rect>, (f32, f32)) {
    let desce = if filtrando { FILTRO } else { 0.0 };
    let cabe = (cabe.0, cabe.1 - desce);
    let n = formas.len();
    let (mut l, (mut w, h)) = match modo {
        _ if n == 0 => (vec![], (380.0, 84.0)),
        Modo::Janelas => dispor(formas, cabe),
        Modo::Carrossel => palco(formas, cabe, escolhida),
        Modo::Icones => grade(n, (104.0, 96.0), ((cabe.0 - MARGEM * 2.0) / 104.0) as usize, cabe.1),
        Modo::Lista => {
            // Uma coluna; se não couber, duas, três...
            let por_coluna = ((cabe.1 - MARGEM * 2.0) / 40.0).max(1.0) as usize;
            grade(n, (if n <= por_coluna { 460.0 } else { 320.0 }, 40.0), n.div_ceil(por_coluna), cabe.1)
        }
    };
    // Com poucas janelas, o que foi digitado ainda precisa caber em cima
    let falta = if filtrando { (LARGURA_DO_FILTRO.min(cabe.0) - w).max(0.0) } else { 0.0 };
    w += falta;
    for r in &mut l {
        *r = r.offset(falta / 2.0, desce);
    }
    (l, (w, h + desce))
}
const LARGURA_DO_FILTRO: f32 = 480.0;
/// Do carrossel: a altura da imagem da escolhida, e quanto encolhem as outras conforme a distância.
pub fn altura_do_palco(cabe: (f32, f32)) -> f32 {
    (cabe.1 * 0.46).clamp(150.0, 340.0)
}
fn encolhe(distancia: usize) -> f32 {
    [1.0, 0.62, 0.48][distancia.min(2)]
}
/// A largura da imagem de uma janela em tamanho cheio.
pub fn largura_cheia(forma: f32, altura: f32) -> f32 {
    (altura * forma).clamp(altura * 0.6, altura * 1.8)
}
/// A escolhida grande e as outras menores dos lados, no meio da altura. As que não cabem ficam para fora do painel.
fn palco(formas: &[f32], cabe: (f32, f32), escolhida: usize) -> (Vec<Rect>, (f32, f32)) {
    let altura = altura_do_palco(cabe);
    let largura = |i: usize, e: usize| largura_cheia(formas[i], altura) * encolhe(i.abs_diff(e)) + BORDA * 2.0;
    let fila = |e: usize| (0..formas.len()).map(|i| largura(i, e)).sum::<f32>() + VAO * (formas.len() - 1) as f32;
    // O painel não muda de largura quando se anda
    let maior = (0..formas.len()).map(fila).fold(0.0, f32::max);
    let w = (maior + MARGEM * 2.0).min(cabe.0).max(380.0);
    let h = TITULO + altura + BORDA + MARGEM * 2.0;
    let e = escolhida.min(formas.len() - 1);
    let total = fila(e);
    let mut x = if total + MARGEM * 2.0 <= w {
        (w - total) / 2.0
    } else {
        let antes: f32 = (0..e).map(|i| largura(i, e) + VAO).sum();
        (w / 2.0 - antes - largura(e, e) / 2.0).clamp(w - MARGEM - total, MARGEM)
    };
    let mut l = vec![];
    for i in 0..formas.len() {
        let (lw, lh) = (largura(i, e), TITULO + altura * encolhe(i.abs_diff(e)) + BORDA);
        l.push(rect(x, (h - lh) / 2.0, lw, lh));
        x += lw + VAO;
    }
    (l, (w, h))
}
/// Cabe inteira no painel? As outras somem em vez de aparecer cortadas.
pub fn aparece(r: Rect, largura: f32) -> bool {
    r.x >= -0.5 && r.right() <= largura + 0.5
}
/// Células iguais em tantas colunas; a última fileira fica no meio.
fn grade(n: usize, (w, h): (f32, f32), colunas: usize, cabe: f32) -> (Vec<Rect>, (f32, f32)) {
    let c = colunas.clamp(1, n);
    let fileiras = n.div_ceil(c);
    let h = h.min((cabe - MARGEM * 2.0) / fileiras as f32);
    let l = (0..n).map(|i| {
        let nesta = (n - i / c * c).min(c);
        let x = MARGEM + (c - nesta) as f32 * w / 2.0 + (i % c) as f32 * w;
        rect(x, MARGEM + (i / c) as f32 * h, w, h)
    });
    (l.collect(), (c as f32 * w + MARGEM * 2.0, fileiras as f32 * h + MARGEM * 2.0))
}
/// A janela combina com o que foi digitado? Vale pelo título ou pelo programa.
pub fn combina(filtro: &str, titulo: &str, programa: &str) -> bool {
    let onde = crate::iniciar::simples(&format!("{titulo} {programa}"));
    crate::iniciar::simples(filtro).split_whitespace().all(|p| onde.contains(p))
}

/// Os cartões e o tamanho do painel. `formas`: largura dividida pela altura de cada janela.
/// Com muitas janelas as imagens encolhem até caber.
pub fn dispor(formas: &[f32], (maior_w, maior_h): (f32, f32)) -> (Vec<Rect>, (f32, f32)) {
    let mut imagem = 168.0;
    loop {
        let (l, t) = com_imagem(formas, imagem, maior_w);
        if t.1 <= maior_h || imagem <= 48.0 {
            return (l, t);
        }
        imagem -= 8.0;
    }
}
fn com_imagem(formas: &[f32], imagem: f32, maior_w: f32) -> (Vec<Rect>, (f32, f32)) {
    let altura = TITULO + imagem + BORDA;
    let mut fileiras: Vec<Vec<f32>> = vec![vec![]];
    let largura = |f: &[f32]| f.iter().sum::<f32>() + VAO * f.len().saturating_sub(1) as f32;
    for forma in formas {
        let w = (imagem * forma).clamp(120.0, imagem * 2.0).max(120.0) + BORDA * 2.0;
        let atual = fileiras.last_mut().expect("começa com uma");
        if !atual.is_empty() && largura(atual) + VAO + w > maior_w - MARGEM * 2.0 {
            fileiras.push(vec![w]);
        } else {
            atual.push(w);
        }
    }
    let maior = fileiras.iter().map(|f| largura(f)).fold(0.0, f32::max);
    let mut l = vec![];
    for (i, f) in fileiras.iter().enumerate() {
        let mut x = MARGEM + (maior - largura(f)) / 2.0;
        let y = MARGEM + i as f32 * (altura + VAO);
        for w in f {
            l.push(rect(x, y, *w, altura));
            x += w + VAO;
        }
    }
    let n = fileiras.len() as f32;
    (l, (maior + MARGEM * 2.0, n * altura + (n - 1.0) * VAO + MARGEM * 2.0))
}
pub fn imagem(r: Rect) -> Rect {
    rect(r.x + BORDA, r.y + TITULO, r.w - BORDA * 2.0, r.h - TITULO - BORDA)
}
/// A que fica escolhida ao abrir. `na_primeira`: a pessoa já está na primeira da lista.
pub fn primeira(n: usize, passo: i32, na_primeira: bool) -> usize {
    match (passo < 0, na_primeira) {
        (true, _) => n.saturating_sub(1),
        (_, true) => 1.min(n.saturating_sub(1)),
        _ => 0,
    }
}
pub fn andar(de: usize, passo: i32, n: usize) -> usize {
    (de as i32 + passo).rem_euclid(n.max(1) as i32) as usize
}

/// Depois de fechar uma janela da lista, a que fica escolhida.
pub fn depois_de_fechar(escolhida: usize, fechada: usize, sobraram: usize) -> usize {
    let e = if fechada < escolhida { escolhida - 1 } else { escolhida };
    e.min(sobraram.saturating_sub(1))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cabem_todas() {
        for n in [1usize, 2, 5, 13, 40] {
            let formas: Vec<f32> = (0..n).map(|i| [1.78, 0.6, 1.0, 3.5][i % 4]).collect();
            let (l, t) = dispor(&formas, (1500.0, 850.0));
            assert_eq!(l.len(), n);
            assert!(t.0 <= 1500.0 && t.1 <= 850.0, "{n}: {t:?}");
            for (i, r) in l.iter().enumerate() {
                assert!(r.x >= MARGEM - 0.1 && r.right() <= t.0 - MARGEM + 0.1 && r.bottom() <= t.1 - MARGEM + 0.1);
                assert!(imagem(*r).h >= 48.0);
                for q in &l[i + 1..] {
                    assert!(r.right() <= q.x || q.right() <= r.x || r.bottom() <= q.y || q.bottom() <= r.y);
                }
            }
        }
    }
    #[test]
    fn todos_os_modos_cabem() {
        for (_, _, m) in MODOS {
            for n in [0usize, 1, 4, 23, 70] {
                let formas: Vec<f32> = (0..n).map(|i| [1.78, 0.6, 1.0, 3.5][i % 4]).collect();
                for (filtrando, e) in [(false, 0), (true, 0), (false, n / 2), (false, n.saturating_sub(1))] {
                    let (l, t) = montar(m, &formas, (1500.0, 850.0), filtrando, e);
                    assert!(l.len() == n && t.0 <= 1500.1 && t.1 <= 850.1, "{m:?} {n}: {t:?}");
                    assert!(!filtrando || n == 0 || t.0 >= 480.0);
                    assert!(l
                        .iter()
                        .all(|r| r.bottom() <= t.1 - MARGEM + 0.1 && r.y >= MARGEM - 0.1 + if filtrando { FILTRO } else { 0.0 }));
                    if m != Modo::Carrossel {
                        assert!(l.iter().all(|r| aparece(*r, t.0)), "{m:?} {n}");
                    } else if n > 0 {
                        assert!(aparece(l[e], t.0) && l.iter().filter(|r| aparece(**r, t.0)).count() >= n.min(3), "{n} {e}");
                        assert!(l.iter().enumerate().all(|(i, r)| i == e || r.h < l[e].h * 0.75));
                        assert!((imagem(l[e]).h - altura_do_palco((1500.0, 850.0 - if filtrando { FILTRO } else { 0.0 }))).abs() < 0.1);
                    }
                    assert!(l.windows(2).all(|p| m == Modo::Janelas || p[0].right() <= p[1].x + 0.1 || p[1].y > p[0].y));
                }
            }
        }
        assert!(combina("musica spot", "Minha Música", "Spotify") && !combina("word", "Bloco", "notepad") && combina("", "a", "b"));
        assert_eq!((modo("Lista"), modo("x")), (Modo::Lista, Modo::Janelas));
    }
    #[test]
    fn a_volta() {
        assert_eq!(
            (primeira(5, 1, true), primeira(5, 1, false), primeira(5, -1, true), primeira(1, 1, true)),
            (1, 0, 4, 0)
        );
        assert_eq!((depois_de_fechar(2, 2, 4), depois_de_fechar(4, 4, 4), depois_de_fechar(3, 0, 4)), (2, 3, 2));
        assert_eq!((andar(4, 1, 5), andar(0, -1, 5)), (0, 4));
    }
}
