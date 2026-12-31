//! O que vale em cada jogo: as configurações gerais ou um perfil próprio. E a conta do FPS.
use crate::config::Config;
use serde::{Deserialize, Serialize};

/// Onde o medidor aparece, como fica no arquivo e como se lê no botão.
pub const LUGARES: [(&str, &str); 4] = [("Nenhum", "Não"), ("Esquerda", "Esquerda"), ("Ilha", "No meio"), ("Direita", "Direita")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Perfil {
    pub nome: String,
    pub caminho: String,
    /// Sem isto, valem as configurações gerais.
    pub proprio: bool,
    pub alto: bool,
    pub prioridade: bool,
    pub medidor: String,
}
/// O que ligar enquanto o jogo está na frente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ajustes {
    pub alto: bool,
    pub prioridade: bool,
    pub medidor: String,
}
/// Os jogos já vistos, o mais recente primeiro.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Jogos(pub Vec<Perfil>);

const MAIS: usize = 40;

fn gerais(c: &Config) -> Ajustes {
    Ajustes {
        alto: c.modo_jogo_auto,
        prioridade: false,
        medidor: c.medidor_jogo.clone(),
    }
}
impl Jogos {
    pub fn ler(json: &str) -> Jogos {
        serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default()
    }
    pub fn gravar(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    fn posicao(&self, caminho: &str) -> Option<usize> {
        self.0.iter().position(|p| crate::dock::igual(&p.caminho, caminho))
    }
    /// Um jogo abriu: passa para o começo da lista. Devolve se ela mudou.
    pub fn viu(&mut self, nome: &str, caminho: &str) -> bool {
        match self.posicao(caminho) {
            Some(0) => return false,
            Some(i) => self.0[..=i].rotate_right(1),
            None => {
                let novo = Perfil {
                    nome: nome.into(),
                    caminho: caminho.into(),
                    ..Default::default()
                };
                self.0.insert(0, novo);
                // Quem tem perfil próprio não é esquecido
                if self.0.len() > MAIS {
                    if let Some(i) = self.0.iter().rposition(|p| !p.proprio) {
                        self.0.remove(i);
                    }
                }
            }
        }
        true
    }
    pub fn ajustes(&self, caminho: &str, c: &Config) -> Ajustes {
        match self.posicao(caminho).map(|i| &self.0[i]).filter(|p| p.proprio) {
            Some(p) => Ajustes {
                alto: p.alto,
                prioridade: p.prioridade,
                medidor: p.medidor.clone(),
            },
            None => gerais(c),
        }
    }
    /// Liga o perfil próprio, que começa igual às gerais, ou volta a elas.
    pub fn alternar(&mut self, i: usize, c: &Config) {
        let Some(p) = self.0.get_mut(i) else { return };
        p.proprio = !p.proprio;
        if p.proprio {
            let g = gerais(c);
            (p.alto, p.prioridade, p.medidor) = (g.alto, g.prioridade, g.medidor);
        }
    }
}

/// Navegadores, tocadores e o próprio Windows também cobrem a tela, mas não são jogos.
/// Uma janela que ocupa o monitor inteiro é só um programa maximizado, e não um jogo ou vídeo?
/// `moldura`: ela tem borda de redimensionar, que a tela cheia de verdade não tem. `na_lista`: está na lista de jogos do
/// Windows, em que também entram programas comuns, como o Discord.
pub fn so_maximizada(caminho: &str, moldura: bool, na_lista: bool) -> bool {
    use crate::organizar::{genero, INTERNET, JOGOS, MIDIA};
    if em_pasta_de_jogos(caminho) {
        return false;
    }
    let arquivo = caminho.rsplit('\\').next().unwrap_or_default();
    match genero(arquivo.rsplit_once('.').map_or(arquivo, |a| a.0)) {
        Some(JOGOS) => false,
        Some(INTERNET | MIDIA) => moldura, // sem moldura, é um vídeo em tela cheia
        Some(_) => true,                   // alguns maximizam sem usar a moldura do Windows
        None => moldura && !na_lista,
    }
}
/// Fica numa pasta de jogos? Serve para os que rodam numa janela maximizada comum.
pub fn em_pasta_de_jogos(caminho: &str) -> bool {
    const PASTAS: [&str; 7] = [
        r"\steamapps\common\",
        r"\riot games\",
        r"\epic games\",
        r"\xboxgames\",
        r"\gog games\",
        r"\ubisoft game launcher\games\",
        r"\ea games\",
    ];
    const LOJAS: [&str; 6] = [
        "riot client",
        "leagueclient",
        r"\epic games\launcher\",
        "wallpaper_engine",
        "crashhandler",
        "crashreport",
    ];
    let c = caminho.to_lowercase();
    e_jogo(caminho) && PASTAS.iter().any(|p| c.contains(p)) && !LOJAS.iter().any(|p| c.contains(p))
}
pub fn e_jogo(caminho: &str) -> bool {
    const FORA: [&str; 29] = [
        "snippingtool",
        "screenclippinghost",
        "screensketch",
        "chrome",
        "msedge",
        "firefox",
        "opera",
        "brave",
        "vivaldi",
        "iexplore",
        "explorer",
        "vlc",
        "mpc-hc64",
        "mpc-be64",
        "mpv",
        "potplayermini64",
        "wmplayer",
        "microsoft.media.player",
        "applicationframehost",
        "powerpnt",
        "netflix",
        "spotify",
        "obs64",
        "mstsc",
        "vmconnect",
        "photos",
        "lockapp",
        "shellexperiencehost",
        "code",
    ];
    let nome = caminho.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
    let nome = nome.strip_suffix(".exe").unwrap_or(&nome);
    !nome.is_empty() && !FORA.contains(&nome)
}

/// Quadros por segundo no último segundo. Os tempos vêm em ordem, em unidades de 100 nanossegundos.
pub fn fps(tempos: &[i64]) -> Option<f32> {
    let fim = *tempos.last()?;
    let comeco = tempos.partition_point(|t| *t < fim - 10_000_000);
    let janela = &tempos[comeco..];
    let durou = (fim - janela[0]) as f32 / 10_000_000.0;
    (janela.len() >= 3 && durou > 0.05).then(|| (janela.len() - 1) as f32 / durou)
}
/// As partes do medidor que se sabe agora.
pub fn medidor(fps: Option<f32>, gpu: Option<f32>, graus: Option<f32>, cpu: Option<f32>) -> Vec<(&'static str, String)> {
    let mut l = vec![];
    if let Some(v) = fps {
        l.push(("FPS", format!("{v:.0}")));
    }
    match (gpu, graus) {
        (Some(g), Some(t)) => l.push(("GPU", format!("{g:.0}%  {t:.0}°"))),
        (Some(g), None) => l.push(("GPU", format!("{g:.0}%"))),
        (None, Some(t)) => l.push(("GPU", format!("{t:.0}°"))),
        _ => {}
    }
    if let Some(v) = cpu {
        l.push(("CPU", format!("{v:.0}%")));
    }
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn conta_os_quadros() {
        let a: Vec<i64> = (0..600).map(|i| i * 10_000_000 / 144).collect();
        assert!((fps(&a).unwrap() - 144.0).abs() < 1.0);
        // Travou de 144 para 30: vale o último segundo, não a média de tudo
        let mut b = a.clone();
        b.extend((1..=40).map(|i| a[599] + i * 10_000_000 / 30));
        assert!((fps(&b).unwrap() - 30.0).abs() < 1.0);
        assert_eq!((fps(&[]), fps(&[5]), fps(&[5, 5, 5])), (None, None, None));
    }
    #[test]
    fn perfis() {
        let c = Config {
            modo_jogo_auto: true,
            medidor_jogo: "Direita".into(),
            ..Default::default()
        };
        let mut j = Jogos::default();
        assert!(j.viu("A", r"C:\a.exe") && j.viu("B", r"C:\b.exe") && !j.viu("B", r"c:\B.exe"));
        assert_eq!(j.ajustes(r"C:\a.exe", &c), gerais(&c));
        j.alternar(1, &c);
        j.0[1].alto = false;
        assert!(!j.ajustes(r"C:\a.exe", &c).alto && j.ajustes(r"C:\b.exe", &c).alto);
        assert!(j.viu("A", r"C:\a.exe"));
        assert_eq!((j.0[0].nome.as_str(), j.0.len()), ("A", 2));
        assert_eq!(Jogos::ler(&j.gravar()), j);
        for i in 0..60 {
            j.viu("x", &format!("C:\\{i}.exe"));
        }
        assert!(j.0.len() <= MAIS && j.0.iter().any(|p| p.nome == "A"), "o que tem perfil fica");
        assert_eq!(Jogos::ler("{pela met"), Jogos::default());
    }
    #[test]
    fn video_nao_e_jogo() {
        assert!(e_jogo(r"C:\Jogos\cs2.exe") && !e_jogo(r"C:\Program Files\Google\Chrome\chrome.exe") && !e_jogo(""));
    }
    #[test]
    fn mostra_so_o_que_sabe() {
        assert!(medidor(None, None, None, None).is_empty());
        assert_eq!(
            medidor(Some(143.7), Some(97.0), Some(66.0), None),
            [("FPS", "144".to_string()), ("GPU", "97%  66°".to_string())]
        );
    }
    #[test]
    fn pastas_de_jogos() {
        assert!(em_pasta_de_jogos(r"C:\Riot Games\League of Legends\Game\League of Legends.exe"));
        assert!(em_pasta_de_jogos(r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe"));
        assert!(!em_pasta_de_jogos(r"C:\Riot Games\League of Legends\LeagueClientUx.exe"));
        assert!(!em_pasta_de_jogos(r"C:\Riot Games\Riot Client\RiotClientServices.exe"));
        assert!(!em_pasta_de_jogos(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
    }
    #[test]
    fn maximizada_ou_tela_cheia() {
        let (discord, chrome) = (r"C:\x\Discord\app-1.0\Discord.exe", r"C:\x\chrome.exe");
        assert!(so_maximizada(discord, false, true) && so_maximizada(r"C:\x\claude.exe", false, true));
        assert!(so_maximizada(chrome, true, false) && !so_maximizada(chrome, false, false), "vídeo em tela cheia");
        assert!(!so_maximizada(r"C:\Riot Games\League of Legends\Game\League of Legends.exe", true, false));
        assert!(!so_maximizada(r"D:\doom\uzdoom.exe", true, true) && !so_maximizada(r"D:\doom\uzdoom.exe", false, false));
        assert!(so_maximizada(r"C:\x\programa.exe", true, false));
    }
}
