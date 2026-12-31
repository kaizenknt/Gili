//! O conversor de arquivos: o que dá para fazer com cada tipo, com que nome sai e as contas do vídeo.
//! Quem converte de verdade é o Windows, em `ilha/src/converter.rs`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Video,
    Audio,
    Imagem,
    Pdf,
    Documento,
}
const TIPOS: [(Tipo, &[&str]); 5] = [
    (
        Tipo::Video,
        &["mp4", "mkv", "mov", "avi", "wmv", "webm", "m4v", "ts", "mts", "m2ts", "mpg", "mpeg", "3gp", "asf"],
    ),
    (Tipo::Audio, &["mp3", "m4a", "aac", "wav", "flac", "wma", "ogg", "opus", "aiff", "amr"]),
    (
        Tipo::Imagem,
        &[
            "jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif", "avif", "jxr", "ico", "jfif",
        ],
    ),
    (Tipo::Pdf, &["pdf"]),
    (
        Tipo::Documento,
        &["docx", "doc", "odt", "rtf", "txt", "xlsx", "xls", "ods", "csv", "pptx", "ppt", "odp"],
    ),
];
fn nome_e_fim(caminho: &str) -> (&str, String) {
    let nome = caminho.rsplit('\\').next().unwrap_or(caminho);
    match nome.rsplit_once('.') {
        Some((n, fim)) if !n.is_empty() => (n, fim.to_lowercase()),
        _ => (nome, String::new()),
    }
}
pub fn fim(caminho: &str) -> String {
    nome_e_fim(caminho).1
}
pub fn tipo(caminho: &str) -> Option<Tipo> {
    let fim = fim(caminho);
    TIPOS.iter().find(|t| t.1.contains(&fim.as_str())).map(|t| t.0)
}

#[derive(Debug, PartialEq)]
pub struct Alvo {
    pub id: &'static str,
    pub nome: &'static str,
    pub glifo: char,
    /// O fim do arquivo que sai.
    pub fim: &'static str,
    /// O que entra no nome, para não confundir com o original.
    marca: &'static str,
}
const fn alvo(id: &'static str, nome: &'static str, glifo: char, fim: &'static str, marca: &'static str) -> Alvo {
    Alvo { id, nome, glifo, fim, marca }
}
const FILME: char = '\u{E714}';
const NOTA: char = '\u{E8D6}';
const FOTO: char = '\u{E8B9}';
const PAPEL: char = '\u{E8A5}';
const DE_VIDEO: &[Alvo] = &[
    alvo("mp4", "MP4", FILME, "mp4", ""),
    alvo("leve", "MP4 leve", FILME, "mp4", " (leve)"),
    alvo("720", "720p", FILME, "mp4", " (720p)"),
    alvo("10mb", "Até 10 MB", FILME, "mp4", " (10 MB)"),
    alvo("mp3", "MP3", NOTA, "mp3", ""),
    alvo("m4a", "M4A", NOTA, "m4a", ""),
    alvo("wav", "WAV", NOTA, "wav", ""),
];
const DE_AUDIO: &[Alvo] = &[
    alvo("mp3", "MP3", NOTA, "mp3", ""),
    alvo("m4a", "M4A", NOTA, "m4a", ""),
    alvo("wav", "WAV", NOTA, "wav", ""),
    alvo("flac", "FLAC", NOTA, "flac", ""),
];
const DE_IMAGEM: &[Alvo] = &[
    alvo("jpg", "JPG", FOTO, "jpg", ""),
    alvo("png", "PNG", FOTO, "png", ""),
    alvo("menor", "Menor", FOTO, "jpg", " (menor)"),
    alvo("pdf", "PDF", PAPEL, "pdf", ""),
    alvo("ico", "Ícone", FOTO, "ico", ""),
];
const DE_PDF: &[Alvo] = &[
    alvo("png", "PNG", FOTO, "png", ""),
    alvo("jpg", "JPG", FOTO, "jpg", ""),
    alvo("docx", "Word", PAPEL, "docx", ""),
];
const DE_DOCUMENTO: &[Alvo] = &[alvo("pdf", "PDF", PAPEL, "pdf", "")];

/// Para o que dá para converter estes arquivos. Vazio: há algum que não se converte, ou são de tipos diferentes.
pub fn alvos(arquivos: &[String]) -> Vec<&'static Alvo> {
    let Some(t) = arquivos.first().and_then(|a| tipo(a)) else { return vec![] };
    if arquivos.iter().any(|a| tipo(a) != Some(t)) {
        return vec![];
    }
    let todos = match t {
        Tipo::Video => DE_VIDEO,
        Tipo::Audio => DE_AUDIO,
        Tipo::Imagem => DE_IMAGEM,
        Tipo::Pdf => DE_PDF,
        Tipo::Documento => DE_DOCUMENTO,
    };
    let ja_e = |a: &Alvo| {
        let igual = |f: &str| f == a.fim || (a.fim == "jpg" && matches!(f, "jpeg" | "jfif"));
        a.marca.is_empty() && arquivos.iter().all(|x| igual(&fim(x)))
    };
    todos.iter().filter(|a| !ja_e(a)).collect()
}
/// O alvo de um tipo de arquivo pelo id dele.
pub fn achar(arquivos: &[String], id: &str) -> Option<&'static Alvo> {
    alvos(arquivos).into_iter().find(|a| a.id == id)
}
/// Várias imagens viram um PDF só; o resto sai um por um.
pub fn junta(arquivos: &[String], a: &Alvo) -> bool {
    a.id == "pdf" && arquivos.first().and_then(|a| tipo(a)) == Some(Tipo::Imagem)
}
/// Do lado do original, sem passar por cima de nada.
pub fn saida(arquivo: &str, a: &Alvo, existe: impl Fn(&str) -> bool) -> String {
    sem_repetir(&base(arquivo, a.marca), &format!(".{}", a.fim), existe)
}
/// A pasta das páginas de um PDF.
pub fn pasta_das_paginas(arquivo: &str, existe: impl Fn(&str) -> bool) -> String {
    sem_repetir(&base(arquivo, " (páginas)"), "", existe)
}
fn base(arquivo: &str, marca: &str) -> String {
    let nome = arquivo.rsplit('\\').next().unwrap_or(arquivo);
    format!("{}{}{marca}", &arquivo[..arquivo.len() - nome.len()], nome_e_fim(arquivo).0)
}
fn sem_repetir(base: &str, fim: &str, existe: impl Fn(&str) -> bool) -> String {
    let mut nome = format!("{base}{fim}");
    let mut n = 2;
    while existe(&nome) {
        nome = format!("{base} ({n}){fim}");
        n += 1;
    }
    nome
}
pub fn tamanho(bytes: u64) -> String {
    let t = |v: f64, u| {
        if v < 10.0 {
            format!("{v:.1} {u}").replace('.', ",")
        } else {
            format!("{v:.0} {u}")
        }
    };
    match bytes as f64 {
        b if b >= 1e9 => t(b / 1e9, "GB"),
        b if b >= 1e6 => t(b / 1e6, "MB"),
        b => format!("{:.0} KB", (b / 1e3).max(1.0)),
    }
}

// ---------------------------------------------------------------- vídeo

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Video {
    pub w: u32,
    pub h: u32,
    /// Quadros por segundo, como o Windows escreve: 30000 / 1001.
    pub quadros: (u32, u32),
    /// Bits por segundo. 0: não se sabe.
    pub bits: u32,
}
/// O som que acompanha o vídeo, em bits por segundo.
pub const SOM: u32 = 192_000;
pub const SOM_APERTADO: u32 = 96_000;

fn caber(v: &mut Video, altura: u32) {
    // Num vídeo em pé, quem manda é a largura
    let lado = v.w.min(v.h);
    if lado > altura {
        let k = altura as f64 / lado as f64;
        (v.w, v.h) = ((v.w as f64 * k).round() as u32, (v.h as f64 * k).round() as u32);
    }
}
/// Como sai o vídeo. `segundos`: a duração, que só o de tamanho certo precisa. `None`: comprido demais para caber.
pub fn video(id: &str, de: Video, segundos: f64) -> Option<Video> {
    let mut v = de;
    let mut fps = v.quadros.0 as f64 / v.quadros.1.max(1) as f64;
    if !(1.0..=240.0).contains(&fps) {
        (v.quadros, fps) = ((30, 1), 30.0);
    }
    // O que o tipo de vídeo aguenta de lado
    let maior = v.w.max(v.h);
    if maior > 4096 {
        let k = 4096.0 / maior as f64;
        (v.w, v.h) = ((v.w as f64 * k) as u32, (v.h as f64 * k) as u32);
    }
    if id == "720" {
        caber(&mut v, 720);
    }
    let bons = |v: &Video, por_ponto: f64| (v.w as f64 * v.h as f64 * fps * por_ponto).clamp(1.5e6, 60e6);
    let bits = match id {
        "10mb" => {
            if segundos <= 0.0 {
                return None;
            }
            // Uma folga, porque o Windows não acerta em cheio
            let cabe = 10.0 * 1e6 * 8.0 * 0.92 / segundos - SOM_APERTADO as f64;
            if cabe < 150e3 {
                return None;
            }
            let altura = match cabe {
                c if c > 5e6 => 1080,
                c if c > 1.8e6 => 720,
                c if c > 0.7e6 => 480,
                _ => 360,
            };
            caber(&mut v, altura);
            if fps > 31.0 && cabe < 4e6 {
                v.quadros = (30, 1);
            }
            cabe.min(bons(&v, 0.12))
        }
        "leve" => {
            let b = bons(&v, 0.045);
            if de.bits > 0 {
                b.min(de.bits as f64 * 0.6)
            } else {
                b
            }
        }
        _ => {
            let b = bons(&v, 0.12);
            // Passar do original só faria o arquivo crescer
            if de.bits > 0 {
                b.min((de.bits as f64 * 1.3).max(1e6))
            } else {
                b
            }
        }
    };
    v.bits = bits.max(150e3) as u32;
    (v.w, v.h) = ((v.w & !1).max(2), (v.h & !1).max(2)); // os vídeos só têm lados pares
    Some(v)
}

// ---------------------------------------------------------------- imagens

/// O maior lado da imagem "menor".
pub const MENOR: u32 = 1920;
/// Quanto fica cada lado para caber em `lado`.
pub fn reduzir(w: u32, h: u32, lado: u32) -> (u32, u32) {
    let k = (lado as f64 / w.max(h).max(1) as f64).min(1.0);
    (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1))
}
/// O que é transparente fica branco: o JPG não tem transparência. Os pontos são BGRA.
pub fn sobre_branco(p: &mut [u8]) {
    for c in p.as_chunks_mut::<4>().0 {
        let a = c[3] as u32;
        for v in &mut c[..3] {
            *v = ((*v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
        }
        c[3] = 255;
    }
}
/// No meio de um quadrado transparente, que é como um ícone tem que ser.
pub fn no_quadrado(p: &[u8], w: u32, h: u32) -> (Vec<u8>, u32) {
    let l = w.max(h);
    let mut q = vec![0; (l * l * 4) as usize];
    let (x, y) = ((l - w) / 2, (l - h) / 2);
    for i in 0..h {
        let (de, para) = ((i * w * 4) as usize, (((i + y) * l + x) * 4) as usize);
        q[para..para + w as usize * 4].copy_from_slice(&p[de..de + w as usize * 4]);
    }
    (q, l)
}
/// Um ícone com uma imagem PNG dentro.
pub fn ico(png: &[u8], lado: u32) -> Vec<u8> {
    let l = if lado >= 256 { 0 } else { lado as u8 }; // 0 quer dizer 256
    let mut b = vec![0, 0, 1, 0, 1, 0, l, l, 0, 0, 1, 0, 32, 0];
    b.extend((png.len() as u32).to_le_bytes());
    b.extend(22u32.to_le_bytes());
    b.extend(png);
    b
}
/// Um PDF com uma imagem JPG em cada folha, do tamanho dela. Os lados são em pontos da imagem.
pub fn pdf(folhas: &[(Vec<u8>, u32, u32)]) -> Vec<u8> {
    let mut b = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut onde = vec![];
    let mut objeto = |b: &mut Vec<u8>, corpo: &[&[u8]]| {
        onde.push(b.len());
        b.extend(format!("{} 0 obj\n", onde.len()).bytes());
        corpo.iter().for_each(|c| b.extend(*c));
        b.extend(b"\nendobj\n");
    };
    objeto(&mut b, &[b"<</Type/Catalog/Pages 2 0 R>>"]);
    let filhas: String = (0..folhas.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    objeto(&mut b, &[format!("<</Type/Pages/Count {}/Kids[{filhas}]>>", folhas.len()).as_bytes()]);
    for (i, (jpg, w, h)) in folhas.iter().enumerate() {
        let n = 3 + i * 3;
        // A folha com o maior lado de uma A4; 595 por 842 são os pontos dela
        let k = 842.0 / (*w).max(*h).max(1) as f32;
        let (fw, fh) = (*w as f32 * k, *h as f32 * k);
        let folha = format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {fw:.2} {fh:.2}]/Resources<</XObject<</I {} 0 R>>>>/Contents {} 0 R>>",
            n + 1,
            n + 2
        );
        objeto(&mut b, &[folha.as_bytes()]);
        let imagem = format!(
            "<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>\nstream\n",
            jpg.len()
        );
        objeto(&mut b, &[imagem.as_bytes(), jpg, b"\nendstream"]);
        let desenho = format!("q {fw:.2} 0 0 {fh:.2} 0 0 cm /I Do Q");
        objeto(&mut b, &[format!("<</Length {}>>\nstream\n{desenho}\nendstream", desenho.len()).as_bytes()]);
    }
    let tabela = b.len();
    b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", onde.len() + 1).bytes());
    onde.iter().for_each(|o| b.extend(format!("{o:010} 00000 n \n").bytes()));
    b.extend(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{tabela}\n%%EOF\n", onde.len() + 1).bytes());
    b
}

#[cfg(test)]
mod testes {
    use super::*;

    fn l(a: &[&str]) -> Vec<String> {
        a.iter().map(|a| a.to_string()).collect()
    }
    fn ids(a: &[&str]) -> Vec<&'static str> {
        alvos(&l(a)).iter().map(|a| a.id).collect()
    }
    #[test]
    fn o_que_da_para_fazer() {
        assert_eq!(ids(&[r"C:\v\a.MKV"]), ["mp4", "leve", "720", "10mb", "mp3", "m4a", "wav"]);
        assert_eq!(ids(&[r"C:\v\a.mp4"])[0], "leve", "já é MP4");
        assert_eq!(ids(&["a.jpeg", "b.jpg"]), ["png", "menor", "pdf", "ico"]);
        assert_eq!(ids(&["a.jpg", "b.png"])[..2], ["jpg", "png"]);
        assert!(ids(&["a.jpg", "b.mp3"]).is_empty() && ids(&["a.exe"]).is_empty() && ids(&[]).is_empty() && ids(&["pasta"]).is_empty());
        let f = l(&["a.png", "b.png"]);
        assert!(junta(&f, achar(&f, "pdf").unwrap()) && !junta(&f, achar(&f, "jpg").unwrap()));
        assert!(!junta(&l(&["a.txt"]), achar(&l(&["a.txt"]), "pdf").unwrap()));
    }
    #[test]
    fn nomes() {
        let a = l(&[r"C:\v.1\meu.clipe.mkv"]);
        let n = |id, tem: &[&str]| saida(&a[0], achar(&a, id).unwrap(), |c| tem.contains(&c));
        assert_eq!(n("mp4", &[]), r"C:\v.1\meu.clipe.mp4");
        assert_eq!(n("mp4", &[r"C:\v.1\meu.clipe.mp4", r"C:\v.1\meu.clipe (2).mp4"]), r"C:\v.1\meu.clipe (3).mp4");
        assert_eq!(n("10mb", &[]), r"C:\v.1\meu.clipe (10 MB).mp4");
        assert_eq!(pasta_das_paginas(r"C:\a.pdf", |_| false), r"C:\a (páginas)");
        assert_eq!(
            (tamanho(1), tamanho(9_600_000), tamanho(123_000_000)),
            ("1 KB".into(), "9,6 MB".into(), "123 MB".into())
        );
    }
    #[test]
    fn contas_do_video() {
        let v = Video {
            w: 2560,
            h: 1440,
            quadros: (60, 1),
            bits: 40_000_000,
        };
        assert_eq!(video("mp4", v, 0.0).map(|x| (x.w, x.h, x.quadros)), Some((2560, 1440, (60, 1))));
        let p = video("720", v, 0.0).unwrap();
        assert_eq!((p.w, p.h), (1280, 720));
        assert!(video("leve", v, 0.0).unwrap().bits < video("mp4", v, 0.0).unwrap().bits);
        let em_pe = video("720", Video { w: 1080, h: 1920, ..v }, 0.0).unwrap();
        assert_eq!((em_pe.w, em_pe.h), (720, 1280));
        for s in [5.0, 20.0, 60.0, 200.0] {
            let x = video("10mb", v, s).unwrap();
            assert!((x.bits + SOM_APERTADO) as f64 * s / 8.0 < 9.4e6, "{s}: {x:?}");
            assert!(x.w % 2 == 0 && x.h % 2 == 0);
        }
        assert_eq!((video("10mb", v, 3600.0), video("10mb", v, 0.0)), (None, None));
        let estranho = video(
            "mp4",
            Video {
                w: 7681,
                h: 4321,
                quadros: (0, 0),
                bits: 0,
            },
            0.0,
        )
        .unwrap();
        assert!(estranho.w <= 4096 && estranho.h % 2 == 0 && estranho.quadros == (30, 1));
    }
    #[test]
    fn imagens() {
        assert_eq!((reduzir(4000, 2000, 1920), reduzir(10, 5, 1920)), ((1920, 960), (10, 5)));
        let mut p = vec![0, 0, 0, 0, 10, 20, 30, 255];
        sobre_branco(&mut p);
        assert_eq!(p, [255, 255, 255, 255, 10, 20, 30, 255]);
        let (q, l) = no_quadrado(&[1; 8], 2, 1);
        assert_eq!((q.len(), l), (16, 2));
        assert_eq!(ico(b"abc", 256)[..8], [0, 0, 1, 0, 1, 0, 0, 0]);
    }
    /// Para abrir com um leitor de verdade: `IMAGENS=a.jpg:640:480,b.jpg:..` e `SAIDA=x.pdf`.
    #[test]
    fn grava_um_pdf() {
        let (Ok(i), Ok(s)) = (std::env::var("IMAGENS"), std::env::var("SAIDA")) else {
            return;
        };
        let uma = |t: &str| {
            let p: Vec<_> = t.split(':').collect();
            (std::fs::read(p[0]).unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
        };
        std::fs::write(s, pdf(&i.split(',').map(uma).collect::<Vec<_>>())).unwrap();
    }
}
