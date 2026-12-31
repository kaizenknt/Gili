//! A prévia das janelas de um app, em cima do dock. As imagens são ao vivo e quem as desenha é o Windows.
//! A janela só existe enquanto a prévia está aberta.
use crate::evento::{enviar, Evento, NaPrevia};
use crate::levar::Puxada;
use nucleo::dock::{som_da_previa, CoresDoDock, TITULO_DA_PREVIA};
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Backdrop, Gfx, Glass, GlassStyle, Layer, Shape, TextStyle, Thumbs};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// De quem é a prévia e as janelas mostradas: número, título e lugar no painel.
#[derive(Clone, PartialEq)]
pub struct Mostra {
    pub chave: String,
    pub janelas: Vec<(isize, String, Rect)>,
    /// O volume do programa e se está mudo, quando ele usa o som.
    pub som: Option<(f32, bool)>,
}
pub struct Previa {
    janela: HWND,
    _alvo: DesktopWindowTarget,
    vidro: Glass,
    camada: Layer,
    imagens: Thumbs,
    k: f32,
    tamanho: (f32, f32),
    cores: CoresDoDock,
    pub mostra: Mostra,
    /// A janela embaixo do mouse, e se é no "x" dela.
    sobre: Option<(usize, bool)>,
    /// A janela em que o botão do mouse desceu, em que parte da largura dela e em que ponto.
    aperto: Option<(isize, f32, (i32, i32))>,
    /// O botão do mouse desceu na trilha do volume.
    deslizando: bool,
}

thread_local!(static DENTRO: Cell<bool> = const { Cell::new(false) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
    let avisar = |e| enviar(Evento::Previa(e));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !DENTRO.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            avisar(NaPrevia::MouseMexeu(x, y));
        }
        WM_MOUSELEAVE => {
            DENTRO.set(false);
            avisar(NaPrevia::MouseSaiu);
        }
        WM_LBUTTONDOWN => avisar(NaPrevia::Apertou(x, y)),
        WM_LBUTTONUP => avisar(NaPrevia::Clicou(x, y)),
        WM_MBUTTONUP => avisar(NaPrevia::Fechar(x, y)),
        WM_MOUSEWHEEL => avisar(NaPrevia::Roda((w.0 >> 16) as u16 as i16 as i32)),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

fn botao_de_fechar(r: Rect) -> Rect {
    rect(r.right() - 26.0, r.y + 2.0, 24.0, 24.0)
}

impl Previa {
    /// `canto` e `tamanho`: onde o painel fica, em pixels da tela e em unidades do dock.
    pub fn nova(gfx: &Rc<Gfx>, canto: (i32, i32), tamanho: (f32, f32), k: f32, cores: CoresDoDock, transparente: bool, mostra: Mostra) -> Result<Previa> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Previa");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let (w, h) = ((tamanho.0 * k).ceil(), (tamanho.1 * k).ceil());
            let j = CreateWindowExW(
                ex,
                classe,
                w!("Prévia"),
                WS_POPUP,
                canto.0,
                canto.1,
                w as i32,
                h as i32,
                None,
                None,
                Some(instancia.into()),
                None,
            )?;
            DENTRO.set(false);
            let sim = BOOL(1);
            for atributo in [DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_EXCLUDED_FROM_PEEK] {
                let _ = DwmSetWindowAttribute(j, atributo, &sim as *const _ as _, 4);
            }
            let partes = || -> Result<_> {
                // Sem "por cima de tudo": esse lugar é das imagens
                let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(j, false)?;
                let vidro = Glass::new(gfx, (w, h))?;
                let camada = gfx.layer()?;
                vidro.content.Children()?.InsertAtTop(&camada.visual)?;
                alvo.SetRoot(&vidro.root)?;
                let mut p = Palette::new(!cores.claro, cores.destaque, 0.5);
                p.tint = (cores.fundo, cores.fundo);
                p.solid = cores.fundo.alpha(1.0);
                p.rim = cores.borda;
                let fundo = if transparente { Backdrop::Live } else { Backdrop::Solid };
                vidro.style(&GlassStyle::new(gfx, fundo, k, 0.0)?, &p)?;
                let forma = Shape {
                    rect: rect(0.0, 0.0, w, h),
                    radius: 14.0 * k,
                };
                vidro.move_to(forma, None)?;
                Ok((alvo, vidro, camada))
            };
            let (alvo, vidro, camada) = partes().inspect_err(|_| {
                let _ = DestroyWindow(j);
            })?;
            let mut p = Previa {
                janela: j,
                _alvo: alvo,
                vidro,
                camada,
                imagens: Thumbs::new(j.0 as isize),
                k,
                tamanho,
                cores,
                mostra,
                sobre: None,
                aperto: None,
                deslizando: false,
            };
            p.pintar()?;
            p.vidro.show()?;
            fade(&p.vidro.root, Some(0.0), 1.0, Duration::from_millis(130), Duration::ZERO)?;
            go(&p.vidro.root, h!("Offset.Y"), Some(8.0 * k), 0.0, Some(Spring::new(26.0, 1.0)), Duration::ZERO)?;
            let _ = ShowWindow(j, SW_SHOWNOACTIVATE);
            p.imagens_no_lugar();
            Ok(p)
        }
    }
    fn lugar_da_imagem(&self, r: &Rect) -> Rect {
        rect(r.x + 4.0, r.y + TITULO_DA_PREVIA, r.w - 8.0, r.h - TITULO_DA_PREVIA - 4.0).scale(self.k)
    }
    fn imagens_no_lugar(&mut self) {
        let lista: Vec<_> = self.mostra.janelas.iter().map(|j| (j.0, self.lugar_da_imagem(&j.2))).collect();
        self.imagens.show(&lista, 6.0 * self.k);
    }
    fn pintar(&mut self) -> Result<()> {
        let (c, sobre) = (self.cores, self.sobre);
        let (janelas, som, medida) = (&self.mostra.janelas, self.mostra.som, self.tamanho);
        self.camada.paint(self.tamanho.0, self.tamanho.1, self.k, |p| {
            for (i, (_, titulo, r)) in janelas.iter().enumerate() {
                let aqui = sobre.filter(|s| s.0 == i);
                if aqui.is_some() {
                    p.fill(*r, 9.0, c.ladrilho);
                }
                let estilo = TextStyle {
                    size: 12.0,
                    weight: 500,
                    align: Align::Left,
                    color: c.texto,
                    wrap: false,
                };
                let largura = r.w - 16.0 - if aqui.is_some() { 24.0 } else { 0.0 };
                p.text(titulo, rect(r.x + 8.0, r.y, largura, TITULO_DA_PREVIA), estilo);
                if let Some((_, no_x)) = aqui {
                    let x = botao_de_fechar(*r);
                    if no_x {
                        p.fill(x, 6.0, smooth_shapes::color::rgb(0xE5484D));
                    }
                    p.icon('\u{E8BB}', x, 10.0, if no_x { Color::WHITE } else { c.texto });
                }
            }
            let Some((nivel, mudo)) = som else { return };
            let (botao, t) = som_da_previa(medida);
            let forca = if mudo { 0.4 } else { 1.0 };
            p.icon(if mudo { '\u{E74F}' } else { '\u{E767}' }, botao, 15.0, c.texto.alpha(forca));
            p.fill(t, 2.5, c.texto.alpha(0.2));
            let cheio = t.w * nivel;
            p.fill(rect(t.x, t.y, cheio.max(t.h), t.h), 2.5, if mudo { c.sutil } else { c.destaque });
            p.circle(t.x + cheio, t.cy(), 6.5, Color::WHITE);
            p.circle(t.x + cheio, t.cy(), 3.0, c.destaque);
            let estilo = TextStyle {
                size: 12.0,
                weight: 400,
                align: Align::Right,
                color: c.texto,
                wrap: false,
            };
            p.text(&format!("{:.0}%", nivel * 100.0), rect(medida.0 - 56.0, botao.y, 44.0, 28.0), estilo);
        })
    }
    /// O que o mouse fez no volume. `None`: não era com ele. Senão, o volume novo, se mudou.
    pub fn no_som(&mut self, e: &NaPrevia) -> Option<Option<(f32, bool)>> {
        let (nivel, mudo) = self.mostra.som?;
        let (botao, t) = som_da_previa(self.tamanho);
        let em = |x: i32, y: i32| (x as f32 / self.k, y as f32 / self.k);
        let nivel_em = |x: i32| (((x as f32 / self.k) - t.x) / t.w).clamp(0.0, 1.0);
        let novo = match *e {
            NaPrevia::Apertou(x, y) if botao.contains(em(x, y).0, em(x, y).1) => Some((nivel, !mudo)),
            NaPrevia::Apertou(x, y) if t.inset(-8.0, -12.0).contains(em(x, y).0, em(x, y).1) => {
                self.deslizando = true;
                Some((nivel_em(x), false))
            }
            NaPrevia::MouseMexeu(x, _) if self.deslizando => Some((nivel_em(x), false)),
            NaPrevia::Clicou(..) if std::mem::take(&mut self.deslizando) => None,
            NaPrevia::MouseSaiu => {
                self.deslizando = false;
                return None;
            }
            NaPrevia::Roda(q) => Some(((nivel + q as f32 / 120.0 * 0.04).clamp(0.0, 1.0), false)),
            _ => return None,
        };
        Some(novo)
    }
    pub fn mudar_som(&mut self, novo: (f32, bool)) -> Result<()> {
        self.mostra.som = Some(novo);
        self.pintar()
    }
    fn em(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        let i = self.mostra.janelas.iter().position(|j| j.2.contains(x, y))?;
        Some((i, botao_de_fechar(self.mostra.janelas[i].2).contains(x, y)))
    }
    /// As mesmas janelas com outro título: só o texto muda, sem piscar. Devolve se bastou.
    pub fn atualizar(&mut self, nova: &Mostra) -> Result<bool> {
        let mesmas = |a: &Mostra, b: &Mostra| {
            a.chave == b.chave
                && a.som.is_some() == b.som.is_some()
                && a.janelas.len() == b.janelas.len()
                && a.janelas.iter().zip(&b.janelas).all(|(a, b)| (a.0, a.2) == (b.0, b.2))
        };
        if !mesmas(&self.mostra, nova) {
            return Ok(false);
        }
        if self.mostra != *nova {
            self.mostra = nova.clone();
            self.pintar()?;
        }
        Ok(true)
    }
    pub fn passar(&mut self, ponto: Option<(i32, i32)>) -> Result<()> {
        let sobre = ponto.and_then(|(x, y)| self.em(x, y));
        if std::mem::replace(&mut self.sobre, sobre) != sobre {
            return self.pintar();
        }
        Ok(())
    }
    pub fn apertar(&mut self, x: i32, y: i32) {
        self.aperto = self.em(x, y).filter(|a| !a.1).map(|(i, _)| {
            let (h, _, r) = &self.mostra.janelas[i];
            (*h, (x as f32 / self.k - r.x) / r.w, (x, y))
        });
    }
    /// A janela que a pessoa está puxando para fora, e por onde. `ponto`: `None` quando o mouse já saiu da prévia.
    pub fn puxou(&mut self, ponto: Option<(i32, i32)>) -> Option<Puxada> {
        let (h, ao_lado, (x, y)) = self.aperto?;
        let longe = ponto.is_none_or(|p| (p.0 - x).abs().max((p.1 - y).abs()) as f32 >= 8.0 * self.k);
        if !longe {
            return None;
        }
        self.aperto = None;
        let r = self.mostra.janelas.iter().find(|j| j.0 == h).map(|j| self.lugar_da_imagem(&j.2))?;
        let mut q = RECT::default();
        unsafe { GetWindowRect(self.janela, &mut q).ok()? };
        crate::levar::segurando().then_some(Puxada {
            janela: h,
            ao_lado,
            de: Some([q.left as f32 + r.x, q.top as f32 + r.y, r.w, r.h]),
        })
    }
    /// A janela num ponto, e se o ponto é o "x" dela.
    pub fn janela_em(&self, x: i32, y: i32) -> Option<(isize, bool)> {
        self.em(x, y).map(|(i, no_x)| (self.mostra.janelas[i].0, no_x))
    }
}
impl Drop for Previa {
    fn drop(&mut self) {
        self.imagens.clear();
        unsafe {
            let _ = DestroyWindow(self.janela);
        }
    }
}
