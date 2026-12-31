//! Leva uma janela pela tela, tirada da prévia do dock ou do botão da barra. É a janela de verdade que acompanha o mouse.
//!
//! Roda numa thread só dela, que existe enquanto o botão está apertado e anda no ritmo da tela.
use crate::evento::{enviar, Evento};
use crate::janelas::{mouse, tela_em};
use crate::voo::{self, Palco};
use crate::{abertas, mosaico, util};
use nucleo::levar::*;
use smooth_motion::Spring;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ATIVO: AtomicBool = AtomicBool::new(false);
static RITMO: AtomicU32 = AtomicU32::new(0);

/// Enquanto isso, nem o mosaico nem as animações mexem nas janelas.
pub fn levando() -> bool {
    ATIVO.load(SeqCst)
}
fn apertado(t: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(t.0 as i32) < 0 }
}
/// O botão principal, mesmo para quem usa o mouse na mão esquerda.
pub fn segurando() -> bool {
    apertado(if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON })
}
/// Quanto dura a animação de crescer, em milissegundos; 0 sem ela.
pub fn animar(ms: u32) {
    RITMO.store(ms, SeqCst);
}
/// O que a pessoa puxou.
pub struct Puxada {
    pub janela: isize,
    /// Em que parte da largura ela pegou, de 0 a 1.
    pub ao_lado: f32,
    /// O lugar da miniatura na tela; sem uma, a imagem nasce no mouse.
    pub de: Option<[f32; 4]>,
}
pub fn levar(p: Puxada) {
    if !segurando() || ATIVO.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = andar(&p) {
            // As de administrador não deixam: pelo menos aparecem
            util::anotar(&format!("não deu para levar a janela: {e}"));
            abertas::ativar(p.janela);
        }
        ATIVO.store(false, SeqCst);
        enviar(Evento::Arrumaram); // o mosaico esperou por isto
    });
}

/// A imagem que cresce da miniatura até o tamanho da janela, por cima de tudo.
struct Imagem {
    palco: Palco,
    imagem: voo::Imagem,
    canto: (i32, i32),
    subida: Subida,
    mola: Spring,
    fim: f32,
    inicio: Instant,
    /// Nasceu no mouse, sem miniatura: aparece aos poucos.
    do_nada: bool,
}
impl Imagem {
    /// `tamanho`: o da janela quando voltar.
    fn nova(p: &Puxada, (w, h): (i32, i32), pega: Pega, escala: f32) -> Option<Imagem> {
        let ms = RITMO.load(SeqCst);
        if ms == 0 {
            return None;
        }
        let palco = unsafe { Palco::novo(w!("Janela sendo levada")) }.ok()?;
        let Some(imagem) = (unsafe { palco.imagem(p.janela) }) else {
            let _ = unsafe { DestroyWindow(palco.janela) };
            return None;
        };
        let (x, y) = mouse();
        let (tw, th) = imagem.tamanho;
        let (wf, hf) = (w as f32, h as f32);
        let metade = 80.0 * escala;
        let lugar = p.de.unwrap_or([x as f32 - metade, y as f32 - metade, metade * 2.0, metade * 2.0]);
        let de = dentro(lugar, (tw, th));
        // A imagem vem sem as bordas invisíveis da janela. Se ela estava maximizada, o tamanho é outro: usa o normal.
        let mesma = (0.0..40.0 * escala).contains(&(wf - tw)) && (0.0..40.0 * escala).contains(&(hf - th));
        let ate = if mesma { (tw, th) } else { (wf - 14.0 * escala, hf - 7.0 * escala) };
        let borda = (wf - ate.0) / 2.0;
        let parte = |v: f32| v.clamp(0.0, 1.0);
        let mut i = Imagem {
            canto: unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) },
            subida: Subida {
                de: (de[2], de[3]),
                ate,
                pegou: (parte((x as f32 - de[0]) / de[2]), parte((y as f32 - de[1]) / de[3])),
                fica: ((wf * pega.ao_lado - borda) / ate.0, pega.abaixo as f32 / ate.1),
            },
            mola: Spring::new((6600.0 / ms as f32).clamp(17.0, 27.0), 0.8),
            fim: 0.0,
            inicio: Instant::now(),
            do_nada: p.de.is_none(),
            palco,
            imagem,
        };
        if th < hf * 0.3 && !mesma {
            return None; // minimizada desde que nasceu: o Windows só tem a barra de título dela
        }
        let fim = i.mola.settle(0.02);
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let _ = SetWindowPos(i.palco.janela, Some(HWND_TOPMOST), i.canto.0, i.canto.1, w, h, SWP_NOACTIVATE);
            i.por((x, y), 1.0);
            let _ = ShowWindow(i.palco.janela, SW_SHOWNOACTIVATE);
        }
        i.fim = fim;
        i.inicio = Instant::now();
        Some(i)
    }
    fn cresceu(&self) -> bool {
        self.inicio.elapsed().as_secs_f32() >= self.fim
    }
    fn por(&self, ponto: (i32, i32), forca: f32) {
        let t = self.inicio.elapsed().as_secs_f32();
        let quanto = if t < self.fim { self.mola.sample(0.0, 0.0, 1.0, t).0 } else { 1.0 };
        let forca = if self.do_nada { forca * (t / 0.09).min(1.0) } else { forca };
        let [x, y, w, h] = self.subida.em(ponto, quanto);
        unsafe {
            self.palco.por(&self.imagem, [x - self.canto.0 as f32, y - self.canto.1 as f32, w, h], forca);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}
impl Drop for Imagem {
    fn drop(&mut self) {
        unsafe {
            let _ = ShowWindow(self.palco.janela, SW_HIDE);
            self.palco.tirar(&self.imagem);
            let _ = DestroyWindow(self.palco.janela);
        }
    }
}

fn andar(p: &Puxada) -> Result<()> {
    let h = p.janela;
    let j = HWND(h as _);
    let mut antes = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowPlacement(j, &mut antes)?;
        // Não muda nada: só pergunta se o Windows deixa, antes de começar a animação
        SetWindowPos(j, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS)?;
    }
    let minimizada = unsafe { IsIconic(j) }.as_bool();
    let escala = tela_em(mouse()).0.escala;
    let pega = pega(p.ao_lado, escala);
    let r = antes.rcNormalPosition;
    let (w, a) = (r.right - r.left, r.bottom - r.top);
    // Volta no tamanho normal, já embaixo do mouse. Este retângulo conta a partir da área livre da tela.
    let voltar = |ponto: (i32, i32)| {
        let (x, y) = canto(ponto, w, pega);
        let (tela, livre) = tela_em(ponto);
        let (x, y) = (x - (livre.0 - tela.area.0), y - (livre.1 - tela.area.1));
        let volta = WINDOWPLACEMENT {
            flags: WPF_ASYNCWINDOWPLACEMENT,
            showCmd: SW_SHOWNORMAL.0 as u32,
            rcNormalPosition: RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + a,
            },
            ..antes
        };
        unsafe { SetWindowPlacement(j, &volta) }
    };

    let mut imagem = Imagem::nova(p, (w, a), pega, escala);
    let mut voltou = false;
    let mut pronta_em: Option<Instant> = None;
    let mut ultimo = None;
    let mut solta: Option<(Instant, (i32, i32))> = None;
    let ponto = loop {
        let ponto = solta.map_or_else(mouse, |s| s.1);
        if solta.is_none() {
            if apertado(VK_ESCAPE) {
                if !voltou {
                    return Ok(()); // a janela ainda nem saiu do lugar
                }
                let como = if minimizada { SW_SHOWMINNOACTIVE.0 as u32 } else { antes.showCmd };
                let de_volta = WINDOWPLACEMENT {
                    flags: antes.flags | WPF_ASYNCWINDOWPLACEMENT,
                    showCmd: como,
                    ..antes
                };
                return unsafe { SetWindowPlacement(j, &de_volta) };
            }
            if !segurando() {
                solta = Some((Instant::now(), ponto)); // quem solta rápido ainda vê a animação terminar
            }
        }
        if !unsafe { IsWindow(Some(j)) }.as_bool() {
            return Ok(());
        }
        // A de verdade aparece embaixo da imagem, quando esta já tem o tamanho dela
        if !voltou && imagem.as_ref().is_none_or(|i| i.cresceu()) {
            voltar(ponto)?;
            voltou = true;
        }
        if voltou && pronta(j) {
            if pronta_em.is_none() {
                pronta_em = Some(Instant::now());
                let _ = unsafe { SetForegroundWindow(j) };
            }
            if ultimo != Some(ponto) {
                ultimo = Some(ponto);
                por(j, canto(ponto, largura(j), pega));
            }
        }
        if let Some(i) = &imagem {
            // Um instante para o programa se desenhar, e a imagem some
            let forca = 1.0 - pronta_em.map_or(0.0, |q| (q.elapsed().as_secs_f32() - 0.05) / 0.11).max(0.0);
            if forca > 0.0 {
                i.por(ponto, forca);
            } else {
                imagem = None;
            }
        }
        if let Some((quando, _)) = solta {
            if pronta_em.is_some() && imagem.is_none() {
                break ponto;
            }
            if quando.elapsed() > Duration::from_secs(3) {
                abertas::ativar(h); // um programa travado
                return Ok(());
            }
        }
        // Espera a próxima imagem da tela: acompanha 60, 144 ou 240 Hz sem gastar mais que isso
        let inicio = Instant::now();
        if unsafe { DwmFlush() }.is_err() || inicio.elapsed() < Duration::from_millis(1) {
            std::thread::sleep(Duration::from_millis(4));
        }
    };

    let (tela, livre) = tela_em(ponto);
    let redimensiona = unsafe { GetWindowLongPtrW(j, GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0;
    let lugar = ao_alcance(canto(ponto, largura(j), pega), livre, tela.escala);
    match encaixe(ponto, tela.area) {
        Encaixe::Maximizar if redimensiona => {
            por(j, lugar); // para maximizar nesta tela
            let _ = unsafe { ShowWindowAsync(j, SW_MAXIMIZE) };
        }
        e @ (Encaixe::Esquerda | Encaixe::Direita) if redimensiona => mosaico::posicionar(h, metade(livre, e == Encaixe::Esquerda)),
        _ => por(j, lugar),
    }
    Ok(())
}
/// Já saiu do dock e está no tamanho normal?
fn pronta(j: HWND) -> bool {
    unsafe { !IsIconic(j).as_bool() && !IsZoomed(j).as_bool() }
}
fn largura(j: HWND) -> i32 {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(j, &mut r) };
    r.right - r.left
}
fn por(j: HWND, (x, y): (i32, i32)) {
    let _ = unsafe { SetWindowPos(j, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
}
