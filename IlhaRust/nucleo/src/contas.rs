//! Contas digitadas na busca: `12*3,5`, `(2+3)^2`, `20% de 240`, `240 + 10%`.

struct Leitor<'a> {
    t: &'a [char],
    i: usize,
    /// Só vale a pena responder se houve alguma conta: "2026" sozinho é uma busca.
    contas: usize,
}
impl Leitor<'_> {
    fn ve(&mut self) -> Option<char> {
        while self.t.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
        self.t.get(self.i).copied()
    }
    fn come(&mut self, c: char) -> bool {
        let e = self.ve() == Some(c);
        self.i += e as usize;
        e
    }
    fn soma(&mut self, fundo: u32) -> Option<f64> {
        let mut v = self.vezes(fundo)?.0;
        loop {
            let sinal = match self.ve() {
                Some('+') => 1.0,
                Some('-') => -1.0,
                _ => return Some(v),
            };
            self.i += 1;
            self.contas += 1;
            let (outro, por_cento) = self.vezes(fundo)?;
            // Como nas calculadoras: 240 + 10% é 240 mais um décimo dele
            v += sinal * if por_cento { v * outro } else { outro };
        }
    }
    /// O valor, e se foi escrito como porcentagem sozinha.
    fn vezes(&mut self, fundo: u32) -> Option<(f64, bool)> {
        let (mut v, mut so) = self.potencia(fundo)?;
        loop {
            match self.ve() {
                Some('*' | '×' | 'x' | 'X') => {
                    self.i += 1;
                    v *= self.potencia(fundo)?.0;
                }
                Some('/' | '÷' | ':') => {
                    self.i += 1;
                    v /= self.potencia(fundo)?.0;
                }
                // "20% de 240"
                Some('d') if so && self.t.get(self.i + 1) == Some(&'e') => {
                    self.i += 2;
                    v *= self.potencia(fundo)?.0;
                }
                _ => return Some((v, so)),
            }
            self.contas += 1;
            so = false;
        }
    }
    fn potencia(&mut self, fundo: u32) -> Option<(f64, bool)> {
        let (v, so) = self.valor(fundo)?;
        if self.come('^') {
            self.contas += 1;
            return Some((v.powf(self.potencia(fundo.checked_sub(1)?)?.0), false));
        }
        Some((v, so))
    }
    fn valor(&mut self, fundo: u32) -> Option<(f64, bool)> {
        let fundo = fundo.checked_sub(1)?;
        let v = match self.ve()? {
            '-' => {
                self.i += 1;
                let (v, so) = self.valor(fundo)?;
                return Some((-v, so));
            }
            '(' => {
                self.i += 1;
                let v = self.soma(fundo)?;
                self.come(')'); // sem fechar também vale: a pessoa ainda está digitando
                v
            }
            _ => self.numero()?,
        };
        if self.come('%') {
            return Some((v / 100.0, true));
        }
        Some((v, false))
    }
    fn numero(&mut self) -> Option<f64> {
        self.ve();
        let de = self.i;
        while self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, ',' | '.')) {
            self.i += 1;
        }
        ler_numero(&self.t[de..self.i].iter().collect::<String>())
    }
}
/// `1.234,56`, `3,5` e `3.5`: o último sinal é o dos centavos, a não ser que separe três casas de um número com vários.
pub(crate) fn ler_numero(t: &str) -> Option<f64> {
    let virgula = t.matches(',').count();
    let ponto = t.matches('.').count();
    let limpo = match (virgula, ponto) {
        (0, 0 | 1) => t.to_string(),
        (0, _) => t.replace('.', ""),
        (1, _) => t.replace('.', "").replace(',', "."),
        _ => return None,
    };
    limpo.chars().next().is_some_and(|c| c.is_ascii_digit()).then(|| limpo.parse().ok())?
}
/// `None` quando o texto não é uma conta completa.
pub fn conta(texto: &str) -> Option<String> {
    let t: Vec<char> = texto.trim().trim_end_matches('=').chars().collect();
    if t.len() > 80 {
        return None;
    }
    let mut l = Leitor { t: &t, i: 0, contas: 0 };
    let v = l.soma(40)?;
    (l.ve().is_none() && l.contas > 0 && v.is_finite() && v.abs() < 1e15).then(|| escrever(v))
}
pub(crate) fn escrever(v: f64) -> String {
    let t = format!("{:.8}", if v.abs() < 5e-9 { 0.0 } else { v });
    let (inteiro, resto) = t.split_once('.').unwrap_or((&t, ""));
    let resto = resto.trim_end_matches('0');
    let (sinal, digitos) = inteiro.strip_prefix('-').map_or(("", inteiro), |d| ("-", d));
    let mut com_pontos = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i) % 3 == 0 {
            com_pontos.push('.');
        }
        com_pontos.push(c);
    }
    let resto = if resto.is_empty() { String::new() } else { format!(",{resto}") };
    format!("{sinal}{com_pontos}{resto}")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn contas_da_busca() {
        let c = |t| conta(t).unwrap_or_default();
        assert_eq!((c("12*3,5"), c("2+3*4"), c("(2+3)^2")), ("42".into(), "14".into(), "25".into()));
        assert_eq!((c("20% de 240"), c("240 + 10%"), c("240-10%")), ("48".into(), "264".into(), "216".into()));
        assert_eq!((c("1.234,5 x 2"), c("10/4="), c("-3 + 5")), ("2.469".into(), "2,5".into(), "2".into()));
        assert_eq!((c("0,1+0,2"), c("1000000*3"), c("(2+3")), ("0,3".into(), "3.000.000".into(), "5".into()));
        assert_eq!((c("2^3^2"), c("7-10")), ("512".into(), "-3".into()));
    }
    #[test]
    fn o_resto_e_busca() {
        for t in [
            "2026",
            "",
            "7-zip",
            "chrome",
            "1/0",
            "3+",
            "c++",
            "+",
            "4x4 off road",
            &"(".repeat(70),
            "-",
            "1,2,3+1",
        ] {
            assert_eq!(conta(t), None, "{t}");
        }
    }
}
