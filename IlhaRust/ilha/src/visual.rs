//! Pôr e tirar o visual em forma de código (nucleo::visual). O estilo é com a Central: ela guarda como o Windows estava.
use crate::evento::{enviar, Evento};
use crate::util;
use nucleo::visual::{codigo, ler};
use std::path::PathBuf;

fn guardado() -> PathBuf {
    util::pasta().join("visual-de-antes.txt")
}
fn config() -> serde_json::Value {
    let t = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default()
}
pub fn meu() -> String {
    codigo(&config())
}
pub fn anterior() -> Option<String> {
    std::fs::read_to_string(guardado()).ok().filter(|t| ler(t).is_some())
}
pub fn voltar() {
    if let Some(c) = anterior() {
        usar(&c);
    }
}
/// Trocar de estilo leva alguns segundos: em outra thread.
pub fn usar(c: &str) {
    let Some(novo) = ler(c) else { return };
    std::thread::spawn(move || {
        let antes = config();
        let _ = std::fs::write(guardado(), codigo(&antes));
        let estilo = novo.get("EstiloAtivo").and_then(|e| e.as_str()).unwrap_or_default().to_string();
        let trocar = !estilo.is_empty() && antes["EstiloAtivo"].as_str().unwrap_or("Padrao") != estilo;
        if trocar {
            enviar(Evento::Visual("Trocando o visual..."));
        }
        if trocar && !ativar(&estilo) {
            return enviar(Evento::Visual("Não consegui trocar o estilo"));
        }
        util::mudar_json(|v| {
            for (nome, valor) in novo.iter().filter(|n| n.0 != "EstiloAtivo") {
                match v.as_object_mut() {
                    Some(o) if valor.is_null() => _ = o.remove(nome),
                    _ => v[nome.as_str()] = valor.clone(),
                }
            }
        });
        enviar(Evento::Visual("Visual trocado"));
    });
}
/// Devolve se o estilo ficou valendo.
fn ativar(estilo: &str) -> bool {
    let Ok(eu) = std::env::current_exe() else { return false };
    let r = std::process::Command::new(eu.with_file_name("Ilha.exe")).args(["--estilo", estilo]).status();
    if let Err(e) = r {
        util::anotar(&format!("estilo de um código: {e}"));
    }
    config()["EstiloAtivo"].as_str() == Some(estilo)
}
