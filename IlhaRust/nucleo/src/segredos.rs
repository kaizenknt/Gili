//! Um texto copiado que parece chave de acesso não fica guardado nos copiados da ilha.
//! As regras são poucas e estreitas: um endereço, um commit ou um texto comum não podem sumir por engano.

/// O começo que o serviço dá às chaves dele, e quantas letras vêm depois, no mínimo.
const COMECOS: [(&str, usize); 22] = [
    ("sk-", 20),
    ("sk_live_", 16),
    ("rk_live_", 16),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("github_pat_", 30),
    ("glpat-", 16),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("xapp-", 20),
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("ya29.", 20),
    ("hf_", 30),
    ("npm_", 30),
    ("pypi-", 40),
    ("SG.", 40),
    ("dop_v1_", 40),
];

pub fn parece(texto: &str) -> bool {
    if texto.contains("PRIVATE KEY-----") {
        return true;
    }
    let da_chave = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    texto.split(|c: char| !da_chave(c)).any(|p| {
        let depois = COMECOS.iter().find_map(|(c, n)| p.strip_prefix(c).filter(|r| r.len() >= *n));
        // Palavras com traço ("sk-uma-frase-comprida") não têm números no meio
        depois.is_some_and(|r| r.chars().any(|c| c.is_ascii_digit()) && r.chars().any(|c| c.is_ascii_alphabetic())) || jwt(p)
    })
}
/// Três partes separadas por ponto, e a primeira diz `{"` em base64.
fn jwt(p: &str) -> bool {
    let partes: Vec<&str> = p.split('.').collect();
    partes.len() == 3 && partes[0].starts_with("eyJ") && partes[1].starts_with("eyJ") && partes[2].len() >= 20
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_que_e_chave() {
        let x = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
        for t in [
            format!("sk-proj-{x}"),
            format!("API_KEY=\"ghp_{x}\""),
            format!("export T='xoxb-{x}'\n"),
            "AKIAIOSFODNN7EXAMPLE".into(),
            "-----BEGIN OPENSSH PRIVATE KEY-----\nabc".into(),
            format!("Bearer eyJhbGciOiJI.eyJzdWIiOiIx.{x}"),
        ] {
            assert!(parece(&t), "{t}");
        }
        for t in [
            "https://github.com/a/b/commit/9f8e7d6c5b4a39281706f5e4d3c2b1a0ffeeddcc",
            "sk-uma-frase-bem-comprida-com-tracos",
            "me liga às 15:30, o número é 11 98765-4321",
            "sk-123",
            "eyJ.a.b",
            "",
        ] {
            assert!(!parece(t), "{t}");
        }
    }
}
