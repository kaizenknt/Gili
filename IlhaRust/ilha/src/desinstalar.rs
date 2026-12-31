//! Desinstalar um app pelo Iniciar, com o desinstalador dele, e abrir como administrador.
//! Só abre o que o próprio programa registrou no Windows; nada é apagado por nós.
use crate::apps::PASTA;
use crate::evento::{enviar, Evento};
use crate::{responder, util};
use nucleo::desinstalar::{achar, separar, Entrada};
use nucleo::iniciar::App;
use windows::core::*;
use windows::Management::Deployment::PackageManager;
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

/// Um app da Loja: não tem desinstalador próprio nem abre como administrador.
fn da_loja(a: &App) -> bool {
    a.comando.strip_prefix(PASTA).is_some_and(|id| id.contains('!'))
}
/// É um programa que se instala? Arquivos, jogos da Steam e endereços não são.
pub fn serve(a: &App) -> bool {
    let c = a.comando.to_lowercase();
    a.comando.starts_with(PASTA) || c.ends_with(".exe") || c.ends_with(".lnk")
}
pub fn pode_como_administrador(a: &App) -> bool {
    serve(a) && !da_loja(a)
}
fn com_com(f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        f();
        if com {
            CoUninitialize();
        }
    });
}
/// O executável de um app da lista.
fn alvo(a: &App) -> Option<String> {
    if a.comando.to_lowercase().ends_with(".exe") {
        return Some(a.comando.clone());
    }
    unsafe {
        if a.comando.to_lowercase().ends_with(".lnk") {
            return crate::soltar::alvo_do_atalho(&a.comando).ok().map(|a| a.0);
        }
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(&a.comando), None).ok()?;
        let p = item.GetString(&PKEY_Link_TargetParsingPath).ok()?;
        Some(crate::apps::texto(p)).filter(|t| !t.is_empty())
    }
}
pub fn como_administrador(a: App) {
    com_com(move || match alvo(&a).filter(|t| t.to_lowercase().ends_with(".exe")) {
        Some(exe) => util::executar(&exe, &a.argumentos, true),
        None => util::executar(&a.comando, &a.argumentos, true),
    });
}
pub fn desinstalar(a: App) {
    com_com(move || {
        if da_loja(&a) {
            let recado = match tirar_da_loja(&a) {
                Ok(()) => format!("Desinstalado: {}", a.nome),
                Err(e) => {
                    util::anotar(&format!("desinstalar {}: {e}", a.nome));
                    format!("O Windows não deixou tirar: {}", a.nome)
                }
            };
            return enviar(Evento::Organizou(recado));
        }
        let todas = instalados();
        let achado = achar(&todas, &a.nome, &alvo(&a).unwrap_or_default());
        match achado.and_then(|e| separar(&e.comando)) {
            Some((programa, argumentos)) => util::executar(&programa, &argumentos, false),
            None => {
                // Melhor a pessoa escolher do que arriscar o errado
                util::executar("ms-settings:appsfeatures", "", false);
                enviar(Evento::Organizou("Escolha o app na lista do Windows".into()));
            }
        }
    });
}
fn tirar_da_loja(a: &App) -> Result<()> {
    let familia = a.comando.strip_prefix(PASTA).and_then(|id| id.split('!').next()).unwrap_or_default();
    let nome = unsafe { responder::nomes_do_pacote(familia) }.into_iter().next().ok_or(Error::empty())?;
    let r = PackageManager::new()?.RemovePackageAsync(&HSTRING::from(nome))?.join()?;
    r.ExtendedErrorCode()?.ok()
}
/// A mesma lista de "Aplicativos instalados".
fn instalados() -> Vec<Entrada> {
    const CHAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const DE_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut l = vec![];
    for (raiz, chave) in [(HKEY_CURRENT_USER, CHAVE), (HKEY_LOCAL_MACHINE, CHAVE), (HKEY_LOCAL_MACHINE, DE_32)] {
        unsafe {
            let mut k = HKEY::default();
            if RegOpenKeyExW(raiz, &HSTRING::from(chave), None, KEY_READ, &mut k).is_err() {
                continue;
            }
            let mut nome = [0u16; 256];
            for i in 0.. {
                let mut n = nome.len() as u32;
                if RegEnumKeyExW(k, i, Some(PWSTR(nome.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                    break;
                }
                let sub = HSTRING::from_wide(&nome[..n as usize]);
                let valor = |qual: PCWSTR| texto_de(k, &sub, qual).unwrap_or_default();
                let e = Entrada {
                    nome: valor(w!("DisplayName")),
                    pasta: valor(w!("InstallLocation")),
                    icone: valor(w!("DisplayIcon")),
                    comando: valor(w!("UninstallString")),
                };
                if !e.nome.is_empty() && !e.comando.is_empty() {
                    l.push(e);
                }
            }
            let _ = RegCloseKey(k);
        }
    }
    l
}
unsafe fn texto_de(k: HKEY, sub: &HSTRING, qual: PCWSTR) -> Option<String> {
    let mut t = [0u16; 1024];
    let mut n = size_of_val(&t) as u32;
    RegGetValueW(k, sub, qual, RRF_RT_REG_SZ, None, Some(t.as_mut_ptr().cast()), Some(&mut n)).ok().ok()?;
    Some(String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0)?]))
}
