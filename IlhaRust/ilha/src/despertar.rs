//! Os alarmes marcados, em `%AppData%\Ilha\alarmes.json`, e o som deles.
use crate::evento::{enviar, Evento};
use crate::util;
use nucleo::alarme::{minutos, Alarme};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_NODEFAULT};
use windows::Win32::System::SystemInformation::GetLocalTime;

fn arquivo() -> PathBuf {
    util::pasta().join("alarmes.json")
}
/// Em minutos, na hora do PC.
pub fn agora() -> i64 {
    let t = unsafe { GetLocalTime() };
    minutos((t.wYear as i32, t.wMonth as u32, t.wDay as u32), t.wHour as u32, t.wMinute as u32)
}
/// Do mais próximo ao mais distante.
pub fn ler() -> Vec<Alarme> {
    let mut l: Vec<Alarme> = serde_json::from_str(&std::fs::read_to_string(arquivo()).unwrap_or_default()).unwrap_or_default();
    l.sort_by_key(|a| a.quando);
    l
}
pub fn gravar(l: &[Alarme]) {
    let r = serde_json::to_string(l).map_err(|e| e.to_string());
    if let Err(e) = r.and_then(|t| std::fs::write(arquivo(), t).map_err(|e| e.to_string())) {
        return util::anotar(&format!("não gravei os alarmes: {e}"));
    }
    enviar(Evento::Alarmes);
}
pub fn marcar(a: Alarme) -> Vec<Alarme> {
    let mut l = ler();
    l.push(a);
    l.sort_by_key(|a| a.quando);
    gravar(&l);
    l
}
/// O toque de despertador do Windows, até alguém parar.
pub fn tocar() {
    let som = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"Media\Alarm01.wav");
    unsafe {
        let ok = PlaySoundW(&HSTRING::from(som.as_os_str()), None, SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT);
        if !ok.as_bool() {
            let _ = PlaySoundW(w!("SystemExclamation"), None, SND_ALIAS | SND_ASYNC);
        }
    }
}
pub fn parar() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
    }
}
