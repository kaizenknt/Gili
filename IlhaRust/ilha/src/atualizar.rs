//! Atualizar pelo GitHub. Quem trabalha é outra cópia deste programa (`--atualizar`): procura a versão mais nova,
//! baixa só os pacotes que mudaram, confere cada um, e só então fecha a ilha, troca os arquivos e a abre de novo.
//! Se a versão nova não ficar aberta, volta a de antes e não tenta aquela outra vez.
//! O andamento fica no atualizacao.json, que a Central mostra.
use crate::{janelas, programas, util};
use nucleo::atualizar::{faltam, ler, sobras, Versao};
use serde_json::{json, Value};
use std::ffi::c_void;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const PEDIDO: &str = "--atualizar";
/// A ilha acabou de ser trocada; o número da versão vem depois.
pub const ATUALIZADA: &str = "--atualizada";
const CASA: &str = "/kaizenknt/Gili/releases";
const SEM_JANELA: u32 = 0x0800_0000;
/// Esta cópia trabalha na menor prioridade, e quem ela abre herdaria isso.
const PRIORIDADE_NORMAL: u32 = 0x20;
type Feito<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq)]
enum Jeito {
    /// De hora em hora: não atrapalha ninguém e espera a hora certa de trocar.
    Sozinha,
    /// Só conta se há versão nova.
    Procurar,
    /// A pessoa clicou em Atualizar.
    Agora,
    /// O mesmo, já com a permissão de administrador.
    Administrador,
}

/// Chamado de hora em hora pela ilha.
pub fn procurar_sozinha() {
    crate::vigia::outra_copia(format!("{PEDIDO} sozinha"));
}
/// Uma versão que está esperando a pessoa, porque trocar precisa de administrador.
pub fn esperando() -> Option<u64> {
    let v: Value = serde_json::from_str(&fs::read_to_string(arquivo_do_andamento()).ok()?).ok()?;
    (v["Estado"] == "nova").then(|| v["Versao"].as_u64()).flatten()
}
fn arquivo_do_andamento() -> PathBuf {
    util::pasta().join("atualizacao.json")
}

/// Se é esta a cópia que atualiza, faz o serviço inteiro. Devolve se era.
pub fn ser(argumentos: &[String]) -> bool {
    let Some(i) = argumentos.iter().position(|a| a == PEDIDO) else { return false };
    let jeito = match argumentos.get(i + 1).map(String::as_str) {
        Some("procurar") => Jeito::Procurar,
        Some("agora") => Jeito::Agora,
        Some("administrador") => Jeito::Administrador,
        _ => Jeito::Sozinha,
    };
    // Uma de cada vez. A que pede a permissão ainda pode estar saindo quando a de administrador começa
    let Ok(trava) = (unsafe { CreateMutexW(None, false, w!(r"Local\IlhaNativa.Atualizar")) }) else {
        return true;
    };
    if !pegar(trava, if jeito == Jeito::Sozinha { 0 } else { 5000 }) {
        return true;
    }
    let mut a = Atualizacao {
        jeito,
        trava,
        aqui: Versao::default(),
        nova: 0,
        novidades: vec![],
    };
    if let Err(e) = a.fazer() {
        util::anotar(&format!("atualização: {e}"));
        a.contar("erro", &e, 0.0);
    }
    true
}

fn pegar(trava: HANDLE, espera: u32) -> bool {
    matches!(unsafe { WaitForSingleObject(trava, espera) }, WAIT_OBJECT_0 | WAIT_ABANDONED)
}
fn instalada(pasta: &Path) -> Versao {
    fs::read_to_string(pasta.join("versao.json")).ok().and_then(|t| ler(&t)).unwrap_or_default()
}

struct Atualizacao {
    jeito: Jeito,
    trava: HANDLE,
    aqui: Versao,
    nova: u32,
    novidades: Vec<String>,
}
impl Atualizacao {
    fn contar(&self, estado: &str, texto: &str, parte: f64) {
        let v = json!({
            "Estado": estado, "Texto": texto, "Parte": parte, "Aqui": self.aqui.versao, "Versao": self.nova,
            "Novidades": self.novidades, "Processo": std::process::id(),
        });
        // Troca de uma vez, para a Central nunca ler pela metade
        let (certo, metade) = (arquivo_do_andamento(), util::pasta().join("atualizacao.tmp"));
        let _ = fs::create_dir_all(util::pasta());
        if fs::write(&metade, v.to_string()).is_ok() {
            let _ = fs::rename(metade, certo);
        }
    }
    fn fazer(&mut self) -> Feito<()> {
        let eu = std::env::current_exe().map_err(|e| e.to_string())?;
        let pasta = eu.parent().ok_or("sem pasta")?.to_path_buf();
        let _ = fs::remove_dir_all(pasta.join(VELHO)); // o que a troca passada deixou
        self.aqui = instalada(&pasta);
        self.contar("procurando", "Procurando...", 0.0);

        let mut texto = vec![];
        baixar(&format!("{CASA}/latest/download/versao.json"), 2 << 20, |b| {
            texto.extend_from_slice(b);
            Ok(())
        })?;
        let nova = String::from_utf8(texto)
            .ok()
            .and_then(|t| ler(&t))
            .ok_or("A resposta do GitHub não fez sentido. Tente mais tarde.")?;
        if nova.versao <= self.aqui.versao {
            self.nova = self.aqui.versao;
            self.contar("atual", "Você está na versão mais nova.", 1.0);
            return Ok(());
        }
        (self.nova, self.novidades) = (nova.versao, nova.novidades.clone());
        let recusada = util::pasta().join("atualizacao-recusada.txt");
        let ja_falhou = fs::read_to_string(&recusada).is_ok_and(|t| t.trim() == nova.versao.to_string());
        if self.jeito == Jeito::Procurar || self.jeito == Jeito::Sozinha && ja_falhou {
            // A que já falhou aqui não fica sendo oferecida: só vai se a pessoa pedir
            let estado = if self.jeito == Jeito::Sozinha { "recusada" } else { "nova" };
            self.contar(estado, "Há uma versão nova.", 0.0);
            return Ok(());
        }
        if !da_para_gravar(&pasta) {
            match self.jeito {
                Jeito::Agora => {
                    self.contar("permissao", "Confirme a permissão de administrador.", 0.0);
                    util::executar_como_administrador_escondido(&eu.to_string_lossy(), &format!("{PEDIDO} administrador"));
                    util::esperar_aberturas();
                }
                Jeito::Administrador => return Err("Não consegui gravar na pasta do programa.".into()),
                _ => self.contar("nova", "Há uma versão nova.", 0.0),
            }
            return Ok(());
        }

        let chegou = self.trazer(&pasta, &nova)?;
        if self.jeito == Jeito::Sozinha {
            self.contar("esperando", "Pronta. Troca quando você não estiver em tela cheia nem na Central.", 1.0);
            // Enquanto espera, a pessoa pode clicar em Atualizar agora, e aí quem troca é a outra cópia
            let _ = unsafe { ReleaseMutex(self.trava) };
            let desde = Instant::now();
            while ocupada(&pasta) {
                if desde.elapsed() > Duration::from_secs(50 * 60) {
                    return Ok(()); // a próxima procura continua daqui
                }
                std::thread::sleep(Duration::from_secs(20));
            }
            if !pegar(self.trava, 0) || instalada(&pasta).versao >= nova.versao || !chegou.join("versao.json").exists() {
                return Ok(());
            }
        }
        self.contar("trocando", "Trocando os arquivos...", 1.0);
        let com_a_central = !janelas_de(&pasta, "ilha.exe", true).is_empty();
        let com_a_ilha = ilha_aberta();
        fechar(&pasta);
        let troca = match trocar(&pasta, &chegou, &sobras(&self.aqui, &nova)) {
            Ok(t) => t,
            Err(e) => {
                self.reabrir(&pasta, com_a_ilha, None);
                return Err(e);
            }
        };
        if com_a_ilha {
            self.reabrir(&pasta, true, Some(nova.versao));
            if !ficou_aberta() {
                fechar(&pasta);
                desfazer(troca);
                let _ = fs::write(&recusada, nova.versao.to_string());
                self.reabrir(&pasta, true, None);
                return Err(format!("A versão {} não abriu direito, e a de antes voltou.", nova.versao));
            }
        }
        let _ = fs::remove_file(recusada);
        let _ = fs::remove_dir_all(pasta.join(NOVO));
        util::anotar(&format!("atualizada da versão {} para a {}", self.aqui.versao, nova.versao));
        self.aqui = nova;
        self.contar("atual", "Atualizado.", 1.0);
        if com_a_central && self.jeito == Jeito::Agora {
            let _ = Command::new(pasta.join("Ilha.exe")).args(["--config", "Atualizacoes"]).spawn();
        }
        Ok(())
    }
    /// Baixa, confere e abre os pacotes que faltam. Devolve a pasta com os arquivos novos.
    fn trazer(&self, pasta: &Path, nova: &Versao) -> Feito<PathBuf> {
        let novo = pasta.join(NOVO);
        fs::create_dir_all(&novo).map_err(|e| format!("Não consegui criar a pasta da atualização: {e}"))?;
        // Falta algum arquivo aqui: melhor trazer tudo
        let inteira = self.aqui.arquivos.iter().all(|a| pasta.join(a).exists());
        let pacotes = faltam(if inteira { &self.aqui } else { &VAZIA }, nova);
        let total: u64 = pacotes.iter().map(|p| p.tamanho).sum::<u64>().max(1);
        let arquivos = novo.join("arquivos");
        let _ = fs::remove_dir_all(&arquivos);
        fs::create_dir_all(&arquivos).map_err(|e| e.to_string())?;
        let mut antes = 0;
        for p in pacotes {
            let destino = novo.join(&p.arquivo);
            let certo = |c: &Path| hash_de(c).is_some_and(|h| h.eq_ignore_ascii_case(&p.sha256));
            if !certo(&destino) {
                let mut f = fs::File::create(&destino).map_err(|e| e.to_string())?;
                let (mut feito, mut contei) = (0u64, Instant::now() - Duration::from_secs(1));
                baixar(&format!("{CASA}/download/v{}/{}", nova.versao, p.arquivo), p.tamanho, |b| {
                    f.write_all(b).map_err(|e| format!("Não consegui guardar a atualização: {e}"))?;
                    feito += b.len() as u64;
                    if contei.elapsed() > Duration::from_millis(250) {
                        contei = Instant::now();
                        self.contar("baixando", "Baixando...", (antes + feito) as f64 / total as f64);
                    }
                    Ok(())
                })?;
                drop(f);
                if !certo(&destino) {
                    let _ = fs::remove_file(&destino);
                    return Err("O arquivo chegou estragado. Tente de novo.".into());
                }
            }
            antes += p.tamanho;
            let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\tar.exe");
            let mut c = Command::new(tar);
            c.arg("-xf").arg(&destino).arg("-C").arg(&arquivos);
            let r = com_jeito(&mut c, SEM_JANELA).status();
            if !r.is_ok_and(|s| s.success()) {
                let _ = fs::remove_file(&destino);
                return Err("Não consegui abrir o pacote da atualização.".into());
            }
        }
        if let Some(a) = nova.arquivos.iter().find(|a| !arquivos.join(a).exists() && !pasta.join(a).exists()) {
            return Err(format!("A atualização veio sem o arquivo {a}."));
        }
        let texto = serde_json::to_string(nova).map_err(|e| e.to_string())?;
        fs::write(arquivos.join("versao.json"), texto).map_err(|e| e.to_string())?;
        Ok(arquivos)
    }
    fn reabrir(&self, pasta: &Path, ilha: bool, versao: Option<u32>) {
        if !ilha {
            return;
        }
        let exe = pasta.join("IlhaNativa.exe");
        if self.jeito == Jeito::Administrador {
            // Pelo Explorador, que roda como a pessoa: como administrador, nada poderia ser arrastado até a ilha
            let _ = Command::new("explorer.exe").arg(exe).spawn();
            return;
        }
        let mut c = Command::new(exe);
        if let Some(v) = versao {
            c.args([ATUALIZADA, &v.to_string()]);
        }
        let _ = com_jeito(&mut c, PRIORIDADE_NORMAL).current_dir(pasta).spawn();
    }
}
fn com_jeito(c: &mut Command, jeito: u32) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, jeito);
    let _ = jeito;
    c
}
const NOVO: &str = ".novo";
const VELHO: &str = ".velho";
static VAZIA: Versao = Versao {
    versao: 0,
    novidades: vec![],
    partes: vec![],
    arquivos: vec![],
};

fn da_para_gravar(pasta: &Path) -> bool {
    let teste = pasta.join(format!("~{}.tmp", std::process::id()));
    let deu = fs::write(&teste, b"").is_ok();
    let _ = fs::remove_file(teste);
    deu
}

// ---------------------------------------------------------------- a troca

/// O que foi tirado do lugar: onde estava e onde ficou guardado; sem guardado, era um arquivo novo.
type Troca = Vec<(PathBuf, Option<PathBuf>)>;

/// Os arquivos de antes são guardados, não apagados: um programa aberto deixa o seu ser movido, mas não apagado.
fn trocar(pasta: &Path, novos: &Path, sobras: &[String]) -> Feito<Troca> {
    let velho = pasta.join(VELHO);
    let mut lista = vec![];
    listar(novos, &mut lista).map_err(|e| e.to_string())?;
    let mut troca: Troca = vec![];
    let mut mover = || -> std::io::Result<()> {
        let guardar = |c: &Path, onde: &Path| -> std::io::Result<Option<PathBuf>> {
            if !c.exists() {
                return Ok(None);
            }
            fs::create_dir_all(onde.parent().unwrap_or(&velho))?;
            com_paciencia(|| fs::rename(c, onde))?;
            Ok(Some(onde.to_path_buf()))
        };
        for n in &lista {
            let Ok(nome) = n.strip_prefix(novos) else { continue };
            let destino = pasta.join(nome);
            if iguais(n, &destino) {
                continue; // o que o antivírus já examinou continua no lugar
            }
            let guardado = guardar(&destino, &velho.join(nome))?;
            troca.push((destino.clone(), guardado));
            fs::create_dir_all(destino.parent().unwrap_or(pasta))?;
            com_paciencia(|| fs::rename(n, &destino))?;
        }
        for s in sobras {
            let c = pasta.join(s);
            if let Some(g) = guardar(&c, &velho.join(s))? {
                troca.push((c, Some(g)));
            }
        }
        Ok(())
    };
    match mover() {
        Ok(()) => Ok(troca),
        Err(e) => {
            desfazer(troca);
            Err(format!("Não consegui trocar os arquivos: {e}"))
        }
    }
}
fn desfazer(troca: Troca) {
    for (i, (lugar, guardado)) in troca.into_iter().rev().enumerate() {
        // O programa novo pode ainda estar saindo: sai do caminho dele do mesmo jeito
        if lugar.exists() && fs::remove_file(&lugar).is_err() {
            let _ = fs::rename(&lugar, lugar.with_extension(format!("falhou{i}")));
        }
        if let Some(g) = guardado {
            if let Err(e) = com_paciencia(|| fs::rename(&g, &lugar)) {
                util::anotar(&format!("atualização: não devolvi {}: {e}", lugar.display()));
            }
        }
    }
}
/// O antivírus pode estar olhando o arquivo bem na hora.
fn com_paciencia(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..20 {
        if f().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    f()
}
fn listar(pasta: &Path, lista: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in fs::read_dir(pasta)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            listar(&e.path(), lista)?;
        } else {
            lista.push(e.path());
        }
    }
    Ok(())
}
fn iguais(a: &Path, b: &Path) -> bool {
    let tamanho = |c: &Path| fs::metadata(c).map(|m| m.len()).ok();
    tamanho(b).is_some() && tamanho(a) == tamanho(b) && hash_de(a).is_some_and(|h| Some(h) == hash_de(b))
}

// ---------------------------------------------------------------- os programas abertos

fn ilha() -> Option<HWND> {
    unsafe { FindWindowW(w!("Ilha.Nativa"), w!("Ilha (toque)")).ok() }
}
fn ilha_aberta() -> bool {
    ilha().is_some()
}
/// Os processos desta pasta com este nome.
fn processos(pasta: &Path, nome: &str) -> Vec<u32> {
    let procurado = pasta.join(nome).to_string_lossy().to_lowercase();
    let mut todos = vec![0u32; 4096];
    let mut n = 0;
    unsafe {
        let _ = K32EnumProcesses(todos.as_mut_ptr(), size_of_val(&todos[..]) as u32, &mut n);
    }
    todos.truncate(n as usize / size_of::<u32>());
    todos.retain(|p| *p != std::process::id() && programas::caminho(*p).is_some_and(|c| c.to_lowercase() == procurado));
    todos
}
fn janelas_de(pasta: &Path, nome: &str, so_visiveis: bool) -> Vec<HWND> {
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HWND>)).push(h);
        true.into()
    }
    let pids = processos(pasta, nome);
    let mut todas: Vec<HWND> = vec![];
    if pids.is_empty() {
        return todas;
    }
    unsafe {
        let _ = EnumWindows(Some(cada), LPARAM(&mut todas as *mut _ as isize));
        todas.retain(|h| {
            let mut pid = 0;
            GetWindowThreadProcessId(*h, Some(&mut pid));
            pids.contains(&pid) && (!so_visiveis || IsWindowVisible(*h).as_bool())
        });
    }
    todas
}
/// Fecha por bem, primeiro o Ilha.exe, que reabriria a ilha; quem não sair em alguns segundos é encerrado.
fn fechar(pasta: &Path) {
    let esperar = |n: u32, f: &dyn Fn() -> bool| (0..n * 5).any(|_| !f() || (std::thread::sleep(Duration::from_millis(200)), false).1);
    let pedir = |h: HWND| unsafe {
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
    };
    let encerrar = |pid: u32| unsafe {
        if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(p, 1);
            let _ = CloseHandle(p);
        }
    };
    janelas_de(pasta, "ilha.exe", false).into_iter().for_each(pedir);
    if !esperar(6, &|| !processos(pasta, "ilha.exe").is_empty()) {
        processos(pasta, "ilha.exe").into_iter().for_each(encerrar);
    }
    if let Some(h) = ilha() {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        pedir(h);
        if !esperar(8, &ilha_aberta) {
            encerrar(pid);
        }
    }
    std::thread::sleep(Duration::from_millis(600)); // os ajudantes dela saem logo depois
}
/// Dá até 45 s para ela aparecer (o antivírus examina o programa novo) e confere se continua ali.
fn ficou_aberta() -> bool {
    (0..90).any(|_| ilha_aberta() || (std::thread::sleep(Duration::from_millis(500)), false).1) && {
        std::thread::sleep(Duration::from_secs(10));
        ilha_aberta()
    }
}
/// Jogo, vídeo ou apresentação em tela cheia, ou a Central aberta.
fn ocupada(pasta: &Path) -> bool {
    let cheia = unsafe { SHQueryUserNotificationState().is_ok_and(|e| matches!(e, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)) };
    cheia || janelas::ha_tela_cheia() || !janelas_de(pasta, "ilha.exe", true).is_empty()
}

// ---------------------------------------------------------------- internet e conferência

/// Baixa por HTTPS do GitHub e entrega aos pedaços. Mais que `maior` bytes é resposta errada.
fn baixar(caminho: &str, maior: u64, mut chegou: impl FnMut(&[u8]) -> Feito<()>) -> Feito<()> {
    struct Aberto(*mut c_void);
    impl Drop for Aberto {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let sem_rede = || "Não consegui falar com o GitHub. Veja a internet e tente de novo.".to_string();
    let abrir = |h: *mut c_void| if h.is_null() { Err(sem_rede()) } else { Ok(Aberto(h)) };
    unsafe {
        let sessao = abrir(WinHttpOpen(w!("Gili"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(sessao.0, 15_000, 15_000, 30_000, 30_000).map_err(|_| sem_rede())?;
        let conexao = abrir(WinHttpConnect(sessao.0, w!("github.com"), 443, 0))?;
        let pedido = abrir(WinHttpOpenRequest(
            conexao.0,
            w!("GET"),
            &HSTRING::from(caminho),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(pedido.0, None, None, 0, 0, 0).map_err(|_| sem_rede())?;
        WinHttpReceiveResponse(pedido.0, std::ptr::null_mut()).map_err(|_| sem_rede())?;
        let (mut codigo, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(
            pedido.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut codigo as *mut _ as _),
            &mut n,
            std::ptr::null_mut(),
        )
        .map_err(|_| sem_rede())?;
        match codigo {
            200 => {}
            404 => return Err("Ainda não há nenhuma versão publicada.".into()),
            c => return Err(format!("O GitHub respondeu com o erro {c}. Tente mais tarde.")),
        }
        let (mut parte, mut total) = (vec![0u8; 64 << 10], 0u64);
        loop {
            let mut n = 0;
            WinHttpReadData(pedido.0, parte.as_mut_ptr() as _, parte.len() as u32, &mut n).map_err(|_| sem_rede())?;
            if n == 0 {
                return Ok(());
            }
            total += n as u64;
            if total > maior {
                return Err("O arquivo é maior do que deveria. Não vou usar.".into());
            }
            chegou(&parte[..n as usize])?;
        }
    }
}
fn hash_de(arquivo: &Path) -> Option<String> {
    let mut f = fs::File::open(arquivo).ok()?;
    unsafe {
        let mut h = BCRYPT_HASH_HANDLE::default();
        BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, None, None, 0).ok().ok()?;
        let mut parte = vec![0u8; 256 << 10];
        let leu = loop {
            match f.read(&mut parte) {
                Ok(0) => break true,
                Ok(n) if BCryptHashData(h, &parte[..n], 0).is_ok() => {}
                _ => break false,
            }
        };
        let mut r = [0u8; 32];
        let fim = BCryptFinishHash(h, &mut r, 0).is_ok();
        let _ = BCryptDestroyHash(h);
        (leu && fim).then(|| r.iter().map(|b| format!("{b:02x}")).collect())
    }
}
