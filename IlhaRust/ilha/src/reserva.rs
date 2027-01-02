//! O espaço que as nossas barras reservam na tela, e a barra de tarefas do Windows, que some enquanto o dock existe.
//! Tudo volta ao normal quando o programa fecha, mesmo por erro.
use crate::evento::{enviar, Evento};
use nucleo::estado::Area;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Borda {
    Topo,
    Embaixo,
    Esquerda,
    Direita,
}

/// As janelas que têm espaço reservado no Windows: a barra de cima, o dock, a barra de tarefas nossa e o painel lateral.
static RESERVADAS: [AtomicIsize; 4] = [const { AtomicIsize::new(0) }; 4];
static ESCONDEMOS: AtomicBool = AtomicBool::new(false);

/// Mensagens que o Windows numera na hora: a do espaço reservado e a do Explorador reiniciado.
fn mensagens() -> (u32, u32) {
    static NUMEROS: OnceLock<(u32, u32)> = OnceLock::new();
    *NUMEROS.get_or_init(|| unsafe { (RegisterWindowMessageW(w!("IlhaAppBarMensagem")), RegisterWindowMessageW(w!("TaskbarCreated"))) })
}
pub fn mudou_de_lugar(mensagem: u32, w: WPARAM) -> bool {
    mensagem == mensagens().0 && w.0 as u32 == ABN_POSCHANGED
}
pub fn explorador_reiniciou(mensagem: u32) -> bool {
    mensagem == mensagens().1
}

fn dados(janela: isize) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: HWND(janela as _),
        uCallbackMessage: mensagens().0,
        ..Default::default()
    }
}
pub fn registrar(janela: HWND) {
    let h = janela.0 as isize;
    unsafe { SHAppBarMessage(ABM_NEW, &mut dados(h)) };
    if !RESERVADAS.iter().any(|r| r.load(Relaxed) == h) {
        let _ = RESERVADAS.iter().any(|r| r.compare_exchange(0, h, Relaxed, Relaxed).is_ok());
    }
}
/// O que a barra do Windows, escondida por nós, ainda ocupa em cima e embaixo deste monitor: para ele, ela está lá.
fn ocupado(tela: Area) -> (i32, i32) {
    if !ESCONDEMOS.load(Relaxed) || unsafe { SHAppBarMessage(ABM_GETSTATE, &mut dados(0)) } as u32 & ABS_AUTOHIDE != 0 {
        return (0, 0);
    }
    let (mut em_cima, mut embaixo) = (0, 0);
    for h in barras() {
        let mut r = RECT::default();
        let inteira = unsafe { GetWindowRect(h, &mut r) }.is_ok() && r.left == tela.0 && r.right == tela.2;
        if inteira && r.bottom == tela.3 && r.top > tela.1 {
            embaixo = tela.3 - r.top;
        } else if inteira && r.top == tela.1 && r.bottom < tela.3 {
            em_cima = r.bottom - tela.1;
        }
    }
    (em_cima, embaixo)
}
/// Reserva uma faixa da tela e devolve onde ela ficou: o Windows desvia das outras barras, menos da que está escondida.
/// O espaço dela conta como nosso, senão sobraria um vão entre uma janela maximizada e o dock.
pub fn posicionar(janela: HWND, borda: Borda, tela: Area, espessura: i32) -> Area {
    let ajustar = |r: &mut RECT| match borda {
        Borda::Topo => r.bottom = r.top + espessura,
        Borda::Embaixo => r.top = r.bottom - espessura,
        Borda::Esquerda => r.right = r.left + espessura,
        Borda::Direita => r.left = r.right - espessura,
    };
    let mut d = dados(janela.0 as isize);
    d.uEdge = match borda {
        Borda::Topo => ABE_TOP,
        Borda::Embaixo => ABE_BOTTOM,
        Borda::Esquerda => ABE_LEFT,
        Borda::Direita => ABE_RIGHT,
    };
    d.rc = RECT {
        left: tela.0,
        top: tela.1,
        right: tela.2,
        bottom: tela.3,
    };
    ajustar(&mut d.rc);
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d) };
    ajustar(&mut d.rc);
    let (em_cima, embaixo) = ocupado(tela);
    // Com a nossa recepção na frente, a resposta vem sem nenhum desvio; aí não há o que desfazer
    let mut r = d.rc;
    if r.top >= tela.1 + em_cima && em_cima > 0 && borda != Borda::Embaixo {
        r.top -= em_cima;
    }
    if r.bottom <= tela.3 - embaixo && embaixo > 0 && borda != Borda::Topo {
        r.bottom += embaixo;
    }
    match borda {
        Borda::Topo => {
            r.bottom = r.top + espessura;
            d.rc.top = r.top + em_cima.min(espessura);
            d.rc.bottom = r.bottom;
        }
        Borda::Embaixo => {
            r.top = r.bottom - espessura;
            d.rc.top = r.top;
            d.rc.bottom = r.bottom - embaixo.min(espessura);
        }
        _ => {}
    }
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
    (r.left, r.top, r.right, r.bottom)
}
pub fn devolver(janela: HWND) {
    let h = janela.0 as isize;
    for r in &RESERVADAS {
        if h != 0 && r.compare_exchange(h, 0, Relaxed, Relaxed).is_ok() {
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut dados(h)) };
        }
    }
}
/// Pode ser chamado de qualquer thread, e mais de uma vez.
pub fn devolver_tudo() {
    crate::molduras::devolver();
    crate::animar::devolver();
    for r in &RESERVADAS {
        devolver(HWND(r.load(Relaxed) as _));
    }
    if ESCONDEMOS.swap(false, Relaxed) {
        barras().into_iter().for_each(|h| mostrar(h, true));
    }
}

/// O que o vigia faz por uma ilha que foi encerrada: a barra aparece e o espaço reservado por janelas que não existem
/// mais é liberado.
pub fn devolver_de_outro() {
    for h in barras() {
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            mostrar(h, true);
        }
    }
    unsafe {
        let Ok(j) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) else {
            return;
        };
        // Quando uma barra entra ou sai, o Windows refaz as contas e esquece as que sumiram
        SHAppBarMessage(ABM_NEW, &mut dados(j.0 as isize));
        SHAppBarMessage(ABM_REMOVE, &mut dados(j.0 as isize));
        let _ = DestroyWindow(j);
    }
}

fn mostrar(h: HWND, sim: bool) {
    unsafe {
        let _ = ShowWindow(h, if sim { SW_SHOWNA } else { SW_HIDE });
    }
}
/// A barra de tarefas de cada monitor.
fn barras() -> Vec<HWND> {
    let mut lista = vec![];
    for classe in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut antes = None;
        while let Ok(h) = unsafe { FindWindowExW(None, antes, classe, None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid != std::process::id() {
                lista.push(h); // a de recepcao.rs tem o mesmo nome, mas é nossa
            }
            antes = Some(h);
        }
    }
    lista
}

/// Mantém a barra de tarefas escondida enquanto existir. O Windows às vezes a mostra de novo; ele mesmo avisa quando faz isso.
pub struct SemBarraDeTarefas(HWINEVENTHOOK);

unsafe extern "system" fn apareceu(_: HWINEVENTHOOK, _: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == OBJID_WINDOW.0 && barras().contains(&h) {
        enviar(Evento::BarraDeTarefas);
    }
}
impl SemBarraDeTarefas {
    pub fn nova() -> SemBarraDeTarefas {
        ESCONDEMOS.store(true, Relaxed);
        crate::vigia::chamar();
        let mut s = SemBarraDeTarefas(HWINEVENTHOOK::default());
        s.vigiar();
        s
    }
    /// Acompanha a barra de agora: quando o Explorador reinicia, ela é outra.
    pub fn vigiar(&mut self) {
        self.largar();
        let mut pid = 0;
        self.0 = match barras().first() {
            Some(h) => unsafe {
                let thread = GetWindowThreadProcessId(*h, Some(&mut pid));
                SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(apareceu), pid, thread, WINEVENT_OUTOFCONTEXT)
            },
            None => HWINEVENTHOOK::default(),
        };
        self.esconder();
    }
    fn largar(&mut self) {
        let gancho = std::mem::take(&mut self.0);
        if !gancho.is_invalid() {
            unsafe {
                let _ = UnhookWinEvent(gancho);
            }
        }
    }
    pub fn esconder(&self) {
        for h in barras() {
            if unsafe { IsWindowVisible(h) }.as_bool() {
                mostrar(h, false);
            }
        }
    }
}
impl Drop for SemBarraDeTarefas {
    fn drop(&mut self) {
        self.largar();
        if ESCONDEMOS.swap(false, Relaxed) {
            barras().into_iter().for_each(|h| mostrar(h, true));
        }
    }
}
