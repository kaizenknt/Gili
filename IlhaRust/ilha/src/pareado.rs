//! O Gili no celular: depois de pareado uma vez, ele entra quando quiser pela rede de casa. Parado, é uma thread dormindo
//! até alguém chegar; e a ilha só conta o que está tocando enquanto um celular está olhando.
//! Cada celular tem uma chave própria. Aqui fica só o resumo dela: nem quem lê o arquivo consegue entrar.
use crate::celular::{endereco_de_casa, responder, servir_arquivo, sortear};
use crate::evento::{enviar, Evento};
use crate::midia::Tempo;
use crate::rapido::Novidade;
use crate::util::{self, Comando};
use crate::{ar, paineis};
use nucleo::celular::{campo, codificar, de_casa, nome_livre};
use nucleo::pareado::*;
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Error, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW, GetLocalTime};

const ARQUIVO: &str = "celulares.json";
const PORTA: u16 = 47820;
const JUNTAS: usize = 24;
/// O código do QR vale por pouco tempo, e uma vez só.
const CODIGO: Duration = Duration::from_secs(300);
/// Quanto um celular espera por uma novidade antes de perguntar de novo.
const ESPERA: Duration = Duration::from_secs(25);
/// Sem perguntar por este tempo, ele fechou a página.
const SUMIU: Duration = Duration::from_secs(8);

#[derive(Clone)]
pub struct Aparelho {
    pub nome: String,
    resumo: String,
    pub visto: Option<Instant>,
}
#[derive(Default)]
struct Estado {
    lido: bool,
    ligado: bool,
    porta: u16,
    lista: Vec<Aparelho>,
    no_ar: bool,
    codigo: Option<(String, Instant)>,
    erro: Option<&'static str>,
    /// Os arquivos soltos em Celular, e quantos os Atalhos já pegaram.
    saida: Vec<String>,
    pegos: usize,
    saidas: u64,
    /// Os copiados, só enquanto um celular está olhando. `None`: desligados.
    copiados: Option<Vec<String>>,
    letra: String,
    vigia: Option<Sender<ar::Recado>>,
}
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
fn com<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    let mut e = ESTADO.lock().unwrap_or_else(|x| x.into_inner());
    let e = e.get_or_insert_default();
    if !std::mem::replace(&mut e.lido, true) {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(util::pasta().join(ARQUIVO)).unwrap_or_default()).unwrap_or_default();
        e.ligado = v["Ligado"].as_bool().unwrap_or(false);
        e.porta = v["Porta"].as_u64().and_then(|p| p.try_into().ok()).filter(|p| *p > 1024).unwrap_or(PORTA);
        let um = |a: &Value| {
            Some(Aparelho {
                nome: a["Nome"].as_str()?.into(),
                resumo: a["Resumo"].as_str().filter(|r| r.len() == 64)?.into(),
                visto: None,
            })
        };
        e.lista = v["Celulares"].as_array().into_iter().flatten().filter_map(um).take(MAIS).collect();
    }
    f(e)
}
fn gravar(e: &Estado) {
    let l: Vec<_> = e.lista.iter().map(|a| json!({ "Nome": a.nome, "Resumo": a.resumo })).collect();
    let v = json!({ "Ligado": e.ligado, "Porta": e.porta, "Celulares": l });
    if let Err(x) = std::fs::write(util::pasta().join(ARQUIVO), v.to_string()) {
        util::anotar(&format!("não gravei os celulares: {x}"));
    }
}
fn resumir(chave: &str) -> String {
    let mut r = [0u8; 32];
    let deu = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, chave.as_bytes(), &mut r) };
    if deu.is_err() {
        return String::new();
    }
    r.iter().map(|b| format!("{b:02x}")).collect()
}
fn mudou() {
    enviar(Evento::Rapido(Novidade::Mudou(Comando::Aparelhos)));
}
fn nome_do_pc() -> String {
    let (mut b, mut n) = ([0u16; 256], 256);
    let deu = unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n) };
    deu.map_or("PC".into(), |_| String::from_utf16_lossy(&b[..n as usize]))
}

// ---------------------------------------------------------------- o que o painel mostra

pub struct Resumo {
    pub ligado: bool,
    pub erro: Option<&'static str>,
    pub convite: Option<String>,
    /// O nome, e se está com a página aberta.
    pub lista: Vec<(String, bool)>,
}
pub fn como_esta() -> Resumo {
    com(|e| {
        e.codigo.take_if(|c| c.1.elapsed() > CODIGO);
        let ip = endereco_de_casa().ok();
        Resumo {
            ligado: e.ligado,
            erro: e.erro,
            convite: e.codigo.as_ref().zip(ip).map(|(c, ip)| format!("http://{ip}:{}/p/{}", e.porta, c.0)),
            lista: e
                .lista
                .iter()
                .map(|a| (a.nome.clone(), a.visto.is_some_and(|v| v.elapsed() < ESPERA + SUMIU)))
                .collect(),
        }
    })
}
pub fn ligado() -> bool {
    com(|e| e.ligado)
}
/// Ao abrir a ilha.
pub fn retomar() {
    if com(|e| e.ligado && !e.lista.is_empty()) {
        por_no_ar();
    }
}
/// Liga, se ainda não está, e mostra um QR code novo.
pub fn parear() {
    let erro = endereco_de_casa().err();
    com(|e| (e.ligado, e.erro) = (true, erro));
    if erro.is_none() {
        por_no_ar();
    }
    let codigo = sortear();
    com(|e| {
        if e.erro.is_none() {
            e.erro = codigo.is_none().then_some("O Windows não deixou criar o código.");
            e.codigo = codigo.filter(|_| e.lista.len() < MAIS).map(|c| (c, Instant::now()));
        }
        gravar(e);
    });
}
pub fn esconder_codigo() {
    com(|e| e.codigo = None);
}
pub fn cancelar(i: usize) {
    com(|e| {
        if i < e.lista.len() {
            e.lista.remove(i);
            gravar(e);
        }
    });
    acordar_todos();
}
pub fn desligar() {
    com(|e| {
        (e.ligado, e.codigo, e.erro) = (false, None, None);
        gravar(e);
    });
    let porta = com(|e| e.porta);
    acordar_todos();
    // Quem espera na porta só olha em volta quando alguém chega
    let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], porta)), Duration::from_millis(300));
}
/// Soltaram arquivos em Celular. Falso se não há nenhum pareado: aí vale o QR code de sempre.
pub fn mandar(arquivos: &[String]) -> bool {
    let sim = com(|e| {
        let sim = e.ligado && e.no_ar && !e.lista.is_empty();
        if sim {
            e.saida = arquivos.iter().filter(|a| Path::new(a).is_file()).cloned().collect();
            (e.pegos, e.saidas) = (0, e.saidas + 1);
        }
        sim
    });
    if sim {
        enviar(Evento::DoCelular(Recado::Mostrar));
    }
    sim
}

// ---------------------------------------------------------------- o que a ilha conta

/// O que chega de um celular para a thread principal.
pub enum Recado {
    /// Começaram a olhar.
    Olhando,
    Fazer(Faz),
    Link(String),
    Texto(String),
    Pareou(String),
    /// Algo daqui mudou: contar de novo.
    Mostrar,
}
#[derive(Default)]
struct Quadro {
    versao: u64,
    texto: String,
    /// Vai à parte: o ponto da música é o de quando a resposta sai.
    tempo: Option<Tempo>,
}
static QUADRO: Mutex<Option<Quadro>> = Mutex::new(None);
static MUDOU: Condvar = Condvar::new();
static OLHANDO: AtomicBool = AtomicBool::new(false);
static ESPERANDO: AtomicIsize = AtomicIsize::new(0);
static ULTIMA: Mutex<Option<Instant>> = Mutex::new(None);

fn quadro() -> MutexGuard<'static, Option<Quadro>> {
    QUADRO.lock().unwrap_or_else(|x| x.into_inner())
}
pub fn olhando() -> bool {
    OLHANDO.load(SeqCst)
}
/// De tempos em tempos, enquanto alguém olha. Devolve se todos foram embora.
pub fn foram_embora() -> bool {
    let faz_tempo = ULTIMA.lock().unwrap_or_else(|x| x.into_inner()).is_none_or(|u| u.elapsed() > SUMIU);
    if !olhando() || ESPERANDO.load(SeqCst) > 0 || !faz_tempo {
        return false;
    }
    OLHANDO.store(false, SeqCst);
    com(|e| (e.vigia, e.copiados, e.letra) = (None, None, String::new()));
    *quadro() = None;
    true
}
fn acordar_todos() {
    if let Some(q) = quadro().as_mut() {
        q.versao += 1;
    }
    MUDOU.notify_all();
}
/// Como está tudo agora. Só acorda os celulares se algo mudou de verdade.
pub fn contar(mut v: Value, tempo: Option<Tempo>, letra: String, copiados: Option<Vec<String>>) {
    com(|e| {
        v["letra"] = if letra.len() > 2 { json!(resumo(letra.as_bytes()) >> 12) } else { json!(0) };
        v["copiados"] = json!(copiados
            .as_ref()
            .map_or(1, |l| l.iter().fold(7, |h, t| (h ^ resumo(t.as_bytes())).wrapping_mul(31)) >> 12));
        v["saida"] = json!(e.saidas);
        (e.letra, e.copiados) = (letra, copiados);
    });
    v["notas"] = json!(versao_das_notas(&ler_notas()));
    let texto = v.to_string();
    let mut q = quadro();
    // O primeiro número é o relógio: depois de reiniciar a ilha, nenhum celular acha que já viu
    let q = q.get_or_insert_with(|| Quadro {
        versao: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64),
        ..Default::default()
    });
    let pulou = match (&q.tempo, &tempo) {
        (Some(a), Some(b)) => a.total != b.total || a.tocando != b.tocando || a.velocidade != b.velocidade || a.agora().abs_diff(b.agora()) > 500,
        (a, b) => a.is_some() != b.is_some(),
    };
    if q.texto == texto && !pulou {
        return;
    }
    (q.texto, q.tempo) = (texto, tempo);
    q.versao += 1;
    MUDOU.notify_all();
}
fn esperar_novidade(versao: u64, vale: impl Fn() -> bool) -> Option<String> {
    struct Conta;
    impl Drop for Conta {
        fn drop(&mut self) {
            *ULTIMA.lock().unwrap_or_else(|x| x.into_inner()) = Some(Instant::now());
            ESPERANDO.fetch_sub(1, SeqCst);
        }
    }
    ESPERANDO.fetch_add(1, SeqCst);
    let _conta = Conta;
    if !OLHANDO.swap(true, SeqCst) {
        enviar(Evento::DoCelular(Recado::Olhando));
    }
    let fim = Instant::now() + ESPERA;
    let mut q = quadro();
    loop {
        if let Some(q) = q.as_ref().filter(|q| q.versao != versao && !q.texto.is_empty()) {
            let tempo = q
                .tempo
                .map_or("null".into(), |t| json!({ "ms": t.agora(), "total": t.total, "vel": t.velocidade }).to_string());
            return Some(format!("{{\"v\":{},\"tempo\":{tempo},{}", q.versao, &q.texto[1..]));
        }
        let falta = fim.saturating_duration_since(Instant::now());
        if falta.is_zero() || !vale() {
            return None;
        }
        q = MUDOU.wait_timeout(q, falta).unwrap_or_else(|x| x.into_inner()).0;
    }
}
/// O ar-condicionado, do jeito que a página mostra. `null` se nunca foi achado.
pub fn do_ar() -> Value {
    use nucleo::ar::{MODOS, VENTOS};
    match ar::ultimo() {
        Some(ar::Visto::Pronto { nomes, qual, e }) => json!({
            "nome": nomes.get(qual).map_or("Ar-condicionado", |n| n.as_str()), "ligado": e.ligado, "graus": e.graus,
            "modo": e.o_modo(), "vento": e.o_vento(), "modos": MODOS.map(|m| m.1), "ventos": VENTOS.map(|v| v.1),
        }),
        Some(ar::Visto::Procurando) => json!({ "recado": "Procurando…" }),
        Some(ar::Visto::NaoAchei) => json!({ "recado": "Não achei. Tentar de novo" }),
        Some(ar::Visto::Calado(_)) => json!({ "recado": "O ar não respondeu. Tentar de novo" }),
        None => Value::Null,
    }
}
/// Com a aba do PC aberta no celular, o ar é acompanhado como com o painel dele aberto.
pub fn ver_ar(sim: bool) {
    let novo = sim.then(ar::acompanhar);
    com(|e| {
        if !sim || e.vigia.is_none() {
            e.vigia = novo;
        } else if !matches!(ar::ultimo(), Some(ar::Visto::Pronto { .. })) {
            let _ = e.vigia.as_ref().map(|v| v.send(ar::Recado::Procurar));
        }
    });
}
pub fn mudar_ar(p: nucleo::ar::Pedido) {
    if com(|e| e.vigia.is_none()) {
        ver_ar(true);
    }
    com(|e| e.vigia.as_ref().map(|v| v.send(ar::Recado::Mudar(p))));
}
fn ler_notas() -> String {
    let t = std::fs::read_to_string(util::pasta().join("notas.txt")).unwrap_or_default();
    t.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}
/// Cabe num número da página, que só é exato até 2^53.
fn versao_das_notas(t: &str) -> u64 {
    resumo(t.as_bytes()) >> 12
}

// ---------------------------------------------------------------- a rede

static CONVERSAS: AtomicUsize = AtomicUsize::new(0);
struct Lugar;
impl Lugar {
    fn pegar() -> Option<Lugar> {
        let l = Lugar;
        (CONVERSAS.fetch_add(1, SeqCst) < JUNTAS).then_some(l) // sem lugar, o Drop desfaz a conta
    }
}
impl Drop for Lugar {
    fn drop(&mut self) {
        CONVERSAS.fetch_sub(1, SeqCst);
    }
}
fn por_no_ar() {
    if com(|e| std::mem::replace(&mut e.no_ar, true)) {
        return;
    }
    let querida = com(|e| e.porta);
    let porta = std::iter::once(querida)
        .chain(PORTA..PORTA + 10)
        .find_map(|p| TcpListener::bind((Ipv4Addr::UNSPECIFIED, p)).ok());
    let Some(porta) = porta else {
        return com(|e| (e.no_ar, e.erro) = (false, Some("O Windows não deixou abrir a conexão.")));
    };
    let numero = porta.local_addr().map_or(querida, |a| a.port());
    com(|e| {
        if e.porta != numero {
            e.porta = numero;
            gravar(e);
        }
    });
    let foi = std::thread::Builder::new().name("pareado".into()).stack_size(128 << 10).spawn(move || {
        util::anotar("celular pareado: no ar");
        receber_todos(&porta);
        drop(porta);
        com(|e| e.no_ar = false);
        util::anotar("celular pareado: fora do ar");
    });
    if foi.is_err() {
        com(|e| e.no_ar = false);
    }
}
fn receber_todos(porta: &TcpListener) {
    loop {
        let chegou = porta.accept();
        if !ligado() {
            return;
        }
        let Ok((c, de)) = chegou else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        // Só a rede de casa, mesmo com o roteador mal configurado
        let perto = matches!(de.ip(), IpAddr::V4(ip) if de_casa(ip.octets()) || ip.is_loopback());
        let Some(lugar) = Lugar::pegar().filter(|_| perto) else { continue };
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
            let _lugar = lugar;
            let _ = atender(c);
        });
    }
}
const TEXTO: &str = "Content-Type: text/plain; charset=utf-8\r\n";
const JSON: &str = "Content-Type: application/json\r\n";
fn nao(c: &mut TcpStream, codigo: &str) -> std::io::Result<()> {
    responder(c, codigo, "", b"")
}
fn atender(mut c: TcpStream) -> std::io::Result<()> {
    c.set_nonblocking(false)?;
    c.set_nodelay(true)?;
    c.set_read_timeout(Some(Duration::from_secs(8)))?;
    c.set_write_timeout(Some(Duration::from_secs(30)))?;
    let (mut b, mut parte) = (vec![], [0u8; 4096]);
    let fim = loop {
        let n = c.read(&mut parte)?;
        if n == 0 {
            return Ok(());
        }
        let de = b.len().saturating_sub(3);
        b.extend_from_slice(&parte[..n]);
        if let Some(i) = b[de..].windows(4).position(|j| j == b"\r\n\r\n") {
            break de + i;
        }
        if b.len() > 16 << 10 {
            return nao(&mut c, "431 Request Header Fields Too Large");
        }
    };
    let cabecalho = String::from_utf8_lossy(&b[..fim]).into_owned();
    let Some(r) = rota(&cabecalho) else { return nao(&mut c, "404 Not Found") };
    c.set_read_timeout(Some(Duration::from_secs(30)))?;
    let tamanho: u64 = campo(&cabecalho, "content-length").and_then(|t| t.parse().ok()).unwrap_or(0);
    let mut corpo = Corpo {
        ja: &b[fim + 4..],
        c: &c,
        falta: tamanho,
    };
    let (chave, quer) = match r {
        Rota::Ola => {
            let t = com(|e| e.codigo.as_ref().map_or("gili".into(), |c| c.0[..8].to_string()));
            return responder(&mut c, "200 OK", &format!("{TEXTO}Access-Control-Allow-Origin: *\r\n"), t.as_bytes());
        }
        Rota::Icone => return responder(&mut c, "200 OK", "Content-Type: image/png\r\n", ICONE),
        Rota::Convite(codigo) => {
            let vale = com(|e| e.codigo.as_ref().is_some_and(|c| c.0 == codigo && c.1.elapsed() < CODIGO));
            if !vale {
                let t = "Este código já foi usado ou venceu. No PC, peça outro.";
                return responder(&mut c, "410 Gone", TEXTO, t.as_bytes());
            }
            let campos = "Content-Type: text/html; charset=utf-8\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self'; connect-src http:\r\n";
            return responder(&mut c, "200 OK", campos, convite(&nome_do_pc(), com(|e| e.porta)).as_bytes());
        }
        Rota::Parear(codigo) => {
            let nome = corpo.ler(200)?;
            return match entrar(&codigo, &nome) {
                Some(chave) => responder(&mut c, "200 OK", TEXTO, chave.as_bytes()),
                None => nao(&mut c, "410 Gone"),
            };
        }
        Rota::De(chave, quer) => (chave, quer),
    };
    let resumo_dela = resumir(&chave);
    let conhecido = || !resumo_dela.is_empty() && com(|e| e.ligado && e.lista.iter().any(|a| a.resumo == resumo_dela));
    if !conhecido() {
        return nao(&mut c, "403 Forbidden");
    }
    com(|e| e.lista.iter_mut().filter(|a| a.resumo == resumo_dela).for_each(|a| a.visto = Some(Instant::now())));
    match quer {
        Quer::Pagina => {
            let campos = "Content-Type: text/html; charset=utf-8\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self'; connect-src 'self'\r\n";
            responder(&mut c, "200 OK", campos, pagina(&nome_do_pc()).as_bytes())
        }
        Quer::Estado(v) => match esperar_novidade(v, conhecido) {
            Some(t) => responder(&mut c, "200 OK", JSON, t.as_bytes()),
            None if !conhecido() => nao(&mut c, "403 Forbidden"),
            None => nao(&mut c, "204 No Content"),
        },
        Quer::Capa => match crate::midia::capa_original() {
            Some(i) => responder(&mut c, "200 OK", &format!("Content-Type: {}\r\n", tipo_da_capa(&i)), &i),
            None => nao(&mut c, "404 Not Found"),
        },
        Quer::Letra => {
            let l = com(|e| e.letra.clone());
            responder(&mut c, "200 OK", JSON, if l.is_empty() { b"[]" } else { l.as_bytes() })
        }
        Quer::Copiados => {
            let l = com(|e| json!(e.copiados)).to_string();
            responder(&mut c, "200 OK", JSON, l.as_bytes())
        }
        Quer::Notas => {
            let t = ler_notas();
            responder(&mut c, "200 OK", &format!("{TEXTO}X-Versao: {}\r\n", versao_das_notas(&t)), t.as_bytes())
        }
        Quer::GravarNotas => {
            let novo = corpo.ler(MAIOR)?;
            let agora = ler_notas();
            if campo(&cabecalho, "x-versao").and_then(|v| v.parse().ok()) != Some(versao_das_notas(&agora)) {
                let campos = format!("{TEXTO}X-Versao: {}\r\n", versao_das_notas(&agora));
                return responder(&mut c, "409 Conflict", &campos, agora.as_bytes());
            }
            std::fs::write(util::pasta().join("notas.txt"), novo.replace('\n', "\r\n"))?;
            enviar(Evento::DoCelular(Recado::Mostrar));
            responder(&mut c, "200 OK", &format!("X-Versao: {}\r\n", versao_das_notas(&novo)), b"")
        }
        Quer::Arquivos => {
            let peso = |a: &str| std::fs::metadata(a).map_or(String::new(), |m| nucleo::converter::tamanho(m.len()));
            let l: Vec<_> = com(|e| e.saida.clone()).iter().map(|a| json!([so_o_nome(a), peso(a)])).collect();
            responder(&mut c, "200 OK", JSON, Value::from(l).to_string().as_bytes())
        }
        Quer::Arquivo(i, faixa) => match com(|e| e.saida.get(i).cloned()) {
            Some(a) => servir_arquivo(&mut c, &a, faixa, tipo_para_mostrar(&a), &mut |_, _| true),
            None => nao(&mut c, "404 Not Found"),
        },
        Quer::Pegar => pegar(&mut c),
        Quer::Fazer => {
            let t = corpo.ler(MAIOR)?;
            match serde_json::from_str(&t).ok().and_then(|v| fazer(&v)) {
                Some(f) => {
                    enviar(Evento::DoCelular(Recado::Fazer(f)));
                    nao(&mut c, "200 OK")
                }
                None => nao(&mut c, "400 Bad Request"),
            }
        }
        Quer::Link => {
            let t = match fronteira(&cabecalho) {
                Some(f) => {
                    let mut d = SoTexto::default();
                    partes(&mut corpo, &f, &mut d)?;
                    String::from_utf8_lossy(&d.0).trim().to_string()
                }
                None => texto_do_corpo(corpo.ler(MAIOR)?.as_bytes()),
            };
            if t.is_empty() {
                return nao(&mut c, "400 Bad Request");
            }
            enviar(Evento::DoCelular(achar_link(&t).map_or(Recado::Texto(t), Recado::Link)));
            responder(&mut c, "200 OK", TEXTO, "Chegou no PC".as_bytes())
        }
        Quer::Receber(nome) => {
            let mut d = Chegando::default();
            let r = match fronteira(&cabecalho) {
                Some(f) => partes(&mut corpo, &f, &mut d).map(|n| n > 0),
                None if tamanho == 0 => Ok(false),
                None => {
                    let tipo = campo(&cabecalho, "content-type").unwrap_or_default();
                    d.abrir(nome, &tipo)
                        .and_then(|_| passar(&mut corpo, &mut d, tamanho, &mut |_| true))
                        .and_then(|_| d.fechar())
                        .map(|_| true)
                }
            };
            drop(d); // o que ficou pela metade sai do disco
            match r {
                Ok(true) => responder(&mut c, "200 OK", TEXTO, "Chegou no PC".as_bytes()),
                Ok(false) => nao(&mut c, "400 Bad Request"),
                Err(e) => {
                    util::anotar(&format!("celular pareado: {e}"));
                    nao(&mut c, "500 Internal Server Error")
                }
            }
        }
    }
}
fn so_o_nome(a: &str) -> &str {
    a.rsplit('\\').next().unwrap_or(a)
}
/// Gasta o código e devolve a chave do celular novo.
fn entrar(codigo: &str, nome: &str) -> Option<String> {
    let chave = sortear()?;
    let resumo = Some(resumir(&chave)).filter(|r| !r.is_empty())?;
    let nome = com(|e| {
        if e.lista.len() >= MAIS || !e.ligado {
            return None;
        }
        e.codigo.take_if(|c| c.0 == codigo && c.1.elapsed() < CODIGO)?;
        let nome: String = nome.chars().filter(|c| c.is_alphanumeric() || *c == ' ').take(24).collect();
        let nome = if nome.trim().is_empty() { "Celular" } else { nome.trim() };
        let usado = |n: &str| e.lista.iter().any(|a| a.nome == n);
        let nome = if usado(nome) {
            (2..).map(|i| format!("{nome} {i}")).find(|n| !usado(n))?
        } else {
            nome.to_string()
        };
        e.lista.push(Aparelho {
            nome: nome.clone(),
            resumo,
            visto: Some(Instant::now()),
        });
        gravar(e);
        Some(nome)
    })?;
    util::anotar(&format!("celular pareado: entrou {nome}"));
    enviar(Evento::DoCelular(Recado::Pareou(nome)));
    mudou();
    Some(chave)
}
fn pegar(c: &mut TcpStream) -> std::io::Result<()> {
    let proximo = com(|e| {
        let a = e.saida.get(e.pegos).cloned();
        e.pegos += a.is_some() as usize;
        a
    });
    if let Some(a) = proximo {
        return servir_arquivo(c, &a, None, None, &mut |_, _| true);
    }
    // Os copiados não ficam aqui sem ninguém olhando: pergunta à ilha e espera um instante
    if !OLHANDO.swap(true, SeqCst) {
        *ULTIMA.lock().unwrap_or_else(|x| x.into_inner()) = Some(Instant::now());
        enviar(Evento::DoCelular(Recado::Olhando));
        for _ in 0..40 {
            if quadro().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    match com(|e| e.copiados.as_ref().and_then(|l| l.first().cloned())) {
        Some(t) => responder(c, "200 OK", TEXTO, t.as_bytes()),
        None => responder(c, "200 OK", TEXTO, "Nada para pegar: solte um arquivo em Celular, na ilha.".as_bytes()),
    }
}

/// O corpo de um pedido: o que já veio junto com o cabeçalho, e o resto.
struct Corpo<'a> {
    ja: &'a [u8],
    c: &'a TcpStream,
    falta: u64,
}
impl Read for Corpo<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let cabe = b.len().min(self.falta.min(usize::MAX as u64) as usize);
        let b = &mut b[..cabe];
        let n = if cabe == 0 || !self.ja.is_empty() { self.ja.read(b)? } else { self.c.read(b)? };
        self.falta -= n as u64;
        Ok(n)
    }
}
impl Corpo<'_> {
    fn ler(&mut self, maior: u64) -> std::io::Result<String> {
        if self.falta > maior {
            return Err(Error::other("grande demais"));
        }
        let mut t = vec![];
        self.read_to_end(&mut t)?;
        Ok(String::from_utf8_lossy(&t).into_owned())
    }
}
#[derive(Default)]
struct SoTexto(Vec<u8>);
impl Destino for SoTexto {
    fn abrir(&mut self, _: Option<String>, _: &str) -> std::io::Result<()> {
        Ok(())
    }
    fn escrever(&mut self, b: &[u8]) -> std::io::Result<()> {
        if self.0.len() + b.len() > MAIOR as usize {
            return Err(Error::other("grande demais"));
        }
        self.0.extend(b);
        Ok(())
    }
    fn fechar(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
/// Um arquivo a caminho de Downloads. Enquanto não chega inteiro, termina em ".part".
#[derive(Default)]
struct Chegando {
    agora: Option<(File, String, String)>,
}
impl Destino for Chegando {
    fn abrir(&mut self, nome: Option<String>, tipo: &str) -> std::io::Result<()> {
        let t = unsafe { GetLocalTime() };
        let nome = nome.unwrap_or_else(|| {
            let quando = format!("{:04}-{:02}-{:02} {:02}h{:02}m{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
            inventar_nome(tipo, &quando)
        });
        let pasta = paineis::pasta_de_downloads();
        let existe = |n: &str| Path::new(&pasta).join(n).exists() || Path::new(&pasta).join(format!("{n}.part")).exists();
        let n = nome_livre(&nome, existe);
        let (metade, inteiro) = (format!("{pasta}\\{n}.part"), format!("{pasta}\\{n}"));
        let f = File::options().write(true).create_new(true).open(&metade)?;
        self.agora = Some((f, metade, inteiro));
        Ok(())
    }
    fn escrever(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.agora.as_mut().map_or(Ok(()), |a| a.0.write_all(b))
    }
    fn fechar(&mut self) -> std::io::Result<()> {
        let Some((f, metade, inteiro)) = self.agora.take() else { return Ok(()) };
        let r = crate::celular::entregar(f, &metade, &inteiro);
        if r.is_err() {
            let _ = std::fs::remove_file(&metade);
        }
        r
    }
}
impl Write for Chegando {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.escrever(b).map(|_| b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Drop for Chegando {
    fn drop(&mut self) {
        if let Some((f, metade, _)) = self.agora.take() {
            drop(f);
            let _ = std::fs::remove_file(metade);
        }
    }
}
/// Para o cabeçalho de um arquivo: mostrar na hora ou baixar com este nome.
pub fn disposicao(nome: &str, mostrar: bool) -> String {
    let como = if mostrar { "inline" } else { "attachment" };
    format!("Content-Disposition: {como}; filename*=UTF-8''{}\r\n", codificar(nome))
}
