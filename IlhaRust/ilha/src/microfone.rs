//! O microfone enquanto algum programa o usa: quanto ele capta, o volume e o mudo.
//! Nada é ouvido nem gravado: o Windows só diz a altura do som, a mesma da barrinha das Configurações.
//! Só a thread da tela usa isto.
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

struct Aparelho {
    volume: IAudioEndpointVolume,
    medidor: Option<IAudioMeterInformation>,
}
#[derive(Default)]
struct Uso {
    /// Quem usa o microfone agora.
    quem: Option<String>,
    /// O padrão vem primeiro. Todos: um programa pode ter escolhido outro.
    aparelhos: Vec<Aparelho>,
    /// Os que nós silenciamos, pela posição.
    calados: Vec<usize>,
}
thread_local!(static USO: RefCell<Uso> = RefCell::default());
/// Há um microfone mudo por nossa causa.
static CALADO: AtomicBool = AtomicBool::new(false);

unsafe fn aparelhos() -> Result<Vec<Aparelho>> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let nome = |d: &IMMDevice| {
        let id = d.GetId().ok()?;
        let s = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as _));
        s
    };
    let padrao = e.GetDefaultAudioEndpoint(eCapture, eCommunications).ok().and_then(|d| nome(&d));
    let lista = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
    let mut l = vec![];
    for i in 0..lista.GetCount()? {
        let d = lista.Item(i)?;
        let Ok(volume) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
            continue;
        };
        let a = Aparelho {
            volume,
            medidor: d.Activate(CLSCTX_ALL, None).ok(),
        };
        match nome(&d) == padrao {
            true => l.insert(0, a),
            false => l.push(a),
        }
    }
    Ok(l)
}
fn mudo_de(a: &Aparelho) -> bool {
    unsafe { a.volume.GetMute() }.is_ok_and(|m| m.as_bool())
}

/// Alguém começou ou parou de usar. Ao parar, o que silenciamos volta a ouvir: senão a próxima chamada começaria muda.
pub fn em_uso(quem: Option<String>) {
    USO.with_borrow_mut(|u| {
        if quem.is_none() {
            abrir(u);
            u.aparelhos.clear();
        } else if u.quem.is_none() {
            u.aparelhos = unsafe { aparelhos() }.unwrap_or_default();
        }
        u.quem = quem;
    });
}
pub fn quem() -> Option<String> {
    USO.with_borrow(|u| u.quem.clone())
}
fn abrir(u: &mut Uso) {
    for i in u.calados.drain(..) {
        if let Some(a) = u.aparelhos.get(i) {
            let _ = unsafe { a.volume.SetMute(false, std::ptr::null()) };
        }
    }
    CALADO.store(false, SeqCst);
}
/// Devolve se ficou mudo; `None` se não há microfone em uso.
pub fn alternar() -> Option<bool> {
    USO.with_borrow_mut(|u| {
        u.quem.as_ref()?;
        let mudo = mudo_de(u.aparelhos.first()?);
        if mudo {
            // Também o que já estava mudo antes de nós: a pessoa pediu para ser ouvida
            let _ = unsafe { u.aparelhos[0].volume.SetMute(false, std::ptr::null()) };
            abrir(u);
        } else {
            for (i, a) in u.aparelhos.iter().enumerate() {
                if !mudo_de(a) && unsafe { a.volume.SetMute(true, std::ptr::null()) }.is_ok() {
                    u.calados.push(i);
                }
            }
            CALADO.store(!u.calados.is_empty(), SeqCst);
        }
        Some(u.aparelhos.first().is_some_and(mudo_de))
    })
}
pub fn mudo() -> bool {
    USO.with_borrow(|u| u.aparelhos.first().is_some_and(mudo_de))
}
/// O volume do padrão, de 0 a 1.
pub fn nivel() -> Option<f32> {
    USO.with_borrow(|u| unsafe { u.aparelhos.first()?.volume.GetMasterVolumeLevelScalar() }.ok())
}
pub fn mudar(n: f32) {
    USO.with_borrow(|u| {
        if let Some(a) = u.aparelhos.first() {
            let _ = unsafe { a.volume.SetMasterVolumeLevelScalar(n, std::ptr::null()) };
        }
    });
}
/// Quanto está captando agora, de 0 a 1, no que mais capta.
pub fn pico() -> f32 {
    USO.with_borrow(|u| {
        let um = |a: &Aparelho| a.medidor.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.0);
        u.aparelhos.iter().map(um).fold(0.0, f32::max)
    })
}
/// Antes de fechar, de qualquer thread.
pub fn devolver() {
    if CALADO.swap(false, SeqCst) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            for a in aparelhos().unwrap_or_default() {
                let _ = a.volume.SetMute(false, std::ptr::null());
            }
        }
    }
}
