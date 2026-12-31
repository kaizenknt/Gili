//! Em que monitor fica a ilha e em que monitor ficam a barra, o dock e o menu Iniciar.
//! Nos estilos que usam a barra do Windows, ela só existe inteira no monitor principal: escolher outro para ela
//! é tornar aquele o principal, como nas Configurações do Windows.
use crate::janelas::{telas, Item, Tela};
use crate::util;
use nucleo::config::Config;
use nucleo::monitores::em_ordem;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ILHA: usize = 5000;
const BARRA: usize = 5100;

/// Os grupos do botão direito; nada com um monitor só.
pub fn itens(com_a_ilha: bool) -> Vec<Item> {
    let telas = telas();
    let texto = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let Some(c) = Config::ler(&texto).filter(|_| telas.len() > 1) else { return vec![] };
    let (ilha, mut barra) = c.monitores(telas.len());
    if c.sem_barra_propria() {
        barra = 0; // a do Windows está sempre no principal
    }
    let grupo = |nome, base: usize, marcado: usize| {
        let um = |(i, t): (usize, &Tela)| {
            let (l, t, r, b) = t.area;
            let extra = if i == 0 { ", principal" } else { "" };
            Item::Texto(base + i, format!("Monitor {} ({} x {}{extra})", i + 1, r - l, b - t), i == marcado)
        };
        Item::Grupo(nome, telas.iter().enumerate().map(um).collect())
    };
    let mut l = vec![];
    if com_a_ilha {
        l.push(grupo("Monitor da ilha", ILHA, ilha));
    }
    l.push(grupo("Monitor da barra e do dock", BARRA, barra));
    l
}
/// Devolve se o número era de um dos nossos. Quem muda as coisas de lugar é o vigia da configuração.
pub fn escolher(id: usize) -> bool {
    let (nome, i) = match id {
        ILHA..BARRA => ("Monitor", id - ILHA),
        BARRA..5200 => ("MonitorBarra", id - BARRA),
        _ => return false,
    };
    util::mudar_json(|v| {
        if nome == "MonitorBarra" && Config::ler(&v.to_string()).is_some_and(|c| c.sem_barra_propria()) {
            so_no_principal();
        }
        // Mudar a ilha não pode levar junto a barra que estava "no mesmo da ilha"
        if nome == "Monitor" && v["MonitorBarra"].as_i64().unwrap_or(-1) < 0 {
            v["MonitorBarra"] = v["Monitor"].as_i64().unwrap_or(0).into();
        }
        v[nome] = i.into();
    });
    true
}

/// A barra do Windows vai para o monitor escolhido. Devolve se algo mudou.
pub fn levar_a_do_windows(c: &Config) -> bool {
    let telas = telas();
    let (ilha, barra) = c.monitores(telas.len());
    if telas.len() < 2 {
        return false;
    }
    if barra == 0 {
        return false;
    }
    if let Err(e) = unsafe { tornar_principal(&telas, barra) } {
        util::anotar(&format!("monitor da barra do Windows: {e}"));
        return false;
    }
    so_no_principal();
    // Com outro principal os números mudam: a ilha continua no mesmo monitor de verdade
    let areas: Vec<_> = telas.iter().map(|t| t.area).collect();
    let novo = em_ordem(&areas, barra).iter().position(|i| *i == ilha).unwrap_or(0);
    util::mudar_json(|v| (v["Monitor"], v["MonitorBarra"]) = (novo.into(), 0.into()));
    util::anotar(&format!("monitor principal agora é o que era o {}; a ilha fica no {}", barra + 1, novo + 1));
    true
}
fn nome_do(t: &Tela) -> Result<[u16; 32]> {
    let mut i = MONITORINFOEXW::default();
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let meio = POINT {
        x: (t.area.0 + t.area.2) / 2,
        y: (t.area.1 + t.area.3) / 2,
    };
    unsafe { GetMonitorInfoW(MonitorFromPoint(meio, MONITOR_DEFAULTTONEAREST), &mut i as *mut _ as _).ok()? };
    Ok(i.szDevice)
}
/// O principal é o que fica no canto (0, 0): todos andam juntos, e o arranjo entre eles não muda.
unsafe fn tornar_principal(telas: &[Tela], qual: usize) -> Result<()> {
    let falhou = |oque: &str| Error::new(E_FAIL, oque);
    let (x, y) = (telas[qual].area.0, telas[qual].area.1);
    let guardar = CDS_UPDATEREGISTRY | CDS_NORESET;
    let mut ordem: Vec<usize> = (0..telas.len()).collect();
    ordem.sort_by_key(|i| *i != qual); // o novo principal primeiro
    for i in ordem {
        let nome = nome_do(&telas[i])?;
        let nome = PCWSTR(nome.as_ptr());
        let mut m = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if !EnumDisplaySettingsW(nome, ENUM_CURRENT_SETTINGS, &mut m).as_bool() {
            return Err(falhou("não li a posição de um monitor"));
        }
        m.dmFields = DM_POSITION;
        m.Anonymous1.Anonymous2.dmPosition = POINTL {
            x: telas[i].area.0 - x,
            y: telas[i].area.1 - y,
        };
        let jeito = if i == qual { guardar | CDS_SET_PRIMARY } else { guardar };
        if ChangeDisplaySettingsExW(nome, Some(&m), None, jeito, None) != DISP_CHANGE_SUCCESSFUL {
            return Err(falhou("o Windows não aceitou a mudança"));
        }
    }
    if ChangeDisplaySettingsExW(None, None, None, CDS_TYPE(0), None) != DISP_CHANGE_SUCCESSFUL {
        return Err(falhou("o Windows não aplicou a mudança"));
    }
    Ok(())
}
/// Se o Windows repete a barra em todos os monitores, passa a mostrar só no principal.
fn so_no_principal() {
    const AVANCADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    if util::ler_dword(AVANCADO, "MMTaskbarEnabled").unwrap_or(0) == 0 {
        return;
    }
    let nao = 0u32;
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(AVANCADO),
            w!("MMTaskbarEnabled"),
            REG_DWORD.0,
            Some(&nao as *const _ as _),
            4,
        );
    }
    // Um programa travado não pode segurar a ilha
    std::thread::spawn(|| unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("TraySettings").0 as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
    });
}
