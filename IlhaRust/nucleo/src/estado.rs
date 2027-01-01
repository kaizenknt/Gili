//! O que a ilha mostra agora. Uma função só, a partir do que está acontecendo.
use crate::config::Config;
use smooth_shapes::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aviso {
    Volume,
    Bateria,
    TimerFim,
    /// A área de trabalho foi organizada.
    Organizou,
    /// Um programa mandou um aviso.
    Notificacao,
    /// O mesmo, com um botão de responder.
    Mensagem,
    /// Está na hora de um alarme.
    Alarme,
    /// Chegou um código de uso único, com um botão de copiar.
    Codigo,
    /// O foco acabou: o resumo do que esperou.
    Foco,
    /// Um programa parou de responder.
    Travou,
    /// Caps Lock ou Num Lock mudou.
    Tecla,
    /// O PC desliga em menos de um minuto.
    Acabando,
}
impl Aviso {
    /// Espera a pessoa: com o mouse em cima, não some.
    pub fn de_programa(self) -> bool {
        matches!(
            self,
            Aviso::Notificacao | Aviso::Mensagem | Aviso::Alarme | Aviso::Codigo | Aviso::Travou | Aviso::Acabando
        )
    }
}

/// O que está acontecendo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Situacao {
    pub midia: bool,
    pub tocando: bool,
    pub timer: bool,
    /// Dá para saber em que ponto da música está.
    pub tempo: bool,
    /// A música tem letra.
    pub letra: bool,
    /// A gaveta está aberta, com tantos itens à mostra.
    pub gaveta: Option<u8>,
    /// Um arquivo está sendo arrastado por cima da ilha.
    pub soltando: bool,
    /// Uma captura de tela acabou de ser feita.
    pub captura: bool,
    /// E é uma imagem, que dá para anotar.
    pub anotar: bool,
    pub mic: bool,
    pub camera: bool,
    /// O mouse está em cima (já descontada a espera).
    pub mouse: bool,
    pub tela_cheia: bool,
    /// Uma janela ocupa o lugar da ilha.
    pub coberta: bool,
    /// Coberta, mas o mouse encostou no topo da tela.
    pub espiando: bool,
    pub aviso: Option<Aviso>,
    /// Um painel cresceu a partir da ilha e está no lugar dela.
    pub painel: bool,
    /// Programas escolhidos para aparecer na ilha: quantos, e a largura deles nela fechada.
    pub apps: u8,
    pub largura_apps: u16,
}
/// Quanto um programa ocupa na ilha fechada, conforme as porcentagens que ele mostra.
pub fn largura_do_app(cargas: usize) -> u16 {
    26 + 34 * cargas as u16
}
/// Quantos programas cabem na ilha.
pub const APPS_NA_ILHA: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vista {
    Escondida,
    Compacta {
        tocando: bool,
        timer: bool,
        mic: bool,
        camera: bool,
        apps: u16,
        /// Com a linha da música que está sendo cantada.
        letra: bool,
    },
    Midia {
        timer: bool,
        tempo: bool,
        letra: bool,
        /// Um programa usa o microfone: há um botão de silenciar.
        mic: bool,
    },
    /// Um programa usa o microfone e não há música.
    Chamada,
    Captura {
        anotar: bool,
    },
    /// O que foi copiado e guardado.
    Gaveta {
        itens: u8,
    },
    Soltar,
    Timer,
    /// Com tantos programas embaixo.
    Relogio {
        apps: u8,
    },
    Desempenho,
    Aviso(Aviso),
}

pub fn vista(c: &Config, s: Situacao) -> Vista {
    if !c.ativada || s.painel {
        return Vista::Escondida;
    }
    if let Some(a) = s.aviso {
        return Vista::Aviso(a); // aparece até em tela cheia
    }
    if s.soltando {
        return Vista::Soltar;
    }
    if let Some(itens) = s.gaveta {
        return Vista::Gaveta { itens };
    }
    if s.captura && !s.tela_cheia {
        return Vista::Captura { anotar: s.anotar }; // também por cima de uma janela: some sozinha logo
    }
    if s.tela_cheia || (s.coberta && !s.espiando) {
        return Vista::Escondida;
    }
    let midia = c.mostrar_midia && s.midia;
    if s.mouse && c.expandir_ao_passar_mouse {
        return if midia {
            Vista::Midia {
                timer: s.timer,
                tempo: s.tempo,
                letra: s.letra && s.tempo && c.letra_da_musica != "Nao",
                mic: c.mostrar_mic_camera && s.mic,
            }
        } else if s.timer {
            Vista::Timer
        } else if c.estilo_ativo == "Gamer" {
            Vista::Desempenho
        } else if c.mostrar_mic_camera && s.mic {
            Vista::Chamada
        } else {
            Vista::Relogio { apps: s.apps }
        };
    }
    Vista::Compacta {
        tocando: midia && s.tocando,
        timer: s.timer,
        mic: c.mostrar_mic_camera && s.mic,
        camera: c.mostrar_mic_camera && s.camera,
        apps: s.largura_apps,
        letra: midia && s.tocando && !s.timer && s.letra && c.letra_da_musica == "Sempre",
    }
}
/// O que as linhas da música acrescentam à altura da ilha aberta.
pub const LETRA: f32 = 48.0;

impl Vista {
    /// Largura, altura e raio dos cantos.
    pub fn tamanho(self) -> (f32, f32, f32) {
        match self {
            Vista::Escondida => (120.0, 34.0, 17.0),
            Vista::Compacta { letra: true, apps, .. } => (380.0 + (apps as f32).min(120.0), 34.0, 17.0),
            Vista::Compacta { tocando, timer, apps, .. } if tocando || timer => (210.0 + apps as f32, 34.0, 17.0),
            Vista::Compacta { mic, camera, apps, .. } if apps > 0 => {
                let pontos = if mic || camera { 34.0 } else { 0.0 };
                ((apps as f32 + 16.0 + pontos).max(120.0), 34.0, 17.0)
            }
            Vista::Compacta { mic, camera, .. } if mic || camera => (140.0, 34.0, 17.0),
            Vista::Compacta { .. } => (120.0, 34.0, 17.0),
            Vista::Midia { tempo: true, letra, .. } => (380.0, 176.0 + if letra { LETRA } else { 0.0 }, 30.0),
            Vista::Midia { .. } => (380.0, 150.0, 30.0),
            Vista::Captura { .. } => (380.0, 108.0, 28.0),
            Vista::Gaveta { itens } => (380.0, 58.0 + itens.max(1) as f32 * 44.0, 28.0),
            Vista::Soltar => (530.0, 100.0, 28.0),
            Vista::Timer => (340.0, 100.0, 30.0),
            Vista::Chamada => (320.0, 84.0, 28.0),
            Vista::Relogio { apps: 0 } => (300.0, 96.0, 30.0),
            Vista::Relogio { apps } => (300.0, 96.0 + apps as f32 * 32.0 + 6.0, 30.0),
            Vista::Desempenho => (380.0, 96.0, 30.0),
            Vista::Aviso(Aviso::Notificacao) => (380.0, 78.0, 26.0),
            Vista::Aviso(Aviso::Mensagem) => (380.0, 114.0, 26.0),
            Vista::Aviso(Aviso::Alarme) => (400.0, 52.0, 26.0),
            Vista::Aviso(Aviso::Travou) => (400.0, 68.0, 26.0),
            Vista::Aviso(Aviso::Acabando) => (330.0, 52.0, 26.0),
            Vista::Aviso(Aviso::Codigo) => (360.0, 68.0, 26.0),
            Vista::Aviso(Aviso::Foco) => (360.0, 64.0, 26.0),
            Vista::Aviso(Aviso::Tecla) => (224.0, 40.0, 20.0),
            Vista::Aviso(_) => (320.0, 44.0, 22.0),
        }
    }
    pub fn expandida(self) -> bool {
        matches!(
            self,
            Vista::Midia { .. }
                | Vista::Captura { .. }
                | Vista::Gaveta { .. }
                | Vista::Soltar
                | Vista::Timer
                | Vista::Relogio { .. }
                | Vista::Desempenho
                | Vista::Chamada
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Anterior,
    TocarPausar,
    Proxima,
    Mixer,
    MaisUmMinuto,
    CancelarTimer,
    /// Ir para um ponto da música.
    Progresso,
    /// A capa: as cores dela em tudo, ou de volta ao normal.
    Capa,
    AbrirCaptura,
    AnotarCaptura,
    PastaDaCaptura,
    ExcluirCaptura,
    AbrirGaveta,
    LimparGaveta,
    Item(u8),
    TirarItem(u8),
    /// O QR code de um endereço copiado. Nos outros itens é como clicar na linha.
    Qr(u8),
    /// Ir para o programa que mandou o aviso.
    AbrirNotificacao,
    /// Escrever uma resposta ao programa que mandou o aviso.
    Responder,
    PararAlarme,
    /// Silenciar ou abrir o microfone.
    Microfone,
    CopiarCodigo,
    FecharTravado,
    EsperarTravado,
    /// Não desligar mais o PC.
    NaoAcabar,
    /// Tocar de novo daqui a cinco minutos.
    AdiarAlarme,
    /// O painel com o céu, o brilho, o som e as redes.
    Painel,
    /// Clicar no ícone de um programa.
    App(u8),
}

/// Da ilha aberta com a música: onde começa a faixa do andamento, e a altura dela, com folga para a bolinha.
pub const ANDAMENTO: (f32, f32) = (84.0, 24.0);
/// Onde dá para clicar, em unidades da própria ilha.
pub fn botoes(v: Vista) -> Vec<(Rect, Acao)> {
    let (w, h, _) = v.tamanho();
    match v {
        Vista::Midia { tempo, letra, mic, .. } => {
            let y = h - 12.0 - 38.0 - if letra { LETRA } else { 0.0 };
            let mut b = vec![
                (rect(w / 2.0 - 20.0 - 14.0 - 36.0, y + 1.0, 36.0, 36.0), Acao::Anterior),
                (rect(w / 2.0 - 19.0, y, 38.0, 38.0), Acao::TocarPausar),
                (rect(w / 2.0 + 20.0 + 14.0, y + 1.0, 36.0, 36.0), Acao::Proxima),
                (rect(w - 16.0 - 34.0, y + 2.0, 34.0, 34.0), Acao::Mixer),
                (rect(16.0, y + 2.0, 34.0, 34.0), Acao::AbrirGaveta),
                (rect(92.0, 14.0, w - 110.0, 62.0), Acao::Painel),
                (rect(18.0, 16.0, 60.0, 60.0), Acao::Capa),
            ];
            if mic {
                b.push((rect(w - 16.0 - 34.0 - 38.0, y + 2.0, 34.0, 34.0), Acao::Microfone));
            }
            if tempo {
                // Mais alta que o risco, para ser fácil de acertar
                b.push((rect(60.0, 87.0, w - 120.0, 18.0), Acao::Progresso));
            }
            b
        }
        Vista::Captura { anotar } => {
            let n = if anotar { 3 } else { 2 };
            let c = rect(170.0, h - 14.0 - 30.0, 194.0, 30.0).columns(n, 6.0);
            let mut b = vec![(miniatura(), Acao::AbrirCaptura)];
            b.extend(anotar.then(|| (c[0], Acao::AnotarCaptura)));
            b.extend([(c[n - 2], Acao::PastaDaCaptura), (c[n - 1], Acao::ExcluirCaptura)]);
            b
        }
        Vista::Relogio { apps } => {
            let mut b = vec![
                (rect(w - 16.0 - 34.0, 31.0, 34.0, 34.0), Acao::Mixer),
                (rect(w - 16.0 - 72.0, 31.0, 34.0, 34.0), Acao::AbrirGaveta),
                (rect(10.0, 10.0, 128.0, 74.0), Acao::Painel),
            ];
            b.extend((0..apps).map(|i| (linha_do_app(i), Acao::App(i))));
            b
        }
        Vista::Gaveta { itens } => {
            let mut b = vec![(rect(w - 14.0 - 66.0, 11.0, 66.0, 26.0), Acao::LimparGaveta)];
            for i in 0..itens {
                // O "x" fica dentro da linha e vem antes dela, para ganhar o clique
                let l = linha_da_gaveta(i);
                b.push((rect(l.right() - 34.0, l.y + 6.0, 28.0, 28.0), Acao::TirarItem(i)));
                b.push((rect(l.x, l.y, 40.0, l.h), Acao::Qr(i)));
                b.push((l, Acao::Item(i)));
            }
            b
        }
        Vista::Timer => vec![
            (rect(w - 18.0 - 82.0 - 8.0 - 68.0, h / 2.0 - 16.0, 68.0, 32.0), Acao::MaisUmMinuto),
            (rect(w - 18.0 - 82.0, h / 2.0 - 16.0, 82.0, 32.0), Acao::CancelarTimer),
            (rect(10.0, 10.0, 150.0, h - 20.0), Acao::Painel),
        ],
        Vista::Compacta { .. } | Vista::Desempenho => vec![(rect(0.0, 0.0, w, h), Acao::Painel)],
        Vista::Aviso(Aviso::Notificacao) => vec![(rect(0.0, 0.0, w, h), Acao::AbrirNotificacao)],
        Vista::Aviso(Aviso::Mensagem) => vec![
            (rect(0.0, 0.0, w, 74.0), Acao::AbrirNotificacao),
            (rect(w - 16.0 - 112.0, h - 12.0 - 28.0, 112.0, 28.0), Acao::Responder),
        ],
        Vista::Chamada => vec![
            (rect(w - 18.0 - 48.0, h / 2.0 - 24.0, 48.0, 48.0), Acao::Microfone),
            (rect(10.0, 10.0, w - 90.0, h - 20.0), Acao::Painel),
        ],
        Vista::Aviso(Aviso::Codigo) => vec![(rect(w - 14.0 - 88.0, h / 2.0 - 17.0, 88.0, 34.0), Acao::CopiarCodigo)],
        Vista::Aviso(Aviso::Travou) => vec![
            (rect(w - 14.0 - 74.0, h / 2.0 - 16.0, 74.0, 32.0), Acao::FecharTravado),
            (rect(w - 14.0 - 74.0 - 8.0 - 74.0, h / 2.0 - 16.0, 74.0, 32.0), Acao::EsperarTravado),
        ],
        Vista::Aviso(Aviso::Acabando) => vec![(rect(w - 12.0 - 84.0, 11.0, 84.0, 30.0), Acao::NaoAcabar)],
        Vista::Aviso(Aviso::Alarme) => vec![
            (rect(w - 12.0 - 68.0, 11.0, 68.0, 30.0), Acao::PararAlarme),
            (rect(w - 12.0 - 68.0 - 8.0 - 74.0, 11.0, 74.0, 30.0), Acao::AdiarAlarme),
        ],
        Vista::Aviso(Aviso::Volume) => vec![(rect(0.0, 0.0, w, h), Acao::Mixer)],
        _ => vec![],
    }
}

/// O que fazer com um arquivo solto na ilha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zona {
    #[default]
    Guardar,
    Converter,
    Celular,
    Quem,
    Papel,
}
pub const ZONAS: [(Zona, char, &str); 5] = [
    (Zona::Guardar, '\u{E8B7}', "Guardar"),
    (Zona::Converter, '\u{E8AB}', "Converter"),
    (Zona::Celular, '\u{E8EA}', "Celular"),
    (Zona::Papel, '\u{E91B}', "Fundo"),
    (Zona::Quem, '\u{E721}', "Quem usa"),
];
/// O cartão de cada uma.
pub fn cartao_da_zona(i: usize) -> Rect {
    let w = (Vista::Soltar.tamanho().0 - 20.0 - 32.0) / 5.0;
    rect(10.0 + i as f32 * (w + 8.0), 10.0, w, 80.0)
}
/// `x`: a distância até o meio da ilha.
pub fn zona(x: f32) -> Zona {
    let w = Vista::Soltar.tamanho().0;
    ZONAS[((x / w + 0.5) * 5.0).clamp(0.0, 4.0) as usize].0
}

pub fn linha_do_app(i: u8) -> Rect {
    rect(10.0, 90.0 + i as f32 * 32.0, 280.0, 30.0)
}
pub fn linha_da_gaveta(i: u8) -> Rect {
    rect(10.0, 46.0 + i as f32 * 44.0, 360.0, 40.0)
}
/// A imagem da captura, que também se arrasta para outro programa.
pub fn miniatura() -> Rect {
    rect(14.0, 14.0, 142.0, 80.0)
}

/// Retângulo em pixels da tela: esquerda, topo, direita, base.
pub type Area = (i32, i32, i32, i32);

pub fn cobre_tudo(janela: Area, monitor: Area) -> bool {
    janela.0 <= monitor.0 && janela.1 <= monitor.1 && janela.2 >= monitor.2 && janela.3 >= monitor.3
}

/// Ela ocupa um pedaço de verdade do monitor? Uma maximizada no monitor do lado passa uns pixels para este.
pub fn esta_no_monitor(j: Area, m: Area) -> bool {
    let lado = |a: i32, b: i32| (b - a).max(0) as i64;
    let junto = lado(j.0.max(m.0), j.2.min(m.2)) * lado(j.1.max(m.1), j.3.min(m.3));
    junto * 20 >= lado(m.0, m.2) * lado(m.1, m.3)
}
/// A janela passa por onde a ilha fica? `topo` e `escala` são da ilha.
pub fn cobre_a_ilha(j: Area, m: Area, topo: f32, escala: f32) -> bool {
    let meio = (m.0 + m.2) / 2;
    let y = m.1 + ((topo + 14.0) * escala) as i32;
    let folga = (60.0 * escala) as i32;
    j.1 <= y && j.3 > y && j.0 < meio - folga && j.2 > meio + folga
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn janela_no_monitor() {
        let m = (0, 0, 1920, 1080);
        assert!(esta_no_monitor((0, 0, 1920, 1080), m) && esta_no_monitor((500, 300, 1100, 800), m));
        assert!(!esta_no_monitor((-1928, -8, 8, 1088), m), "maximizada no outro monitor");
        assert!(!esta_no_monitor((-1920, 0, 0, 1080), m));
    }
    fn v(f: impl FnOnce(&mut Config, &mut Situacao)) -> Vista {
        let (mut c, mut s) = (Config::default(), Situacao::default());
        f(&mut c, &mut s);
        vista(&c, s)
    }
    #[test]
    fn aviso_aparece_ate_em_tela_cheia() {
        assert_eq!(
            v(|_, s| {
                s.tela_cheia = true;
                s.aviso = Some(Aviso::Volume)
            }),
            Vista::Aviso(Aviso::Volume)
        );
        assert_eq!(v(|_, s| s.tela_cheia = true), Vista::Escondida);
    }
    #[test]
    fn gaveta_aberta_vale_mesmo_com_janela_na_frente() {
        let g = v(|_, s| (s.gaveta, s.coberta) = (Some(3), true));
        assert_eq!(g, Vista::Gaveta { itens: 3 });
        let (w, h, _) = g.tamanho();
        assert!(botoes(g).iter().all(|b| b.0.x >= 0.0 && b.0.right() <= w && b.0.bottom() <= h));
        assert_eq!(v(|_, s| (s.gaveta, s.soltando) = (Some(3), true)), Vista::Soltar);
    }
    #[test]
    fn captura_nao_atrapalha_jogo_nem_aviso() {
        assert_eq!(v(|_, s| (s.captura, s.coberta) = (true, true)), Vista::Captura { anotar: false });
        assert_eq!(v(|_, s| (s.captura, s.tela_cheia) = (true, true)), Vista::Escondida);
        assert_eq!(v(|_, s| (s.captura, s.aviso) = (true, Some(Aviso::Volume))), Vista::Aviso(Aviso::Volume));
    }
    #[test]
    fn sai_da_frente_e_volta_quando_o_mouse_encosta() {
        assert_eq!(v(|_, s| s.coberta = true), Vista::Escondida);
        assert_ne!(
            v(|_, s| {
                s.coberta = true;
                s.espiando = true
            }),
            Vista::Escondida
        );
    }
    #[test]
    fn desligada_nao_mostra_nem_aviso() {
        assert_eq!(
            v(|c, s| {
                c.ativada = false;
                s.aviso = Some(Aviso::Volume)
            }),
            Vista::Escondida
        );
    }
    #[test]
    fn o_que_abre_com_o_mouse() {
        assert_eq!(v(|_, s| s.mouse = true), Vista::Relogio { apps: 0 });
        assert_eq!(
            v(|_, s| {
                s.mouse = true;
                s.timer = true
            }),
            Vista::Timer
        );
        assert_eq!(
            v(|_, s| {
                s.mouse = true;
                s.timer = true;
                s.midia = true
            }),
            Vista::Midia {
                timer: true,
                tempo: false,
                letra: false,
                mic: false
            }
        );
        assert_eq!(
            v(|c, s| {
                s.mouse = true;
                c.estilo_ativo = "Gamer".into()
            }),
            Vista::Desempenho
        );
        assert!(!v(|c, s| {
            s.mouse = true;
            c.expandir_ao_passar_mouse = false
        })
        .expandida());
    }
    #[test]
    fn letra_da_musica() {
        let com = |opcao: &str, mouse, tocando| {
            v(|c, s| {
                c.letra_da_musica = opcao.into();
                (s.midia, s.tempo, s.letra, s.mouse, s.tocando) = (true, true, true, mouse, tocando);
            })
            .tamanho()
        };
        assert_eq!(
            (com("Sempre", false, true).0, com("Aberta", false, true).0, com("Sempre", false, false).0),
            (380.0, 210.0, 120.0)
        );
        assert_eq!((com("Aberta", true, true).1, com("Nao", true, true).1), (176.0 + LETRA, 176.0));
    }
    #[test]
    fn musica_pausada_nao_alarga() {
        assert_eq!(v(|_, s| s.midia = true).tamanho().0, 120.0);
        assert_eq!(
            v(|_, s| {
                s.midia = true;
                s.tocando = true
            })
            .tamanho()
            .0,
            210.0
        );
        assert_eq!(
            v(|c, s| {
                s.midia = true;
                s.tocando = true;
                c.mostrar_midia = false
            })
            .tamanho()
            .0,
            120.0
        );
    }
    #[test]
    fn botoes_cabem_e_nao_se_sobrepoem() {
        for x in [
            Vista::Midia {
                timer: false,
                tempo: false,
                letra: false,
                mic: false,
            },
            Vista::Midia {
                timer: true,
                tempo: true,
                letra: false,
                mic: false,
            },
            Vista::Midia {
                timer: false,
                tempo: true,
                letra: true,
                mic: false,
            },
            Vista::Midia {
                timer: true,
                tempo: true,
                letra: true,
                mic: true,
            },
            Vista::Midia {
                timer: false,
                tempo: false,
                letra: false,
                mic: true,
            },
            Vista::Chamada,
            Vista::Aviso(Aviso::Codigo),
            Vista::Aviso(Aviso::Mensagem),
            Vista::Aviso(Aviso::Alarme),
            Vista::Aviso(Aviso::Travou),
            Vista::Aviso(Aviso::Acabando),
            Vista::Captura { anotar: false },
            Vista::Captura { anotar: true },
            Vista::Timer,
            Vista::Relogio { apps: 0 },
            Vista::Relogio { apps: 3 },
            Vista::Desempenho,
        ] {
            let (w, h, _) = x.tamanho();
            let b = botoes(x);
            for (i, (r, _)) in b.iter().enumerate() {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h, "{x:?}");
                for (o, _) in &b[i + 1..] {
                    assert!(r.right() <= o.x || o.right() <= r.x || r.bottom() <= o.y || o.bottom() <= r.y, "{x:?}");
                }
            }
        }
    }
    #[test]
    fn cada_cartao_na_sua_zona() {
        let w = Vista::Soltar.tamanho().0;
        for (i, z) in ZONAS.iter().enumerate() {
            let r = cartao_da_zona(i);
            assert!(r.right() <= w);
            assert_eq!((zona(r.x + 1.0 - w / 2.0), zona(r.right() - 1.0 - w / 2.0)), (z.0, z.0));
        }
        assert_eq!((zona(-9000.0), zona(9000.0)), (Zona::Guardar, Zona::Quem));
    }
    #[test]
    fn janelas() {
        let m = (0, 0, 1366, 768);
        assert!(cobre_tudo((0, 0, 1366, 768), m) && !cobre_tudo((0, 0, 1366, 728), m));
        assert!(cobre_a_ilha((-8, -8, 1374, 736), m, 6.0, 1.0));
        assert!(!cobre_a_ilha((100, 100, 1200, 700), m, 6.0, 1.0));
        assert!(!cobre_a_ilha((700, 0, 1366, 700), m, 6.0, 1.0), "encaixada na metade direita não passa por baixo");
    }
}
