//! Abrir sozinha quando a pessoa entra no Windows.
//! Instalada (em C:\Windows\Ilha), quem abre é o que o instalador ou a ISO deixaram, para todos os usuários, com
//! `--ao-ligar`: a escolha desta pessoa fica no config.json e a ilha sai na hora se ela não quer. Fora dali, é uma linha
//! no registro do próprio usuário.
use crate::util;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::System::Registry::*;

pub const AO_LIGAR: &str = "--ao-ligar";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// O que a pessoa desligou no Gerenciador de Tarefas ou nas Configurações.
const APROVADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NOME: PCWSTR = w!("Ilha");

fn instalada() -> bool {
    let eu = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
    let pasta = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("Ilha");
    eu.starts_with(&format!("{}\\", pasta.to_string_lossy().to_lowercase()))
}
fn linha() -> String {
    format!("\"{}\" {AO_LIGAR}", std::env::current_exe().unwrap_or_default().display())
}
/// A pessoa não desligou.
pub fn quer() -> bool {
    let t = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["AbrirAoLigar"].as_bool() != Some(false)
}
fn barrada() -> bool {
    let (mut dados, mut n) = ([0u8; 12], 12u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(APROVADOS),
            NOME,
            RRF_RT_REG_BINARY,
            None,
            Some(dados.as_mut_ptr() as _),
            Some(&mut n),
        )
    };
    r.is_ok() && dados[0] & 1 == 1
}
pub fn ligado() -> bool {
    quer() && (instalada() || util::ler_texto(RUN, "Ilha").is_some_and(|t| t.eq_ignore_ascii_case(&linha())) && !barrada())
}
/// Devolve se deu certo.
pub fn mudar(sim: bool) -> bool {
    util::mudar_json(|v| v["AbrirAoLigar"] = sim.into());
    unsafe {
        let (run, aprovados) = (HSTRING::from(RUN), HSTRING::from(APROVADOS));
        if sim && !instalada() {
            let t: Vec<u16> = linha().encode_utf16().chain([0]).collect();
            let r = RegSetKeyValueW(HKEY_CURRENT_USER, &run, NOME, REG_SZ.0, Some(t.as_ptr() as _), t.len() as u32 * 2);
            if r.is_err() {
                util::anotar(&format!("abrir ao ligar: {:?}", r));
            }
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &aprovados, NOME);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &run, NOME);
        }
    }
    ligado() == sim
}
