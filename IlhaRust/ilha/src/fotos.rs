//! O widget de fotos: uma de cada vez, da pasta que a pessoa escolheu, já do tamanho em que aparece. Entre uma e outra não
//! fica thread, lista nem arquivo aberto.
use crate::evento::{enviar, Evento, NoDock};
use crate::{espiar, util, vigia};
use nucleo::espiar::{jeito, Jeito};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::NORMAL_PRIORITY_CLASS;
use windows::Win32::UI::Shell::*;

const PEDIDO: &str = "--escolher-fotos";
static LENDO: AtomicBool = AtomicBool::new(false);

/// A que vem depois de `atual`, na ordem dos nomes, e no fim a primeira de novo. A resposta chega como `NoDock::Foto`.
pub fn proxima(pasta: String, atual: String, lado: u32) {
    if LENDO.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let pasta = if pasta.trim().is_empty() { imagens() } else { Some(PathBuf::from(pasta)) };
            let mut depois_de = PathBuf::from(atual);
            // Algumas podem estar estragadas
            for _ in 0..6 {
                let Some(f) = pasta.as_deref().and_then(|p| seguinte(p, &depois_de)) else { break };
                if let Ok(c) = espiar::imagem(&HSTRING::from(f.as_os_str()), (lado, lado)) {
                    enviar(Evento::Dock(NoDock::Foto(f.to_string_lossy().into_owned(), c)));
                    break;
                }
                depois_de = f;
            }
            CoUninitialize();
        }
        LENDO.store(false, SeqCst);
    });
}
unsafe fn imagens() -> Option<PathBuf> {
    let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s.map(PathBuf::from)
}
/// Só guarda dois nomes, por maior que seja a pasta.
fn seguinte(pasta: &Path, atual: &Path) -> Option<PathBuf> {
    let (mut primeira, mut proxima): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    let (mut pastas, mut vistas) = (vec![(pasta.to_path_buf(), 0)], 0);
    while let Some((p, fundo)) = pastas.pop() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            vistas += 1;
            if vistas > 30_000 {
                return proxima.or(primeira);
            }
            let (Ok(tipo), c) = (e.file_type(), e.path()) else { continue };
            if tipo.is_dir() {
                if fundo < 3 {
                    pastas.push((c, fundo + 1));
                }
                continue;
            }
            if jeito(&c.to_string_lossy()) != Jeito::Imagem || c.extension().is_some_and(|x| x.eq_ignore_ascii_case("ico")) {
                continue;
            }
            let depois = c.as_path() > atual && proxima.as_ref().is_none_or(|p| c < *p);
            let antes = primeira.as_ref().is_none_or(|p| c < *p);
            if !(depois || antes) || so_na_nuvem(&c) {
                continue;
            }
            if depois {
                proxima = Some(c.clone());
            }
            if antes {
                primeira = Some(c);
            }
        }
    }
    proxima.or(primeira)
}
/// Ler uma dessas baixaria o arquivo.
fn so_na_nuvem(c: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS};
    let so_la = FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    unsafe { GetFileAttributesW(&HSTRING::from(c.as_os_str())) & so_la != 0 }
}
/// A janela do Windows de escolher pasta pesa bastante: abre em outra cópia, que fecha junto com ela.
pub fn escolher_pasta() {
    vigia::outra_copia_com(PEDIDO.into(), NORMAL_PRIORITY_CLASS);
}
pub fn ser(argumentos: &[String]) -> bool {
    if !argumentos.iter().any(|a| a == PEDIDO) {
        return false;
    }
    let escolher = || -> Result<String> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            d.SetTitle(w!("Escolha a pasta das fotos"))?;
            d.Show(None)?;
            let nome = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = nome.to_string();
            CoTaskMemFree(Some(nome.0 as _));
            Ok(s?)
        }
    };
    if let Ok(pasta) = escolher() {
        util::mudar_json(|v| v["FotosPasta"] = pasta.into());
    }
    true
}
