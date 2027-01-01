//! As cores da ilha: claro, escuro ou de uma paleta; fundo sólido, grafite ou vidro.
use crate::config::Config;
use smooth_shapes::color::{rgb, Color};

/// Id, claro, fundo, superfície e texto.
pub type Paleta = (&'static str, bool, u32, u32, u32);
/// Os pacotes de paleta da Central.
const PALETAS: [Paleta; 10] = [
    ("catppuccin-mocha", false, 0x1E1E2E, 0x313244, 0xCDD6F4),
    ("catppuccin-latte", true, 0xEFF1F5, 0xDCE0E8, 0x4C4F69),
    ("tokyo-night", false, 0x1A1B26, 0x24283B, 0xC0CAF5),
    ("nord", false, 0x2E3440, 0x3B4252, 0xECEFF4),
    ("dracula", false, 0x282A36, 0x44475A, 0xF8F8F2),
    ("gruvbox", false, 0x282828, 0x3C3836, 0xEBDBB2),
    ("rose-pine", false, 0x191724, 0x26233A, 0xE0DEF4),
    ("rose-pine-dawn", true, 0xFAF4ED, 0xF2E9E1, 0x575279),
    ("kanagawa", false, 0x1F1F28, 0x2A2A37, 0xDCD7BA),
    ("everforest", false, 0x2D353B, 0x343F44, 0xD3C6AA),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cores {
    pub claro: bool,
    /// O fundo deixa ver o que está atrás, desfocado.
    pub vidro: bool,
    /// Topo e base do fundo. Com vidro, são meio transparentes.
    pub fundo: (Color, Color),
    /// O fundo sem transparência, para quando o vidro não está disponível.
    pub solido: Color,
    pub contorno: Color,
    pub texto: Color,
    pub sutil: Color,
    pub sobre: Color,
    pub sobre_forte: Color,
    pub trilha: Color,
    pub capa_vazia: Color,
    pub destaque: Color,
}

pub fn cor(hex: &str) -> Option<Color> {
    let h = hex.trim().trim_start_matches('#');
    if !h.is_ascii() {
        return None;
    }
    let h = if h.len() == 8 { &h[2..] } else { h };
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok().map(rgb)).flatten()
}

/// O que o Windows está usando agora.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sistema {
    pub claro: bool,
    pub destaque: Option<Color>,
    pub transparencia: bool,
    /// A cor da capa, quando a música toma conta: fica no lugar das outras.
    pub musica: Option<Color>,
}

/// A paleta em uso. Quem fixou a ilha em claro ou escuro não quer as cores do pacote.
pub fn paleta(c: &Config) -> Option<&'static Paleta> {
    PALETAS.iter().find(|p| c.estilo_ilha == "Sistema" && p.0 == c.paleta_ativa)
}
pub fn escolher_claro(c: &Config, s: Sistema) -> bool {
    match (paleta(c), c.estilo_ilha.as_str()) {
        (Some(p), _) => p.1,
        (_, "Claro") => true,
        (_, "Escuro") => false,
        _ => s.claro,
    }
}

/// A cor que fica no lugar das do estilo: a da música, ou a que a pessoa escolheu para o vidro.
pub fn banho(c: &Config, s: Sistema) -> Option<Color> {
    s.musica.or_else(|| cor(&c.cor_do_vidro))
}
/// A cor da capa como fundo: bem escura ou bem clara, para o texto continuar legível.
pub fn tom(musica: Color, claro: bool) -> Color {
    let (h, s, _) = musica.hsl();
    if claro {
        Color::from_hsl(h, s.min(0.75), 0.88)
    } else {
        Color::from_hsl(h, s.min(0.60), 0.17)
    }
}
/// E como destaque: clareia ou escurece até se ver bem em cima desse fundo.
fn realce(musica: Color, claro: bool) -> Color {
    let (fundo, para) = (tom(musica, claro), if claro { Color::BLACK } else { Color::WHITE });
    (0..10).map(|i| musica.mix(para, i as f32 / 10.0)).find(|c| c.contrast(fundo) >= 4.0).unwrap_or(para)
}
pub fn cores(c: &Config, s: Sistema) -> Cores {
    let claro = escolher_claro(c, s);
    let banho = banho(c, s);
    let paleta = paleta(c).filter(|_| banho.is_none());
    let destaque = banho
        .map(|m| realce(m, claro))
        .or(if c.usar_cor_do_windows { s.destaque } else { None })
        .or_else(|| cor(&c.cor_de_destaque))
        .unwrap_or(rgb(0x0A84FF));
    let grafite = c.fundo == "Grafite";
    let solido = match paleta {
        Some(p) => rgb(if grafite { p.3 } else { p.2 }),
        None => rgb(match (claro, grafite) {
            (false, false) => 0x000000,
            (false, true) => 0x1C1C1E,
            (true, false) => 0xFFFFFF,
            (true, true) => 0xF2F2F7,
        }),
    };
    let solido = banho.map_or(solido, |m| tom(m, claro));
    let texto = paleta.map_or(rgb(if claro { 0x1C1C1E } else { 0xFFFFFF }), |p| rgb(p.4));
    let vidro = c.fundo == "Vidro" && s.transparencia;
    // O vidro é mais denso embaixo, como se a luz viesse de cima; o texto continua legível sobre qualquer fundo.
    let base = if paleta.is_none() && banho.is_none() && !claro { rgb(0x101014) } else { solido };
    let fundo = if vidro {
        if claro {
            (base.alpha(0.62), base.alpha(0.74))
        } else {
            (base.alpha(0.46), base.alpha(0.62))
        }
    } else {
        (solido, solido)
    };
    let tinta = if claro { Color::BLACK } else { Color::WHITE };
    Cores {
        claro,
        vidro,
        fundo,
        solido,
        contorno: match (claro, vidro) {
            (true, _) => Color::BLACK.alpha(0.13),
            (false, true) => Color::WHITE.alpha(0.28),
            (false, false) => Color::WHITE.alpha(0.12),
        },
        texto,
        sutil: match (paleta, vidro) {
            (Some(p), _) => rgb(p.4).mix(rgb(p.2), 0.38),
            (None, true) => texto.alpha(0.72),
            (None, false) => rgb(if claro { 0x6E6E73 } else { 0x9A9A9A }),
        },
        sobre: tinta.alpha(if claro { 0.08 } else { 0.15 }),
        sobre_forte: tinta.alpha(if claro { 0.15 } else { 0.25 }),
        trilha: tinta.alpha(if claro { 0.12 } else { 0.20 }),
        capa_vazia: paleta.map_or(tinta.alpha(if claro { 0.10 } else { 0.20 }), |p| rgb(p.3)),
        destaque,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const S: Sistema = Sistema {
        claro: false,
        destaque: None,
        transparencia: true,
        musica: None,
    };

    fn cfg(f: impl FnOnce(&mut Config)) -> Config {
        let mut c = Config::default();
        f(&mut c);
        c
    }
    #[test]
    fn segue_o_windows_ou_o_que_a_pessoa_fixou() {
        assert!(!cores(&Config::default(), S).claro);
        assert!(cores(&Config::default(), Sistema { claro: true, ..S }).claro);
        assert!(cores(&cfg(|c| c.estilo_ilha = "Claro".into()), S).claro);
    }
    #[test]
    fn paleta_manda_nas_cores() {
        let c = cores(&cfg(|c| c.paleta_ativa = "catppuccin-latte".into()), S);
        assert!(c.claro);
        assert_eq!(c.solido, rgb(0xEFF1F5));
        let fixo = cores(
            &cfg(|c| {
                c.paleta_ativa = "nord".into();
                c.estilo_ilha = "Escuro".into()
            }),
            S,
        );
        assert_eq!(fixo.solido, rgb(0));
    }
    #[test]
    fn vidro_so_com_transparencia_ligada() {
        let c = cfg(|c| c.fundo = "Vidro".into());
        assert!(cores(&c, S).vidro && cores(&c, S).fundo.0.a < 1.0);
        let sem = cores(&c, Sistema { transparencia: false, ..S });
        assert!(!sem.vidro && sem.fundo.0.a == 1.0);
    }
    #[test]
    fn texto_sempre_legivel_no_fundo_solido() {
        for (id, ..) in PALETAS {
            for fundo in ["Preto", "Grafite"] {
                let c = cores(
                    &cfg(|c| {
                        c.paleta_ativa = id.into();
                        c.fundo = fundo.into()
                    }),
                    S,
                );
                assert!(c.texto.contrast(c.solido) >= 4.5, "{id} {fundo}: {}", c.texto.contrast(c.solido));
            }
        }
    }
    #[test]
    fn a_musica_nunca_atrapalha_a_leitura() {
        for capa in [0xFF0000, 0xFFFF00, 0x0000FF, 0x00FF88, 0x202020, 0xFFFFFF, 0x7A4B2A] {
            for (claro, paleta) in [(true, ""), (false, ""), (false, "nord"), (false, "catppuccin-latte")] {
                let s = Sistema {
                    claro,
                    musica: Some(rgb(capa)),
                    ..S
                };
                let c = cores(&cfg(|c| c.paleta_ativa = paleta.into()), s);
                assert!(c.texto.contrast(c.solido) >= 7.0, "{capa:06x}");
                assert!(c.destaque.contrast(c.solido) >= 3.0, "{capa:06x}");
            }
        }
    }
    #[test]
    fn cor_de_destaque() {
        assert_eq!(cor("#0A84FF"), Some(rgb(0x0A84FF)));
        assert_eq!(cor("#FF0A84FF"), Some(rgb(0x0A84FF)));
        assert_eq!(cor("azul"), None);
        let win = Sistema {
            destaque: Some(rgb(0x112233)),
            ..S
        };
        assert_eq!(cores(&Config::default(), win).destaque, rgb(0x112233));
        assert_eq!(cores(&cfg(|c| c.usar_cor_do_windows = false), win).destaque, rgb(0x0A84FF));
    }
}
