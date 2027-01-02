//! A conversa com o navegador do celular: entender o pedido, os nomes de arquivo e a página. A rede é com a ilha.

#[derive(Clone, Debug, PartialEq)]
pub enum Pedido {
    Pagina,
    /// O número do arquivo, e de que byte até qual, se só quer um pedaço.
    Baixar(usize, Option<(u64, Option<u64>)>),
    /// O nome e quantos bytes vêm.
    Receber(String, u64),
}
/// O cabeçalho inteiro. `None` se não é para nós: sem a chave no endereço, nada se abre.
pub fn entender(cabecalho: &str, chave: &str) -> Option<Pedido> {
    let mut linhas = cabecalho.split("\r\n");
    let mut primeira = linhas.next()?.split(' ');
    let (metodo, endereco) = (primeira.next()?, primeira.next()?);
    let resto = endereco.strip_prefix('/')?.strip_prefix(chave).filter(|_| chave.len() >= 16)?.strip_prefix('/')?;
    match metodo {
        "GET" if resto.is_empty() => Some(Pedido::Pagina),
        "GET" => Some(Pedido::Baixar(resto.parse().ok()?, faixa(cabecalho))),
        "POST" => {
            let nome = resto.strip_prefix("enviar?nome=")?;
            Some(Pedido::Receber(nome_seguro(&decodificar(nome)), campo(cabecalho, "content-length")?.parse().ok()?))
        }
        _ => None,
    }
}
/// Uma linha do cabeçalho.
pub fn campo(cabecalho: &str, nome: &str) -> Option<String> {
    let achar = |l: &str| l.split_once(':').filter(|c| c.0.trim().eq_ignore_ascii_case(nome)).map(|c| c.1.trim().to_string());
    cabecalho.split("\r\n").skip(1).find_map(achar)
}
/// De que byte até qual, se só quer um pedaço.
pub fn faixa(cabecalho: &str) -> Option<(u64, Option<u64>)> {
    let r = campo(cabecalho, "range")?;
    let (a, b) = r.strip_prefix("bytes=")?.split_once('-')?;
    Some((a.parse().ok()?, if b.is_empty() { None } else { Some(b.parse().ok()?) }))
}
/// O pedaço pedido, dentro do arquivo: onde começa e quantos bytes. `None` se está fora dele.
pub fn pedaco(p: Option<(u64, Option<u64>)>, tamanho: u64) -> Option<(u64, u64)> {
    match p {
        None => Some((0, tamanho)),
        Some((a, b)) => {
            let fim = b.unwrap_or(u64::MAX).min(tamanho.checked_sub(1)?);
            (a <= fim).then(|| (a, fim - a + 1))
        }
    }
}
pub fn decodificar(t: &str) -> String {
    let (b, mut r, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = |n: usize| b.get(n).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(a), Some(c)) => {
                r.push((a * 16 + c) as u8);
                i += 3;
            }
            (c, ..) => {
                r.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&r).into_owned()
}
/// Só o nome, sem nada que o Windows não aceite ou que leve a outra pasta.
pub fn nome_seguro(nome: &str) -> String {
    let nome = nome.rsplit(['/', '\\']).next().unwrap_or_default();
    // Os que invertem o texto escondem o fim de verdade do nome
    let ruim = |c: char| c.is_control() || "<>:\"|?*".contains(c) || matches!(c, '\u{200E}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let limpo: String = nome.chars().map(|c| if ruim(c) { '_' } else { c }).take(150).collect();
    let limpo = limpo.trim().trim_end_matches(['.', ' ']).to_string();
    let base = limpo.split('.').next().unwrap_or_default().trim().to_uppercase();
    let numerado = |p: &str| base.strip_prefix(p).is_some_and(|r| r.chars().count() == 1);
    match () {
        _ if limpo.is_empty() => "arquivo".into(),
        _ if ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || numerado("COM") || numerado("LPT") => format!("_{limpo}"),
        _ => limpo,
    }
}
/// "foto.jpg", "foto (2).jpg"...
pub fn nome_livre(nome: &str, existe: impl Fn(&str) -> bool) -> String {
    if !existe(nome) {
        return nome.into();
    }
    let (antes, fim) = nome.rfind('.').filter(|i| *i > 0).map_or((nome, ""), |i| nome.split_at(i));
    (2..).map(|n| format!("{antes} ({n}){fim}")).find(|n| !existe(n)).unwrap_or_default()
}
/// Para o cabeçalho que diz o nome de um download.
pub fn codificar(nome: &str) -> String {
    let um = |b: u8| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            (b as char).to_string()
        } else {
            format!("%{b:02X}")
        }
    };
    nome.bytes().map(um).collect()
}
fn escapar(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Um endereço da rede de casa ou da empresa?
pub fn de_casa(ip: [u8; 4]) -> bool {
    matches!(ip, [10, ..] | [192, 168, ..] | [172, 16..=31, ..])
}

/// O que o celular mostra. `arquivos`: o nome e o tamanho por extenso.
pub fn pagina(arquivos: &[(String, String)]) -> String {
    let lista: String = arquivos
        .iter()
        .enumerate()
        .map(|(i, (n, t))| format!("<a href=\"{i}\" download=\"{0}\"><span>{0}</span><small>{t}</small></a>", escapar(n)))
        .collect();
    let baixar = if lista.is_empty() {
        String::new()
    } else {
        format!("<h2>Baixar do PC</h2>{lista}")
    };
    PAGINA.replace("{{lista}}", &baixar)
}
const PAGINA: &str = r#"<!doctype html><html lang="pt-BR"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Gili</title>
<style>:root{color-scheme:light dark}*{box-sizing:border-box}body{margin:0 auto;max-width:560px;padding:28px 20px;font:17px/1.4 system-ui,sans-serif;background:light-dark(#f2f5f5,#0e1416);color:light-dark(#10262b,#e9f1f2)}
h1{font-size:30px;margin:0 0 4px}h2{font-size:18px;margin:32px 0 10px}p{margin:0;opacity:.75}
a,label{display:flex;justify-content:space-between;align-items:center;gap:16px;padding:17px 18px;margin-bottom:10px;border-radius:16px;background:light-dark(#fff,#1a2326);color:inherit;text-decoration:none}
a span{overflow-wrap:anywhere;font-weight:600}small{white-space:nowrap;opacity:.7}label{justify-content:center;background:#1f7a8c;color:#fff;font-weight:600}label:focus-within{outline:3px solid light-dark(#10262b,#e9f1f2);outline-offset:3px}
input{position:absolute;opacity:0;width:1px;height:1px}li{list-style:none;padding:10px 2px}ul{padding:0;margin:14px 0}progress{width:100%;height:8px;accent-color:#1f7a8c}</style>
<h1>Gili</h1><p>Direto com o seu PC, pela mesma rede.</p>{{lista}}
<h2>Mandar para o PC</h2><label>Escolher arquivos<input type="file" multiple id="f"></label><p>Vão para a pasta Downloads.</p><ul id="l" aria-live="polite"></ul>
<script>const f=document.getElementById('f'),l=document.getElementById('l');f.onchange=async()=>{for(const a of [...f.files]){const i=document.createElement('li'),n=document.createElement('div'),p=document.createElement('progress');n.textContent=a.name;p.max=1;p.value=0;i.append(n,p);l.prepend(i);
await new Promise(r=>{const x=new XMLHttpRequest();x.open('POST','enviar?nome='+encodeURIComponent(a.name));x.upload.onprogress=e=>{if(e.total)p.value=e.loaded/e.total};x.onload=()=>{p.remove();n.textContent=a.name+(x.status==200?': chegou no PC':': não deu certo');r()};x.onerror=()=>{p.remove();n.textContent=a.name+': a conexão caiu';r()};x.send(a)})}f.value=''}</script></html>"#;

#[cfg(test)]
mod testes {
    use super::*;
    const C: &str = "0123456789abcdef";
    #[test]
    fn pedidos() {
        let e = |t: &str| entender(&format!("{t}\r\nHost: x"), C);
        assert_eq!(e("GET /0123456789abcdef/ HTTP/1.1"), Some(Pedido::Pagina));
        assert_eq!(e("GET /0123456789abcdef/2 HTTP/1.1\r\nRange: bytes=5-"), Some(Pedido::Baixar(2, Some((5, None)))));
        assert_eq!(
            e("POST /0123456789abcdef/enviar?nome=f%C3%A9rias%2F..%2Fa.jpg HTTP/1.1\r\ncontent-length: 12"),
            Some(Pedido::Receber("a.jpg".into(), 12))
        );
        for ruim in [
            "GET / HTTP/1.1",
            "GET /0123456789abcdeX/ HTTP/1.1",
            "GET /0123456789abcdef/../x HTTP/1.1",
            "",
            "POST /0123456789abcdef/enviar?nome=a HTTP/1.1",
        ] {
            assert_eq!(e(ruim), None, "{ruim}");
        }
        assert_eq!(entender("GET // HTTP/1.1", ""), None, "sem chave nada se abre");
    }
    #[test]
    fn nomes() {
        for (de, para) in [
            (r"..\..\Windows\a.exe", "a.exe"),
            ("a:b?.txt", "a_b_.txt"),
            ("con.txt", "_con.txt"),
            ("com1", "_com1"),
            ("comida.png", "comida.png"),
            ("..", "arquivo"),
            ("foto\u{202E}gpj.exe", "foto_gpj.exe"),
            ("x. . ", "x"),
        ] {
            assert_eq!(nome_seguro(de), para);
        }
        assert_eq!(nome_livre("a.b.jpg", |n| ["a.b.jpg", "a.b (2).jpg"].contains(&n)), "a.b (3).jpg");
        assert_eq!(codificar("é 1.txt"), "%C3%A9%201.txt");
    }
    #[test]
    fn pedacos() {
        assert_eq!(pedaco(None, 0), Some((0, 0)));
        assert_eq!(pedaco(Some((2, Some(4))), 10), Some((2, 3)));
        assert_eq!(pedaco(Some((2, Some(400))), 10), Some((2, 8)));
        assert_eq!(
            (pedaco(Some((10, None)), 10), pedaco(Some((0, None)), 0), pedaco(Some((5, Some(2))), 10)),
            (None, None, None)
        );
    }
    #[test]
    fn a_pagina_nao_deixa_o_nome_virar_codigo() {
        let p = pagina(&[("<script>\"x".into(), "1 MB".into())]);
        assert!(p.contains("&lt;script&gt;&quot;x") && !p.contains("<script>\"x"));
        assert!(!pagina(&[]).contains("Baixar do PC"));
        assert!(de_casa([172, 20, 0, 1]) && !de_casa([172, 32, 0, 1]) && !de_casa([8, 8, 8, 8]));
    }
}
