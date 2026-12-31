//! Quem avisa quando algo muda: arquivo de configuração, microfone e câmera, energia, programa principal.
//! Nenhum deles fica perguntando; todos dormem até o Windows avisar.
use crate::evento::{enviar, Evento};
use crate::util::pasta;
use nucleo::rede::{Internet, Rede};
use std::sync::Once;
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Foundation::EventHandler;
use windows::Networking::Connectivity::*;
use windows::System::Power::{BatteryStatus, EnergySaverStatus, PowerManager, PowerSupplyStatus};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::Win32::System::Threading::*;

/// Avisa quando o conteúdo do config.json muda (gravar o mesmo conteúdo não conta).
pub fn configuracao() {
    thread::spawn(|| unsafe {
        let _ = std::fs::create_dir_all(pasta());
        let arquivo = pasta().join("config.json");
        let filtro = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE;
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(pasta().as_os_str()), false, filtro) else {
            return;
        };
        let mut antes = std::fs::read(&arquivo).unwrap_or_default();
        let escritos = || ["tarefas.json", "notas.txt"].map(|n| std::fs::metadata(pasta().join(n)).and_then(|m| m.modified()).ok());
        let mut anotado = escritos();
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            thread::sleep(Duration::from_millis(200)); // espera a gravação terminar
            let agora = std::fs::read(&arquivo).unwrap_or_default();
            if agora != antes {
                antes = agora;
                enviar(Evento::Config);
            }
            if escritos() != anotado {
                anotado = escritos();
                enviar(Evento::Anotacoes);
            }
            if FindNextChangeNotification(h).is_err() {
                return;
            }
        }
    });
}

const CONSENTIMENTO: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

/// O mesmo registro que o Windows usa para mostrar o ícone de microfone na bandeja.
pub fn privacidade() {
    thread::spawn(|| unsafe {
        let mut raiz = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(CONSENTIMENTO), None, KEY_READ | KEY_NOTIFY, &mut raiz).is_err() {
            return;
        }
        let Ok(mudou) = CreateEventW(None, false, false, None) else {
            return;
        };
        let mut antes = (None, false);
        loop {
            // Primeiro pede o aviso, depois lê: assim nada escapa entre uma coisa e outra
            if RegNotifyChangeKeyValue(raiz, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(mudou), true).is_err() {
                return;
            }
            let agora = (em_uso("microphone").map(|q| nucleo::avisos::quem_usa(&q)), em_uso("webcam").is_some());
            if agora != antes {
                antes = agora.clone();
                enviar(Evento::Privacidade(agora.0, agora.1));
            }
            WaitForSingleObject(mudou, INFINITE);
            thread::sleep(Duration::from_millis(100));
        }
    });
}

/// Quem está usando.
fn em_uso(recurso: &str) -> Option<String> {
    let caminho = format!(r"{CONSENTIMENTO}\{recurso}");
    algum_em_uso(&caminho).or_else(|| algum_em_uso(&format!(r"{caminho}\NonPackaged")))
    // programas comuns ficam em NonPackaged
}
fn algum_em_uso(caminho: &str) -> Option<String> {
    subchaves(caminho).into_iter().find(|nome| {
        let app = format!(r"{caminho}\{nome}");
        // Em uso = começou e ainda não parou. Se o PC caiu no meio, ficou escrito assim: o que é de antes de ligar não vale
        ler_qword(&app, "LastUsedTimeStart").is_some_and(|v| v > ligado_desde()) && ler_qword(&app, "LastUsedTimeStop") == Some(0)
    })
}
/// Quando o Windows ligou, na conta dele (centenas de nanossegundos desde 1601).
fn ligado_desde() -> u64 {
    let (agora, ligado) = unsafe { (GetSystemTimeAsFileTime(), GetTickCount64()) };
    let agora = (agora.dwHighDateTime as u64) << 32 | agora.dwLowDateTime as u64;
    agora.saturating_sub(ligado * 10_000)
}
/// Outro programa pega a imagem da tela pelo Windows: uma transmissão ou gravação. Quem pega direto da placa de vídeo
/// não aparece aqui.
pub fn tela_compartilhada() -> bool {
    em_uso("graphicsCaptureProgrammatic").is_some()
}
pub fn subchaves(caminho: &str) -> Vec<String> {
    let mut nomes = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(caminho), None, KEY_READ, &mut k).is_err() {
            return nomes;
        }
        for i in 0.. {
            let mut nome = [0u16; 256];
            let mut n = nome.len() as u32;
            if RegEnumKeyExW(k, i, Some(PWSTR(nome.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            nomes.push(String::from_utf16_lossy(&nome[..n as usize]));
        }
        let _ = RegCloseKey(k);
    }
    nomes
}
fn ler_qword(chave: &str, nome: &str) -> Option<u64> {
    let (mut v, mut n) = (0u64, 8u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(chave),
            &HSTRING::from(nome),
            RRF_RT_REG_QWORD,
            None,
            Some(&mut v as *mut _ as _),
            Some(&mut n),
        )
        .is_ok()
        .then_some(v)
    }
}

pub fn energia() {
    let avisar = || {
        EventHandler::new(|_, _| {
            enviar(Evento::Energia);
            Ok(())
        })
    };
    let _ = PowerManager::PowerSupplyStatusChanged(&avisar());
    let _ = PowerManager::RemainingChargePercentChanged(&avisar());
    let _ = PowerManager::EnergySaverStatusChanged(&avisar());
}
/// O Windows está economizando energia?
pub fn economizando() -> bool {
    PowerManager::EnergySaverStatus().is_ok_and(|s| s == EnergySaverStatus::On)
}

/// Avisa como está a rede agora e a cada mudança.
pub fn rede() {
    static UMA_VEZ: Once = Once::new();
    UMA_VEZ.call_once(|| {
        thread::spawn(|| {
            let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(|_| {
                ler_rede();
                Ok(())
            }));
            ler_rede();
        });
    });
}
/// A força do Wi-Fi muda sem aviso: quem está mostrando pergunta de vez em quando.
pub fn reler_rede() {
    thread::spawn(ler_rede);
}
fn ler_rede() {
    let ligada = |p: &ConnectionProfile| p.GetNetworkConnectivityLevel().is_ok_and(|n| n != NetworkConnectivityLevel::None);
    // Sem internet ainda pode haver rede local
    let perfil = NetworkInformation::GetInternetConnectionProfile()
        .ok()
        .or_else(|| NetworkInformation::GetConnectionProfiles().ok()?.into_iter().find(ligada));
    let Some(p) = perfil else {
        return enviar(Evento::Rede(Rede {
            internet: Internet::Desconectado,
            ..Default::default()
        }));
    };
    let chega = p.GetNetworkConnectivityLevel().is_ok_and(|n| n == NetworkConnectivityLevel::InternetAccess);
    let (wifi, movel) = (p.IsWlanConnectionProfile().unwrap_or(false), p.IsWwanConnectionProfile().unwrap_or(false));
    // Sem resposta sobre o sinal, melhor cheio do que vazio
    let sinal = || p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(5);
    enviar(Evento::Rede(Rede {
        internet: if chega { Internet::Conectado } else { Internet::SemInternet },
        wifi,
        movel,
        barras: if wifi || movel { sinal() } else { 0 },
        nome: p.ProfileName().map(|n| n.to_string()).unwrap_or_default(),
    }));
}
/// Porcentagem e se está na tomada; `None` em PCs sem bateria.
pub fn bateria() -> Option<(i32, bool)> {
    if PowerManager::BatteryStatus().ok()? == BatteryStatus::NotPresent {
        return None;
    }
    Some((
        PowerManager::RemainingChargePercent().ok()?,
        PowerManager::PowerSupplyStatus().ok()? != PowerSupplyStatus::NotPresent,
    ))
}

/// Quando o Ilha.exe é fechado, a ilha fecha junto. Se ele só saiu para poupar memória, ela continua.
pub fn programa_principal(pid: u32) {
    thread::spawn(move || unsafe {
        match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => {
                WaitForSingleObject(h, INFINITE);
            }
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => {} // já fechou
            Err(e) => return crate::util::anotar(&format!("não consegui acompanhar o Ilha.exe: {e}")),
        }
        // Quem sai por conta própria se despede antes
        if crate::util::processo_principal() == pid {
            crate::util::sair(0);
        }
    });
}
