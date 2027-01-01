//! A letra da música que está tocando: onde procurar (LRCLIB, de graça e sem conta), como ler o que vem e que linha está
//! sendo cantada. Quem fala com a internet é letra.rs, da ilha.
use crate::iniciar::simples;

/// O nome no arquivo e o dos menus.
pub const OPCOES: [(&str, &str); 3] = [("Nao", "Não mostrar"), ("Aberta", "Com a ilha aberta"), ("Sempre", "Sempre à mostra")];

#[derive(Clone, Debug, PartialEq)]
pub struct Linha {
    /// Quando é cantada, em milissegundos desde o começo.
    pub ms: u64,
    /// Vazio: dali em diante ninguém canta.
    pub texto: String,
    /// Quando cada palavra começa, e quantas letras vêm antes dela. Poucas letras trazem isto.
    pub palavras: Vec<(u64, usize)>,
}
/// O formato LRC: `[mm:ss.xx]texto`, com mais de uma marca quando a linha se repete.
pub fn ler(lrc: &str) -> Vec<Linha> {
    let mut l = vec![];
    let mut antes = 0; // quanto tudo vem mais cedo
    for linha in lrc.lines().take(2000) {
        let (mut resto, mut quando) = (linha.trim(), vec![]);
        while let Some((marca, depois)) = resto.strip_prefix('[').and_then(|r| r.split_once(']')) {
            antes += deslocamento(marca, "offset").or(deslocamento(marca, AJUSTE)).unwrap_or(0);
            quando.extend(marca_de(marca));
            resto = depois;
        }
        // Algumas trazem também o tempo de cada palavra, entre < e >
        let (mut texto, mut palavras) = (String::new(), vec![]);
        for (i, parte) in resto.split('<').enumerate() {
            match parte.split_once('>').filter(|p| i > 0 && marca_de(p.0).is_some()) {
                Some((m, depois)) => {
                    let antes = texto.split_whitespace().map(|p| p.chars().count() + 1).sum::<usize>();
                    palavras.extend(marca_de(m).map(|ms| (ms, antes)));
                    texto.push_str(depois);
                }
                None if i > 0 => texto.extend(["<", parte]),
                None => texto.push_str(parte),
            }
        }
        let texto: String = texto.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
        if quando.len() != 1 {
            palavras.clear(); // repetida: os tempos são só da primeira vez
        }
        l.extend(quando.into_iter().map(|ms| Linha {
            ms,
            texto: texto.clone(),
            palavras: palavras.clone(),
        }));
    }
    for l in &mut l {
        l.ms = l.ms.saturating_add_signed(-antes);
        l.palavras.iter_mut().for_each(|p| p.0 = p.0.saturating_add_signed(-antes));
    }
    l.sort_by_key(|l| l.ms);
    if l.iter().all(|l| l.texto.is_empty()) {
        l.clear();
    }
    l
}
/// A marca que a pessoa põe quando a letra está fora de hora: a gravação que toca pode não ser a mesma da letra.
const AJUSTE: &str = "ilha";
/// De quanto em quanto ela anda, em milissegundos.
pub const PASSO: i64 = 500;
fn deslocamento(marca: &str, nome: &str) -> Option<i64> {
    let (n, v) = marca.split_once(':')?;
    let v = v.trim().trim_start_matches('+').parse().ok()?;
    n.trim().eq_ignore_ascii_case(nome).then_some(v).filter(|v| (-60_000..=60_000).contains(v))
}
fn a_marca(lrc: &str) -> Option<(&str, i64)> {
    let (linha, resto) = lrc.split_once('\n')?;
    Some((resto, deslocamento(linha.trim().strip_prefix('[')?.strip_suffix(']')?, AJUSTE)?))
}
/// Quanto a pessoa já adiantou (ou atrasou, se negativo) esta letra.
pub fn ajuste(lrc: &str) -> i64 {
    a_marca(lrc).map_or(0, |a| a.1)
}
pub fn ajustar(lrc: &str, quanto: i64) -> String {
    let (resto, era) = a_marca(lrc).unwrap_or((lrc, 0));
    match (era + quanto).clamp(-30_000, 30_000) {
        0 => resto.into(),
        n => format!("[{AJUSTE}:{n}]\n{resto}"),
    }
}
fn marca_de(m: &str) -> Option<u64> {
    let (min, s) = m.trim().split_once(':')?;
    let (min, s): (u64, f64) = (min.parse().ok()?, s.replacen(':', ".", 1).parse().ok()?);
    (min < 600 && (0.0..60.0).contains(&s)).then(|| min * 60_000 + (s * 1000.0) as u64)
}
/// O ritmo da linha cantada em `ms`: em que momento quanto dela já foi cantado, de 0 a 1. Sem o tempo de cada palavra,
/// é aproximado: a linha se preenche por igual até perto da próxima, e as que ficam esperando a banda acabam antes.
pub fn ritmo(l: &[Linha], ms: u64) -> Vec<(u64, f32)> {
    let i = l.partition_point(|l| l.ms <= ms);
    let Some(linha) = i.checked_sub(1).map(|i| &l[i]).filter(|l| !l.texto.is_empty()) else {
        return vec![];
    };
    let total = linha.texto.chars().count();
    let proxima = l.get(i).map_or(u64::MAX, |l| l.ms);
    if linha.palavras.len() > 1 && linha.palavras.is_sorted() {
        let mut r: Vec<_> = linha.palavras.iter().map(|p| (p.0.max(linha.ms), (p.1 as f32 / total as f32).min(1.0))).collect();
        let ultima = r.last().map_or(linha.ms, |p| p.0);
        r.push((proxima.min(ultima + 700).max(ultima + 1), 1.0));
        return r;
    }
    let cabe = proxima.saturating_sub(linha.ms);
    let folgado = 700 + 110 * total as u64;
    vec![(linha.ms, 0.0), (linha.ms + (cabe / 100 * 94).min(folgado).max(200), 1.0)]
}
/// A linha cantada em `ms`, a que vem depois e quando a próxima troca acontece.
pub fn agora(l: &[Linha], ms: u64) -> (String, String, Option<u64>) {
    let i = l.partition_point(|l| l.ms <= ms);
    let atual = i.checked_sub(1).map(|i| l[i].texto.clone()).unwrap_or_default();
    let depois = l[i..].iter().find(|l| !l.texto.is_empty()).map(|l| l.texto.clone()).unwrap_or_default();
    (atual, depois, l.get(i).map(|l| l.ms))
}

/// "Música - Remastered 2011" e "Música (feat. X) [Clipe Oficial]" viram "Música".
pub fn titulo_limpo(t: &str) -> String {
    const SOBRAS: [&str; 18] = [
        "remaster", "live", "ao vivo", "version", "versao", "edit", "mix", "feat", "ft.", "acoustic", "acustico", "official", "oficial", "video", "lyric", "audio",
        "clipe", "visuali",
    ];
    let sobra = |p: &str| {
        let p = simples(p);
        SOBRAS.iter().any(|s| p.contains(s))
    };
    let mut s = t.to_string();
    for (abre, fecha) in [('(', ')'), ('[', ']')] {
        while let Some((a, f)) = s.rfind(abre).and_then(|a| Some((a, a + s[a..].find(fecha)?))) {
            if !sobra(&s[a..f]) {
                break;
            }
            s.replace_range(a..=f, "");
        }
    }
    for corte in [" - ", " | "] {
        while let Some(i) = s.rfind(corte).filter(|i| sobra(&s[*i..])) {
            s.truncate(i);
        }
    }
    let s = s.trim();
    if s.is_empty() {
        t.trim().into()
    } else {
        s.into()
    }
}
/// O primeiro de vários ("A, B", "A & B", "A feat. B"), sem o que o YouTube põe no nome do canal.
pub fn primeiro_artista(a: &str) -> String {
    let a = a.trim();
    let a = a.strip_suffix(" - Topic").or(a.strip_suffix("VEVO")).unwrap_or(a);
    let corte = [", ", " & ", " feat. ", " ft. ", " x ", "; ", " / "].iter().filter_map(|s| a.find(s)).min();
    a[..corte.unwrap_or(a.len())].trim().into()
}
/// Os caminhos a pedir no lrclib.net, um depois do outro até um servir. O segundo valor: se a resposta traz várias.
pub fn pedidos(titulo: &str, artista: &str, total_ms: u64) -> Vec<(String, bool)> {
    let c = |t: &str| -> String {
        let t: String = t.trim().chars().take(200).collect();
        t.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    };
    let busca = |t: &str, a: &str| (format!("/api/search?track_name={}&artist_name={}", c(t), c(a)), true);
    let (limpo, primeiro) = (titulo_limpo(titulo), primeiro_artista(artista));
    let mut l = vec![(
        format!("/api/get?track_name={}&artist_name={}&duration={}", c(titulo), c(artista), (total_ms + 500) / 1000),
        false,
    )];
    // Num vídeo o "artista" é quem publicou; quem canta está no título
    if let Some((quem, oque)) = limpo.split_once(" - ") {
        l.push(busca(oque, &primeiro_artista(quem)));
    }
    l.push(busca(&limpo, &primeiro));
    l
}
/// O LRC de uma resposta; entre várias, a de duração mais parecida. `None`: nenhuma serve.
pub fn da_resposta(json: &str, varias: bool, total_ms: u64) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let longe = |v: &serde_json::Value| (v["duration"].as_f64().unwrap_or(0.0) - total_ms as f64 / 1000.0).abs();
    let letra = |v: &serde_json::Value| v["syncedLyrics"].as_str().filter(|t| !ler(t).is_empty()).map(String::from);
    if !varias {
        return letra(&v);
    }
    let servem = v.as_array()?.iter().filter(|v| longe(v) <= 3.0).filter_map(|v| Some((longe(v), letra(v)?)));
    servem.min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
}
/// O nome do arquivo guardado: um número, para a pasta não contar o que a pessoa ouve.
pub fn numero(titulo: &str, artista: &str, total_ms: u64) -> String {
    let t = format!(
        "{}\u{1}{}\u{1}{}",
        titulo.trim().to_lowercase(),
        artista.trim().to_lowercase(),
        (total_ms + 500) / 1000
    );
    let n = t.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{n:016x}")
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn palavra_por_palavra() {
        let l = ler("[offset:500]\n[00:10.00]<00:10.00>Oi <00:11.00>meu <00:12.00>bem\n[00:14.00]outra linha\n[00:15.00]");
        assert_eq!(l[0].texto, "Oi meu bem");
        assert_eq!(l[0].palavras, [(9500, 0), (10500, 3), (11500, 7)]);
        assert_eq!(ritmo(&l, 10_000), [(9500, 0.0), (10500, 0.3), (11500, 0.7), (12200, 1.0)]);
        // Sem os tempos, por igual, e sem passar da próxima linha
        assert_eq!(ritmo(&l, 13_600), [(13500, 0.0), (14440, 1.0)]);
        assert!(ritmo(&l, 20_000).is_empty() && ritmo(&l, 0).is_empty() && ritmo(&[], 5).is_empty());
        let so = ler("[00:10.00]fim");
        assert_eq!(ritmo(&so, 11_000).last(), Some(&(10_000 + 700 + 330, 1.0)));
    }

    #[test]
    fn linhas_no_tempo_certo() {
        let l = ler("[ti:X]\n[00:10.50]um  dois\n[00:05.00][01:00.0]refrão\n[00:20.00]\n[00:30.00]<00:30.00>três <00:31.00>quatro\n[xx:1]a\n[00:70.0]b");
        assert_eq!(l.iter().map(|l| l.ms).collect::<Vec<_>>(), [5000, 10500, 20000, 30000, 60000]);
        assert_eq!(l[3].texto, "três quatro");
        assert_eq!(agora(&l, 0), (String::new(), "refrão".into(), Some(5000)));
        assert_eq!(agora(&l, 10500), ("um dois".into(), "três quatro".into(), Some(20000)));
        assert_eq!(agora(&l, 25000), (String::new(), "três quatro".into(), Some(30000)));
        assert_eq!(agora(&l, 99999), ("refrão".into(), String::new(), None));
        assert!(ler("[00:01.00]\n[00:02.00]").is_empty() && ler("sem marcas").is_empty());
    }
    #[test]
    fn adiantar_e_atrasar() {
        let l = "[offset:+100]\n[00:01.00]a\n[00:02.00]b";
        let ms = |t: &str| ler(t).iter().map(|l| l.ms).collect::<Vec<_>>();
        assert_eq!((ms(l), ajuste(l)), (vec![900, 1900], 0));
        let mais = ajustar(&ajustar(l, 500), 500);
        assert_eq!((ms(&mais), ajuste(&mais)), (vec![0, 900], 1000));
        assert_eq!(ms(&ajustar(l, -500)), [1400, 2400]);
        assert_eq!(ajustar(&mais, -1000), l);
    }
    #[test]
    fn nomes_limpos() {
        for (t, l) in [
            ("Canção - Remastered 2011", "Canção"),
            ("Canção (feat. Alguém) [Clipe Oficial]", "Canção"),
            ("Canção (Parte 2)", "Canção (Parte 2)"),
            ("Banda - Canção (Ao Vivo)", "Banda - Canção"),
            ("(Official Video)", "(Official Video)"),
        ] {
            assert_eq!(titulo_limpo(t), l);
        }
        assert_eq!((primeiro_artista("A & B"), primeiro_artista("Fulano - Topic")), ("A".into(), "Fulano".into()));
        let p = pedidos("Banda - Canção (Ao Vivo)", "Canal", 200_400);
        assert_eq!(p.len(), 3);
        assert!(p[0].0.ends_with("&duration=200") && p[1].0 == "/api/search?track_name=Can%C3%A7%C3%A3o&artist_name=Banda");
    }
    #[test]
    fn a_mais_parecida() {
        let j = r#"[{"duration":90,"syncedLyrics":"[00:01.00]longe"},{"duration":201,"syncedLyrics":"[00:01.00]a"},{"duration":200,"syncedLyrics":"[00:01.00]b"},{"duration":200,"syncedLyrics":null}]"#;
        assert_eq!(da_resposta(j, true, 200_000).as_deref(), Some("[00:01.00]b"));
        assert_eq!(da_resposta(r#"{"syncedLyrics":"[00:01.00]c"}"#, false, 0).as_deref(), Some("[00:01.00]c"));
        assert!(da_resposta(r#"{"code":404}"#, false, 0).is_none() && da_resposta("x", true, 0).is_none());
        assert_ne!(numero("a", "b", 1000), numero("a", "b", 9000));
    }
}
