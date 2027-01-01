//! O vigia: uma segunda cópia deste programa, que só dorme até a ilha fechar. Se alguém a encerrou à força, a ilha
//! não teve como devolver o que é do Windows (a barra de tarefas, a animação de minimizar, as cores das janelas);
//! o vigia devolve e também sai. Ele não abre a ilha de novo: quem a encerrou quis isso.
use crate::{animar, molduras, reserva, util};
use std::sync::Once;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

const PEDIDO: &str = "--vigia";

/// Chamado por quem vai mexer em algo do Windows. Só o primeiro pedido conta.
pub fn chamar() {
    static UMA_VEZ: Once = Once::new();
    UMA_VEZ.call_once(|| outra_copia(format!("{PEDIDO} {}", std::process::id())));
}
/// Abre outra cópia deste programa, na menor prioridade, para um serviço só.
pub fn outra_copia(argumentos: String) {
    outra_copia_com(argumentos, IDLE_PRIORITY_CLASS);
}
pub fn outra_copia_com(argumentos: String, prioridade: PROCESS_CREATION_FLAGS) {
    let Ok(eu) = std::env::current_exe() else { return };
    let linha = format!("\"{}\" {argumentos}", eu.display());
    std::thread::spawn(move || unsafe {
        let mut linha: Vec<u16> = linha.encode_utf16().chain([0]).collect();
        let inicio = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut p = PROCESS_INFORMATION::default();
        let linha = Some(PWSTR(linha.as_mut_ptr()));
        match CreateProcessW(None, linha, None, None, false, prioridade, None, None, &inicio, &mut p) {
            Ok(()) => {
                let _ = CloseHandle(p.hThread);
                let _ = CloseHandle(p.hProcess);
            }
            Err(e) => util::anotar(&format!("outra cópia ({argumentos}): {e}")),
        }
    });
}

/// Se é esta a cópia que vigia, faz o serviço inteiro. Devolve se era.
pub fn ser(argumentos: &[String]) -> bool {
    let Some(i) = argumentos.iter().position(|a| a == PEDIDO) else { return false };
    if let Some(pid) = argumentos.get(i + 1).and_then(|p| p.parse().ok()) {
        unsafe { vigiar(pid) };
    }
    true
}
unsafe fn vigiar(pid: u32) {
    let Ok(ilha) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return;
    };
    // Daqui até lá não precisa de memória nenhuma
    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    WaitForSingleObject(ilha, INFINITE);
    let mut codigo = 0;
    let _ = GetExitCodeProcess(ilha, &mut codigo);
    let _ = CloseHandle(ilha);
    if matches!(codigo, 0 | 10) {
        return; // fechou por bem, e já devolveu tudo
    }
    for vez in 0..4 {
        // Dá tempo de outra ilha abrir, ou de o Explorador voltar
        std::thread::sleep(Duration::from_millis(1200));
        if outra_ilha() {
            return;
        }
        if vez == 0 {
            util::anotar(&format!("vigia: a ilha foi encerrada (código {codigo:#x}); devolvendo a barra do Windows"));
            animar::devolver_de_outro();
            molduras::devolver_de_outro();
        }
        reserva::devolver_de_outro();
    }
}
fn outra_ilha() -> bool {
    unsafe {
        let Ok(m) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, crate::TRAVA) else {
            return false;
        };
        let _ = CloseHandle(m);
        true
    }
}
