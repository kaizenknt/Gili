//! Mandar arquivos para o celular e receber dele, pela rede de casa, com o navegador que ele já tem.
//! O endereço tem uma chave sorteada: sem ela, nada responde. Fica no ar até dez minutos sem uso, ou até pararem.
use crate::evento::{enviar, Evento};
use crate::rapido::Novidade;
use crate::util::{self, Comando};
use crate::{converter, paineis};
use nucleo::celular::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

const SEM_USO: Duration = Duration::from_secs(600);
const JUNTAS: usize = 8;

#[derive(Clone, Default)]
pub struct Estado {
    pub arquivos: Vec<String>,
    /// O que o QR code leva.
    pub endereco: String,
    /// O que está indo ou vindo: a frase e quanto já foi, de 0 a 1.
    pub andando: Option<(String, f32)>,
    /// O último que terminou.
    pub feito: String,
    pub erro: Option<&'static str>,
    chave: String,
    usado: Option<Instant>,
    /// Muda quando para: quem é de antes percebe e sai.
    vez: u32,
}
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
static CONVERSAS: AtomicUsize = AtomicUsize::new(0);
fn com<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    f(ESTADO.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default())
}
pub fn como_esta() -> Estado {
    com(|e| e.clone())
}
fn mudou() {
    enviar(Evento::Rapido(Novidade::Mudou(Comando::Celular)));
}
/// Soltaram estes arquivos. Já no ar, o endereço continua o mesmo.
pub fn mandar(arquivos: Vec<String>) {
    if crate::pareado::mandar(&arquivos) {
        return; // já tem o Gili no celular: aparece lá, sem QR code
    }
    com(|e| {
        e.arquivos = arquivos.into_iter().filter(|a| Path::new(a).is_file()).collect();
        e.feito.clear();
    });
    util::pedir(Comando::Celular);
}
pub fn parar() {
    com(|e| {
        *e = Estado {
            vez: e.vez + 1,
            ..Default::default()
        }
    });
}
/// Põe no ar, se ainda não está.
pub fn comecar() {
    if com(|e| !e.endereco.is_empty()) {
        return;
    }
    let deu = abrir();
    com(|e| e.erro = deu.err());
}
/// O endereço deste PC na rede de casa.
pub fn endereco_de_casa() -> Result<Ipv4Addr, &'static str> {
    // Só pergunta ao Windows por qual rede sairia; nada é enviado
    let ip = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()))
        .map(|a| a.ip());
    match ip {
        Ok(IpAddr::V4(ip)) if de_casa(ip.octets()) => Ok(ip),
        Ok(_) => Err("Este PC não está numa rede de casa, ou está com uma VPN ligada."),
        Err(_) => Err("Este PC está sem rede."),
    }
}
/// 128 bits ao acaso, por extenso.
pub fn sortear() -> Option<String> {
    let mut sorte = [0u8; 16];
    let deu = unsafe { BCryptGenRandom(None, &mut sorte, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    deu.is_ok().then(|| sorte.iter().map(|b| format!("{b:02x}")).collect())
}
fn abrir() -> Result<(), &'static str> {
    let ip = endereco_de_casa()?;
    let chave = sortear().ok_or("O Windows não deixou criar o endereço.")?;
    let porta = TcpListener::bind((ip, 0)).and_then(|p| p.set_nonblocking(true).map(|_| p));
    let porta = porta.map_err(|_| "O Windows não deixou abrir a conexão.")?;
    let numero = porta.local_addr().map_err(|_| "O Windows não deixou abrir a conexão.")?.port();
    let vez = com(|e| {
        e.endereco = format!("http://{ip}:{numero}/{chave}/");
        e.chave = chave;
        e.usado = Some(Instant::now());
        e.vez
    });
    util::anotar("celular: no ar");
    let _ = std::thread::Builder::new().name("celular".into()).spawn(move || {
        while com(|e| e.vez == vez) {
            match porta.accept() {
                Ok((c, _)) if CONVERSAS.load(SeqCst) < JUNTAS => {
                    CONVERSAS.fetch_add(1, SeqCst);
                    let foi = std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
                        struct Conta;
                        impl Drop for Conta {
                            fn drop(&mut self) {
                                CONVERSAS.fetch_sub(1, SeqCst);
                            }
                        }
                        let _conta = Conta;
                        let _ = atender(c, vez);
                    });
                    if foi.is_err() {
                        CONVERSAS.fetch_sub(1, SeqCst);
                    }
                }
                Ok(_) => {}
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(150));
                    if CONVERSAS.load(SeqCst) == 0 && com(|e| e.vez == vez && e.usado.is_none_or(|u| u.elapsed() > SEM_USO)) {
                        parar();
                        mudou();
                    }
                }
            }
        }
        util::anotar("celular: fora do ar");
    });
    Ok(())
}
pub fn responder(c: &mut TcpStream, codigo: &str, campos: &str, corpo: &[u8]) -> std::io::Result<()> {
    write!(
        c,
        "HTTP/1.1 {codigo}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n{campos}\r\n",
        corpo.len()
    )?;
    c.write_all(corpo)
}
fn atender(mut c: TcpStream, vez: u32) -> std::io::Result<()> {
    c.set_nonblocking(false)?;
    c.set_read_timeout(Some(Duration::from_secs(30)))?;
    c.set_write_timeout(Some(Duration::from_secs(30)))?;
    let (mut b, mut parte) = (vec![], [0u8; 4096]);
    let fim = loop {
        let n = c.read(&mut parte)?;
        if n == 0 {
            return Ok(());
        }
        b.extend_from_slice(&parte[..n]);
        if let Some(i) = b.windows(4).position(|j| j == b"\r\n\r\n") {
            break i;
        }
        if b.len() > 16 << 10 {
            return responder(&mut c, "431 Request Header Fields Too Large", "", b"");
        }
    };
    let cabecalho = String::from_utf8_lossy(&b[..fim]).into_owned();
    let (chave, arquivos) = com(|e| if e.vez == vez { (e.chave.clone(), e.arquivos.clone()) } else { Default::default() });
    let Some(p) = entender(&cabecalho, &chave) else {
        return responder(&mut c, "404 Not Found", "", b"");
    };
    com(|e| e.usado = Some(Instant::now()));
    let nome = |a: &str| a.rsplit('\\').next().unwrap_or(a).to_string();
    match p {
        Pedido::Pagina => {
            let peso = |a: &str| std::fs::metadata(a).map_or(String::new(), |m| nucleo::converter::tamanho(m.len()));
            let lista: Vec<_> = arquivos.iter().map(|a| (nome(a), peso(a))).collect();
            let campos = "Content-Type: text/html; charset=utf-8\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n";
            responder(&mut c, "200 OK", campos, pagina(&lista).as_bytes())
        }
        Pedido::Baixar(i, qual) => {
            let Some(a) = arquivos.get(i) else {
                return responder(&mut c, "404 Not Found", "", b"");
            };
            let (frase, mut inteiro) = (format!("Mandando {}", nome(a)), false);
            let mut conta = contador(&frase, vez);
            let r = servir_arquivo(&mut c, a, qual, None, &mut |feitos, total| {
                inteiro = feitos == total;
                conta(feitos, total)
            });
            acabou(r.is_ok() && inteiro, &format!("{} foi para o celular.", nome(a)), vez);
            r
        }
        Pedido::Receber(n, tamanho) => {
            let pasta = paineis::pasta_de_downloads();
            let existe = |n: &str| Path::new(&pasta).join(n).exists() || Path::new(&pasta).join(format!("{n}.part")).exists();
            let n = nome_livre(&n, existe);
            let (metade, inteiro) = (format!("{pasta}\\{n}.part"), format!("{pasta}\\{n}"));
            let mut receber = || -> std::io::Result<()> {
                let mut f = File::options().write(true).create_new(true).open(&metade)?;
                let ja = &b[fim + 4..];
                let ja = &ja[..ja.len().min(tamanho.min(usize::MAX as u64) as usize)];
                f.write_all(ja)?;
                let feitos = ja.len() as u64;
                let frase = format!("Recebendo {n}");
                let (mut conta, mut feitos) = (contador(&frase, vez), feitos);
                nucleo::pareado::passar(&mut c, &mut f, tamanho - feitos, &mut |n| {
                    feitos += n as u64;
                    conta(feitos, tamanho)
                })?;
                entregar(f, &metade, &inteiro)
            };
            let r = receber();
            acabou(r.is_ok(), &format!("{n} chegou em Downloads."), vez);
            match r {
                Ok(()) => responder(&mut c, "200 OK", "", b""),
                Err(e) => {
                    let _ = std::fs::remove_file(&metade);
                    util::anotar(&format!("celular: {e}"));
                    responder(&mut c, "500 Internal Server Error", "", b"")
                }
            }
        }
    }
}
/// O arquivo chegou inteiro: ganha o nome de verdade.
pub fn entregar(f: File, metade: &str, inteiro: &str) -> std::io::Result<()> {
    f.sync_all()?;
    drop(f);
    // O Windows trata como o que vem da internet: um programa pergunta antes de abrir
    let _ = std::fs::write(format!("{metade}:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\n");
    std::fs::rename(metade, inteiro) // o aviso de download pronto percebe esta troca de nome
}
/// Manda um arquivo, ou um pedaço dele. `tipo`: para o celular mostrar na hora; sem ele, só baixa.
/// `conta` recebe até onde foi e o total, e devolve falso para parar.
pub fn servir_arquivo(c: &mut TcpStream, a: &str, qual: Option<(u64, Option<u64>)>, tipo: Option<&str>, conta: &mut dyn FnMut(u64, u64) -> bool) -> std::io::Result<()> {
    let Ok(mut f) = File::open(a) else {
        return responder(c, "404 Not Found", "", b"");
    };
    let total = f.metadata()?.len();
    let Some((de, quanto)) = pedaco(qual, total) else {
        return responder(c, "416 Range Not Satisfiable", &format!("Content-Range: bytes */{total}\r\n"), b"");
    };
    f.seek(SeekFrom::Start(de))?;
    let (codigo, faixa) = match qual {
        Some(_) => ("206 Partial Content", format!("Content-Range: bytes {de}-{}/{total}\r\n", de + quanto - 1)),
        None => ("200 OK", String::new()),
    };
    write!(
        c,
        "HTTP/1.1 {codigo}\r\nContent-Type: {}\r\nContent-Length: {quanto}\r\nAccept-Ranges: bytes\r\n{faixa}{}X-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        tipo.unwrap_or("application/octet-stream"),
        crate::pareado::disposicao(a.rsplit('\\').next().unwrap_or(a), tipo.is_some())
    )?;
    let mut feitos = de;
    conta(feitos, total);
    nucleo::pareado::passar(&mut f, c, quanto, &mut |n| {
        feitos += n as u64;
        conta(feitos, total)
    })
}
/// Mostra no painel quanto já foi, sem refazê-lo a cada pedaço.
fn contador(frase: &str, vez: u32) -> impl FnMut(u64, u64) -> bool + '_ {
    let mut contei = Instant::now();
    move |feitos, total| {
        if contei.elapsed() < Duration::from_millis(300) {
            return true;
        }
        contei = Instant::now();
        let segue = com(|e| {
            if e.vez == vez {
                e.usado = Some(contei);
                e.andando = Some((frase.into(), feitos as f32 / total.max(1) as f32));
            }
            e.vez == vez
        });
        if segue {
            mudou();
        }
        segue
    }
}
fn acabou(deu: bool, frase: &str, vez: u32) {
    com(|e| {
        if e.vez == vez {
            (e.andando, e.usado) = (None, Some(Instant::now()));
            if deu {
                e.feito = frase.into();
            }
        }
    });
    mudou();
}
pub fn quantos(arquivos: &[String]) -> String {
    match arquivos {
        [] => String::new(),
        [um] => um.rsplit('\\').next().unwrap_or(um).to_string(),
        l => format!("{} arquivos, {}", l.len(), converter::peso(l)),
    }
}
