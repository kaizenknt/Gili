//! Em que ponto da música estamos. O programa diz onde estava e quando disse isso, mas muitos não dizem de novo depois de
//! uma pausa: contar direto a partir dali somaria o tempo parado, e a letra ficaria adiantada.
//! Tudo em centésimos de milésimo de segundo, a unidade do Windows.
#[derive(Clone, Copy, Debug)]
pub struct Andamento {
    /// O que o programa disse por último: a posição e quando.
    dito: Option<(i64, i64)>,
    onde: f64,
    em: i64,
    tocando: bool,
    velocidade: f64,
}
impl Default for Andamento {
    fn default() -> Self {
        Andamento {
            dito: None,
            onde: 0.0,
            em: 0,
            tocando: false,
            velocidade: 1.0,
        }
    }
}
impl Andamento {
    /// Pedimos para ir a outro ponto e o programa aceitou.
    pub fn pulou(&mut self, agora: i64, para: i64) {
        (self.onde, self.em) = (para as f64, agora);
    }
    /// Chamado a cada mudança (tocou, pausou, pulou) e quando alguém pergunta. Devolve a posição de agora.
    pub fn seguir(&mut self, agora: i64, dito: (i64, i64), fim: i64, tocando: bool, velocidade: f64) -> i64 {
        let velocidade = if (0.1..=8.0).contains(&velocidade) { velocidade } else { 1.0 };
        if self.dito == Some(dito) {
            if self.tocando {
                self.onde += (agora - self.em).max(0) as f64 * self.velocidade;
            }
        } else {
            let passou = agora - dito.1;
            // Uma hora sem sentido: vale só a posição
            let passou = if tocando && (0..=fim).contains(&passou) { passou } else { 0 };
            self.onde = dito.0 as f64 + passou as f64 * velocidade;
        }
        self.onde = self.onde.clamp(0.0, fim.max(0) as f64);
        (self.dito, self.em, self.tocando, self.velocidade) = (Some(dito), agora, tocando, velocidade);
        self.onde as i64
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_pausa_nao_conta() {
        let mut a = Andamento::default();
        let dito = (100, 1000);
        assert_eq!(a.seguir(1050, dito, 10_000, true, 1.0), 150);
        assert_eq!(a.seguir(1100, dito, 10_000, false, 1.0), 200, "pausou aqui");
        assert_eq!(a.seguir(5000, dito, 10_000, true, 1.0), 200, "voltou, e o programa não disse nada de novo");
        assert_eq!(a.seguir(5100, dito, 10_000, true, 2.0), 300);
        assert_eq!(a.seguir(5200, dito, 10_000, true, 1.0), 500, "estava no dobro da velocidade");
        assert_eq!(a.seguir(5200, (4000, 5190), 10_000, true, 1.0), 4010, "pulou");
        assert_eq!(a.seguir(5200, (7, 0), 1000, true, 1.0), 7, "hora sem sentido");
        a.pulou(6000, 500);
        assert_eq!(a.seguir(6100, (7, 0), 1000, true, 1.0), 600, "pulou por nós");
    }
}
