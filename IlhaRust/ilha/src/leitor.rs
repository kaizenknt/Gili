//! Os números dos widgets do dock. Cada um é lido só quando está no dock e no ritmo dele;
//! sem widget que precise, o dock não acorda.
use crate::desempenho::Medidor;
use crate::evento::{enviar, Evento, NoDock};
use crate::{programas, recepcao, util, vigias};
use nucleo::gratis::Ofertas;
use nucleo::widgets::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerSetActiveScheme};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Time::*;
use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
use windows::Win32::UI::WindowsAndMessaging::*;

const PLANO_ALTO: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);
const PLANO_EQUILIBRADO: GUID = GUID::from_u128(0x381b4222_f693_41f8_9e2b_6f3c8a2a5fd5);

pub struct Leitor {
    pub l: Leituras,
    medidor: Medidor,
    /// Com a placa de vídeo junto: só nasce se o widget do sistema existe.
    completo: Option<Medidor>,
    trafego: Option<(u64, u64, Instant)>,
    fusos: Option<[Option<DYNAMIC_TIME_ZONE_INFORMATION>; 3]>,
    fim_do_pomodoro: Option<Instant>,
    /// O que o cronômetro já tinha e desde quando está andando.
    cronometro: (u64, Option<Instant>),
    cidade: String,
    clima_em: Option<Instant>,
    /// A pasta das fotos, a que está à mostra e de que tamanho ela precisa ser.
    pub fotos: (String, String, u32),
    /// Quando perguntar de novo pelos jogos de graça, e o que se sabe.
    ofertas_em: Option<Instant>,
    pub ofertas: Ofertas,
    lidos: HashMap<String, Instant>,
    minuto: u16,
}

impl Leitor {
    pub fn novo() -> Leitor {
        Leitor {
            l: Leituras::default(),
            medidor: Medidor::simples(),
            completo: None,
            trafego: None,
            fusos: None,
            fim_do_pomodoro: None,
            cronometro: (0, None),
            cidade: String::new(),
            clima_em: None,
            fotos: Default::default(),
            ofertas_em: None,
            ofertas: Ofertas::default(),
            lidos: HashMap::new(),
            minuto: 99,
        }
    }

    /// Lê o que está na hora. `widgets`: tipo e tamanho; `tudo`: sem esperar o ritmo de cada um.
    pub fn ler(&mut self, widgets: &[(String, String)], tudo: bool) {
        let t = unsafe { GetLocalTime() };
        self.l.agora = Hora {
            ano: t.wYear,
            mes: t.wMonth,
            dia: t.wDay,
            semana: t.wDayOfWeek,
            h: t.wHour,
            m: t.wMinute,
            s: t.wSecond,
        };
        let virou = std::mem::replace(&mut self.minuto, t.wMinute) != t.wMinute;
        self.andar();
        for (tipo, tamanho) in widgets {
            let ritmo = ritmo(tipo, tamanho, &self.l);
            let passou = match self.lidos.get(tipo) {
                None => true,
                Some(q) if ritmo > 0 && ritmo < 60 => q.elapsed() + Duration::from_millis(250) >= Duration::from_secs(ritmo as u64),
                Some(_) => ritmo == 60 && virou,
            };
            if passou || tudo {
                self.lidos.insert(tipo.clone(), Instant::now());
                self.ler_um(tipo);
            }
        }
    }
    /// Daqui a quantos milissegundos ler de novo. Com o dock escondido, só conta o que não pode parar.
    pub fn proximo(&self, widgets: &[(String, String)], visivel: bool) -> Option<u32> {
        let t = unsafe { GetLocalTime() };
        widgets
            .iter()
            .filter(|w| visivel || matches!(w.0.as_str(), "tempo" | "pomodoro"))
            .filter_map(|(tipo, tamanho)| match ritmo(tipo, tamanho, &self.l) {
                0 => None,
                1 => Some(1000 - (t.wMilliseconds as u32).min(999) + 15), // logo depois da virada do segundo
                60 => Some(60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32).min(59_999) + 30),
                s => Some(s * 1000),
            })
            .min()
    }

    fn ler_um(&mut self, tipo: &str) {
        match tipo {
            "cpu" | "ram" => {
                let uso = self.medidor.medir();
                // Processador e memória no mesmo dock: a segunda leitura seguida não teria com o que comparar
                self.l.cpu = uso.cpu.filter(|c| (0.0..=100.0).contains(c)).or(self.l.cpu);
                self.l.ram = uso.memoria;
                for outro in ["cpu", "ram"] {
                    self.lidos.insert(outro.into(), Instant::now());
                }
            }
            "sistema" => {
                let uso = self.completo.get_or_insert_with(Medidor::novo).medir();
                self.l.cpu = uso.cpu.filter(|c| (0.0..=100.0).contains(c)).or(self.l.cpu);
                (self.l.ram, self.l.gpu) = (uso.memoria, uso.gpu);
            }
            "rede" => {
                let (r, e) = trafego();
                if let Some((r0, e0, quando)) = self.trafego {
                    let s = quando.elapsed().as_secs_f64().max(0.5);
                    self.l.rede = (r.saturating_sub(r0) as f64 / s, e.saturating_sub(e0) as f64 / s);
                }
                self.trafego = Some((r, e, Instant::now()));
            }
            "fotos" => self.outra_foto(),
            "internet" => vigias::reler_rede(), // a resposta chega por Evento::Rede
            "bateria" => self.l.bateria = vigias::bateria(),
            "mundo" => self.ler_mundo(),
            "desempenho" => self.l.alto_desempenho = alto_desempenho(),
            "lixeira" => ler_lixeira(),
            "tarefas" | "notas" => self.anotacoes(),
            "tempo" => self.l.tempo = crate::uso::contar(),
            "clima" => self.buscar_clima(),
            "gratis" => self.buscar_ofertas(),
            "ar" => crate::ar::reler(), // a resposta chega por NoDock::Ar
            t => self.ler_app(t),
        }
    }

    /// Um programa que fica perto do relógio.
    pub fn ler_app(&mut self, tipo: &str) {
        let Some((programa, _)) = nucleo::minimizados::de_endereco(tipo) else { return };
        let a = match recepcao::procurar(tipo) {
            Some(m) => AppVisto {
                aparelho: recepcao::aparelho(&m),
                nome: programas::nome_do_arquivo(programa),
                dica: m.nome,
                serie: m.serie,
                aberto: true,
            },
            None => AppVisto {
                nome: programas::nome_do_arquivo(programa),
                ..Default::default()
            },
        };
        self.l.apps.insert(tipo.to_string(), a);
    }

    // ---------------------------------------------------------------- pomodoro e cronômetro

    fn andar(&mut self) {
        if let Some(fim) = self.fim_do_pomodoro {
            let resta = fim.saturating_duration_since(Instant::now());
            self.l.pomodoro.resta_ms = resta.as_millis() as u64;
            if resta.is_zero() {
                unsafe {
                    let _ = MessageBeep(MB_ICONASTERISK);
                }
                let pausa = !self.l.pomodoro.pausa;
                let resta_ms = if pausa { PAUSA_MS } else { FOCO_MS };
                self.l.pomodoro = Pomodoro { resta_ms, pausa, andando: true };
                self.fim_do_pomodoro = Some(Instant::now() + Duration::from_millis(resta_ms));
            }
        }
        let (antes, desde) = self.cronometro;
        self.l.cronometro = (antes + desde.map_or(0, |d| d.elapsed().as_millis() as u64), desde.is_some());
    }
    pub fn pomodoro(&mut self) {
        self.andar();
        let p = &mut self.l.pomodoro;
        p.andando = !p.andando;
        self.fim_do_pomodoro = p.andando.then(|| Instant::now() + Duration::from_millis(p.resta_ms));
    }
    pub fn cronometro(&mut self) {
        self.andar();
        self.cronometro = (self.l.cronometro.0, (!self.l.cronometro.1).then(Instant::now));
        self.andar();
    }
    pub fn zerar(&mut self, tipo: &str) {
        match tipo {
            "pomodoro" => {
                self.fim_do_pomodoro = None;
                self.l.pomodoro = Pomodoro::default();
            }
            "cronometro" => {
                self.cronometro = (0, None);
                self.andar();
            }
            _ => {}
        }
    }

    // ----------------------------------------------------------------

    pub fn alternar_desempenho(&mut self) {
        self.l.alto_desempenho = definir_plano(!self.l.alto_desempenho);
    }
    /// A lista de tarefas e as notas mudaram.
    pub fn anotacoes(&mut self) {
        let ler = |nome: &str| std::fs::read_to_string(util::pasta().join(nome)).unwrap_or_default();
        self.l.tarefas = ler_tarefas(&ler("tarefas.json"));
        let notas = ler("notas.txt");
        let primeira = notas.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty());
        self.l.nota = primeira.unwrap_or_default().chars().take(80).collect();
    }

    pub fn outra_foto(&self) {
        let (pasta, atual, lado) = self.fotos.clone();
        if lado > 0 {
            crate::fotos::proxima(pasta, atual, lado);
        }
    }
    fn ler_mundo(&mut self) {
        const NOMES: [&str; 3] = ["Eastern Standard Time", "GMT Standard Time", "Tokyo Standard Time"];
        let fusos = self.fusos.get_or_insert_with(|| {
            let mut achados = [None; 3];
            let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
            for i in 0.. {
                if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
                    break;
                }
                let n = z.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(z.TimeZoneKeyName.len());
                let nome = String::from_utf16_lossy(&z.TimeZoneKeyName[..n]);
                if let Some(q) = NOMES.iter().position(|x| *x == nome) {
                    achados[q] = Some(z);
                }
            }
            achados
        });
        let agora = unsafe { GetSystemTime() };
        for (hora, fuso) in self.l.mundo.iter_mut().zip(fusos) {
            let mut la = SYSTEMTIME::default();
            if let Some(f) = fuso {
                if unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(f), &agora, &mut la) }.is_ok() {
                    *hora = (la.wHour, la.wMinute);
                }
            }
        }
    }

    // ---------------------------------------------------------------- clima

    pub fn cidade(&mut self, c: &str) {
        if self.cidade != c.trim() {
            self.cidade = c.trim().to_string();
            self.clima_em = None;
            self.l.clima = Clima::Buscando;
            self.lidos.remove("clima");
        }
    }
    pub fn clima(&mut self, cidade: &str, c: Clima) {
        if cidade != self.cidade {
            return; // trocaram de cidade enquanto a resposta vinha
        }
        // Sem conexão: tenta de novo daqui a um minuto, e mostra o que já sabia
        if c == Clima::SemConexao {
            self.clima_em = None;
            if matches!(self.l.clima, Clima::Pronto { .. }) {
                return;
            }
        }
        self.l.clima = c;
        self.l.horas = HORAS.lock().unwrap_or_else(|x| x.into_inner()).clone();
        self.l.sol = CEU.lock().unwrap_or_else(|x| x.into_inner()).as_ref().filter(|c| c.0 == cidade).and_then(|c| c.2 .1);
    }
    /// As listas públicas da Epic e da Steam, que não pedem conta. De seis em seis horas; sem conexão, em dez minutos.
    fn buscar_ofertas(&mut self) {
        if self.ofertas_em.is_some_and(|q| Instant::now() < q) {
            return;
        }
        self.ofertas_em = Some(Instant::now() + Duration::from_secs(6 * 3600 - 30));
        thread::spawn(|| enviar(Evento::Dock(NoDock::Ofertas(ofertas()))));
    }
    pub fn chegaram_ofertas(&mut self, o: Option<Ofertas>) {
        match o {
            Some(o) => {
                self.l.gratis = Some(o.gratis.iter().map(|j| j.nome.clone()).collect());
                self.ofertas = o;
            }
            None => self.ofertas_em = Some(Instant::now() + Duration::from_secs(570)),
        }
    }
    /// Pelo Open-Meteo, que não pede conta: só o nome da cidade sai do PC. De meia em meia hora.
    fn buscar_clima(&mut self) {
        if self.cidade.is_empty() {
            self.l.clima = Clima::SemCidade;
            return;
        }
        if self.clima_em.is_some_and(|q| q.elapsed() < Duration::from_secs(1770)) {
            return;
        }
        self.clima_em = Some(Instant::now());
        let cidade = self.cidade.clone();
        thread::spawn(move || enviar(Evento::Dock(NoDock::Clima(cidade.clone(), clima_de(&cidade).map_or(Clima::SemConexao, |c| c.0)))));
    }
}
impl Drop for Leitor {
    fn drop(&mut self) {
        crate::uso::gravar();
    }
}

fn ofertas() -> Option<Ofertas> {
    let t = unsafe { GetSystemTime() };
    let agora = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let epic = baixar(
        w!("store-site-backend-static.ak.epicgames.com"),
        "/freeGamesPromotions?locale=pt-BR&country=BR&allowCountries=BR",
    )?;
    let (gratis, logo) = nucleo::gratis::da_epic(&epic, &agora)?;
    let steam = baixar(w!("store.steampowered.com"), "/api/featuredcategories?cc=br&l=brazilian");
    Some(Ofertas {
        gratis,
        logo,
        steam: steam.and_then(|j| nucleo::gratis::da_steam(&j)).unwrap_or_default(),
    })
}

/// O tempo, e a que horas o sol nasce e se põe.
type Ceu = (Clima, Option<(u32, u32)>);
/// O tempo de hora em hora, da última resposta.
static HORAS: Mutex<Vec<(u16, u16, f64, i64)>> = Mutex::new(vec![]);
static CEU: Mutex<Option<(String, Instant, Ceu)>> = Mutex::new(None);

/// Para o painel da ilha: o que já se sabe da cidade. Se for velho, busca e avisa por `Evento::Rapido`.
pub fn ceu(cidade: &str) -> Ceu {
    let cidade = cidade.trim().to_string();
    if cidade.is_empty() {
        return (Clima::SemCidade, None);
    }
    let guardado = CEU.lock().unwrap_or_else(|x| x.into_inner()).clone().filter(|c| c.0 == cidade);
    if guardado.as_ref().is_none_or(|c| c.1.elapsed() > Duration::from_secs(1770)) {
        thread::spawn(move || {
            let (clima, sol) = clima_de(&cidade).unwrap_or((Clima::SemConexao, None));
            enviar(Evento::Rapido(crate::rapido::Novidade::Ceu(clima, sol)));
        });
    }
    guardado.map_or((Clima::Buscando, None), |c| c.2)
}
fn clima_de(cidade: &str) -> Option<Ceu> {
    let lugar = baixar(
        w!("geocoding-api.open-meteo.com"),
        &format!("/v1/search?count=1&language=pt&name={}", codificar(cidade)),
    )?;
    let Some((lat, lon, nome)) = ler_lugar(&lugar)? else {
        return Some((Clima::NaoAchei, None));
    };
    let pedido = format!(
        "/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,sunrise,sunset&hourly=temperature_2m,weather_code&timezone=auto&forecast_days=2"
    );
    let resposta = baixar(w!("api.open-meteo.com"), &pedido)?;
    let achado = (ler_tempo(&resposta, nome)?, nucleo::ceu::ler_sol(&resposta));
    *HORAS.lock().unwrap_or_else(|x| x.into_inner()) = ler_horas(&resposta);
    *CEU.lock().unwrap_or_else(|x| x.into_inner()) = Some((cidade.to_string(), Instant::now(), achado.clone()));
    Some(achado)
}
/// Uma página por HTTPS, em texto.
pub fn baixar(servidor: impl Param<PCWSTR>, caminho: &str) -> Option<String> {
    String::from_utf8(baixar_bytes(servidor, caminho, 1_500_000)?).ok()
}
/// Qualquer arquivo por HTTPS. O que passar de `maior` é cortado.
pub fn baixar_bytes(servidor: impl Param<PCWSTR>, caminho: &str, maior: usize) -> Option<Vec<u8>> {
    struct Aberto(*mut core::ffi::c_void);
    impl Drop for Aberto {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let abrir = |h: *mut core::ffi::c_void| (!h.is_null()).then_some(Aberto(h));
    unsafe {
        let sessao = abrir(WinHttpOpen(w!("Ilha"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(sessao.0, 15_000, 15_000, 15_000, 15_000).ok()?;
        let conexao = abrir(WinHttpConnect(sessao.0, servidor, 443, 0))?;
        let pedido = abrir(WinHttpOpenRequest(
            conexao.0,
            w!("GET"),
            &HSTRING::from(caminho),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(pedido.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(pedido.0, std::ptr::null_mut()).ok()?;
        let mut tudo = vec![];
        let mut parte = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(pedido.0, parte.as_mut_ptr() as _, parte.len() as u32, &mut n).ok()?;
            if n == 0 || tudo.len() > maior {
                break;
            }
            tudo.extend_from_slice(&parte[..n as usize]);
        }
        Some(tudo)
    }
}

/// Contar os arquivos de uma lixeira cheia demora: fica fora da thread da tela.
pub fn ler_lixeira() {
    thread::spawn(|| {
        let mut i = SHQUERYRBINFO {
            cbSize: size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        let r = unsafe { SHQueryRecycleBinW(None, &mut i) };
        let quantos = i.i64NumItems;
        enviar(Evento::Dock(NoDock::Lixeira(r.is_ok().then_some(quantos))));
    });
}

/// Bytes recebidos e enviados desde que o PC ligou, só pelas placas de verdade: as virtuais contariam tudo de novo.
fn trafego() -> (u64, u64) {
    unsafe {
        let mut tabela = std::ptr::null_mut();
        if GetIfTable2(&mut tabela).is_err() || tabela.is_null() {
            return (0, 0);
        }
        let linhas = std::slice::from_raw_parts((*tabela).Table.as_ptr(), (*tabela).NumEntries as usize);
        const DE_VERDADE: u8 = 1; // HardwareInterface, o primeiro bit
        let total = linhas
            .iter()
            .filter(|l| l.OperStatus == IfOperStatusUp && l.InterfaceAndOperStatusFlags._bitfield & DE_VERDADE != 0)
            .fold((0, 0), |t, l| (t.0 + l.InOctets, t.1 + l.OutOctets));
        FreeMibTable(tabela as _);
        total
    }
}
/// Troca o plano de energia e devolve se ficou o de alto desempenho.
pub fn definir_plano(alto: bool) -> bool {
    let plano = if alto { PLANO_ALTO } else { PLANO_EQUILIBRADO };
    match unsafe { PowerSetActiveScheme(None, Some(&plano)) }.ok() {
        Ok(()) => alto,
        Err(e) => {
            util::anotar(&format!("plano de energia: {e}"));
            !alto
        }
    }
}
pub fn alto_desempenho() -> bool {
    plano() == Some(PLANO_ALTO)
}
fn plano() -> Option<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut p).ok().ok()?;
        let plano = (!p.is_null()).then(|| *p);
        LocalFree(Some(HLOCAL(p as _)));
        plano
    }
}
