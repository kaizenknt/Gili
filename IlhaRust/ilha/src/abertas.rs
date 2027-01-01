//! As janelas de programas abertas: as mesmas do Alt+Tab.
use crate::util::processo_principal;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Janela {
    pub h: isize,
    pub titulo: String,
    pub caminho: String,
    /// De onde sai o ícone. Nos apps da Loja, é também o que os identifica.
    pub icone: String,
}
impl Janela {
    /// Os apps da Loja rodam todos dentro do mesmo programa: cada janela conta como um app.
    pub fn da_loja(&self) -> bool {
        self.caminho.to_lowercase().ends_with(r"\applicationframehost.exe")
    }
}

fn titulo(h: HWND) -> String {
    unsafe {
        let mut t = vec![0u16; GetWindowTextLengthW(h).max(0) as usize + 1];
        let n = GetWindowTextW(h, &mut t).max(0) as usize;
        String::from_utf16_lossy(&t[..n])
    }
}
/// O endereço do app na lista de programas do Windows, como a própria janela diz.
pub fn endereco_da_janela(h: HWND) -> Option<String> {
    unsafe {
        let dados: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let id = dados.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
        (!id.is_empty()).then(|| format!("{}{id}", crate::apps::PASTA))
    }
}
/// O endereço de um app da Loja que está rodando.
pub fn endereco_do_processo(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut t = [0u16; 256];
        let mut n = t.len() as u32;
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(t.as_mut_ptr())));
        let _ = CloseHandle(p);
        let id = String::from_utf16_lossy(&t[..(n as usize).saturating_sub(1).min(t.len())]);
        (r.is_ok() && !id.is_empty()).then(|| format!("{}{id}", crate::apps::PASTA))
    }
}
/// Os programas da Loja ficam numa pasta fechada, de onde não se lê nem o ícone, e que muda de nome a cada versão:
/// quem os identifica é o endereço deles. Os sites instalados como app também têm um, diferente do navegador.
fn identificar(h: HWND, pid: u32, caminho: String) -> String {
    const NAVEGADORES: [&str; 5] = [r"\chrome.exe", r"\msedge.exe", r"\brave.exe", r"\vivaldi.exe", r"\opera.exe"];
    let baixo = caminho.to_lowercase();
    if baixo.contains(r"\windowsapps\") {
        return endereco_do_processo(pid).or_else(|| nucleo::dock::endereco_do_pacote(&caminho)).unwrap_or(caminho);
    }
    if NAVEGADORES.iter().any(|n| baixo.ends_with(n)) {
        if let Some(e) = endereco_da_janela(h).filter(|e| e.contains("_crx_")) {
            return e;
        }
    }
    caminho
}
/// O que já se sabe de cada janela: o processo, o arquivo dele, como ele se identifica e quando isso foi lido.
struct Sabida {
    h: isize,
    pid: u32,
    arquivo: String,
    quem: String,
    quando: Instant,
}
static SABIDAS: Mutex<Vec<Sabida>> = Mutex::new(vec![]);
/// Uma janela não muda de programa. Mas um site instalado como app só se apresenta um pouco depois de abrir.
const CERTEZA: Duration = Duration::from_secs(4);

/// O arquivo do programa de uma janela e o nome que ele tem no dock. Perguntar isso ao Windows é caro, e a lista de
/// janelas é relida a cada mudança; por isso fica guardado enquanto a janela existir.
fn sabida(h: HWND, pid: u32) -> (String, String) {
    let n = h.0 as isize;
    let lista = || SABIDAS.lock().unwrap_or_else(|x| x.into_inner());
    let antes = lista()
        .iter()
        .find(|s| s.h == n && s.pid == pid)
        .map(|s| (s.arquivo.clone(), s.quem.clone(), s.quando));
    let (arquivo, quando) = match antes {
        Some((arquivo, quem, quando)) if quando.elapsed() > CERTEZA => return (arquivo, quem),
        Some((arquivo, _, quando)) => (arquivo, quando),
        None => (crate::programas::caminho(pid).unwrap_or_default(), Instant::now()),
    };
    // Sem segurar a lista: a pergunta pode fazer o Windows chamar de volta esta mesma thread
    let quem = identificar(h, pid, arquivo.clone());
    if !arquivo.is_empty() {
        let mut l = lista();
        l.retain(|s| s.h != n);
        if l.len() > 120 {
            l.retain(|s| unsafe { IsWindow(Some(HWND(s.h as _))) }.as_bool());
        }
        l.push(Sabida {
            h: n,
            pid,
            arquivo: arquivo.clone(),
            quem: quem.clone(),
            quando,
        });
    }
    (arquivo, quem)
}
/// O arquivo do programa de uma janela.
pub fn arquivo_de(h: isize) -> String {
    sabida(HWND(h as _), processo_de(h)).0
}
/// O programa de uma janela, com o mesmo nome que ele tem no dock.
pub fn de_quem(h: isize) -> String {
    sabida(HWND(h as _), processo_de(h)).1
}
/// Uma janela como as do Alt+Tab?
pub fn e_de_programa(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|d| !d.is_invalid()) || GetWindowTextLengthW(h) == 0 {
            return false;
        }
        if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        // Escondidas pelo Windows: apps da Loja suspensos, outras áreas de trabalho
        let mut oculta = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut oculta as *mut _ as _, 4);
        oculta == 0 && !crate::janelas::do_sistema(&crate::janelas::classe(h))
    }
}

/// A mais à frente primeiro.
pub fn listar() -> Vec<Janela> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        let lista = &mut *(l.0 as *mut Vec<Janela>);
        if e_de_programa(h) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != GetCurrentProcessId() && pid != processo_principal() {
                let mut j = Janela {
                    h: h.0 as isize,
                    titulo: titulo(h),
                    caminho: sabida(h, pid).1,
                    icone: String::new(),
                };
                j.icone = if j.da_loja() {
                    endereco_da_janela(h).unwrap_or_else(|| format!("{}{}", crate::icones::DA_JANELA, h.0 as isize))
                } else {
                    j.caminho.clone()
                };
                lista.push(j);
            }
        }
        BOOL(1)
    }
    let mut lista: Vec<Janela> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cada), LPARAM(&mut lista as *mut _ as isize));
    }
    lista.retain(|j| !j.caminho.is_empty());
    lista
}
/// Quantas janelas de qualquer tipo estão à mostra, menus inclusive.
pub fn visiveis() -> usize {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
            *(l.0 as *mut usize) += 1;
        }
        BOOL(1)
    }
    let mut n = 0usize;
    unsafe {
        let _ = EnumWindows(Some(cada), LPARAM(&mut n as *mut _ as isize));
    }
    n
}
/// Os programas que têm alguma janela aberta, minimizada inclusive.
pub fn processos() -> Vec<String> {
    listar().iter().filter_map(|j| crate::programas::caminho(processo_de(j.h))).collect()
}
pub fn da_frente() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}
// As versões que não esperam: um programa travado não trava o dock
pub fn ativar(h: isize) {
    let j = HWND(h as _);
    unsafe {
        if IsIconic(j).as_bool() {
            let _ = ShowWindowAsync(j, SW_RESTORE);
        }
        let _ = SetForegroundWindow(j);
    }
    insistir(h);
}
/// Como `ativar`, mas sem ninguém ter clicado em nós: o Windows só deixa trocar a janela da frente quem mexeu no
/// teclado por último, ou quem está ligado à que está na frente.
pub fn trazer(h: isize) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    crate::tecla::fantasma();
    ativar(h);
    if da_frente() == h {
        return;
    }
    unsafe {
        let (dela, eu) = (GetWindowThreadProcessId(GetForegroundWindow(), None), GetCurrentThreadId());
        let ligou = dela != 0 && dela != eu && AttachThreadInput(eu, dela, true).as_bool();
        let _ = SetForegroundWindow(HWND(h as _));
        if ligou {
            let _ = AttachThreadInput(eu, dela, false);
        }
        if da_frente() != h {
            SwitchToThisWindow(HWND(h as _), true);
        }
    }
}
/// O Windows não deixa um programa comum mexer nas janelas de quem roda como administrador (o Gerenciador de
/// Tarefas, por exemplo). Se ela continuou minimizada, tenta os outros caminhos.
fn insistir(h: isize) {
    if !unsafe { IsIconic(HWND(h as _)) }.as_bool() {
        return;
    }
    std::thread::spawn(move || {
        let j = HWND(h as _);
        let presa = || {
            std::thread::sleep(std::time::Duration::from_millis(180));
            unsafe { IsIconic(j) }.as_bool()
        };
        if !presa() {
            return;
        }
        unsafe { SwitchToThisWindow(j, true) };
        if !presa() {
            return;
        }
        let caminho = caminho_de(h);
        crate::util::anotar(&format!("janela de administrador não quis voltar: {caminho}"));
        // Aberto de novo, o Gerenciador de Tarefas mostra a janela que já existe
        if caminho.to_lowercase().ends_with(r"\taskmgr.exe") {
            crate::util::executar("taskmgr.exe", "", false);
        }
    });
}
pub fn processo_de(h: isize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut pid)) };
    pid
}
fn caminho_de(h: isize) -> String {
    crate::programas::caminho(processo_de(h)).unwrap_or_default()
}
/// Entre as janelas de um programa, a que a pessoa deve querer de volta.
pub fn minimizada_ou_primeira(l: impl Iterator<Item = isize> + Clone) -> Option<isize> {
    let mut minimizadas = l.clone().filter(|h| unsafe { IsIconic(HWND(*h as _)) }.as_bool());
    minimizadas.next().or_else(|| l.clone().next())
}
/// Está sempre por cima das outras?
pub fn no_topo(h: isize) -> bool {
    unsafe { GetWindowLongPtrW(HWND(h as _), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}
/// Passa a ficar por cima, ou volta ao normal.
pub fn alternar_topo(h: isize) {
    let onde = if no_topo(h) { HWND_NOTOPMOST } else { HWND_TOPMOST };
    let jeito = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    if let Err(e) = unsafe { SetWindowPos(HWND(h as _), Some(onde), 0, 0, 0, 0, jeito) } {
        crate::util::anotar(&format!("sempre no topo: {e}")); // de administrador, por exemplo
    }
    crate::evento::enviar(crate::evento::Evento::PorCima);
}
pub fn minimizar(h: isize) {
    unsafe {
        let _ = ShowWindowAsync(HWND(h as _), SW_MINIMIZE);
    }
}
/// Vem para a frente, ou se recolhe se já estava.
pub fn alternar(h: isize) {
    if da_frente() == h {
        minimizar(h);
    } else {
        ativar(h);
    }
}
pub fn fechar(h: isize) {
    let r = unsafe { PostMessageW(Some(HWND(h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    if !r.is_err_and(|e| e.code() == E_ACCESSDENIED) {
        return;
    }
    // É de administrador: quem fecha é o próprio Windows, que pede a permissão. Fecha com jeito, sem forçar.
    let pid = processo_de(h);
    let sozinha = listar().iter().filter(|j| processo_de(j.h) == pid).count() <= 1;
    if pid != 0 && sozinha {
        crate::util::executar_como_administrador_escondido("taskkill.exe", &format!("/PID {pid}"));
    } else {
        ativar(h); // com outras janelas abertas, fechar o programa levaria todas
    }
}
