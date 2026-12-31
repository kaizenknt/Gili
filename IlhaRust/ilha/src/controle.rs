//! O controle de videogame, no estilo Console: as setas e o botão A mexem na fileira de jogos e na tela de cartões.
//! Só vale com a área de trabalho ou a nossa tela na frente; dentro de um jogo ou programa, o controle é dele.
use crate::evento::{enviar, Evento, NoQuadro};
use crate::quadro::Qual;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::XboxController::*;
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

static LIGADO: AtomicBool = AtomicBool::new(false);
static VIVO: AtomicBool = AtomicBool::new(false);

pub fn usar(sim: bool) {
    LIGADO.store(sim, SeqCst);
    if sim && !VIVO.swap(true, SeqCst) {
        thread::spawn(|| {
            ouvir();
            VIVO.store(false, SeqCst);
        });
    }
}
/// Quem está na frente: a área de trabalho, a nossa tela de cartões ou outro programa.
fn onde() -> Option<Qual> {
    let mut nome = [0u16; 64];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut nome) } as usize;
    match String::from_utf16_lossy(&nome[..n]).as_str() {
        "Progman" | "WorkerW" => Some(Qual::Tarefas),
        "Ilha.Quadro" => Some(Qual::Iniciar),
        _ => None,
    }
}
fn apertados() -> Option<XINPUT_GAMEPAD_BUTTON_FLAGS> {
    (0..XUSER_MAX_COUNT).find_map(|i| {
        let mut s = XINPUT_STATE::default();
        if unsafe { XInputGetState(i, &mut s) } != 0 {
            return None;
        }
        // O analógico vale como as setas
        let (mut b, g) = (s.Gamepad.wButtons, s.Gamepad);
        for (v, menos, mais) in [
            (g.sThumbLX, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT),
            (g.sThumbLY, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_UP),
        ] {
            match v {
                ..-18_000 => b |= menos,
                18_001.. => b |= mais,
                _ => {}
            }
        }
        Some(b)
    })
}
fn ouvir() {
    let mut antes = XINPUT_GAMEPAD_BUTTON_FLAGS(0);
    let mut ha = 0u32;
    while LIGADO.load(SeqCst) {
        let Some(qual) = onde() else {
            antes = XINPUT_GAMEPAD_BUTTON_FLAGS(u16::MAX); // o que já vinha apertado do jogo não conta
            thread::sleep(Duration::from_millis(700));
            continue;
        };
        let Some(agora) = apertados() else {
            thread::sleep(Duration::from_secs(4)); // sem controle ligado, perguntar custa mais
            continue;
        };
        // Segurar a direção continua andando
        ha = if agora == antes { ha + 1 } else { 0 };
        let repete = ha > 6 && ha & 1 == 0;
        for (botao, tecla) in [
            (XINPUT_GAMEPAD_DPAD_LEFT, VK_LEFT),
            (XINPUT_GAMEPAD_DPAD_RIGHT, VK_RIGHT),
            (XINPUT_GAMEPAD_DPAD_UP, VK_UP),
            (XINPUT_GAMEPAD_DPAD_DOWN, VK_DOWN),
            (XINPUT_GAMEPAD_A, VK_RETURN),
            (XINPUT_GAMEPAD_B, VK_ESCAPE),
        ] {
            let direcao = !matches!(tecla, VK_RETURN | VK_ESCAPE);
            if agora.contains(botao) && (!antes.contains(botao) || (repete && direcao)) {
                enviar(Evento::Quadro(qual, NoQuadro::Tecla(tecla.0)));
            }
        }
        if agora.contains(XINPUT_GAMEPAD_Y) && !antes.contains(XINPUT_GAMEPAD_Y) {
            enviar(Evento::Iniciar);
        }
        antes = agora;
        thread::sleep(Duration::from_millis(60));
    }
}
