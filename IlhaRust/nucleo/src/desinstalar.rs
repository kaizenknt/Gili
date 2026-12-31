//! Qual entrada da lista de programas instalados do Windows é a de um app, e como chamar o desinstalador dela.
use crate::iniciar::simples;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrada {
    pub nome: String,
    /// Onde foi instalado, o arquivo do ícone e o comando. Os dois primeiros podem faltar.
    pub pasta: String,
    pub icone: String,
    pub comando: String,
}
/// `alvo`: o executável do app, se se sabe. Na dúvida, `None`: abrir o desinstalador errado seria pior.
pub fn achar<'a>(todas: &'a [Entrada], nome: &str, alvo: &str) -> Option<&'a Entrada> {
    let limpo = |c: &str| c.trim().trim_matches('"').trim_end_matches('\\').to_lowercase();
    let (n, alvo) = (simples(nome.trim()), limpo(alvo));
    if let Some(e) = todas.iter().find(|e| simples(e.nome.trim()) == n) {
        return Some(e);
    }
    if !alvo.is_empty() {
        // O ícone vem como "arquivo,0"
        let arquivo = |i: &str| {
            limpo(
                i.rsplit_once(',')
                    .filter(|p| p.1.trim().trim_start_matches('-').chars().all(|c| c.is_ascii_digit()))
                    .map_or(i, |p| p.0),
            )
        };
        if let Some(e) = todas.iter().find(|e| !e.icone.is_empty() && arquivo(&e.icone) == alvo) {
            return Some(e);
        }
        // Dentro da pasta de um só programa: `C:\Program Files` não conta
        let dentro = |e: &&Entrada| {
            let p = limpo(&e.pasta);
            p.matches('\\').count() >= 2 && alvo.strip_prefix(&p).is_some_and(|r| r.starts_with('\\'))
        };
        if let Some(e) = todas.iter().filter(dentro).max_by_key(|e| limpo(&e.pasta).len()) {
            return Some(e);
        }
    }
    // "7-Zip" e "7-Zip 24.08 (x64)", se só um começa assim
    let comeca = |e: &&Entrada| {
        simples(&e.nome)
            .strip_prefix(&n)
            .is_some_and(|r| r.trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '(' || c == 'v') && r.starts_with(' '))
    };
    let mut l = todas.iter().filter(comeca);
    let um = l.next().filter(|_| n.len() >= 3)?;
    l.next().is_none().then_some(um)
}
/// O programa e os argumentos de um comando do registro, que pode vir sem aspas mesmo com espaços no caminho.
pub fn separar(comando: &str) -> Option<(String, String)> {
    let c = comando.trim();
    let (programa, resto) = if let Some(r) = c.strip_prefix('"') {
        r.split_once('"')?
    } else {
        let i = c.to_ascii_lowercase().find(".exe").map(|i| i + 4).or_else(|| c.find(' ')).unwrap_or(c.len());
        c.split_at(i)
    };
    let resto = resto.trim();
    let msi = programa.to_lowercase().trim_end_matches(".exe").ends_with("msiexec");
    // `/I` abre o "alterar ou remover"; `/X` vai direto
    let resto = if msi {
        resto.replacen("/I{", "/X{", 1).replacen("/i{", "/X{", 1)
    } else {
        resto.into()
    };
    (!programa.is_empty()).then(|| (programa.to_string(), resto))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_a_certa() {
        let e = |nome: &str, pasta: &str, icone: &str| Entrada {
            nome: nome.into(),
            pasta: pasta.into(),
            icone: icone.into(),
            comando: "x".into(),
        };
        let l = [
            e("7-Zip 24.08 (x64)", "", ""),
            e("Discord", r"C:\Users\x\AppData\Local\Discord", ""),
            e("Jogo Grande", r"D:\Jogos\Grande\", ""),
            e("Genérico", r"C:\Program Files", ""),
            e("Editor 1.0", "", r#""C:\Program Files\Ed\ed.exe",0"#),
            e("Python 3.11", "", ""),
            e("Python 3.12", "", ""),
        ];
        let a = |n: &str, alvo: &str| achar(&l, n, alvo).map(|e| e.nome.as_str());
        assert_eq!((a("discord", ""), a("7-Zip", "")), (Some("Discord"), Some("7-Zip 24.08 (x64)")));
        assert_eq!(a("Grande", r"D:\Jogos\Grande\bin\jogo.exe"), Some("Jogo Grande"));
        assert_eq!(a("Ed", r"C:\Program Files\Ed\ed.exe"), Some("Editor 1.0"));
        assert_eq!((a("Python", ""), a("Outro", r"C:\Program Files\Outro\o.exe"), a("Dis", "")), (None, None, None));
    }
    #[test]
    fn comandos() {
        let s = |c: &str| separar(c).map(|(a, b)| format!("{a}|{b}"));
        assert_eq!(s(r#""C:\a b\u.exe" /S"#).as_deref(), Some(r"C:\a b\u.exe|/S"));
        assert_eq!(s(r"C:\a b\unins000.exe /x").as_deref(), Some(r"C:\a b\unins000.exe|/x"));
        assert_eq!(s("MsiExec.exe /I{AB-1}").as_deref(), Some("MsiExec.exe|/X{AB-1}"));
        assert_eq!(s(""), None);
    }
}
