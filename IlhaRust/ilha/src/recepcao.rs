//! Recebe os ícones que os programas põem perto do relógio, enquanto a barra do Windows está escondida.
//!
//! Os programas mandam o ícone para a primeira janela com o nome da barra do Windows. A nossa fica na frente, anota
//! e repassa tudo para a verdadeira: nada se perde, e quando a barra do Windows volta está com todos eles.
//! Roda numa thread só dela, porque quem manda fica esperando a resposta.
//! Enquanto o Explorador abre, a nossa não pode existir: ele também procura a barra pelo nome, pega a nossa no lugar da
//! dele e cai, e cai de novo cada vez que reabre.
use crate::evento::{enviar, Evento};
use crate::midia::Capa;
use crate::{programas, util};
use nucleo::dock::igual;
use nucleo::minimizados::{cargas, de_endereco, desenho_no_batteryhub, desenho_pelo_nome, ler, qual_icone, resposta, Clique, Pedido};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Icone {
    p: Pedido,
    imagem: isize,
    /// Muda a cada imagem nova.
    serie: u32,
    programa: String,
}
impl Icone {
    /// Qual dos ícones do programa é este.
    fn marca(&self) -> String {
        match self.p.guid {
            Some(g) => g.iter().map(|b| format!("{b:02x}")).collect(),
            None => self.p.id.to_string(),
        }
    }
}
/// Um ícone, pronto para mostrar.
#[derive(Clone)]
pub struct Minimizado {
    pub janela: isize,
    pub id: u32,
    pub mensagem: u32,
    pub versao: u32,
    pub nome: String,
    pub icone: isize,
    /// Nos que não mandaram a imagem: o programa, de onde ela sai.
    pub caminho: String,
    /// Não dá para falar com ele. Aberto de novo, ele mostra a janela que já tem.
    pub calado: bool,
    pub programa: String,
    pub marca: String,
    pub serie: u32,
    pub pid: u32,
}
impl Minimizado {
    /// O nome da imagem dele.
    pub fn chave(&self) -> String {
        if self.caminho.is_empty() {
            self.icone.to_string()
        } else {
            self.caminho.clone()
        }
    }
}
static LISTA: Mutex<Vec<Icone>> = Mutex::new(vec![]);
static SERIE: AtomicU32 = AtomicU32::new(1);
/// Os que estão no dock ou na ilha.
static OBSERVADOS: Mutex<Vec<String>> = Mutex::new(vec![]);
static JANELA: AtomicIsize = AtomicIsize::new(0);
/// A barra do Windows para quem repassamos.
static VERDADEIRA: AtomicIsize = AtomicIsize::new(0);
/// O painel está aberto: vale a pena avisar de cada mudança.
static ABERTO: AtomicBool = AtomicBool::new(false);

/// Verdadeiro quando é para acabar.
pub struct Recepcao(Arc<AtomicBool>);

pub fn barra_verdadeira() -> Option<HWND> {
    let mut antes = None;
    while let Ok(h) = unsafe { FindWindowExW(None, antes, w!("Shell_TrayWnd"), None) } {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid != unsafe { GetCurrentProcessId() } {
            return Some(h);
        }
        antes = Some(h);
    }
    None
}
fn existe(h: u32) -> bool {
    unsafe { IsWindow(Some(HWND(h as i32 as isize as _))) }.as_bool()
}
fn largar(i: &Icone) {
    if i.imagem != 0 {
        let _ = unsafe { DestroyIcon(HICON(i.imagem as _)) };
    }
}
/// Anota o pedido. Devolve se ele é de pôr ou mudar um ícone que ficou com a gente.
fn anotar(p: Pedido) -> bool {
    let mut l = LISTA.lock().unwrap_or_else(|x| x.into_inner());
    l.retain(|i| {
        let vive = existe(i.p.janela); // quem travou ou foi encerrado não tira o próprio ícone
        if !vive {
            largar(i);
        }
        vive
    });
    let achado = l.iter().position(|i| match (&i.p.guid, &p.guid) {
        (Some(a), Some(b)) => a == b,
        _ => (i.p.janela, i.p.id) == (p.janela, p.id),
    });
    let quem;
    let ficou = match (p.acao, achado) {
        (2, Some(i)) => {
            let i = l.remove(i);
            largar(&i);
            quem = i.programa;
            false
        }
        (4, Some(i)) => {
            l[i].p.versao = p.versao;
            return true;
        }
        (0 | 1, _) => {
            // O original é do programa e pode sumir assim que ele receber a resposta
            let imagem = p.icone.filter(|i| *i != 0).and_then(|i| unsafe { CopyIcon(HICON(i as i32 as isize as _)) }.ok());
            let imagem = imagem.map_or(0, |i| i.0 as isize);
            match achado {
                Some(i) => {
                    let i = &mut l[i];
                    if imagem != 0 {
                        largar(i);
                        i.imagem = imagem;
                        i.serie = SERIE.fetch_add(1, SeqCst);
                    }
                    i.p.mensagem = p.mensagem.or(i.p.mensagem);
                    i.p.dica = p.dica.or(i.p.dica.take());
                    i.p.escondido = p.escondido.or(i.p.escondido);
                    (i.p.janela, i.p.id) = (p.janela, p.id);
                }
                None => l.push(Icone {
                    imagem,
                    serie: SERIE.fetch_add(1, SeqCst),
                    programa: caminho_de(p.janela as i32 as isize),
                    p: Pedido { versao: 0, ..p },
                }),
            }
            quem = achado.map_or(l.last(), |i| l.get(i)).map(|i| i.programa.clone()).unwrap_or_default();
            true
        }
        _ => return false,
    };
    drop(l);
    let observado = || {
        let o = OBSERVADOS.lock().unwrap_or_else(|x| x.into_inner());
        o.iter().filter_map(|o| de_endereco(o)).any(|o| igual(o.0, &quem))
    };
    if ABERTO.load(SeqCst) || observado() {
        enviar(Evento::Minimizados);
    }
    ficou
}

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COPYDATA => {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            let mut nosso = false;
            if c.dwData == 1 && !c.lpData.is_null() {
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                nosso = ler(bytes).is_some_and(anotar);
            }
            // Um Explorador travado não pode travar os programas junto
            let mut r = 0usize;
            if let Some(v) = barra_verdadeira() {
                SendMessageTimeoutW(v, m, w, l, SMTO_ABORTIFHUNG, 3000, Some(&mut r));
            }
            LRESULT(if nosso { 1 } else { r as isize })
        }
        // O resto que alguém pergunte à barra também é com a verdadeira
        WM_USER..WM_APP | 0xC000..=0xFFFF => {
            let mut r = 0usize;
            if let Some(v) = barra_verdadeira() {
                SendMessageTimeoutW(v, m, w, l, SMTO_ABORTIFHUNG, 1000, Some(&mut r));
            }
            LRESULT(r as isize)
        }
        WM_TIMER => {
            // O Explorador reiniciou: sai da frente até ele terminar de abrir
            if barra_verdadeira().map_or(0, |b| b.0 as isize) != VERDADEIRA.load(SeqCst) {
                let _ = DestroyWindow(h);
                return LRESULT(0);
            }
            // Se a verdadeira passou para a frente, os pedidos iriam direto para ela
            if FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|f| f != h) {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = JANELA.compare_exchange(h.0 as isize, 0, SeqCst, SeqCst); // pode já haver outra
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
impl Recepcao {
    pub fn nova() -> Recepcao {
        let parar = Arc::new(AtomicBool::new(false));
        let p = parar.clone();
        std::thread::spawn(move || {
            let (mut paciencia, mut antes) = (Duration::from_secs(8), None);
            while let Some(b) = esperar(&p, &mut paciencia, &mut antes) {
                VERDADEIRA.store(b.0 as isize, SeqCst);
                let r = unsafe { rodar(&p) };
                if let Err(e) = r {
                    return crate::util::anotar(&format!("ícones dos programas: {e}"));
                }
            }
        });
        Recepcao(parar)
    }
}
/// Há quanto tempo o programa desta janela abriu.
fn idade(h: HWND) -> Option<Duration> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let (mut nasceu, mut x, mut y, mut z) = Default::default();
        GetProcessTimes(*p, &mut nasceu, &mut x, &mut y, &mut z).ok()?;
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        Some(Duration::from_nanos(n(GetSystemTimeAsFileTime()).saturating_sub(n(nasceu)) * 100))
    }
}
/// Espera o Explorador terminar de abrir e devolve a barra dele. Nada, se é para parar.
/// Se o de antes durou pouco, deve ter caído porque ainda não tinha terminado: espera o dobro.
fn esperar(parar: &AtomicBool, paciencia: &mut Duration, antes: &mut Option<(isize, Instant)>) -> Option<HWND> {
    while !parar.load(SeqCst) {
        if let Some(b) = barra_verdadeira() {
            if antes.is_none_or(|a| a.0 != b.0 as isize) {
                if let Some((_, desde)) = antes.replace((b.0 as isize, Instant::now())) {
                    let caiu = desde.elapsed() < Duration::from_secs(60);
                    *paciencia = if caiu {
                        (*paciencia * 2).min(Duration::from_secs(60))
                    } else {
                        Duration::from_secs(8)
                    };
                }
            }
            let responde = || unsafe { SendMessageTimeoutW(b, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) }.0 != 0;
            if idade(b).is_none_or(|i| i >= *paciencia) && responde() {
                return Some(b);
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    None
}
unsafe fn rodar(parar: &AtomicBool) -> Result<()> {
    let instancia = GetModuleHandleW(None)?;
    let classe = w!("Shell_TrayWnd");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(janela),
        hInstance: instancia.into(),
        lpszClassName: classe,
        ..Default::default()
    });
    // Nunca aparece: fica escondida e, mesmo que alguém a mostre, não tem o que desenhar
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
    let h = CreateWindowExW(ex, classe, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None)?;
    JANELA.store(h.0 as isize, SeqCst);
    if parar.load(SeqCst) {
        return DestroyWindow(h); // quem mandou parar pode não ter visto a janela
    }
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 1, 1, SWP_NOACTIVATE);
    SetCoalescableTimer(Some(h), 1, 1500, None, 500);
    crate::avisos::receber(instancia.into(), h);
    // Pede que todos mandem o ícone de novo, como quando o Explorador reinicia
    let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        DispatchMessageW(&m);
    }
    Ok(())
}
impl Drop for Recepcao {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
        // Sem esperar: ela pode estar repassando algo para a barra
        let h = JANELA.load(SeqCst);
        if h != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        LISTA.lock().unwrap_or_else(|x| x.into_inner()).drain(..).for_each(|i| largar(&i));
    }
}

pub fn acompanhar(sim: bool) {
    ABERTO.store(sim, SeqCst);
}
/// Os que estão à mostra agora.
pub fn listar() -> Vec<Minimizado> {
    let l = LISTA.lock().unwrap_or_else(|x| x.into_inner());
    let um = |i: &Icone| {
        let janela = i.p.janela as i32 as isize;
        let calado = i.p.mensagem.is_none();
        let caminho = if calado || i.imagem == 0 { i.programa.clone() } else { String::new() };
        let mut nome = i.p.dica.clone().unwrap_or_default().lines().collect::<Vec<_>>().join(" ");
        if nome.trim().is_empty() {
            nome = programas::nome_do_arquivo(&i.programa);
        }
        // Um pedaço da própria barra do Windows, com que não dá para fazer nada
        let inutil = calado && caminho.to_lowercase().ends_with(r"\explorer.exe") || calado && caminho.is_empty();
        (!inutil).then_some(Minimizado {
            janela,
            id: i.p.id,
            mensagem: i.p.mensagem.unwrap_or(0),
            versao: i.p.versao,
            nome,
            icone: i.imagem,
            caminho,
            calado,
            programa: i.programa.clone(),
            marca: i.marca(),
            serie: i.serie,
            pid: processo_de(janela),
        })
    };
    l.iter().filter(|i| i.p.escondido != Some(true) && existe(i.p.janela)).filter_map(um).collect()
}
/// Os programas que estão no dock ou na ilha: só as mudanças deles são avisadas.
pub fn observar(enderecos: &[String]) {
    let programas = enderecos.iter().filter(|e| de_endereco(e).is_some()).cloned().collect();
    *OBSERVADOS.lock().unwrap_or_else(|x| x.into_inner()) = programas;
}
/// O ícone de um endereço guardado na configuração.
pub fn procurar(endereco: &str) -> Option<Minimizado> {
    let (programa, marca) = de_endereco(endereco)?;
    let mut l: Vec<Minimizado> = listar().into_iter().filter(|m| igual(&m.programa, programa)).collect();
    let o = OBSERVADOS.lock().unwrap_or_else(|x| x.into_inner()).clone();
    let escolhidas: Vec<&str> = o.iter().filter_map(|o| de_endereco(o)).filter(|o| igual(o.0, programa)).map(|o| o.1).collect();
    let i = qual_icone(marca, &l.iter().map(|m| m.marca.as_str()).collect::<Vec<_>>(), &escolhidas)?;
    Some(l.swap_remove(i))
}
/// Destes endereços, os que não têm o que mostrar: o aparelho está desligado, ou o programa está fechado e outro
/// endereço dele já diz isso.
pub fn sumidos(enderecos: &[String]) -> Vec<String> {
    let abertos = listar();
    let mut fechados: Vec<&str> = vec![];
    let mut l = vec![];
    for e in enderecos {
        let Some((programa, _)) = de_endereco(e) else { continue };
        if procurar(e).is_some() {
            continue;
        }
        if abertos.iter().any(|m| igual(&m.programa, programa)) || fechados.iter().any(|f| igual(f, programa)) {
            l.push(e.clone());
        } else {
            fechados.push(programa);
        }
    }
    l
}
/// Mouse, fone, teclado...: o desenho do aparelho de que o ícone fala.
pub fn aparelho(m: &Minimizado) -> Option<char> {
    static VISTOS: Mutex<Vec<(String, char)>> = Mutex::new(vec![]);
    let cargas = cargas(&m.nome);
    if cargas.len() != 1 {
        return None;
    }
    let quem = format!("{}|{}", m.programa, m.marca);
    let mut vistos = VISTOS.lock().unwrap_or_else(|x| x.into_inner());
    if let Some(v) = vistos.iter().find(|v| v.0 == quem) {
        return Some(v.1);
    }
    let certo = || {
        if !m.programa.to_lowercase().ends_with(r"\batteryhub.exe") {
            return None;
        }
        let onde = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WirelessBattery\status.json");
        desenho_no_batteryhub(&std::fs::read_to_string(onde).ok()?, &m.marca)
    };
    let certo = certo();
    if let Some(d) = certo {
        util::anotar(&format!("aparelho reconhecido: {} (U+{:X})", cargas[0].nome, d as u32));
        vistos.push((quem, d));
    }
    // Pelo nome é só um palpite: não guarda, porque o arquivo pode chegar depois
    certo.or_else(|| desenho_pelo_nome(&cargas[0].nome))
}
/// Como o clique no ícone: abre a janela do programa. Se nada aparece, manda o segundo clique, que alguns pedem.
pub fn abrir(m: Minimizado, ponto: (i32, i32)) {
    if m.calado {
        return util::executar(&m.caminho, "", false);
    }
    let mundo = || (crate::abertas::da_frente(), crate::abertas::visiveis());
    let antes = mundo();
    clicar(&m, Clique::Esquerdo, ponto);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(420));
        if mundo() == antes {
            clicar(&m, Clique::Duplo, ponto);
        }
    });
}
/// O menu do próprio programa. `dona`: uma janela nossa, que passa a vez para ele: sem isso o menu não fecha sozinho.
pub fn menu_dele(m: &Minimizado, dona: HWND, ponto: (i32, i32)) {
    let _ = unsafe { SetForegroundWindow(dona) };
    clicar(m, Clique::Direito, ponto);
}
/// Dá para fechar? O Explorador e a própria ilha, não.
pub fn da_para_encerrar(m: &Minimizado) -> bool {
    let nome = programas::sem_extensao(&m.programa).to_lowercase();
    m.pid != 0 && m.pid != std::process::id() && m.pid != util::processo_principal() && nome != "explorer"
}
/// Fecha o programa de vez. Primeiro pede com jeito; se ele ficou só no ícone, encerra.
pub fn encerrar(m: &Minimizado) {
    if !da_para_encerrar(m) {
        return;
    }
    let pid = m.pid;
    std::thread::spawn(move || {
        let Some(caminho) = programas::caminho(pid) else { return };
        let dele = |p: u32| p == pid || programas::caminho(p).is_some_and(|c| igual(&c, &caminho));
        let janelas = || crate::abertas::listar().into_iter().filter(|j| dele(processo_de(j.h))).collect::<Vec<_>>();
        let abertas = janelas();
        for j in &abertas {
            let _ = unsafe { PostMessageW(Some(HWND(j.h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        if !abertas.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(2000));
            if !janelas().is_empty() {
                return; // está perguntando alguma coisa, como se é para salvar
            }
        }
        // Os do Windows dividem o mesmo arquivo com outras tarefas: só este processo
        let do_windows = std::env::var("SystemRoot").is_ok_and(|w| caminho.to_lowercase().starts_with(&(w.to_lowercase() + "\\")));
        let alvos: Vec<u32> = processos()
            .into_iter()
            .filter(|(p, c)| *p == pid || !do_windows && igual(c, &caminho))
            .map(|p| p.0)
            .collect();
        programas::encerrar(&alvos);
        std::thread::sleep(std::time::Duration::from_millis(400));
        enviar(Evento::Minimizados);
    });
}
fn processos() -> Vec<(u32, String)> {
    let mut pids = vec![0u32; 4096];
    let mut n = 0;
    if unsafe { EnumProcesses(pids.as_mut_ptr(), size_of_val(&pids[..]) as u32, &mut n) }.is_err() {
        return vec![];
    }
    pids.truncate(n as usize / 4);
    pids.into_iter().filter_map(|p| Some((p, programas::caminho(p)?))).collect()
}
/// O programa dono de uma janela, pelo endereço quando é da Loja.
fn caminho_de(janela: isize) -> String {
    let pid = processo_de(janela);
    endereco(pid, programas::caminho(pid).unwrap_or_default())
}
fn endereco(pid: u32, caminho: String) -> String {
    let da_loja = caminho.to_lowercase().contains(r"\windowsapps\");
    da_loja.then(|| crate::abertas::endereco_do_processo(pid)).flatten().unwrap_or(caminho)
}
fn processo_de(h: isize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut pid)) };
    pid
}
/// Alguns programas só mandam o ícone uma vez, quando abrem, e não repetem quando se pede. O Windows guarda quem já
/// teve um ícone ali: os que estão rodando sem janela nenhuma também são minimizados.
/// Olha todos os processos, então é para outra thread.
pub fn procurar_os_calados() -> Vec<Minimizado> {
    const ONDE: &str = r"Control Panel\NotifyIconSettings";
    let mut conhecidos: Vec<String> = vec![];
    for sub in crate::vigias::subchaves(ONDE) {
        if let Some(c) = util::ler_texto(&format!(r"{ONDE}\{sub}"), "ExecutablePath").map(|c| por_extenso(&c)) {
            if !conhecidos.iter().any(|x| igual(x, &c)) {
                conhecidos.push(c);
            }
        }
    }
    let rodando = processos();
    // Quem já falou com a barra (mesmo que para se esconder), ou tem janela aberta e está no dock, não se repete
    let donos: Vec<isize> = {
        let l = LISTA.lock().unwrap_or_else(|x| x.into_inner());
        l.iter().map(|i| i.p.janela as i32 as isize).collect()
    };
    let mandaram: Vec<String> = donos.into_iter().filter_map(|h| programas::caminho(processo_de(h))).collect();
    let abertas: Vec<String> = crate::abertas::processos();
    let de_fora = |c: &str| {
        let nome = programas::sem_extensao(c).to_lowercase();
        matches!(nome.as_str(), "explorer" | "ilha" | "ilhanativa" | "rundll32" | "")
    };
    conhecidos
        .into_iter()
        .filter(|c| !de_fora(c) && !mandaram.iter().chain(&abertas).any(|a| igual(a, c)))
        .filter_map(|c| {
            let pid = rodando.iter().find(|r| igual(&r.1, &c))?.0;
            // A segurança do Windows não abre pelo programa que põe o ícone
            let caminho = if c.to_lowercase().ends_with(r"\securityhealthsystray.exe") {
                "windowsdefender:".into()
            } else {
                endereco(pid, c.clone())
            };
            let nome = programas::nome_do_arquivo(if caminho.starts_with("shell:") { &caminho } else { &c });
            Some(Minimizado {
                programa: caminho.clone(),
                marca: String::new(),
                serie: 0,
                pid,
                janela: 0,
                id: 0,
                mensagem: 0,
                versao: 0,
                nome,
                icone: 0,
                caminho,
                calado: true,
            })
        })
        .collect()
}
/// O Windows troca o começo de alguns caminhos pelo número da pasta: `{6D809377-...}\Steam\steam.exe`.
fn por_extenso(c: &str) -> String {
    let partes = c.strip_prefix('{').and_then(|r| r.split_once('}'));
    let pasta = partes.and_then(|(g, _)| GUID::try_from(g).ok()).and_then(|g| unsafe {
        let p = SHGetKnownFolderPath(&g, KF_FLAG_DEFAULT, None).ok()?;
        Some(crate::apps::texto(p))
    });
    match (pasta, partes) {
        (Some(p), Some((_, resto))) => p + resto,
        _ => c.to_string(),
    }
}
/// A imagem de um ícone da lista.
pub fn imagem(icone: isize) -> Option<Capa> {
    let _trava = LISTA.lock().unwrap_or_else(|x| x.into_inner()); // enquanto isso ninguém o apaga
    unsafe {
        let fabrica: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        crate::icones::pixels(&fabrica.CreateBitmapFromHICON(HICON(icone as _)).ok()?.cast().ok()?).ok()
    }
}
/// Avisa o programa do clique, como a barra do Windows faria.
pub fn clicar(m: &Minimizado, c: Clique, ponto: (i32, i32)) {
    let h = HWND(m.janela as _);
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid); // para a janela ou o menu dele poder vir para a frente
        for (w, l) in resposta(c, m.versao, m.id, ponto) {
            let _ = SendNotifyMessageW(h, m.mensagem, WPARAM(w), LPARAM(l));
        }
    }
}
