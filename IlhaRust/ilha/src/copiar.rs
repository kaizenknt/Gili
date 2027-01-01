//! Ler o que foi copiado e pôr de volta. Nada disso vai para o disco.
use crate::util::anotar;
use nucleo::gaveta::Item;
use std::thread;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{OleFlushClipboard, OleSetClipboard, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;

struct Aberta;
impl Aberta {
    /// Outro programa pode estar usando: tenta algumas vezes.
    fn abrir(dona: HWND) -> Option<Aberta> {
        (0..5).find_map(|i| {
            if i > 0 {
                thread::sleep(Duration::from_millis(15));
            }
            unsafe { OpenClipboard(Some(dona)) }.ok().map(|_| Aberta)
        })
    }
}
impl Drop for Aberta {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
fn tem(formato: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(formato) }.is_ok()
}
/// Gerenciadores de senha marcam o que copiam para ninguém guardar.
unsafe fn particular() -> bool {
    if tem(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"))) {
        return true;
    }
    let pode = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
    let Ok(h) = GetClipboardData(pode) else { return false };
    let g = HGLOBAL(h.0);
    let p = GlobalLock(g) as *const u32;
    let nao = !p.is_null() && GlobalSize(g) >= 4 && p.read_unaligned() == 0;
    let _ = GlobalUnlock(g);
    nao
}

/// O texto que está copiado agora, seja de quem for.
pub fn texto_de_agora(dona: HWND) -> Option<String> {
    let _aberta = Aberta::abrir(dona)?;
    unsafe { texto() }
}
unsafe fn texto() -> Option<String> {
    if !tem(CF_UNICODETEXT.0 as u32) {
        return None;
    }
    let g = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
    let p = GlobalLock(g) as *const u16;
    if p.is_null() {
        return None;
    }
    let t = std::slice::from_raw_parts(p, GlobalSize(g) / 2);
    let fim = t.iter().position(|c| *c == 0).unwrap_or(t.len());
    let texto = String::from_utf16_lossy(&t[..fim]);
    let _ = GlobalUnlock(g);
    Some(texto)
}
pub fn ler(dona: HWND) -> Vec<Item> {
    unsafe {
        if GetClipboardOwner().is_ok_and(|h| h == dona) {
            return vec![]; // fomos nós
        }
        let Some(_aberta) = Aberta::abrir(dona) else { return vec![] };
        if particular() {
            return vec![];
        }
        if tem(CF_HDROP.0 as u32) {
            let Ok(h) = GetClipboardData(CF_HDROP.0 as u32) else { return vec![] };
            let lista = HDROP(h.0);
            let n = DragQueryFileW(lista, u32::MAX, None).min(10);
            let arquivo = |i| {
                let mut t = vec![0u16; DragQueryFileW(lista, i, None) as usize + 1];
                let n = DragQueryFileW(lista, i, Some(&mut t)) as usize;
                Item::Arquivo(String::from_utf16_lossy(&t[..n]))
            };
            return (0..n).map(arquivo).collect();
        }
        texto().map(Item::Texto).into_iter().collect()
    }
}

/// Os fixados ficam num arquivo que só esta conta do Windows consegue abrir.
pub fn guardar_fixados(l: &[Item]) {
    let arquivo = crate::util::pasta().join("fixados.bin");
    if l.is_empty() {
        let _ = std::fs::remove_file(arquivo);
        return;
    }
    let lista: Vec<_> = l
        .iter()
        .map(|i| match i {
            Item::Texto(t) => serde_json::json!({ "T": t }),
            Item::Arquivo(a) => serde_json::json!({ "A": a }),
        })
        .collect();
    let claro = serde_json::Value::from(lista).to_string().into_bytes();
    let r = cifrar(&claro, true).and_then(|b| std::fs::write(arquivo, b).map_err(|e| Error::new(E_FAIL, e.to_string())));
    if let Err(e) = r {
        anotar(&format!("não gravei os copiados fixados: {e}"));
    }
}
pub fn ler_fixados() -> Vec<Item> {
    let Ok(b) = std::fs::read(crate::util::pasta().join("fixados.bin")) else {
        return vec![];
    };
    let lido = cifrar(&b, false)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .unwrap_or_default();
    let um = |v: &serde_json::Value| match (v["T"].as_str(), v["A"].as_str()) {
        (Some(t), _) => Some(Item::Texto(t.into())),
        (_, Some(a)) => Some(Item::Arquivo(a.into())),
        _ => None,
    };
    lido.as_array().map(|l| l.iter().filter_map(um).collect()).unwrap_or_default()
}
/// Quem cifra é o Windows, com a senha da conta da pessoa.
fn cifrar(b: &[u8], esconder: bool) -> Result<Vec<u8>> {
    let entra = CRYPT_INTEGER_BLOB {
        cbData: b.len() as u32,
        pbData: b.as_ptr() as _,
    };
    let mut sai = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if esconder {
            CryptProtectData(&entra, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sai)?;
        } else {
            CryptUnprotectData(&entra, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sai)?;
        }
        let r = std::slice::from_raw_parts(sai.pbData, sai.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(sai.pbData as _)));
        Ok(r)
    }
}

/// Só copia, sem colar.
pub fn copiar(dona: HWND, t: &str) {
    if let Err(e) = unsafe { por_texto(dona, t) } {
        anotar(&format!("não consegui copiar: {e}"));
    }
}
/// Copia de novo e cola onde a pessoa estava escrevendo.
pub fn colar(dona: HWND, i: &Item) {
    let r = match i {
        Item::Texto(t) => unsafe { por_texto(dona, t) },
        Item::Arquivo(a) => unsafe { por_arquivo(a) },
    };
    match r {
        Ok(()) => ctrl_v(),
        Err(e) => anotar(&format!("não consegui copiar: {e}")),
    }
}
unsafe fn por_texto(dona: HWND, t: &str) -> Result<()> {
    let texto: Vec<u16> = t.encode_utf16().chain([0]).collect();
    let _aberta = Aberta::abrir(dona).ok_or_else(Error::from_thread)?;
    EmptyClipboard()?;
    let g = GlobalAlloc(GMEM_MOVEABLE, texto.len() * 2)?;
    let p = GlobalLock(g) as *mut u16;
    if p.is_null() {
        let e = Error::from_thread();
        let _ = GlobalFree(Some(g));
        return Err(e);
    }
    std::ptr::copy_nonoverlapping(texto.as_ptr(), p, texto.len());
    let _ = GlobalUnlock(g);
    // Se deu certo a memória passa a ser do Windows; se não, continua nossa
    SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(g.0))).map(drop).inspect_err(|_| {
        let _ = GlobalFree(Some(g));
    })
}
unsafe fn por_arquivo(a: &str) -> Result<()> {
    let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(a), None)?;
    let dados: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
    OleSetClipboard(&dados)?;
    OleFlushClipboard()
}
fn ctrl_v() {
    let tecla = |t: VIRTUAL_KEY, solta: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: t,
                dwFlags: if solta { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    let teclas = [tecla(VK_CONTROL, false), tecla(VK_V, false), tecla(VK_V, true), tecla(VK_CONTROL, true)];
    unsafe { SendInput(&teclas, size_of::<INPUT>() as i32) };
}
