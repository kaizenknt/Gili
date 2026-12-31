//! Guarda onde cada janela está e devolve tudo com um clique, abrindo os programas que estiverem fechados.
use crate::evento::{enviar, Evento};
use crate::janelas::{telas, Item};
use crate::mosaico::{posicionar, visivel};
use crate::{abertas, animar, programas, util};
use nucleo::arrumacao::*;
use nucleo::estado::Area;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

// Números no menu da ilha
const USAR: usize = 6000;
const APAGAR: usize = 6100;
const GUARDAR: usize = 6200;
/// Até quando espera um programa abrir, e o tempo que ele tem para se ajeitar antes de ser movido.
const ESPERA: Duration = Duration::from_secs(40);
const ASSENTAR: Duration = Duration::from_millis(700);

fn arquivo() -> PathBuf {
    util::pasta().join("arrumacoes.json")
}
fn guardadas() -> Vec<Arrumacao> {
    ler(&std::fs::read_to_string(arquivo()).unwrap_or_default())
}
fn dizer(recado: String) {
    util::anotar(&format!("arrumação: {recado}"));
    enviar(Evento::Organizou(recado));
}

pub fn itens() -> Item {
    let l = guardadas();
    let nomes = |base: usize| {
        l.iter()
            .enumerate()
            .map(move |(i, a)| Item::Texto(base + i, a.nome.clone(), false))
            .collect::<Vec<_>>()
    };
    let mut itens = nomes(USAR);
    if !l.is_empty() {
        itens.push(Item::Linha);
    }
    itens.push(Item::Opcao(GUARDAR, "Guardar como está agora", true));
    if !l.is_empty() {
        itens.push(Item::Grupo("Apagar", nomes(APAGAR)));
    }
    Item::Grupo("Arrumações de janelas", itens)
}
/// Devolve se o número era de um dos nossos.
pub fn escolher(id: usize) -> bool {
    let mut l = guardadas();
    match id {
        GUARDAR => return guardar(l),
        USAR..APAGAR if id - USAR < l.len() => usar(l.swap_remove(id - USAR)),
        APAGAR..GUARDAR if id - APAGAR < l.len() => {
            l.remove(id - APAGAR);
            gravar_todas(&l);
        }
        _ => return false,
    }
    true
}
fn gravar_todas(l: &[Arrumacao]) -> bool {
    let r = std::fs::write(arquivo(), gravar(l));
    if let Err(e) = &r {
        util::anotar(&format!("não gravei as arrumações: {e}"));
    }
    r.is_ok()
}
fn jeito(h: isize) -> Jeito {
    let j = HWND(h as _);
    unsafe {
        match () {
            _ if IsIconic(j).as_bool() => Jeito::Minimizada,
            _ if IsZoomed(j).as_bool() => Jeito::Maximizada,
            _ => Jeito::Normal,
        }
    }
}
/// Para uma maximizada, o que importa é em que monitor ela está.
fn area(h: isize, jeito: Jeito) -> Area {
    if jeito == Jeito::Minimizada {
        if let Some(([x, y, w, a], _)) = animar::onde_estava(h) {
            return (x as i32, y as i32, (x + w) as i32, (y + a) as i32);
        }
    }
    let r = visivel(h);
    (r.left, r.top, r.right, r.bottom)
}
fn guardar(mut l: Vec<Arrumacao>) -> bool {
    let abertas = abertas::listar();
    if abertas.is_empty() {
        dizer("Nenhuma janela aberta para guardar".into());
        return true;
    }
    // O nome sai das que estão à vista; minimizadas só se não houver outra
    let nomes = |todas: bool| {
        let quais = abertas.iter().filter(|j| todas || jeito(j.h) != Jeito::Minimizada);
        quais.map(|j| nome_de(&j.caminho, &j.titulo)).collect::<Vec<_>>()
    };
    let a_vista = nomes(false);
    let nova = Arrumacao {
        nome: nome(&if a_vista.is_empty() { nomes(true) } else { a_vista }),
        janelas: abertas
            .iter()
            .map(|j| {
                let jeito = jeito(j.h);
                Lugar {
                    caminho: j.caminho.clone(),
                    titulo: j.titulo.clone(),
                    area: area(j.h, jeito),
                    jeito,
                }
            })
            .collect(),
    };
    let recado = format!("Guardada: {}", nova.nome);
    juntar(&mut l, nova);
    dizer(if gravar_todas(&l) { recado } else { "Não consegui guardar".into() });
    true
}
fn nome_de(caminho: &str, titulo: &str) -> String {
    // Os da Loja têm um endereço no lugar do arquivo, ou rodam todos no mesmo programa; o título diz mais
    if caminho.starts_with("shell:") || caminho.to_lowercase().ends_with(r"\applicationframehost.exe") {
        return titulo.rsplit(" - ").next().unwrap_or(titulo).chars().take(24).collect();
    }
    programas::nome_do_arquivo(caminho)
}

fn por(h: isize, l: &Lugar, monitores: &[Area]) {
    let j = HWND(h as _);
    let agora = jeito(h);
    unsafe {
        if l.jeito == Jeito::Minimizada {
            if agora != Jeito::Minimizada {
                let _ = ShowWindowAsync(j, SW_SHOWMINNOACTIVE);
            }
            return;
        }
        let a = caber(l.area, monitores);
        if l.jeito == Jeito::Maximizada && agora == Jeito::Maximizada && perto(area(h, agora), a) {
            return;
        }
        if agora != Jeito::Normal {
            let _ = ShowWindowAsync(j, SW_SHOWNOACTIVATE);
            // Quem restaura é o programa dela; movida antes disso, voltaria para o lugar velho
            for _ in 0..20 {
                if jeito(h) == Jeito::Normal {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        let (w, h2) = (a.2 - a.0, a.3 - a.1);
        if l.jeito == Jeito::Maximizada {
            // Primeiro para o monitor certo: ela maximiza no que estiver
            posicionar(h, (a.0 + w / 8, a.1 + h2 / 8, w * 3 / 4, h2 * 3 / 4));
            std::thread::sleep(Duration::from_millis(60));
            let _ = ShowWindowAsync(j, SW_MAXIMIZE);
        } else {
            posicionar(h, (a.0, a.1, w, h2));
        }
    }
}
fn perto(a: Area, b: Area) -> bool {
    let d = |x: i32, y: i32| (x - y).abs() < 40;
    d(a.0, b.0) && d(a.1, b.1) && d(a.2, b.2) && d(a.3, b.3)
}

fn usar(a: Arrumacao) {
    // Escolher outra no meio faz a anterior parar
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let vez = VEZ.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || {
        let monitores: Vec<Area> = telas().iter().map(|t| t.area).collect();
        let abertas = || abertas::listar().into_iter().map(|j| (j.h, (j.caminho, j.titulo))).collect::<Vec<_>>();
        let casadas = |lugares: &[Lugar], l: &[(isize, (String, String))]| {
            let quais: Vec<_> = l.iter().map(|x| x.1.clone()).collect();
            casar(lugares, &quais).into_iter().map(|i| i.map(|i| l[i].0)).collect::<Vec<_>>()
        };
        let mut donas = casadas(&a.janelas, &abertas());
        for (l, h) in a.janelas.iter().zip(&donas) {
            if let Some(h) = h {
                por(*h, l, &monitores);
            }
        }
        // A que estava na frente volta para a frente
        let primeira = a.janelas.iter().position(|l| l.jeito != Jeito::Minimizada);
        if let Some(h) = primeira.and_then(|i| donas[i]) {
            abertas::ativar(h);
        }
        let mut abrindo: Vec<&str> = vec![];
        for (l, h) in a.janelas.iter().zip(&donas) {
            if h.is_none() && abre_sozinho(&l.caminho) && !abrindo.iter().any(|c| nucleo::dock::igual(c, &l.caminho)) {
                abrindo.push(&l.caminho);
                util::executar(&l.caminho, "", false);
            }
        }
        dizer(match abrindo.len() {
            0 => a.nome.clone(),
            1 => "Abrindo 1 programa".into(),
            n => format!("Abrindo {n} programas"),
        });
        if abrindo.is_empty() {
            return;
        }
        // Muitos programas mostram uma janela de abertura antes da de verdade: se ela sumir, espera a próxima
        let inicio = Instant::now();
        let mut chegando: Vec<(usize, isize, Instant)> = vec![];
        while inicio.elapsed() < ESPERA {
            std::thread::sleep(Duration::from_millis(400));
            if VEZ.load(SeqCst) != vez {
                return;
            }
            let l = abertas();
            for d in donas.iter_mut() {
                if d.is_some_and(|h| !unsafe { IsWindow(Some(HWND(h as _))) }.as_bool()) {
                    *d = None;
                }
            }
            let livres: Vec<_> = l.into_iter().filter(|x| !donas.contains(&Some(x.0))).collect();
            let faltam: Vec<usize> = (0..donas.len())
                .filter(|i| donas[*i].is_none() && abrindo.iter().any(|c| nucleo::dock::igual(c, &a.janelas[*i].caminho)))
                .collect();
            let lugares: Vec<Lugar> = faltam.iter().map(|i| a.janelas[*i].clone()).collect();
            for (i, h) in faltam.iter().zip(casadas(&lugares, &livres)) {
                if let Some(h) = h {
                    donas[*i] = Some(h);
                    chegando.push((*i, h, Instant::now()));
                }
            }
            chegando.retain(|(i, h, quando)| {
                let ainda = quando.elapsed() < ASSENTAR;
                if !ainda && donas[*i] == Some(*h) {
                    por(*h, &a.janelas[*i], &monitores);
                }
                ainda
            });
        }
    });
}
