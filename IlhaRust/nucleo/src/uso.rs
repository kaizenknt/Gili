//! O tempo de uso dos dias que passaram. O de hoje fica em `widgets::TempoDeTela`, que a Central também lê.
use crate::alarme::{data, dia};
use crate::widgets::TempoDeTela;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Quantos dias ficam guardados.
const GUARDA: i64 = 92;
/// O nome de cada período e quantos dias ele tem, com hoje.
pub const PERIODOS: [(&str, i64); 3] = [("Hoje", 1), ("7 dias", 7), ("30 dias", 30)];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Historico {
    /// `2026-12-29` e os segundos de cada programa.
    pub dias: BTreeMap<String, BTreeMap<String, u32>>,
}
fn numero(texto: &str) -> Option<i64> {
    let mut p = texto.split('-').map(|n| n.parse::<u32>().ok());
    let (a, m, d) = (p.next()??, p.next()??, p.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| dia(a as i32, m, d))
}
pub fn por_extenso((a, m, d): (i32, u32, u32)) -> String {
    format!("{a:04}-{m:02}-{d:02}")
}
impl Historico {
    pub fn ler(json: &str) -> Historico {
        serde_json::from_str(json).unwrap_or_default()
    }
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    /// Um dia que acabou. Menos de um minuto num programa não conta.
    pub fn guardar(&mut self, t: &TempoDeTela) {
        let Some(n) = numero(&t.data) else { return };
        let apps: BTreeMap<String, u32> = t.apps.iter().filter(|a| *a.1 >= 60).map(|(n, s)| (n.clone(), *s)).collect();
        if !apps.is_empty() {
            self.dias.insert(t.data.clone(), apps);
        }
        let limite = por_extenso(data(n - GUARDA));
        self.dias.retain(|d, _| *d > limite);
    }
    /// Os programas dos últimos `dias`, com hoje, do mais usado ao menos usado.
    pub fn somar(&self, hoje: &TempoDeTela, dias: i64, vale: impl Fn(&str) -> bool) -> Vec<(String, u32)> {
        let mut soma: BTreeMap<&str, u32> = BTreeMap::new();
        let mut por = |apps| {
            for (n, s) in apps {
                let (n, s): (&String, &u32) = (n, s);
                if vale(n) {
                    *soma.entry(n).or_default() += s;
                }
            }
        };
        if let Some(n) = numero(&hoje.data) {
            let desde = por_extenso(data(n - dias + 1));
            self.dias.iter().filter(|d| *d.0 >= desde && *d.0 < hoje.data).for_each(|d| por(d.1));
        }
        por(&hoje.apps);
        let mut l: Vec<(String, u32)> = soma.into_iter().map(|(n, s)| (n.to_string(), s)).collect();
        l.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        l
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn um(data: &str, apps: &[(&str, u32)]) -> TempoDeTela {
        TempoDeTela {
            data: data.into(),
            apps: apps.iter().map(|a| (a.0.to_string(), a.1)).collect(),
        }
    }
    #[test]
    fn soma_por_periodo() {
        let mut h = Historico::default();
        h.guardar(&um("2026-08-01", &[("velho", 900)]));
        h.guardar(&um("2026-12-20", &[("LoL", 7200), ("rapido", 30)]));
        h.guardar(&um("2026-12-31", &[("LoL", 3600), ("chrome", 600)]));
        assert!(!h.dias.contains_key("2026-08-01") && !h.dias["2026-12-20"].contains_key("rapido"));
        let hoje = um("2027-01-02", &[("chrome", 60)]);
        let l = |dias| h.somar(&hoje, dias, |_| true);
        assert_eq!(l(1), [("chrome".to_string(), 60)]);
        assert_eq!(l(7), [("LoL".to_string(), 3600), ("chrome".to_string(), 660)]);
        assert_eq!(l(30)[0].1, 10800);
        assert_eq!(h.somar(&hoje, 30, |n| n == "LoL").len(), 1);
        assert_eq!(Historico::ler(&h.json()), h);
        assert_eq!(Historico::ler("x"), Historico::default());
    }
}
