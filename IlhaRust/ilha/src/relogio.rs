//! O relógio, a data e a frase em cima do papel de parede, embaixo das janelas.
use crate::evento::NoQuadro;
use crate::janelas::Tela;
use crate::quadro::{Quadro, Qual};
use nucleo::config::Config;
use nucleo::texto;
use smooth_compose::{Align, Gfx, Layer, Painter, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector3;

const HORA: usize = 1;

pub struct Relogio {
    q: Quadro,
    gfx: Rc<Gfx>,
    tela: Tela,
    como: Como,
    destaque: Color,
    /// Os ponteiros: horas, minutos e segundos.
    ponteiros: Vec<Layer>,
    pintado: String,
}
/// O que a pessoa escolheu.
#[derive(Clone, Debug, PartialEq)]
struct Como {
    estilo: String,
    posicao: String,
    data: bool,
    frase: String,
}
fn como(c: &Config) -> Option<Como> {
    let frase = c.texto_na_tela.trim().to_string();
    let algum = !matches!(c.relogio_estilo.as_str(), "Nenhum" | "") || c.relogio_data || !frase.is_empty();
    algum.then(|| Como {
        estilo: c.relogio_estilo.clone(),
        posicao: c.relogio_posicao.clone(),
        data: c.relogio_data,
        frase,
    })
}
pub fn quer(c: &Config) -> bool {
    como(c).is_some()
}

/// Logo acima do papel de parede e dos ícones, embaixo de todo o resto (inclusive depois do Win+D). De baixo para cima.
pub fn afundar(janelas: &[windows::Win32::Foundation::HWND]) {
    unsafe {
        let Ok(mesa) = FindWindowW(w!("Progman"), None) else { return };
        let acima = |h| GetWindow(h, GW_HWNDPREV).ok();
        let (mut de, mut certas) = (acima(mesa), true);
        for j in janelas {
            certas &= de == Some(*j);
            de = de.and_then(acima);
        }
        if certas {
            return;
        }
        // A primeira que não é nossa: as nossas entram embaixo dela
        let mut antes = acima(mesa);
        while let Some(h) = antes.filter(|h| janelas.contains(h)) {
            antes = acima(h);
        }
        let mut depois_de = antes.unwrap_or(HWND_BOTTOM);
        for j in janelas.iter().rev() {
            let _ = SetWindowPos(*j, Some(depois_de), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            depois_de = *j;
        }
    }
}

struct Bloco {
    texto: String,
    tamanho: f32,
    peso: u16,
    cor: Color,
    neon: bool,
    w: f32,
    h: f32,
}
impl Relogio {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, c: &Config, destaque: Color) -> Result<Relogio> {
        let mut r = Relogio {
            q: Quadro::novo(gfx, Qual::Relogio)?,
            gfx: gfx.clone(),
            tela,
            como: como(c).unwrap_or(Como {
                estilo: "Nenhum".into(),
                posicao: String::new(),
                data: false,
                frase: String::new(),
            }),
            destaque,
            ponteiros: vec![],
            pintado: String::new(),
        };
        if r.como.estilo == "Analogico" {
            r.ponteiros = (0..3).map(|_| gfx.layer()).collect::<Result<_>>()?;
            for p in &r.ponteiros {
                r.q.raiz.Children()?.InsertAtTop(&p.visual)?;
            }
        }
        r.atualizar()?;
        r.q.mostrar(true);
        afundar(&[r.q.janela]);
        Ok(r)
    }
    pub fn serve(&self, gfx: &Gfx, tela: Tela, c: &Config, destaque: Color) -> bool {
        self.tela == tela && self.destaque == destaque && self.q.serve(gfx) && como(c).as_ref() == Some(&self.como)
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<()> {
        if matches!(e, NoQuadro::Alarme(_) | NoQuadro::Hora) {
            self.atualizar()?;
        }
        Ok(())
    }
    pub fn janela(&self) -> windows::Win32::Foundation::HWND {
        self.q.janela
    }
    fn atualizar(&mut self) -> Result<()> {
        let t = unsafe { GetLocalTime() };
        let analogico = !self.ponteiros.is_empty();
        let ms = t.wSecond as u32 * 1000 + t.wMilliseconds as u32;
        // Com ponteiro de segundos acorda a cada segundo; sem ele, a cada minuto
        self.q.alarme(HORA, if analogico { 1000 - ms % 1000 } else { 60_000 - ms.min(59_999) } + 15);
        let agora = format!("{}{}{}", t.wDay, t.wHour, t.wMinute);
        if self.pintado != agora {
            self.pintado = agora;
            self.pintar(&format!("{:02}:{:02}", t.wHour, t.wMinute), &texto::data(t.wDayOfWeek, t.wDay, t.wMonth))?;
        }
        if analogico {
            let (s, m) = (t.wSecond as f32, t.wMinute as f32);
            let minutos = m + s / 60.0;
            let horas = (t.wHour % 12) as f32 + minutos / 60.0;
            for (p, graus) in self.ponteiros.iter().zip([horas * 30.0, minutos * 6.0, s * 6.0]) {
                p.visual.SetRotationAngleInDegrees(graus)?;
            }
        }
        Ok(())
    }
    fn pintar(&mut self, hora: &str, data: &str) -> Result<()> {
        let s = self.tela.escala;
        let (l, t, r, b) = self.tela.area;
        let (tw, th) = ((r - l) as f32 / s, (b - t) as f32 / s);
        let bloco = |texto: &str, tamanho: f32, peso, cor, neon| {
            let (w, h) = self.gfx.shared.measure(texto, tamanho, peso, None);
            Bloco {
                texto: texto.into(),
                tamanho,
                peso,
                cor,
                neon,
                w: w.ceil() + 4.0,
                h: h.ceil(),
            }
        };
        let raio = if self.ponteiros.is_empty() { 0.0 } else { (th * 0.14).round() };
        let suave = Color::WHITE.alpha(0.85);
        let mut blocos = vec![];
        match self.como.estilo.as_str() {
            "Nenhum" | "" | "Analogico" => {}
            "Fino" => blocos.push(bloco(hora, th * 0.2, 200, Color::WHITE, false)),
            "Neon" => blocos.push(bloco(hora, th * 0.15, 600, self.destaque.mix(Color::WHITE, 0.35), true)),
            _ => blocos.push(bloco(hora, th * 0.16, 300, Color::WHITE, false)),
        }
        if self.como.data {
            blocos.push(bloco(data, th * 0.032, 400, suave, false));
        }
        if !self.como.frase.is_empty() {
            blocos.push(bloco(&self.como.frase, th * 0.026, 400, suave, false));
        }
        let (folga, vao) = (26.0, th * 0.012);
        let quantos = blocos.len() + (raio > 0.0) as usize;
        let largura = blocos.iter().map(|b| b.w).fold(raio * 2.0, f32::max).min(tw * 0.8);
        let altura = blocos.iter().map(|b| b.h).sum::<f32>() + raio * 2.0 + vao * quantos.saturating_sub(1) as f32;
        // A janela só tem o tamanho do conteúdo, mais o espaço do brilho
        let (w, h) = (largura + folga * 2.0, altura + folga * 2.0);
        let margem = th * 0.09;
        let p = self.como.posicao.as_str();
        let (direita, em_cima) = (p.ends_with("Direito"), p.starts_with("Superior"));
        let (x, y) = if matches!(p, "Centro" | "") {
            ((tw - largura) / 2.0, (th - altura) / 2.0)
        } else {
            (
                if direita { tw - margem - largura } else { margem },
                if em_cima { margem } else { th - margem - altura },
            )
        };
        let px = |v: f32| (v * s).round() as i32;
        self.q.colocar(l + px(x - folga), t + px(y - folga), px(w), px(h))?;
        let align = match p {
            "Centro" | "" => Align::Center,
            _ if direita => Align::Right,
            _ => Align::Left,
        };
        let centro_x = match align {
            Align::Center => w / 2.0,
            Align::Right => w - folga - raio,
            _ => folga + raio,
        };
        self.q.camada.paint(w, h, s, |p| {
            let mut y = folga;
            if raio > 0.0 {
                mostrador(p, (centro_x, y + raio), raio);
                y += raio * 2.0 + vao;
            }
            for b in &blocos {
                escrever(p, b, rect(folga, y, largura, b.h), align, self.destaque);
                y += b.h + vao;
            }
        })?;
        for (i, p) in self.ponteiros.iter().enumerate() {
            let (comprido, grosso, cor) = [(0.5, 0.055, Color::WHITE), (0.75, 0.035, Color::WHITE), (0.82, 0.018, self.destaque)][i];
            // Um quadrado do tamanho do mostrador: gira em volta do meio
            let lado = raio * 2.0;
            p.paint(lado, lado, s, |t| {
                let g = (raio * grosso).max(1.5);
                t.fill(rect(raio - g / 2.0, raio * (1.0 - comprido), g, raio * (comprido + 0.12)), g / 2.0, cor);
                if i == 2 {
                    t.circle(raio, raio, raio * 0.045, cor);
                }
            })?;
            let v3 = |x: f32, y: f32| Vector3 { X: x, Y: y, Z: 0.0 };
            p.visual.SetCenterPoint(v3(raio * s, raio * s))?;
            p.visual.SetOffset(v3((centro_x - raio) * s, folga * s))?;
        }
        Ok(())
    }
}
fn escrever(p: &Painter, b: &Bloco, r: Rect, align: Align, brilho: Color) {
    let estilo = |color| TextStyle {
        size: b.tamanho,
        weight: b.peso,
        align,
        color,
        wrap: false,
    };
    if b.neon {
        // O brilho: o mesmo texto em volta, cada vez mais longe e mais fraco
        for (longe, forca) in [(12.0, 0.025), (7.0, 0.04), (3.0, 0.08)] {
            for i in 0..12 {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                p.text(&b.texto, r.offset(s * longe, c * longe), estilo(brilho.alpha(forca)));
            }
        }
    } else {
        p.text(&b.texto, r.offset(1.5, 2.5), estilo(Color::BLACK.alpha(0.33)));
    }
    p.text(&b.texto, r, estilo(b.cor));
}
fn mostrador(p: &Painter, (x, y): (f32, f32), raio: f32) {
    let r = rect(x - raio, y - raio, raio * 2.0, raio * 2.0);
    p.circle(x, y, raio, Color::BLACK.alpha(0.27));
    p.stroke(r, raio, raio * 0.025, Color::WHITE.alpha(0.6));
    for i in 0..60 {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 60.0).sin_cos();
        let hora = i % 5 == 0;
        let (d, q, a) = if hora { (raio * 0.88, raio * 0.022, 1.0) } else { (raio * 0.9, raio * 0.009, 0.8) };
        p.circle(x + s * d, y - c * d, q, Color::WHITE.alpha(a));
    }
}
