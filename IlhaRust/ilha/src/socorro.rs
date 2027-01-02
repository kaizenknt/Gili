//! Para quando o PC trava. Uma linha de execução pequena, na maior prioridade, só espera as teclas Ctrl+Alt+Esc: ela
//! não depende do resto da ilha, e passa a ilha inteira na frente dos outros programas até o painel fechar.
//! De tempos em tempos também confere se alguma janela parou de responder.
use crate::evento::{enviar, Evento};
use crate::rapido::Novidade;
use crate::util::{self, Comando};
use crate::{abertas, janelas, programas};
use nucleo::socorro::{escolher, renovar, Processo, Programa};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::{GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Avisar quando um programa para de responder.
pub static AVISAR: AtomicBool = AtomicBool::new(true);
/// Há um jogo ou vídeo em tela cheia: aí só pelas teclas.
pub static CHEIA: AtomicBool = AtomicBool::new(false);
static ABERTO: AtomicBool = AtomicBool::new(false);

pub fn passar_na_frente(sim: bool) {
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), if sim { HIGH_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }) };
}

pub fn vigiar() {
    let _ = std::thread::Builder::new().name("socorro".into()).stack_size(256 << 10).spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        if RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_ESCAPE.0 as u32).is_err() {
            util::anotar("o atalho Ctrl+Alt+Esc já é de outro programa");
        }
        // Há quantas olhadas cada janela não responde; a que já foi avisada fica em u32::MAX
        let mut contadas: HashMap<isize, u32> = HashMap::new();
        loop {
            MsgWaitForMultipleObjects(None, false, 4000, QS_ALLINPUT);
            let mut m = MSG::default();
            let mut apertou = false;
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                apertou |= m.message == WM_HOTKEY;
            }
            if apertou {
                passar_na_frente(true);
                util::pedir(Comando::Socorro);
                std::thread::sleep(Duration::from_millis(1500));
                if !ABERTO.load(Relaxed) {
                    passar_na_frente(false); // as teclas fecharam o painel, ou ele não abriu
                }
                continue;
            }
            if !AVISAR.load(Relaxed) || CHEIA.load(Relaxed) || ABERTO.load(Relaxed) {
                contadas.clear();
                continue;
            }
            let agora = travadas();
            contadas.retain(|h, _| agora.iter().any(|t| t.0 == *h));
            for (h, pid) in agora {
                let n = contadas.entry(h).or_default();
                *n = n.saturating_add(1);
                // O Windows já esperou 5 segundos; mais duas conferidas evitam avisar de quem só engasgou
                if *n == 3 {
                    *n = u32::MAX;
                    enviar(Evento::Travou(pid));
                }
            }
        }
    });
}

/// As janelas de programas que pararam de responder. O Windows troca algumas por uma cópia parada, que é dele: vale a original.
fn travadas() -> Vec<(isize, u32)> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HWND>)).push(h);
        BOOL(1)
    }
    let mut todas: Vec<HWND> = vec![];
    let mut l: Vec<(isize, u32)> = vec![];
    unsafe {
        type Original = unsafe extern "system" fn(HWND) -> HWND;
        let original: Option<Original> = GetModuleHandleW(w!("user32.dll"))
            .ok()
            .and_then(|m| GetProcAddress(m, s!("HungWindowFromGhostWindow")))
            .map(|f| std::mem::transmute(f));
        let _ = EnumWindows(Some(cada), LPARAM(&mut todas as *mut _ as isize));
        for h in todas {
            let h = match original {
                Some(f) if IsWindowVisible(h).as_bool() && janelas::classe(h) == "Ghost" => f(h),
                _ if IsHungAppWindow(h).as_bool() && abertas::e_de_programa(h) => h,
                _ => continue,
            };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != 0 && pid != GetCurrentProcessId() && !l.iter().any(|x| x.0 == h.0 as isize) {
                l.push((h.0 as isize, pid));
            }
        }
    }
    l
}
/// Dá para oferecer o fechamento deste?
pub fn da_para_fechar(pid: u32) -> bool {
    programas::caminho(pid).is_some_and(|c| !nucleo::socorro::protegido(&c, &pasta_do_windows(), true))
}
pub fn pasta_do_windows() -> String {
    std::env::var("SystemRoot").unwrap_or_default()
}

// ---------------------------------------------------------------- o painel

#[derive(Default)]
struct Estado {
    lista: Vec<Programa>,
    /// A quem já se pediu para fechar, e quando.
    pedidos: HashMap<String, Instant>,
}
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
fn com<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    f(ESTADO.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default())
}
/// Cada programa e o que o botão dele diz; vazio, sem botão.
pub fn como_esta() -> Vec<(Programa, &'static str)> {
    com(|e| {
        let um = |p: &Programa| {
            let pedido = e.pedidos.get(&p.caminho).map(Instant::elapsed);
            let botao = match pedido {
                _ if p.fechado => "",
                Some(q) if q < Duration::from_millis(1800) => "Fechando",
                None if p.com_janela && !p.travado => "Fechar",
                _ => "Forçar",
            };
            (p.clone(), botao)
        };
        e.lista.iter().map(um).collect()
    })
}
/// O painel está aberto. Solto, tudo volta ao normal.
pub struct Acompanhando(#[allow(dead_code)] Sender<()>);
impl Drop for Acompanhando {
    fn drop(&mut self) {
        ABERTO.store(false, Relaxed);
        passar_na_frente(false);
        *ESTADO.lock().unwrap_or_else(|x| x.into_inner()) = None;
    }
}
pub fn acompanhar() -> Acompanhando {
    *ESTADO.lock().unwrap_or_else(|x| x.into_inner()) = None;
    ABERTO.store(true, Relaxed);
    passar_na_frente(true);
    let _ = unsafe { ClipCursor(None) }; // um jogo travado pode ter prendido o mouse nele
    let (envia, recebe) = channel::<()>();
    std::thread::spawn(move || {
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        let mut antes = (Instant::now(), tempos());
        let mut espera = 350;
        while let Err(RecvTimeoutError::Timeout) = recebe.recv_timeout(Duration::from_millis(espera)) {
            espera = 1000;
            let agora = (Instant::now(), tempos());
            let lista = olhar(&antes, &agora);
            antes = agora;
            if !ABERTO.load(Relaxed) {
                break;
            }
            com(|e| {
                e.lista = renovar(&e.lista, lista);
                let abertos: Vec<String> = e.lista.iter().filter(|p| !p.fechado).map(|p| p.caminho.clone()).collect();
                e.pedidos.retain(|c, _| abertos.contains(c));
            });
            enviar(Evento::Rapido(Novidade::Mudou(Comando::Socorro)));
        }
    });
    Acompanhando(envia)
}
struct Tempo {
    /// Em unidades de 100 ns, desde que o processo abriu.
    usado: u64,
    memoria: u64,
    caminho: String,
}
fn tempos() -> HashMap<u32, Tempo> {
    let mut r = HashMap::new();
    for pid in todos() {
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                continue;
            };
            let (mut a, mut b, mut nucleo, mut usuario) = Default::default();
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let deu = GetProcessTimes(p, &mut a, &mut b, &mut nucleo, &mut usuario).is_ok();
            let _ = K32GetProcessMemoryInfo(p, &mut m as *mut _ as _, size_of_val(&m) as u32);
            let _ = CloseHandle(p);
            let junto = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
            if let Some(caminho) = programas::caminho(pid).filter(|_| deu) {
                r.insert(
                    pid,
                    Tempo {
                        usado: junto(nucleo) + junto(usuario),
                        memoria: m.PrivateUsage as u64,
                        caminho,
                    },
                );
            }
        }
    }
    r
}
fn todos() -> Vec<u32> {
    let mut pids = vec![0u32; 4096];
    let mut n = 0;
    let _ = unsafe { K32EnumProcesses(pids.as_mut_ptr(), size_of_val(&pids[..]) as u32, &mut n) };
    pids.truncate(n as usize / 4);
    pids
}
fn olhar(antes: &(Instant, HashMap<u32, Tempo>), agora: &(Instant, HashMap<u32, Tempo>)) -> Vec<Programa> {
    let mut s = SYSTEM_INFO::default();
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        GetSystemInfo(&mut s);
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let passou = (agora.0 - antes.0).as_secs_f64().max(0.05) * 1e7 * s.dwNumberOfProcessors.max(1) as f64;
    let nossos = [std::process::id(), util::processo_principal()];
    let ps: Vec<Processo> = agora
        .1
        .iter()
        .filter(|(pid, t)| !nossos.contains(pid) && !["ilhanativa.exe", "ilha.exe"].iter().any(|n| t.caminho.to_lowercase().ends_with(&format!("\\{n}"))))
        .map(|(pid, t)| {
            let ja = antes.1.get(pid).map_or(t.usado, |a| a.usado);
            Processo {
                pid: *pid,
                caminho: t.caminho.clone(),
                cpu: (t.usado.saturating_sub(ja) as f64 / passou * 100.0) as f32,
                memoria: t.memoria,
            }
        })
        .collect();
    let mut com_janela: Vec<u32> = abertas::listar().iter().map(|j| abertas::processo_de(j.h)).collect();
    let travados: Vec<u32> = travadas().into_iter().map(|t| t.1).collect();
    com_janela.extend(&travados);
    escolher(&ps, &com_janela, &travados, &pasta_do_windows(), m.ullTotalPhys)
}
/// O botão da linha: primeiro pede com jeito; quem não sai, ou não tem janela para receber o pedido, é encerrado.
pub fn fechar(i: usize) {
    let Some((p, botao)) = como_esta().into_iter().nth(i) else { return };
    match botao {
        "Fechar" => {
            com(|e| e.pedidos.insert(p.caminho.clone(), Instant::now()));
            pedir_para_fechar(&p.pids);
        }
        "Forçar" => {
            com(|e| e.pedidos.insert(p.caminho.clone(), Instant::now()));
            std::thread::spawn(move || programas::encerrar(&p.pids));
        }
        _ => {}
    }
}
pub fn pedir_para_fechar(pids: &[u32]) {
    for j in abertas::listar().iter().filter(|j| pids.contains(&abertas::processo_de(j.h))) {
        let _ = unsafe { PostMessageW(Some(HWND(j.h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}
/// A barra, a área de trabalho e as pastas são do Explorador: travado ele, parece que travou tudo.
pub fn reiniciar_o_explorador() {
    std::thread::spawn(|| {
        let e = format!("{}\\explorer.exe", pasta_do_windows());
        let dele: Vec<u32> = todos()
            .into_iter()
            .filter(|p| programas::caminho(*p).is_some_and(|c| c.eq_ignore_ascii_case(&e)))
            .collect();
        util::anotar("reiniciando o Explorador do Windows, a pedido");
        programas::encerrar(&dele);
        std::thread::sleep(Duration::from_millis(2500));
        // Em geral o Windows abre outro sozinho
        if unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_err() {
            util::executar(&e, "", false);
        }
    });
}
