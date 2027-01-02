//! Volume do sistema e as teclas de volume do teclado.
use crate::evento::{enviar, Evento};
use crate::util::anotar;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

enum Pedido {
    Passo(f32),
    /// Direto neste nível, de 0 a 1.
    Nivel(f32),
    Mudo,
    Informar,
    Reconectar,
}
static PEDIDOS: OnceLock<Sender<Pedido>> = OnceLock::new();
/// Há um dispositivo de som para controlar.
static DISPONIVEL: AtomicBool = AtomicBool::new(false);
/// A ilha mostra o volume no lugar do Windows.
static ASSUMIR: AtomicBool = AtomicBool::new(false);

fn pedir(p: Pedido) {
    if let Some(s) = PEDIDOS.get() {
        let _ = s.send(p);
    }
}
/// Muda o volume, de 0 a 1.
pub fn mudar(passo: f32) {
    pedir(Pedido::Passo(passo));
}
pub fn por(nivel: f32) {
    pedir(Pedido::Nivel(nivel));
}
pub fn alternar_mudo() {
    pedir(Pedido::Mudo);
}
/// A resposta chega como `Evento::VolumeAtual`.
pub fn informar() {
    pedir(Pedido::Informar);
}
pub fn assumir_teclas(sim: bool) {
    ASSUMIR.store(sim, SeqCst);
}

#[implement(IAudioEndpointVolumeCallback)]
struct AoMudar;
impl IAudioEndpointVolumeCallback_Impl for AoMudar_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } {
            enviar(Evento::Volume(d.fMasterVolume, d.bMuted.as_bool()));
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct AoTrocar;
impl IMMNotificationClient_Impl for AoTrocar_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        if !DISPONIVEL.load(SeqCst) {
            pedir(Pedido::Reconectar);
        }
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        if !DISPONIVEL.load(SeqCst) {
            pedir(Pedido::Reconectar);
        }
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, fluxo: EDataFlow, papel: ERole, _: &PCWSTR) -> Result<()> {
        if fluxo == eRender && papel == eMultimedia {
            pedir(Pedido::Reconectar);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

pub fn iniciar() {
    let (envia, recebe) = channel();
    let _ = PEDIDOS.set(envia);
    informar();
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerador: IMMDeviceEnumerator = match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            Ok(e) => e,
            Err(e) => return anotar(&format!("som indisponível: {e}")),
        };
        let ouvinte: IMMNotificationClient = AoTrocar.into();
        let _ = enumerador.RegisterEndpointNotificationCallback(&ouvinte);
        let aviso: IAudioEndpointVolumeCallback = AoMudar.into();
        let conectar = || -> Option<IAudioEndpointVolume> {
            // Sem placa de som (máquina virtual) não é erro
            let d = enumerador.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).ok()?;
            v.RegisterControlChangeNotify(&aviso).ok()?;
            Some(v)
        };
        let mut atual = conectar();
        DISPONIVEL.store(atual.is_some(), SeqCst);
        if atual.is_none() {
            // Logo que a pessoa entra no Windows, o som pode ainda não estar de pé
            thread::spawn(|| {
                for s in [2, 5, 15, 30] {
                    thread::sleep(Duration::from_secs(s));
                    if DISPONIVEL.load(SeqCst) {
                        break;
                    }
                    pedir(Pedido::Reconectar);
                }
            });
        }
        while let Ok(p) = recebe.recv() {
            if let Pedido::Reconectar = p {
                thread::sleep(Duration::from_millis(300)); // o Windows ainda está trocando
                if let Some(v) = atual.take() {
                    let _ = v.UnregisterControlChangeNotify(&aviso);
                } else {
                    // Sem som no começo, o pedido de avisos também pode não ter valido
                    let _ = enumerador.UnregisterEndpointNotificationCallback(&ouvinte);
                    let _ = enumerador.RegisterEndpointNotificationCallback(&ouvinte);
                }
                atual = conectar();
                DISPONIVEL.store(atual.is_some(), SeqCst);
            }
            if matches!(p, Pedido::Reconectar | Pedido::Informar) {
                let ler = |v: &IAudioEndpointVolume| Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool()));
                enviar(Evento::VolumeAtual(atual.as_ref().and_then(ler)));
                continue;
            }
            let Some(v) = &atual else { continue };
            let _ = (|| -> Result<()> {
                let mudo = v.GetMute()?.as_bool();
                match p {
                    Pedido::Mudo => v.SetMute(!mudo, std::ptr::null())?,
                    Pedido::Passo(passo) => {
                        if mudo && passo > 0.0 {
                            v.SetMute(false, std::ptr::null())?;
                        }
                        let novo = ((v.GetMasterVolumeLevelScalar()? + passo) * 50.0).round() / 50.0;
                        v.SetMasterVolumeLevelScalar(novo.clamp(0.0, 1.0), std::ptr::null())?;
                    }
                    Pedido::Nivel(n) => {
                        v.SetMute(false, std::ptr::null())?;
                        v.SetMasterVolumeLevelScalar(n.clamp(0.0, 1.0), std::ptr::null())?;
                    }
                    Pedido::Reconectar | Pedido::Informar => {}
                }
                // Mostra mesmo quando nada muda (já está em 100%, por exemplo)
                enviar(Evento::Volume(v.GetMasterVolumeLevelScalar()?, v.GetMute()?.as_bool()));
                Ok(())
            })();
        }
    });
    teclas();
}

/// Segura as teclas de volume antes que cheguem ao Windows, para o aviso dele não aparecer.
fn teclas() {
    unsafe extern "system" fn tecla(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if n >= 0 && crate::tecla::olhar(&*(l.0 as *const KBDLLHOOKSTRUCT), w.0 as u32) {
            return LRESULT(1);
        }
        if n >= 0 && ASSUMIR.load(SeqCst) && DISPONIVEL.load(SeqCst) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            let pedido = match VIRTUAL_KEY(k.vkCode as u16) {
                VK_VOLUME_UP => Some(Pedido::Passo(0.02)),
                VK_VOLUME_DOWN => Some(Pedido::Passo(-0.02)),
                VK_VOLUME_MUTE => Some(Pedido::Mudo),
                _ => None,
            };
            if let Some(p) = pedido {
                if matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    pedir(p);
                }
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, n, w, l)
    }
    thread::spawn(|| unsafe {
        // Toda tecla digitada passa por aqui antes de chegar ao programa ou ao jogo: esta thread nunca espera a vez
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tecla), GetModuleHandleW(None).ok().map(Into::into), 0) {
            return anotar(&format!("teclas de volume: {e}"));
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {}
    });
}
