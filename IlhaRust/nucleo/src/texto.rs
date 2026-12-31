//! Horas, datas e contagens em português.
pub(crate) const DIAS: [&str; 7] = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira", "Quinta-feira", "Sexta-feira", "Sábado"];
pub(crate) const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// `dia_semana`: 0 = domingo; `mes`: 1 a 12 (como o Windows informa).
pub fn data(dia_semana: u16, dia: u16, mes: u16) -> String {
    let d = DIAS[dia_semana as usize % 7];
    let m = MESES[(mes.clamp(1, 12) - 1) as usize];
    format!("{d}, {dia} de {m}")
}

/// "Sex 25 dez   16:38", para a barra de cima.
pub fn data_curta(dia_semana: u16, dia: u16, mes: u16, hora: u16, minuto: u16) -> String {
    let tres = |s: &str| s.chars().take(3).collect::<String>();
    let (d, m) = (tres(DIAS[dia_semana as usize % 7]), tres(MESES[(mes.clamp(1, 12) - 1) as usize]));
    format!("{d} {dia} {m}   {hora:02}:{minuto:02}")
}

/// "Dezembro de 2026".
pub fn mes_e_ano(mes: u32, ano: i32) -> String {
    let m = MESES[(mes.clamp(1, 12) - 1) as usize];
    let mut c = m.chars();
    format!("{}{} de {ano}", c.next().map(|p| p.to_uppercase().to_string()).unwrap_or_default(), c.as_str())
}

/// "3:05", como nos tocadores de música.
pub fn faixa(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Quanto falta, arredondado para cima: o timer começa em 05:00, não em 04:59.
pub fn contagem(resta_ms: u64) -> String {
    let s = resta_ms.div_ceil(1000);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn datas() {
        assert_eq!(data(5, 25, 12), "Sexta-feira, 25 de dezembro");
        assert_eq!(data(0, 1, 3), "Domingo, 1 de março");
        assert_eq!(data_curta(6, 5, 3, 9, 5), "Sáb 5 mar   09:05");
    }
    #[test]
    fn contagens() {
        assert_eq!(contagem(300_000), "05:00");
        assert_eq!(contagem(299_001), "05:00");
        assert_eq!(contagem(1), "00:01");
        assert_eq!(mes_e_ano(3, 2026), "Março de 2026");
        assert_eq!(contagem(3_600_000), "1:00:00");
        assert_eq!((faixa(185_900), faixa(3_661_000)), ("3:05".into(), "1:01:01".into()));
    }
}
