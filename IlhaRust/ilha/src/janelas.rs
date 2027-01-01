//! As duas janelas da ilha, o menu, os monitores e o que a janela em uso está fazendo.
use crate::evento::{enviar, receber_em, Evento, Shell, ACORDAR};
use nucleo::estado::Area;
use nucleo::mosaico::Tecla;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `vista` mostra e deixa os cliques passarem; `toque` é invisível e recebe os cliques só em cima da ilha.
pub struct Par {
    pub vista: HWND,
    pub toque: HWND,
}

pub const TECLA_GAVETA: usize = 1;
pub const TECLA_LANCADOR: usize = 2;
pub const TECLA_TEXTO: usize = 3;
pub const TECLA_COR: usize = 4;
pub const TECLA_MICROFONE: usize = 5;
pub const TECLA_ANOTAR: usize = 6;
/// Com Alt+Shift: o número, a tecla e o que ela faz.
pub const TECLAS_DO_MOSAICO: [(usize, u16, Tecla); 6] = [
    (11, VK_RETURN.0, Tecla::Principal),
    (12, VK_LEFT.0, Tecla::Antes),
    (13, VK_RIGHT.0, Tecla::Depois),
    (14, VK_UP.0, Tecla::FocoAntes),
    (15, VK_DOWN.0, Tecla::FocoDepois),
    (16, VK_F.0, Tecla::Pausa),
];

thread_local!(static DENTRO: Cell<bool> = const { Cell::new(false) });
/// O PC está bloqueado, e a tela está apagada.
static TRANCADO: AtomicBool = AtomicBool::new(false);
static APAGADA: AtomicBool = AtomicBool::new(false);
fn ausente(qual: &AtomicBool, sim: bool) {
    qual.store(sim, SeqCst);
    if !sim && std::ptr::eq(qual, &TRANCADO) {
        APAGADA.store(false, SeqCst); // quem desbloqueou está vendo a tela
    }
    enviar(Evento::Ausente(TRANCADO.load(SeqCst) || APAGADA.load(SeqCst)));
}

/// "Cheguei" e "estou saindo" do Ilha.exe. Os nomes são os de IlhaNativa.cs.
fn mensagens() -> (u32, u32) {
    static NUMEROS: OnceLock<(u32, u32)> = OnceLock::new();
    *NUMEROS.get_or_init(|| unsafe { (RegisterWindowMessageW(w!("Ilha.Principal")), RegisterWindowMessageW(w!("Ilha.Adeus"))) })
}

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ponto = || ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    match m {
        ACORDAR => {}
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !DENTRO.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            let (x, y) = ponto();
            enviar(Evento::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            DENTRO.set(false);
            enviar(Evento::MouseSaiu);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = ponto();
            enviar(Evento::Apertou(x, y));
        }
        WM_LBUTTONUP => {
            let (x, y) = ponto();
            enviar(Evento::Soltou(x, y));
        }
        WM_RBUTTONUP => enviar(Evento::Menu),
        WM_MOUSEWHEEL => enviar(Evento::Roda((w.0 >> 16) as u16 as i16 as i32)),
        WM_CLIPBOARDUPDATE => enviar(Evento::Copiou),
        WM_HOTKEY => enviar(Evento::Atalho(w.0)),
        WM_CLOSE => crate::util::sair(0), // alguém pediu para fechar: devolve o espaço e a barra de tarefas
        WM_TIMER => enviar(Evento::Alarme(w.0)),
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            enviar(Evento::Tema);
            return DefWindowProcW(h, m, w, l);
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => enviar(Evento::Tela),
        WM_WTSSESSION_CHANGE => match w.0 as u32 {
            WTS_SESSION_LOCK => ausente(&TRANCADO, true),
            WTS_SESSION_UNLOCK | WTS_SESSION_LOGON => ausente(&TRANCADO, false),
            _ => {}
        },
        WM_POWERBROADCAST => {
            if w.0 as u32 == PBT_POWERSETTINGCHANGE && l.0 != 0 {
                let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                    ausente(&APAGADA, s.Data[0] == 0); // 1 é acesa e 2 é com menos brilho
                }
            }
            return LRESULT(1);
        }
        _ if m == crate::dock::mensagem_do_shell() => {
            const CHAMOU: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
            let s = match w.0 as u32 {
                HSHELL_WINDOWCREATED => Shell::Abriu,
                HSHELL_WINDOWDESTROYED => Shell::Fechou,
                HSHELL_REDRAW | HSHELL_WINDOWREPLACED => Shell::Mudou,
                CHAMOU => Shell::Chamou,
                _ => return LRESULT(0),
            };
            enviar(Evento::Shell(s, l.0));
        }
        _ if m == mensagens().0 => {
            // O Ilha.exe chegou: daqui em diante os pedidos vão para ele
            crate::util::apresentar(w.0 as isize, l.0 as u32);
            crate::vigias::programa_principal(l.0 as u32);
            return LRESULT(1);
        }
        _ if m == mensagens().1 => {
            crate::util::despedir();
            enviar(Evento::Alarme(crate::MEMORIA));
            return LRESULT(1);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

impl Par {
    pub fn criar() -> Result<Par> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Nativa");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            // Sem bitmap próprio: quem desenha é o compositor
            let base = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let nova = |ex, nome| CreateWindowExW(ex, classe, nome, WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None);
            let vista = nova(base | WS_EX_TRANSPARENT | WS_EX_LAYERED, w!("Ilha"))?;
            SetLayeredWindowAttributes(vista, COLORREF(0), 255, LWA_ALPHA)?;
            let toque = nova(base, w!("Ilha (toque)"))?;
            SetWindowRgn(toque, Some(CreateRectRgn(0, 0, 0, 0)), false);
            let sim = BOOL(1);
            for h in [vista, toque] {
                for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK] {
                    let _ = DwmSetWindowAttribute(h, atributo, &sim as *const _ as _, 4);
                }
            }
            DENTRO.set(false);
            receber_em(toque);
            let _ = AddClipboardFormatListener(toque);
            let _ = RegisterHotKey(Some(toque), TECLA_GAVETA as i32, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_V.0 as u32);
            for (id, tecla) in [(TECLA_TEXTO, VK_T), (TECLA_COR, VK_C), (TECLA_MICROFONE, VK_M), (TECLA_ANOTAR, VK_P)] {
                let _ = RegisterHotKey(Some(toque), id as i32, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, tecla.0 as u32);
            }
            let _ = RegisterShellHookWindow(toque);
            let _ = WTSRegisterSessionNotification(toque, NOTIFY_FOR_THIS_SESSION);
            let _ = RegisterPowerSettingNotification(HANDLE(toque.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
            crate::soltar::aceitar(toque, crate::soltar::Destino::Ilha);
            Ok(Par { vista, toque })
        }
    }
    /// As janelas não se destroem sozinhas: o compositor precisa sair delas primeiro.
    pub fn destruir(&self) {
        crate::soltar::recusar(self.toque);
        unsafe {
            let _ = RemoveClipboardFormatListener(self.toque);
            let _ = DeregisterShellHookWindow(self.toque);
            let _ = WTSUnRegisterSessionNotification(self.toque);
            let _ = DestroyWindow(self.vista);
            let _ = DestroyWindow(self.toque);
        }
    }
    /// Antes de criar outro par: a tecla só pode ser de uma janela por vez.
    pub fn largar_tecla(&self) {
        for id in [TECLA_GAVETA, TECLA_LANCADOR, TECLA_TEXTO, TECLA_COR, TECLA_MICROFONE, TECLA_ANOTAR]
            .into_iter()
            .chain(TECLAS_DO_MOSAICO.iter().map(|t| t.0))
        {
            let _ = unsafe { UnregisterHotKey(Some(self.toque), id as i32) };
        }
    }
    /// As teclas que só valem em alguns estilos.
    pub fn atalhos(&self, lancador: bool, mosaico: bool) {
        let por = |sim, id: usize, jeito, tecla: u16| unsafe {
            let _ = UnregisterHotKey(Some(self.toque), id as i32);
            if sim && RegisterHotKey(Some(self.toque), id as i32, jeito | MOD_NOREPEAT, tecla as u32).is_err() {
                crate::util::anotar(&format!("o atalho {id} já é de outro programa"));
            }
        };
        por(lancador, TECLA_LANCADOR, MOD_CONTROL | MOD_ALT, VK_SPACE.0);
        for (id, tecla, _) in TECLAS_DO_MOSAICO {
            por(mosaico, id, MOD_ALT | MOD_SHIFT, tecla);
        }
    }
    pub fn colocar(&self, x: i32, y: i32, w: i32, h: i32) {
        for j in [self.vista, self.toque] {
            unsafe {
                let _ = SetWindowPos(j, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }
    /// Fica por cima do dock e das barras.
    pub fn levantar(&self) {
        for j in [self.vista, self.toque] {
            unsafe {
                let _ = SetWindowPos(j, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
    /// Onde a ilha recebe o mouse: `(esquerda, topo, direita, base, raio)`. `None`: em lugar nenhum.
    pub fn alcance(&self, a: Option<(i32, i32, i32, i32, i32)>) {
        unsafe {
            let r = match a {
                Some((l, t, r, b, q)) => CreateRoundRectRgn(l, t, r + 1, b + 1, q * 2, q * 2),
                None => CreateRectRgn(0, 0, 0, 0),
            };
            SetWindowRgn(self.toque, Some(r), false); // a região passa a ser do Windows
        }
    }
    /// O mouse, num ponto da janela.
    pub fn mouse(&self) -> (i32, i32) {
        let (x, y) = mouse();
        let mut p = POINT { x, y };
        unsafe {
            let _ = ScreenToClient(self.toque, &mut p);
        }
        (p.x, p.y)
    }
    pub fn alarme(&self, id: usize, ms: u32) {
        alarme(self.toque, id, ms);
    }
    pub fn desligar(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.toque), id);
        }
    }
}

/// Um alarme. Os longos podem atrasar um tantinho: o Windows junta vários e acorda o processador uma vez só.
pub fn alarme(h: HWND, id: usize, ms: u32) {
    let folga = if ms < 1000 { TIMERV_DEFAULT_COALESCING } else { (ms / 20).clamp(32, 400) };
    unsafe { SetCoalescableTimer(Some(h), id, ms, None, folga) };
}
/// Um menu, que fecha sozinho ao clicar fora. Devolve o número escolhido. Se o nosso não abrir, é o do Windows.
pub fn menu(dona: HWND, ponto: (i32, i32), itens: &[Item], claro: bool) -> usize {
    let antes = unsafe { GetForegroundWindow() };
    match crate::opcoes::escolher(dona, ponto, itens) {
        Some(n) => {
            // Devolve o teclado a quem estava com ele
            unsafe {
                if GetForegroundWindow() == dona {
                    let _ = SetForegroundWindow(antes);
                }
            }
            n
        }
        None => menu_do_windows(dona, ponto, itens, claro),
    }
}
fn menu_do_windows(dona: HWND, (x, y): (i32, i32), itens: &[Item], claro: bool) -> usize {
    unsafe {
        cor_dos_menus(claro);
        let Ok(m) = montar_menu(itens) else { return 0 };
        let antes = GetForegroundWindow();
        // Sem isto o menu ficaria aberto ao clicar em outro lugar
        let _ = SetForegroundWindow(dona);
        let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, x, y, dona, None);
        let _ = PostMessageW(Some(dona), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        // Devolve o teclado a quem estava com ele
        if GetForegroundWindow() == dona {
            let _ = SetForegroundWindow(antes);
        }
        r.0 as usize
    }
}

pub enum Item {
    Opcao(usize, &'static str, bool),
    /// Texto que só se sabe na hora, e se tem a marca de escolhido.
    Texto(usize, String, bool),
    /// Algo que se liga e desliga.
    Chave(usize, &'static str, bool),
    Grupo(&'static str, Vec<Item>),
    /// Um quadrado com desenho, lado a lado com os vizinhos; e se está aceso.
    Botao(usize, &'static str, char, bool),
    Linha,
}
unsafe fn montar_menu(itens: &[Item]) -> Result<HMENU> {
    let m = CreatePopupMenu()?;
    for i in itens {
        match i {
            Item::Opcao(id, texto, ativa) => AppendMenuW(m, if *ativa { MF_STRING } else { MF_GRAYED }, *id, &HSTRING::from(*texto))?,
            // "&" sozinho viraria atalho de teclado
            Item::Texto(id, texto, marcado) => {
                let jeito = if *marcado { MF_STRING | MF_CHECKED } else { MF_STRING };
                AppendMenuW(m, jeito, *id, &HSTRING::from(texto.replace('&', "&&")))?
            }
            Item::Botao(id, texto, _, aceso) => AppendMenuW(m, if *aceso { MF_CHECKED } else { MF_STRING }, *id, &HSTRING::from(*texto))?,
            Item::Chave(id, texto, ligada) => AppendMenuW(m, if *ligada { MF_CHECKED } else { MF_STRING }, *id, &HSTRING::from(*texto))?,
            Item::Grupo(texto, dentro) => AppendMenuW(m, MF_POPUP, montar_menu(dentro)?.0 as usize, &HSTRING::from(*texto))?,
            Item::Linha => AppendMenuW(m, MF_SEPARATOR, 0, None)?,
        }
    }
    Ok(m)
}
/// Menus escuros no modo escuro. O Windows só oferece isto por número (135 e 136 da uxtheme).
unsafe fn cor_dos_menus(claro: bool) {
    let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else {
        return;
    };
    if let (Some(modo), Some(refazer)) = (GetProcAddress(ux, PCSTR(135 as _)), GetProcAddress(ux, PCSTR(136 as _))) {
        let modo: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(modo);
        let refazer: unsafe extern "system" fn() = std::mem::transmute(refazer);
        modo(if claro { 3 } else { 2 });
        refazer();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tela {
    pub area: Area,
    pub escala: f32,
}
/// Todos os monitores: o principal primeiro, depois da esquerda para a direita, como na Central.
pub fn telas() -> Vec<Tela> {
    unsafe extern "system" fn cada(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let lista = &mut *(l.0 as *mut Vec<(Tela, bool)>);
        let mut i = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(m, &mut i).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let tela = Tela {
                area: area(i.rcMonitor),
                escala: x as f32 / 96.0,
            };
            lista.push((tela, i.dwFlags & MONITORINFOF_PRIMARY != 0));
        }
        BOOL(1)
    }
    let mut lista: Vec<(Tela, bool)> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cada), LPARAM(&mut lista as *mut _ as isize));
    }
    let areas: Vec<Area> = lista.iter().map(|t| t.0.area).collect();
    let principal = lista.iter().position(|t| t.1).unwrap_or(0);
    nucleo::monitores::em_ordem(&areas, principal).into_iter().map(|i| lista[i].0).collect()
}
/// O monitor de um ponto e a parte dele livre de barras.
pub fn tela_em((x, y): (i32, i32)) -> (Tela, Area) {
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let tela = Tela {
            area: area(i.rcMonitor),
            escala: dx as f32 / 96.0,
        };
        (tela, area(i.rcWork))
    }
}
fn area(r: RECT) -> Area {
    (r.left, r.top, r.right, r.bottom)
}

pub fn classe(h: HWND) -> String {
    let mut nome = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut nome) }.max(0) as usize;
    String::from_utf16_lossy(&nome[..n])
}
pub fn do_sistema(classe: &str) -> bool {
    matches!(classe, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

/// O nome do programa em uso. `None` quando é uma peça nossa: vale o que já estava na barra.
pub fn app_em_uso() -> Option<String> {
    unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() || pid == crate::util::processo_principal() {
            return None;
        }
        let classe = classe(h);
        if do_sistema(&classe) {
            return Some("Área de trabalho".into());
        }
        // Os apps da Loja rodam todos dentro do mesmo programa; o título diz qual é
        if classe == "ApplicationFrameWindow" {
            let mut t = [0u16; 128];
            let n = GetWindowTextW(h, &mut t).max(0) as usize;
            return Some(String::from_utf16_lossy(&t[..n]));
        }
        Some(crate::programas::nome(pid))
    }
}

/// Onde está a janela em uso, e se está maximizada. `None` para a área de trabalho, a barra de tarefas e as nossas.
pub fn em_uso() -> Option<(Area, bool)> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || IsIconic(h).as_bool() || nossa(h) || do_sistema(&classe(h)) {
            return None;
        }
        Some((lugar(h)?, maximizada_comum(h)))
    }
}
fn nossa(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}
fn lugar(h: HWND) -> Option<Area> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) }.ok().map(|_| area(r))
}
/// Com a barra de tarefas escondida, uma janela maximizada também cobre o monitor inteiro, mas não é tela cheia.
fn maximizada_comum(h: HWND) -> bool {
    let estilo = unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32;
    let titulo = estilo & WS_CAPTION.0 == WS_CAPTION.0 && unsafe { IsZoomed(h) }.as_bool();
    let c = crate::abertas::arquivo_de(h.0 as isize);
    nucleo::jogos::so_maximizada(&c, estilo & WS_THICKFRAME.0 != 0 || titulo, jogo_conhecido(&c))
}
/// Está numa pasta de jogos, ou o próprio Windows (a Barra de Jogos) o reconheceu como um.
pub fn jogo_conhecido(caminho: &str) -> bool {
    use nucleo::jogos::{e_jogo, em_pasta_de_jogos};
    static VISTOS: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
    let mut vistos = VISTOS.lock().unwrap_or_else(|x| x.into_inner());
    if let Some(v) = vistos.iter().find(|v| v.0 == caminho) {
        return v.1;
    }
    let no_windows = || {
        const ONDE: &str = r"System\GameConfigStore\Children";
        let mut l = crate::vigias::subchaves(ONDE).into_iter();
        l.any(|s| crate::util::ler_texto(&format!(r"{ONDE}\{s}"), "MatchedExeFullPath").is_some_and(|c| nucleo::dock::igual(&c, caminho)))
    };
    let e = em_pasta_de_jogos(caminho) || e_jogo(caminho) && no_windows();
    vistos.push((caminho.to_string(), e));
    e
}

/// As que já estiveram em uso ocupando um monitor inteiro. Só estas contam depois de perder a vez: há programas, como
/// os que gravam a tela, com uma janela invisível do tamanho do monitor.
static CHEIAS: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// Falso quando a pessoa quer a ilha e o dock por cima até de jogos.
static SAIR_DA_FRENTE: AtomicBool = AtomicBool::new(true);

pub fn sair_da_frente(sim: bool) {
    SAIR_DA_FRENTE.store(sim, SeqCst);
}
/// O mesmo, no monitor da janela em uso, para quem não acompanha os monitores.
pub fn ha_tela_cheia() -> bool {
    unsafe {
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let achou = GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut m).as_bool();
        let r = m.rcMonitor;
        achou && tela_cheia_em((r.left, r.top, r.right, r.bottom))
    }
}
/// Esta janela toma este monitor inteiro, como um jogo ou vídeo?
pub fn toma_a_tela(h: isize, m: Area) -> bool {
    let h = HWND(h as _);
    lugar(h).is_some_and(|a| nucleo::estado::cobre_tudo(a, m)) && !maximizada_comum(h)
}
/// Há um jogo ou vídeo em tela cheia neste monitor? Continua valendo quando a pessoa clica em algo no outro monitor.
pub fn tela_cheia_em(m: Area) -> bool {
    let cobre = |h: HWND| lugar(h).is_some_and(|a| nucleo::estado::cobre_tudo(a, m)) && !maximizada_comum(h);
    let mut cheias = CHEIAS.lock().unwrap_or_else(|x| x.into_inner());
    unsafe {
        let h = GetForegroundWindow();
        if !h.is_invalid() && !IsIconic(h).as_bool() && !nossa(h) && !do_sistema(&classe(h)) {
            if cobre(h) {
                if !cheias.contains(&(h.0 as isize)) {
                    cheias.push(h.0 as isize);
                }
                return true;
            }
            if lugar(h).is_some_and(|a| nucleo::estado::esta_no_monitor(a, m)) {
                return false; // a pessoa está usando outra coisa neste monitor
            }
        }
        cheias.retain(|h| IsWindow(Some(HWND(*h as _))).as_bool());
        cheias.iter().map(|h| HWND(*h as _)).any(|h| {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || !cobre(h) {
                return false;
            }
            // Nenhum outro programa na frente dela, neste monitor
            let mut acima = GetWindow(h, GW_HWNDPREV);
            for _ in 0..500 {
                let Ok(a) = acima else { break };
                if !nossa(a) && crate::abertas::e_de_programa(a) && lugar(a).is_some_and(|l| nucleo::estado::esta_no_monitor(l, m)) {
                    return false;
                }
                acima = GetWindow(a, GW_HWNDPREV);
            }
            true
        })
    }
}
/// Para quem está escondido e o mouse chamou: olha na hora, porque um jogo pode ter mudado de tamanho sem ninguém avisar.
pub fn melhor_nao_aparecer(m: Area) -> bool {
    let sim = SAIR_DA_FRENTE.load(SeqCst) && tela_cheia_em(m);
    if sim {
        enviar(Evento::Janela);
    }
    sim
}
/// De quem é a janela em uso, e onde ela está.
pub fn processo_em_uso() -> Option<(u32, Area)> {
    unsafe {
        let h = GetForegroundWindow();
        let (mut pid, mut r) = (0, RECT::default());
        GetWindowThreadProcessId(h, Some(&mut pid));
        GetWindowRect(h, &mut r).ok()?;
        (pid != 0).then(|| (pid, area(r)))
    }
}
/// Win + tecla (Win+N abre as notificações e o calendário).
pub fn win_mais(tecla: u8) {
    let solta = KEYEVENTF_KEYUP;
    let nada = KEYBD_EVENT_FLAGS(0);
    for (t, f) in [(VK_LWIN.0 as u8, nada), (tecla, nada), (tecla, solta), (VK_LWIN.0 as u8, solta)] {
        unsafe { keybd_event(t, 0, f, 0) };
    }
}
/// Vai para outra área de trabalho, tantas à direita (ou à esquerda, se negativo), pelo atalho do Windows.
pub fn andar_areas(quantas: i32) {
    let seta = if quantas > 0 { VK_RIGHT } else { VK_LEFT }.0 as u8;
    let (nada, solta) = (KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP);
    let mut teclas = vec![(VK_LCONTROL.0 as u8, nada), (VK_LWIN.0 as u8, nada)];
    for _ in 0..quantas.abs() {
        teclas.extend([(seta, nada | KEYEVENTF_EXTENDEDKEY), (seta, solta | KEYEVENTF_EXTENDEDKEY)]);
    }
    teclas.extend([(VK_LWIN.0 as u8, solta), (VK_LCONTROL.0 as u8, solta)]);
    teclas.into_iter().for_each(|(t, f)| unsafe { keybd_event(t, 0, f, 0) });
}
/// Só a tecla Windows: abre o menu Iniciar.
pub fn tecla_windows() {
    unsafe {
        keybd_event(VK_LWIN.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}
/// Há alguém no PC: mexeu no mouse ou no teclado agora há pouco, e ele não está bloqueado.
pub fn alguem_mexendo() -> bool {
    let mut u = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let leu = unsafe { GetLastInputInfo(&mut u) }.as_bool();
    leu && !TRANCADO.load(SeqCst) && unsafe { GetTickCount() }.wrapping_sub(u.dwTime) < 2000
}
pub fn mouse() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Avisa quando a janela em uso muda. Os movimentos são ouvidos só no programa que está na frente,
/// senão cada mexida do mouse acordaria a ilha.
pub struct Ouvinte {
    de_todos: Vec<HWINEVENTHOOK>,
    da_frente: Cell<HWINEVENTHOOK>,
}
unsafe extern "system" fn aconteceu(_: HWINEVENTHOOK, evento: u32, h: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == OBJID_WINDOW.0 && (evento != EVENT_OBJECT_LOCATIONCHANGE || h == GetForegroundWindow()) {
        match evento {
            EVENT_SYSTEM_FOREGROUND => enviar(Evento::Frente(h.0 as isize)),
            EVENT_SYSTEM_MINIMIZESTART => enviar(Evento::Minimizou(h.0 as isize)),
            EVENT_SYSTEM_MOVESIZEEND => enviar(Evento::Arrumaram),
            EVENT_SYSTEM_MINIMIZEEND => enviar(Evento::Voltou(h.0 as isize)),
            _ => {}
        }
        enviar(Evento::Janela);
    }
}
fn ouvir(de: u32, ate: u32, processo: u32, thread: u32) -> HWINEVENTHOOK {
    unsafe { SetWinEventHook(de, ate, None, Some(aconteceu), processo, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }
}
impl Ouvinte {
    pub fn novo() -> Ouvinte {
        let de_todos = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        ];
        let o = Ouvinte {
            de_todos: de_todos.map(|(a, b)| ouvir(a, b, 0, 0)).to_vec(),
            da_frente: Default::default(),
        };
        o.seguir();
        o
    }
    /// Passa a ouvir os movimentos do programa que está na frente agora.
    pub fn seguir(&self) {
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            let novo = if pid == 0 {
                HWINEVENTHOOK::default()
            } else {
                ouvir(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, pid, thread)
            };
            soltar(self.da_frente.replace(novo));
        }
    }
}
fn soltar(g: HWINEVENTHOOK) {
    if !g.is_invalid() {
        unsafe {
            let _ = UnhookWinEvent(g);
        }
    }
}
impl Drop for Ouvinte {
    fn drop(&mut self) {
        self.de_todos.drain(..).for_each(soltar);
        soltar(self.da_frente.take());
    }
}
