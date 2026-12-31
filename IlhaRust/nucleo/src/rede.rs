//! O ícone da internet: com que ela chega, e se chega.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Internet {
    /// Nem rede há: sem cabo e sem Wi-Fi.
    Desconectado,
    /// Há rede, mas ela não leva à internet.
    SemInternet,
    #[default]
    Conectado,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rede {
    pub internet: Internet,
    pub wifi: bool,
    /// Pelo chip, em notebooks.
    pub movel: bool,
    /// Força do sinal sem fio, de 0 a 5.
    pub barras: u8,
    /// O nome da rede.
    pub nome: String,
}
impl Rede {
    pub fn com_internet(&self) -> bool {
        self.internet == Internet::Conectado
    }
    pub fn sem_fio(&self) -> bool {
        self.wifi || self.movel
    }
    /// Os mesmos desenhos do Windows: globo riscado, cabo ou ondas, com o sinal de aviso quando a internet não chega.
    pub fn glifo(&self) -> char {
        let b = self.barras.min(5) as usize;
        match (self.internet, self.wifi, self.movel) {
            (Internet::Desconectado, ..) => '\u{F384}',
            (Internet::Conectado, true, _) => ['\u{E872}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}', '\u{E701}'][b],
            (Internet::SemInternet, true, _) => ['\u{EB5F}', '\u{EB60}', '\u{EB61}', '\u{EB62}', '\u{EB63}', '\u{EB63}'][b],
            (_, _, true) => ['\u{E86C}', '\u{E86C}', '\u{E86D}', '\u{E86E}', '\u{E86F}', '\u{E870}'][b],
            (Internet::Conectado, ..) => '\u{E839}',
            (Internet::SemInternet, ..) => '\u{EB56}',
        }
    }
    /// Curto, para caber no widget.
    pub fn estado(&self) -> &'static str {
        match self.internet {
            Internet::Desconectado => "Desconectado",
            Internet::SemInternet => "Sem internet",
            Internet::Conectado => "Conectado",
        }
    }
    pub fn por_onde(&self) -> &'static str {
        match (self.wifi, self.movel) {
            (true, _) => "Wi-Fi",
            (_, true) => "Rede móvel",
            _ => "Cabo",
        }
    }
    /// A frase inteira, para a dica.
    pub fn frase(&self) -> String {
        let onde = if self.sem_fio() && !self.nome.is_empty() { &self.nome } else { self.por_onde() };
        match self.internet {
            Internet::Desconectado => "Sem conexão".into(),
            Internet::SemInternet => format!("Sem internet ({onde})"),
            Internet::Conectado => format!("Conectado à internet ({onde})"),
        }
    }
    /// O que o clique abre: as redes por perto, ou a página da rede com cabo.
    pub fn onde_mexer(&self) -> &'static str {
        if self.sem_fio() || self.internet == Internet::Desconectado {
            "ms-availablenetworks:"
        } else {
            "ms-settings:network-status"
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_estado_tem_o_seu_desenho() {
        let r = |internet, wifi, barras| Rede {
            internet,
            wifi,
            barras,
            nome: "Casa".into(),
            ..Default::default()
        };
        use Internet::*;
        let todos = [
            r(Conectado, false, 0),
            r(SemInternet, false, 0),
            r(Conectado, true, 5),
            r(SemInternet, true, 5),
            r(Desconectado, false, 0),
        ];
        for (i, a) in todos.iter().enumerate() {
            assert!(todos[i + 1..].iter().all(|b| a.glifo() != b.glifo() && a.frase() != b.frase()));
        }
        assert_ne!(r(Conectado, true, 1).glifo(), r(Conectado, true, 5).glifo());
        assert_eq!(r(Conectado, true, 9).glifo(), r(Conectado, true, 5).glifo(), "sinal estranho não quebra");
        assert_eq!(
            (todos[2].frase().as_str(), todos[1].frase().as_str()),
            ("Conectado à internet (Casa)", "Sem internet (Cabo)")
        );
        assert_ne!(todos[0].onde_mexer(), todos[2].onde_mexer());
    }
}
