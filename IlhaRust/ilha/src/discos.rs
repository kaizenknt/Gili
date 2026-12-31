//! Pen drives, cartões e HDs externos que estão ligados agora: o nome, quanto cabe e ejetar com segurança.
use crate::evento::{enviar, Evento};
use crate::rapido::Novidade;
use crate::util;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

#[derive(Clone, PartialEq)]
pub struct Disco {
    /// `E:\`
    pub letra: String,
    pub nome: String,
    pub livre: String,
}

/// Um disco pode estar dormindo: numa thread, e a resposta chega ao painel.
pub fn procurar() {
    std::thread::spawn(|| enviar(Evento::Rapido(Novidade::Discos(listar()))));
}
fn listar() -> Vec<Disco> {
    let letras = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| letras >> i & 1 == 1)
        .filter_map(|i| unsafe { ler((b'A' + i) as char) })
        .collect()
}
unsafe fn ler(letra: char) -> Option<Disco> {
    let raiz = format!(r"{letra}:\");
    let nome_dele = HSTRING::from(raiz.as_str());
    const REMOVIVEL: u32 = 2;
    const FIXO: u32 = 3;
    let tipo = GetDriveTypeW(&nome_dele);
    if !(tipo == REMOVIVEL || tipo == FIXO && de_fora(letra)) {
        return None;
    }
    // Um leitor de cartões vazio também tem letra, mas não tem volume
    let mut nome = [0u16; 64];
    GetVolumeInformationW(&nome_dele, Some(&mut nome), None, None, None, None).ok()?;
    let nome = String::from_utf16_lossy(&nome[..nome.iter().position(|c| *c == 0).unwrap_or(0)]);
    let mut livre = 0u64;
    let _ = GetDiskFreeSpaceExW(&nome_dele, Some(&mut livre), None, None);
    let gb = livre as f64 / (1u64 << 30) as f64;
    Some(Disco {
        nome: if nome.is_empty() {
            format!("Disco {letra}:")
        } else {
            format!("{nome} ({letra}:)")
        },
        livre: if gb >= 1000.0 {
            format!("{:.1} TB", gb / 1024.0).replace('.', ",")
        } else {
            format!("{gb:.0} GB")
        },
        letra: raiz,
    })
}
/// Um HD externo se diz fixo como os de dentro: o que muda é por onde ele está ligado.
unsafe fn de_fora(letra: char) -> bool {
    const PERGUNTA: u32 = 0x002D_1400; // IOCTL_STORAGE_QUERY_PROPERTY
    const BARRAMENTO: usize = 28; // onde a resposta diz isso (STORAGE_DEVICE_DESCRIPTOR.BusType)
    const USB: u32 = 7;
    let junto = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let volume = HSTRING::from(format!(r"\\.\{letra}:"));
    let Ok(h) = CreateFileW(&volume, 0, junto, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else {
        return false;
    };
    let (qual, mut r, mut n) = ([0u32; 3], [0u8; 512], 0);
    let deu = DeviceIoControl(h, PERGUNTA, Some(qual.as_ptr() as _), 12, Some(r.as_mut_ptr() as _), 512, Some(&mut n), None);
    let _ = CloseHandle(h);
    deu.is_ok() && n as usize >= BARRAMENTO + 4 && r[BARRAMENTO..BARRAMENTO + 4] == USB.to_le_bytes()
}
/// Pede ao Windows, como no botão direito do Explorador, e conta na ilha no que deu.
pub fn ejetar(d: Disco) {
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let (verbo, raiz) = (h!("eject"), HSTRING::from(d.letra.as_str()));
        let mut pedido = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: PCWSTR(verbo.as_ptr()),
            lpFile: PCWSTR(raiz.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut pedido) {
            util::anotar(&format!("ejetar: {e}"));
        }
        let letra = d.letra.chars().next().unwrap_or('A');
        let saiu = (0..25).any(|_| {
            std::thread::sleep(Duration::from_millis(200));
            ler(letra).is_none()
        });
        enviar(Evento::Organizou(if saiu {
            format!("Pode tirar: {}", d.nome)
        } else {
            "Não deu: algo no disco está aberto".into()
        }));
        if com {
            CoUninitialize();
        }
    });
}
