//! Responder a uma mensagem pela ilha. A resposta é entregue ao programa do mesmo jeito que o Windows entrega o que se
//! escreve no aviso dele: por uma peça que o programa registrou para isso (`INotificationActivationCallback`).
//! Nada do que se lê ou se escreve aqui é gravado nem anotado.
//!
//! Adaptado do Lumbak (crates/platform/src/toast.rs), https://github.com/Joansitoh/lumbak, licença MIT,
//! Copyright (c) 2026 Joansitoh and lumbak contributors. O texto da licença está em icone_direto.rs.
use crate::evento::{enviar, Evento};
use nucleo::avisos::{Clique, Resposta};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::{CO_E_CLASSSTRING, ERROR_INSUFFICIENT_BUFFER};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_ToastActivatorCLSID};
use windows::Win32::Storage::Packaging::Appx::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::ShellLink;

/// A mensagem que a pessoa quer responder.
#[derive(Clone, Default)]
pub struct Mensagem {
    pub quem: String,
    pub nome: String,
    pub titulo: String,
    pub texto: String,
    pub resposta: Resposta,
}
/// A que o painel vai abrir.
static ABRIR: Mutex<Option<Mensagem>> = Mutex::new(None);
pub fn deixar(m: Mensagem) {
    *ABRIR.lock().unwrap_or_else(|x| x.into_inner()) = Some(m);
}
pub fn pegar() -> Mensagem {
    ABRIR.lock().unwrap_or_else(|x| x.into_inner()).take().unwrap_or_default()
}

/// O programa aceita respostas? Pode ler vários arquivos: fora da thread da tela.
pub fn aceita(quem: &str) -> bool {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let sim = peca_de(quem).is_some();
        if com {
            CoUninitialize();
        }
        sim
    }
}
/// O resultado aparece na ilha.
pub fn enviar_resposta(m: Mensagem, escrito: String) {
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = entregar(&m, &escrito);
        if let Err(e) = &r {
            crate::util::anotar(&format!("resposta: {} não recebeu: {e}", m.nome));
        }
        let recado = if r.is_ok() { "Resposta entregue: " } else { "Não consegui responder: " };
        enviar(Evento::Organizou(format!("{recado}{}", m.nome)));
        if com {
            CoUninitialize();
        }
    });
}
/// Conta ao programa que o aviso dele foi clicado, para ele abrir a conversa certa. A janela já veio para a frente antes;
/// `sozinho`: não havia nenhuma, e se o programa não atender ele é aberto do jeito comum.
pub fn clicar(quem: String, clique: Clique, sozinho: bool) {
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = avisar_do_clique(&quem, &clique);
        if let Err(e) = &r {
            crate::util::anotar(&format!("clique no aviso: {e}"));
        }
        if sozinho && !matches!(r, Ok(true)) {
            crate::util::executar(&format!("{}{quem}", crate::apps::PASTA), "", false);
        }
        if com {
            CoUninitialize();
        }
    });
}
unsafe fn avisar_do_clique(quem: &str, clique: &Clique) -> Result<bool> {
    let classe = peca_de(quem).ok_or(CO_E_CLASSSTRING)?;
    let recado = match clique {
        Clique::Argumentos(a) => a.clone(),
        Clique::Nome(n) if pelo_nome(&classe) => format!("type=click&tag={n}"),
        _ => return Ok(false), // não há o que dizer a ele
    };
    let quem_recebe: INotificationActivationCallback = CoCreateInstance(&classe, None, CLSCTX_LOCAL_SERVER)?;
    let _ = CoAllowSetForegroundWindow(&quem_recebe, None);
    quem_recebe.Activate(&HSTRING::from(quem), &HSTRING::from(recado), &[]).map(|_| true)
}
/// O programa reconhece os avisos pelo nome? O Electron escreve isto em cada peça que registra.
unsafe fn pelo_nome(classe: &GUID) -> bool {
    let chave = HSTRING::from(format!(r"CLSID\{{{classe:?}}}"));
    texto_do_registro(&chave, PCWSTR::null()).is_some_and(|t| t == "Electron Notification Activator")
}
unsafe fn texto_do_registro(chave: &HSTRING, valor: PCWSTR) -> Option<String> {
    let mut t = [0u16; 64];
    let mut n = size_of_val(&t) as u32;
    let r = RegGetValueW(HKEY_CLASSES_ROOT, chave, valor, RRF_RT_REG_SZ, None, Some(t.as_mut_ptr().cast()), Some(&mut n));
    r.ok().ok()?;
    Some(String::from_utf16_lossy(&t[..(n as usize / 2).saturating_sub(1)]))
}
unsafe fn entregar(m: &Mensagem, escrito: &str) -> Result<()> {
    let classe = peca_de(&m.quem).ok_or(CO_E_CLASSSTRING)?;
    // O programa espera todos os campos do aviso, não só o que foi escrito
    let campos: Vec<(HSTRING, HSTRING)> = m
        .resposta
        .campos
        .iter()
        .map(|(id, antes)| (id.into(), if *id == m.resposta.campo { escrito.into() } else { antes.into() }))
        .collect();
    let dados: Vec<NOTIFICATION_USER_INPUT_DATA> = campos
        .iter()
        .map(|(id, valor)| NOTIFICATION_USER_INPUT_DATA {
            Key: PCWSTR(id.as_ptr()),
            Value: PCWSTR(valor.as_ptr()),
        })
        .collect();
    let quem_recebe: INotificationActivationCallback = CoCreateInstance(&classe, None, CLSCTX_LOCAL_SERVER)?;
    let _ = CoAllowSetForegroundWindow(&quem_recebe, None);
    quem_recebe.Activate(&HSTRING::from(&m.quem), &HSTRING::from(&m.resposta.argumentos), &dados)
}
/// A peça que recebe o que se faz nos avisos de um programa. Só as achadas ficam guardadas.
unsafe fn peca_de(quem: &str) -> Option<GUID> {
    static ACHADAS: Mutex<Option<HashMap<String, GUID>>> = Mutex::new(None);
    if quem.is_empty() {
        return None;
    }
    let mut achadas = ACHADAS.lock().unwrap_or_else(|x| x.into_inner());
    let achadas = achadas.get_or_insert_default();
    if let Some(c) = achadas.get(quem) {
        return Some(*c);
    }
    let c = no_registro(quem).or_else(|| no_pacote(quem)).or_else(|| no_atalho(quem))?;
    achadas.insert(quem.into(), c);
    Some(c)
}
/// Com chaves ou sem.
fn classe(t: &str) -> Option<GUID> {
    let t = t.trim().trim_start_matches('{').trim_end_matches('}');
    GUID::try_from(t).ok().filter(|g| *g != GUID::zeroed())
}
unsafe fn no_registro(quem: &str) -> Option<GUID> {
    let chave = HSTRING::from(format!(r"AppUserModelId\{quem}"));
    classe(&texto_do_registro(&chave, w!("CustomActivator"))?)
}
/// Um app da Loja (`<família>!<app>`): está no manifesto dele.
unsafe fn no_pacote(quem: &str) -> Option<GUID> {
    let (familia, app) = quem.split_once('!')?;
    pastas_do_pacote(familia).iter().find_map(|p| {
        let xml = std::fs::read_to_string(p.join("AppxManifest.xml")).ok()?;
        let id = format!(" Id=\"{app}\"");
        let dele = xml.split("<Application").find(|a| a.split('>').next().is_some_and(|t| t.contains(&id)))?;
        classe(dele.split_once("ToastActivatorCLSID=\"")?.1.split('"').next()?)
    })
}
unsafe fn pastas_do_pacote(familia: &str) -> Vec<PathBuf> {
    let pasta = |n: &String| {
        let (mut p, mut tem) = ([0u16; 1024], 1024);
        GetPackagePathByFullName(&HSTRING::from(n), &mut tem, Some(PWSTR(p.as_mut_ptr()))).ok().ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&p[..p.iter().position(|c| *c == 0)?])))
    };
    nomes_do_pacote(familia).iter().filter_map(pasta).collect()
}
/// Os nomes completos, com a versão, dos pacotes instalados de uma família.
pub unsafe fn nomes_do_pacote(familia: &str) -> Vec<String> {
    let familia = HSTRING::from(familia);
    let (mut quantos, mut letras) = (0, 0);
    let r = FindPackagesByPackageFamily(&familia, PACKAGE_FILTER_HEAD, &mut quantos, None, &mut letras, None, None);
    if r != ERROR_INSUFFICIENT_BUFFER {
        return vec![];
    }
    let (mut nomes, mut t) = (vec![PWSTR::null(); quantos as usize], vec![0u16; letras as usize]);
    let r = FindPackagesByPackageFamily(
        &familia,
        PACKAGE_FILTER_HEAD,
        &mut quantos,
        Some(nomes.as_mut_ptr()),
        &mut letras,
        Some(PWSTR(t.as_mut_ptr())),
        None,
    );
    if r.is_err() {
        return vec![];
    }
    nomes.truncate(quantos as usize);
    nomes.iter().filter_map(|n| n.to_string().ok()).collect()
}
/// Um programa comum: está no atalho dele no menu Iniciar.
unsafe fn no_atalho(quem: &str) -> Option<GUID> {
    let mut pastas: Vec<(PathBuf, u32)> = ["APPDATA", "ProgramData"]
        .iter()
        .map(|r| {
            (
                PathBuf::from(std::env::var_os(r).unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs"),
                0,
            )
        })
        .collect();
    while let Some((pasta, fundo)) = pastas.pop() {
        for a in std::fs::read_dir(pasta).into_iter().flatten().flatten().map(|a| a.path()) {
            if a.is_dir() {
                if fundo < 5 {
                    pastas.push((a, fundo + 1));
                }
            } else if a.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                if let Some((_, c)) = escrito_no_atalho(&a).filter(|e| e.0 == quem) {
                    return Some(c);
                }
            }
        }
    }
    None
}
unsafe fn escrito_no_atalho(a: &std::path::Path) -> Option<(String, GUID)> {
    let f: IPersistFile = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    f.Load(&HSTRING::from(a.as_os_str()), STGM_READ).ok()?;
    let p: IPropertyStore = f.cast().ok()?;
    let id = p.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
    Some((id, classe(&p.GetValue(&PKEY_AppUserModel_ToastActivatorCLSID).ok()?.to_string())?))
}
