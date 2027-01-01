//! Os monitores: a taxa de atualização de cada um, e se um repete ou continua o outro.
use crate::janelas;
use crate::rapido::Novidade;
use crate::util::{anotar, Comando};
use nucleo::taxas::oferecer;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

#[derive(Clone, Default)]
pub struct Monitor {
    /// "\\.\DISPLAY1".
    aparelho: String,
    pub tamanho: (u32, u32),
    pub agora: u32,
    pub taxas: Vec<u32>,
}
/// Como os monitores estão ligados, na ordem de `JEITOS`.
#[derive(Clone, Default)]
pub struct Estado {
    pub monitores: Vec<Monitor>,
    /// Há um segundo monitor ligado no PC, mesmo que apagado.
    pub varios: bool,
    pub jeito: Option<usize>,
}
pub const JEITOS: [&str; 4] = ["Só esta", "Duplicar", "Estender", "Só a outra"];
const TOPOLOGIAS: [DISPLAYCONFIG_TOPOLOGY_ID; 4] = [
    DISPLAYCONFIG_TOPOLOGY_INTERNAL,
    DISPLAYCONFIG_TOPOLOGY_CLONE,
    DISPLAYCONFIG_TOPOLOGY_EXTEND,
    DISPLAYCONFIG_TOPOLOGY_EXTERNAL,
];
/// Uma taxa nova ainda sem a resposta da pessoa: o aparelho, a de antes e quando volta sozinha.
static TESTE: Mutex<Option<(String, u32, Instant)>> = Mutex::new(None);
const PRAZO: Duration = Duration::from_secs(12);

fn modo(aparelho: &HSTRING, qual: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe { EnumDisplaySettingsW(aparelho, qual, &mut m) }.as_bool().then_some(m)
}
pub fn ler() -> Estado {
    let monitores = janelas::telas().into_iter().filter_map(|t| {
        let meio = POINT {
            x: (t.area.0 + t.area.2) / 2,
            y: (t.area.1 + t.area.3) / 2,
        };
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        unsafe { GetMonitorInfoW(MonitorFromPoint(meio, MONITOR_DEFAULTTONEAREST), &mut i as *mut _ as _) }
            .ok()
            .ok()?;
        let fim = i.szDevice.iter().position(|c| *c == 0).unwrap_or(i.szDevice.len());
        let aparelho = String::from_utf16_lossy(&i.szDevice[..fim]);
        let nome = HSTRING::from(&aparelho);
        let m = modo(&nome, ENUM_CURRENT_SETTINGS)?;
        let igual = |o: &DEVMODEW| (o.dmPelsWidth, o.dmPelsHeight, o.dmBitsPerPel) == (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel);
        let todas: Vec<u32> = (0..)
            .map_while(|n| modo(&nome, ENUM_DISPLAY_SETTINGS_MODE(n)))
            .filter(igual)
            .map(|o| o.dmDisplayFrequency)
            .collect();
        Some(Monitor {
            aparelho,
            tamanho: (m.dmPelsWidth, m.dmPelsHeight),
            agora: m.dmDisplayFrequency,
            taxas: oferecer(&todas, m.dmDisplayFrequency),
        })
    });
    let monitores: Vec<Monitor> = monitores.collect();
    let (varios, jeito) = unsafe { ligados() }.unwrap_or((monitores.len() > 1, None));
    Estado { monitores, varios, jeito }
}
unsafe fn ligados() -> Option<(bool, Option<usize>)> {
    let caminhos = |quais, topologia: Option<*mut DISPLAYCONFIG_TOPOLOGY_ID>| {
        let (mut np, mut nm) = (0, 0);
        GetDisplayConfigBufferSizes(quais, &mut np, &mut nm).ok().ok()?;
        let (mut p, mut m) = (
            vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize],
            vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize],
        );
        QueryDisplayConfig(quais, &mut np, p.as_mut_ptr(), &mut nm, m.as_mut_ptr(), topologia).ok().ok()?;
        p.truncate(np as usize);
        Some(p)
    };
    let mut vistos = vec![];
    for c in caminhos(QDC_ALL_PATHS, None)?.iter().filter(|c| c.targetInfo.targetAvailable.as_bool()) {
        let alvo = (c.targetInfo.adapterId.LowPart, c.targetInfo.adapterId.HighPart, c.targetInfo.id);
        if !vistos.contains(&alvo) {
            vistos.push(alvo);
        }
    }
    let mut qual = DISPLAYCONFIG_TOPOLOGY_ID::default();
    let jeito = caminhos(QDC_DATABASE_CURRENT, Some(&mut qual)).and_then(|_| TOPOLOGIAS.iter().position(|t| *t == qual));
    Some((vistos.len() > 1, jeito))
}
/// O Windows leva um instante para mudar: em outra thread.
pub fn por_jeito(i: usize) {
    let Some(t) = TOPOLOGIAS.get(i).copied() else { return };
    thread::spawn(move || {
        let r = unsafe { SetDisplayConfig(None, None, SDC_APPLY | SET_DISPLAY_CONFIG_FLAGS(t.0 as u32)) };
        if r != 0 {
            anotar(&format!("monitores: o Windows respondeu {r}"));
        }
    });
}
fn mudar(aparelho: &str, taxa: u32, guardar: bool) -> bool {
    let nome = HSTRING::from(aparelho);
    let Some(mut m) = modo(&nome, ENUM_CURRENT_SETTINGS) else { return false };
    m.dmDisplayFrequency = taxa;
    m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
    let jeito = if guardar { CDS_UPDATEREGISTRY } else { CDS_TYPE(0) };
    unsafe {
        // Primeiro pergunta se dá, sem mexer em nada
        ChangeDisplaySettingsExW(&nome, Some(&m), None, CDS_TEST, None) == DISP_CHANGE_SUCCESSFUL
            && ChangeDisplaySettingsExW(&nome, Some(&m), None, jeito, None) == DISP_CHANGE_SUCCESSFUL
    }
}
/// Experimenta uma taxa. Sem resposta, volta à de antes: a tela pode ter ficado preta.
pub fn experimentar(m: &Monitor, taxa: u32) {
    if taxa == m.agora {
        return;
    }
    let (aparelho, antes, quando) = (m.aparelho.clone(), m.agora, Instant::now() + PRAZO);
    thread::spawn(move || {
        voltar(); // um teste de cada vez
        if !mudar(&aparelho, taxa, false) {
            return anotar(&format!("monitor: não aceitou {taxa} Hz"));
        }
        *TESTE.lock().unwrap_or_else(|x| x.into_inner()) = Some((aparelho, antes, quando));
        avisar();
        thread::sleep(PRAZO);
        if TESTE.lock().unwrap_or_else(|x| x.into_inner()).as_ref().is_some_and(|t| t.2 == quando) {
            voltar();
            avisar();
        }
    });
}
fn avisar() {
    crate::evento::enviar(crate::evento::Evento::Rapido(Novidade::Mudou(Comando::Telas)));
}
pub fn testando() -> bool {
    TESTE.lock().unwrap_or_else(|x| x.into_inner()).is_some()
}
fn voltar() {
    let t = TESTE.lock().unwrap_or_else(|x| x.into_inner()).take();
    if let Some((aparelho, antes, _)) = t {
        mudar(&aparelho, antes, false);
    }
}
/// A resposta da pessoa.
pub fn responder(ficou_bom: bool) {
    thread::spawn(move || {
        if ficou_bom {
            let t = TESTE.lock().unwrap_or_else(|x| x.into_inner()).take();
            if let Some((aparelho, ..)) = t {
                if let Some(m) = modo(&HSTRING::from(&aparelho), ENUM_CURRENT_SETTINGS) {
                    mudar(&aparelho, m.dmDisplayFrequency, true);
                }
            }
        } else {
            voltar();
        }
        avisar();
    });
}
