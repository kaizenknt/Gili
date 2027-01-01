//! A tecla Windows, apertada sozinha, abre o nosso menu Iniciar. Win+D, Win+E e os outros atalhos passam direto.
//! O gancho do teclado é o mesmo das teclas de volume (som.rs): cada tecla passa por um lugar só.
use crate::evento::{enviar, Evento};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static NOSSA: AtomicBool = AtomicBool::new(false);
static APERTADA: AtomicBool = AtomicBool::new(false);
static SOZINHA: AtomicBool = AtomicBool::new(false);
/// Uma tecla sem função: com ela o Windows vê "Win + algo" e não abre o menu dele.
const FANTASMA: u8 = 0xE8;

/// Avisar Caps Lock e Num Lock. Falso em tela cheia.
static TRAVAS: AtomicBool = AtomicBool::new(false);
pub fn assumir_travas(sim: bool) {
    TRAVAS.store(sim, SeqCst);
}
/// O Alt+Tab é nosso? E o painel dele está aberto?
static ALTERNAR: AtomicBool = AtomicBool::new(false);
static ALTERNANDO: AtomicBool = AtomicBool::new(false);

/// Falso em tela cheia: com o LoL na frente o Windows recusa a nossa troca de janela, e a pessoa ficaria presa no jogo.
pub fn assumir_alt_tab(sim: bool) {
    ALTERNAR.store(sim, SeqCst);
}
pub fn fechou_alternador() {
    ALTERNANDO.store(false, SeqCst);
}
/// Com o Tab engolido, o programa em uso veria só o Alt descer e subir, e abriria o menu dele.
pub fn fantasma() {
    unsafe {
        keybd_event(FANTASMA, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(FANTASMA, 0, KEYEVENTF_KEYUP, 0);
    }
}
/// Devolve se a tecla é nossa e não deve chegar a mais ninguém.
fn alt_tab(k: &KBDLLHOOKSTRUCT, desceu: bool) -> bool {
    let t = VIRTUAL_KEY(k.vkCode as u16);
    let aberto = ALTERNANDO.load(SeqCst);
    match t {
        VK_TAB if aberto || (desceu && ALTERNAR.load(SeqCst) && k.flags.contains(LLKHF_ALTDOWN) && !segurando(VK_CONTROL)) => {
            if desceu {
                if !ALTERNANDO.swap(true, SeqCst) {
                    fantasma();
                }
                enviar(Evento::AltTab(if segurando(VK_SHIFT) { -1 } else { 1 }));
            }
            true
        }
        VK_MENU | VK_LMENU | VK_RMENU if aberto && !desceu => {
            ALTERNANDO.store(false, SeqCst);
            enviar(Evento::AltTabFim(true));
            false
        }
        VK_ESCAPE if aberto => {
            if desceu {
                enviar(Evento::AltTabFim(false));
            }
            true
        }
        // As setas, Delete para fechar uma janela, os números para ir direto e as letras para procurar
        t if aberto
            && (matches!(t, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_DELETE | VK_BACK | VK_SPACE)
                || (VK_0.0..=VK_9.0).contains(&t.0)
                || (VK_A.0..=VK_Z.0).contains(&t.0)) =>
        {
            if desceu {
                enviar(Evento::AltTabSeta(t.0));
            }
            true
        }
        _ => false,
    }
}

/// Falso em tela cheia, para não se meter em jogos.
pub fn assumir(sim: bool) {
    if NOSSA.swap(sim, SeqCst) != sim {
        APERTADA.store(false, SeqCst);
        SOZINHA.store(false, SeqCst);
    }
}
fn segurando(t: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(t.0 as i32) < 0 }
}
/// Chamado pelo gancho, a cada tecla. Devolve se ela para aqui.
pub fn olhar(k: &KBDLLHOOKSTRUCT, mensagem: u32) -> bool {
    // Só teclas de verdade, não as que programas simulam
    if k.flags.contains(LLKHF_INJECTED) {
        return false;
    }
    let desceu = matches!(mensagem, WM_KEYDOWN | WM_SYSKEYDOWN);
    let t = VIRTUAL_KEY(k.vkCode as u16);
    if alt_tab(k, desceu) || crate::espiar::olhar(t, desceu) {
        return true;
    }
    // Ao soltar, o Windows já sabe como ficou
    if !desceu && matches!(t, VK_CAPITAL | VK_NUMLOCK) && TRAVAS.load(SeqCst) {
        enviar(Evento::Trava(t == VK_NUMLOCK));
    }
    if NOSSA.load(SeqCst) {
        tecla_windows(k, desceu);
    }
    false
}
fn tecla_windows(k: &KBDLLHOOKSTRUCT, desceu: bool) {
    let win = matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LWIN | VK_RWIN);
    match (win, desceu) {
        (false, true) => SOZINHA.store(false, SeqCst),
        (true, true) => {
            if !APERTADA.swap(true, SeqCst) {
                SOZINHA.store(![VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().any(segurando), SeqCst);
            }
        }
        (true, false) => {
            let abrir = APERTADA.swap(false, SeqCst) && SOZINHA.swap(false, SeqCst);
            if abrir {
                fantasma();
                enviar(Evento::Iniciar);
            }
        }
        _ => {}
    }
}
