//! O que mostrar de um arquivo sem abri-lo: que tipo é, o texto, a lista de um zip. Desenhar é com a ilha.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jeito {
    Imagem,
    Pdf,
    Texto,
    Zip,
    /// A miniatura que o Windows souber fazer, ou o ícone.
    Outro,
}
pub fn jeito(nome: &str) -> Jeito {
    let fim = nome.rsplit_once('.').map_or(String::new(), |f| f.1.to_lowercase());
    match fim.as_str() {
        "jpg" | "jpeg" | "jfif" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "ico" | "heic" | "heif" | "avif" | "jxl" | "dds" => Jeito::Imagem,
        "pdf" => Jeito::Pdf,
        "zip" | "jar" | "apk" | "cbz" => Jeito::Zip,
        "txt" | "md" | "log" | "csv" | "tsv" | "json" | "jsonc" | "xml" | "html" | "htm" | "css" | "js" | "ts" | "tsx" | "jsx" | "rs" | "cs" | "c" | "h" | "cpp"
        | "hpp" | "py" | "java" | "kt" | "go" | "php" | "rb" | "lua" | "sql" | "sh" | "ps1" | "psm1" | "bat" | "cmd" | "reg" | "ini" | "cfg" | "conf" | "toml"
        | "yml" | "yaml" | "env" | "gitignore" | "srt" | "vtt" | "lrc" | "xaml" | "csproj" | "sln" | "inf" | "nfo" | "svg" | "vbs" | "properties" => Jeito::Texto,
        _ => Jeito::Outro,
    }
}
/// O texto de um arquivo, nas codificações que aparecem num Windows. `None` se não é texto.
pub fn texto(b: &[u8]) -> Option<String> {
    let de16 = |b: &[u8], junta: fn([u8; 2]) -> u16| {
        let l: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| junta(*c)).collect();
        String::from_utf16_lossy(&l)
    };
    match b {
        [0xFF, 0xFE, r @ ..] => return Some(de16(r, u16::from_le_bytes)),
        [0xFE, 0xFF, r @ ..] => return Some(de16(r, u16::from_be_bytes)),
        _ => {}
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    if b.iter().take(8192).any(|c| *c == 0) {
        return None;
    }
    Some(match std::str::from_utf8(b) {
        Ok(t) => t.into(),
        // O pedaço lido pode acabar no meio de uma letra
        Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
        Err(_) => b.iter().map(|c| de_1252(*c)).collect(),
    })
}
/// Os acentos dos arquivos antigos.
fn de_1252(c: u8) -> char {
    const ALTOS: [char; 32] = [
        '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&c) {
        ALTOS[c as usize - 0x80]
    } else {
        c as char
    }
}
/// As linhas como cabem na tela, quebradas entre as palavras.
pub fn linhas(texto: &str, colunas: usize, muitas: usize) -> Vec<String> {
    let colunas = colunas.max(10);
    let mut r = vec![];
    for l in texto.lines() {
        let l: Vec<char> = l.trim_end().replace('\t', "    ").chars().filter(|c| !c.is_control()).collect();
        let mut resto = &l[..];
        loop {
            if r.len() >= muitas {
                return r;
            }
            if resto.len() <= colunas {
                r.push(resto.iter().collect());
                break;
            }
            let corte = resto[..colunas]
                .iter()
                .rposition(|c| *c == ' ')
                .filter(|i| *i > colunas / 2)
                .map_or(colunas, |i| i + 1);
            r.push(resto[..corte].iter().collect());
            resto = &resto[corte..];
        }
    }
    r
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dentro {
    pub nome: String,
    pub tamanho: u64,
    pub pasta: bool,
}
/// Onde está o índice de um zip: o fim do arquivo diz. Devolve onde começa, quanto ocupa e quantos itens tem.
pub fn indice_do_zip(fim: &[u8]) -> Option<(u64, usize, usize)> {
    let i = (0..=fim.len().checked_sub(22)?).rev().find(|i| fim[*i..].starts_with(b"PK\x05\x06"))?;
    let (d16, d32) = (|n| numero(fim, i + n, 2), |n| numero(fim, i + n, 4));
    let (quantos, ocupa, onde) = (d16(10)?, d32(12)?, d32(16)?);
    // Os gigantes guardam estes números em outro lugar
    (onde != u32::MAX as u64 && ocupa != u32::MAX as u64).then_some((onde, ocupa as usize, quantos as usize))
}
fn numero(b: &[u8], de: usize, quantos: usize) -> Option<u64> {
    let p = b.get(de..de.checked_add(quantos)?)?;
    Some(p.iter().rev().fold(0, |v, c| v << 8 | *c as u64))
}
/// Os itens do índice, até tantos.
pub fn itens_do_zip(b: &[u8], muitos: usize) -> Vec<Dentro> {
    let (mut r, mut i) = (vec![], 0);
    while r.len() < muitos && b.get(i..i + 4) == Some(b"PK\x01\x02") {
        let n = |de, q| numero(b, i + de, q).unwrap_or(0);
        let (nome, extra, nota) = (n(28, 2) as usize, n(30, 2) as usize, n(32, 2) as usize);
        let Some(bytes) = b.get(i + 46..i + 46 + nome) else { break };
        let nome_ = String::from_utf8_lossy(bytes).replace('\\', "/");
        r.push(Dentro {
            pasta: nome_.ends_with('/'),
            nome: nome_.trim_end_matches('/').chars().filter(|c| !c.is_control()).collect(),
            tamanho: n(24, 4),
        });
        i += 46 + nome + extra + nota;
    }
    r
}
/// O tamanho de uma imagem dentro de `cabe`, sem passar do tamanho real dela nem ficar pequena demais para ler o nome.
pub fn caber((w, h): (f32, f32), (mw, mh): (f32, f32)) -> (f32, f32) {
    let k = (mw / w.max(1.0)).min(mh / h.max(1.0)).min(1.0);
    ((w * k).max(360.0).min(mw), (h * k).max(200.0).min(mh))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn tipos() {
        assert_eq!(
            (jeito("Foto.JPG"), jeito("a.b.pdf"), jeito(".gitignore"), jeito("x"), jeito("x.exe")),
            (Jeito::Imagem, Jeito::Pdf, Jeito::Texto, Jeito::Outro, Jeito::Outro)
        );
    }
    #[test]
    fn codificacoes() {
        let t = |b: &[u8]| texto(b);
        assert_eq!(t(b"\xEF\xBB\xBFol\xC3\xA1").as_deref(), Some("olá"));
        assert_eq!(t(b"\xFF\xFEo\0l\0\xE1\0").as_deref(), Some("olá"));
        assert_eq!(t(b"ol\xE1 \x93oi\x94").as_deref(), Some("olá “oi”"));
        assert_eq!(t(b"ol\xC3").as_deref(), Some("ol"), "cortado no meio de uma letra");
        assert_eq!((t(b"MZ\0\x01"), t(b"").as_deref()), (None, Some("")));
    }
    #[test]
    fn quebra_entre_palavras() {
        assert_eq!(linhas("uma frase comprida\r\n\r\n\tx", 12, 99), ["uma frase ", "comprida", "", "    x"]);
        assert_eq!(linhas(&"a".repeat(25), 10, 99).len(), 3);
        assert_eq!(linhas("a\nb\nc", 10, 2).len(), 2);
    }
    #[test]
    fn zip() {
        let mut b = vec![];
        for (nome, t) in [("pasta/", 0u32), ("pasta/a.txt", 300)] {
            b.extend(b"PK\x01\x02");
            b.extend([0; 20]);
            b.extend(t.to_le_bytes());
            b.extend((nome.len() as u16).to_le_bytes());
            b.extend([0; 16]);
            b.extend(nome.as_bytes());
        }
        let n = b.len() as u32;
        let itens = itens_do_zip(&b, 99);
        assert_eq!(itens.len(), 2);
        assert_eq!((itens[1].nome.as_str(), itens[1].tamanho, itens[0].pasta), ("pasta/a.txt", 300, true));
        let mut fim = b"PK\x05\x06".to_vec();
        fim.extend([0; 6]);
        fim.extend(2u16.to_le_bytes());
        fim.extend(n.to_le_bytes());
        fim.extend(7u32.to_le_bytes());
        fim.extend([0; 2]);
        assert_eq!(indice_do_zip(&fim), Some((7, n as usize, 2)));
        // Estragados não derrubam nada
        assert_eq!((indice_do_zip(b"PK"), itens_do_zip(&b[..60], 9).len(), itens_do_zip(b"", 9).len()), (None, 1, 0));
    }
    #[test]
    fn cabe_na_tela() {
        assert_eq!(caber((4000.0, 2000.0), (1000.0, 800.0)), (1000.0, 500.0));
        assert_eq!(caber((32.0, 32.0), (1000.0, 800.0)), (360.0, 200.0));
    }
}
