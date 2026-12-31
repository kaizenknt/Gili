//! O que cada estilo muda além da ilha: barra, menu Iniciar, molduras, mosaico e o movimento das janelas.
use crate::config::Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barra {
    Retro,
    Sete,
    Xp,
    Dez,
    Oito,
    /// Ilhas soltas embaixo, uma para cada coisa.
    Ilhas,
    /// A prateleira do ChromeOS, de ponta a ponta.
    Prateleira,
    /// Uma linha de texto em cima.
    Terminal,
    /// A fileira de jogos do Console.
    Console,
}
impl Barra {
    /// As de outros tempos, com botões colados na esquerda.
    pub fn antiga(self) -> bool {
        matches!(self, Barra::Retro | Barra::Sete | Barra::Xp | Barra::Dez | Barra::Oito)
    }
    pub fn em_cima(self) -> bool {
        self == Barra::Terminal
    }
}
pub fn barra(estilo: &str) -> Option<Barra> {
    Some(match estilo {
        "Retro" => Barra::Retro,
        "Sete" => Barra::Sete,
        "XP" => Barra::Xp,
        "Dez" => Barra::Dez,
        "Oito" => Barra::Oito,
        "Ilhas" => Barra::Ilhas,
        "ChromeOS" => Barra::Prateleira,
        "Terminal" => Barra::Terminal,
        "Console" => Barra::Console,
        _ => return None,
    })
}

/// Cores da barra de título das janelas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moldura {
    pub titulo: u32,
    pub titulo_parado: u32,
    pub texto: u32,
    pub texto_parado: u32,
    pub borda: u32,
    pub reta: bool,
}
pub fn moldura(estilo: &str) -> Option<Moldura> {
    let m = |titulo, titulo_parado, texto, texto_parado, borda, reta| {
        Some(Moldura {
            titulo,
            titulo_parado,
            texto,
            texto_parado,
            borda,
            reta,
        })
    };
    match estilo {
        "Retro" => m(0x000080, 0x808080, 0xFFFFFF, 0xC0C0C0, 0xC0C0C0, true),
        "Sete" => m(0x8DBCE8, 0xC9DDF0, 0x000000, 0x4A4A4A, 0x5B8FC4, false),
        "XP" => m(0x0A5FDC, 0x7A96DF, 0xFFFFFF, 0xD8E4F8, 0x0A3FB5, false),
        "Dez" => m(0x0078D7, 0x2B2B2B, 0xFFFFFF, 0x9A9A9A, 0x0078D7, true),
        "Terminal" => m(0x000000, 0x0A0A0A, 0x00FF66, 0x0A7A3A, 0x00C853, true),
        "Oito" => m(0x4617B4, 0xEBEBEB, 0xFFFFFF, 0x6A6A6A, 0x4617B4, true),
        "Ubuntu" => m(0x2C2C2C, 0x3A3A3A, 0xFFFFFF, 0xA0A0A0, 0x1D1D1D, false),
        _ => None,
    }
}
pub fn mosaico(estilo: &str) -> bool {
    matches!(estilo, "Produtividade" | "Terminal")
}
pub fn painel_lateral(estilo: &str) -> bool {
    estilo == "Painel"
}

/// O que abre pelo botão Iniciar, pela tecla Windows ou pelo atalho do estilo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Iniciar {
    Sete,
    Retro,
    Xp,
    Dez,
    Terminal,
    Ilha,
    /// Em tela cheia: a grade de apps, os cartões de jogos e os blocos coloridos.
    Grade,
    Cartoes,
    Blocos,
}
impl Iniciar {
    pub fn tela_cheia(self) -> bool {
        matches!(self, Iniciar::Grade | Iniciar::Cartoes | Iniciar::Blocos)
    }
}
/// O menu que toma o lugar do Iniciar do Windows.
pub fn iniciar(c: &Config) -> Option<Iniciar> {
    Some(match c.estilo_ativo.as_str() {
        "Sete" => Iniciar::Sete,
        "Retro" => Iniciar::Retro,
        "XP" => Iniciar::Xp,
        "Dez" => Iniciar::Dez,
        "Terminal" => Iniciar::Terminal,
        "Oito" => Iniciar::Blocos,
        "IlhaTotal" | "Ilhas" => Iniciar::Ilha,
        _ if c.iniciar_proprio => Iniciar::Ilha,
        _ => return None,
    })
}
/// O do botão do dock e do Ctrl+Alt+Espaço.
pub fn lancador(estilo: &str) -> Option<Iniciar> {
    match estilo {
        "ChromeOS" => Some(Iniciar::Grade),
        "Console" => Some(Iniciar::Cartoes),
        _ => None,
    }
}

/// O jeito de uma janela aparecer, por cima dela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrada {
    /// Retângulos que crescem do botão até a janela, como nos anos 90.
    Contornos,
    /// Um brilho que se abre em volta.
    Onda,
    /// Uma linha de luz que desce, como num monitor antigo.
    Varredura,
    /// Quatro cantos que fecham na janela.
    Mira,
    /// Um reflexo de vidro que atravessa.
    Reflexo,
    /// Uma folha da cor do estilo que se recolhe.
    Cortina,
    /// A borda se desenha em volta.
    Traco,
    /// Um véu claro que se dissolve devagar.
    Nevoa,
}
/// O jeito de uma janela ir para o dock ou para a barra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saida {
    Contornos,
    /// Afina e é sugada pelo ícone.
    Genio,
    /// Encolhe até o botão.
    Encolher,
    /// Fecha como uma televisão antiga desligando.
    Desligar,
    /// Só some, devagar.
    Sumir,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Movimento {
    pub entrada: Option<Entrada>,
    pub saida: Saida,
    pub ms: u32,
    /// Cor do efeito; `None` usa a cor de destaque.
    pub cor: Option<u32>,
}
/// No Padrão, nada: o Windows fica como sempre foi.
pub fn movimento(estilo: &str) -> Option<Movimento> {
    let m = |entrada, saida, ms, cor| Some(Movimento { entrada, saida, ms, cor });
    match estilo {
        "Mac" => m(Some(Entrada::Onda), Saida::Genio, 380, None),
        "Ubuntu" => m(Some(Entrada::Onda), Saida::Genio, 300, Some(0xE95420)),
        "ChromeOS" => m(Some(Entrada::Onda), Saida::Encolher, 240, Some(0x1A73E8)),
        "Retro" => m(Some(Entrada::Contornos), Saida::Contornos, 260, Some(0xFFFFFF)),
        "Sete" => m(Some(Entrada::Reflexo), Saida::Encolher, 260, Some(0xBFE4FF)),
        "XP" => m(Some(Entrada::Contornos), Saida::Encolher, 220, Some(0x245EDC)),
        "Dez" => m(Some(Entrada::Traco), Saida::Encolher, 200, Some(0x0078D7)),
        "Oito" => m(Some(Entrada::Cortina), Saida::Encolher, 300, Some(0x4617B4)),
        "Terminal" => m(Some(Entrada::Varredura), Saida::Desligar, 260, Some(0x00FF66)),
        "Produtividade" => m(Some(Entrada::Traco), Saida::Encolher, 180, Some(0x89B4FA)),
        "Gamer" => m(Some(Entrada::Mira), Saida::Desligar, 240, Some(0xFF453A)),
        "Console" => m(Some(Entrada::Mira), Saida::Encolher, 260, Some(0x5BC0BE)),
        "Ilhas" => m(Some(Entrada::Onda), Saida::Encolher, 280, None),
        "IlhaTotal" => m(Some(Entrada::Onda), Saida::Genio, 360, Some(0x5E5CE6)),
        "Painel" => m(Some(Entrada::Onda), Saida::Encolher, 240, Some(0xFCA311)),
        "Minimal" => m(Some(Entrada::Traco), Saida::Sumir, 240, None),
        "Zen" => m(Some(Entrada::Nevoa), Saida::Sumir, 400, Some(0xEAF2EE)),
        _ => None,
    }
}

/// Forma da janela no caminho até o ícone, com `t` de 0 a 1: retângulo (x, y, largura, altura) e opacidade.
pub fn caminho(s: Saida, de: [f32; 4], ate: [f32; 4], t: f32) -> ([f32; 4], f32) {
    let t = t.clamp(0.0, 1.0);
    let suave = t * t * (3.0 - 2.0 * t);
    let entre = |a: f32, b: f32, k: f32| a + (b - a) * k;
    // Pelo centro: cada lado pode ter o próprio ritmo
    let forma = |kc: f32, kw: f32, kh: f32| {
        let (w, h) = (entre(de[2], ate[2], kw).max(1.0), entre(de[3], ate[3], kh).max(1.0));
        let cx = entre(de[0] + de[2] / 2.0, ate[0] + ate[2] / 2.0, kc);
        let cy = entre(de[1] + de[3] / 2.0, ate[1] + ate[3] / 2.0, kc * kc.sqrt().max(kc));
        [cx - w / 2.0, cy - h / 2.0, w, h]
    };
    match s {
        // Primeiro afina, depois desce e some no ícone
        Saida::Genio => {
            let fina = (t * 1.7).min(1.0);
            let fina = 1.0 - (1.0 - fina).powi(3);
            (forma(suave, fina * 0.9 + suave * 0.1, t * t), 1.0 - ((t - 0.75) / 0.25).max(0.0) * 0.6)
        }
        Saida::Encolher | Saida::Contornos => (forma(suave, suave, suave), 1.0 - suave * 0.7),
        Saida::Desligar => {
            // Achata até virar um risco e o risco fecha no meio
            let alto = 1.0 - (1.0 - (t / 0.6).min(1.0)).powi(3);
            let largo = ((t - 0.6) / 0.4).max(0.0);
            let (w, h) = (de[2] * (1.0 - largo), (de[3] * (1.0 - alto)).max(3.0));
            ([de[0] + (de[2] - w) / 2.0, de[1] + (de[3] - h) / 2.0, w.max(1.0), h], 1.0)
        }
        Saida::Sumir => {
            let k = 1.0 - 0.16 * suave;
            let (w, h) = (de[2] * k, de[3] * k);
            ([de[0] + (de[2] - w) / 2.0, de[1] + (de[3] - h) / 2.0, w, h], 1.0 - suave)
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const ESTILOS: [&str; 19] = [
        "Padrao",
        "Mac",
        "Produtividade",
        "Retro",
        "Sete",
        "XP",
        "Dez",
        "Minimal",
        "Terminal",
        "Oito",
        "IlhaTotal",
        "Ubuntu",
        "Zen",
        "ChromeOS",
        "Console",
        "Painel",
        "Ilhas",
        "Gamer",
        "Outro",
    ];
    #[test]
    fn padrao_nao_mexe_em_nada() {
        for e in ["Padrao", "Outro"] {
            assert!(barra(e).is_none() && moldura(e).is_none() && movimento(e).is_none() && !mosaico(e) && lancador(e).is_none());
        }
        assert_eq!(iniciar(&Config::default()), None);
    }
    #[test]
    fn todo_estilo_se_mexe_e_termina_onde_deve() {
        let (de, ate) = ([100.0, 80.0, 900.0, 600.0], [940.0, 1010.0, 48.0, 48.0]);
        for e in &ESTILOS[1..18] {
            let m = movimento(e).unwrap();
            assert!((150..=400).contains(&m.ms), "{e}: rápido o bastante para não atrapalhar");
            let (inicio, forca) = caminho(m.saida, de, ate, 0.0);
            assert!(inicio.iter().zip(de).all(|(a, b)| (a - b).abs() < 0.5) && forca > 0.99, "{e} começa na janela");
            for i in 0..=20 {
                let (r, o) = caminho(m.saida, de, ate, i as f32 / 20.0);
                assert!(r[2] >= 1.0 && r[3] >= 1.0 && (0.0..=1.0).contains(&o), "{e}");
            }
            if matches!(m.saida, Saida::Genio | Saida::Encolher | Saida::Contornos) {
                let (fim, _) = caminho(m.saida, de, ate, 1.0);
                assert!(fim.iter().zip(ate).all(|(a, b)| (a - b).abs() < 0.5), "{e} termina no ícone");
            }
        }
    }
}
