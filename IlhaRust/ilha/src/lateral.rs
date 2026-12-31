//! O painel do estilo Painel: relógio, calendário, uso do PC e notas, sempre à direita.
use crate::desempenho::Medidor;
use crate::evento::{enviar, Evento, NoQuadro};
use crate::janelas::{menu, mouse, Item, Tela};
use crate::quadro::{Quadro, Qual};
use crate::reserva::{self, Borda};
use crate::util::{self, Comando};
use nucleo::cores::Cores;
use nucleo::painel::{dia_da_semana, dias_do_mes};
use nucleo::texto;
use smooth_compose::{Align, Gfx, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::System::SystemInformation::GetLocalTime;

const LARGURA: f32 = 270.0;
const RITMO: usize = 1;
const DIA: f32 = 28.0;

#[derive(Clone, Debug, Default, PartialEq)]
struct Mostra {
    hora: String,
    /// Dia da semana, dia, mês e ano.
    dia: (u16, u16, u16, u16),
    cpu: i32,
    ram: i32,
    notas: String,
}
pub struct Lateral {
    q: Quadro,
    gfx: Rc<Gfx>,
    tela: Tela,
    cores: Cores,
    altura: f32,
    medidor: Medidor,
    m: Mostra,
    sobre: Option<Alvo>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alvo {
    Calendario,
    Uso,
    Notas,
}
fn ler_notas() -> String {
    let t = std::fs::read_to_string(util::pasta().join("notas.txt")).unwrap_or_default();
    t.trim_start_matches('\u{feff}').trim_end().to_string()
}

impl Lateral {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, cores: Cores) -> Result<Lateral> {
        let mut l = Lateral {
            q: Quadro::novo(gfx, Qual::Lateral)?,
            gfx: gfx.clone(),
            tela,
            cores,
            altura: 0.0,
            medidor: Medidor::simples(),
            m: Mostra {
                notas: ler_notas(),
                ..Default::default()
            },
            sobre: None,
        };
        reserva::registrar(l.q.janela);
        l.posicionar()?;
        l.atualizar()?;
        l.q.mostrar(true);
        Ok(l)
    }
    pub fn serve(&self, gfx: &Gfx, tela: Tela) -> bool {
        self.tela == tela && self.q.serve(gfx)
    }
    pub fn cores(&mut self, c: Cores) -> Result<()> {
        if std::mem::replace(&mut self.cores, c) != c {
            return self.pintar();
        }
        Ok(())
    }
    pub fn mostrar(&mut self, sim: bool) -> Result<()> {
        if self.q.visivel() == sim {
            return Ok(());
        }
        self.q.mostrar(sim);
        if sim {
            return self.atualizar();
        }
        self.q.desligar(RITMO); // escondido, não mede nada
        Ok(())
    }
    pub fn reler(&mut self) -> Result<()> {
        let notas = ler_notas();
        if self.m.notas != notas {
            self.m.notas = notas;
            return self.pintar();
        }
        Ok(())
    }
    fn posicionar(&mut self) -> Result<()> {
        let s = self.tela.escala;
        let (l, t, r, b) = reserva::posicionar(self.q.janela, Borda::Direita, self.tela.area, (LARGURA * s).round() as i32);
        self.q.colocar(l, t, r - l, b - t)?;
        let altura = (b - t) as f32 / s;
        if altura != self.altura {
            self.altura = altura;
            return self.pintar();
        }
        Ok(())
    }
    fn atualizar(&mut self) -> Result<()> {
        let t = unsafe { GetLocalTime() };
        let falta = 60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32).min(59_999);
        self.q.alarme(RITMO, (falta + 30).min(3000));
        let uso = self.medidor.medir();
        let cem = |v: Option<f32>, antes| v.map_or(antes, |v| v.round() as i32);
        let nova = Mostra {
            hora: format!("{:02}:{:02}", t.wHour, t.wMinute),
            dia: (t.wDayOfWeek, t.wDay, t.wMonth, t.wYear),
            cpu: cem(uso.cpu, self.m.cpu),
            ram: cem(uso.memoria, self.m.ram),
            notas: self.m.notas.clone(),
        };
        if nova != self.m {
            self.m = nova;
            return self.pintar();
        }
        Ok(())
    }
    /// Os três cartões, de cima para baixo.
    fn cartoes(&self) -> [(Alvo, Rect); 3] {
        let (x, w) = (22.0, LARGURA - 6.0 - 8.0 - 32.0);
        let calendario = rect(x, 118.0, w, 12.0 + 26.0 + 20.0 + DIA * 6.0 + 10.0);
        let uso = rect(x, calendario.bottom() + 10.0, w, 92.0);
        let y = uso.bottom() + 10.0;
        [
            (Alvo::Calendario, calendario),
            (Alvo::Uso, uso),
            (Alvo::Notas, rect(x, y, w, (self.altura - 24.0 - y).max(0.0))),
        ]
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<()> {
        let em = |x: i32, y: i32| {
            let (x, y) = (x as f32 / self.tela.escala, y as f32 / self.tela.escala);
            self.cartoes().into_iter().find(|c| c.1.contains(x, y)).map(|c| c.0)
        };
        match e {
            NoQuadro::MouseMexeu(x, y) => {
                let s = em(x, y);
                if std::mem::replace(&mut self.sobre, s) != s {
                    self.pintar()?;
                }
            }
            NoQuadro::MouseSaiu => {
                if self.sobre.take().is_some() {
                    self.pintar()?;
                }
            }
            NoQuadro::Soltou(x, y) => match em(x, y) {
                Some(Alvo::Calendario) => util::pedir(Comando::Calendario),
                Some(Alvo::Uso) => util::executar("taskmgr.exe", "", false),
                Some(Alvo::Notas) => util::pedir(Comando::Notas),
                None => {}
            },
            NoQuadro::Menu(..) => {
                let mut itens = vec![
                    Item::Chave(4, "Modo escuro", crate::tema::escuro()),
                    Item::Opcao(1, "Jogos e desempenho", true),
                    Item::Opcao(2, "Gerenciador de Tarefas", true),
                    Item::Opcao(3, "Central de Personalização", true),
                ];
                itens.extend(crate::monitores::itens(false));
                match menu(self.q.janela, mouse(), &itens, self.cores.claro) {
                    1 => util::pedir(Comando::Jogos),
                    2 => util::executar("taskmgr.exe", "", false),
                    3 => util::pedir(Comando::Central),
                    4 => enviar(Evento::ModoEscuro),
                    n => drop(crate::monitores::escolher(n)),
                }
            }
            NoQuadro::Alarme(_) | NoQuadro::Hora => self.atualizar()?,
            NoQuadro::Lugar => self.posicionar()?,
            NoQuadro::Registrar => {
                reserva::registrar(self.q.janela);
                self.posicionar()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn pintar(&self) -> Result<()> {
        if self.altura <= 0.0 || self.m.hora.is_empty() {
            return Ok(());
        }
        let c = &self.cores;
        let base = match c.solido {
            Color::BLACK => rgb(0x161618),
            Color::WHITE => rgb(0xF5F5F7),
            outra => outra,
        };
        let letra = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        let fraco = c.texto.alpha(0.62);
        self.q.camada.paint(LARGURA, self.altura, self.tela.escala, |p| {
            p.fill(rect(6.0, 8.0, LARGURA - 14.0, self.altura - 16.0), 18.0, base.alpha(0.94));
            p.text(&self.m.hora, rect(23.0, 20.0, 230.0, 60.0), letra(46.0, 600, Align::Left, c.texto));
            let (semana, dia, mes, ano) = self.m.dia;
            p.text(&texto::data(semana, dia, mes), rect(25.0, 82.0, 230.0, 20.0), letra(14.0, 400, Align::Left, fraco));
            for (alvo, r) in self.cartoes() {
                if r.h < 40.0 {
                    continue; // tela baixa demais para as notas
                }
                let forca = if self.sobre == Some(alvo) { 0.14 } else { 0.09 };
                p.fill(r, 12.0, c.texto.alpha(forca));
                let d = r.inset(12.0, 10.0);
                match alvo {
                    Alvo::Calendario => self.calendario(p, d, (ano as i32, mes as u32, dia as u32)),
                    Alvo::Uso => {
                        for (i, (nome, v)) in [("Processador", self.m.cpu), ("Memória", self.m.ram)].into_iter().enumerate() {
                            let y = d.y + i as f32 * 36.0;
                            p.text(&format!("{nome}  {v}%"), rect(d.x, y, d.w, 18.0), letra(12.0, 400, Align::Left, c.texto.alpha(0.8)));
                            p.fill(rect(d.x, y + 21.0, d.w, 6.0), 3.0, c.texto.alpha(0.15));
                            p.fill(rect(d.x, y + 21.0, (d.w * v.clamp(0, 100) as f32 / 100.0).max(6.0), 6.0), 3.0, c.destaque);
                        }
                    }
                    Alvo::Notas => {
                        p.text("Notas", rect(d.x, d.y, d.w, 16.0), letra(12.0, 400, Align::Left, fraco));
                        let (t, cor) = match self.m.notas.as_str() {
                            "" => ("Clique para escrever.", fraco),
                            t => (t, c.texto),
                        };
                        // Só o que cabe em altura; o resto aparece ao clicar
                        let cabem = ((d.h - 22.0) / 18.0).max(0.0) as usize;
                        for (i, linha) in t.lines().take(cabem).enumerate() {
                            p.text(linha, rect(d.x, d.y + 22.0 + i as f32 * 18.0, d.w, 18.0), letra(13.0, 400, Align::Left, cor));
                        }
                    }
                }
            }
        })
    }
    fn calendario(&self, p: &Painter, d: Rect, (ano, mes, hoje): (i32, u32, u32)) {
        let c = &self.cores;
        let letra = |size, weight, align, color| TextStyle {
            size,
            weight,
            align,
            color,
            wrap: false,
        };
        p.text(&texto::mes_e_ano(mes, ano), rect(d.x, d.y, d.w, 20.0), letra(14.0, 600, Align::Left, c.texto));
        let w = d.w / 7.0;
        for (i, s) in ["S", "T", "Q", "Q", "S", "S", "D"].iter().enumerate() {
            p.text(s, rect(d.x + i as f32 * w, d.y + 28.0, w, 16.0), letra(11.0, 400, Align::Center, c.texto.alpha(0.55)));
        }
        let vazios = (dia_da_semana(ano, mes, 1) + 6) % 7; // a semana começa na segunda
        for dia in 1..=dias_do_mes(ano, mes) {
            let i = vazios + dia - 1;
            let q = rect(d.x + (i % 7) as f32 * w, d.y + 46.0 + (i / 7) as f32 * DIA, w, DIA);
            let e_hoje = dia == hoje;
            if e_hoje {
                p.circle(q.cx(), q.cy(), 13.0, c.destaque);
            }
            let (peso, cor) = if e_hoje { (600, Color::WHITE) } else { (400, c.texto) };
            p.text(&dia.to_string(), q, letra(12.0, peso, Align::Center, cor));
        }
    }
}
impl Drop for Lateral {
    fn drop(&mut self) {
        reserva::devolver(self.q.janela);
        self.gfx.trim();
    }
}
