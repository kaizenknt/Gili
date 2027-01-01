//! A captura de tela que acabou de ser feita aparece na ilha, e dali se arrasta para qualquer programa.
use crate::evento::{enviar, Evento};
use crate::midia::Capa;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE};
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::*;

/// Largura da imagem reduzida, suficiente para telas com escala de 200%.
const LARGURA: u32 = 320;

pub fn pasta() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
/// Dorme até o Windows gravar uma captura nova na pasta de capturas (Win+Shift+S, Win+PrtScn, Print Screen).
pub fn vigiar() {
    thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Some(pasta) = pasta() else { return };
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(pasta.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME) else {
            return;
        };
        let mut ultima = mais_nova(&pasta);
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            let nova = mais_nova(&pasta);
            if nova != ultima {
                // Excluir a última também muda a mais nova, mas essa não é recente
                let recente = nova.as_ref().and_then(|n| n.0.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(10));
                ultima = nova;
                if let Some((_, arquivo)) = ultima.as_ref().filter(|_| recente) {
                    // O arquivo aparece antes de estar inteiro
                    let imagem = (0..8).find_map(|_| {
                        thread::sleep(Duration::from_millis(120));
                        reduzir(arquivo).ok()
                    });
                    if let Some(i) = imagem {
                        enviar(Evento::Captura(arquivo.to_string_lossy().into_owned(), i));
                    }
                }
            }
            if FindNextChangeNotification(h).is_err() {
                return;
            }
        }
    });
}
fn mais_nova(pasta: &Path) -> Option<(std::time::SystemTime, PathBuf)> {
    let arquivos = std::fs::read_dir(pasta).ok()?.flatten();
    let imagens = arquivos.filter(|a| {
        let nome = a.file_name().to_string_lossy().to_lowercase();
        nome.ends_with(".png") || nome.ends_with(".jpg")
    });
    imagens.filter_map(|a| Some((a.metadata().ok()?.created().ok()?, a.path()))).max()
}
pub unsafe fn reduzir(arquivo: &Path) -> Result<Capa> {
    let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let nome = HSTRING::from(arquivo.as_os_str());
    let quadro = fabrica
        .CreateDecoderFromFilename(&nome, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?
        .GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    quadro.GetSize(&mut w, &mut h)?;
    // O lado que sobra é cortado na hora de pintar
    let k = (LARGURA as f32 / w.max(1) as f32).max(LARGURA as f32 * 0.5634 / h.max(1) as f32).min(1.0);
    let menor = fabrica.CreateBitmapScaler()?;
    let lado = |v: u32| ((v as f32 * k) as u32).max(1);
    menor.Initialize(&quadro, lado(w), lado(h), WICBitmapInterpolationModeFant)?;
    crate::icones::pixels(&menor.cast()?)
}

/// Arrasta o arquivo para outro programa. Devolve se alguém recebeu.
pub fn arrastar(janela: HWND, arquivo: &str) -> bool {
    unsafe {
        let r = (|| -> Result<_> {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(arquivo), None)?;
            let dados: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
            SHDoDragDrop(Some(janela), &dados, None, DROPEFFECT_COPY | DROPEFFECT_LINK)
        })();
        r.is_ok_and(|e| e != DROPEFFECT_NONE)
    }
}
/// Para a Lixeira, de onde dá para recuperar.
pub fn excluir(arquivo: String) {
    thread::spawn(move || unsafe {
        let nome: Vec<u16> = arquivo.encode_utf16().chain([0, 0]).collect(); // a lista termina com dois zeros
        let mut op = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: PCWSTR(nome.as_ptr()),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
            ..Default::default()
        };
        SHFileOperationW(&mut op);
    });
}
