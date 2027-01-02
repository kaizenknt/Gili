//! A barra de cima: menu do sistema, programa em uso, rede, som, bateria e relógio.
//! Ela reserva o espaço dela no topo, como a barra de tarefas. Só redesenha quando algo muda.
use crate::desempenho::Medidor;
use crate::evento::{enviar, Evento, NaBarra};
use crate::janelas::{menu, mouse, Item, Tela};
use crate::reserva::{self, Borda};
use crate::util::{self, Comando};
use crate::vigias;
use nucleo::barra::{dispor, CoresDaBarra, Jeito, Medidas, Peca, ALTURA};
use nucleo::rede::Rede;
use nucleo::texto;
use smooth_compose::{Align, Gfx, Layer, Painter, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

const RELOGIO: usize = 1;
const MEDIR: usize = 2;

const M_CENTRAL: usize = 1;
const M_OTIMIZAR: usize = 2;
const M_MIXER: usize = 3;
const M_CONFIGURACOES: usize = 4;
const M_JOGOS: usize = 5;
const M_TAREFAS: usize = 6;
pub const M_BLOQUEAR: usize = 7;
pub const M_SUSPENDER: usize = 8;
pub const M_REINICIAR: usize = 9;
pub const M_DESLIGAR: usize = 10;
const M_ESCURO: usize = 11;

pub struct Barra {
    janela: HWND,
    dicas: HWND,
    gfx: Rc<Gfx>,
    geracao: u64,
    tela: Tela,
    _alvo: DesktopWindowTarget,
    camada: Layer,
    largura: f32,
    cores: CoresDaBarra,
    pecas: Vec<(Peca, Rect)>,
    legendas: Vec<(Rect, String)>,
    sobre: Option<(Peca, bool)>,
    visivel: bool,
    fechou_menu: Option<Instant>,
    app: String,
    relogio: String,
    rede: Rede,
    bateria: Option<(i32, bool)>,
    jeito: Jeito,
    /// Só no Produtividade: quem mede, o processador e a memória em %, e as áreas de trabalho com a de agora.
    medidor: Option<Medidor>,
    uso: (u32, u32),
    areas: (u8, u8),
}

thread_local!(static DENTRO: Cell<bool> = const { Cell::new(false) });

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let x = (l.0 & 0xFFFF) as i16 as i32;
    let avisar = |e| enviar(Evento::Barra(e));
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
            avisar(NaBarra::MouseMexeu(x));
        }
        WM_MOUSELEAVE => {
            DENTRO.set(false);
            avisar(NaBarra::MouseSaiu);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => avisar(NaBarra::Apertou(x)),
        WM_LBUTTONUP => avisar(NaBarra::Soltou(x)),
        WM_RBUTTONUP => avisar(NaBarra::Menu),
        WM_TIMER if w.0 == MEDIR => avisar(NaBarra::Medir),
        // Também quando o PC volta de suspenso ou alguém acerta o relógio
        WM_TIMER | WM_TIMECHANGE => avisar(NaBarra::Relogio),
        WM_POWERBROADCAST => {
            avisar(NaBarra::Relogio);
            return LRESULT(1);
        }
        _ if reserva::mudou_de_lugar(m, w) => avisar(NaBarra::Lugar),
        _ if reserva::explorador_reiniciou(m) => avisar(NaBarra::Registrar),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

impl Barra {
    pub fn nova(gfx: &Rc<Gfx>, tela: Tela, cores: CoresDaBarra, jeito: Jeito) -> Result<Barra> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Barra");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(self::janela),
                hInstance: instancia.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: classe,
                ..Default::default()
            });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let janela = CreateWindowExW(ex, classe, w!("Barra superior"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instancia.into()), None)?;
            DENTRO.set(false);
            let partes = || -> Result<_> {
                let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(janela, true)?;
                let camada = gfx.layer()?;
                alvo.SetRoot(&camada.visual)?;
                Ok((alvo, camada))
            };
            let (alvo, camada) = partes().inspect_err(|_| {
                let _ = DestroyWindow(janela);
            })?;
            let mut b = Barra {
                janela,
                dicas: criar_dicas(janela),
                gfx: gfx.clone(),
                geracao: gfx.generation(),
                tela,
                _alvo: alvo,
                camada,
                largura: 0.0,
                cores,
                pecas: vec![],
                legendas: vec![],
                sobre: None,
                visivel: true,
                fechou_menu: None,
                app: String::new(),
                relogio: String::new(),
                rede: Rede::default(),
                bateria: None,
                jeito,
                medidor: (jeito == Jeito::Estado).then(Medidor::simples),
                uso: (0, 0),
                areas: (1, 0),
            };
            b.medir(true);
            b.registrar()?;
            b.atualizar()?;
            let _ = ShowWindow(janela, SW_SHOWNOACTIVATE);
            Ok(b)
        }
    }
    /// Continua valendo para esta tela e esta placa de vídeo?
    pub fn serve(&self, gfx: &Gfx, tela: Tela, jeito: Jeito) -> bool {
        self.jeito == jeito && self.tela == tela && self.geracao == gfx.generation()
    }

    /// Pede ao Windows para reservar o topo da tela.
    fn registrar(&mut self) -> Result<()> {
        reserva::registrar(self.janela);
        self.posicionar()
    }
    fn posicionar(&mut self) -> Result<()> {
        let altura = (ALTURA * self.tela.escala).round() as i32;
        let (l, t, r, _) = reserva::posicionar(self.janela, Borda::Topo, self.tela.area, altura);
        unsafe { SetWindowPos(self.janela, None, l, t, r - l, altura, SWP_NOACTIVATE | SWP_NOZORDER)? };
        let largura = (r - l) as f32 / self.tela.escala;
        if largura != self.largura {
            self.largura = largura;
            return self.pintar();
        }
        Ok(())
    }

    /// Some em tela cheia.
    pub fn mostrar(&mut self, sim: bool) {
        if std::mem::replace(&mut self.visivel, sim) != sim {
            unsafe {
                let _ = ShowWindow(self.janela, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
            self.medir(sim);
        }
    }
    /// Só mede enquanto alguém pode ver.
    fn medir(&self, sim: bool) {
        unsafe {
            if sim && self.medidor.is_some() {
                SetTimer(Some(self.janela), MEDIR, 2000, None);
            } else {
                let _ = KillTimer(Some(self.janela), MEDIR);
            }
        }
    }
    fn mediu(&mut self) -> Result<()> {
        let Some(m) = &mut self.medidor else { return Ok(()) };
        let u = m.medir();
        let por = |v: Option<f32>| v.unwrap_or(0.0).round() as u32;
        let novo = ((por(u.cpu), por(u.memoria)), util::areas_de_trabalho());
        if novo != (self.uso, self.areas) {
            (self.uso, self.areas) = novo;
            return self.pintar();
        }
        Ok(())
    }
    /// Vai para a área de trabalho clicada.
    pub fn ir_para(&mut self, area: u8) -> Result<()> {
        crate::janelas::andar_areas(area as i32 - self.areas.1 as i32);
        self.areas.1 = area;
        self.pintar()
    }
    pub fn cores(&mut self, c: CoresDaBarra) -> Result<()> {
        if std::mem::replace(&mut self.cores, c) != c {
            return self.pintar();
        }
        Ok(())
    }
    /// `None`: a janela em uso é uma peça nossa, então fica o nome que estava.
    pub fn app(&mut self, nome: Option<String>) -> Result<()> {
        match nome {
            Some(n) if n != self.app => {
                self.app = n;
                self.pintar()
            }
            _ => Ok(()),
        }
    }
    pub fn rede(&mut self, r: &Rede) -> Result<()> {
        if self.rede != *r {
            self.rede = r.clone();
            return self.pintar();
        }
        Ok(())
    }
    /// Relógio e bateria.
    pub fn atualizar(&mut self) -> Result<()> {
        if self.rede.wifi && self.visivel {
            vigias::reler_rede();
        }
        let t = unsafe { GetLocalTime() };
        // O próximo aviso vem logo depois da virada do minuto
        let falta = 60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32).min(59_999);
        unsafe { SetTimer(Some(self.janela), RELOGIO, falta + 30, None) };
        let agora = (texto::data_curta(t.wDayOfWeek, t.wDay, t.wMonth, t.wHour, t.wMinute), vigias::bateria());
        if agora != (std::mem::take(&mut self.relogio), self.bateria) {
            (self.relogio, self.bateria) = agora;
            return self.pintar();
        }
        self.relogio = agora.0;
        Ok(())
    }

    fn peca_em(&self, x: i32) -> Option<Peca> {
        let x = x as f32 / self.tela.escala;
        self.pecas.iter().find(|p| p.0.clicavel() && p.1.contains(x, ALTURA / 2.0)).map(|p| p.0)
    }
    fn destacar(&mut self, s: Option<(Peca, bool)>) -> Result<()> {
        if std::mem::replace(&mut self.sobre, s) != s {
            return self.pintar();
        }
        Ok(())
    }
    /// Devolve o botão que acabou de ser clicado.
    pub fn tratar(&mut self, e: NaBarra) -> Result<Option<Peca>> {
        match e {
            NaBarra::MouseMexeu(x) => {
                let apertado = self.sobre.filter(|s| s.1).map(|s| s.0);
                self.destacar(self.peca_em(x).map(|p| (p, apertado == Some(p))))?;
            }
            NaBarra::MouseSaiu => self.destacar(None)?,
            NaBarra::Apertou(x) => self.destacar(self.peca_em(x).map(|p| (p, true)))?,
            NaBarra::Soltou(x) => {
                let era = self.sobre.filter(|s| s.1).map(|s| s.0);
                let agora = self.peca_em(x);
                self.destacar(agora.map(|p| (p, false)))?;
                return Ok(agora.filter(|p| era == Some(*p)));
            }
            NaBarra::Menu => self.menu_rapido(),
            NaBarra::Lugar => self.posicionar()?,
            NaBarra::Registrar => self.registrar()?,
            NaBarra::Relogio => self.atualizar()?,
            NaBarra::Medir => self.mediu()?,
        }
        Ok(None)
    }
    /// O clique que fecha o menu também chega ao botão; sem isto, o menu abriria de novo.
    pub fn menu_fechou(&self) -> bool {
        self.fechou_menu.is_some_and(|q| q.elapsed() < Duration::from_millis(300))
    }

    fn menu_rapido(&self) {
        let mut itens = vec![
            Item::Chave(M_ESCURO, "Modo escuro", crate::tema::escuro()),
            Item::Opcao(M_JOGOS, "Jogos e desempenho", true),
            Item::Opcao(M_TAREFAS, "Gerenciador de Tarefas", true),
            Item::Opcao(M_CENTRAL, "Central de Personalização", true),
        ];
        itens.extend(crate::monitores::itens(false));
        escolher(menu(self.janela, mouse(), &itens, self.cores.claro));
    }
    pub fn menu_do_sistema(&mut self) -> Result<()> {
        let itens = [
            Item::Opcao(M_CENTRAL, "Central de Personalização", true),
            Item::Opcao(M_OTIMIZAR, "Otimizar o PC", true),
            Item::Opcao(M_MIXER, "Mixer de volume", true),
            Item::Chave(M_ESCURO, "Modo escuro", crate::tema::escuro()),
            Item::Opcao(M_CONFIGURACOES, "Configurações do Windows", true),
            Item::Opcao(M_JOGOS, "Jogos e desempenho", true),
            Item::Opcao(M_TAREFAS, "Gerenciador de Tarefas", true),
            Item::Linha,
            Item::Opcao(M_BLOQUEAR, "Bloquear", true),
            Item::Opcao(M_SUSPENDER, "Suspender", true),
            Item::Opcao(M_REINICIAR, "Reiniciar...", true),
            Item::Opcao(M_DESLIGAR, "Desligar...", true),
        ];
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.janela, &mut r)? };
        let onde = (r.left + (6.0 * self.tela.escala) as i32, r.bottom);
        self.destacar(Some((Peca::Menu, true)))?; // o botão fica aceso enquanto o menu está aberto
        let escolhido = menu(self.janela, onde, &itens, self.cores.claro);
        self.fechou_menu = Some(Instant::now());
        self.destacar(None)?;
        escolher(escolhido);
        Ok(())
    }

    fn pintar(&mut self) -> Result<()> {
        if self.largura <= 0.0 {
            return Ok(()); // ainda sem lugar na tela
        }
        let mut pecas = vec![];
        self.camada.paint(self.largura, ALTURA, self.tela.escala, |p| {
            let bateria = self.bateria.map(|b| format!("{}%", b.0));
            let medidas = Medidas {
                relogio: p.measure(&self.relogio, 13.0, 400).ceil(),
                bateria: bateria.as_ref().map(|b| p.measure(b, 13.0, 400).ceil()),
                app: p.measure(&self.app, 13.0, 600).ceil(),
                uso: p.measure("CPU 100%", 12.0, 400).ceil(),
                areas: self.areas.0,
            };
            pecas = dispor(self.jeito, self.largura, medidas);
            p.fill(rect(0.0, 0.0, self.largura, ALTURA), 0.0, self.cores.fundo);
            let bateria = bateria.as_deref().unwrap_or_default();
            for (peca, r) in &pecas {
                if self.cores.sombra {
                    let sombra = if self.cores.claro { Color::WHITE.alpha(0.35) } else { Color::BLACK.alpha(0.45) };
                    self.pintar_peca(p, *peca, rect(r.x, r.y + 1.0, r.w, r.h), bateria, sombra, true);
                }
                self.pintar_peca(p, *peca, *r, bateria, self.cores.texto, false);
            }
        })?;
        self.pecas = pecas;
        self.legendar();
        Ok(())
    }
    /// `sombra`: só o contorno do texto, para o de verdade ir por cima.
    fn pintar_peca(&self, p: &Painter, peca: Peca, r: Rect, bateria: &str, tinta: Color, sombra: bool) {
        let c = CoresDaBarra { texto: tinta, ..self.cores };
        let texto = |weight, align| TextStyle {
            size: 13.0,
            weight,
            align,
            color: c.texto,
            wrap: false,
        };
        if let Some((_, apertado)) = self.sobre.filter(|s| s.0 == peca && !sombra) {
            p.fill(r.inset(0.0, 3.0), 6.0, if apertado { c.apertado } else { c.sobre });
        }
        let icone = |glifo, cor: Color| p.icon(glifo, r, 14.0, cor);
        match peca {
            Peca::Menu => {
                for (x, y) in [(1.0, 1.0), (8.0, 1.0), (1.0, 8.0), (8.0, 8.0)] {
                    p.fill(rect(r.x + 8.0 + x, r.y + 8.0 + y, 5.0, 5.0), 1.5, c.texto);
                }
            }
            Peca::App => p.text(&self.app, r, texto(600, Align::Left)),
            Peca::Jogos => icone('\u{E7FC}', c.texto),
            Peca::Mixer => icone('\u{E767}', c.texto),
            Peca::Rede => {
                let cor = if self.rede.com_internet() { c.texto } else { c.texto.alpha(0.6) };
                icone(self.rede.glifo(), cor);
            }
            Peca::Bateria => {
                let glifo = if self.bateria.is_some_and(|b| b.1) { '\u{E945}' } else { '\u{E83F}' };
                p.icon(glifo, rect(r.x, r.y, 14.0, r.h), 14.0, c.texto);
                p.text(bateria, rect(r.x + 18.0, r.y, r.w - 18.0 + 1.0, r.h), texto(400, Align::Left));
            }
            Peca::Relogio => p.text(&self.relogio, r, texto(400, Align::Center)),
            Peca::Area(i) => {
                let aqui = i == self.areas.1;
                if aqui {
                    p.fill(rect(r.x + 2.0, r.y + 5.0, r.w - 4.0, r.h - 10.0), 6.0, c.texto.alpha(0.2));
                }
                let cor = if aqui { c.texto } else { c.texto.alpha(0.6) };
                p.text(
                    &(i + 1).to_string(),
                    r,
                    TextStyle {
                        color: cor,
                        ..texto(if aqui { 600 } else { 400 }, Align::Center)
                    },
                );
            }
            Peca::Cpu | Peca::Ram => {
                let (nome, v) = if peca == Peca::Cpu { ("CPU", self.uso.0) } else { ("RAM", self.uso.1) };
                p.text(
                    &format!("{nome} {v}%"),
                    r,
                    TextStyle {
                        size: 12.0,
                        ..texto(400, Align::Center)
                    },
                );
            }
        }
    }

    /// As dicas que aparecem com o mouse parado.
    fn legendar(&mut self) {
        let novas: Vec<_> = self
            .pecas
            .iter()
            .filter_map(|(p, r)| {
                let t = match p {
                    Peca::Menu => "Menu",
                    Peca::Jogos => "Jogos e desempenho",
                    Peca::Mixer => "Mixer de volume",
                    Peca::Relogio => "Notificações e calendário",
                    Peca::Rede => return Some((*r, self.rede.frase())),
                    Peca::Cpu | Peca::Ram => "Gerenciador de Tarefas",
                    Peca::Area(i) => return Some((*r, format!("Área de trabalho {}", i + 1))),
                    Peca::App | Peca::Bateria => return None,
                };
                Some((*r, t.to_string()))
            })
            .collect();
        if novas == self.legendas {
            return; // mexer à toa fecharia a dica que está aberta
        }
        for i in 0..self.legendas.len() {
            self.dica(TTM_DELTOOLW, i, Rect::default(), "");
        }
        for (i, (r, t)) in novas.iter().enumerate() {
            self.dica(TTM_ADDTOOLW, i, r.scale(self.tela.escala), t);
        }
        self.legendas = novas;
    }
    fn dica(&self, mensagem: u32, id: usize, r: Rect, texto: &str) {
        let mut texto: Vec<u16> = texto.encode_utf16().chain([0]).collect();
        let t = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_SUBCLASS,
            hwnd: self.janela,
            uId: id,
            rect: RECT {
                left: r.x as i32,
                top: r.y as i32,
                right: r.right() as i32,
                bottom: r.bottom() as i32,
            },
            lpszText: PWSTR(texto.as_mut_ptr()),
            ..Default::default()
        };
        unsafe { SendMessageW(self.dicas, mensagem, Some(WPARAM(0)), Some(LPARAM(&t as *const _ as isize))) };
    }
}
impl Drop for Barra {
    fn drop(&mut self) {
        reserva::devolver(self.janela);
        unsafe {
            let _ = DestroyWindow(self.dicas);
            let _ = DestroyWindow(self.janela);
        }
        self.gfx.trim();
    }
}

fn criar_dicas(dona: HWND) -> HWND {
    unsafe {
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        });
        let estilo = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX);
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TRANSPARENT,
            TOOLTIPS_CLASSW,
            None,
            estilo,
            0,
            0,
            0,
            0,
            Some(dona),
            None,
            None,
            None,
        )
        .unwrap_or_default()
    }
}

pub fn bloquear() {
    let _ = unsafe { LockWorkStation() };
}
pub fn escolher(id: usize) {
    match id {
        M_CENTRAL => util::pedir(Comando::Central),
        M_ESCURO => enviar(Evento::ModoEscuro),
        M_OTIMIZAR => util::pedir(Comando::Otimizar),
        M_MIXER => util::pedir(Comando::Mixer),
        M_JOGOS => util::pedir(Comando::Jogos),
        M_CONFIGURACOES => util::executar("ms-settings:", "", false),
        M_TAREFAS => util::executar("taskmgr.exe", "", false),
        M_BLOQUEAR => bloquear(),
        // Em outra thread: a chamada só volta quando o PC acorda
        M_SUSPENDER => drop(std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) })),
        M_REINICIAR => confirmar(w!("Reiniciar"), w!("Reiniciar o computador agora?"), "/r /t 0"),
        M_DESLIGAR => confirmar(w!("Desligar"), w!("Desligar o computador agora?"), "/s /t 0"),
        n => drop(crate::monitores::escolher(n)),
    }
}
/// Em outra thread, para a ilha não parar enquanto a pergunta está na tela.
fn confirmar(titulo: PCWSTR, pergunta: PCWSTR, argumentos: &'static str) {
    let textos = (titulo.0 as usize, pergunta.0 as usize); // são fixos no programa: valem em qualquer thread
    std::thread::spawn(move || unsafe {
        let jeito = MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST;
        if MessageBoxW(None, PCWSTR(textos.1 as _), PCWSTR(textos.0 as _), jeito) == IDYES {
            util::executar_escondido("shutdown.exe", argumentos);
        }
    });
}
