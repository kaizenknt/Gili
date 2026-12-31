//! A hora grande e o calendário do mês, abertos pelo relógio do dock (ou solto na tela), junto dele.
use crate::evento::NoQuadro;
use crate::iniciar::Fora;
use crate::janelas::tela_em;
use crate::quadro::{Quadro, Qual};
use nucleo::dock::CoresDoDock;
use nucleo::horario::*;
use nucleo::painel::somar_mes;
use nucleo::texto;
use smooth_compose::glass::{fade, go};
use smooth_compose::{Align, Gfx, TextStyle};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

const FORA: usize = 1;
const SEGUNDO: usize = 2;

pub struct Horario {
    q: Quadro,
    k: f32,
    cores: CoresDoDock,
    agora: SYSTEMTIME,
    /// O mês à mostra.
    visto: (i32, u32),
    sobre: Option<Alvo>,
    fora: Fora,
    /// Quanto a roda já andou: num touchpad vêm muitos pedacinhos.
    roda: i32,
    /// Para que lado ele sai, em pixels.
    volta: f32,
}
impl Horario {
    /// `widget`: o lugar do relógio, em pixels da tela.
    pub fn novo(gfx: &Rc<Gfx>, widget: [f32; 4], ao_lado: bool, cores: CoresDoDock, animar: bool) -> Result<Horario> {
        let (tela, livre) = tela_em(((widget[0] + widget[2] / 2.0) as i32, (widget[1] + widget[3] / 2.0) as i32));
        let k = tela.escala;
        let (w, h) = ((LARGURA * k).ceil() as i32, (ALTURA * k).ceil() as i32);
        let (x, y, embaixo) = onde_abrir(widget, (w, h), livre, (18.0 * k) as i32, ao_lado);
        let agora = unsafe { GetLocalTime() };
        let mut p = Horario {
            q: Quadro::novo(gfx, Qual::Horario)?,
            k,
            cores,
            visto: (agora.wYear as i32, agora.wMonth as u32),
            agora,
            sobre: None,
            fora: Fora::default(),
            roda: 0,
            volta: if embaixo { -10.0 * k } else { 10.0 * k },
        };
        p.q.colocar(x, y, w, h)?;
        p.pintar()?;
        if animar {
            fade(&p.q.raiz, Some(0.0), 1.0, Duration::from_millis(110), Duration::ZERO)?;
            go(&p.q.raiz, h!("Offset.Y"), Some(p.volta), 0.0, Some(Spring::new(30.0, 1.0)), Duration::ZERO)?;
        }
        p.q.mostrar(true);
        p.q.alarme(FORA, 50);
        p.no_proximo_segundo();
        Ok(p)
    }
    pub fn despedir(&self) -> Result<()> {
        self.q.despedir(self.volta)
    }
    fn no_proximo_segundo(&self) {
        self.q.alarme(SEGUNDO, 1000 - (self.agora.wMilliseconds as u32).min(999) + 10);
    }
    /// Devolve se é para fechar.
    pub fn tratar(&mut self, e: NoQuadro) -> Result<bool> {
        let em = |x: i32, y: i32| alvo_em(x as f32 / self.k, y as f32 / self.k);
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let s = em(x, y);
                self.passar(s)?;
            }
            NoQuadro::MouseSaiu => self.passar(None)?,
            NoQuadro::Soltou(x, y) => match em(x, y) {
                Some(Alvo::Anterior) => self.andar(-1)?,
                Some(Alvo::Proximo) => self.andar(1)?,
                Some(Alvo::Hoje) => {
                    self.visto = (self.agora.wYear as i32, self.agora.wMonth as u32);
                    self.pintar()?;
                }
                None => {}
            },
            NoQuadro::Roda(quanto) => {
                self.roda += quanto;
                if self.roda.abs() >= 120 {
                    self.andar(-self.roda.signum())?;
                    self.roda = 0;
                }
            }
            NoQuadro::Alarme(FORA) => return Ok(self.fora.clicou(&self.q)),
            NoQuadro::Alarme(SEGUNDO) | NoQuadro::Hora => {
                let antes = std::mem::replace(&mut self.agora, unsafe { GetLocalTime() });
                // Virou o mês com ele aberto: acompanha, se era o atual que estava à mostra
                if self.visto == (antes.wYear as i32, antes.wMonth as u32) {
                    self.visto = (self.agora.wYear as i32, self.agora.wMonth as u32);
                }
                self.pintar()?;
                self.no_proximo_segundo();
            }
            _ => {}
        }
        Ok(false)
    }
    fn passar(&mut self, s: Option<Alvo>) -> Result<()> {
        if std::mem::replace(&mut self.sobre, s) != s {
            return self.pintar();
        }
        Ok(())
    }
    fn andar(&mut self, quanto: i32) -> Result<()> {
        self.visto = somar_mes(self.visto, quanto);
        self.pintar()
    }
    fn pintar(&mut self) -> Result<()> {
        let (c, t) = (&self.cores, &self.agora);
        let letra = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        self.q.camada.paint(LARGURA, ALTURA, self.k, |p| {
            let tudo = rect(0.0, 0.0, LARGURA, ALTURA);
            p.fill(tudo, 16.0, c.fundo.alpha(0.97));
            p.stroke(tudo, 16.0, 1.0, c.texto.alpha(0.16));

            let hora = format!("{:02}:{:02}", t.wHour, t.wMinute);
            let w = p.measure(&hora, 44.0, 600).ceil();
            p.text(&hora, rect(16.0, 10.0, w + 4.0, 56.0), letra(44.0, 600, Align::Left, c.texto));
            p.text(
                &format!("{:02}", t.wSecond),
                rect(16.0 + w + 6.0, 34.0, 40.0, 26.0),
                letra(18.0, 400, Align::Left, c.sutil),
            );
            p.text(
                &texto::data(t.wDayOfWeek, t.wDay, t.wMonth),
                rect(16.0, 68.0, LARGURA - 32.0, 22.0),
                letra(13.0, 400, Align::Left, c.sutil),
            );
            p.fill(rect(16.0, 100.0, LARGURA - 32.0, 1.0), 0.0, c.texto.alpha(0.12));

            for (a, r) in alvos() {
                if self.sobre == Some(a) {
                    p.fill(r, 8.0, c.ladrilho);
                }
                match a {
                    Alvo::Hoje => p.text(
                        &texto::mes_e_ano(self.visto.1, self.visto.0),
                        rect(r.x + 8.0, r.y, r.w - 10.0, r.h),
                        letra(14.0, 600, Align::Left, c.texto),
                    ),
                    Alvo::Anterior => p.icon('\u{E76B}', r, 11.0, c.texto),
                    Alvo::Proximo => p.icon('\u{E76C}', r, 11.0, c.texto),
                }
            }
            for (i, s) in ["S", "T", "Q", "Q", "S", "S", "D"].iter().enumerate() {
                p.text(s, lugar(i, None), letra(11.0, 600, Align::Center, c.sutil));
            }
            for (i, d) in dias(self.visto.0, self.visto.1).into_iter().enumerate() {
                let r = lugar(i % 7, Some(i / 7));
                let hoje = (d.ano, d.mes, d.dia) == (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
                if hoje {
                    p.circle(r.cx(), r.cy(), 13.5, c.destaque);
                }
                let (peso, cor) = match (hoje, d.mes == self.visto.1) {
                    (true, _) => (600, Color::WHITE),
                    (_, true) => (400, c.texto),
                    _ => (400, c.texto.alpha(0.32)), // dos meses vizinhos
                };
                p.text(&d.dia.to_string(), r, letra(12.5, peso, Align::Center, cor));
            }
        })
    }
}
