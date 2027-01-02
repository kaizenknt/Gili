//! Achar arquivos pelo nome.
use crate::iniciar::simples;

/// A lista de arquivos é um texto, para ficar no disco e ser lida onde está, sem ocupar memória. Uma linha `>pasta` vale
/// para as de baixo, que são `nome` ou `nome|por onde achar`. O Windows não aceita `>` nem `|` em nomes.
#[derive(Default)]
pub struct Lote {
    pub texto: String,
    pasta: String,
    quantos: usize,
}
impl Lote {
    fn guardar(&mut self, pasta: &str, nome: &str, busca: &str) {
        if self.pasta != pasta {
            self.pasta = pasta.into();
            self.texto.extend([">", pasta, "\n"]);
        }
        self.texto.push_str(nome);
        if !busca.is_empty() {
            self.texto.extend(["|", busca]);
        }
        self.texto.push('\n');
        self.quantos += 1;
    }
    pub fn novo(&mut self, pasta: &str, nome: &str) {
        let busca = if nome.is_ascii() { String::new() } else { simples(nome) };
        self.guardar(pasta, nome, &busca);
    }
    /// O executável de um programa ou jogo: acha também pelo nome da pasta dele ("elden ring" acha `eldenring.exe`).
    pub fn programa(&mut self, pasta: &str, nome: &str, dono: &str) {
        self.guardar(pasta, nome, &format!("{} {}", simples(nome), simples(dono)));
    }
    pub fn quantos(&self) -> usize {
        self.quantos
    }
}
fn executavel(nome: &str) -> bool {
    nome.len() > 4 && nome.as_bytes()[nome.len() - 4..].eq_ignore_ascii_case(b".exe")
}
/// Atalhos já estão na lista de programas; o resto são sobras que ninguém procura.
pub fn interessa(nome: &str, pasta: bool) -> bool {
    const PASTAS_FORA: [&str; 5] = ["node_modules", "target", "$recycle.bin", "__pycache__", "appdata"];
    const TIPOS_FORA: [&str; 8] = [".lnk", ".url", ".ini", ".tmp", ".crdownload", ".part", ".db", ".pyc"];
    let n = nome.to_lowercase();
    let fora = if pasta {
        PASTAS_FORA.contains(&n.as_str())
    } else {
        TIPOS_FORA.iter().any(|t| n.ends_with(t))
    };
    !fora && !n.starts_with(['.', '~'])
}
/// Pastas do Windows que ficam na raiz de um disco: não há nada da pessoa ali.
pub fn do_windows(nome: &str) -> bool {
    const FORA: [&str; 9] = [
        "windows",
        "windows.old",
        "programdata",
        "recovery",
        "perflogs",
        "msocache",
        "config.msi",
        "system volume information",
        "windowsapps",
    ];
    let n = nome.to_lowercase();
    n.starts_with('$') || n.ends_with(".sys") || FORA.contains(&n.as_str())
}
/// Pastas de programas e jogos: o que está nelas aparece, mas de cada um só entram os executáveis.
pub fn so_por_cima(pasta: &str) -> bool {
    const PASTAS: [&str; 5] = ["\\program files", "\\program files (x86)", "\\steamapps\\common", "\\epic games", "\\xboxgames"];
    let p = pasta.to_lowercase();
    PASTAS.iter().any(|f| p.ends_with(f))
}
/// Um executável que alguém abriria? Desinstaladores, avisos de erro e instaladores de peças vêm em quase todo jogo.
pub fn abrivel(nome: &str) -> bool {
    const FORA: [&str; 9] = ["unins", "crash", "redist", "dxsetup", "dotnet", "installer", "updater", "helper", "errorreport"];
    let n = nome.to_lowercase();
    n.ends_with(".exe") && !FORA.iter().any(|f| n.contains(f))
}
/// Por quanto tempo a lista de um disco serve, pelo tamanho dela em bytes. Ler um disco cheio leva minutos: relido com a
/// mesma pressa de um pendrive, a ilha passaria o dia nisso. Assim a leitura fica em uns 3% do tempo, no máximo.
pub fn quanto_dura(bytes: u64) -> std::time::Duration {
    std::time::Duration::from_secs((10 * 60 + bytes / 1500).min(3 * 3600))
}
/// Os que têm todas as palavras no nome. Primeiro quem começa com o texto, depois quem tem uma palavra que começa;
/// entre iguais, os executáveis e depois o de nome mais curto.
/// `listas`: as mais importantes primeiro. A última linha de uma pode estar pela metade: alguém ainda está escrevendo.
pub fn procurar(listas: &[&[u8]], texto: &str, quantos: usize) -> Vec<String> {
    let t = simples(texto.trim());
    let palavras: Vec<&str> = t.split_whitespace().collect();
    if palavras.is_empty() {
        return vec![];
    }
    let (mut achados, mut minusculo) = (vec![], String::new());
    for lista in listas {
        let inteiras = lista.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let mut pasta = "";
        for linha in lista[..inteiras].split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            let Ok(linha) = std::str::from_utf8(linha) else { continue };
            if let Some(p) = linha.strip_prefix('>') {
                pasta = p;
                continue;
            }
            let (nome, onde) = match linha.split_once('|') {
                Some(partes) => partes,
                None => {
                    minusculo.clear();
                    minusculo.push_str(linha);
                    minusculo.make_ascii_lowercase();
                    (linha, minusculo.as_str())
                }
            };
            if !palavras.iter().all(|p| onde.contains(p)) {
                continue;
            }
            let nota = match () {
                _ if onde.starts_with(&t) => 0,
                _ if onde.split([' ', '-', '_', '.', '(']).any(|p| p.starts_with(palavras[0])) => 1,
                _ => 2,
            };
            achados.push((nota, !executavel(nome), onde.len(), pasta, nome));
            // Duas letras podem achar cem mil: só os melhores interessam
            if achados.len() >= 4096.max(quantos * 2) {
                achados.sort_by_key(|a| (a.0, a.1, a.2));
                achados.truncate(quantos);
            }
        }
    }
    achados.sort_by_key(|a| (a.0, a.1, a.2));
    let caminho = |pasta: &str, nome: &str| format!("{}\\{nome}", pasta.trim_end_matches('\\'));
    achados.into_iter().take(quantos).map(|a| caminho(a.3, a.4)).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn duracao_da_lista() {
        let m = |b| quanto_dura(b).as_secs() / 60;
        assert_eq!((m(0), m(1_000_000), m(12_000_000), m(u64::MAX)), (10, 21, 143, 180));
    }

    fn indice(f: impl FnOnce(&mut Lote)) -> Vec<u8> {
        let mut l = Lote::default();
        f(&mut l);
        l.texto.into_bytes()
    }
    fn procurar(l: &[u8], t: &str, q: usize) -> Vec<String> {
        super::procurar(&[l], t, q)
    }
    #[test]
    fn muitos_arquivos() {
        let mut i = indice(|l| (0..100_000).for_each(|n| l.novo(&format!("C:\\p{}", n / 10), &format!("Arquivo{n}.txt"))));
        assert_eq!(procurar(&i, "arquivo99999", 3), ["C:\\p9999\\Arquivo99999.txt"]);
        assert_eq!(procurar(&i, "arquivo", 2), ["C:\\p0\\Arquivo0.txt", "C:\\p0\\Arquivo1.txt"]);
        // Pela metade: a última linha não conta
        i.extend(b">D:\\\narquivo_x.tx");
        assert!(procurar(&i, "arquivo_x", 3).is_empty());
        let outra = indice(|l| l.novo("E:\\", "Arquivo0.txt"));
        assert_eq!(super::procurar(&[&outra, &i], "arquivo0", 1), ["E:\\Arquivo0.txt"], "a primeira lista vem antes");
        assert!(procurar(&[0xFF, b'a', b'\n'], "a", 1).is_empty() && procurar(&[], "a", 1).is_empty());
    }
    #[test]
    fn acha_por_palavras() {
        let nomes = ["Relatório Final 2025.docx", "final.png", "Trabalho-final.pdf", "semifinal.mp4", "outro.txt"];
        let l = indice(|l| nomes.iter().for_each(|n| l.novo("D:\\", n)));
        let procurar = |l: &[u8], t: &str, q| -> Vec<String> { procurar(l, t, q).iter().map(|c| c.replace("D:\\", "")).collect() };
        assert_eq!(
            procurar(&l, "final", 9),
            ["final.png", "Trabalho-final.pdf", "Relatório Final 2025.docx", "semifinal.mp4"]
        );
        assert_eq!(procurar(&l, "2025 relatorio", 9), ["Relatório Final 2025.docx"]);
        assert!(procurar(&l, "  ", 9).is_empty() && procurar(&l, "final", 1).len() == 1);
        assert!(interessa("foto.jpg", false) && !interessa("x.LNK", false) && !interessa(".git", true) && !interessa("Node_Modules", true));
    }
    #[test]
    fn executaveis() {
        let p = "D:\\Jogos\\ELDEN RING\\Game";
        let l = indice(|l| {
            l.novo(p, "elden.txt");
            l.programa(p, "eldenring.exe", "ELDEN RING");
        });
        assert_eq!(procurar(&l, "elden", 1), ["D:\\Jogos\\ELDEN RING\\Game\\eldenring.exe"]);
        assert_eq!(procurar(&l, "elden ring", 9).len(), 1);
        assert!(abrivel("Game.EXE") && !abrivel("unins000.exe") && !abrivel("UnityCrashHandler64.exe") && !abrivel("a.dll"));
    }
    #[test]
    fn caminhos_e_pastas() {
        assert_eq!(procurar(&indice(|l| l.novo("D:\\", "Fotos")), "fotos", 1), ["D:\\Fotos"]);
        assert_eq!(procurar(&indice(|l| l.novo("D:\\Fotos", "Praia.jpg")), "praia", 1), ["D:\\Fotos\\Praia.jpg"]);
        assert!(do_windows("Windows") && do_windows("$Recycle.Bin") && do_windows("pagefile.sys") && !do_windows("Jogos"));
        assert!(so_por_cima("D:\\SteamLibrary\\steamapps\\common") && so_por_cima("C:\\Program Files"));
        assert!(!so_por_cima("D:\\common") && !so_por_cima("C:\\Program Files\\Jogo"));
    }
}
