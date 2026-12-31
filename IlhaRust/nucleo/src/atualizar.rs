//! As atualizações: o que cada versão publicada traz e o que falta aqui. Baixar e trocar é com a ilha.
use serde::{Deserialize, Serialize};

/// O versao.json que acompanha cada versão, publicada ou instalada.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Versao {
    pub versao: u32,
    pub novidades: Vec<String>,
    pub partes: Vec<Parte>,
    /// Todos os arquivos do programa, a partir da pasta dele.
    pub arquivos: Vec<String>,
}
/// Um dos pacotes. O do .NET é grande e quase nunca muda: só vem quando o conteúdo é outro.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Parte {
    pub arquivo: String,
    pub tamanho: u64,
    pub sha256: String,
    /// Muda só quando muda algum arquivo lá dentro.
    pub conteudo: String,
}
const MAIOR: u64 = 600 << 20;

/// `None` se algo ali não parece certo: melhor não atualizar.
pub fn ler(texto: &str) -> Option<Versao> {
    let v: Versao = serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok()?;
    let simples = |n: &str| !n.is_empty() && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    let parte = |p: &Parte| {
        let hash = p.sha256.len() == 64 && p.sha256.chars().all(|c| c.is_ascii_hexdigit());
        simples(&p.arquivo) && hash && !p.conteudo.is_empty() && (1..=MAIOR).contains(&p.tamanho)
    };
    let certo = v.versao > 0 && !v.partes.is_empty() && v.partes.iter().all(parte);
    (certo && !v.arquivos.is_empty() && v.arquivos.iter().all(|a| seguro(a))).then_some(v)
}
/// Um caminho que não sai da pasta do programa.
pub fn seguro(caminho: &str) -> bool {
    !caminho.contains(':') && caminho.split(['\\', '/']).all(|p| !p.is_empty() && !p.starts_with('.') && !p.ends_with(['.', ' ']))
}
/// Os pacotes que é preciso baixar.
pub fn faltam<'a>(aqui: &Versao, nova: &'a Versao) -> Vec<&'a Parte> {
    nova.partes.iter().filter(|p| !aqui.partes.iter().any(|a| a.conteudo == p.conteudo)).collect()
}
/// Arquivos nossos que a versão nova não tem mais.
pub fn sobras(aqui: &Versao, nova: &Versao) -> Vec<String> {
    let igual = |a: &str, b: &str| a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"));
    aqui.arquivos
        .iter()
        .filter(|a| seguro(a) && !nova.arquivos.iter().any(|n| igual(a, n)))
        .cloned()
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    fn versao(n: u32, partes: &[&str], arquivos: &[&str]) -> Versao {
        let partes = partes.iter().map(|c| Parte {
            arquivo: format!("gili-{}.zip", &c[..3]),
            tamanho: 10,
            sha256: "a".repeat(64),
            conteudo: c.to_string(),
        });
        Versao {
            versao: n,
            partes: partes.collect(),
            arquivos: arquivos.iter().map(|a| a.to_string()).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn so_baixa_o_que_mudou() {
        let (a, b) = (versao(1, &["app1", "net1"], &["a"]), versao(2, &["app2", "net1"], &["a"]));
        assert_eq!(faltam(&a, &b).iter().map(|p| p.conteudo.as_str()).collect::<Vec<_>>(), ["app2"]);
        assert_eq!(faltam(&Versao::default(), &b).len(), 2, "compilada em casa: vem tudo");
    }
    #[test]
    fn o_que_saiu_do_programa_sai_da_pasta() {
        let (a, b) = (versao(1, &["app1"], &["Velha.dll", "pt/x.dll", "..\\fora.dll"]), versao(2, &["app2"], &["PT\\X.dll"]));
        assert_eq!(sobras(&a, &b), ["Velha.dll"]);
    }
    #[test]
    fn arquivo_estranho_nao_vale() {
        let t = |v: &Versao| ler(&serde_json::to_string(v).unwrap()).is_some();
        let boa = versao(3, &["app1"], &["Ilha.exe", "pt-BR\\a.dll"]);
        assert!(t(&boa));
        for ruim in ["..\\x", "C:\\x", "\\x", "a\\..\\b", ""] {
            assert!(!t(&versao(3, &["app1"], &[ruim])), "{ruim}");
        }
        let mudada = |f: fn(&mut Parte)| {
            let mut v = boa.clone();
            f(&mut v.partes[0]);
            v
        };
        assert!(!t(&mudada(|p| p.arquivo = "../x.zip".into())));
        assert!(!t(&mudada(|p| p.sha256 = "abc".into())));
        assert!(!t(&mudada(|p| p.tamanho = 0)));
        assert!(!t(&versao(0, &["app1"], &["a"])));
        assert!(ler("<html>").is_none());
    }
}
