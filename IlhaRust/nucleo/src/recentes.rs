//! Como o Windows identifica cada programa nas listas de arquivos recentes.

/// O número do arquivo em que os atalhos de um programa ("Nova janela anônima") ficam: um CRC de 64 bits do nome dele.
pub fn numero(id: &str) -> u64 {
    let mut n = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        n ^= b as u64;
        for _ in 0..8 {
            n = if n & 1 == 1 { n >> 1 ^ 0x92C6_4265_D321_39A4 } else { n >> 1 };
        }
    }
    n
}
/// Quem não se apresenta com um nome é conhecido pelo caminho, com as pastas do Windows trocadas pelos números delas.
/// `pastas`: (caminho, número), a mais funda primeiro.
pub fn pelo_caminho(caminho: &str, pastas: &[(String, &str)]) -> String {
    let baixo = caminho.to_lowercase();
    let dela = pastas.iter().find(|(p, _)| !p.is_empty() && baixo.starts_with(&(p.to_lowercase() + "\\")));
    dela.map_or(caminho.to_string(), |(p, g)| format!("{g}{}", &caminho[p.len()..]))
}
/// Onde começa cada tarefa do programa dentro do arquivo dele. O arquivo vem em grupos, cada um com o seu tipo no
/// começo e um sinal no fim; os outros grupos são listas de arquivos ou sites. Os atalhos têm todos o mesmo cabeçalho.
pub fn tarefas(dados: &[u8]) -> Vec<usize> {
    const CABECALHO: [u8; 20] = [0x4C, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    const FIM: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];
    const TAREFAS: [u8; 4] = [2, 0, 0, 0];
    let mut l = vec![];
    let mut grupo = 12; // depois da versão, de quantos grupos são e de um espaço sem uso
    for i in 12..dados.len() {
        let resto = &dados[i..];
        if resto.starts_with(&FIM) {
            grupo = i + FIM.len();
        } else if resto.starts_with(&CABECALHO) && dados[grupo..].starts_with(&TAREFAS) {
            l.push(i);
        }
    }
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numero_do_chrome() {
        assert_eq!(format!("{:x}", numero("Chrome")), "5d696d521de238c3");
    }
    #[test]
    fn caminhos_e_atalhos() {
        let pastas = [(r"C:\Windows\System32".to_string(), "{S}"), (r"C:\Windows".to_string(), "{W}")];
        assert_eq!(pelo_caminho(r"c:\windows\system32\notepad.exe", &pastas), r"{S}\notepad.exe");
        assert_eq!(pelo_caminho(r"C:\WindowsApps\x.exe", &pastas), r"C:\WindowsApps\x.exe");
        let atalho = [0x4C, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
        let mut d = vec![2u8, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];
        for tipo in [0, 2] {
            d.extend([tipo, 0, 0, 0, 1, 0, 0, 0]);
            d.extend(atalho);
            d.extend([7, 7]);
            d.extend([0xAB, 0xFB, 0xBF, 0xBA]);
        }
        assert_eq!(tarefas(&d), [12 + 34 + 8]);
        assert!(tarefas(&d[..30]).is_empty() && tarefas(&[]).is_empty());
    }
}
