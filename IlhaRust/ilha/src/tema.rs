//! O modo claro e escuro do Windows: trocar na hora e, no automático, na hora marcada.
use crate::util;
use nucleo::config::{Aparencia, Config};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;

const PERSONALIZAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn escuro() -> bool {
    util::ler_dword(PERSONALIZAR, "SystemUsesLightTheme") == Some(0)
}

/// O contrário do que está agora. A escolha fica gravada: vale também ao trocar de estilo.
pub fn alternar(cfg: &Config) {
    let claro = escuro();
    util::mudar_json(|v| v["Aparencia"]["Modo"] = if claro { "Claro" } else { "Escuro" }.into());
    if cfg.aparencia.cor_automatica {
        // A cor sai do papel de parede, e quem sabe tirar é o Ilha.exe
        util::pedir(util::Comando::ModoEscuro);
    } else {
        aplicar(&cfg.aparencia, claro);
    }
}
/// No modo automático, troca se já passou da hora. Devolve se é preciso olhar de novo mais tarde.
pub fn conferir(cfg: &Config) -> bool {
    let t = unsafe { GetLocalTime() };
    let Some(claro) = cfg.aparencia.claro_agora(t.wHour as u32 * 60 + t.wMinute as u32) else {
        return false;
    };
    if claro == escuro() {
        if cfg.aparencia.cor_automatica {
            util::pedir(util::Comando::ModoEscuro);
        } else {
            aplicar(&cfg.aparencia, claro);
        }
    }
    true
}

/// Em outra thread: avisar todos os programas leva um tempinho.
fn aplicar(a: &Aparencia, claro: bool) {
    let papel = a.papel(claro).to_string();
    let papel = if std::path::Path::new(&papel).is_file() { papel } else { String::new() };
    std::thread::spawn(move || unsafe {
        for nome in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            let v = claro as u32;
            let r = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(PERSONALIZAR), nome, REG_DWORD.0, Some(&v as *const _ as _), 4);
            if let Err(e) = r.ok() {
                return util::anotar(&format!("modo claro/escuro: {e}"));
            }
        }
        let area = w!("ImmersiveColorSet");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.0 as isize), SMTO_ABORTIFHUNG, 500, None);
        if !papel.is_empty() {
            let texto = HSTRING::from(papel);
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(texto.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    });
}
