//! O Gili no celular: a página que fica na Tela de Início e os Atalhos do iPhone. Aqui só o entendimento dos pedidos,
//! os formulários e a página; a rede é com a ilha.
use crate::ar;
use crate::celular::{campo, decodificar, nome_seguro};
use serde_json::Value;
use std::io::{Error, Read, Result, Write};

/// Quantas letras tem uma chave: 128 bits.
pub const CHAVE: usize = 32;
/// Quantos celulares dá para parear.
pub const MAIS: usize = 6;
/// Um pedido que não é arquivo não passa disto.
pub const MAIOR: u64 = 256 << 10;
pub const ICONE: &[u8] = include_bytes!("icone-do-celular.png");

#[derive(Clone, Debug, PartialEq)]
pub enum Rota {
    /// Alguém pergunta se é aqui: a página procura o PC pelo nome.
    Ola,
    Icone,
    /// A página do QR code, com o código dele; só parear gasta o código.
    Convite(String),
    Parear(String),
    /// O resto vem de um celular: a chave dele e o que quer.
    De(String, Quer),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Quer {
    Pagina,
    /// O que mudou desde esta versão; sem nada novo, espera.
    Estado(u64),
    Capa,
    Letra,
    Copiados,
    Notas,
    GravarNotas,
    Arquivos,
    Arquivo(usize, Option<(u64, Option<u64>)>),
    /// Dos Atalhos: o próximo arquivo ou, sem nenhum, o último texto copiado.
    Pegar,
    Fazer,
    /// Um link ou um texto.
    Link,
    /// O nome, se veio no endereço. Sem ele, vem no formulário ou é inventado.
    Receber(Option<String>),
}
fn hexa(t: &str) -> bool {
    t.len() == CHAVE && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
pub fn rota(cabecalho: &str) -> Option<Rota> {
    let mut primeira = cabecalho.split("\r\n").next()?.split(' ');
    let (metodo, endereco) = (primeira.next()?, primeira.next()?);
    let (caminho, busca) = endereco.split_once('?').unwrap_or((endereco, ""));
    let post = match metodo {
        "GET" => false,
        "POST" => true,
        _ => return None,
    };
    match caminho {
        "/ola" if !post => return Some(Rota::Ola),
        "/icone.png" | "/apple-touch-icon.png" | "/apple-touch-icon-precomposed.png" if !post => return Some(Rota::Icone),
        _ => {}
    }
    if let Some(c) = caminho.strip_prefix("/p/").filter(|c| hexa(c)) {
        return Some(if post { Rota::Parear(c.into()) } else { Rota::Convite(c.into()) });
    }
    let (chave, resto) = caminho.strip_prefix("/c/")?.split_once('/')?;
    let valor = |nome: &str| busca.split('&').find_map(|p| p.split_once('=').filter(|p| p.0 == nome)).map(|p| decodificar(p.1));
    let quer = match (post, resto) {
        (false, "") => Quer::Pagina,
        (false, "estado") => Quer::Estado(valor("v").and_then(|v| v.parse().ok()).unwrap_or(0)),
        (false, "capa") => Quer::Capa,
        (false, "letra") => Quer::Letra,
        (false, "copiados") => Quer::Copiados,
        (false, "notas") => Quer::Notas,
        (true, "notas") => Quer::GravarNotas,
        (false, "arquivos") => Quer::Arquivos,
        (false, "pegar") => Quer::Pegar,
        (true, "fazer") => Quer::Fazer,
        (true, "link") => Quer::Link,
        (true, "mandar") => Quer::Receber(valor("nome").map(|n| nome_seguro(&n))),
        (false, r) => Quer::Arquivo(r.strip_prefix("arquivo/")?.parse().ok()?, crate::celular::faixa(cabecalho)),
        _ => return None,
    };
    hexa(chave).then(|| Rota::De(chave.into(), quer))
}

/// O que se manda o PC fazer, tocando na página.
#[derive(Clone, Debug, PartialEq)]
pub enum Faz {
    TocarPausar,
    Proxima,
    Anterior,
    /// Em milissegundos.
    IrPara(u64),
    Volume(f32),
    Mudo,
    Bloquear,
    /// Do jeito que se escreve no Iniciar: "desligar em 1 min".
    Ordem(crate::pc::Ordem),
    Modo(usize),
    Copiar(String),
    Ar(ar::Pedido),
    /// Alguém está olhando o ar-condicionado, ou parou.
    VerAr(bool),
}
pub fn fazer(v: &Value) -> Option<Faz> {
    let n = v["n"].as_f64().filter(|n| n.is_finite());
    let sim = || v["n"].as_bool();
    let inteiro = |de: i64, ate: i64| n.map(|n| n as i64).filter(|n| (de..=ate).contains(n));
    Some(match v["faz"].as_str()? {
        "tocar" => Faz::TocarPausar,
        "proxima" => Faz::Proxima,
        "anterior" => Faz::Anterior,
        "ir" => Faz::IrPara(n.filter(|n| *n >= 0.0)? as u64),
        "volume" => Faz::Volume((n? as f32).clamp(0.0, 1.0)),
        "mudo" => Faz::Mudo,
        "bloquear" => Faz::Bloquear,
        "ordem" => Faz::Ordem(crate::pc::entender(v["texto"].as_str()?)?),
        "modo" => Faz::Modo(inteiro(0, 3)? as usize),
        "copiar" => Faz::Copiar(v["texto"].as_str().filter(|t| !t.is_empty())?.into()),
        "ver-ar" => Faz::VerAr(sim()?),
        "ar" => Faz::Ar(match v["oque"].as_str()? {
            "ligar" => ar::Pedido::Ligar(sim()?),
            "graus" => ar::Pedido::Graus(inteiro(ar::MENOR, ar::MAIOR)?),
            "modo" => ar::Pedido::Modo(ar::MODOS.get(inteiro(0, 9)? as usize)?.0),
            "vento" => ar::Pedido::Vento(ar::VENTOS.get(inteiro(0, 9)? as usize)?.0),
            _ => return None,
        }),
        _ => return None,
    })
}
/// O primeiro endereço da internet num texto: quem compartilha às vezes manda o título junto.
pub fn achar_link(texto: &str) -> Option<String> {
    let comeca = |p: &&str| {
        let p = p.to_ascii_lowercase();
        (p.starts_with("https://") || p.starts_with("http://")) && p.split_once("//").is_some_and(|r| r.1.len() > 2)
    };
    let l = texto.split(|c: char| c.is_whitespace() || c.is_control() || "\"<>`".contains(c)).find(comeca)?;
    (l.len() <= 4000).then(|| l.into())
}
/// O que veio no corpo de "link": dos Atalhos em JSON ({"url": ...}), ou o texto puro.
pub fn texto_do_corpo(corpo: &[u8]) -> String {
    let t = String::from_utf8_lossy(corpo).into_owned();
    match serde_json::from_str::<Value>(&t) {
        Ok(Value::Object(o)) => o.values().find_map(|v| v.as_str()).unwrap_or_default().trim().into(),
        Ok(Value::String(s)) => s.trim().into(),
        _ => t.trim().into(),
    }
}
/// O nome de um arquivo que chegou sem nome.
pub fn inventar_nome(tipo: &str, quando: &str) -> String {
    let t = tipo.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let (oque, fim) = match t.as_str() {
        "image/jpeg" => ("Foto", "jpg"),
        "image/heic" | "image/heif" => ("Foto", "heic"),
        "image/png" => ("Imagem", "png"),
        "image/gif" => ("Imagem", "gif"),
        "image/webp" => ("Imagem", "webp"),
        "video/quicktime" => ("Vídeo", "mov"),
        "video/mp4" => ("Vídeo", "mp4"),
        "audio/mpeg" => ("Áudio", "mp3"),
        "audio/mp4" | "audio/x-m4a" => ("Áudio", "m4a"),
        "application/pdf" => ("Documento", "pdf"),
        "application/zip" => ("Arquivo", "zip"),
        "text/plain" => ("Texto", "txt"),
        _ => ("Arquivo", "bin"),
    };
    format!("{oque} do celular {quando}.{fim}")
}
/// O tipo de um arquivo para o celular mostrar na hora. `None`: melhor só baixar.
pub fn tipo_para_mostrar(nome: &str) -> Option<&'static str> {
    Some(match nome.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" | "log" | "csv" => "text/plain; charset=utf-8",
        _ => return None,
    })
}
/// O que a imagem é, pelos primeiros bytes dela.
pub fn tipo_da_capa(b: &[u8]) -> &'static str {
    match b {
        [0xFF, 0xD8, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'B', b'M', ..] => "image/bmp",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        _ => "application/octet-stream",
    }
}
/// Um resumo curto, só para saber se algo mudou.
pub fn resumo(t: &[u8]) -> u64 {
    t.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

// ---------------------------------------------------------------- formulários

/// Para onde vai cada arquivo de um formulário.
pub trait Destino {
    fn abrir(&mut self, nome: Option<String>, tipo: &str) -> Result<()>;
    fn escrever(&mut self, b: &[u8]) -> Result<()>;
    fn fechar(&mut self) -> Result<()>;
}
/// A linha que separa as partes, se o corpo é um formulário.
pub fn fronteira(cabecalho: &str) -> Option<String> {
    let tipo = campo(cabecalho, "content-type")?;
    if !tipo.to_ascii_lowercase().starts_with("multipart/form-data") {
        return None;
    }
    let i = tipo.to_ascii_lowercase().find("boundary=")?;
    let b = tipo[i + 9..].split(';').next()?.trim().trim_matches('"');
    (1..=70).contains(&b.len()).then(|| b.into())
}
fn achar(onde: &[u8], oque: &[u8]) -> Option<usize> {
    let (um, mut i) = (*oque.first()?, 0);
    while i + oque.len() <= onde.len() {
        i += onde[i..=onde.len() - oque.len()].iter().position(|b| *b == um)?;
        if onde[i..].starts_with(oque) {
            return Some(i);
        }
        i += 1;
    }
    None
}
fn cortado() -> Error {
    Error::other("a conexão caiu no meio")
}
/// Separa as partes sem guardar nenhuma inteira na memória: um vídeo pode ter gigabytes.
pub fn partes(de: &mut dyn Read, fronteira: &str, para: &mut dyn Destino) -> Result<usize> {
    let linha = format!("\r\n--{fronteira}").into_bytes();
    let mut b = b"\r\n".to_vec(); // a primeira linha não tem a quebra antes
    let mut pedaco = vec![0u8; 64 << 10];
    let mut mais = |b: &mut Vec<u8>| -> Result<()> {
        match de.read(&mut pedaco)? {
            0 => Err(cortado()),
            n => {
                b.extend_from_slice(&pedaco[..n]);
                Ok(())
            }
        }
    };
    let (mut quantas, mut aberta) = (0, false);
    loop {
        // Até a próxima linha: o que vem antes dela é da parte de agora
        loop {
            let i = achar(&b, &linha);
            let certo = i.unwrap_or((b.len() + 1).saturating_sub(linha.len()));
            if aberta && certo > 0 {
                para.escrever(&b[..certo])?;
            }
            b.drain(..certo);
            if i.is_some() {
                break;
            }
            mais(&mut b)?;
        }
        if std::mem::take(&mut aberta) {
            para.fechar()?;
        }
        while b.len() < linha.len() + 2 {
            mais(&mut b)?;
        }
        if &b[linha.len()..linha.len() + 2] == b"--" {
            return Ok(quantas);
        }
        let fim = loop {
            if let Some(i) = achar(&b, b"\r\n\r\n") {
                break i;
            }
            if b.len() > 16 << 10 {
                return Err(Error::other("formulário estranho"));
            }
            mais(&mut b)?;
        };
        let cabeca = String::from_utf8_lossy(&b[linha.len()..fim]).into_owned();
        let disposicao = campo(&cabeca, "content-disposition").unwrap_or_default();
        let tipo = campo(&cabeca, "content-type").unwrap_or_else(|| "text/plain".into());
        para.abrir(nome_da_parte(&disposicao), &tipo)?;
        (quantas, aberta) = (quantas + 1, true);
        b.drain(..fim + 4);
    }
}
fn nome_da_parte(d: &str) -> Option<String> {
    let nome = if let Some((_, r)) = d.split_once("filename*=") {
        decodificar(r.split(';').next()?.rsplit('\'').next()?)
    } else {
        d.split_once("filename=\"")?.1.split('"').next()?.to_string()
    };
    (!nome.trim().is_empty()).then(|| nome_seguro(&nome))
}
/// Passa de um lado para o outro, contando quanto já foi; `conta` devolve falso para parar.
pub fn passar(de: &mut dyn Read, para: &mut dyn Write, mut falta: u64, conta: &mut dyn FnMut(usize) -> bool) -> Result<()> {
    let mut b = vec![0u8; 128 << 10];
    while falta > 0 {
        let cabe = b.len().min(falta.min(usize::MAX as u64) as usize);
        let n = de.read(&mut b[..cabe])?;
        if n == 0 {
            return Err(cortado());
        }
        para.write_all(&b[..n])?;
        falta -= n as u64;
        if !conta(n) {
            return Err(Error::other("pararam"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- as páginas

/// Um texto dentro do código da página, sem poder sair dele.
fn no_codigo(t: &str) -> String {
    Value::from(t)
        .to_string()
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
pub fn pagina(pc: &str) -> String {
    include_str!("pareado.html").replace("\"{{pc}}\"", &no_codigo(pc))
}
/// `nome`: como o PC se chama na rede; `porta`, a nossa.
pub fn convite(pc: &str, porta: u16) -> String {
    include_str!("convite.html")
        .replace("\"{{pc}}\"", &no_codigo(pc))
        .replace("\"{{porta}}\"", &porta.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;
    const C: &str = "0123456789abcdef0123456789abcdef";
    fn r(t: &str) -> Option<Rota> {
        rota(&format!("{} HTTP/1.1\r\nHost: x\r\nRange: bytes=5-9", t.replace("KEY", C)))
    }
    #[test]
    fn rotas() {
        let de = |q| Some(Rota::De(C.into(), q));
        assert_eq!(r("GET /c/KEY/"), de(Quer::Pagina));
        assert_eq!(r("GET /c/KEY/estado?v=12"), de(Quer::Estado(12)));
        assert_eq!(r("POST /c/KEY/mandar?nome=..%2Fa%20b.jpg"), de(Quer::Receber(Some("a b.jpg".into()))));
        assert_eq!(r("POST /c/KEY/mandar"), de(Quer::Receber(None)));
        assert_eq!(r("GET /c/KEY/arquivo/3"), de(Quer::Arquivo(3, Some((5, Some(9))))));
        assert_eq!(r("GET /p/KEY"), Some(Rota::Convite(C.into())));
        assert_eq!(r("POST /p/KEY"), Some(Rota::Parear(C.into())));
        assert_eq!(r("GET /ola"), Some(Rota::Ola));
        for ruim in [
            "GET /",
            "GET /c/KEY",
            "GET /c/curta/",
            "GET /c//",
            "GET /p/KEYx",
            "PUT /c/KEY/",
            "GET /c/KEY/../x",
            "POST /c/KEY/pegar",
            "GET /c/KEY/fazer",
            "",
        ] {
            assert_eq!(r(ruim), None, "{ruim}");
        }
    }
    #[test]
    fn ordens() {
        use crate::pc::{Fim, Ordem, Quando};
        assert_eq!(fazer(&json!({"faz":"volume","n":3})), Some(Faz::Volume(1.0)));
        assert_eq!(
            fazer(&json!({"faz":"ordem","texto":"desligar em 1 min"})),
            Some(Faz::Ordem(Ordem::Acabar(Fim::Desligar, Quando::Em(1))))
        );
        assert_eq!(fazer(&json!({"faz":"ar","oque":"graus","n":23})), Some(Faz::Ar(ar::Pedido::Graus(23))));
        for ruim in [
            json!({"faz":"ar","oque":"graus","n":80}),
            json!({"faz":"modo","n":9}),
            json!({"faz":"ordem","texto":"format c:"}),
            json!({"faz":"ir","n":-1}),
            json!([]),
        ] {
            assert_eq!(fazer(&ruim), None, "{ruim}");
        }
    }
    #[test]
    fn links() {
        assert_eq!(achar_link("Olha isso https://a.b/c?d=1 legal").as_deref(), Some("https://a.b/c?d=1"));
        assert_eq!(achar_link("https://a.b/\" /s calc").as_deref(), Some("https://a.b/"));
        for ruim in ["file:///c:/x.exe", "calc.exe", "javascript:alert(1)", "https://", "ms-settings:", ""] {
            assert_eq!(achar_link(ruim), None, "{ruim}");
        }
        assert_eq!(texto_do_corpo(br#"{"url":" https://a.b "}"#), "https://a.b");
        assert_eq!(texto_do_corpo("oi\n".as_bytes()), "oi");
        assert_eq!(texto_do_corpo(b"123"), "123");
    }
    #[derive(Default)]
    struct Guarda(Vec<(Option<String>, String, Vec<u8>)>, usize);
    impl Destino for Guarda {
        fn abrir(&mut self, n: Option<String>, t: &str) -> Result<()> {
            self.0.push((n, t.into(), vec![]));
            Ok(())
        }
        fn escrever(&mut self, b: &[u8]) -> Result<()> {
            self.0.last_mut().unwrap().2.extend(b);
            Ok(())
        }
        fn fechar(&mut self) -> Result<()> {
            self.1 += 1;
            Ok(())
        }
    }
    /// Entrega de pouquinho em pouquinho, como a rede.
    struct Aos<'a>(&'a [u8], usize);
    impl Read for Aos<'_> {
        fn read(&mut self, b: &mut [u8]) -> Result<usize> {
            let n = self.1.min(self.0.len()).min(b.len());
            b[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }
    #[test]
    fn formularios() {
        let dentro = b"a\r\n--Xx\r\n-\r\n\r\n--X".as_slice();
        let mut t = b"--XyZ\r\nContent-Disposition: form-data; name=\"arquivo\"; filename=\"../IMG 1.HEIC\"\r\nContent-Type: image/heic\r\n\r\n".to_vec();
        t.extend(dentro);
        t.extend(b"\r\n--XyZ\r\ncontent-disposition: form-data; name=\"b\"\r\n\r\n\r\n--XyZ--\r\n");
        for passo in [1, 2, 3, 7, 64, 5000] {
            let mut g = Guarda::default();
            assert_eq!(partes(&mut Aos(&t, passo), "XyZ", &mut g).unwrap(), 2);
            assert_eq!(
                (g.0[0].0.as_deref(), g.0[0].1.as_str(), g.0[0].2.as_slice()),
                (Some("IMG 1.HEIC"), "image/heic", dentro),
                "{passo}"
            );
            assert_eq!((&g.0[1].0, g.0[1].2.len(), g.1), (&None, 0, 2));
        }
        let mut g = Guarda::default();
        assert!(partes(&mut Aos(&t[..t.len() - 30], 9), "XyZ", &mut g).is_err(), "cortado no meio");
        assert_eq!(
            fronteira("POST / HTTP/1.1\r\nContent-Type: multipart/form-data; boundary=\"ab c\"").as_deref(),
            Some("ab c")
        );
        assert_eq!(fronteira("POST / HTTP/1.1\r\nContent-Type: image/jpeg"), None);
    }
    #[test]
    fn paginas() {
        let p = pagina("</script><b>\"");
        assert!(!p.contains("{{") && !p.contains("</script><b>") && p.contains("\\u003c/script>"));
        let c = convite("PC", 47820);
        assert!(!c.contains("{{") && c.contains("47820"));
        assert!(inventar_nome("image/jpeg; x", "1").ends_with(".jpg"));
    }
}
