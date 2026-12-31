//! O selo de avisos em cima do ícone de um programa no dock: de onde sai o número e quando ele some.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selo {
    #[default]
    Nenhum,
    /// Há algo novo, sem dizer quanto.
    Ponto,
    Numero(u32),
    /// O desenho que o próprio programa mandou, pela série dele.
    Desenho(u32),
}
impl Selo {
    pub fn numero(n: u32) -> Selo {
        if n == 0 {
            Selo::Nenhum
        } else {
            Selo::Numero(n)
        }
    }
    pub fn texto(self) -> Option<String> {
        match self {
            Selo::Numero(n) if n > 99 => Some("99+".into()),
            Selo::Numero(n) => Some(n.to_string()),
            _ => None,
        }
    }
}
/// "(3) WhatsApp" e "(12+) Fulano": quantas estão por ler.
pub fn no_titulo(titulo: &str) -> Option<u32> {
    let dentro = titulo.trim_start().strip_prefix('(')?.split_once(')')?.0;
    dentro.strip_suffix('+').unwrap_or(dentro).parse().ok().filter(|n| (1..100_000).contains(n))
}
/// O que um app da Loja pede ao Windows: `<badge value="3"/>`, ou um desenho em vez do número.
pub fn no_xml(xml: &str) -> Option<Selo> {
    let depois = xml.split_once("<badge")?.1.split_once("value")?.1.trim_start().strip_prefix('=')?.trim_start();
    let aspas = depois.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let valor = depois[1..].split(aspas).next()?.trim();
    Some(match (valor.parse::<u32>(), valor) {
        (Ok(n), _) => Selo::numero(n),
        (_, "alert" | "attention" | "newMessage" | "activity" | "alarm" | "error") => Selo::Ponto,
        _ => Selo::Nenhum, // "none" e os de estado, como "available" e "playing"
    })
}
/// O que um aviso diz: o título e o resto, já sem o que é do formato.
pub fn textos(xml: &str) -> Option<(String, String)> {
    let mut l = vec![];
    for parte in xml.split("<text").skip(1) {
        let Some((atributos, resto)) = parte.split_once('>') else { continue };
        if atributos.trim_end().ends_with('/') || atributos.contains("attribution") {
            continue;
        }
        let t = resto.split("</text>").next().unwrap_or_default();
        let t = desescapar(t.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>"));
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() {
            l.push(t);
        }
    }
    let titulo = (!l.is_empty()).then(|| l.remove(0))?;
    Some((titulo, l.join(" · ")))
}
/// O código de uso único de um aviso: "Seu código é 123 456", "G-481516 é seu código do Google".
pub fn codigo(titulo: &str, texto: &str) -> Option<String> {
    const FALA_DE_CODIGO: [&str; 12] = [
        "codigo",
        "code",
        "verifica",
        "otp",
        "2fa",
        "senha",
        "autentica",
        "authenticat",
        "passcode",
        "login",
        "acesso",
        "token",
    ];
    // Quantias, pedidos e prazos têm números parecidos
    const OUTRA_COISA: [&str; 9] = ["r$", "us$", "pedido", "rastre", "fatura", "boleto", "desconto", "cupom", "cep"];
    let tudo = format!("{titulo} {texto}");
    let simples = crate::iniciar::simples(&tudo);
    if !FALA_DE_CODIGO.iter().any(|p| simples.contains(p)) || OUTRA_COISA.iter().any(|p| simples.contains(p)) {
        return None;
    }
    let palavras: Vec<&str> = tudo.split_whitespace().map(|p| p.trim_matches(|c: char| !c.is_alphanumeric())).collect();
    let numeros = |p: &str, n: std::ops::RangeInclusive<usize>| n.contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit());
    let mut fracos = vec![];
    for (i, p) in palavras.iter().enumerate() {
        // "123 456" e "123-456"
        if numeros(p, 3..=3) && palavras.get(i + 1).is_some_and(|q| numeros(q, 3..=3)) {
            return Some(format!("{p}{}", palavras[i + 1]));
        }
        if let Some((a, b)) = p.split_once('-') {
            if numeros(a, 3..=4) && numeros(b, 3..=4) {
                return Some(format!("{a}{b}"));
            }
            if a.len() <= 2 && numeros(b, 5..=8) {
                return Some(b.into());
            }
        }
        if numeros(p, 5..=8) {
            return Some(p.to_string());
        }
        // Quatro números podem ser um ano ou uma hora: só servem se não houver outro
        if numeros(p, 4..=4) && !(p.starts_with("19") || p.starts_with("20")) {
            fracos.push(p.to_string());
        }
        // "AB12CD": tudo maiúsculo, com números no meio
        let misto =
            (5..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && p.chars().filter(|c| c.is_ascii_digit()).count() >= 2;
        if misto {
            return Some(p.to_string());
        }
    }
    (fracos.len() == 1).then(|| fracos.remove(0))
}
/// O nome de quem usa o microfone, como o Windows anota: `C:#Program Files#Discord#Discord.exe` ou a família do pacote.
pub fn quem_usa(anotado: &str) -> String {
    nome_de_quem(&anotado.replace('#', "\\"))
}
/// O que um clique num aviso faz, além de abrir o programa: levar à conversa de que ele fala.
#[derive(Clone, Debug, PartialEq)]
pub enum Clique {
    /// Isto é entregue ao programa.
    Argumentos(String),
    /// O aviso não diz nada, mas tem um nome. Os programas feitos com Electron, como o Discord, sabem por ele.
    Nome(String),
    Endereco(String),
}
pub fn clique(xml: &str, nome: &str) -> Option<Clique> {
    let marca = ate_o_fim(xml.split_once("<toast")?.1)?;
    let abre = atributo(marca, "launch").filter(|l| !l.is_empty());
    match (atributo(marca, "activationType").as_deref(), abre) {
        // Só páginas: outro tipo de endereço poderia mandar o Windows fazer qualquer coisa
        (Some("protocol"), Some(l)) => (l.starts_with("https://") || l.starts_with("http://")).then_some(Clique::Endereco(l)),
        (Some("protocol"), None) => None,
        (_, Some(l)) => Some(Clique::Argumentos(l)),
        // Estes sinais separam os campos do recado, e um nome com eles chegaria partido
        _ => (!nome.is_empty() && !nome.contains(['&', '='])).then(|| Clique::Nome(nome.into())),
    }
}
/// Um aviso em que dá para responder: o que mandar de volta ao programa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resposta {
    /// O campo em que se escreve, e o que ele diz enquanto está vazio.
    pub campo: String,
    pub dica: String,
    /// O que o botão de enviar manda junto.
    pub argumentos: String,
    /// Todos os campos do aviso e o que cada um já trazia.
    pub campos: Vec<(String, String)>,
}
pub fn resposta(xml: &str) -> Option<Resposta> {
    let todas = |nome: &'static str| xml.split(nome).skip(1).filter(|p| p.starts_with(|c: char| c.is_whitespace())).filter_map(ate_o_fim);
    let campos: Vec<(String, String)> = todas("<input")
        .filter_map(|t| Some((atributo(t, "id")?, atributo(t, "defaultInput").unwrap_or_default())))
        .collect();
    let texto = todas("<input").find(|t| atributo(t, "type").as_deref() == Some("text"))?;
    let campo = atributo(texto, "id")?;
    let botao = todas("<action").find(|t| atributo(t, "hint-inputId").as_ref() == Some(&campo))?;
    // Só o que é entregue ao programa: um que abre um endereço não leva o texto
    let tipo = atributo(botao, "activationType").unwrap_or_default();
    matches!(tipo.as_str(), "" | "foreground" | "background").then(|| Resposta {
        dica: atributo(texto, "placeHolderContent").unwrap_or_default(),
        argumentos: atributo(botao, "arguments").unwrap_or_default(),
        campo,
        campos,
    })
}
/// Os atributos de uma marca: até o `>` que não está entre aspas.
fn ate_o_fim(t: &str) -> Option<&str> {
    let mut aspas = None;
    for (i, c) in t.char_indices() {
        match (aspas, c) {
            (None, '>') => return Some(&t[..i]),
            (None, '"' | '\'') => aspas = Some(c),
            (Some(a), c) if a == c => aspas = None,
            _ => {}
        }
    }
    None
}
fn atributo(marca: &str, nome: &str) -> Option<String> {
    let mut resto = marca;
    loop {
        let (chave, depois) = resto.split_once('=')?;
        let depois = depois.trim_start();
        let aspas = depois.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (valor, fim) = depois[1..].split_once(aspas)?;
        if chave.trim() == nome {
            return Some(desescapar(valor));
        }
        resto = fim;
    }
}
fn desescapar(t: &str) -> String {
    let mut s = String::new();
    let mut resto = t;
    while let Some(i) = resto.find('&') {
        s.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto.find(';').filter(|f| *f <= 10);
        let nome = fim.map_or("", |f| &resto[1..f]);
        let c = match nome {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n => n.strip_prefix('#').and_then(|n| n.parse().ok()).and_then(char::from_u32),
        };
        s.push(c.unwrap_or('&'));
        resto = &resto[if c.is_some() { fim.map_or(1, |f| f + 1) } else { 1 }..];
    }
    s + resto
}
/// O nome para mostrar quando o programa não está na lista: `com.squirrel.Discord.Discord` vira "Discord".
pub fn nome_de_quem(id: &str) -> String {
    let fim = id.split('!').next().unwrap_or(id).split('_').next().unwrap_or(id);
    let fim = fim.rsplit(['\\', '/']).next().unwrap_or(fim);
    let fim = fim.strip_suffix(".exe").unwrap_or(fim);
    fim.rsplit('.').next().unwrap_or(fim).to_string()
}
/// O nome com que o programa manda avisos é o deste caminho? Os da Loja têm o endereço igual; os outros costumam
/// terminar com o nome do arquivo, como `com.squirrel.Discord.Discord`.
pub fn e_dele(nome: &str, caminho: &str) -> bool {
    const LOJA: &str = "shell:appsfolder\\";
    let (nome, caminho) = (nome.to_lowercase(), caminho.to_lowercase());
    if let Some(endereco) = caminho.strip_prefix(LOJA) {
        return endereco == nome;
    }
    let arquivo = caminho.rsplit('\\').next().unwrap_or_default();
    let Some(curto) = arquivo.strip_suffix(".exe").filter(|c| !c.is_empty()) else {
        return false;
    };
    // Alguns usam o próprio caminho como nome
    nome == caminho || nome.rsplit('\\').next() == Some(arquivo) || nome.rsplit('.').next() == Some(curto)
}
/// Num navegador, o número do título é de um site qualquer, e os avisos também.
pub fn e_navegador(caminho: &str) -> bool {
    const TODOS: [&str; 7] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "explorer.exe"];
    let caminho = caminho.to_lowercase();
    TODOS.iter().any(|n| caminho.rsplit('\\').next() == Some(n))
}

/// Quanto falta para um programa terminar, no ícone dele. As mensagens que ele manda à barra de tarefas são duas: o
/// quanto, de 0 a 65534, e o estado, com os números de `TBPFLAG`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Andamento {
    /// De 0 a 100.
    pub parte: u8,
    /// Parou ou deu erro.
    pub parado: bool,
    ligado: bool,
}
impl Andamento {
    const TUDO: isize = 65534;

    pub fn andou(&mut self, l: isize) {
        // De dois em dois: o desenho não muda com menos que isso
        self.parte = (l.clamp(0, Self::TUDO) * 50 / Self::TUDO * 2) as u8;
        self.ligado = true;
    }
    pub fn estado(&mut self, l: isize) {
        const SEM_NUMERO: isize = 1;
        const NORMAL: isize = 2;
        const ERRO: isize = 4;
        const PAUSA: isize = 8;
        match l {
            NORMAL => (self.ligado, self.parado) = (true, false),
            ERRO | PAUSA => (self.ligado, self.parado) = (true, true),
            SEM_NUMERO => self.ligado = false, // sem saber quanto falta, não há o que mostrar
            _ => *self = Andamento::default(),
        }
    }
    pub fn a_mostra(self) -> Option<Andamento> {
        self.ligado.then_some(self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_que_o_aviso_diz() {
        let x = r#"<toast><visual><binding template="ToastGeneric"><text>Ana &amp; Bia</text><text hint-wrap="1">oi &lt;3
            tudo bem? &#x1F600; R&D</text><text placement="attribution">via Site</text><image src="a.png"/></binding></visual></toast>"#;
        assert_eq!(textos(x), Some(("Ana & Bia".into(), "oi <3 tudo bem? \u{1F600} R&D".into())));
        assert_eq!(
            (textos("<toast/>"), textos("<text id='1'/><text>só</text>")),
            (None, Some(("só".into(), String::new())))
        );
        assert_eq!(nome_de_quem("com.squirrel.Discord.Discord"), "Discord");
        assert_eq!(nome_de_quem("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsAppDesktop");
        assert_eq!(nome_de_quem(r"C:\x\Coisa.exe"), "Coisa");
    }

    #[test]
    fn codigos_de_uso_unico() {
        let c = |t: &str, x: &str| codigo(t, x);
        for (t, x, certo) in [
            ("Google", "G-481516 é seu código de verificação do Google", "481516"),
            ("WhatsApp", "Seu código do WhatsApp: 123-456. Não compartilhe", "123456"),
            ("Steam", "Seu código de acesso é KD7F2", "KD7F2"),
            ("Banco", "Código: 0042", "0042"),
            ("Discord", "Your verification code is 998 877", "998877"),
            ("Login", "Use 73921 para entrar, válido em 2026", "73921"),
        ] {
            assert_eq!(c(t, x).as_deref(), Some(certo), "{x}");
        }
        for (t, x) in [
            ("Ana", "te vejo às 1530 no 48151"),
            ("Loja", "Seu código de rastreio 48151623 do pedido"),
            ("Loja", "cupom com código 50505"),
            ("Aula", "o código do projeto ficou pronto em 2026"),
            ("Jogo", "senha 1234 ou 5678"),
        ] {
            assert_eq!(c(t, x), None, "{x}");
        }
        assert_eq!(quem_usa(r"C:#Users#x#Discord#app-1.0#Discord.exe"), "Discord");
        assert_eq!(quem_usa("5319275A.WhatsAppDesktop_cv1g1gvanyjgm"), "WhatsAppDesktop");
    }
    #[test]
    fn para_onde_o_clique_leva() {
        let texto = |t: &str| Some(Clique::Argumentos(t.into()));
        assert_eq!(clique(r#"<toast launch="chat=7&amp;x=1"><visual/></toast>"#, "a"), texto("chat=7&x=1"));
        assert_eq!(clique("<toast><visual/></toast>", "7c1e"), Some(Clique::Nome("7c1e".into())));
        assert_eq!(clique("<toast/>", "a=b"), None);
        assert_eq!(clique(r#"<toast activationType="protocol" launch="calc:"/>"#, "a"), None);
        assert_eq!(
            clique(r#"<toast activationType="protocol" launch="https://a.b"/>"#, ""),
            Some(Clique::Endereco("https://a.b".into()))
        );
    }
    #[test]
    fn da_para_responder() {
        let x = r#"<toast launch="a=1&amp;b=2"><visual><binding><text>Ana</text></binding></visual><actions>
            <input id="caixa" type="text" placeHolderContent="Escreva &gt; aqui"/><input id='quando' type='selection' defaultInput='1'/>
            <action content="Curtir" arguments="curtir" activationType="background"/>
            <action content='Enviar' arguments='id=3&amp;x="y"' activationType="background" hint-inputId="caixa"/></actions></toast>"#;
        let r = resposta(x).unwrap();
        assert_eq!(
            (r.campo.as_str(), r.dica.as_str(), r.argumentos.as_str()),
            ("caixa", "Escreva > aqui", "id=3&x=\"y\"")
        );
        assert_eq!(r.campos, [("caixa".into(), String::new()), ("quando".into(), "1".into())]);
        assert!(resposta("<toast/>").is_none() && resposta("<input id='a' type='text'/>").is_none() && resposta("<input id=\"a").is_none());
        assert!(resposta(&x.replace(r#""background" hint"#, r#""protocol" hint"#)).is_none());
    }
    #[test]
    fn quanto_falta() {
        let mut a = Andamento::default();
        assert_eq!(a.a_mostra(), None);
        a.estado(1);
        assert_eq!(a.a_mostra(), None);
        a.andou(32767);
        assert_eq!(a.a_mostra().map(|a| (a.parte, a.parado)), Some((50, false)));
        a.estado(8);
        a.andou(999_999);
        assert_eq!((a.parte, a.parado), (100, true));
        a.estado(0);
        assert_eq!(a, Andamento::default());
    }
    #[test]
    fn titulos() {
        assert_eq!((no_titulo("(3) WhatsApp"), no_titulo("(12+) Discord | #geral")), (Some(3), Some(12)));
        for t in ["WhatsApp", "(novo) x", "() x", "(0) x", "f(3) = 9", "(3"] {
            assert_eq!(no_titulo(t), None, "{t}");
        }
    }
    #[test]
    fn selos_da_loja() {
        assert_eq!(no_xml(r#"<?xml version="1.0"?><badge value="7"/>"#), Some(Selo::Numero(7)));
        assert_eq!(no_xml("<badge version='1' value = '0' />"), Some(Selo::Nenhum));
        assert_eq!(
            (no_xml(r#"<badge value="newMessage"/>"#), no_xml(r#"<badge value="none"/>"#)),
            (Some(Selo::Ponto), Some(Selo::Nenhum))
        );
        assert_eq!((no_xml("<toast/>"), no_xml("<badge value=")), (None, None));
        assert_eq!((Selo::Numero(150).texto().as_deref(), Selo::Ponto.texto()), (Some("99+"), None));
    }
    #[test]
    fn de_quem_e_o_aviso() {
        let zap = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
        assert!(e_dele(zap, &format!(r"shell:AppsFolder\{zap}")));
        assert!(e_dele("com.squirrel.Discord.Discord", r"C:\Users\x\AppData\Local\Discord\app-1.0\Discord.exe"));
        assert!(e_dele(r"{6D809377-6AF0}\Steam\steam.exe", r"C:\Program Files (x86)\Steam\steam.exe"));
        assert!(!e_dele("com.squirrel.Discord.Discord", r"C:\x\DiscordCanary.exe") && !e_dele("", r"C:\x\") && !e_dele("", ""));
        assert!(e_navegador(r"C:\x\Chrome.exe") && !e_navegador(r"C:\x\Discord.exe"));
    }
}
