//! A barra de cima (Mac, Ubuntu, Minimal, Terminal, Produtividade): onde fica cada peça e que cores ela usa.
use crate::config::Config;
use crate::cores::{banho, escolher_claro, paleta, tom, Sistema};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};

pub const ALTURA: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peca {
    Menu,
    App,
    Jogos,
    Rede,
    Mixer,
    Bateria,
    Relogio,
    /// Uma das áreas de trabalho, a partir da primeira.
    Area(u8),
    Cpu,
    Ram,
}
impl Peca {
    pub fn clicavel(self) -> bool {
        matches!(
            self,
            Peca::Menu | Peca::Jogos | Peca::Rede | Peca::Mixer | Peca::Relogio | Peca::Area(_) | Peca::Cpu | Peca::Ram
        )
    }
}

/// O que muda na barra de cima de um estilo para outro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Jeito {
    #[default]
    Comum,
    /// Produtividade: as áreas de trabalho, a janela no meio, o processador e a memória.
    Estado,
    /// Ubuntu: o relógio no meio.
    Centro,
    /// Minimal: sem fundo, direto no papel de parede.
    Limpa,
}
pub fn jeito(estilo: &str) -> Jeito {
    match estilo {
        "Produtividade" => Jeito::Estado,
        "Ubuntu" => Jeito::Centro,
        "Minimal" => Jeito::Limpa,
        _ => Jeito::Comum,
    }
}
/// A largura dos textos. `areas`: quantas áreas de trabalho existem.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Medidas {
    pub relogio: f32,
    pub bateria: Option<f32>,
    pub app: f32,
    pub uso: f32,
    pub areas: u8,
}
/// O lugar de cada peça numa barra desta largura.
/// Os retângulos vão de cima a baixo: encostar o mouse na borda da tela já acerta o botão.
pub fn dispor(j: Jeito, largura: f32, m: Medidas) -> Vec<(Peca, Rect)> {
    let mut x = largura - 6.0;
    let mut da_direita = |w: f32, folga: f32| {
        x -= folga + w;
        rect(x, 0.0, w, ALTURA)
    };
    let relogio = m.relogio + 16.0;
    let mut v = vec![match j {
        Jeito::Centro => (Peca::Relogio, rect((largura - relogio) / 2.0, 0.0, relogio, ALTURA)),
        _ => (Peca::Relogio, da_direita(relogio, 0.0)),
    }];
    if let Some(w) = m.bateria {
        v.push((Peca::Bateria, da_direita(18.0 + w, 4.0)));
        da_direita(0.0, 6.0);
    }
    v.push((Peca::Mixer, da_direita(30.0, 0.0)));
    v.push((Peca::Rede, da_direita(30.0, 0.0)));
    let mut fim = da_direita(30.0, 0.0);
    v.push((Peca::Jogos, fim));
    if j == Jeito::Estado {
        for p in [Peca::Ram, Peca::Cpu] {
            fim = da_direita(m.uso + 16.0, 0.0);
            v.push((p, fim));
        }
    }
    v.push((Peca::Menu, rect(6.0, 0.0, 30.0, ALTURA)));
    let mut inicio = 44.0;
    if j == Jeito::Estado && m.areas > 1 {
        for i in 0..m.areas.min(9) {
            v.push((Peca::Area(i), rect(inicio, 0.0, 26.0, ALTURA)));
            inicio += 26.0;
        }
        inicio += 8.0;
    }
    let ate = if j == Jeito::Centro { v[0].1.x } else { fim.x };
    let cabe = (ate - inicio - 12.0).max(0.0);
    let app = if j == Jeito::Estado {
        let w = (m.app + 4.0).min(420.0).min(cabe);
        rect(((largura - w) / 2.0).min(ate - 12.0 - w).max(inicio), 0.0, w, ALTURA)
    } else {
        rect(inicio, 0.0, cabe.min(360.0), ALTURA)
    };
    v.push((Peca::App, app));
    v
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoresDaBarra {
    pub claro: bool,
    pub fundo: Color,
    pub texto: Color,
    pub sobre: Color,
    pub apertado: Color,
    /// Sem fundo, uma sombra segura o texto em cima de qualquer papel de parede.
    pub sombra: bool,
}

/// Os estilos que têm a barra e a cor própria de cada um (`None`: segue o claro ou escuro do Windows).
fn cor_do_estilo(estilo: &str) -> Option<Option<Color>> {
    Some(match estilo {
        "Mac" => None,
        "Produtividade" => Some(rgb(0x11111B).alpha(0.95)),
        "Minimal" => None,
        "Ubuntu" => Some(rgb(0x1D1D1D).alpha(0.95)),
        _ => return None,
    })
}
pub fn tem_barra(estilo: &str) -> bool {
    cor_do_estilo(estilo).is_some()
}

/// `papel_claro`: a parte de cima do papel de parede, para a barra que não tem fundo.
pub fn cores_da_barra(c: &Config, s: Sistema, papel_claro: Option<bool>) -> CoresDaBarra {
    if jeito(&c.estilo_ativo) == Jeito::Limpa {
        let claro = papel_claro.unwrap_or_else(|| escolher_claro(c, s));
        let tinta = if claro { rgb(0x1C1C1E) } else { Color::WHITE };
        return CoresDaBarra {
            claro,
            fundo: Color::BLACK.alpha(0.0),
            texto: tinta,
            sobre: tinta.alpha(0.12),
            apertado: tinta.alpha(0.22),
            sombra: true,
        };
    }
    let da_paleta = paleta(c);
    let fixa = cor_do_estilo(&c.estilo_ativo).flatten();
    let (claro, fundo, texto) = match (da_paleta, fixa) {
        (Some(p), _) => (p.1, rgb(p.2).alpha(0.88), rgb(p.4)),
        (None, Some(cor)) => (false, cor, Color::WHITE),
        (None, None) if escolher_claro(c, s) => (true, rgb(0xF5F5F7).alpha(0.85), rgb(0x1C1C1E)),
        (None, None) => (false, rgb(0x161618).alpha(0.70), Color::WHITE),
    };
    let fundo = banho(c, s).map_or(fundo, |m| tom(m, claro).alpha(fundo.a));
    let tinta = if claro && da_paleta.is_none() { Color::BLACK } else { texto };
    CoresDaBarra {
        claro,
        fundo,
        texto,
        sobre: tinta.alpha(if claro { 0.08 } else { 0.15 }),
        apertado: tinta.alpha(if claro { 0.15 } else { 0.25 }),
        sombra: false,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn de(v: &[(Peca, Rect)], p: Peca) -> Rect {
        v.iter().find(|x| x.0 == p).unwrap().1
    }
    fn m(bateria: Option<f32>, areas: u8) -> Medidas {
        Medidas {
            relogio: 120.0,
            bateria,
            app: 180.0,
            uso: 60.0,
            areas,
        }
    }
    #[test]
    fn nada_se_sobrepoe() {
        for (j, areas) in [(Jeito::Comum, 1), (Jeito::Estado, 1), (Jeito::Estado, 4), (Jeito::Centro, 1), (Jeito::Limpa, 2)] {
            for bateria in [None, Some(28.0)] {
                for largura in [800.0, 1366.0, 1920.0, 3440.0] {
                    let mut v = dispor(j, largura, m(bateria, areas));
                    v.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                    assert_eq!(v[0].0, Peca::Menu);
                    assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x), "{j:?} {largura}: {v:?}");
                    assert!((largura - 10.0..=largura - 6.0).contains(&v.last().unwrap().1.right()));
                    assert_eq!(v.iter().any(|p| p.0 == Peca::Bateria), bateria.is_some());
                    assert_eq!(v.iter().any(|p| p.0 == Peca::Area(0)), j == Jeito::Estado && areas > 1);
                }
            }
        }
        let relogio = de(&dispor(Jeito::Centro, 1920.0, m(None, 1)), Peca::Relogio);
        assert_eq!(relogio.x + relogio.w / 2.0, 960.0);
    }
    #[test]
    fn nome_do_app_tem_limite() {
        assert_eq!(de(&dispor(Jeito::Comum, 1920.0, m(None, 1)), Peca::App).w, 360.0);
        assert_eq!(de(&dispor(Jeito::Comum, 200.0, m(None, 1)), Peca::App).w, 0.0);
    }
    #[test]
    fn cores_por_estilo_e_paleta() {
        let s = Sistema {
            claro: true,
            destaque: None,
            transparencia: true,
            musica: None,
        };
        let mut c = Config {
            estilo_ativo: "Mac".into(),
            ..Default::default()
        };
        assert!(cores_da_barra(&c, s, None).claro);
        c.estilo_ativo = "Minimal".into();
        assert!(!cores_da_barra(&c, s, Some(false)).claro && cores_da_barra(&c, s, None).sombra);
        c.estilo_ativo = "Ubuntu".into();
        assert_eq!(cores_da_barra(&c, s, None).fundo.a, 0.95);
        c.paleta_ativa = "nord".into();
        assert_eq!(cores_da_barra(&c, s, None).texto, rgb(0xECEFF4), "a paleta vale mais que a cor do estilo");
        assert!(tem_barra("Ubuntu") && !tem_barra("Padrao") && !tem_barra("Sete"));
    }
}
