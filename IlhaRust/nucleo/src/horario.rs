//! O painel que abre ao clicar no relógio do dock: a hora grande e o calendário do mês. Aqui, o lugar de cada coisa.
use crate::painel::{dia_da_semana, dias_do_mes, somar_mes};
use smooth_shapes::{rect, Rect};

pub const LARGURA: f32 = 292.0;
pub const ALTURA: f32 = 366.0;
const LADO: f32 = 16.0;
const CABECALHO: f32 = 110.0;
const DIA: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    /// O nome do mês: volta para hoje.
    Hoje,
    Anterior,
    Proximo,
}
pub fn alvos() -> [(Alvo, Rect); 3] {
    let direita = LARGURA - LADO;
    [
        (Alvo::Hoje, rect(LADO - 8.0, CABECALHO, 184.0, 28.0)),
        (Alvo::Anterior, rect(direita - 58.0, CABECALHO, 28.0, 28.0)),
        (Alvo::Proximo, rect(direita - 26.0, CABECALHO, 28.0, 28.0)),
    ]
}
pub fn alvo_em(x: f32, y: f32) -> Option<Alvo> {
    alvos().into_iter().find(|a| a.1.contains(x, y)).map(|a| a.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dia {
    pub ano: i32,
    pub mes: u32,
    pub dia: u32,
}
/// As seis semanas que o mês ocupa, a partir de uma segunda-feira, com as pontas dos meses vizinhos.
pub fn dias(ano: i32, mes: u32) -> Vec<Dia> {
    let vazios = (dia_da_semana(ano, mes, 1) + 6) % 7;
    let antes = somar_mes((ano, mes), -1);
    let depois = somar_mes((ano, mes), 1);
    let (deste, do_outro) = (dias_do_mes(ano, mes), dias_do_mes(antes.0, antes.1));
    (0..42)
        .map(|i| {
            let ((ano, mes), dia) = match i {
                i if i < vazios => (antes, do_outro - vazios + i + 1),
                i if i < vazios + deste => ((ano, mes), i - vazios + 1),
                i => (depois, i - vazios - deste + 1),
            };
            Dia { ano, mes, dia }
        })
        .collect()
}
/// O lugar de um dia, contando do primeiro da lista. `None`: a linha dos nomes da semana.
pub fn lugar(coluna: usize, semana: Option<usize>) -> Rect {
    let w = (LARGURA - 2.0 * LADO) / 7.0;
    let x = LADO + coluna as f32 * w;
    match semana {
        None => rect(x, CABECALHO + 34.0, w, 18.0),
        Some(s) => rect(x, CABECALHO + 56.0 + s as f32 * DIA, w, DIA),
    }
}

/// Junto do widget, em pixels: em cima dele se couber, senão embaixo. Com o dock de lado, ao lado dele.
/// Devolve também se ficou embaixo.
pub fn onde_abrir(widget: [f32; 4], (w, h): (i32, i32), livre: (i32, i32, i32, i32), folga: i32, ao_lado: bool) -> (i32, i32, bool) {
    let [x, y, lw, lh] = widget.map(|v| v.round() as i32);
    let (l, t, r, b) = livre;
    let dentro = |v: i32, menor: i32, maior: i32| v.min(maior).max(menor);
    let na_altura = |v| dentro(v, t + folga / 2, b - h - folga / 2);
    if ao_lado {
        let px = if x + lw + folga + w <= r { x + lw + folga } else { x - folga - w };
        return (dentro(px, l, r - w), na_altura(y + lh / 2 - h / 2), false);
    }
    let px = dentro(x + lw / 2 - w / 2, l + folga / 2, r - w - folga / 2);
    let em_cima = y - folga - h >= t;
    (px, na_altura(if em_cima { y - folga - h } else { y + lh + folga }), !em_cima)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_mes_comeca_na_segunda_e_emenda_com_os_vizinhos() {
        let d = |ano, mes, dia| Dia { ano, mes, dia };
        let v = dias(2026, 12); // 1º de dezembro de 2026 é terça
        assert_eq!(
            (v.len(), v[0], v[1], v[31], v[32]),
            (42, d(2026, 11, 30), d(2026, 12, 1), d(2026, 12, 31), d(2027, 1, 1))
        );
        assert_eq!(dias(2026, 6)[0], d(2026, 6, 1), "o mês que já começa na segunda");
        for m in 1..=12 {
            let deste = dias(2028, m).iter().filter(|d| d.mes == m).count() as u32;
            assert_eq!(deste, dias_do_mes(2028, m));
        }
    }
    #[test]
    fn cabe_tudo_e_nada_se_cobre() {
        let ultimo = lugar(6, Some(5));
        assert!(ultimo.right() <= LARGURA - LADO + 0.01 && ultimo.bottom() <= ALTURA - 10.0);
        let a = alvos();
        assert!(a[0].1.right() < a[1].1.x && a[1].1.right() < a[2].1.x && a[2].1.right() <= LARGURA);
        assert!(a[0].1.bottom() <= lugar(0, None).y);
        assert_eq!(alvo_em(a[2].1.cx(), a[2].1.cy()), Some(Alvo::Proximo));
    }
    #[test]
    fn abre_perto_do_relogio_sem_sair_da_tela() {
        let (tela, painel) = ((0, 0, 1920, 1080), (292, 366));
        // Solto no canto de baixo, à esquerda; no alto da tela; e no dock em pé
        assert_eq!(onde_abrir([5.0, 1019.0, 110.0, 56.0], painel, tela, 12, false), (6, 641, false));
        assert_eq!(onde_abrir([900.0, 6.0, 110.0, 56.0], painel, tela, 12, false), (809, 74, true));
        assert_eq!(onde_abrir([17.0, 500.0, 48.0, 48.0], painel, tela, 12, true), (77, 341, false));
        assert_eq!(onde_abrir([1855.0, 1000.0, 48.0, 48.0], painel, tela, 12, true), (1551, 708, false));
        // No monitor da esquerda
        assert_eq!(onde_abrir([-1915.0, 1019.0, 110.0, 56.0], painel, (-1920, 0, 0, 1080), 12, false).0, -1914);
    }
}
