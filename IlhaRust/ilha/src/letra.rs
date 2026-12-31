//! Busca a letra da música que está tocando, uma vez para cada uma, e guarda em `%AppData%\Ilha\letras`.
use crate::evento::{enviar, Evento};
use crate::leitor::baixar;
use crate::util;
use nucleo::letra::{ajustar, ajuste, da_resposta, ler, numero, pedidos};
use std::path::Path;
use std::time::{Duration, SystemTime};
use windows::core::w;

/// Quantas ficam guardadas, e por quanto tempo vale saber que uma não tem letra.
const GUARDADAS: usize = 300;
const SEM_LETRA: Duration = Duration::from_secs(3 * 24 * 3600);

/// A resposta chega como `Evento::Letra`; vazia se não achou.
pub fn pedir(titulo: String, artista: String, total_ms: u64) {
    std::thread::spawn(move || {
        let arquivo = util::pasta().join("letras").join(numero(&titulo, &artista, total_ms) + ".txt");
        let lrc = guardada(&arquivo).or_else(|| procurar(&titulo, &artista, total_ms).inspect(|l| guardar(&arquivo, l)));
        responder(titulo, artista, &lrc.unwrap_or_default());
    });
}
fn responder(titulo: String, artista: String, lrc: &str) {
    enviar(Evento::Letra(titulo, artista, ler(lrc), ajuste(lrc)));
}
/// A letra está fora de hora: `quanto` em milissegundos, positivo para ela vir mais cedo. Fica guardado para esta música.
pub fn mudar(titulo: String, artista: String, total_ms: u64, quanto: i64) {
    std::thread::spawn(move || {
        let arquivo = util::pasta().join("letras").join(numero(&titulo, &artista, total_ms) + ".txt");
        if let Ok(lrc) = std::fs::read_to_string(&arquivo) {
            let lrc = ajustar(&lrc, quanto);
            guardar(&arquivo, &lrc);
            responder(titulo, artista, &lrc);
        }
    });
}
fn guardada(arquivo: &Path) -> Option<String> {
    let quando = std::fs::metadata(arquivo).ok()?.modified().ok()?;
    let lrc = std::fs::read_to_string(arquivo).ok()?;
    let velha = SystemTime::now().duration_since(quando).is_ok_and(|d| d > SEM_LETRA);
    (!lrc.is_empty() || !velha).then_some(lrc)
}
/// Vazio: perguntou e não tem. `None`: não deu para perguntar.
fn procurar(titulo: &str, artista: &str, total_ms: u64) -> Option<String> {
    for (caminho, varias) in pedidos(titulo, artista, total_ms) {
        if let Some(l) = da_resposta(&baixar(w!("lrclib.net"), &caminho)?, varias, total_ms) {
            return Some(l);
        }
    }
    Some(String::new())
}
fn guardar(arquivo: &Path, lrc: &str) {
    let Some(pasta) = arquivo.parent() else { return };
    let _ = std::fs::create_dir_all(pasta);
    let _ = std::fs::write(arquivo, lrc);
    let mut todas: Vec<_> = std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|a| Some((a.metadata().ok()?.modified().ok()?, a.path())))
        .collect();
    todas.sort();
    for (_, a) in todas.iter().take(todas.len().saturating_sub(GUARDADAS)) {
        let _ = std::fs::remove_file(a);
    }
}
