//! Quanto tempo cada programa ficou em uso. Fica só neste PC, em dois arquivos: o de hoje e o dos dias que passaram.
//! O widget do dock e a ilha contam aqui; o tempo é o que passou desde a última vez, então ninguém conta em dobro.
use crate::{programas, util};
use nucleo::uso::{por_extenso, Historico};
use nucleo::widgets::TempoDeTela;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const HOJE: &str = "tempo-de-tela.json";
const ANTES: &str = "tempo-de-uso.json";
/// Em segundos: mais que isso entre duas contas quer dizer que ninguém estava contando.
const FOLGA: u64 = 25;

#[derive(Default)]
struct Conta {
    hoje: TempoDeTela,
    ultima: Option<Instant>,
    /// Segundos que ainda não foram para o arquivo.
    falta: u32,
}
static CONTA: Mutex<Option<Conta>> = Mutex::new(None);
/// Com um jogo ou filme em tela cheia, ficar sem mexer no mouse não é estar longe.
static CHEIA: AtomicBool = AtomicBool::new(false);

pub fn tela_cheia(sim: bool) {
    CHEIA.store(sim, SeqCst);
}
fn conta() -> MutexGuard<'static, Option<Conta>> {
    CONTA.lock().unwrap_or_else(|x| x.into_inner())
}
fn ler(nome: &str) -> String {
    std::fs::read_to_string(util::pasta().join(nome)).unwrap_or_default()
}
fn data() -> String {
    let t = unsafe { GetLocalTime() };
    por_extenso((t.wYear as i32, t.wMonth as u32, t.wDay as u32))
}
impl Conta {
    /// Se o dia virou, o que passou vai para o histórico.
    fn em_dia(&mut self) {
        let hoje = data();
        if self.hoje.data == hoje {
            return;
        }
        let velho = match self.hoje.data.is_empty() {
            true => serde_json::from_str(&ler(HOJE)).unwrap_or_default(),
            false => std::mem::take(&mut self.hoje),
        };
        if velho.data == hoje {
            self.hoje = velho;
            return;
        }
        if !velho.data.is_empty() {
            let mut h = Historico::ler(&ler(ANTES));
            h.guardar(&velho);
            let _ = std::fs::write(util::pasta().join(ANTES), h.json());
        }
        self.hoje = TempoDeTela {
            data: hoje,
            ..Default::default()
        };
        self.falta = 1;
        self.gravar();
    }
    fn gravar(&mut self) {
        if std::mem::take(&mut self.falta) > 0 {
            let _ = std::fs::write(util::pasta().join(HOJE), self.hoje.json());
        }
    }
}

/// Soma o tempo desde a última conta ao programa da frente, se há alguém no PC. Devolve o total de hoje.
pub fn contar() -> u32 {
    let mut c = conta();
    let c = c.get_or_insert_with(Default::default);
    c.em_dia();
    let agora = Instant::now();
    let passou = match c.ultima.map(|u| agora - u) {
        // Com menos de um segundo, espera juntar
        Some(p) if p.as_secs() == 0 => return c.hoje.total(),
        Some(p) if p.as_secs() <= FOLGA => p.as_secs_f32().round() as u32,
        _ => 0,
    };
    c.ultima = Some(agora);
    let mut u = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let parado = unsafe { GetLastInputInfo(&mut u).as_bool() && GetTickCount().wrapping_sub(u.dwTime) > 60_000 };
    if passou > 0 && (!parado || CHEIA.load(SeqCst)) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        if ![0, std::process::id(), util::processo_principal()].contains(&pid) {
            let nome = programas::sem_extensao(&programas::caminho(pid).unwrap_or_default());
            if !nome.is_empty() {
                *c.hoje.apps.entry(nome).or_default() += passou;
                c.falta += passou;
            }
        }
    }
    if c.falta >= 60 {
        c.gravar();
    }
    c.hoje.total()
}
/// Antes de alguém ler o arquivo, ou de fechar.
pub fn gravar() {
    if let Some(c) = conta().as_mut() {
        c.gravar();
    }
}
/// O de hoje e o dos outros dias.
pub fn tudo() -> (TempoDeTela, Historico) {
    let mut c = conta();
    let c = c.get_or_insert_with(Default::default);
    c.em_dia();
    (c.hoje.clone(), Historico::ler(&ler(ANTES)))
}
/// A pessoa quer começar do zero.
pub fn apagar() {
    let mut c = conta();
    *c = None;
    for nome in [HOJE, ANTES] {
        let _ = std::fs::remove_file(util::pasta().join(nome));
    }
}
