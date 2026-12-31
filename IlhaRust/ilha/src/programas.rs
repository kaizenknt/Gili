//! O nome de cada programa, como aparece nas propriedades do arquivo.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{CloseHandle, E_ACCESSDENIED};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};

/// "Google Chrome", ou o nome do arquivo quando ele não diz.
pub fn nome(pid: u32) -> String {
    nome_do_arquivo(&caminho(pid).unwrap_or_default())
}
pub fn nome_do_arquivo(caminho: &str) -> String {
    thread_local!(static VISTOS: RefCell<HashMap<String, String>> = RefCell::default());
    VISTOS.with_borrow_mut(|v| {
        if let Some(n) = v.get(caminho) {
            return n.clone();
        }
        let n = if caminho.to_lowercase().starts_with("shell:") {
            nome_na_lista(caminho)
        } else {
            descricao(caminho)
        };
        let n = n.unwrap_or_else(|| sem_extensao(caminho));
        v.insert(caminho.to_string(), n.clone());
        n
    })
}
/// O nome de um app da Loja, como no menu Iniciar.
fn nome_na_lista(endereco: &str) -> Option<String> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(endereco), None).ok()?;
        item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(|p| crate::apps::texto(p)).filter(|n| !n.is_empty())
    }
}
/// O nome do arquivo, sem a pasta e sem o ".exe".
pub fn sem_extensao(caminho: &str) -> String {
    let nome = caminho.rsplit(['\\', '/']).next().unwrap_or_default();
    Path::new(nome).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn caminho(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut texto = [0u16; 1024];
        let mut n = texto.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(texto.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok().map(|_| String::from_utf16_lossy(&texto[..n as usize]))
    }
}

/// Encerra na hora, sem perguntar nada. O que for de administrador, o Windows pede a permissão.
pub fn encerrar(pids: &[u32]) {
    let mut negados = String::new();
    for p in pids {
        let r = unsafe {
            OpenProcess(PROCESS_TERMINATE, false, *p).and_then(|h| {
                let r = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
                r
            })
        };
        if r.is_err_and(|e| e.code() == E_ACCESSDENIED) {
            negados += &format!(" /PID {p}");
        }
    }
    if !negados.is_empty() {
        crate::util::executar_como_administrador_escondido("taskkill.exe", &format!("/F{negados}"));
    }
}

fn descricao(caminho: &str) -> Option<String> {
    unsafe {
        let arquivo = HSTRING::from(caminho);
        let tamanho = GetFileVersionInfoSizeW(&arquivo, None);
        if tamanho == 0 {
            return None;
        }
        let mut dados = vec![0u32; tamanho.div_ceil(4) as usize]; // u32 para ficar alinhado
        GetFileVersionInfoW(&arquivo, None, tamanho, dados.as_mut_ptr() as _).ok()?;
        let procurar = |oque: &str| {
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            let achou = VerQueryValueW(dados.as_ptr() as _, &HSTRING::from(oque), &mut p, &mut n).as_bool();
            (achou && !p.is_null() && n > 0).then_some((p, n as usize))
        };
        // O idioma do arquivo primeiro; depois os que todo mundo usa
        let mut idiomas = vec![];
        if let Some((p, n)) = procurar(r"\VarFileInfo\Translation").filter(|t| t.1 >= 4) {
            let t = std::slice::from_raw_parts(p as *const u16, n / 2);
            idiomas.push(format!("{:04x}{:04x}", t[0], t[1]));
        }
        idiomas.extend(["040904b0", "040904e4", "04090000"].map(String::from));
        idiomas.iter().find_map(|i| {
            let (p, n) = procurar(&format!(r"\StringFileInfo\{i}\FileDescription"))?;
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, n));
            let t = t.trim_end_matches('\0').trim();
            (!t.is_empty()).then(|| t.to_string())
        })
    }
}
