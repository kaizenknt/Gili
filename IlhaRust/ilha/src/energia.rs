//! Desligar o PC numa hora marcada, e não deixar que ele durma. Nada fica gravado: fechou a ilha, acabou.
use crate::util;
use nucleo::pc::{falta, Fim, Quando};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, Default)]
struct Marcado {
    /// O que fazer com o PC, e quando.
    fim: Option<(Fim, SystemTime)>,
    /// Até quando ele fica acordado. `Some(None)`: até a pessoa desligar isto.
    acordado: Option<Option<SystemTime>>,
}
static MARCADO: Mutex<Marcado> = Mutex::new(Marcado { fim: None, acordado: None });
fn com<T>(f: impl FnOnce(&mut Marcado) -> T) -> T {
    f(&mut MARCADO.lock().unwrap_or_else(|x| x.into_inner()))
}
/// "23:30", no relógio do PC.
fn hora_em(segundos: u64) -> String {
    let t = unsafe { GetLocalTime() };
    let m = (t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64 + segundos) / 60 % 1440;
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn resta(q: SystemTime) -> u64 {
    q.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs())
}
/// Devolve o que dizer.
pub fn acabar(f: Fim, q: Quando) -> String {
    let t = unsafe { GetLocalTime() };
    let s = falta(q, t.wHour as u32 * 3600 + t.wMinute as u32 * 60 + t.wSecond as u32) as u64;
    com(|m| m.fim = Some((f, SystemTime::now() + Duration::from_secs(s))));
    format!("O PC {} às {}", f.verbo(), hora_em(s))
}
pub fn desistir() -> bool {
    com(|m| m.fim.take()).is_some()
}
pub fn marcado() -> Option<(Fim, String)> {
    com(|m| m.fim).map(|(f, q)| (f, hora_em(resta(q))))
}
/// `minutos`: por quanto tempo; `None`, até desligar. Só na thread principal: o Windows guarda o pedido por thread.
pub fn acordar(minutos: Option<u32>) -> String {
    com(|m| m.acordado = Some(minutos.map(|m| SystemTime::now() + Duration::from_secs(m as u64 * 60))));
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
    match minutos {
        None => "O PC não vai dormir até você desligar isto".into(),
        Some(m) => format!("O PC não dorme até as {}", hora_em(m as u64 * 60)),
    }
}
pub fn dormir() {
    com(|m| m.acordado = None);
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
}
/// Ligado? E até que horas, se há uma.
pub fn acordado() -> Option<Option<String>> {
    com(|m| m.acordado).map(|q| q.map(|q| hora_em(resta(q))))
}

pub enum Passo {
    /// Nada para fazer antes de tantos milissegundos; `None`: nada marcado.
    Espera(Option<u32>),
    /// Está acabando: tantos segundos.
    Contar(Fim, u64),
    Agora(Fim),
    /// O tempo de ficar acordado terminou.
    PodeDormir,
}
/// O último minuto aparece na ilha.
const AVISAR: u64 = 60;
/// O PC estava suspenso na hora marcada: desligar assim que a pessoa volta seria um susto.
const TARDE: Duration = Duration::from_secs(90);

pub fn passo() -> Passo {
    let agora = SystemTime::now();
    let m = com(|m| *m);
    if m.acordado.flatten().is_some_and(|q| q <= agora) {
        dormir();
        return Passo::PodeDormir;
    }
    let ms = |q: SystemTime, antes: u64| (resta(q).saturating_sub(antes) * 1000).clamp(1000, 60_000) as u32;
    let acordado = m.acordado.flatten().map(|q| ms(q, 0));
    let Some((f, q)) = m.fim else { return Passo::Espera(acordado) };
    match q.duration_since(agora) {
        Ok(d) if d.as_secs() < AVISAR => Passo::Contar(f, d.as_secs() + 1),
        Ok(_) => Passo::Espera(Some(ms(q, AVISAR).min(acordado.unwrap_or(u32::MAX)))),
        Err(atraso) => {
            desistir();
            if atraso.duration() > TARDE {
                return Passo::Espera(acordado);
            }
            Passo::Agora(f)
        }
    }
}
/// Sem forçar: um programa com algo por salvar ainda pode perguntar.
pub fn executar(f: Fim) {
    match f {
        Fim::Desligar => util::executar_escondido("shutdown.exe", "/s /t 0"),
        Fim::Reiniciar => util::executar_escondido("shutdown.exe", "/r /t 0"),
        Fim::Suspender => drop(std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) })),
    }
}
