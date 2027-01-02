//! Registro do Windows, arquivos de diagnóstico e abrir programas.
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{
    AtomicBool, AtomicIsize, AtomicU32,
    Ordering::{Relaxed, SeqCst},
};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{
    CoAllowSetForegroundWindow, CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Memory::*;
use windows::Win32::System::ProcessStatus::{GetModuleFileNameExW, GetProcessMemoryInfo, K32EnumProcessModules, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn pasta() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ilha")
}

/// Muda a parte do dock no config.json e devolve como ficou. `None` se o arquivo está sendo gravado por outro.
pub fn mudar_config(f: impl FnOnce(&mut nucleo::dock::Dados)) -> Option<nucleo::dock::Dados> {
    let arquivo = pasta().join("config.json");
    let antes = std::fs::read_to_string(&arquivo).ok()?;
    let (json, dados) = nucleo::dock::mudar(&antes, f)?;
    if let Err(e) = std::fs::write(&arquivo, json) {
        anotar(&format!("não gravei a configuração: {e}"));
        return None;
    }
    Some(dados)
}

/// Muda um valor solto do config.json, sem mexer no resto.
pub fn mudar_json(f: impl FnOnce(&mut serde_json::Value)) {
    let arquivo = pasta().join("config.json");
    let lido = std::fs::read_to_string(&arquivo).ok();
    let Some(mut v) = lido.and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()) else {
        return;
    };
    if !v.is_object() {
        return;
    }
    f(&mut v);
    if let Ok(t) = serde_json::to_string_pretty(&v) {
        if let Err(e) = std::fs::write(&arquivo, t) {
            anotar(&format!("não gravei a configuração: {e}"));
        }
    }
}

/// O Ilha.exe deixa anotado se alguma peça dele está ligada. Sem anotação (primeira vez), melhor abrir.
pub fn principal_faz_falta() -> bool {
    let t = std::fs::read_to_string(pasta().join("config.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["PrecisaDoPrincipal"].as_bool() != Some(false)
}

/// Uma linha em %AppData%\Ilha\registro.log.
pub fn anotar(texto: &str) {
    let t = unsafe { GetLocalTime() };
    let linha = format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] Ilha nativa: {texto}\r\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let _ = std::fs::create_dir_all(pasta());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(pasta().join("registro.log")) {
        let _ = f.write_all(linha.as_bytes());
    }
}

pub fn ler_dword(chave: &str, nome: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(chave),
            &HSTRING::from(nome),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut _ as _),
            Some(&mut n),
        )
        .is_ok()
        .then_some(v)
    }
}

/// Quantas áreas de trabalho existem e em qual se está, contando de zero.
pub fn areas_de_trabalho() -> (u8, u8) {
    const CHAVE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops");
    let ler = |nome: PCWSTR| {
        let (mut b, mut n) = ([0u8; 16 * 32], 16 * 32u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, CHAVE, nome, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
        if r.is_ok() {
            b[..n as usize].to_vec()
        } else {
            vec![]
        }
    };
    let (todas, atual) = (ler(w!("VirtualDesktopIDs")), ler(w!("CurrentVirtualDesktop")));
    let todas = todas.as_chunks::<16>().0;
    let i = todas.iter().position(|a| a[..] == atual[..]).unwrap_or(0);
    (todas.len().max(1) as u8, i as u8)
}

pub fn ler_texto(chave: &str, nome: &str) -> Option<String> {
    let mut t = [0u16; 512];
    let mut n = size_of_val(&t) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(chave),
            &HSTRING::from(nome),
            RRF_RT_REG_SZ,
            None,
            Some(t.as_mut_ptr() as _),
            Some(&mut n),
        )
    };
    r.is_ok().then(|| String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]))
}

/// O que o Ilha.exe aberto sabe mostrar. Os números são os mesmos de IslandWindow.AoReceberComando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comando {
    Mixer = 1,
    Otimizar = 2,
    Jogos = 3,
    Central = 4,
    CentralIlha = 5,
    /// O botão Iniciar do dock: o lançador, o menu próprio do estilo ou o do Windows.
    Iniciar = 6,
    CentralWidgets = 7,
    ModoEscuro = 8,
    Pesquisar = 9,
    // Os balões dos widgets
    Tarefas = 10,
    Notas = 11,
    Calendario = 12,
    TempoDeTela = 13,
    Downloads = 14,
    Capturas = 15,
    Clima = 16,
    /// O painel da ilha. Só existe aqui.
    Rapido = 17,
    /// Escrever a resposta de uma mensagem. Só existe aqui.
    Responder = 18,
    /// Os alarmes marcados. Só existe aqui.
    Alarmes = 19,
    /// Um QR code. Só existe aqui.
    Qr = 20,
    /// O ar-condicionado. Só existe aqui.
    Ar = 21,
    /// O conversor de arquivos. Só existe aqui.
    Converter = 22,
    /// Fechar o que travou. Só existe aqui.
    Socorro = 23,
    /// Quem está usando um arquivo. Só existe aqui.
    Quem = 24,
    /// Mandar para o celular e receber dele. Só existe aqui.
    Celular = 25,
    /// A taxa dos monitores e como estão ligados. Só existe aqui.
    Telas = 26,
    /// Desligar mais tarde e não deixar dormir. Só existe aqui.
    Energia = 27,
    /// Os celulares pareados. Só existe aqui.
    Aparelhos = 28,
}
/// A janela e o processo do Ilha.exe que nos abriu.
static PRINCIPAL: (AtomicIsize, AtomicU32) = (AtomicIsize::new(0), AtomicU32::new(0));

pub fn apresentar(janela: isize, processo: u32) {
    PRINCIPAL.0.store(janela, Relaxed);
    PRINCIPAL.1.store(processo, Relaxed);
}
/// O Ilha.exe saiu da memória porque não tinha mais nada para fazer; nós continuamos.
pub fn despedir() {
    apresentar(0, 0);
}
pub fn processo_principal() -> u32 {
    PRINCIPAL.1.load(Relaxed)
}
/// Os painéis são nossos e abrem na hora; o resto é com o Ilha.exe.
pub fn pedir(c: Comando) {
    if matches!(c, Comando::Iniciar | Comando::Pesquisar) {
        crate::evento::enviar(crate::evento::Evento::Iniciar);
    } else if crate::paineis::tem(c) {
        crate::evento::enviar(crate::evento::Evento::Painel(c));
    } else {
        pedir_de_fora(c);
    }
}
/// Pede ao Ilha.exe que já está aberto, que responde na hora; se não der, abre outro.
pub fn pedir_de_fora(c: Comando) {
    if matches!(
        c,
        Comando::Telas
            | Comando::Energia
            | Comando::Aparelhos
            | Comando::Rapido
            | Comando::Responder
            | Comando::Alarmes
            | Comando::Qr
            | Comando::Ar
            | Comando::Converter
            | Comando::Socorro
            | Comando::Quem
            | Comando::Celular
    ) {
        return;
    }
    let janela = HWND(PRINCIPAL.0.load(Relaxed) as _);
    unsafe {
        if IsWindow(Some(janela)).as_bool() {
            let _ = AllowSetForegroundWindow(processo_principal());
            let aviso = RegisterWindowMessageW(w!("Ilha.Comando"));
            if PostMessageW(Some(janela), aviso, WPARAM(c as usize), LPARAM(0)).is_ok() {
                return;
            }
        }
    }
    match c {
        Comando::Mixer => abrir_avulsa("--mixer"),
        Comando::Otimizar => abrir_ilha("--otimizar", true),
        Comando::Jogos => abrir_avulsa("--jogos"),
        Comando::Central => abrir_ilha("--config", false),
        Comando::CentralIlha => abrir_ilha("--config ilha", false),
        Comando::CentralWidgets => abrir_ilha("--config widgets", false),
        Comando::Iniciar | Comando::Pesquisar => crate::janelas::tecla_windows(),
        Comando::ModoEscuro => abrir_ilha("--modo", false),
        Comando::Tarefas => abrir_avulsa("--balao tarefas"),
        Comando::Notas => abrir_avulsa("--balao notas"),
        Comando::Calendario => abrir_avulsa("--balao calendario"),
        Comando::TempoDeTela => abrir_avulsa("--balao tempo"),
        Comando::Downloads => abrir_avulsa("--balao downloads"),
        Comando::Capturas => abrir_avulsa("--balao capturas"),
        Comando::Clima => abrir_avulsa("--balao clima"),
        Comando::Rapido
        | Comando::Responder
        | Comando::Alarmes
        | Comando::Qr
        | Comando::Ar
        | Comando::Converter
        | Comando::Socorro
        | Comando::Quem
        | Comando::Celular
        | Comando::Telas
        | Comando::Energia
        | Comando::Aparelhos => {}
    }
}
/// Fecha o programa devolvendo ao Windows o espaço das barras e a barra de tarefas.
pub fn sair(codigo: i32) -> ! {
    crate::reserva::devolver_tudo();
    crate::microfone::devolver();
    crate::uso::gravar();
    esperar_aberturas();
    std::process::exit(codigo)
}

/// Só se o nosso painel não abrir: o do Ilha.exe, sem o Ilha.exe ficar na memória, e fecham ao clicar fora.
/// O clique no botão que os abriu também os fecha: se acabou de fechar, não abre de novo.
fn abrir_avulsa(argumentos: &'static str) {
    ao_lado(move || abrir_avulsa_ja(argumentos));
}
fn abrir_avulsa_ja(argumentos: &'static str) {
    static ULTIMA: Mutex<Option<(&'static str, isize)>> = Mutex::new(None);
    let mut ultima = ULTIMA.lock().unwrap_or_else(|x| x.into_inner());
    unsafe {
        if let Some((qual, h)) = ultima.take() {
            let processo = HANDLE(h as _);
            let aberta = WaitForSingleObject(processo, 0) == WAIT_TIMEOUT;
            let agora_mesmo = !aberta && fechou_ha(processo).is_some_and(|ms| ms < 500);
            if qual == argumentos && aberta {
                *ultima = Some((qual, h)); // ainda abrindo, ou já se fechando com este clique
                return;
            }
            let _ = CloseHandle(processo);
            if qual == argumentos && agora_mesmo {
                return;
            }
        }
        let Ok(eu) = std::env::current_exe() else { return };
        let mut linha: Vec<u16> = format!("\"{}\" {argumentos}", eu.with_file_name("Ilha.exe").display())
            .encode_utf16()
            .chain([0])
            .collect();
        let inicio = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut p = PROCESS_INFORMATION::default();
        let r = CreateProcessW(
            None,
            Some(PWSTR(linha.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            None,
            &inicio,
            &mut p,
        );
        match r {
            Ok(()) => {
                let _ = AllowSetForegroundWindow(p.dwProcessId);
                let _ = CloseHandle(p.hThread);
                *ultima = Some((argumentos, p.hProcess.0 as isize));
            }
            Err(e) => anotar(&format!("não abri o painel {argumentos}: {e}")),
        }
    }
}
/// Há quantos milissegundos o processo terminou.
unsafe fn fechou_ha(processo: HANDLE) -> Option<u64> {
    let (mut a, mut fim, mut b, mut c) = Default::default();
    GetProcessTimes(processo, &mut a, &mut fim, &mut b, &mut c).ok()?;
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some(n(GetSystemTimeAsFileTime()).saturating_sub(n(fim)) / 10_000)
}

/// Segundos de processador que já usamos, e há quantos segundos estamos abertos.
fn processador() -> Option<(f64, f64)> {
    let (mut abriu, mut a, mut nucleo, mut usuario) = Default::default();
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut abriu, &mut a, &mut nucleo, &mut usuario) }.ok()?;
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    Some((n(nucleo) + n(usuario), n(unsafe { GetSystemTimeAsFileTime() }) - n(abriu)))
}
/// O que já foi usado e solto o Windows deixa reservado para nós, caso precise de novo. Aqui ele recebe de volta.
pub fn enxugar() {
    #[repr(C)]
    struct Pedido {
        versao: u32,
        opcoes: u32,
    }
    let p = Pedido { versao: 1, opcoes: 0 };
    let _ = unsafe { HeapSetInformation(None, HeapOptimizeResources, Some(&p as *const _ as _), size_of::<Pedido>()) };
    let mut areas = [HANDLE::default(); 64];
    let n = unsafe { GetProcessHeaps(&mut areas) } as usize;
    for a in &areas[..n.min(areas.len())] {
        unsafe { HeapCompact(*a, HEAP_FLAGS(0)) };
    }
}
/// Quanto o Windows reservou para nós, em MB.
pub fn reservado() -> f32 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let tamanho = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let r = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, tamanho) };
    r.map_or(0.0, |_| m.PrivateUsage as f32 / 1048576.0)
}
/// Quanto disso está em uso nas áreas de memória comuns, e quanto elas ocupam, em MB. O resto é das bibliotecas do
/// Windows e dos desenhos.
fn nas_areas() -> (f32, f32) {
    let mut areas = [HANDLE::default(); 64];
    let n = unsafe { GetProcessHeaps(&mut areas) } as usize;
    let (mut uso, mut soma) = (0, 0);
    for a in &areas[..n.min(areas.len())] {
        let mut s = HEAP_SUMMARY {
            cb: size_of::<HEAP_SUMMARY>() as u32,
            ..Default::default()
        };
        if unsafe { HeapSummary(*a, 0, &mut s) }.as_bool() {
            uso += s.cbAllocated;
            soma += s.cbCommitted;
        }
    }
    (uso as f32 / 1048576.0, soma as f32 / 1048576.0)
}
/// Anota quando a memória sobe, e o que acabou de acontecer.
#[derive(Default)]
pub struct Subidas {
    ultima: f32,
    vezes: u8,
    recentes: std::collections::VecDeque<String>,
}
impl Subidas {
    /// Devolve se subiu.
    pub fn conferir(&mut self, nome: String) -> bool {
        if nome.is_empty() {
            return false;
        }
        if self.recentes.back() != Some(&nome) {
            self.recentes.push_back(nome);
            if self.recentes.len() > 6 {
                self.recentes.pop_front();
            }
        }
        let agora = reservado();
        if self.ultima == 0.0 || agora < self.ultima {
            self.ultima = agora; // desceu: a próxima subida conta daqui
        } else if agora >= self.ultima + 3.0 {
            self.vezes = self.vezes.saturating_add(1);
            if self.vezes > 80 {
                self.ultima = agora;
                return true;
            }
            let r = self.recentes.iter().map(String::as_str).collect::<Vec<_>>().join(" > ");
            anotar(&format!(
                "memória subiu de {:.0} para {agora:.0} MB ({:.0} nas áreas comuns): {r}",
                self.ultima,
                nas_areas().1
            ));
            self.ultima = agora;
            return true;
        }
        false
    }
}
/// Quanto está na memória do PC agora e é só nosso: o número que o Gerenciador de Tarefas mostra.
fn no_gerenciador() -> Option<f32> {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let tamanho = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, tamanho).ok()? };
    Some(m.PrivateWorkingSetSize as f32 / 1048576.0)
}
/// Depois de enxugar, o que sobrou é o piso. Quando ele sobe, anota o que entrou no processo desde a última vez: é o que
/// diz de quem é a memória que não volta.
pub fn anotar_piso() {
    static ANTES: Mutex<(f32, Vec<String>, u8)> = Mutex::new((0.0, vec![], 0));
    let mut a = ANTES.lock().unwrap_or_else(|x| x.into_inner());
    let agora = reservado();
    if a.0 > 0.0 && agora < a.0 + 1.5 || a.2 >= 20 {
        return;
    }
    let todas = bibliotecas();
    let novas: Vec<&str> = todas.iter().filter(|b| !a.1.contains(b)).filter_map(|b| b.rsplit('\\').next()).collect();
    if a.0 > 0.0 {
        anotar(&format!(
            "piso subiu de {:.0} para {agora:.0} MB; entraram {} bibliotecas: {}",
            a.0,
            novas.len(),
            novas.join(", ")
        ));
        anotar(&mapa());
    }
    *a = (agora, todas, a.2 + 1);
}
/// O arquivo de cada biblioteca que está no processo.
fn bibliotecas() -> Vec<String> {
    unsafe {
        let (eu, mut lista, mut usados) = (GetCurrentProcess(), [HMODULE::default(); 512], 0u32);
        if !K32EnumProcessModules(eu, lista.as_mut_ptr(), size_of_val(&lista) as u32, &mut usados).as_bool() {
            return vec![];
        }
        let nome = |m: &HMODULE| {
            let mut nome = [0u16; 512];
            let n = GetModuleFileNameExW(Some(eu), Some(*m), &mut nome) as usize;
            String::from_utf16_lossy(&nome[..n])
        };
        let total = usados as usize / size_of::<HMODULE>();
        lista[..total.min(lista.len())].iter().map(nome).filter(|n| !n.is_empty()).collect()
    }
}
/// De que é feita a memória reservada, em MB: as áreas comuns, os dados de cada biblioteca do Windows, e o resto (os
/// desenhos e o que as bibliotecas pedem por fora), com os maiores pedaços dele.
fn mapa() -> String {
    let mut areas = [HANDLE::default(); 64];
    let n = unsafe { GetProcessHeaps(&mut areas) } as usize;
    let (mut bibliotecas, mut avulsa) = (0usize, 0usize);
    let mut pedacos: std::collections::HashMap<usize, usize> = Default::default();
    let mut em = 0usize;
    let mut m = MEMORY_BASIC_INFORMATION::default();
    while unsafe { VirtualQuery(Some(em as _), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0 {
        let gravavel = (m.Protect & (PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)).0 != 0;
        if m.State == MEM_COMMIT && m.Type == MEM_IMAGE && gravavel {
            bibliotecas += m.RegionSize;
        } else if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE {
            avulsa += m.RegionSize;
            *pedacos.entry(m.AllocationBase as usize).or_default() += m.RegionSize;
        }
        em = m.BaseAddress as usize + m.RegionSize;
    }
    let mb = |b: usize| b as f32 / 1048576.0;
    let mut maiores: Vec<usize> = pedacos.into_values().filter(|t| *t >= 512 * 1024).collect();
    maiores.sort_by_key(|t| std::cmp::Reverse(*t));
    let maiores: Vec<String> = maiores.iter().take(8).map(|t| format!("{:.1}", mb(*t))).collect();
    format!(
        "mapa: {n} áreas comuns com {:.1} MB; bibliotecas {:.1}; toda a avulsa {:.1} (maiores: {})",
        nas_areas().1,
        mb(bibliotecas),
        mb(avulsa),
        maiores.join(", ")
    )
}
/// Programas como gravadores e mouses carregam pedaços deles dentro de todos os outros, e a memória conta como nossa.
/// Anota quem está aqui, quando muda.
fn anotar_de_fora() {
    static ANTES: Mutex<Vec<String>> = Mutex::new(vec![]);
    {
        let todas = bibliotecas();
        let total = todas.len();
        let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
        let nosso = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
        let e_de_fora = |n: &String| !n.to_lowercase().starts_with(&windows) && n.to_lowercase() != nosso;
        let mut de_fora: Vec<String> = todas.into_iter().filter(e_de_fora).collect();
        de_fora.sort();
        let mut antes = ANTES.lock().unwrap_or_else(|x| x.into_inner());
        if *antes != de_fora {
            anotar(&format!("de outros programas dentro da ilha ({total} módulos ao todo): {de_fora:?}"));
            *antes = de_fora;
        }
    }
}
/// Escreve no registro.log quanto estamos gastando de processador e de memória, e o Ilha.exe também se estiver aberto.
/// Logo depois de abrir e a cada meia hora: é o que diz se uma versão ficou mais leve ou mais pesada que a outra.
pub fn anotar_gasto() {
    static ANTES: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
    unsafe fn de(p: HANDLE) -> Option<f32> {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let tamanho = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(p, &mut m as *mut _ as _, tamanho).ok()?;
        Some(m.PrivateUsage as f32 / 1048576.0)
    }
    unsafe {
        let antes_de_enxugar = de(GetCurrentProcess()).unwrap_or(0.0);
        enxugar();
        let nossa = de(GetCurrentProcess()).unwrap_or(0.0);
        let visivel = no_gerenciador().map_or(String::new(), |m| {
            let (uso, ocupa) = nas_areas();
            format!(", {m:.0} MB no Gerenciador, {ocupa:.0} nas áreas comuns ({uso:.0} em uso)")
        });
        let dele = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, processo_principal()).ok().and_then(|p| {
            let m = de(p);
            let _ = CloseHandle(p);
            m
        });
        let dele = dele.map_or("fechado".into(), |m| format!("{m:.0} MB"));
        let mut antes = ANTES.lock().unwrap_or_else(|x| x.into_inner());
        let gasto = processador().map_or(String::new(), |(uso, total)| {
            let (u, t) = (uso - antes.0, (total - antes.1).max(1.0));
            *antes = (uso, total);
            format!("; processador: {:.2}% de um núcleo nos últimos {:.0} min", u / t * 100.0, (t / 60.0).ceil())
        });
        anotar(&format!("memória: {nossa:.0} MB (eram {antes_de_enxugar:.0}){visivel}; Ilha.exe: {dele}{gasto}"));
        anotar(&mapa());
        anotar_de_fora();
        // O que só serviu para abrir pode sair da memória física
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// A Central numa página.
pub fn abrir_central(pagina: &str) {
    abrir_ilha(&format!("--config {pagina}"), false);
}

/// Abre o Ilha.exe inteiro de novo: alguma peça dele é necessária.
pub fn chamar_principal() {
    if processo_principal() != 0 {
        return;
    }
    abrir_ilha("", false);
}

/// Abre o Ilha.exe que está na mesma pasta (Central, mixer, otimizador...).
fn abrir_ilha(argumentos: &str, administrador: bool) {
    let Ok(eu) = std::env::current_exe() else { return };
    executar(&eu.with_file_name("Ilha.exe").to_string_lossy(), argumentos, administrador);
}
/// Um pouco mais de vez no processador para o jogo, sem sufocar o resto. Devolve se o Windows deixou.
pub fn priorizar(processo: u32, sim: bool) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, processo) else {
            return false; // jogos com proteção não deixam, e tudo bem
        };
        let normal = NORMAL_PRIORITY_CLASS;
        // Quem já escolheu a própria prioridade fica com ela
        let pode = !sim || GetPriorityClass(p) == normal.0;
        let r = pode && SetPriorityClass(p, if sim { ABOVE_NORMAL_PRIORITY_CLASS } else { normal }).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn executar(programa: &str, argumentos: &str, administrador: bool) {
    let verbo = if administrador { w!("runas") } else { w!("open") };
    abrir(programa, argumentos, verbo, SW_SHOWNORMAL);
}
/// Sem a janela preta piscando.
pub fn executar_escondido(programa: &str, argumentos: &str) {
    abrir(programa, argumentos, w!("open"), SW_HIDE);
}
pub fn executar_como_administrador_escondido(programa: &str, argumentos: &str) {
    abrir(programa, argumentos, w!("runas"), SW_HIDE);
}
/// Abre arquivos com um programa, como soltar em cima do ícone dele.
pub fn abrir_com(programa: String, argumentos: String, arquivos: Vec<String>) {
    let da_loja = programa.to_lowercase().strip_prefix(r"shell:appsfolder\").map(|r| programa.len() - r.len());
    ao_lado(move || {
        let Some(inicio) = da_loja else {
            let nomes = arquivos.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(" ");
            return iniciar_programa(&programa, format!("{argumentos} {nomes}").trim(), h!("open"), SW_SHOWNORMAL);
        };
        let r = unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let r = com_app_da_loja(&programa[inicio..], &arquivos);
            if com {
                CoUninitialize();
            }
            r
        };
        if let Err(e) = r {
            anotar(&format!("abrir com um app da Loja: {e}"));
        }
    });
}
unsafe fn com_app_da_loja(app: &str, arquivos: &[String]) -> Result<()> {
    let gerente: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
    let _ = CoAllowSetForegroundWindow(&gerente, None);
    for a in arquivos {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(a.as_str()), None)?;
        let lista: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
        gerente.ActivateForFile(&HSTRING::from(app), &lista, h!("open"))?;
    }
    Ok(())
}
/// Quantos programas ainda estão sendo abertos.
static ABRINDO: AtomicU32 = AtomicU32::new(0);

/// Numa thread só dele: o antivírus pode segurar um programa grande por segundos antes de deixar abrir.
fn ao_lado(f: impl FnOnce() + Send + 'static) {
    ABRINDO.fetch_add(1, SeqCst);
    std::thread::spawn(move || {
        f();
        ABRINDO.fetch_sub(1, SeqCst);
    });
}
fn abrir(programa: &str, argumentos: &str, verbo: PCWSTR, jeito: SHOW_WINDOW_CMD) {
    let (programa, argumentos) = (programa.to_string(), argumentos.to_string());
    let verbo = unsafe { HSTRING::from_wide(verbo.as_wide()) };
    ao_lado(move || {
        let baixo = programa.to_lowercase();
        if let Some(secao) = argumentos.strip_prefix("--config").filter(|_| baixo.ends_with(r"\ilha.exe")) {
            return abrir_a_central(&programa, &argumentos, secao.trim());
        }
        // Uma pasta é com o Explorador. Aberta por aqui, traria para dentro da ilha os complementos dele, como o do OneDrive.
        let caminho = std::path::Path::new(&programa);
        let do_shell = baixo.starts_with("shell:") && !baixo.starts_with(r"shell:appsfolder\");
        if argumentos.is_empty() && (do_shell || caminho.is_absolute() && caminho.is_dir()) {
            return iniciar_programa("explorer.exe", &format!("\"{programa}\""), &verbo, jeito);
        }
        iniciar_programa(&programa, &argumentos, &verbo, jeito);
    });
}
/// Espera os programas que ainda estão sendo abertos: se a ilha fechasse antes, eles ficariam pelo caminho.
pub fn esperar_aberturas() {
    for _ in 0..60 {
        if ABRINDO.load(SeqCst) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
fn iniciar_programa(programa: &str, argumentos: &str, verbo: &HSTRING, jeito: SHOW_WINDOW_CMD) {
    // Muitos jogos só acham os próprios arquivos se começam na pasta deles, como num duplo clique
    let caminho = std::path::Path::new(programa);
    let pasta = caminho.parent().filter(|_| caminho.is_absolute() && programa.to_lowercase().ends_with(".exe"));
    let pasta = pasta.map(|p| HSTRING::from(p.as_os_str()));
    let (programa, argumentos) = (HSTRING::from(programa), HSTRING::from(argumentos));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let mut p = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC, // a thread acaba logo depois
            lpVerb: PCWSTR(verbo.as_ptr()),
            lpFile: PCWSTR(programa.as_ptr()),
            lpParameters: PCWSTR(argumentos.as_ptr()),
            lpDirectory: pasta.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            nShow: jeito.0,
            ..Default::default()
        };
        let _ = ShellExecuteExW(&mut p);
        CoUninitialize();
    }
}
/// Uma vez, pouco depois de ligar: o Ilha.exe carrega o que a Central usa e sai. O antivírus examina os arquivos agora,
/// com o PC parado e na menor prioridade, e não quando a pessoa clica.
pub fn aquecer() {
    static FEITO: AtomicBool = AtomicBool::new(false);
    if FEITO.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let Ok(eu) = std::env::current_exe() else { return };
        let inicio = std::time::Instant::now();
        let mut linha: Vec<u16> = format!("\"{}\" --aquecer", eu.with_file_name("Ilha.exe").display())
            .encode_utf16()
            .chain([0])
            .collect();
        let como = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut p = PROCESS_INFORMATION::default();
        let r = CreateProcessW(
            None,
            Some(PWSTR(linha.as_mut_ptr())),
            None,
            None,
            false,
            IDLE_PRIORITY_CLASS,
            None,
            None,
            &como,
            &mut p,
        );
        if let Err(e) = r {
            return anotar(&format!("não preparei a Central: {e}"));
        }
        if WaitForSingleObject(p.hProcess, 90_000) == WAIT_TIMEOUT {
            let _ = TerminateProcess(p.hProcess, 1); // não é para ficar na memória
        }
        let _ = CloseHandle(p.hThread);
        let _ = CloseHandle(p.hProcess);
        anotar(&format!("Central preparada em {} ms", inicio.elapsed().as_millis()));
    });
}
/// Uma Central só: se já está aberta, vem para a frente; se está abrindo, os outros cliques não abrem mais uma.
fn abrir_a_central(programa: &str, argumentos: &str, secao: &str) {
    static VEZ: AtomicBool = AtomicBool::new(false);
    if VEZ.swap(true, SeqCst) {
        return;
    }
    let achar = || {
        let nossa = |j: &crate::abertas::Janela| j.titulo == "Central de Personalização" && nucleo::dock::igual(&j.caminho, programa);
        crate::abertas::listar().into_iter().find(nossa).map(|j| j.h)
    };
    match achar() {
        Some(h) => {
            crate::abertas::ativar(h);
            if !secao.is_empty() {
                let letras: Vec<u16> = secao.encode_utf16().collect();
                let c = COPYDATASTRUCT {
                    dwData: 0x494C, // o número que a Central espera
                    cbData: (letras.len() * 2) as u32,
                    lpData: letras.as_ptr() as _,
                };
                let c = LPARAM(&c as *const _ as isize);
                unsafe { SendMessageTimeoutW(HWND(h as _), WM_COPYDATA, WPARAM(0), c, SMTO_ABORTIFHUNG, 1000, None) };
            }
        }
        None => {
            let inicio = std::time::Instant::now();
            iniciar_programa(programa, argumentos, &HSTRING::from("open"), SW_SHOWNORMAL);
            let aceito = inicio.elapsed().as_millis();
            while achar().is_none() && inicio.elapsed().as_secs() < 20 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            anotar(&format!("a Central abriu em {} ms ({aceito} ms até o Windows liberar)", inicio.elapsed().as_millis()));
        }
    }
    VEZ.store(false, SeqCst);
}
