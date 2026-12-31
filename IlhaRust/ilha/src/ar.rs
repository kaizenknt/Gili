//! O ar-condicionado, para o painel, o widget do dock e a busca. A conversa está em `nucleo::ar`; aqui, quando falar com
//! ele. Só há uma thread enquanto o painel está aberto, ou por um instante quando o dock pergunta.
use crate::evento::{enviar, Evento, NoDock};
use crate::rapido::Novidade;
use crate::util::{self, anotar, Comando};
use nucleo::ar::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRTABLE};

const ARQUIVO: &str = "ar.json";
/// Com o painel aberto, de quanto em quanto tempo ver se mexeram pelo controle.
const RELER: Duration = Duration::from_secs(6);
/// Quem clica em + várias vezes manda um recado só.
const JUNTAR: Duration = Duration::from_millis(350);

#[derive(Clone, Debug, PartialEq)]
pub enum Visto {
    Procurando,
    /// Nada respondeu na rede.
    NaoAchei,
    /// Achou, mas ele não conversa.
    Calado(String),
    Pronto {
        nomes: Vec<String>,
        qual: usize,
        e: Estado,
    },
}
static ULTIMO: Mutex<Option<Visto>> = Mutex::new(None);
/// O que se soube por último.
pub fn ultimo() -> Option<Visto> {
    ULTIMO.lock().unwrap_or_else(|x| x.into_inner()).clone()
}
fn contar(v: Visto) {
    *ULTIMO.lock().unwrap_or_else(|x| x.into_inner()) = Some(v.clone());
    let e = if let Visto::Pronto { e, .. } = v { Some(e) } else { None };
    enviar(Evento::Rapido(Novidade::Ar(v)));
    enviar(Evento::Dock(NoDock::Ar(e)));
}

pub enum Recado {
    Mudar(Pedido),
    /// Outro dos aparelhos achados.
    Trocar(usize),
    Procurar,
}

fn ler_guardado() -> serde_json::Value {
    let t = std::fs::read_to_string(util::pasta().join(ARQUIVO)).unwrap_or_default();
    serde_json::from_str(&t).unwrap_or_else(|_| serde_json::json!({}))
}
fn mudar_guardado(f: impl FnOnce(&mut serde_json::Value)) {
    static UM_POR_VEZ: Mutex<()> = Mutex::new(());
    let _vez = UM_POR_VEZ.lock().unwrap_or_else(|x| x.into_inner());
    let mut v = ler_guardado();
    f(&mut v);
    if let Err(e) = std::fs::write(util::pasta().join(ARQUIVO), v.to_string()) {
        anotar(&format!("não gravei o ar: {e}"));
    }
}
/// O que está guardado: os aparelhos e o escolhido.
fn guardados() -> (Vec<Aparelho>, usize) {
    let v = ler_guardado();
    let l: Vec<_> = v["Aparelhos"].as_array().into_iter().flatten().filter_map(Aparelho::de).collect();
    let qual = (v["Qual"].as_u64().unwrap_or(0) as usize).min(l.len().saturating_sub(1));
    (l, qual)
}
fn guardar(l: &[Aparelho], qual: usize) {
    let l: Vec<_> = l.iter().map(Aparelho::guardar).collect();
    mudar_guardado(|v| {
        v["Aparelhos"] = l.into();
        v["Qual"] = qual.into();
    });
}
/// O ar apita a cada recado?
pub fn com_bipe() -> bool {
    ler_guardado()["SemBipe"].as_bool() != Some(true)
}
pub fn por_bipe(sim: bool) {
    mudar_guardado(|v| v["SemBipe"] = (!sim).into());
}

// ---------------------------------------------------------------- desligar sozinho

/// A hora em que o ar desliga, em segundos desde 1970. 0: não desliga.
static DESLIGAR: AtomicU64 = AtomicU64::new(0);
fn agora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// Quantos segundos faltam.
pub fn falta() -> Option<u64> {
    let q = DESLIGAR.load(SeqCst);
    (q > 0).then(|| q.saturating_sub(agora()))
}
/// `None`: desiste.
pub fn desligar_em(minutos: Option<u64>) {
    let quando = minutos.map_or(0, |m| agora() + m * 60);
    mudar_guardado(|v| v["Desligar"] = quando.into());
    esperar(quando);
}
/// A ilha abriu: continua de onde estava. Se a hora passou há pouco, com o PC reiniciando, ainda vale.
pub fn retomar() {
    let quando = ler_guardado()["Desligar"].as_u64().unwrap_or(0);
    if quando > 0 && quando + 15 * 60 > agora() {
        esperar(quando);
    }
}
fn esperar(quando: u64) {
    if DESLIGAR.swap(quando, SeqCst) == quando || quando == 0 {
        return;
    }
    thread::spawn(move || {
        // Pela hora do relógio e aos poucos: com o PC suspenso, uma espera só pararia no meio
        while agora() < quando {
            thread::sleep(Duration::from_secs((quando - agora()).clamp(1, 20)));
            if DESLIGAR.load(SeqCst) != quando {
                return; // desistiu ou marcou outra hora
            }
        }
        if DESLIGAR.compare_exchange(quando, 0, SeqCst, SeqCst).is_err() {
            return;
        }
        mudar_guardado(|v| v["Desligar"] = 0.into());
        let deu = mandar(vec![Pedido::Ligar(false)]);
        anotar(&format!("ar-condicionado: hora de desligar, {}", if deu { "desligou" } else { "não respondeu" }));
    });
}
/// As redes em que o PC está.
fn redes() -> Vec<Rede> {
    let mut bytes = 0;
    unsafe { GetIpAddrTable(None, &mut bytes, false) };
    let mut b = vec![0u32; (bytes as usize).div_ceil(4).max(1)];
    if unsafe { GetIpAddrTable(Some(b.as_mut_ptr() as *mut MIB_IPADDRTABLE), &mut bytes, false) } != 0 {
        return vec![];
    }
    // Primeiro quantas são; cada uma ocupa seis números, e os três primeiros são o endereço, a placa e a máscara
    let uma = |l: &[u32]| {
        let r = Rede {
            nosso: l[0].to_ne_bytes().into(),
            mascara: l[2].to_ne_bytes().into(),
        };
        (r.nosso.is_private() && l[2] != 0).then_some(r)
    };
    b[1..].chunks(6).filter(|l| l.len() == 6).take(b[0] as usize).filter_map(uma).collect()
}

struct Conversa {
    lista: Vec<Aparelho>,
    qual: usize,
    e: Option<Estado>,
}
impl Conversa {
    fn nova() -> Conversa {
        let (lista, qual) = guardados();
        Conversa { lista, qual, e: None }
    }
    fn contar(&self) {
        if let Some(e) = self.e {
            let nomes = self.lista.iter().map(|a| a.nome.clone()).collect();
            contar(Visto::Pronto { nomes, qual: self.qual, e });
        }
    }
    fn ler(&mut self) -> bool {
        self.e = self.lista.get(self.qual).and_then(|a| estado(a).ok());
        self.contar();
        self.e.is_some()
    }
    /// Pergunta na rede inteira e pede a chave de cada um.
    fn procurar(&mut self) {
        contar(Visto::Procurando);
        let redes = redes();
        let achados = procurar(&redes, PORTA);
        anotar(&format!("ar-condicionado: {} redes, {} aparelhos", redes.len(), achados.len()));
        if achados.is_empty() {
            return contar(Visto::NaoAchei);
        }
        let antes = self.lista.get(self.qual).map(|a| a.mac.clone());
        let mut erro = String::new();
        self.lista = achados;
        self.lista.retain_mut(|a| match parear(a) {
            Ok(()) => true,
            Err(e) => {
                erro = format!("{}: {e}", a.nome);
                anotar(&format!("ar-condicionado {erro}"));
                false
            }
        });
        self.qual = self.lista.iter().position(|a| Some(&a.mac) == antes.as_ref()).unwrap_or(0);
        if self.lista.is_empty() {
            return contar(Visto::Calado(erro));
        }
        guardar(&self.lista, self.qual);
        if !self.ler() {
            contar(Visto::Calado("não disse como está".into()));
        }
    }
    fn mudar(&mut self, m: &Mudancas) -> bool {
        let Some(a) = self.lista.get(self.qual) else { return false };
        let mut m = m.clone();
        if !com_bipe() {
            juntar(&mut m, vec![SEM_BIPE]);
        }
        mudar(a, &m).inspect_err(|e| anotar(&format!("ar-condicionado: {e}"))).is_ok()
    }
}

/// Enquanto o painel está aberto. Solto, a thread acaba.
pub fn acompanhar() -> Sender<Recado> {
    let (envia, recebe) = channel();
    thread::spawn(move || {
        let mut c = Conversa::nova();
        if !c.ler() {
            c.procurar(); // a primeira vez, ou o roteador deu outro endereço a ele
        }
        let mut falhas = 0;
        loop {
            let mut fila = match recebe.recv_timeout(RELER) {
                Ok(r) => vec![r],
                Err(RecvTimeoutError::Timeout) => {
                    // Uma resposta perdida acontece; três seguidas, ele sumiu
                    if !c.lista.is_empty() {
                        falhas = if c.ler() { 0 } else { falhas + 1 };
                        if falhas == 3 {
                            contar(Visto::Calado("parou de responder".into()));
                        }
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // O que já foi pedido ainda vai, mesmo se o painel fechou
            let fechou = loop {
                match recebe.recv_timeout(JUNTAR) {
                    Ok(r) => fila.push(r),
                    Err(e) => break e == RecvTimeoutError::Disconnected,
                }
            };
            let mut tudo = vec![];
            let mut e = c.e.unwrap_or_default();
            for r in fila {
                match r {
                    Recado::Mudar(p) => juntar(&mut tudo, p.aplicar(&mut e)),
                    Recado::Trocar(i) if i < c.lista.len() => {
                        c.qual = i;
                        guardar(&c.lista, i);
                        c.ler();
                    }
                    Recado::Trocar(_) => {}
                    Recado::Procurar => c.procurar(),
                }
            }
            if !tudo.is_empty() {
                c.mudar(&tudo);
                c.ler(); // o que ficou de verdade
            }
            if fechou {
                return;
            }
        }
    });
    envia
}
/// Para o widget: só quem já foi achado uma vez, sem sair perguntando na rede.
pub fn reler() {
    static LENDO: AtomicBool = AtomicBool::new(false);
    if LENDO.swap(true, SeqCst) {
        return;
    }
    thread::spawn(|| {
        let mut c = Conversa::nova();
        if !c.lista.is_empty() && !c.ler() {
            enviar(Evento::Dock(NoDock::Ar(None)));
        }
        LENDO.store(false, SeqCst);
    });
}
/// O que foi escrito na busca ("ar 23"). Se não der, abre o painel, que mostra o porquê.
pub fn pedir(texto: &str) {
    let Some((_, pedidos)) = entender(texto) else { return };
    thread::spawn(move || {
        if !mandar(pedidos) {
            util::pedir(Comando::Ar);
        }
    });
}
/// Um recado avulso, sem painel aberto. Se o ar mudou de endereço, acha de novo.
fn mandar(pedidos: Vec<Pedido>) -> bool {
    let mut c = Conversa::nova();
    let mut e = Estado::default();
    let mut tudo = vec![];
    pedidos.into_iter().for_each(|p| juntar(&mut tudo, p.aplicar(&mut e)));
    if !c.mudar(&tudo) {
        c.procurar();
        if !c.mudar(&tudo) {
            return false;
        }
    }
    c.ler();
    true
}
