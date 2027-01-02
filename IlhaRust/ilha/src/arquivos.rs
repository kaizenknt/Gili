//! Os arquivos da pessoa, para a busca do Iniciar, em todos os discos. A lista fica no disco (`%AppData%\Ilha\lista`), um
//! arquivo para as pastas dela (Documentos, Downloads...) e um para cada disco. Quem procura abre o arquivo onde ele
//! está, sem copiar nada para a memória, e larga logo depois.
//! As pastas da pessoa são relidas a cada vez que ela pesquisa; os discos inteiros, quando a lista deles está velha
//! (quanto maior o disco, mais ela dura) ou quando a busca não achou nada. Com um jogo em tela cheia, a leitura espera.
use crate::evento::{enviar, Evento};
use crate::socorro::CHEIA;
use nucleo::arquivos::{abrivel, do_windows, interessa, procurar, quanto_dura, so_por_cima, Lote};
use nucleo::iniciar::App;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::{Owned, GUID, HSTRING};
use windows::Win32::Foundation::{E_FAIL, GENERIC_READ};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END, THREAD_PRIORITY_BELOW_NORMAL};
use windows::Win32::UI::Shell::*;

/// Quantos entram na lista, e até quando vale procurar mais.
const MUITOS: usize = 40_000;
const TEMPO: Duration = Duration::from_millis(2500);
const FUNDO: u32 = 7;
/// O mesmo para cada disco inteiro.
const MUITOS_NOS_DISCOS: usize = 600_000;
const TEMPO_NOS_DISCOS: Duration = Duration::from_secs(10 * 60);
const FUNDO_NOS_DISCOS: u32 = 12;
/// Até onde procurar o executável dentro da pasta de um programa ou jogo.
const FUNDO_NOS_PROGRAMAS: u32 = 6;
const TEMPO_NOS_PROGRAMAS: Duration = Duration::from_secs(15);
/// De quanto em quanto o que foi lido vai para o arquivo.
const REMESSA: Duration = Duration::from_millis(600);
/// O que pode ficar na memória antes disso, em bytes.
const GRANDE: usize = 64 * 1024;
/// Quantas respostas das pastas da pessoa, e quantas do resto dos discos.
const RESPOSTAS: usize = 8;

struct Estado {
    /// De que vez que o menu abriu é esta busca.
    vez: u32,
    /// E de que vez uma busca sem resposta já mandou reler.
    sem_resposta: u32,
    /// As listas que estão sendo escritas agora.
    lendo: Vec<String>,
    pedido: u32,
    busca: String,
    respondido: Option<Vec<String>>,
}
const VAZIO: Estado = Estado {
    vez: 0,
    sem_resposta: 0,
    lendo: vec![],
    pedido: 0,
    busca: String::new(),
    respondido: None,
};
static ESTADO: Mutex<Estado> = Mutex::new(VAZIO);
/// O número do último pedido: os de antes desistem.
static PEDIDO: AtomicU32 = AtomicU32::new(0);
/// Muda quando o menu fecha.
static VEZ: AtomicU32 = AtomicU32::new(1);

fn estado() -> MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap_or_else(|x| x.into_inner())
}

/// A resposta chega como `Evento::Arquivos`, mais de uma vez se os discos trouxerem coisa nova.
pub fn pedir(busca: &str) {
    let pedido = PEDIDO.fetch_add(1, SeqCst) + 1;
    if busca.trim().chars().count() < 2 {
        return;
    }
    let (busca, vez) = (busca.to_string(), VEZ.load(SeqCst));
    std::thread::spawn(move || {
        let mut e = estado();
        if PEDIDO.load(SeqCst) != pedido || VEZ.load(SeqCst) != vez {
            return; // já digitou mais, ou o menu fechou
        }
        (e.pedido, e.busca, e.respondido) = (pedido, busca, None);
        responder(&mut e);
        if std::mem::replace(&mut e.vez, vez) != vez {
            ler(&mut e, false);
        }
        // Não achou: pode ser algo novo, que a lista ainda não conhece
        let nada = e.respondido.as_ref().is_some_and(|r| r.is_empty()) && e.busca.trim().chars().count() > 2;
        if nada && std::mem::replace(&mut e.sem_resposta, vez) != vez {
            ler(&mut e, true);
        }
    });
}
/// O menu fechou. Quem está escrevendo uma lista termina, para ela estar pronta na próxima vez.
pub fn esquecer() {
    VEZ.fetch_add(1, SeqCst);
    PEDIDO.store(0, SeqCst);
}
fn responder(e: &mut Estado) {
    if PEDIDO.load(SeqCst) != e.pedido {
        return;
    }
    // Os do resto dos discos vêm depois: os que já estavam na tela não saem do lugar.
    // A lista pode ter arquivos que já foram apagados
    let de = |quais: Vec<String>| -> Vec<String> {
        let abertas: Vec<Vista> = quais.iter().filter_map(|q| Vista::abrir(q)).collect();
        let textos: Vec<&[u8]> = abertas.iter().map(|v| v.texto()).collect();
        let achados = procurar(&textos, &e.busca, RESPOSTAS * 4);
        achados.into_iter().filter(|c| std::path::Path::new(c).exists()).take(RESPOSTAS).collect()
    };
    let mut achados = de(vec![PERTO.into()]);
    achados.extend(de(discos().iter().map(|d| nome_da_lista(d)).collect()));
    if e.respondido.as_ref() == Some(&achados) {
        return;
    }
    let do_sistema = disco_do_sistema();
    let app = |c: &String| {
        let nome = PathBuf::from(c).file_name().unwrap_or_default().to_string_lossy().into_owned();
        // Em outro disco, diz em qual
        let outro = c.get(..2).filter(|d| d.ends_with(':') && !d.eq_ignore_ascii_case(&do_sistema));
        App::novo(outro.map_or(nome.clone(), |d| format!("{nome} ({d})")), c.clone())
    };
    enviar(Evento::Arquivos(e.busca.clone(), achados.iter().map(app).collect()));
    e.respondido = Some(achados);
}

// ---------------------------------------------------------------- os arquivos da lista

const PERTO: &str = "pastas";
fn nome_da_lista(disco: &std::path::Path) -> String {
    disco.to_string_lossy().chars().take(1).collect()
}
fn arquivo(lista: &str, novo: bool) -> PathBuf {
    crate::util::pasta().join("lista").join(format!("{lista}{}.txt", if novo { "-nova" } else { "" }))
}
/// Uma lista aberta para leitura no lugar em que está. Só enquanto se procura: aberta, ninguém pode trocá-la.
struct Vista {
    onde: MEMORY_MAPPED_VIEW_ADDRESS,
    tamanho: usize,
}
impl Vista {
    /// A pronta ou, na primeira vez de todas, a que ainda está sendo escrita.
    fn abrir(lista: &str) -> Option<Vista> {
        [false, true].into_iter().find_map(|novo| unsafe { Vista::de(&arquivo(lista, novo)).ok() })
    }
    unsafe fn de(caminho: &std::path::Path) -> windows::core::Result<Vista> {
        let junto = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let h = CreateFileW(
            &HSTRING::from(caminho.as_os_str()),
            GENERIC_READ.0,
            junto,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?;
        let h = Owned::new(h);
        let mut tamanho = 0i64;
        GetFileSizeEx(*h, &mut tamanho)?;
        if tamanho <= 0 {
            return Err(E_FAIL.into());
        }
        let m = Owned::new(CreateFileMappingW(*h, None, PAGE_READONLY, 0, 0, None)?);
        let onde = MapViewOfFile(*m, FILE_MAP_READ, 0, 0, tamanho as usize);
        if onde.Value.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(Vista { onde, tamanho: tamanho as usize })
    }
    fn texto(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.onde.Value as *const u8, self.tamanho) }
    }
}
impl Drop for Vista {
    fn drop(&mut self) {
        let _ = unsafe { UnmapViewOfFile(self.onde) };
    }
}
fn disco_do_sistema() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}
fn conhecida(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        Some(crate::apps::texto(p).into())
    }
}
/// Os discos do PC e os ligados nele (pendrive, HD externo). Os da rede ficam de fora: podem demorar muito.
fn discos() -> Vec<PathBuf> {
    const REMOVIVEL: u32 = 2;
    const FIXO: u32 = 3;
    let quais = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| quais & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|d| matches!(unsafe { GetDriveTypeW(&HSTRING::from(d)) }, REMOVIVEL | FIXO))
        .map(PathBuf::from)
        .collect()
}
fn chave(p: &std::path::Path) -> String {
    p.to_string_lossy().trim_end_matches('\\').to_lowercase()
}
/// `procurando`: a busca não achou nada, e vale reler até uma lista recente.
fn ler(e: &mut Estado, procurando: bool) {
    let raizes = [
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Downloads,
        FOLDERID_Pictures,
        FOLDERID_Videos,
        FOLDERID_Music,
    ];
    let pessoais: Vec<PathBuf> = raizes.iter().filter_map(conhecida).collect();
    let lidas: Arc<Vec<String>> = Arc::new(pessoais.iter().map(|p| chave(p)).collect());
    let _ = std::fs::create_dir_all(crate::util::pasta().join("lista"));
    let mut comecar = |lista: String, raizes: Vec<PathBuf>, perto: bool| {
        if e.lendo.contains(&lista) {
            return; // ainda a da outra vez
        }
        e.lendo.push(lista.clone());
        let lidas = lidas.clone();
        std::thread::spawn(move || {
            let certo = andar(&lista, raizes, &lidas, perto);
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
                // daqui em diante há quem espere
            }
            let mut e = estado();
            e.lendo.retain(|l| *l != lista);
            // Com a trava na mão ninguém está com a antiga aberta
            if let Err(x) = certo.and_then(|_| std::fs::rename(arquivo(&lista, true), arquivo(&lista, false))) {
                crate::util::anotar(&format!("lista de arquivos ({lista}): {x}"));
            }
            responder(&mut e);
        });
    };
    comecar(PERTO.into(), pessoais.clone(), true);
    for d in discos().into_iter().filter(|d| !lidas.contains(&chave(d))) {
        let lista = nome_da_lista(&d);
        let velha = std::fs::metadata(arquivo(&lista, false)).ok().and_then(|m| {
            let idade = m.modified().ok()?.elapsed().ok()?;
            Some(idade > quanto_dura(if procurando { 0 } else { m.len() }))
        });
        if velha.unwrap_or(true) {
            comecar(lista, vec![d], false);
        }
    }
}
/// As pastas de cima primeiro: se forem arquivos demais, os mais fundos é que ficam de fora.
/// `lidas` são as pastas da pessoa, para não aparecerem duas vezes.
fn andar(lista: &str, raizes: Vec<PathBuf>, lidas: &[String], perto: bool) -> std::io::Result<()> {
    unsafe {
        // Leitor de cartão vazio não pode abrir uma janela pedindo o disco
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
        if !perto {
            // Com uma lista de antes para mostrar, não há pressa: o disco e o processador ficam para os outros
            let ha = arquivo(lista, false).exists();
            let _ = SetThreadPriority(GetCurrentThread(), if ha { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_PRIORITY_BELOW_NORMAL });
        }
    }
    let (muitos, tempo, fundo_maximo) = if perto {
        (MUITOS, TEMPO, FUNDO)
    } else {
        (MUITOS_NOS_DISCOS, TEMPO_NOS_DISCOS, FUNDO_NOS_DISCOS)
    };
    let mut fila: VecDeque<(PathBuf, u32)> = raizes.into_iter().map(|p| (p, 0)).collect();
    // Os de dentro dos programas ficam para o fim, para não atrasar os arquivos da pessoa. Com o nome da pasta de cada um
    let mut programas: VecDeque<(PathBuf, u32, Arc<str>)> = VecDeque::new();
    let (mut inicio, mut remessa, mut novos) = (Instant::now(), Instant::now(), Lote::default());
    let mut saida = std::fs::File::create(arquivo(lista, true))?;
    let primeira = !arquivo(lista, false).exists();
    while let Some((pasta, fundo)) = fila.pop_front() {
        if novos.quantos() >= muitos || inicio.elapsed() > tempo {
            break;
        }
        inicio += esperar_o_jogo();
        if !perto && lidas.contains(&chave(&pasta)) {
            continue;
        }
        let nome_da_pasta: Arc<str> = pasta.to_string_lossy().into();
        let de_programas = !perto && so_por_cima(&nome_da_pasta);
        for a in std::fs::read_dir(&pasta).into_iter().flatten().flatten() {
            let Ok(tipo) = a.file_type() else { continue };
            let nome = a.file_name().to_string_lossy().into_owned();
            // Um atalho de pasta pode dar voltas
            if tipo.is_symlink() || !interessa(&nome, tipo.is_dir()) {
                continue;
            }
            if !perto && fundo == 0 && do_windows(&nome) {
                continue;
            }
            novos.novo(&nome_da_pasta, &nome);
            if tipo.is_dir() && de_programas {
                programas.push_back((a.path(), 1, nome.as_str().into()));
            } else if tipo.is_dir() && fundo < fundo_maximo {
                fila.push_back((a.path(), fundo + 1));
            }
        }
        entregar(&mut novos, &mut saida, &mut remessa, primeira)?;
    }
    while let Some((pasta, fundo, dono)) = programas.pop_front() {
        if inicio.elapsed() > tempo + TEMPO_NOS_PROGRAMAS {
            break;
        }
        inicio += esperar_o_jogo();
        let nome_da_pasta: Arc<str> = pasta.to_string_lossy().into();
        // A biblioteca da Steam costuma ficar dentro de Arquivos de Programas: cada jogo dela é um programa
        let de_programas = so_por_cima(&nome_da_pasta);
        for a in std::fs::read_dir(&pasta).into_iter().flatten().flatten() {
            let Ok(tipo) = a.file_type() else { continue };
            let nome = a.file_name().to_string_lossy().into_owned();
            if tipo.is_symlink() {
                continue;
            }
            if !tipo.is_dir() {
                if abrivel(&nome) {
                    novos.programa(&nome_da_pasta, &nome, &dono);
                }
            } else if de_programas {
                novos.novo(&nome_da_pasta, &nome);
                programas.push_back((a.path(), 1, nome.as_str().into()));
            } else if fundo < FUNDO_NOS_PROGRAMAS && interessa(&nome, true) {
                programas.push_back((a.path(), fundo + 1, dono.clone()));
            }
        }
        entregar(&mut novos, &mut saida, &mut remessa, primeira)?;
    }
    saida.write_all(novos.texto.as_bytes())
}
/// Com um jogo em tela cheia, o disco e o processador são dele. Devolve quanto esperou.
fn esperar_o_jogo() -> Duration {
    let desde = Instant::now();
    while CHEIA.load(SeqCst) {
        std::thread::sleep(Duration::from_secs(3));
    }
    desde.elapsed()
}
/// Passa para o arquivo o que já foi lido. `responde`: ainda não há lista pronta, e quem procura vê esta crescer.
fn entregar(novos: &mut Lote, saida: &mut std::fs::File, remessa: &mut Instant, responde: bool) -> std::io::Result<()> {
    if novos.texto.len() < GRANDE && remessa.elapsed() < REMESSA {
        return Ok(());
    }
    saida.write_all(novos.texto.as_bytes())?;
    novos.texto.clear();
    if remessa.elapsed() >= REMESSA {
        *remessa = Instant::now();
        if responde {
            responder(&mut estado());
        }
    }
    Ok(())
}
