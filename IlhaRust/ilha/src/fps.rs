//! Quantos quadros por segundo o jogo mostra, contados pelo registro de eventos do Windows, como faz a Barra de Jogo.
//! Nada é colocado dentro do jogo. O Windows só deixa ler esses eventos quem está no grupo "Usuários de log de
//! desempenho"; entrar nele pede administrador uma vez.
use crate::util;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::*;

const SESSAO: PCWSTR = w!("Ilha.Fps");
/// De onde vêm os quadros: DirectX 10 a 12, DirectX 9 e, para OpenGL e Vulkan, o núcleo gráfico do Windows.
const FONTES: [(GUID, &[u16]); 3] = [
    (GUID::from_u128(0xCA11C036_0102_4A2D_A6AD_F03CFED5D3C9), &[42, 55]),
    (GUID::from_u128(0x783ACA0A_790E_4D7F_8451_AA850511C6B9), &[1]),
    (GUID::from_u128(0x802EC45A_1E99_4B83_9920_87C98277EC9D), &[184]),
];
const NUCLEO: usize = 2;

static JOGO: AtomicU32 = AtomicU32::new(0);
static TEMPOS: Mutex<[Vec<i64>; 3]> = Mutex::new([const { Vec::new() }; 3]);

pub struct Fps {
    sessao: CONTROLTRACE_HANDLE,
    leitura: PROCESSTRACE_HANDLE,
    thread: Option<JoinHandle<()>>,
    comecou: Instant,
    com_nucleo: bool,
}

unsafe extern "system" fn quadro(e: *mut EVENT_RECORD) {
    let c = &(*e).EventHeader;
    if c.ProcessId != JOGO.load(Relaxed) {
        return;
    }
    if let Some(i) = FONTES.iter().position(|f| f.0 == c.ProviderId && f.1.contains(&c.EventDescriptor.Id)) {
        let l = &mut TEMPOS.lock().unwrap_or_else(|x| x.into_inner())[i];
        if l.len() >= 4000 {
            l.drain(..2000);
        }
        l.push(c.TimeStamp);
    }
}
/// O bloco que o Windows pede: as propriedades e, logo depois, espaço para o nome.
#[repr(C)]
struct Propriedades {
    p: EVENT_TRACE_PROPERTIES,
    nome: [u16; 64],
}
fn propriedades() -> Propriedades {
    let mut p = EVENT_TRACE_PROPERTIES::default();
    p.Wnode.BufferSize = size_of::<Propriedades>() as u32;
    p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    p.Wnode.ClientContext = 1; // o relógio mais preciso
    p.BufferSize = 16;
    p.MinimumBuffers = 4;
    p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    p.FlushTimer = 1;
    p.LoggerNameOffset = std::mem::offset_of!(Propriedades, nome) as u32;
    Propriedades { p, nome: [0; 64] }
}
fn parar_sessao() {
    let mut p = propriedades();
    let _ = unsafe { ControlTraceW(CONTROLTRACE_HANDLE::default(), SESSAO, &mut p.p, EVENT_TRACE_CONTROL_STOP) };
}
impl Fps {
    pub fn novo() -> Result<Fps> {
        let mut sessao = CONTROLTRACE_HANDLE::default();
        let comecar = |s: &mut CONTROLTRACE_HANDLE| unsafe { StartTraceW(s, SESSAO, &mut propriedades().p) };
        let mut r = comecar(&mut sessao);
        if r == ERROR_ALREADY_EXISTS {
            parar_sessao(); // sobrou de uma vez em que o programa foi encerrado à força
            r = comecar(&mut sessao);
        }
        r.ok()?;
        TEMPOS.lock().unwrap_or_else(|x| x.into_inner()).iter_mut().for_each(Vec::clear);
        let mut f = Fps {
            sessao,
            leitura: PROCESSTRACE_HANDLE::default(),
            thread: None,
            comecou: Instant::now(),
            com_nucleo: false,
        };
        // Daqui em diante, um erro fecha a sessão sozinho
        f.ouvir(0)?;
        f.ouvir(1)?;
        let mut l = EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(SESSAO.0 as _),
            ..Default::default()
        };
        l.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        l.Anonymous2.EventRecordCallback = Some(quadro);
        let leitura = unsafe { OpenTraceW(&mut l) };
        if leitura.Value == u64::MAX {
            return Err(Error::from_thread());
        }
        f.leitura = leitura;
        f.thread = Some(std::thread::spawn(move || {
            let _ = unsafe { ProcessTrace(&[leitura], None, None) };
        }));
        Ok(f)
    }
    /// Pede só os eventos que contam quadros: o resto nem chega a ser gravado.
    fn ouvir(&self, qual: usize) -> Result<()> {
        #[repr(C)]
        struct Filtro {
            dentro: u8,
            nada: u8,
            quantos: u16,
            quais: [u16; 2],
        }
        let (guid, ids) = &FONTES[qual];
        let filtro = Filtro {
            dentro: 1,
            nada: 0,
            quantos: ids.len() as u16,
            quais: [ids[0], *ids.last().unwrap_or(&0)],
        };
        let mut d = EVENT_FILTER_DESCRIPTOR {
            Ptr: &filtro as *const _ as u64,
            Size: 4 + 2 * ids.len() as u32,
            Type: EVENT_FILTER_TYPE_EVENT_ID,
        };
        let p = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableFilterDesc: &mut d,
            FilterDescCount: 1,
            ..Default::default()
        };
        unsafe { EnableTraceEx2(self.sessao, guid, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, 5, 0, 0, 0, Some(&p)).ok() }
    }
    /// Os quadros por segundo do processo. `None` enquanto não se sabe.
    pub fn ler(&mut self, processo: u32) -> Option<f32> {
        if JOGO.swap(processo, Relaxed) != processo {
            TEMPOS.lock().unwrap_or_else(|x| x.into_inner()).iter_mut().for_each(Vec::clear);
            self.comecou = Instant::now();
            return None;
        }
        let achado = {
            let t = TEMPOS.lock().unwrap_or_else(|x| x.into_inner());
            t.iter().find(|l| l.len() > 2).and_then(|l| nucleo::jogos::fps(l))
        };
        // Nada pelo DirectX em alguns segundos: deve ser OpenGL ou Vulkan
        if achado.is_none() && !self.com_nucleo && self.comecou.elapsed() > Duration::from_secs(4) {
            self.com_nucleo = true;
            if let Err(e) = self.ouvir(NUCLEO) {
                util::anotar(&format!("FPS, OpenGL e Vulkan: {e}"));
            }
        }
        achado
    }
}
impl Drop for Fps {
    fn drop(&mut self) {
        parar_sessao();
        if self.leitura.Value != 0 {
            let _ = unsafe { CloseTrace(self.leitura) };
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        JOGO.store(0, Relaxed);
    }
}

/// O Windows já deixa este usuário ler os quadros?
pub fn liberado() -> bool {
    let mut sid = [0u8; 68];
    let mut n = sid.len() as u32;
    let p = PSID(sid.as_mut_ptr() as _);
    let mut dentro = BOOL(0);
    unsafe { CreateWellKnownSid(WinBuiltinPerfLoggingUsersSid, None, Some(p), &mut n).is_ok() && CheckTokenMembership(None, p, &mut dentro).is_ok() && dentro.as_bool() }
}
/// O Windows já aceitou, mas só vale quando a pessoa entrar de novo na conta.
static FALTA_ENTRAR: AtomicBool = AtomicBool::new(false);
pub fn falta_entrar() -> bool {
    FALTA_ENTRAR.load(Relaxed)
}
/// Pede ao Windows, com a tela de permissão dele, para pôr este usuário no grupo, e conta no fim se deu certo.
pub fn liberar() {
    std::thread::spawn(|| {
        let r = pedir_para_entrar_no_grupo();
        util::anotar(&match &r {
            Ok(codigo) => format!("permissão do FPS: código {codigo}"),
            Err(e) => format!("permissão do FPS: {e}"),
        });
        let (texto, jeito) = match r {
            Ok(0) => {
                FALTA_ENTRAR.store(true, Relaxed);
                (
                    h!("Permitido. Agora saia da sua conta do Windows e entre de novo: o FPS aparece no próximo jogo."),
                    MB_ICONINFORMATION,
                )
            }
            Ok(_) => (h!("O Windows não deixou contar o FPS."), MB_ICONWARNING),
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return, // a pessoa disse não
            Err(_) => (h!("Não consegui abrir o pedido de permissão do Windows."), MB_ICONWARNING),
        };
        unsafe { MessageBoxW(None, texto, h!("FPS nos jogos"), jeito | MB_TOPMOST | MB_SETFOREGROUND) };
    });
}
/// Devolve o código com que o pedido terminou.
fn pedir_para_entrar_no_grupo() -> Result<u32> {
    let v = |n: &str| std::env::var(n).unwrap_or_default();
    let limpo = |t: String| t.replace('\'', "''").replace('"', "");
    let nome = limpo(v("USERNAME"));
    let quem = format!(r"{}\{nome}", limpo(v("USERDOMAIN")));
    // Pelo número do grupo, porque o nome dele muda com a língua do Windows. Se o primeiro jeito falha, vai pelo "net"
    let comando = format!(
        "-NoProfile -WindowStyle Hidden -Command \"$s = 'S-1-5-32-559'; \
         try {{ Add-LocalGroupMember -SID $s -Member '{quem}' -ErrorAction Stop; exit 0 }} \
         catch {{ if ($_.FullyQualifiedErrorId -like 'MemberExists*') {{ exit 0 }} }}; \
         $g = ([Security.Principal.SecurityIdentifier]$s).Translate([Security.Principal.NTAccount]).Value.Split('\\')[-1]; \
         net localgroup $g '{quem}' /add; \
         if ((net localgroup $g) -match [regex]::Escape('{nome}')) {{ exit 0 }}; exit 1\""
    );
    let comando = HSTRING::from(comando);
    let mut e = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: w!("powershell.exe"),
        lpParameters: PCWSTR(comando.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut e)?;
        WaitForSingleObject(e.hProcess, 60_000);
        let mut codigo = 0;
        let r = GetExitCodeProcess(e.hProcess, &mut codigo);
        let _ = CloseHandle(e.hProcess);
        r.map(|_| codigo)
    }
}
