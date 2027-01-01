//! O que o painel da ilha controla: brilho dos monitores, Wi-Fi, Bluetooth e por onde o som sai.
//! Falar com um monitor pelo cabo demora; cada assunto tem a sua thread, que só existe com o painel aberto.
use crate::evento::{enviar, Evento};
use crate::janelas::telas;
use crate::util::anotar;
use nucleo::widgets::Clima;
use std::sync::mpsc::{channel, Sender};
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Devices::Radios::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::IO::DeviceIoControl;

pub enum Novidade {
    /// O nome de cada controle e o nível, de 0 a 1.
    Brilho(Vec<(String, f32)>),
    /// Ligados? `None` se o PC não tem.
    Radios(Option<bool>, Option<bool>),
    /// Os pen drives ligados.
    Discos(Vec<crate::discos::Disco>),
    /// O tempo lá fora, e a que horas o sol nasce e se põe.
    Ceu(Clima, Option<(u32, u32)>),
    Ar(crate::ar::Visto),
    /// A conversão andou: `converter::como_esta` diz como.
    Conversao,
    /// O que este painel mostra mudou.
    Mudou(crate::util::Comando),
}

// ---------------------------------------------------------------- brilho

enum Tela {
    /// Pelo cabo, com o mínimo e o máximo dele.
    Monitor(HANDLE, u32, u32),
    /// A do próprio notebook.
    Notebook(HANDLE),
}
/// Muda o brilho de um deles. Solto, a thread devolve os monitores e acaba.
pub fn brilho() -> Sender<(usize, f32)> {
    let (envia, recebe) = channel::<(usize, f32)>();
    thread::spawn(move || unsafe {
        let telas = achar();
        enviar(Evento::Rapido(Novidade::Brilho(telas.iter().map(|t| (t.0.clone(), t.2)).collect())));
        while let Ok(primeiro) = recebe.recv() {
            // Arrastando chegam dezenas por segundo, e o monitor não acompanha: vale o último de cada um
            let mut novos = vec![None; telas.len()];
            for (i, v) in std::iter::once(primeiro).chain(recebe.try_iter()) {
                if let Some(n) = novos.get_mut(i) {
                    *n = Some(v);
                }
            }
            for (t, v) in telas.iter().zip(novos) {
                if let Some(v) = v {
                    mudar(&t.1, v);
                }
            }
        }
        telas.into_iter().for_each(|t| soltar(t.1));
    });
    envia
}
/// Todos no mesmo brilho, de uma vez só.
pub fn por_brilho(v: f32) {
    thread::spawn(move || unsafe {
        for (_, t, _) in achar() {
            mudar(&t, v);
            soltar(t);
        }
    });
}
unsafe fn soltar(t: Tela) {
    match t {
        Tela::Monitor(h, ..) => {
            let _ = DestroyPhysicalMonitor(h);
        }
        Tela::Notebook(h) => {
            let _ = CloseHandle(h);
        }
    }
}
unsafe fn achar() -> Vec<(String, Tela, f32)> {
    let todas = telas();
    let mut l = vec![];
    for (i, t) in todas.iter().enumerate() {
        let (a, mut n) = (t.area, 0);
        let meio = POINT {
            x: (a.0 + a.2) / 2,
            y: (a.1 + a.3) / 2,
        };
        let m = MonitorFromPoint(meio, MONITOR_DEFAULTTONEAREST);
        if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).is_err() || n == 0 {
            continue;
        }
        let mut fisicos = vec![PHYSICAL_MONITOR::default(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(m, &mut fisicos).is_err() {
            continue;
        }
        for f in fisicos {
            let h = f.hPhysicalMonitor;
            match ler(h) {
                Some((menor, agora, maior)) => {
                    let nome = if todas.len() > 1 {
                        format!("Brilho do monitor {}", i + 1)
                    } else {
                        "Brilho".into()
                    };
                    l.push((nome, Tela::Monitor(h, menor, maior), (agora.saturating_sub(menor)) as f32 / (maior - menor) as f32));
                }
                None => {
                    let _ = DestroyPhysicalMonitor(h);
                }
            }
        }
    }
    l.extend(notebook());
    l
}
/// Alguns monitores não respondem na primeira.
unsafe fn ler(h: HANDLE) -> Option<(u32, u32, u32)> {
    for vez in 0..3 {
        if vez > 0 {
            thread::sleep(Duration::from_millis(60));
        }
        let (mut menor, mut agora, mut maior) = (0, 0, 0);
        if GetMonitorBrightness(h, &mut menor, &mut agora, &mut maior) != 0 && maior > menor {
            return Some((menor, agora, maior));
        }
    }
    None
}
const LER_TELA: u32 = 0x0023_0498;
const MUDAR_TELA: u32 = 0x0023_049C;
unsafe fn notebook() -> Option<(String, Tela, f32)> {
    let acesso = (GENERIC_READ | GENERIC_WRITE).0;
    let junto = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let h = CreateFileW(w!(r"\\.\LCD"), acesso, junto, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
    // Se vale na tomada, na bateria ou nas duas; e o nível de cada uma, em porcentagem
    let (mut b, mut n) = ([0u8; 3], 0);
    let r = DeviceIoControl(h, LER_TELA, None, 0, Some(b.as_mut_ptr() as _), 3, Some(&mut n), None);
    if r.is_err() || n < 3 {
        let _ = CloseHandle(h);
        return None;
    }
    let nivel = if b[0] == 2 { b[2] } else { b[1] };
    Some(("Brilho da tela".into(), Tela::Notebook(h), nivel.min(100) as f32 / 100.0))
}
unsafe fn mudar(t: &Tela, v: f32) {
    let v = v.clamp(0.0, 1.0);
    match t {
        Tela::Monitor(h, menor, maior) => {
            SetMonitorBrightness(*h, menor + ((maior - menor) as f32 * v).round() as u32);
        }
        Tela::Notebook(h) => {
            let p = (v * 100.0).round() as u8;
            let b = [3u8, p, p];
            let _ = DeviceIoControl(*h, MUDAR_TELA, Some(b.as_ptr() as _), 3, None, 0, None, None);
        }
    }
}

// ---------------------------------------------------------------- Wi-Fi e Bluetooth

/// Liga ou desliga: o Bluetooth com `true` na frente, o Wi-Fi com `false`.
pub fn radios() -> Sender<(bool, bool)> {
    let (envia, recebe) = channel::<(bool, bool)>();
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let todos = match achar_radios() {
            Ok(t) => t,
            Err(e) => {
                anotar(&format!("Wi-Fi e Bluetooth: {e}"));
                vec![]
            }
        };
        let contar = || {
            let um = |k| todos.iter().find(|r| r.Kind() == Ok(k)).map(|r| r.State() == Ok(RadioState::On));
            enviar(Evento::Rapido(Novidade::Radios(um(RadioKind::WiFi), um(RadioKind::Bluetooth))));
        };
        contar();
        while let Ok((bluetooth, ligar)) = recebe.recv() {
            let qual = if bluetooth { RadioKind::Bluetooth } else { RadioKind::WiFi };
            let estado = if ligar { RadioState::On } else { RadioState::Off };
            for r in todos.iter().filter(|r| r.Kind() == Ok(qual)) {
                if let Err(e) = r.SetStateAsync(estado).and_then(|a| a.join()) {
                    anotar(&format!("Wi-Fi e Bluetooth: {e}"));
                }
            }
            contar(); // o que ficou de verdade, mesmo se o Windows não deixou
        }
    });
    envia
}
fn achar_radios() -> Result<Vec<Radio>> {
    Radio::RequestAccessAsync()?.join()?;
    Ok(Radio::GetRadiosAsync()?.join()?.into_iter().collect())
}

// ---------------------------------------------------------------- saída de som

pub struct Saida {
    pub id: String,
    pub nome: String,
    pub atual: bool,
}
const NOME_DO_APARELHO: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
pub fn saidas() -> Vec<Saida> {
    unsafe { ler_saidas() }.unwrap_or_default()
}
unsafe fn ler_saidas() -> Result<Vec<Saida>> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let id = |d: &IMMDevice| d.GetId().map(|p| crate::apps::texto(p));
    let atual = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
    let todas = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut l = vec![];
    for i in 0..todas.GetCount()? {
        let d = todas.Item(i)?;
        let Ok(id) = id(&d) else { continue };
        let nome = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&NOME_DO_APARELHO)).map(|n| n.to_string());
        l.push(Saida {
            atual: id == atual,
            nome: nome.unwrap_or_else(|_| format!("Saída {}", i + 1)),
            id,
        });
    }
    Ok(l)
}

/// Escolher a saída padrão não está na documentação do Windows, mas é por aqui que o próprio painel dele faz.
/// Só a ordem das funções importa; as que não usamos estão aí para contar lugar.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn formato(&self) -> HRESULT;
    unsafe fn formato_do_aparelho(&self) -> HRESULT;
    unsafe fn voltar_formato(&self) -> HRESULT;
    unsafe fn mudar_formato(&self) -> HRESULT;
    unsafe fn periodo(&self) -> HRESULT;
    unsafe fn mudar_periodo(&self) -> HRESULT;
    unsafe fn partilha(&self) -> HRESULT;
    unsafe fn mudar_partilha(&self) -> HRESULT;
    unsafe fn propriedade(&self) -> HRESULT;
    unsafe fn mudar_propriedade(&self) -> HRESULT;
    unsafe fn padrao(&self, id: PCWSTR, papel: ERole) -> HRESULT;
}
pub fn usar_saida(id: &str) {
    const AJUSTES: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let id = HSTRING::from(id);
    let r = unsafe {
        CoCreateInstance::<_, IPolicyConfig>(&AJUSTES, None, CLSCTX_ALL).and_then(|p| {
            for papel in [eConsole, eMultimedia, eCommunications] {
                p.padrao(PCWSTR(id.as_ptr()), papel).ok()?;
            }
            Ok(())
        })
    };
    if let Err(e) = r {
        anotar(&format!("saída de som: {e}"));
    }
}
