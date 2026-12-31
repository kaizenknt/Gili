//! Organizar a área de trabalho: em que pasta cada coisa vai, e como lembrar disso para desfazer.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const JOGOS: &str = "Jogos";
pub const INTERNET: &str = "Internet";
pub const CONVERSAS: &str = "Conversas";
pub const MIDIA: &str = "Música e vídeo";
pub const CRIACAO: &str = "Criação";
pub const TRABALHO: &str = "Trabalho e estudo";
pub const PROGRAMACAO: &str = "Programação";
pub const SISTEMA: &str = "Sistema";
pub const PROGRAMAS: &str = "Programas";
pub const INSTALADORES: &str = "Instaladores";

/// O que se conhece de cada gênero. Uma palavra curta tem de aparecer inteira: "word" não vale em "password".
const GENEROS: [(&str, &[&str]); 8] = [
    (
        JOGOS,
        &[
            "steam",
            "epic games",
            "riot",
            "league of legends",
            "valorant",
            "battle.net",
            "ubisoft connect",
            "ea app",
            "ea desktop",
            "gog galaxy",
            "xbox",
            "minecraft",
            "tlauncher",
            "curseforge",
            "roblox",
            "fortnite",
            "counter-strike",
            "cs2",
            "dota",
            "gta",
            "fivem",
            "rockstar games",
            "overwatch",
            "genshin",
            "osu",
            "retroarch",
            "pcsx2",
            "rpcs3",
            "dolphin emulator",
            "playnite",
            "geforce now",
            "parsec",
            "moonlight",
            "hydra",
            "heroic",
        ],
    ),
    (
        CONVERSAS,
        &[
            "discord",
            "whatsapp",
            "telegram",
            "signal",
            "skype",
            "zoom",
            "teams",
            "slack",
            "teamspeak",
            "messenger",
            "instagram",
            "facebook",
            "twitter",
            "guilded",
            "element",
            "viber",
            "webex",
        ],
    ),
    (
        MIDIA,
        &[
            "spotify",
            "vlc",
            "itunes",
            "apple music",
            "deezer",
            "tidal",
            "youtube",
            "netflix",
            "prime video",
            "disney+",
            "hbo max",
            "crunchyroll",
            "stremio",
            "plex",
            "kodi",
            "mpv",
            "mpc-hc",
            "potplayer",
            "winamp",
            "foobar2000",
            "aimp",
            "audacity",
            "twitch",
            "obs",
            "obs studio",
            "streamlabs",
            "media player",
            "wallpaper engine",
            "voicemeeter",
            "handbrake",
            "soundcloud",
        ],
    ),
    (
        CRIACAO,
        &[
            "photoshop",
            "illustrator",
            "premiere",
            "after effects",
            "lightroom",
            "indesign",
            "adobe xd",
            "creative cloud",
            "media encoder",
            "adobe audition",
            "figma",
            "canva",
            "blender",
            "gimp",
            "inkscape",
            "krita",
            "davinci resolve",
            "capcut",
            "vegas",
            "filmora",
            "sketchup",
            "autocad",
            "revit",
            "fusion 360",
            "solidworks",
            "cinema 4d",
            "maya",
            "3ds max",
            "zbrush",
            "coreldraw",
            "paint",
            "paint.net",
            "fl studio",
            "ableton",
            "reaper",
            "cubase",
            "aseprite",
            "clip studio",
        ],
    ),
    (
        PROGRAMACAO,
        &[
            "visual studio",
            "vscode",
            "code",
            "cursor",
            "windsurf",
            "github",
            "gitkraken",
            "git",
            "sourcetree",
            "intellij",
            "pycharm",
            "webstorm",
            "phpstorm",
            "rider",
            "clion",
            "datagrip",
            "goland",
            "android studio",
            "eclipse",
            "netbeans",
            "sublime text",
            "notepad++",
            "vim",
            "neovim",
            "docker",
            "postman",
            "insomnia",
            "dbeaver",
            "mysql",
            "pgadmin",
            "mongodb",
            "node",
            "python",
            "anaconda",
            "jupyter",
            "unity",
            "unreal",
            "godot",
            "arduino",
            "putty",
            "filezilla",
            "winscp",
            "wsl",
            "ubuntu",
            "powershell",
            "terminal",
        ],
    ),
    (
        TRABALHO,
        &[
            "word",
            "excel",
            "powerpoint",
            "outlook",
            "onenote",
            "microsoft access",
            "office",
            "libreoffice",
            "openoffice",
            "wps office",
            "google docs",
            "google sheets",
            "google slides",
            "google drive",
            "google planilhas",
            "google documentos",
            "google apresentações",
            "documentos google",
            "planilhas google",
            "apresentações google",
            "onedrive",
            "dropbox",
            "notion",
            "obsidian",
            "evernote",
            "trello",
            "asana",
            "clickup",
            "todoist",
            "acrobat",
            "adobe reader",
            "foxit",
            "sumatrapdf",
            "kindle",
            "calibre",
            "zotero",
            "anki",
            "chatgpt",
            "claude",
            "gemini",
            "copilot",
            "thunderbird",
            "gmail",
            "anydesk",
            "teamviewer",
            "irpf",
            "matlab",
            "geogebra",
        ],
    ),
    (
        INTERNET,
        &[
            "chrome",
            "edge",
            "firefox",
            "opera",
            "brave",
            "vivaldi",
            "tor browser",
            "browser",
            "navegador",
            "qbittorrent",
            "utorrent",
            "bittorrent",
            "jdownloader",
            "vpn",
            "warp",
            "tailscale",
        ],
    ),
    (
        SISTEMA,
        &[
            "nvidia",
            "geforce",
            "amd software",
            "radeon",
            "adrenalin",
            "intel",
            "logitech",
            "g hub",
            "razer",
            "corsair",
            "icue",
            "hyperx",
            "steelseries",
            "armoury crate",
            "msi",
            "gigabyte",
            "aorus",
            "afterburner",
            "rivatuner",
            "hwinfo",
            "hwmonitor",
            "cpu-z",
            "gpu-z",
            "crystaldisk",
            "ccleaner",
            "bleachbit",
            "malwarebytes",
            "avast",
            "avg",
            "kaspersky",
            "7-zip",
            "winrar",
            "bandizip",
            "rufus",
            "ventoy",
            "balenaetcher",
            "virtualbox",
            "vmware",
            "everything",
            "powertoys",
            "windhawk",
            "rainmeter",
            "lossless scaling",
            "batteryhub",
            "revo uninstaller",
            "driver booster",
            "autoruns",
            "process explorer",
            "ilha",
            "configurações",
            "painel de controle",
            "lixeira",
        ],
    ),
];

/// O gênero de um programa, pelo nome dele ou do arquivo.
pub fn genero(texto: &str) -> Option<&'static str> {
    let texto = texto.to_lowercase();
    let inteira = |p: &str| {
        texto.match_indices(p).any(|(i, _)| {
            let livre = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            livre(texto[..i].chars().next_back()) && livre(texto[i + p.len()..].chars().next())
        })
    };
    // O nome mais comprido é o mais exato: "adobe premiere", e não um "edge" perdido no meio
    let achados = GENEROS.iter().flat_map(|(g, l)| l.iter().map(move |p| (*g, *p)));
    achados.filter(|(_, p)| inteira(p)).max_by_key(|(_, p)| p.len()).map(|a| a.0)
}

/// Uma coisa solta na área de trabalho.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coisa {
    /// Com a extensão.
    pub nome: String,
    /// O que o atalho abre: um programa ou um endereço.
    pub alvo: String,
    /// O Windows reconhece o programa como jogo.
    pub jogo: bool,
}
/// A pasta em que ela vai; `None` para as que é melhor deixar quietas.
pub fn pasta(c: &Coisa) -> Option<&'static str> {
    let (nome, tipo) = c.nome.rsplit_once('.').map_or((c.nome.as_str(), String::new()), |(n, t)| (n, t.to_lowercase()));
    // Restos e downloads pela metade
    if c.nome.starts_with("~$") || matches!(tipo.as_str(), "tmp" | "crdownload" | "part" | "partial" | "download" | "ini" | "dll" | "sys") {
        return None;
    }
    let instala = || {
        let n = nome.to_lowercase();
        ["setup", "install", "instal"].iter().any(|p| n.contains(p))
    };
    Some(match tipo.as_str() {
        "url" => {
            let alvo = c.alvo.to_lowercase();
            const LOJAS: [&str; 6] = ["steam:", "com.epicgames", "uplay:", "battlenet:", "goggalaxy:", "roblox"];
            if LOJAS.iter().any(|l| alvo.starts_with(l)) {
                JOGOS
            } else {
                genero(nome).unwrap_or(INTERNET)
            }
        }
        "lnk" | "appref-ms" => {
            let arquivo = c.alvo.rsplit('\\').next().unwrap_or_default();
            let arquivo = arquivo.rsplit_once('.').map_or(arquivo, |a| a.0);
            if crate::jogos::em_pasta_de_jogos(&c.alvo) {
                JOGOS
            } else if let Some(g) = genero(nome) {
                g
            } else if c.jogo {
                JOGOS
            } else {
                genero(arquivo).unwrap_or(PROGRAMAS)
            }
        }
        "exe" if !instala() => genero(nome).unwrap_or(PROGRAMAS),
        "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" | "appinstaller" | "iso" | "img" => INSTALADORES,
        "png" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "avif" | "tif" | "tiff" => "Imagens",
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "flv" => "Vídeos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "wma" | "opus" => "Músicas",
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx" | "odp" | "epub" => "Documentos",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Compactados",
        "psd" | "ai" | "fig" | "xcf" | "blend" | "prproj" | "aep" | "flp" | "drp" => CRIACAO,
        "py" | "js" | "ts" | "html" | "css" | "json" | "rs" | "cs" | "cpp" | "c" | "java" | "php" | "sql" | "bat" | "cmd" | "ps1" | "sh" | "ipynb" => PROGRAMACAO,
        _ => "Arquivos",
    })
}
/// `foto.png`, ou `foto (2).png` se já houver uma. Nada é escrito por cima de nada.
pub fn nome_livre(nome: &str, ocupado: impl Fn(&str) -> bool) -> String {
    if !ocupado(nome) {
        return nome.to_string();
    }
    let (n, t) = nome.rsplit_once('.').map_or((nome, String::new()), |(n, t)| (n, format!(".{t}")));
    (2..).map(|i| format!("{n} ({i}){t}")).find(|x| !ocupado(x)).unwrap_or_default()
}

/// Uma vez que a área de trabalho foi organizada.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Vez {
    /// De onde saiu e onde está agora.
    pub movidos: Vec<(String, String)>,
    /// As pastas que não existiam.
    pub pastas: Vec<String>,
}
/// As últimas vezes, a mais nova no fim.
pub fn ler(json: &str) -> Vec<Vez> {
    serde_json::from_str(json).unwrap_or_default()
}
pub fn gravar(vezes: &[Vez]) -> String {
    let comeco = vezes.len().saturating_sub(10);
    serde_json::to_string_pretty(&vezes[comeco..]).unwrap_or_default()
}
/// O recado que a ilha mostra no fim.
pub fn recado(movidos: &[(String, String)], ficaram: usize) -> String {
    let pasta = |p: &str| p.rsplit_once('\\').map(|p| p.0.to_lowercase());
    let pastas = movidos.iter().filter_map(|m| pasta(&m.1)).collect::<HashSet<_>>().len();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let n = movidos.len();
    match (n, ficaram) {
        (0, 0) => "Já está tudo em pastas".into(),
        (0, _) => "O Windows não deixou mover".into(),
        (_, 0) => format!("{n} ite{} em {pastas} pasta{}", if n == 1 { "m" } else { "ns" }, s(pastas)),
        _ => format!("{n} em {pastas} pasta{}, {ficaram} fic{}", s(pastas), if ficaram == 1 { "ou" } else { "aram" }),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn em(nome: &str, alvo: &str) -> Option<&'static str> {
        pasta(&Coisa {
            nome: nome.into(),
            alvo: alvo.into(),
            jogo: false,
        })
    }
    #[test]
    fn genero_dos_programas() {
        assert_eq!(em("Discord.lnk", r"C:\x\Update.exe"), Some(CONVERSAS));
        assert_eq!(em("WhatsApp.lnk", ""), Some(CONVERSAS), "app da Loja não diz o alvo");
        assert_eq!(em("Google Chrome.lnk", r"C:\x\chrome.exe"), Some(INTERNET));
        assert_eq!(em("Visual Studio Code.lnk", r"C:\x\Code.exe"), Some(PROGRAMACAO));
        assert_eq!(em("Adobe Premiere Pro 2025.lnk", ""), Some(CRIACAO));
        assert_eq!(em("Hades.lnk", r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe"), Some(JOGOS));
        assert_eq!(em("Hades.url", "steam://rungameid/1145360"), Some(JOGOS));
        assert_eq!(em("Notícias.url", "https://exemplo.com"), Some(INTERNET));
        assert_eq!(em("Navegar.lnk", r"C:\x\firefox.exe"), Some(INTERNET), "pelo programa, se o nome não diz");
        assert_eq!(em("1Password.lnk", r"C:\x\1Password.exe"), Some(PROGRAMAS), "não é o Word");
        assert_eq!(em("Coisa.lnk", r"C:\x\coisa.exe"), Some(PROGRAMAS));
        assert_eq!(
            pasta(&Coisa {
                nome: "Meu Jogo.lnk".into(),
                alvo: r"C:\x\mj.exe".into(),
                jogo: true
            }),
            Some(JOGOS)
        );
    }
    #[test]
    fn arquivos_soltos() {
        assert_eq!((em("Foto.PNG", ""), em("nota.pdf", "")), (Some("Imagens"), Some("Documentos")));
        assert_eq!((em("DiscordSetup.exe", ""), em("rufus-4.5.exe", "")), (Some(INSTALADORES), Some(SISTEMA)));
        assert_eq!((em("sem extensao", ""), em("x.zzz", "")), (Some("Arquivos"), Some("Arquivos")));
        for n in ["desktop.ini", "~$nota.docx", "filme.mp4.crdownload"] {
            assert_eq!(em(n, ""), None, "{n}");
        }
    }
    #[test]
    fn nada_por_cima_e_da_para_desfazer() {
        let ha = ["a.txt", "a (2).txt", "b"];
        let livre = |n| nome_livre(n, |x| ha.contains(&x));
        assert_eq!(
            (livre("a.txt").as_str(), livre("b").as_str(), livre("c.txt").as_str()),
            ("a (3).txt", "b (2)", "c.txt")
        );
        let v = Vez {
            movidos: vec![(r"C:\D\a.txt".into(), r"C:\D\Documentos\a.txt".into())],
            pastas: vec![r"C:\D\Documentos".into()],
        };
        assert_eq!(ler(&gravar(std::slice::from_ref(&v))), [v.clone()]);
        assert!(ler("{").is_empty());
        assert_eq!(ler(&gravar(&vec![v.clone(); 14])).len(), 10);
        assert_eq!(
            (recado(&v.movidos, 0).as_str(), recado(&[], 0).as_str()),
            ("1 item em 1 pasta", "Já está tudo em pastas")
        );
        assert_eq!(
            (recado(&v.movidos, 2).as_str(), recado(&[], 2).as_str()),
            ("1 em 1 pasta, 2 ficaram", "O Windows não deixou mover")
        );
    }
}
