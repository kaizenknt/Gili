//! O volume de cada programa que está usando o som.
use crate::evento::{enviar, Evento, NaPrevia};
use crate::programas;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Sender};
use windows::core::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub struct App {
    pub nome: String,
    pub caminho: String,
    /// Um programa pode ter várias sessões (o navegador, por exemplo): todas andam juntas.
    volumes: Vec<ISimpleAudioVolume>,
}
/// O volume de um programa só, mexido fora da thread da tela. Vale enquanto alguém guarda isto.
pub struct SomDoApp(Sender<Pedido>);
pub enum Pedido {
    Nivel(f32),
    Mudo(bool),
}
impl SomDoApp {
    /// Se o programa está usando o som, a resposta chega como `NaPrevia::Som`.
    pub fn novo(caminho: String) -> SomDoApp {
        let (envia, recebe) = channel();
        std::thread::spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            {
                let mixer = Mixer::novo().ok();
                let app = mixer.as_ref().and_then(|m| m.apps.iter().find(|a| nucleo::dock::igual(&a.caminho, &caminho)));
                if let Some(a) = app {
                    enviar(Evento::Previa(NaPrevia::Som(caminho.clone(), a.volume())));
                    while let Ok(p) = recebe.recv() {
                        match p {
                            Pedido::Nivel(n) => a.mudar(n),
                            Pedido::Mudo(sim) => a.volumes.iter().for_each(|v| drop(v.SetMute(sim, std::ptr::null()))),
                        }
                    }
                }
            }
            if com {
                CoUninitialize();
            }
        });
        SomDoApp(envia)
    }
    pub fn pedir(&self, p: Pedido) {
        let _ = self.0.send(p);
    }
}
pub struct Mixer {
    geral: IAudioEndpointVolume,
    pub apps: Vec<App>,
}

impl Mixer {
    pub fn novo() -> Result<Mixer> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let sessoes = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
            let mut por_programa: BTreeMap<u32, Vec<ISimpleAudioVolume>> = BTreeMap::new();
            for i in 0..sessoes.GetCount()? {
                let Ok(s) = sessoes.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else {
                    continue;
                };
                if s.GetState().is_ok_and(|e| e == AudioSessionStateExpired) {
                    continue;
                }
                let do_sistema = s.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                let pid = if do_sistema { 0 } else { s.GetProcessId().unwrap_or(0) };
                if let Ok(v) = s.cast() {
                    por_programa.entry(pid).or_default().push(v);
                }
            }
            let mut apps: Vec<App> = vec![];
            for (pid, volumes) in por_programa {
                let caminho = if pid == 0 { String::new() } else { programas::caminho(pid).unwrap_or_default() };
                match apps.iter_mut().find(|a| !caminho.is_empty() && a.caminho == caminho) {
                    Some(a) => a.volumes.extend(volumes), // o mesmo programa em mais de um processo
                    None => apps.push(App {
                        nome: match (pid, caminho.is_empty()) {
                            (0, _) => "Sons do sistema".into(),
                            (_, true) => "Programa protegido".into(),
                            _ => programas::nome_do_arquivo(&caminho),
                        },
                        caminho,
                        volumes,
                    }),
                }
            }
            apps.sort_by_key(|a| (a.nome == "Sons do sistema", a.nome.to_lowercase()));
            Ok(Mixer {
                geral: d.Activate(CLSCTX_ALL, None)?,
                apps,
            })
        }
    }
    pub fn geral(&self) -> (f32, bool) {
        unsafe {
            (
                self.geral.GetMasterVolumeLevelScalar().unwrap_or(0.0),
                self.geral.GetMute().is_ok_and(|m| m.as_bool()),
            )
        }
    }
    pub fn mudar_geral(&self, nivel: f32) {
        let _ = unsafe { self.geral.SetMasterVolumeLevelScalar(nivel, std::ptr::null()) };
    }
    pub fn silenciar_geral(&self) {
        let _ = unsafe { self.geral.SetMute(!self.geral().1, std::ptr::null()) };
    }
}
impl App {
    pub fn volume(&self) -> (f32, bool) {
        let Some(v) = self.volumes.first() else { return (0.0, false) };
        unsafe { (v.GetMasterVolume().unwrap_or(0.0), v.GetMute().is_ok_and(|m| m.as_bool())) }
    }
    pub fn mudar(&self, nivel: f32) {
        for v in &self.volumes {
            let _ = unsafe { v.SetMasterVolume(nivel, std::ptr::null()) };
        }
    }
    pub fn silenciar(&self) {
        let mudo = !self.volume().1;
        for v in &self.volumes {
            let _ = unsafe { v.SetMute(mudo, std::ptr::null()) };
        }
    }
}
