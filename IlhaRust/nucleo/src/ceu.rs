//! O céu do painel da ilha: onde está o sol (ou a lua) a esta hora, e de que cor está tudo.
use smooth_shapes::color::{rgb, Color};

/// Sem uma cidade escolhida: minutos desde a meia-noite.
pub const SEM_CIDADE: (u32, u32) = (6 * 60, 18 * 60);
const DIA: u32 = 24 * 60;

/// É dia? E quanto do caminho no céu já foi feito, de 0 a 1.
pub fn astro(minuto: u32, (nasce, poe): (u32, u32)) -> (bool, f32) {
    if (nasce..poe).contains(&minuto) {
        return (true, (minuto - nasce) as f32 / (poe - nasce) as f32);
    }
    let noite = DIA - poe + nasce;
    let passou = if minuto >= poe { minuto - poe } else { DIA - poe + minuto };
    (false, passou as f32 / noite.max(1) as f32)
}
/// O topo e a base do céu. As cores são sempre escuras o bastante para o texto branco.
pub fn cores(minuto: u32, (nasce, poe): (u32, u32)) -> (Color, Color) {
    let noite = (rgb(0x0B1026), rgb(0x232B52));
    let aurora = (rgb(0x3A3F7A), rgb(0xC4694F));
    let dia = (rgb(0x1F63B5), rgb(0x4A90CF));
    let ocaso = (rgb(0x41306E), rgb(0xC9553D));
    let pontos = [
        (0, noite),
        (nasce.saturating_sub(60), noite),
        (nasce, aurora),
        (nasce + 90, dia),
        (poe.saturating_sub(90), dia),
        (poe, ocaso),
        (poe + 60, noite),
        (DIA.max(poe + 61), noite),
    ];
    for p in pontos.windows(2) {
        let ((a, de), (b, para)) = (p[0], p[1]);
        if minuto < b {
            let t = minuto.saturating_sub(a) as f32 / b.saturating_sub(a).max(1) as f32;
            return (de.0.mix(para.0, t), de.1.mix(para.1, t));
        }
    }
    noite
}
/// Nascer e pôr do sol de hoje, na resposta do Open-Meteo.
pub fn ler_sol(json: &str) -> Option<(u32, u32)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let ler = |nome: &str| {
        let (h, m) = v["daily"][nome][0].as_str()?.split_once('T')?.1.split_once(':')?;
        Some(h.parse::<u32>().ok()? * 60 + m.get(..2)?.parse::<u32>().ok()?)
    };
    let (nasce, poe) = (ler("sunrise")?, ler("sunset")?);
    // Perto dos polos o sol pode não nascer ou não se pôr
    (nasce < poe && poe < DIA).then_some((nasce, poe))
}
pub fn hora(minuto: u32) -> String {
    format!("{:02}:{:02}", minuto / 60, minuto % 60)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn caminho_do_sol() {
        let s = SEM_CIDADE;
        assert_eq!((astro(360, s), astro(720, s)), ((true, 0.0), (true, 0.5)));
        assert_eq!((astro(1080, s), astro(0, s), astro(180, s)), ((false, 0.0), (false, 0.5), (false, 0.75)));
    }
    #[test]
    fn o_ceu_muda_aos_poucos() {
        for s in [SEM_CIDADE, (319, 1132), (30, 1420)] {
            for m in 1..DIA {
                let (a, b) = (cores(m - 1, s), cores(m, s));
                for (x, y) in [(a.0, b.0), (a.1, b.1)] {
                    assert!((x.r - y.r).abs() + (x.g - y.g).abs() + (x.b - y.b).abs() < 0.08, "{m} {s:?}");
                }
            }
        }
    }
    #[test]
    fn sol_da_cidade() {
        let j = r#"{"daily":{"sunrise":["2026-12-26T05:19"],"sunset":["2026-12-26T18:52"]}}"#;
        assert_eq!(ler_sol(j), Some((319, 1132)));
        assert_eq!((ler_sol("{}"), hora(319)), (None, "05:19".into()));
    }
}
