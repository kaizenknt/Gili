//! "15:00 dentista", "amanhã 8h academia", "sexta 19h30 cinema", "alarme 2/1 9:00 viagem": quando tocar e o que dizer.
//! O tempo aqui é em minutos desde 1970, na hora do PC.
use crate::iniciar::simples;
use crate::texto::{DIAS, MESES};
use serde::{Deserialize, Serialize};

const DIA: i64 = 1440;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Alarme {
    pub quando: i64,
    #[serde(default)]
    pub texto: String,
}
/// O número do dia no calendário comum.
pub fn dia(ano: i32, mes: u32, dia: u32) -> i64 {
    let a = if mes <= 2 { ano as i64 - 1 } else { ano as i64 };
    let era = a.div_euclid(400);
    let do_ano = (153 * ((mes as i64 + 9) % 12) + 2) / 5 + dia as i64 - 1;
    let da_era = (a - era * 400) * 365 + (a - era * 400) / 4 - (a - era * 400) / 100 + do_ano;
    era * 146_097 + da_era - 719_468
}
/// Ano, mês e dia de um número.
pub fn data(n: i64) -> (i32, u32, u32) {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let e = z - era * 146_097;
    let ano = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
    let d = e - (365 * ano + ano / 4 - ano / 100);
    let m = (5 * d + 2) / 153;
    let mes = if m < 10 { m + 3 } else { m - 9 } as u32;
    ((ano + era * 400 + (mes <= 2) as i64) as i32, mes, (d - (153 * m + 2) / 5 + 1) as u32)
}
pub fn minutos((ano, mes, d): (i32, u32, u32), h: u32, m: u32) -> i64 {
    dia(ano, mes, d) * DIA + (h * 60 + m) as i64
}
/// 0 = domingo.
fn semana(n: i64) -> usize {
    (n + 4).rem_euclid(7) as usize
}

/// "15:00", "15h", "15h30", "7:05".
fn hora(p: &str) -> Option<i64> {
    let (h, m) = p.split_once([':', 'h'])?;
    let m = m.trim_end_matches("min").trim_end_matches('m');
    let (h, m): (u32, u32) = (h.parse().ok()?, if m.is_empty() && p.contains('h') { 0 } else { m.parse().ok()? });
    (h < 24 && m < 60).then_some((h * 60 + m) as i64)
}
/// `None` se não há uma hora no texto.
pub fn entender(texto: &str, agora: i64) -> Option<Alarme> {
    let hoje = agora.div_euclid(DIA);
    let (mut as_horas, mut qual, mut resto) = (None, None, vec![]);
    let palavras: Vec<&str> = texto.split_whitespace().collect();
    let mut i = 0;
    while i < palavras.len() {
        let original = palavras[i];
        let p = simples(original.trim_matches([',', '.', ';']));
        i += 1;
        if as_horas.is_none() {
            // "às 8", sem os minutos
            let seguinte = palavras.get(i).map(|s| simples(s));
            if let Some(h) = seguinte
                .as_ref()
                .filter(|_| matches!(p.as_str(), "as" | "a"))
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|h| *h < 24)
            {
                as_horas = Some(h * 60);
                i += 1;
                continue;
            }
            if let Some(h) = hora(&p) {
                as_horas = Some(h);
                if matches!(resto.last().map(|r: &&str| simples(r)).as_deref(), Some("as" | "para")) {
                    resto.pop();
                }
                continue;
            }
        }
        if qual.is_none() {
            let da_semana = DIAS.iter().position(|d| {
                let d = simples(d);
                p == d || d.split('-').next() == Some(&p) && p != "segundo"
            });
            let em_numeros = p.split_once('/').and_then(|(d, m)| Some((d.parse::<u32>().ok()?, m.parse::<u32>().ok()?)));
            qual = match (p.as_str(), da_semana, em_numeros) {
                ("hoje", ..) => Some(hoje),
                ("amanha", ..) => Some(hoje + 1),
                (_, Some(s), _) => Some(hoje + (s as i64 - semana(hoje) as i64).rem_euclid(7)),
                (_, _, Some((d, m))) if (1..=12).contains(&m) && (1..=crate::painel::dias_do_mes(data(hoje).0, m)).contains(&d) => {
                    let ano = data(hoje).0;
                    let n = dia(ano, m, d);
                    Some(if n < hoje { dia(ano + 1, m, d) } else { n })
                }
                _ => None,
            };
            if qual.is_some() {
                continue;
            }
        }
        if !(resto.is_empty() && matches!(p.as_str(), "alarme" | "lembrete" | "lembrar" | "de")) {
            resto.push(original);
        }
    }
    let as_horas = as_horas?;
    let mut quando = qual.unwrap_or(hoje) * DIA + as_horas;
    if quando <= agora {
        // Já passou: é o próximo dia assim
        quando += match qual {
            None => DIA,
            Some(d) if d == hoje && texto.split_whitespace().any(|p| simples(p) == "hoje") => return None,
            Some(_) => 7 * DIA,
        };
    }
    Some(Alarme {
        quando,
        texto: resto.join(" ").chars().take(80).collect(),
    })
}
/// "hoje às 15:00", "amanhã às 08:00", "sex, 2 jan às 19:30".
pub fn por_extenso(quando: i64, agora: i64) -> String {
    let (d, m) = (quando.div_euclid(DIA), quando.rem_euclid(DIA));
    let curto = |t: &str| t.to_lowercase().chars().take(3).collect::<String>();
    let qual = match d - agora.div_euclid(DIA) {
        0 => "hoje".into(),
        1 => "amanhã".into(),
        _ => {
            let (_, mes, dia) = data(d);
            format!("{}, {dia} {}", curto(DIAS[semana(d)]), curto(MESES[mes as usize - 1]))
        }
    };
    format!("{qual} às {:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn calendario() {
        for d in [(1970, 1, 1), (2000, 2, 29), (2026, 12, 29), (2027, 1, 1), (2100, 3, 1)] {
            assert_eq!(data(dia(d.0, d.1, d.2)), d);
        }
        assert_eq!((dia(1970, 1, 1), semana(dia(2026, 12, 29))), (0, 2), "terça");
    }
    #[test]
    fn entende_o_que_se_escreve() {
        // Terça, 29 de dezembro de 2026, 14:00
        let agora = minutos((2026, 12, 29), 14, 0);
        let e = |t: &str| entender(t, agora).map(|a| (por_extenso(a.quando, agora), a.texto));
        let q = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(e("15:00 dentista"), q("hoje às 15:00", "dentista"));
        assert_eq!(e("alarme 8h Acordar cedo"), q("amanhã às 08:00", "Acordar cedo"));
        assert_eq!(e("dentista amanhã às 9h30"), q("amanhã às 09:30", "dentista"));
        assert_eq!(e("sexta 19h30 cinema"), q("sex, 1 jan às 19:30", "cinema"));
        assert_eq!(e("terça-feira às 8 feira"), q("ter, 5 jan às 08:00", "feira"));
        assert_eq!(e("2/1 9:00 viagem"), q("sáb, 2 jan às 09:00", "viagem"));
        assert_eq!(e("hoje 10:00 x"), None);
        for t in ["dentista", "", "25:00 x", "10:75", "alarme"] {
            assert_eq!(e(t), None, "{t}");
        }
    }
}
