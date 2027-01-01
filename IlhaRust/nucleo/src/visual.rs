//! O visual da pessoa num código curto, que se copia e cola. Só a cara: nada de apps, caminhos ou dados dela.
use serde_json::{json, Map, Value};

const COMECO: &str = "gili-1:";
#[derive(Clone, Copy)]
enum Tipo {
    Texto,
    Cor,
    Chave,
    Numero(i64, i64),
}
use Tipo::*;
/// A ordem é a do código: uma chave nova só entra no fim.
const CHAVES: [(&str, Tipo); 21] = [
    ("EstiloAtivo", Texto),
    ("CorDoVidro", Cor),
    ("CorDeDestaque", Cor),
    ("UsarCorDoWindows", Chave),
    ("EstiloIlha", Texto),
    ("Fundo", Texto),
    ("Tamanho", Texto),
    ("Animacao", Texto),
    ("DistanciaTopo", Numero(0, 40)),
    ("DockTamanho", Texto),
    ("DockPosicao", Texto),
    ("DockIconesDeVidro", Chave),
    ("RastroMouse", Texto),
    ("RelogioEstilo", Texto),
    ("RelogioPosicao", Texto),
    ("RelogioData", Chave),
    ("AltTabVisual", Texto),
    ("LetraDaMusica", Texto),
    ("LetraPorPalavra", Chave),
    ("DiscoGirando", Chave),
    ("MusicaTomaConta", Chave),
];
impl Tipo {
    /// Um código pode vir de qualquer um: só passa o que tem a forma certa.
    fn vale(self, v: &Value) -> bool {
        match self {
            Texto => v.as_str().is_some_and(|t| t.len() <= 24 && t.chars().all(|c| c.is_ascii_alphanumeric())),
            Cor => v
                .as_str()
                .is_some_and(|t| t.is_empty() || t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())),
            Chave => v.is_boolean(),
            Numero(a, b) => v.as_i64().is_some_and(|n| (a..=b).contains(&n)),
        }
    }
}
const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// O código do que está no config.json. O que falta vai vazio: vale o de fábrica.
pub fn codigo(config: &Value) -> String {
    let l: Vec<Value> = CHAVES
        .iter()
        .map(|(nome, t)| match &config[*nome] {
            v if t.vale(v) => match v {
                Value::Bool(b) => json!(*b as u8), // mais curto
                v => v.clone(),
            },
            _ => Value::Null,
        })
        .collect();
    let texto = Value::from(l).to_string();
    let mut r = String::from(COMECO);
    for p in texto.as_bytes().chunks(3) {
        let n = p.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - p.len()));
        (0..=p.len()).for_each(|i| r.push(LETRAS[(n >> (18 - 6 * i) & 63) as usize] as char));
    }
    r
}
/// As escolhas de um código. `None` se não é um, ou está cortado.
pub fn ler(texto: &str) -> Option<Map<String, Value>> {
    let c = texto.trim().strip_prefix(COMECO).filter(|c| c.len() <= 2000)?;
    let (mut b, mut n, mut bits) = (vec![], 0u32, 0);
    for l in c.bytes() {
        n = n << 6 | LETRAS.iter().position(|x| *x == l)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            b.push((n >> bits) as u8);
        }
    }
    let l: Vec<Value> = serde_json::from_slice(&b).ok()?;
    let mut r = Map::new();
    for ((nome, t), v) in CHAVES.iter().zip(l) {
        let v = match (t, v.as_u64()) {
            (Chave, Some(n @ 0..=1)) => json!(n == 1),
            _ => v,
        };
        if v.is_null() || t.vale(&v) {
            r.insert((*nome).into(), v);
        }
    }
    r.values().any(|v| !v.is_null()).then_some(r)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn vai_e_volta() {
        let c = json!({"EstiloAtivo": "Mac", "CorDoVidro": "#1A73E8", "UsarCorDoWindows": false, "DistanciaTopo": 6, "RelogioData": true, "DockFixados": ["segredo"]});
        let t = codigo(&c);
        assert!(t.starts_with("gili-1:") && t.len() < 200, "{}", t.len());
        let mut v = ler(&format!("  {t}\n")).unwrap();
        assert!(v["Fundo"].is_null(), "volta ao de fábrica");
        v.retain(|_, v| !v.is_null());
        assert_eq!(
            Value::from(v),
            json!({"EstiloAtivo": "Mac", "CorDoVidro": "#1A73E8", "UsarCorDoWindows": false, "DistanciaTopo": 6, "RelogioData": true})
        );
    }
    #[test]
    fn recusa_o_estranho() {
        assert!(ler("gili-1:").is_none() && ler("gili-1:!!!").is_none() && ler("oi").is_none() && ler("gili-1:AAAA").is_none());
        let t = codigo(&json!({"EstiloAtivo": "Mac"}));
        assert!(ler(&t[..t.len() - 4]).is_none(), "cortado");
        let ruim = codigo(&json!({"EstiloAtivo": "..\\x", "CorDoVidro": "vermelho", "DistanciaTopo": 900, "RelogioData": "sim"}));
        assert!(ler(&ruim).is_none());
    }
}
