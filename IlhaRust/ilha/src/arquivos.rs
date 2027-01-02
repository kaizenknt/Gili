//! Os arquivos da pessoa, para a busca do Iniciar, em todos os discos. A lista fica no disco (`%AppData%\Ilha\lista`), um
//! arquivo para as pastas dela (Documentos, Downloads...) e um para cada disco. Quem procura abre o arquivo onde ele
//! está, sem copiar nada para a memória, e larga logo depois.
//! Depois de pronta, a cada vez que a pessoa pesquisa só se releem as pastas que mudaram, pelo diário do disco
//! (diario.rs). Num disco sem diário (pendrive), ela é refeita quando está velha (quanto maior o disco, mais ela dura) ou
//! quando a busca não achou nada. Com um jogo em tela cheia, a leitura de um disco inteiro espera.
use crate::diario::{self, Marca};
use crate::evento::{enviar, Evento};
use crate::socorro::CHEIA;
use nucleo::arquivos::{abrivel, copiar_sem, do_windows, interessa, nomes_em, papel_de, papel_do_filho, procurar, quanto_dura, so_por_cima, Lote, Papel};
use nucleo::iniciar::App;
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};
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
/// O mesmo para cada disco inteiro.
const MUITOS_NOS_DISCOS: usize = 600_000;
const TEMPO_NOS_DISCOS: Duration = Duration::from_secs(10 * 60);
/// Mais pastas mudadas que isto, é melhor reler tudo.
const MUITAS_MUDADAS: usize = 5000;
/// De quanto em quanto uma lista em dia é refeita do zero, por garantia, e o mínimo entre duas correções da de um disco.
const REFAZER: Duration = Duration::from_secs(7 * 24 * 3600);
const ENTRE_CORRECOES: Duration = Duration::from_secs(30);
/// Quanto o diário pode andar, em bytes, sem que se anote de novo até onde já foi lido.
const ANOTAR: i64 = 2 << 20;
const TEMPO_NOS_PROGRAMAS: Duration = Duration::from_secs(15);
const TEMPO_DA_CORRECAO: Duration = Duration::from_secs(20);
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
fn nome_da_lista(disco: &Path) -> String {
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
fn chave(p: &Path) -> String {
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
        let marcas = Marcas::ler(&lista);
        let velha = match &marcas {
            _ if perto => true,
            Some(m) => procurando || m.idade > ENTRE_CORRECOES,
            None => {
                let m = std::fs::metadata(arquivo(&lista, false)).ok();
                let idade = m.and_then(|m| Some((m.modified().ok()?.elapsed().ok()?, m.len())));
                idade.is_none_or(|(i, tamanho)| i > quanto_dura(if procurando { 0 } else { tamanho }))
            }
        };
        if !velha {
            return;
        }
        e.lendo.push(lista.clone());
        let lidas = lidas.clone();
        std::thread::spawn(move || {
            let o = Onde { lista, raizes, lidas, perto };
            let feito = match marcas.and_then(|m| o.corrigir(m)) {
                Some(f) => Ok(f),
                None => o.refazer(),
            };
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
                // daqui em diante há quem espere
            }
            let mut e = estado();
            e.lendo.retain(|l| *l != o.lista);
            // Com a trava na mão ninguém está com a antiga aberta
            let certo = feito.and_then(|f| {
                if f.mudou {
                    std::fs::rename(arquivo(&o.lista, true), arquivo(&o.lista, false))?;
                }
                // Por último: se algo der errado antes, o pior é ler de novo o que já se sabia
                f.marcas.map_or(Ok(()), |m| m.guardar(&o.lista))
            });
            if let Err(x) = certo {
                crate::util::anotar(&format!("lista de arquivos ({}): {x}", o.lista));
            }
            responder(&mut e);
        });
    };
    comecar(PERTO.into(), pessoais.clone(), true);
    for d in discos().into_iter().filter(|d| !lidas.contains(&chave(d))) {
        comecar(nome_da_lista(&d), vec![d], false);
    }
}

/// Até onde o diário dos discos de uma lista já foi lido.
struct Marcas {
    /// Quando a lista foi feita do zero, em segundos.
    feita: u64,
    /// Há quanto tempo isto foi anotado.
    idade: Duration,
    discos: Vec<Marca>,
    /// As pastas que a lista cobre e as que deixa de fora: mudando uma delas de lugar, a lista já não serve.
    onde: String,
}
fn segundos() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
impl Marcas {
    fn arquivo(lista: &str) -> PathBuf {
        crate::util::pasta().join("lista").join(format!("{lista}-diario.txt"))
    }
    fn ler(lista: &str) -> Option<Marcas> {
        let a = Marcas::arquivo(lista);
        let texto = std::fs::read_to_string(&a).ok().filter(|_| arquivo(lista, false).exists())?;
        let mut linhas = texto.lines();
        let m = Marcas {
            feita: linhas.next()?.parse().ok()?,
            idade: std::fs::metadata(&a).ok()?.modified().ok()?.elapsed().unwrap_or_default(),
            onde: linhas.next()?.into(),
            discos: linhas.map(Marca::de).collect::<Option<_>>()?,
        };
        (segundos().abs_diff(m.feita) < REFAZER.as_secs() && !m.discos.is_empty()).then_some(m)
    }
    fn guardar(&self, lista: &str) -> std::io::Result<()> {
        let discos = self.discos.iter().map(|d| d.texto() + "\n").collect::<String>();
        std::fs::write(Marcas::arquivo(lista), format!("{}\n{}\n{discos}", self.feita, self.onde))
    }
}
struct Feito {
    /// Há um arquivo novo para pôr no lugar do outro.
    mudou: bool,
    marcas: Option<Marcas>,
}
/// O que uma lista cobre. `lidas` são as pastas da pessoa, para não aparecerem duas vezes.
struct Onde {
    lista: String,
    raizes: Vec<PathBuf>,
    lidas: Arc<Vec<String>>,
    perto: bool,
}
impl Onde {
    fn por_extenso(&self) -> String {
        let raizes: Vec<String> = self.raizes.iter().map(|r| chave(r)).collect();
        format!("{}|{}", raizes.join("|"), self.lidas.join("|"))
    }
    /// O ponto atual dos diários. Nada se algum disco não tem, ou se uma pasta é só um atalho para outro lugar: o diário
    /// falaria dela com outro nome.
    fn marcar(&self) -> Option<Marcas> {
        let mut letras: Vec<char> = vec![];
        for r in &self.raizes {
            let certo = r.canonicalize().ok()?;
            let nome = r.to_string_lossy();
            if certo.to_string_lossy().trim_start_matches(r"\\?\").trim_end_matches('\\').to_lowercase() != chave(r) {
                return None;
            }
            let letra = nome.chars().next()?.to_ascii_uppercase();
            if !letras.contains(&letra) {
                letras.push(letra);
            }
        }
        Some(Marcas {
            feita: segundos(),
            onde: self.por_extenso(),
            idade: Duration::ZERO,
            discos: letras.into_iter().map(diario::agora).collect::<Option<_>>()?,
        })
    }
    /// Põe a lista em dia relendo só as pastas que mudaram. Nada, se só refazendo.
    fn corrigir(&self, antes: Marcas) -> Option<Feito> {
        let (mut discos, mut mudadas, mut andou) = (vec![], vec![], false);
        let raizes: Vec<String> = self.raizes.iter().map(|r| r.to_string_lossy().into_owned()).collect();
        if antes.onde != self.por_extenso() {
            return None;
        }
        for d in &antes.discos {
            let (nova, pastas) = diario::mexidas(d)?;
            andou |= nova.ponto - d.ponto > ANOTAR;
            discos.push(nova);
            mudadas.extend(pastas.into_iter().filter_map(|p| Some((papel_de(&p, &raizes, &self.lidas, self.perto)?, p))));
        }
        let marcas = Marcas { discos, ..antes };
        if mudadas.is_empty() {
            return Some(Feito {
                mudou: false,
                marcas: andou.then_some(marcas),
            });
        }
        if mudadas.len() > MUITAS_MUDADAS {
            return None;
        }
        mudadas.sort_by_key(|m| m.1.len()); // as de fora antes das de dentro
        let velha = unsafe { Vista::de(&arquivo(&self.lista, false)).ok()? };
        let minuscula = |p: &str| p.trim_end_matches('\\').to_lowercase();
        // Só a raiz de um disco termina em barra, e é assim que ela está na lista
        let pastas: HashSet<String> = mudadas.iter().map(|m| m.1.to_lowercase()).collect();
        let conhecidos = nomes_em(velha.texto(), &pastas);
        let (mut feitas, mut com_tudo) = (HashSet::new(), HashSet::new());
        let (mut saida, mut novos) = (std::fs::File::create(arquivo(&self.lista, true)).ok()?, Lote::default());
        let prazo = Instant::now();
        for (papel, pasta) in mudadas {
            let p = pasta.to_lowercase();
            if !feitas.insert(p.clone()) {
                continue;
            }
            // Da pasta de um programa a lista não diz as subpastas: vai tudo de novo
            let inteira = matches!(papel, Papel::Programa(..)) && !so_por_cima(&pasta);
            let (base, antigos) = (minuscula(&pasta), conhecidos.get(&p));
            let (mut fila, mut vistos) = (VecDeque::new(), HashSet::new());
            let ha = listar(Path::new(&pasta), &papel, self.perto, &mut novos, |nome, dentro| {
                let n = nome.to_lowercase();
                if let Some(d) = dentro.filter(|_| inteira || !antigos.is_some_and(|a| a.contains(&n))) {
                    com_tudo.insert(format!("{base}\\{n}"));
                    fila.push_back(d);
                }
                vistos.insert(n);
            });
            if inteira || !ha {
                com_tudo.insert(base.clone());
            }
            let sumidos = antigos.into_iter().flatten().filter(|a| !vistos.contains(*a));
            com_tudo.extend(sumidos.map(|a| format!("{base}\\{a}")));
            // Uma pasta que acabou de aparecer vem com tudo o que tem dentro
            while let Some((pasta, papel)) = fila.pop_front() {
                if prazo.elapsed() > TEMPO_DA_CORRECAO {
                    return None;
                }
                let nome = pasta.to_string_lossy().to_lowercase();
                if self.lidas.contains(&nome) && !self.perto || !feitas.insert(nome) {
                    continue;
                }
                listar(&pasta, &papel, self.perto, &mut novos, |_, dentro| fila.extend(dentro));
                if novos.texto.len() > GRANDE {
                    saida.write_all(novos.texto.as_bytes()).ok()?;
                    novos.texto.clear();
                }
            }
        }
        saida.write_all(novos.texto.as_bytes()).ok()?;
        let mut saida = std::io::BufWriter::with_capacity(GRANDE, saida);
        copiar_sem(velha.texto(), &pastas, &com_tudo, &mut saida).ok()?;
        saida.flush().ok()?;
        Some(Feito {
            mudou: true,
            marcas: Some(marcas),
        })
    }
    /// As pastas de cima primeiro: se forem arquivos demais, os mais fundos é que ficam de fora.
    fn refazer(&self) -> std::io::Result<Feito> {
        let (lista, perto) = (&self.lista, self.perto);
        let primeira = !arquivo(lista, false).exists();
        unsafe {
            // Leitor de cartão vazio não pode abrir uma janela pedindo o disco
            let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
            if !perto {
                // Com uma lista de antes para mostrar, não há pressa: o disco e o processador ficam para os outros
                let _ = SetThreadPriority(GetCurrentThread(), if primeira { THREAD_PRIORITY_BELOW_NORMAL } else { THREAD_MODE_BACKGROUND_BEGIN });
            }
        }
        let marcas = self.marcar(); // antes de ler: o que mudar durante a leitura fica para a próxima
        let (muitos, tempo) = if perto { (MUITOS, TEMPO) } else { (MUITOS_NOS_DISCOS, TEMPO_NOS_DISCOS) };
        // Os de dentro dos programas ficam para o fim, para não atrasar os arquivos da pessoa
        let (mut fila, mut programas) = (VecDeque::new(), VecDeque::new());
        fila.extend(self.raizes.iter().map(|p| (p.clone(), Papel::Comum(0))));
        let (mut inicio, mut remessa, mut novos) = (Instant::now(), Instant::now(), Lote::default());
        let mut saida = std::fs::File::create(arquivo(lista, true))?;
        loop {
            let demais = novos.quantos() >= muitos || inicio.elapsed() > tempo;
            let proxima = if demais { None } else { fila.pop_front() };
            let (pasta, papel) = match proxima {
                Some(p) => p,
                None if inicio.elapsed() > tempo + TEMPO_NOS_PROGRAMAS => break,
                None => match programas.pop_front() {
                    Some(p) => p,
                    None => break,
                },
            };
            inicio += esperar_o_jogo();
            if !perto && self.lidas.contains(&chave(&pasta)) {
                continue;
            }
            listar(&pasta, &papel, perto, &mut novos, |_, dentro| match dentro {
                Some(d) if matches!(d.1, Papel::Programa(..)) => programas.push_back(d),
                d => fila.extend(d),
            });
            entregar(&mut novos, &mut saida, &mut remessa, primeira)?;
        }
        saida.write_all(novos.texto.as_bytes())?;
        Ok(Feito { mudou: true, marcas })
    }
}
/// Põe no lote o que interessa de uma pasta. `cada`: o nome, e para onde seguir se for uma pasta. Falso se ela não abre.
fn listar(pasta: &Path, papel: &Papel, perto: bool, novos: &mut Lote, mut cada: impl FnMut(&str, Option<(PathBuf, Papel)>)) -> bool {
    let Ok(itens) = std::fs::read_dir(pasta) else { return false };
    let aqui = pasta.to_string_lossy();
    // A biblioteca da Steam costuma ficar dentro de Arquivos de Programas: cada jogo dela é um programa
    let de_programas = !perto && so_por_cima(&aqui);
    for a in itens.flatten() {
        let Ok(tipo) = a.file_type() else { continue };
        if tipo.is_symlink() {
            continue; // um atalho de pasta pode dar voltas
        }
        let nome = a.file_name().to_string_lossy().into_owned();
        match papel {
            Papel::Programa(_, dono) if !tipo.is_dir() => {
                if abrivel(&nome) {
                    novos.programa(&aqui, &nome, dono);
                }
            }
            Papel::Programa(..) if de_programas => novos.novo(&aqui, &nome),
            Papel::Programa(..) => {}
            Papel::Comum(f) => {
                if !interessa(&nome, tipo.is_dir()) || !perto && *f == 0 && do_windows(&nome) {
                    continue;
                }
                novos.novo(&aqui, &nome);
            }
        }
        let dentro = if tipo.is_dir() { papel_do_filho(&aqui, papel, &nome, perto) } else { None };
        cada(&nome, dentro.map(|p| (a.path(), p)));
    }
    true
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
